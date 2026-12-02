//! Engine stage E5, the rule side (docs/REWRITES.md, "Local declarations
//! (E5)"): which names a procedure declares and what the tokens state about
//! each, for ABAP-FIX-040, 041 and 042.
//!
//! [`Locals`] is built once per rule call. It reads the facts of the whole
//! file once (macros, includes, the names `data` and `final`, the
//! definitions of classes and interfaces) and builds the [`Proc`] of a
//! procedure the first time a candidate statement asks for it, so a file
//! with n candidates in one procedure builds that procedure once, not n
//! times. Nothing in it depends on an edit.

use super::blocks::Blocks;
use super::shared::{elements, inline_declaration, tail_start};
use super::structure_level::{balance, is_pair, lead_at};
use super::terms::Terms;
use crate::Step;
use origami_abap::block_pairs::Role;
use origami_abap::kinds::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// The kind of an entry ("Entries").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Variable,
    Static,
    Constant,
    FieldSymbol,
    ExpressionName,
    Parameter,
    Type,
}

/// The type of an entry, as the tokens state it ("Type").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    Unknown,
    String,
    C,
    Csequence,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// In lower case, a leading `!` removed.
    pub name: String,
    pub kind: Kind,
    /// The declaring statement; P's opener for a parameter.
    pub stmt: usize,
    pub ty: Ty,
    /// The token of the name.
    pub token: usize,
    /// The tokens of the declaration: the element of a declaration
    /// statement (a `BEGIN OF` group up to its `END OF`), the inline
    /// declaration, the name of an expression name or a parameter.
    pub extent: Range<usize>,
    /// The entry is read from an element of a declaration statement
    /// ("Entries", item 1), not an inline declaration, expression name or
    /// parameter.
    pub declaration: bool,
}

/// A parameter of a method element ("Signature").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// The token of the name.
    pub token: usize,
    pub ty: Ty,
    /// The section: the index in `IMPORTING`, `EXPORTING`, `CHANGING`,
    /// `RETURNING`.
    pub section: usize,
    /// The token of `VALUE` or `REFERENCE` when the name stands inside
    /// `VALUE( )` or `REFERENCE( )`.
    pub wrapper: Option<usize>,
}

/// The declaration E5 finds for a method implementation `METHOD m.`: the
/// chain element of its `METHODS` or `CLASS-METHODS` statement and the
/// parameters it reads.
#[derive(Debug, Clone)]
pub struct MethodDeclaration {
    pub element: Range<usize>,
    pub params: Vec<Param>,
}

impl Entry {
    fn is_data_object(&self) -> bool {
        self.kind != Kind::Type
    }
}

/// What the type of an entry is read from, once all entries are known.
enum How {
    Unknown,
    Known(Ty),
    /// A declaration element of `DATA`, `STATICS`, `CONSTANTS` or `RANGES`.
    Element(Range<usize>),
    /// The `DATA` token of an inline declaration.
    Inline(usize),
}

/// The entries of one procedure and what a rule asks of them.
pub struct Proc {
    pub entries: Vec<Entry>,
    /// The data-object entries by name.
    data_objects: HashMap<String, Vec<usize>>,
    /// The names of all entries, types included.
    names: HashSet<String>,
    /// P's signature is known ("Signature").
    pub signature_known: bool,
    /// P is closed ("Closed").
    pub closed: bool,
}

impl Proc {
    /// "Resolution": the entry the name `name` (any letter case) used in
    /// statement `stmt` of P resolves to, if any.
    pub fn resolve(&self, name: &str, stmt: usize) -> Option<&Entry> {
        let found = self.data_objects.get(&name.to_ascii_lowercase())?;
        let [only] = found.as_slice() else {
            return None;
        };
        let e = &self.entries[*only];
        (e.kind == Kind::Parameter || e.stmt < stmt).then_some(e)
    }

    /// Whether an entry of any kind, a type and a parameter included, has
    /// this name (any letter case).
    pub fn has_name(&self, name: &str) -> bool {
        self.names.contains(&name.to_ascii_lowercase())
    }
}

/// The facts of the whole file.
struct File {
    /// A statement `DEFINE` ("Closed", 1).
    define: bool,
    /// An `INCLUDE` statement whose second token is not `TYPE` or
    /// `STRUCTURE` ("Closed", 2).
    include: bool,
    /// A declaration or parameter of the file is named `data` or `final`
    /// ("Closed", 4).
    data_or_final: bool,
    /// The statements `CLASS c DEFINITION` by lower-case name, whether or
    /// not they open a block.
    class_definitions: HashMap<String, Vec<usize>>,
    /// The statements `INTERFACE i` that open a block, by lower-case name.
    interfaces: HashMap<String, Vec<usize>>,
}

pub struct Locals<'a> {
    step: &'a Step,
    terms: &'a Terms<'a>,
    blocks: &'a Blocks<'a>,
    file: OnceCell<File>,
    procs: RefCell<HashMap<usize, Rc<Proc>>>,
    builds: Cell<usize>,
    /// Condition 5 of ABAP-FIX-040, by class implementation and word.
    classes: RefCell<HashMap<(usize, &'static str), bool>>,
}

/// The lead words of the declaration statements E5 reads.
const DECLARATIONS: &[&str] = &[
    "DATA",
    "STATICS",
    "CONSTANTS",
    "FIELD-SYMBOLS",
    "TYPES",
    "RANGES",
];

const SECTIONS: &[&str] = &["IMPORTING", "EXPORTING", "CHANGING", "RETURNING"];

/// The words a `FORM` parameter is not named.
const NOT_FORM_PARAMETERS: &[&str] = &[
    "TABLE",
    "WITH",
    "KEY",
    "TYPE",
    "LIKE",
    "STRUCTURE",
    "REF",
    "TO",
    "LINE",
    "OF",
    "OPTIONAL",
    "DEFAULT",
    "LENGTH",
    "DECIMALS",
    "VALUE",
    "REFERENCE",
];

fn strip_bang(text: &str) -> &str {
    text.strip_prefix('!').unwrap_or(text)
}

impl<'a> Locals<'a> {
    pub fn new(step: &'a Step, terms: &'a Terms<'a>, blocks: &'a Blocks<'a>) -> Locals<'a> {
        Locals {
            step,
            terms,
            blocks,
            file: OnceCell::new(),
            procs: RefCell::new(HashMap::new()),
            builds: Cell::new(0),
            classes: RefCell::new(HashMap::new()),
        }
    }

    /// How many procedures were built; each at most once.
    #[cfg(test)]
    pub fn builds(&self) -> usize {
        self.builds.get()
    }

    /// The entries of the procedure whose opener is statement `opener`.
    pub fn procedure(&self, opener: usize) -> Rc<Proc> {
        if let Some(p) = self.procs.borrow().get(&opener) {
            return Rc::clone(p);
        }
        self.builds.set(self.builds.get() + 1);
        let p = Rc::new(self.build(opener));
        self.procs.borrow_mut().insert(opener, Rc::clone(&p));
        p
    }

    fn file(&self) -> &File {
        self.file.get_or_init(|| self.read_file())
    }

    fn text(&self, i: usize) -> &'a str {
        self.terms.text(i)
    }

    fn word_is(&self, i: usize, w: &str) -> bool {
        self.terms.kind(i) == WORD && self.text(i).eq_ignore_ascii_case(w)
    }

    // The file ---------------------------------------------------------

    fn read_file(&self) -> File {
        let (step, terms, blocks) = (self.step, self.terms, self.blocks);
        let mut file = File {
            define: false,
            include: false,
            data_or_final: false,
            class_definitions: HashMap::new(),
            interfaces: HashMap::new(),
        };
        let named = |text: &str| {
            let t = strip_bang(text);
            t.eq_ignore_ascii_case("data") || t.eq_ignore_ascii_case("final")
        };
        for k in 0..step.statements.len() {
            let stmt = &step.statements[k];
            let Some(lead) = blocks.lead(k) else { continue };
            let Some(lead_at) = lead_at(step, stmt) else {
                continue;
            };
            match lead {
                "DEFINE" => file.define = true,
                "INCLUDE" => {
                    let second = stmt.start + 1;
                    if !(second < stmt.end
                        && (terms.free_is(second, "TYPE") || terms.free_is(second, "STRUCTURE")))
                    {
                        file.include = true;
                    }
                }
                "DATA" | "CLASS-DATA" | "STATICS" | "CONSTANTS" => {
                    for e in elements(terms, stmt, lead_at) {
                        // the component names count too: wider is safe
                        let first = e.start;
                        if terms.kind(first) == WORD && named(self.text(first)) {
                            file.data_or_final = true;
                        }
                        if let Some(n) = self.begin_name(&e)
                            && named(self.text(n))
                        {
                            file.data_or_final = true;
                        }
                    }
                }
                "METHODS" | "CLASS-METHODS" => {
                    for e in elements(terms, stmt, lead_at) {
                        let (params, _) = self.method_parameters(&e);
                        if params.iter().any(|&(i, _)| named(self.text(i))) {
                            file.data_or_final = true;
                        }
                    }
                }
                "FORM" => {
                    for i in stmt.clone() {
                        if terms.kind(i) == WORD
                            && named(self.text(i))
                            && !(i > stmt.start
                                && ["TYPE", "LIKE", "STRUCTURE", "TO", "OF"]
                                    .iter()
                                    .any(|w| terms.free_is(i - 1, w)))
                        {
                            file.data_or_final = true;
                        }
                    }
                }
                "CLASS" => {
                    // `CLASS c DEFINITION`: the word is the third token
                    if let Some(name) = self.name_after(lead_at, stmt)
                        && name == lead_at + 1
                        && name + 1 < stmt.end
                        && terms.free_is(name + 1, "DEFINITION")
                    {
                        file.class_definitions
                            .entry(self.text(name).to_ascii_lowercase())
                            .or_default()
                            .push(k);
                    }
                }
                "INTERFACE" => {
                    if let Some(name) = self.name_after(lead_at, stmt)
                        && self.opens_block(k)
                    {
                        file.interfaces
                            .entry(self.text(name).to_ascii_lowercase())
                            .or_default()
                            .push(k);
                    }
                }
                _ => {}
            }
        }
        file
    }

    /// The `WORD` after the lead word at `lead`, pragmas skipped.
    fn name_after(&self, lead: usize, stmt: &Range<usize>) -> Option<usize> {
        let i = (lead + 1..stmt.end).find(|&i| self.terms.kind(i) != PRAGMA)?;
        (self.terms.kind(i) == WORD).then_some(i)
    }

    fn opens_block(&self, k: usize) -> bool {
        matches!(self.step.block_role(k), Some(Role::Opener(_)))
            && self.step.block_pair(k).is_some()
    }

    /// For an element `BEGIN OF s`, the token after `OF`.
    fn begin_name(&self, e: &Range<usize>) -> Option<usize> {
        if !is_pair(self.step, e.start, "BEGIN") {
            return None;
        }
        let of = (e.start + 1..e.end).find(|&i| self.terms.kind(i) != PRAGMA)?;
        (of + 1 < e.end).then_some(of + 1)
    }

    // Signatures -------------------------------------------------------

    /// The parameters of a `METHODS` element, as "Signature" reads them:
    /// the tokens of the names and their types; and whether the element has
    /// a free `FOR` and no `WORD` `TESTING` (read as `FOR EVENT`).
    fn method_parameters(&self, e: &Range<usize>) -> (Vec<(usize, Ty)>, bool) {
        let (found, event) = self.method_params(e);
        (found.into_iter().map(|p| (p.token, p.ty)).collect(), event)
    }

    /// Like [`Self::method_parameters`], with the section and the wrapper
    /// of each parameter.
    fn method_params(&self, e: &Range<usize>) -> (Vec<Param>, bool) {
        let terms = self.terms;
        let has_for = e.clone().any(|i| terms.free_is(i, "FOR"));
        let has_testing = e.clone().any(|i| self.word_is(i, "TESTING"));
        let event = has_for && !has_testing;
        let is_stop = |i: usize| {
            SECTIONS.iter().any(|w| terms.free_is(i, w))
                || terms.free_is(i, "RAISING")
                || terms.free_is(i, "EXCEPTIONS")
        };
        let mut found: Vec<Param> = Vec::new();
        let mut at: HashMap<usize, usize> = HashMap::new();
        let mut add = |found: &mut Vec<Param>, p: Param| match at.get(&p.token) {
            Some(&n) => {
                if found[n].ty == Ty::Unknown {
                    found[n].ty = p.ty;
                }
            }
            None => {
                at.insert(p.token, found.len());
                found.push(p);
            }
        };
        let mut i = e.start;
        while i < e.end {
            let Some(section) = SECTIONS.iter().position(|w| terms.free_is(i, w)) else {
                i += 1;
                continue;
            };
            let importing = terms.free_is(i, "IMPORTING");
            let from = i + 1;
            let to = (from..e.end).find(|&j| is_stop(j)).unwrap_or(e.end);
            for j in from..to {
                if terms.kind(j) == WORD
                    && (self.word_is(j, "VALUE") || self.word_is(j, "REFERENCE"))
                    && j + 1 < to
                    && terms.kind(j + 1) == LPAREN
                    && terms.glued(j + 1)
                    && let Some(close) = terms.matching_close(j + 1)
                    && close < to
                    && close == j + 3
                    && terms.kind(j + 2) == WORD
                {
                    let ty = parameter_type(terms, close + 1, to);
                    let wrapper = Some(j);
                    add(
                        &mut found,
                        Param {
                            token: j + 2,
                            ty,
                            section,
                            wrapper,
                        },
                    );
                }
            }
            for j in terms.at_depth_0(from..to) {
                if terms.kind(j) == WORD
                    && j + 1 < to
                    && (terms.free_is(j + 1, "TYPE") || terms.free_is(j + 1, "LIKE"))
                {
                    let ty = if terms.free_is(j + 1, "TYPE") {
                        parameter_type(terms, j + 1, to)
                    } else {
                        Ty::Unknown
                    };
                    let p = Param {
                        token: j,
                        ty,
                        section,
                        wrapper: None,
                    };
                    add(&mut found, p);
                }
            }
            if importing && event {
                for j in from..to {
                    if terms.kind(j) == WORD {
                        let p = Param {
                            token: j,
                            ty: Ty::Unknown,
                            section,
                            wrapper: None,
                        };
                        add(&mut found, p);
                    }
                }
            }
            i = to;
        }
        found.sort_by_key(|p| p.token);
        (found, event)
    }

    /// The chain elements of the `METHODS` and `CLASS-METHODS` statements
    /// in the block that statement `opener` opens, whose first token is the
    /// `WORD` `m`.
    fn method_elements(&self, opener: usize, m: &str) -> Vec<Range<usize>> {
        let Some(closer) = self.blocks.closer(opener) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for k in opener + 1..closer {
            if !matches!(self.blocks.lead(k), Some("METHODS" | "CLASS-METHODS")) {
                continue;
            }
            let stmt = &self.step.statements[k];
            let Some(lead) = lead_at(self.step, stmt) else {
                continue;
            };
            for e in elements(self.terms, stmt, lead) {
                if self.terms.kind(e.start) == WORD
                    && strip_bang(self.text(e.start)).eq_ignore_ascii_case(m)
                {
                    out.push(e);
                }
            }
        }
        out
    }

    /// The element of the `METHODS` or `CLASS-METHODS` statement that
    /// declares the method whose opener is statement `opener`, when its
    /// signature is known ("Signature"), and whether the opener is `METHOD
    /// i~m.`.
    fn method_element(&self, opener: usize) -> Option<(Range<usize>, bool)> {
        let (step, terms) = (self.step, self.terms);
        let stmt = &step.statements[opener];
        let kinds = |ks: &[u16]| {
            stmt.len() == ks.len() && stmt.clone().zip(ks).all(|(i, &k)| terms.kind(i) == k)
        };
        let (element, interface) = if kinds(&[WORD, WORD, PERIOD]) {
            let m = self.text(stmt.start + 1);
            let class = self.blocks.parent(opener)?;
            let c = &step.statements[class];
            if !(c.len() == 4
                && c.clone()
                    .map(|i| terms.kind(i))
                    .eq([WORD, WORD, WORD, PERIOD])
                && self.word_is(c.start, "CLASS")
                && self.word_is(c.start + 2, "IMPLEMENTATION"))
            {
                return None;
            }
            let name = self.text(c.start + 1).to_ascii_lowercase();
            let file = self.file();
            let mut opens = file
                .class_definitions
                .get(&name)?
                .iter()
                .copied()
                .filter(|&k| self.opens_block(k));
            let (Some(def), None) = (opens.next(), opens.next()) else {
                return None;
            };
            (self.method_elements(def, m), false)
        } else if kinds(&[WORD, WORD, SELECTOR, WORD, PERIOD]) {
            let name = self.text(stmt.start + 1).to_ascii_lowercase();
            let m = self.text(stmt.start + 3);
            let found = self.file().interfaces.get(&name)?;
            let [only] = found.as_slice() else {
                return None;
            };
            (self.method_elements(*only, m), true)
        } else {
            return None;
        };
        let [e] = element.as_slice() else {
            return None;
        };
        // a redefinition, a handler of RAP
        if e.clone().any(|i| terms.free_is(i, "REDEFINITION")) {
            return None;
        }
        for i in e.clone() {
            if terms.free_is(i, "FOR")
                && !(i + 1 < e.end
                    && (self.word_is(i + 1, "TESTING") || self.word_is(i + 1, "EVENT")))
            {
                return None;
            }
        }
        Some((e.clone(), interface))
    }

    /// The declaration of the method whose opener is statement `opener`,
    /// when the opener is exactly `METHOD m.` and the signature is known
    /// ("Signature"); not for `METHOD i~m.`.
    pub fn method_declaration(&self, opener: usize) -> Option<MethodDeclaration> {
        if self.blocks.lead(opener) != Some("METHOD") {
            return None;
        }
        let (element, interface) = self.method_element(opener)?;
        if interface {
            return None;
        }
        let params = self.method_params(&element).0;
        Some(MethodDeclaration { element, params })
    }

    /// P's signature, when it is known: the parameters as token and type.
    fn signature(&self, opener: usize) -> Option<Vec<(usize, Ty)>> {
        match self.blocks.lead(opener)? {
            "METHOD" => {
                let (e, _) = self.method_element(opener)?;
                Some(self.method_parameters(&e).0)
            }
            "FORM" => self.form_parameters(&self.step.statements[opener]),
            _ => None,
        }
    }

    /// The parameters of a `FORM` whose parameter part is simple.
    fn form_parameters(&self, stmt: &Range<usize>) -> Option<Vec<(usize, Ty)>> {
        let terms = self.terms;
        let period = stmt.end - 1;
        let name = stmt.start + 1;
        if name >= period || terms.kind(name) != WORD {
            return None;
        }
        let mut i = name + 1;
        let mut params = Vec::new();
        // the last section seen: 1 TABLES, 2 USING, 3 CHANGING
        let mut last = 0;
        let mut in_section = false;
        let mut raising = false;
        let is_p = |i: usize| {
            terms.is_name(i)
                && !NOT_FORM_PARAMETERS
                    .iter()
                    .any(|w| self.text(i).eq_ignore_ascii_case(w))
        };
        while i < period {
            let section = ["TABLES", "USING", "CHANGING"]
                .iter()
                .position(|w| terms.free_is(i, w))
                .map(|p| p + 1);
            if let Some(s) = section {
                if s <= last || (last > 0 && !in_section) {
                    return None;
                }
                last = s;
                in_section = false;
                i += 1;
                continue;
            }
            if terms.free_is(i, "RAISING") {
                if i > stmt.start && terms.kind(i - 1) == PRAGMA {
                    return None;
                }
                raising = true;
                break;
            }
            if last == 0 {
                return None;
            }
            // a parameter
            let (p, after) = if self.word_is(i, "VALUE")
                && i + 3 < period
                && terms.kind(i + 1) == LPAREN
                && terms.glued(i + 1)
                && terms.kind(i + 2) == WORD
                && terms.glued(i + 2)
                && terms.kind(i + 3) == RPAREN
                && terms.glued(i + 3)
            {
                (i + 2, i + 4)
            } else {
                (i, i + 1)
            };
            if !is_p(p) {
                return None;
            }
            let mut next = after;
            let mut ty = Ty::Unknown;
            if next < period && terms.free_is(next, "TYPE") {
                if next + 3 < period
                    && terms.free_is(next + 1, "REF")
                    && terms.free_is(next + 2, "TO")
                    && terms.kind(next + 3) == WORD
                {
                    next += 4;
                } else if next + 1 < period && terms.kind(next + 1) == WORD {
                    ty = parameter_type(terms, next, period);
                    next += 2;
                } else {
                    return None;
                }
            } else if next + 1 < period
                && (terms.free_is(next, "LIKE") || terms.free_is(next, "STRUCTURE"))
            {
                if terms.kind(next + 1) != WORD {
                    return None;
                }
                next += 2;
            }
            params.push((p, ty));
            in_section = true;
            i = next;
        }
        if last > 0 && !in_section {
            return None;
        }
        if !raising && period > stmt.start && terms.kind(period - 1) == PRAGMA {
            return None;
        }
        Some(params)
    }

    // Condition 5 of ABAP-FIX-040 -------------------------------------

    /// Condition 5 of ABAP-FIX-040 for the method whose opener is statement
    /// `opener`: it lies in the block of `CLASS c IMPLEMENTATION.`, the
    /// file has a `CLASS c DEFINITION` that opens a block, none of the
    /// statements `CLASS c DEFINITION` holds `INHERITING`, and no token of
    /// the blocks they open is the `WORD` `word`.
    pub fn class_allows(&self, opener: usize, word: &'static str) -> bool {
        let Some(class) = self.blocks.parent(opener) else {
            return false;
        };
        if let Some(&known) = self.classes.borrow().get(&(class, word)) {
            return known;
        }
        let allowed = self.class_allows_uncached(class, word);
        self.classes.borrow_mut().insert((class, word), allowed);
        allowed
    }

    fn class_allows_uncached(&self, class: usize, word: &str) -> bool {
        let (step, terms) = (self.step, self.terms);
        let c = &step.statements[class];
        if !(c.len() == 4
            && c.clone()
                .map(|i| terms.kind(i))
                .eq([WORD, WORD, WORD, PERIOD])
            && self.word_is(c.start, "CLASS")
            && self.word_is(c.start + 2, "IMPLEMENTATION"))
        {
            return false;
        }
        let name = self.text(c.start + 1).to_ascii_lowercase();
        let Some(definitions) = self.file().class_definitions.get(&name) else {
            return false;
        };
        let opening: Vec<usize> = definitions
            .iter()
            .copied()
            .filter(|&k| self.opens_block(k))
            .collect();
        if opening.is_empty() {
            return false;
        }
        if definitions.iter().any(|&k| {
            step.statements[k]
                .clone()
                .any(|i| terms.free_is(i, "INHERITING"))
        }) {
            return false;
        }
        !opening.iter().any(|&k| {
            let closer = self.blocks.closer(k).unwrap_or(step.statements.len() - 1);
            step.statements[k..=closer]
                .iter()
                .any(|s| s.clone().any(|i| self.word_is(i, word)))
        })
    }

    // A procedure ------------------------------------------------------

    fn build(&self, opener: usize) -> Proc {
        let (step, terms, blocks) = (self.step, self.terms, self.blocks);
        let closer = blocks.closer(opener).unwrap_or(step.statements.len());
        let statements = opener + 1..closer;
        let mut entries: Vec<Entry> = Vec::new();
        let mut how: Vec<How> = Vec::new();
        let mut readable = true;
        let mut closed = true;

        // 4. the parameters
        let signature = self.signature(opener);
        if let Some(params) = &signature {
            for &(i, ty) in params {
                entries.push(Entry {
                    name: strip_bang(self.text(i)).to_ascii_lowercase(),
                    kind: Kind::Parameter,
                    stmt: opener,
                    ty: Ty::Unknown,
                    token: i,
                    extent: i..i + 1,
                    declaration: false,
                });
                how.push(How::Known(ty));
            }
        }

        let mut level = 0i32;
        // the entry of the `BEGIN OF` group at level 0 that is open
        let mut open_group: Option<usize> = None;
        for k in statements {
            let stmt = &step.statements[k];
            let lead = blocks.lead(k);
            if matches!(
                lead,
                Some("TEST-SEAM" | "ENHANCEMENT-POINT" | "ENHANCEMENT-SECTION" | "ENHANCEMENT")
            ) {
                closed = false;
            }
            // 1. declaration statements
            if let Some(word) = lead.filter(|w| DECLARATIONS.contains(w))
                && let Some(lead_token) = lead_at(step, stmt)
            {
                for e in all_elements(terms, stmt, lead_token) {
                    // an empty element has no first token to read
                    if e.is_empty() {
                        readable = false;
                        continue;
                    }
                    if level < 0 {
                        readable = false;
                    }
                    // the level of the elements behind it moves by the
                    // `BEGIN OF` and `END OF` anywhere in it, outside brackets
                    // ("Entries", item 1)
                    let moves = balance(step, &e);
                    if is_pair(step, e.start, "BEGIN") {
                        if level == 0 {
                            match self.begin_name(&e).filter(|&n| terms.kind(n) == WORD) {
                                Some(n) => {
                                    open_group = Some(entries.len());
                                    entries.push(Entry {
                                        name: strip_bang(self.text(n)).to_ascii_lowercase(),
                                        kind: declaration_kind(word),
                                        stmt: k,
                                        ty: Ty::Unknown,
                                        token: n,
                                        extent: e.clone(),
                                        declaration: true,
                                    });
                                    how.push(How::Unknown);
                                }
                                None => readable = false,
                            }
                        }
                    } else if is_pair(step, e.start, "END") {
                        // an `END OF` without its `BEGIN OF` in P: not
                        // readable (wider than the specification, which
                        // reads the element after it)
                        if level == 0 {
                            readable = false;
                        }
                        if level + moves == 0
                            && let Some(g) = open_group.take()
                        {
                            entries[g].extent.end = e.end;
                        }
                    } else if level == 0 {
                        let first = e.start;
                        let ok = terms.kind(first) == WORD
                            && (word != "FIELD-SYMBOLS" || self.text(first).starts_with('<'));
                        if ok {
                            entries.push(Entry {
                                name: strip_bang(self.text(first)).to_ascii_lowercase(),
                                kind: declaration_kind(word),
                                stmt: k,
                                ty: Ty::Unknown,
                                token: first,
                                extent: e.clone(),
                                declaration: true,
                            });
                            how.push(
                                if matches!(word, "DATA" | "STATICS" | "CONSTANTS" | "RANGES") {
                                    How::Element(e.clone())
                                } else {
                                    How::Unknown
                                },
                            );
                        } else {
                            readable = false;
                        }
                    }
                    level += moves;
                }
            }
            // 2. inline declarations, and 3. expression names
            for i in stmt.clone() {
                if terms.kind(i) != WORD {
                    continue;
                }
                if inline_declaration(terms, i, stmt.end).is_some() {
                    entries.push(Entry {
                        name: strip_bang(self.text(i + 2)).to_ascii_lowercase(),
                        kind: Kind::Variable,
                        stmt: k,
                        ty: Ty::Unknown,
                        token: i + 2,
                        extent: i..i + 4,
                        declaration: false,
                    });
                    how.push(if i == stmt.start {
                        How::Inline(i)
                    } else {
                        How::Unknown
                    });
                } else if self.word_is(i, "FIELD-SYMBOL")
                    && i + 3 < stmt.end
                    && terms.kind(i + 1) == LPAREN
                    && terms.kind(i + 2) == WORD
                    && terms.kind(i + 3) == RPAREN
                    && (i + 1..=i + 3).all(|j| terms.glued(j))
                    && self.text(i + 2).starts_with('<')
                {
                    entries.push(Entry {
                        name: strip_bang(self.text(i + 2)).to_ascii_lowercase(),
                        kind: Kind::FieldSymbol,
                        stmt: k,
                        ty: Ty::Unknown,
                        token: i + 2,
                        extent: i..i + 4,
                        declaration: false,
                    });
                    how.push(How::Unknown);
                }
            }
            for i in self.expression_names(stmt) {
                entries.push(Entry {
                    name: strip_bang(self.text(i)).to_ascii_lowercase(),
                    kind: Kind::ExpressionName,
                    stmt: k,
                    ty: Ty::Unknown,
                    token: i,
                    extent: i..i + 1,
                    declaration: false,
                });
                how.push(How::Unknown);
            }
        }

        let mut data_objects: HashMap<String, Vec<usize>> = HashMap::new();
        let mut names = HashSet::new();
        for (n, e) in entries.iter().enumerate() {
            names.insert(e.name.clone());
            if e.is_data_object() {
                data_objects.entry(e.name.clone()).or_default().push(n);
            }
        }

        // "Closed", 1 to 4
        let file = self.file();
        let hides_data = data_objects.keys().any(|n| n == "data" || n == "final");
        if hides_data || file.data_or_final {
            readable = false;
        }
        let closed = closed && readable && !file.define && !file.include;

        // the types
        for n in 0..entries.len() {
            let ty = match &how[n] {
                How::Unknown => Ty::Unknown,
                How::Known(ty) => *ty,
                How::Element(e) => self.element_type(e, n, &entries, &data_objects),
                How::Inline(i) => {
                    if readable && signature.is_some() {
                        self.inline_type(*i)
                    } else {
                        Ty::Unknown
                    }
                }
            };
            entries[n].ty = ty;
        }

        Proc {
            entries,
            data_objects,
            names,
            signature_known: signature.is_some(),
            closed,
        }
    }

    /// The names of `FOR`, `GROUPS`, `INDEX INTO`, `LET` and `INIT` in a
    /// statement ("Entries", 3), as token indices.
    fn expression_names(&self, stmt: &Range<usize>) -> Vec<usize> {
        let terms = self.terms;
        let mut out = Vec::new();
        for i in stmt.clone() {
            if terms.kind(i) != WORD {
                continue;
            }
            let word = |j: usize, w: &str| j < stmt.end && terms.free_is(j, w);
            let is_word = |j: usize| j < stmt.end && terms.kind(j) == WORD;
            if word(i, "FOR") || word(i, "GROUPS") {
                if is_word(i + 1) {
                    out.push(i + 1);
                }
                if word(i, "GROUPS") && word(i + 2, "OF") && is_word(i + 3) {
                    out.push(i + 3);
                }
            } else if word(i, "INDEX") && word(i + 1, "INTO") && is_word(i + 2) {
                out.push(i + 2);
            } else if word(i, "LET") || word(i, "INIT") {
                let mut depth = 0u32;
                let mut j = i + 1;
                while j < stmt.end {
                    if terms.nested_open(j) {
                        j = terms.skip_nested(j, stmt.end);
                        continue;
                    }
                    match terms.kind(j) {
                        LPAREN => depth += 1,
                        RPAREN if depth > 0 => depth -= 1,
                        RPAREN | RBRACKET | RBRACE | TEMPLATE_MIDDLE | TEMPLATE_TAIL | PERIOD => {
                            break;
                        }
                        WORD if depth == 0 => {
                            if word(j, "IN") || word(j, "FOR") || word(j, "NEXT") {
                                break;
                            }
                            if !terms.glued(j) && word(j + 1, "=") {
                                out.push(j);
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
            }
        }
        out
    }

    /// The type of a declaration element ("Type").
    fn element_type(
        &self,
        e: &Range<usize>,
        n: usize,
        entries: &[Entry],
        data_objects: &HashMap<String, Vec<usize>>,
    ) -> Ty {
        let terms = self.terms;
        let mut from = e.start + 1;
        let mut length_bracket = false;
        if from < e.end && terms.kind(from) == LPAREN && terms.glued(from) {
            match terms.matching_close(from) {
                Some(close) if close < e.end => {
                    from = close + 1;
                    length_bracket = true;
                }
                _ => return Ty::Unknown,
            }
        }
        let to = terms
            .at_depth_0(from..e.end)
            .into_iter()
            .find(|&i| terms.free_is(i, "VALUE") || terms.free_is(i, "READ-ONLY"))
            .unwrap_or(e.end);
        let r = from..to;
        let free = |i: usize, w: &str| terms.free_is(i, w);
        let word =
            |i: usize, w: &str| terms.kind(i) == WORD && self.text(i).eq_ignore_ascii_case(w);
        match r.len() {
            0 => Ty::C,
            2 if free(r.start, "LENGTH") => Ty::C,
            2 if free(r.start, "TYPE") && word(r.start + 1, "string") && !length_bracket => {
                Ty::String
            }
            2 if free(r.start, "TYPE") && word(r.start + 1, "c") => Ty::C,
            4 if free(r.start, "TYPE") && word(r.start + 1, "c") && free(r.start + 2, "LENGTH") => {
                Ty::C
            }
            2 if free(r.start, "LIKE") && terms.kind(r.start + 1) == WORD => {
                let y = self.text(r.start + 1);
                if y.contains('-') {
                    return Ty::Unknown;
                }
                let Some([only]) = data_objects.get(&y.to_ascii_lowercase()).map(Vec::as_slice)
                else {
                    return Ty::Unknown;
                };
                let y = &entries[*only];
                let usable = matches!(
                    y.kind,
                    Kind::Variable | Kind::Static | Kind::Constant | Kind::Parameter
                );
                let before = y.kind == Kind::Parameter || y.stmt < entries[n].stmt;
                if usable && before && *only < n {
                    y.ty
                } else {
                    Ty::Unknown
                }
            }
            _ => Ty::Unknown,
        }
    }

    /// The type of an inline declaration `DATA(x) = …` that starts its
    /// statement at the token `i` ("Type").
    fn inline_type(&self, i: usize) -> Ty {
        let terms = self.terms;
        let Some(k) = self.step.statement_of(origami_syntax::TokenIndex(i as u32)) else {
            return Ty::Unknown;
        };
        let stmt = &self.step.statements[k];
        if !terms.free_is(i + 4, "=") {
            return Ty::Unknown;
        }
        let tail = tail_start(terms, stmt);
        let r = i + 5..tail;
        if r.is_empty() {
            return Ty::Unknown;
        }
        if r.len() == 1 {
            match terms.kind(r.start) {
                STRING_LITERAL | TEMPLATE_FULL => return Ty::String,
                CHAR_LITERAL => return Ty::C,
                _ => {}
            }
        }
        if terms.kind(r.start) == TEMPLATE_HEAD && terms.matching_close(r.start) == Some(r.end - 1)
        {
            return Ty::String;
        }
        if terms
            .at_depth_0(r)
            .into_iter()
            .any(|j| terms.free_is(j, "&&"))
        {
            return Ty::String;
        }
        Ty::Unknown
    }
}

/// The chain elements of a declaration ("Local variable"): the token
/// ranges after the lead word at `lead`, or after a colon directly behind
/// it, up to the next `COMMA` at depth 0 or the period; empty ones included.
fn all_elements(terms: &Terms, stmt: &Range<usize>, lead: usize) -> Vec<Range<usize>> {
    let period = stmt.end - 1;
    let mut from = lead + 1;
    if from < period && terms.kind(from) == COLON {
        from += 1;
    }
    let mut out = Vec::new();
    let mut start = from;
    for j in terms.at_depth_0(from..period) {
        if terms.kind(j) == COMMA {
            out.push(start..j);
            start = j + 1;
        }
    }
    out.push(start..period);
    out
}

fn declaration_kind(lead: &str) -> Kind {
    match lead {
        "STATICS" => Kind::Static,
        "CONSTANTS" => Kind::Constant,
        "FIELD-SYMBOLS" => Kind::FieldSymbol,
        "TYPES" => Kind::Type,
        _ => Kind::Variable,
    }
}

/// The type of a parameter whose `TYPE` stands at `at` ("Type"), `limit`
/// the end of what is read.
fn parameter_type(terms: &Terms, at: usize, limit: usize) -> Ty {
    if at + 1 < limit && terms.free_is(at, "TYPE") && terms.kind(at + 1) == WORD {
        let t = terms.text(at + 1);
        if t.eq_ignore_ascii_case("string") {
            return Ty::String;
        }
        if t.eq_ignore_ascii_case("c") {
            return Ty::C;
        }
        if t.eq_ignore_ascii_case("csequence") {
            return Ty::Csequence;
        }
    }
    Ty::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The statement index behind every statement of the test sources.
    const END: usize = 1000;

    /// Builds E5 for `src` and runs `f` on the procedure of the first
    /// `METHOD`, `FORM` or `FUNCTION`; that procedure is built once.
    fn with_proc<R>(src: &str, f: impl FnOnce(&Proc) -> R) -> R {
        let step = Step::new(src.to_string()).unwrap();
        let terms = Terms::new(&step);
        let blocks = Blocks::new(&step, &terms);
        let locals = Locals::new(&step, &terms, &blocks);
        let opener = (0..step.statements.len())
            .find(|&k| matches!(blocks.lead(k), Some("METHOD" | "FORM" | "FUNCTION")))
            .unwrap();
        let p = locals.procedure(opener);
        let again = locals.procedure(opener);
        assert!(Rc::ptr_eq(&p, &again));
        assert_eq!(locals.builds(), 1);
        f(&p)
    }

    fn form(body: &str) -> String {
        format!("FORM f.\n{body}ENDFORM.\n")
    }

    fn look(p: &Proc, name: &str) -> Option<(Kind, Ty)> {
        p.resolve(name, END).map(|e| (e.kind, e.ty))
    }

    #[test]
    fn declarations_and_their_types() {
        with_proc(
            &form(
                "DATA lv_s TYPE string.\nDATA lv_c TYPE c LENGTH 10.\nDATA lv_d(5).\nDATA lv_e LENGTH 3.\nDATA lv_f TYPE c.\nDATA lv_g.\nDATA lv_i TYPE i.\nDATA lv_v TYPE string VALUE `a`.\nDATA lv_l LIKE lv_s.\nDATA lv_m LIKE lv_l.\nDATA lv_n(3) TYPE string.\nDATA lv_o TYPE string READ-ONLY.\nSTATICS st TYPE string.\nCONSTANTS gc_k TYPE string VALUE `k`.\nFIELD-SYMBOLS <fs> TYPE string.\nTYPES ty TYPE string.\nRANGES r FOR zz.\nx = 1.\n",
            ),
            |p| {
                assert!(p.signature_known && p.closed);
                assert_eq!(look(p, "lv_s"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "LV_C"), Some((Kind::Variable, Ty::C)));
                assert_eq!(look(p, "lv_d"), Some((Kind::Variable, Ty::C)));
                assert_eq!(look(p, "lv_e"), Some((Kind::Variable, Ty::C)));
                assert_eq!(look(p, "lv_f"), Some((Kind::Variable, Ty::C)));
                assert_eq!(look(p, "lv_g"), Some((Kind::Variable, Ty::C)));
                assert_eq!(look(p, "lv_i"), Some((Kind::Variable, Ty::Unknown)));
                assert_eq!(look(p, "lv_v"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "lv_l"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "lv_m"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "lv_n"), Some((Kind::Variable, Ty::Unknown)));
                assert_eq!(look(p, "lv_o"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "st"), Some((Kind::Static, Ty::String)));
                assert_eq!(look(p, "gc_k"), Some((Kind::Constant, Ty::String)));
                assert_eq!(look(p, "<fs>"), Some((Kind::FieldSymbol, Ty::Unknown)));
                assert_eq!(look(p, "r"), Some((Kind::Variable, Ty::Unknown)));
                // a type is no data object, but it is a name
                assert_eq!(look(p, "ty"), None);
                assert!(p.has_name("TY") && p.has_name("lv_s") && !p.has_name("qq"));
            },
        );
    }

    #[test]
    fn resolution_needs_the_declaration_in_front() {
        // 0 FORM, 1 DATA a, 2 DATA b, 3 x = 1.
        with_proc(
            &form("DATA a TYPE string.\nDATA b TYPE string.\nx = 1.\n"),
            |p| {
                assert!(p.resolve("a", 1).is_none());
                assert!(p.resolve("a", 2).is_some());
                assert!(p.resolve("b", 2).is_none());
                assert!(p.resolve("b", 3).is_some());
                assert!(p.resolve("c", 3).is_none());
            },
        );
        // a type is no second entry of the name, an inline declaration is
        with_proc(
            &form("DATA a TYPE string.\nTYPES a TYPE i.\nx = 1.\n"),
            |p| {
                assert_eq!(look(p, "a"), Some((Kind::Variable, Ty::String)));
            },
        );
        with_proc(
            &form("DATA a TYPE string.\nDATA(a) = `x`.\nx = 1.\n"),
            |p| {
                assert_eq!(look(p, "a"), None);
                assert!(p.has_name("a"));
            },
        );
    }

    #[test]
    fn like_needs_one_earlier_entry() {
        // in the same chain statement, of a later one, of a component
        with_proc(
            &form(
                "DATA: a TYPE string, b LIKE a.\nDATA c LIKE d.\nDATA d TYPE string.\nDATA e LIKE ls_x-y.\nDATA f LIKE d-x.\nx = 1.\n",
            ),
            |p| {
                for name in ["b", "c", "e", "f"] {
                    assert_eq!(look(p, name), Some((Kind::Variable, Ty::Unknown)), "{name}");
                }
            },
        );
        // of a name that two entries have
        with_proc(
            &form("DATA a TYPE string.\nDATA(a) = `x`.\nDATA b LIKE a.\nx = 1.\n"),
            |p| assert_eq!(look(p, "b"), Some((Kind::Variable, Ty::Unknown))),
        );
        // of a constant, a static, a parameter and an inline declaration
        let src = "FORM f USING p TYPE string.\nCONSTANTS k TYPE string VALUE `a`.\nSTATICS s TYPE c LENGTH 2.\nDATA(i) = `a`.\nDATA a LIKE k.\nDATA b LIKE s.\nDATA c LIKE p.\nDATA d LIKE i.\nFIELD-SYMBOLS <f> TYPE string.\nDATA e LIKE <f>.\nx = 1.\nENDFORM.\n";
        with_proc(src, |p| {
            assert_eq!(look(p, "a"), Some((Kind::Variable, Ty::String)));
            assert_eq!(look(p, "b"), Some((Kind::Variable, Ty::C)));
            assert_eq!(look(p, "c"), Some((Kind::Variable, Ty::String)));
            assert_eq!(look(p, "d"), Some((Kind::Variable, Ty::String)));
            assert_eq!(look(p, "e"), Some((Kind::Variable, Ty::Unknown)));
        });
    }

    #[test]
    fn structures_and_levels() {
        with_proc(
            &form(
                "DATA: BEGIN OF s,\n a TYPE string,\n BEGIN OF t,\n b TYPE string,\n END OF t,\n END OF s.\nDATA u TYPE string.\nTYPES: BEGIN OF ty,\n c TYPE i,\n END OF ty.\nDATA BEGIN OF v.\nINCLUDE TYPE ty.\nDATA END OF v.\nx = 1.\n",
            ),
            |p| {
                assert!(p.closed);
                assert_eq!(look(p, "s"), Some((Kind::Variable, Ty::Unknown)));
                assert_eq!(look(p, "u"), Some((Kind::Variable, Ty::String)));
                assert_eq!(look(p, "v"), Some((Kind::Variable, Ty::Unknown)));
                for component in ["a", "t", "b", "c"] {
                    assert!(!p.has_name(component), "{component}");
                }
                assert!(p.has_name("ty"));
            },
        );
        // a declaration that does not start with the token it needs
        for body in [
            "DATA ##NEEDED a TYPE i.\nx = 1.\n",
            "FIELD-SYMBOLS a TYPE i.\nx = 1.\n",
            "DATA 'a' TYPE i.\nx = 1.\n",
            // an element without tokens
            "DATA: a TYPE i, , b TYPE i.\nx = 1.\n",
            "DATA: , a TYPE i.\nx = 1.\n",
            "DATA: a TYPE i, .\nx = 1.\n",
        ] {
            with_proc(&form(body), |p| assert!(!p.closed, "{body}"));
        }
    }

    #[test]
    fn inline_declarations() {
        let src = form(
            "DATA(a) = `x`.\nDATA(b) = 'x'.\nDATA(c) = |{ a }|.\nDATA(d) = a && b.\nDATA(e) = 1.\nDATA(f) = lines( t ).\nDATA(g) = |a| && |b|.\nFINAL(h) = `x`.\nDATA(i) = 'x' ##A.\nDATA(j) = |a{ a }b{ b }c|.\nDATA(k) = 'x'(001).\nDATA(l) = VALUE string( ).\nx = t[ 1 ].\nFIELD-SYMBOL(<m>) = x.\nLOOP AT t INTO DATA(n).\nENDLOOP.\n##A DATA(o) = `x`.\n",
        );
        with_proc(&src, |p| {
            assert!(p.signature_known && p.closed);
            let ty = |n: &str| look(p, n);
            assert_eq!(ty("a"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("b"), Some((Kind::Variable, Ty::C)));
            assert_eq!(ty("c"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("d"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("e"), Some((Kind::Variable, Ty::Unknown)));
            assert_eq!(ty("f"), Some((Kind::Variable, Ty::Unknown)));
            assert_eq!(ty("g"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("h"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("i"), Some((Kind::Variable, Ty::C)));
            assert_eq!(ty("j"), Some((Kind::Variable, Ty::String)));
            assert_eq!(ty("k"), Some((Kind::Variable, Ty::Unknown)));
            assert_eq!(ty("l"), Some((Kind::Variable, Ty::Unknown)));
            assert_eq!(ty("<m>"), Some((Kind::FieldSymbol, Ty::Unknown)));
            assert_eq!(ty("n"), Some((Kind::Variable, Ty::Unknown)));
            assert_eq!(ty("o"), Some((Kind::Variable, Ty::Unknown)));
        });
        // without a known signature, or in a procedure that is not readable
        // the type of an inline declaration is unknown
        for src in [
            "FUNCTION z_f.\nDATA(a) = `x`.\nENDFUNCTION.\n".to_string(),
            "FORM f USING p TYPE STANDARD TABLE.\nDATA(a) = `x`.\nENDFORM.\n".to_string(),
            form("DATA data TYPE i.\nDATA(a) = `x`.\n"),
            format!("DATA final TYPE i.\n{}", form("DATA(a) = `x`.\n")),
        ] {
            with_proc(&src, |p| {
                assert_eq!(look(p, "a"), Some((Kind::Variable, Ty::Unknown)), "{src}");
            });
        }
    }

    #[test]
    fn expression_names() {
        let src = form(
            "x = VALUE #( FOR i = 0 THEN i + 1 UNTIL i > 3 ( i ) ).\nx = REDUCE #( INIT s = 0 n = 1 FOR w IN t NEXT s = s + w ).\nx = COND #( LET q = 1 r = 2 IN WHEN q = 1 THEN 2 ).\nx = VALUE #( FOR GROUPS g OF wa IN t GROUP BY wa-a ( g ) ).\nx = VALUE #( FOR ls IN t INDEX INTO idx ( idx ) ).\nx = foo( a = 1 ).\n",
        );
        with_proc(&src, |p| {
            for name in [
                "i", "s", "n", "w", "q", "r", "g", "wa", "ls", "idx", "groups",
            ] {
                let e = p.entries.iter().find(|e| e.name == name);
                assert_eq!(e.map(|e| e.kind), Some(Kind::ExpressionName), "{name}");
            }
            // the second `s` of `NEXT s = s + w` is no declaration, nor is
            // an argument
            assert_eq!(p.entries.iter().filter(|e| e.name == "s").count(), 1);
            assert_eq!(p.entries.iter().filter(|e| e.name == "i").count(), 1);
            assert!(!p.has_name("a") && !p.has_name("t") && !p.has_name("x"));
        });
        // the reading is wide: SET HANDLER ... FOR lo gives an entry
        with_proc(&form("SET HANDLER h FOR lo.\nx = 1.\n"), |p| {
            assert!(p.has_name("lo"));
        });
    }

    type Params = Option<Vec<(String, Ty)>>;

    /// The parameters of the first procedure of `src`, sorted, when its
    /// signature is known.
    fn parameters(src: &str) -> Params {
        with_proc(src, |p| {
            p.signature_known.then(|| {
                let mut v: Vec<(String, Ty)> = p
                    .entries
                    .iter()
                    .filter(|e| e.kind == Kind::Parameter)
                    .map(|e| (e.name.clone(), e.ty))
                    .collect();
                v.sort();
                v
            })
        })
    }

    fn s(n: &str, t: Ty) -> (String, Ty) {
        (n.to_string(), t)
    }

    #[test]
    fn method_signatures() {
        let class = |def: &str| {
            format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n    x = 1.\n  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        let params = |def: &str| parameters(&class(def));
        assert_eq!(params("METHODS m."), Some(vec![]));
        assert_eq!(
            params(
                "METHODS m IMPORTING iv_a TYPE string iv_b TYPE c iv_c TYPE csequence iv_d TYPE i iv_e LIKE iv_a EXPORTING ev_f TYPE string CHANGING cv_g TYPE c RETURNING VALUE(rv_h) TYPE string RAISING cx_x."
            ),
            Some(vec![
                s("cv_g", Ty::C),
                s("ev_f", Ty::String),
                s("iv_a", Ty::String),
                s("iv_b", Ty::C),
                s("iv_c", Ty::Csequence),
                s("iv_d", Ty::Unknown),
                s("iv_e", Ty::Unknown),
                s("rv_h", Ty::String),
            ])
        );
        assert_eq!(
            params(
                "METHODS m IMPORTING VALUE( iv_a ) TYPE string REFERENCE(iv_b) TYPE csequence !iv_c TYPE string DEFAULT `x` OPTIONAL iv_d TYPE REF TO string."
            ),
            Some(vec![
                s("iv_a", Ty::String),
                s("iv_b", Ty::Csequence),
                s("iv_c", Ty::String),
                s("iv_d", Ty::Unknown),
            ])
        );
        // a word of another section or after RAISING is no parameter
        assert_eq!(
            params("METHODS m RAISING cx_x EXCEPTIONS a b."),
            Some(vec![])
        );
        // an event handler lists its parameters without a type
        assert_eq!(
            params("METHODS m FOR EVENT clicked OF lcl_b IMPORTING sender e_x."),
            Some(vec![s("e_x", Ty::Unknown), s("sender", Ty::Unknown)])
        );
        assert_eq!(params("METHODS m FOR TESTING RAISING cx_x."), Some(vec![]));
        // unknown: a redefinition, the handlers of RAP, a method twice, none
        for def in [
            "METHODS m REDEFINITION.",
            "METHODS m FOR READ IMPORTING keys FOR READ x RESULT result.",
            "METHODS m FOR VALIDATE ON SAVE IMPORTING keys FOR x~y.",
            "METHODS m. METHODS m.",
            "METHODS n.",
        ] {
            assert_eq!(params(def), None, "{def}");
        }
        // the implementation is not exactly `CLASS c IMPLEMENTATION.`
        let source = class("METHODS m.")
            .replace("CLASS lcl IMPLEMENTATION.", "CLASS lcl IMPLEMENTATION ##A.");
        assert_eq!(parameters(&source), None);
        let source = class("METHODS m.").replace("METHOD m.", "METHOD m ##A.");
        assert_eq!(parameters(&source), None);
        // a deferred definition is no second definition
        let source = format!("CLASS lcl DEFINITION DEFERRED.\n{}", class("METHODS m."));
        assert_eq!(parameters(&source), Some(vec![]));
        // an interface method
        let source = "INTERFACE zif_x.\n  METHODS run IMPORTING iv TYPE string.\nENDINTERFACE.\nCLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n    x = 1.\n  ENDMETHOD.\nENDCLASS.\n";
        assert_eq!(parameters(source), Some(vec![s("iv", Ty::String)]));
        assert_eq!(parameters(&source.replace("zif_x~run", "zif_y~run")), None);
        // a function module has none
        assert_eq!(parameters("FUNCTION z.\nx = 1.\nENDFUNCTION.\n"), None);
    }

    #[test]
    fn form_signatures() {
        let known = |parameters_of_form: &str| {
            parameters(&format!("FORM f{parameters_of_form}.\nx = 1.\nENDFORM.\n"))
        };
        assert_eq!(known(""), Some(vec![]));
        assert_eq!(
            known(
                " TABLES t STRUCTURE s USING a TYPE string VALUE(b) TYPE c c LIKE a d TYPE REF TO x e CHANGING VALUE(g) f TYPE csequence RAISING cx"
            ),
            Some(vec![
                s("a", Ty::String),
                s("b", Ty::C),
                s("c", Ty::Unknown),
                s("d", Ty::Unknown),
                s("e", Ty::Unknown),
                s("f", Ty::Csequence),
                s("g", Ty::Unknown),
                s("t", Ty::Unknown),
            ])
        );
        for not_simple in [
            " USING a CHANGING b USING c",
            " CHANGING a USING b",
            " USING a USING b",
            " USING",
            " USING a TABLES b",
            " USING a TYPE",
            " USING a TYPE REF TO",
            " USING a TYPE STANDARD TABLE",
            " USING a DEFAULT 1",
            " USING a OPTIONAL",
            " USING a ##X",
            " USING a ##X RAISING cx",
            " a",
            " USING 1",
            " USING a LIKE",
            " USING a STRUCTURE",
        ] {
            assert_eq!(known(not_simple), None, "{not_simple}");
        }
        // a word `data` or `final` of a form, not after a type
        assert!(!with_proc("FORM f USING data TYPE i.\nENDFORM.\n", |p| p.closed));
        assert!(with_proc("FORM f USING p TYPE data.\nENDFORM.\n", |p| p.closed));
        assert!(!with_proc("FORM final.\nENDFORM.\n", |p| p.closed));
    }

    #[test]
    fn what_closes_a_procedure() {
        let body = "x = 1.\n";
        let closed = |src: &str| with_proc(src, |p| p.closed);
        assert!(closed(&form(body)));
        // 1. a macro anywhere in the file
        let define = "DEFINE m.\n x = 1.\nEND-OF-DEFINITION.\n";
        assert!(!closed(&format!("{}{define}", form(body))));
        assert!(!closed(&format!("{define}{}", form(body))));
        // 2. an include that is no `INCLUDE TYPE` or `INCLUDE STRUCTURE`
        assert!(!closed(&format!("INCLUDE zinc.\n{}", form(body))));
        assert!(!closed(&format!("{}INCLUDE zinc.\n", form(body))));
        assert!(!closed(&format!("INCLUDE: zinc.\n{}", form(body))));
        assert!(closed(&form(
            "DATA BEGIN OF s.\nINCLUDE TYPE ty.\nINCLUDE STRUCTURE zs.\nDATA END OF s.\nx = 1.\n"
        )));
        // 3. a test seam or an enhancement in the procedure, not elsewhere
        for s in [
            "TEST-SEAM a.\nEND-TEST-SEAM.\n",
            "ENHANCEMENT-POINT ep SPOTS z.\n",
            "ENHANCEMENT-SECTION ep SPOTS z.\nEND-ENHANCEMENT-SECTION.\n",
            "ENHANCEMENT 1 z.\nENDENHANCEMENT.\n",
        ] {
            assert!(!closed(&form(&format!("{body}{s}"))), "{s}");
        }
        let seam = "FORM g.\nTEST-SEAM a.\nEND-TEST-SEAM.\nENDFORM.\n";
        assert!(closed(&format!("{}{seam}", form(body))));
        // 4. the names `data` and `final`
        assert!(!closed(&form("DATA data TYPE i.\nx = 1.\n")));
        assert!(!closed(&form("CONSTANTS FINAL TYPE i VALUE 1.\nx = 1.\n")));
        assert!(!closed(&form("x = VALUE #( FOR data IN t ( data ) ).\n")));
        assert!(!closed(&form(
            "DATA: BEGIN OF data, a TYPE i, END OF data.\n"
        )));
        assert!(!closed(&format!("DATA data TYPE i.\n{}", form(body))));
        assert!(!closed(&format!(
            "CLASS-DATA final TYPE i.\n{}",
            form(body)
        )));
        assert!(!closed(&format!(
            "DATA: BEGIN OF s, data TYPE i, END OF s.\n{}",
            form(body)
        )));
        let class = |def: &str| {
            format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\n{}",
                form(body)
            )
        };
        assert!(!closed(&class("METHODS m IMPORTING data TYPE i.")));
        assert!(!closed(&class(
            "CLASS-METHODS m EXPORTING VALUE(final) TYPE i."
        )));
        assert!(!closed(&class(
            "METHODS m FOR EVENT e OF c IMPORTING data."
        )));
        assert!(!closed(&class(
            "METHODS m FOR READ IMPORTING data FOR READ x RESULT y."
        )));
        assert!(closed(&class("METHODS m IMPORTING datum TYPE i.")));
        assert!(closed(&class("METHODS m IMPORTING a TYPE data.")));
        assert!(closed(&class("METHODS data.")));
    }

    /// A procedure builds once, however many statements ask for it, and
    /// in time that grows with its length.
    #[test]
    fn a_procedure_is_built_once_and_in_linear_time() {
        fn time(n: usize) -> (std::time::Duration, usize) {
            let mut src = String::from("FORM f.\n  DATA lv_t TYPE string.\n");
            for i in 0..n {
                src.push_str(&format!("  DATA(lv_{i}) = `a`.\n  lv_t = lv_{i}.\n"));
            }
            src.push_str("ENDFORM.\n");
            let step = Step::new(src).unwrap();
            let terms = Terms::new(&step);
            let blocks = Blocks::new(&step, &terms);
            let locals = Locals::new(&step, &terms, &blocks);
            let start = std::time::Instant::now();
            let mut found = 0;
            for k in 0..step.statements.len() {
                if let Some(opener) = blocks.procedure(k) {
                    let p = locals.procedure(opener);
                    found += usize::from(p.resolve("lv_t", k).is_some());
                    found += usize::from(!p.has_name("me"));
                }
            }
            assert_eq!(locals.builds(), 1);
            (start.elapsed(), found)
        }
        let (small, _) = time(2_500);
        let (large, found) = time(10_000);
        assert!(found > 0);
        // four times the statements: well below sixteen times the time
        assert!(
            large < small * 12 + std::time::Duration::from_millis(50),
            "{small:?} for 2,500 and {large:?} for 10,000 declarations"
        );
    }

    /// The three rules on one method of several thousand lines with many
    /// candidates: E5 is built once per rule call, so the time grows with the
    /// length of the method, not with its square.
    #[test]
    fn the_rules_take_linear_time_in_a_large_procedure() {
        use crate::rules::{abap_fix_040, abap_fix_041, abap_fix_042};
        fn source(n: usize) -> String {
            let mut src = String::from(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING iv TYPE string.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n    DATA lv_s TYPE string.\n    DATA lv_c TYPE c LENGTH 10.\n",
            );
            for i in 0..n {
                src.push_str(&format!(
                    "    DATA(lv_{i}) = `a`.\n    CONDENSE lv_s.\n    TRANSLATE lv_c TO UPPER CASE.\n    me->mv_a = me->mv_b + lv_{i}.\n    lv_s = |{{ lv_{i} }}|.\n"
                ));
            }
            src.push_str("  ENDMETHOD.\nENDCLASS.\n");
            src
        }
        fn time(n: usize) -> (std::time::Duration, [usize; 3]) {
            let step = Step::new(source(n)).unwrap();
            let start = std::time::Instant::now();
            let counts = [
                abap_fix_040::edits(&step).len(),
                abap_fix_041::edits(&step).len(),
                abap_fix_042::edits(&step).len(),
            ];
            (start.elapsed(), counts)
        }
        let (small, _) = time(1_000);
        let (large, counts) = time(4_000);
        assert_eq!(counts, [4_000, 4_000, 8_000]);
        eprintln!("1,000 lines of candidates {small:?}, 4,000 lines {large:?}");
        // four times the statements: well below sixteen times the time
        assert!(
            large < small * 10 + std::time::Duration::from_millis(100),
            "{small:?} for 1,000 and {large:?} for 4,000 candidates of each rule"
        );
    }
}
