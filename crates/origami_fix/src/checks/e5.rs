//! Engine stage E5, "Local declarations" (docs/REWRITES.md), as the checks
//! read it: for one procedure P, the names P declares (its entries), their
//! kinds and types, P's signature, whether P is closed, its dynamic access
//! and the occurrences of its names. Only the checks use this module; the
//! rules read E5 on their own, so that a misreading on one side shows up as
//! a rejected edit instead of agreeing with itself.
//!
//! E5 is a function of a step's input and a procedure. [`file`] memoizes
//! it: once per step input for what the file holds, and once per procedure
//! opener for each procedure ([`File::procedure`]), so that the checks of n
//! edits in one procedure build it once, not n times. The memo is keyed by
//! the step's text, the input every other part of the step is lexed from.
//!
//! Where docs/REWRITES.md is ambiguous, this module takes the stricter
//! reading; each such place says so in its comment ("Reading:").

use super::context::{elements, of_after};
use super::terms::{
    Statement, free, glued, inline_declaration, kind, lead_word, name, tail, text, word_in,
};
use crate::Step;
use origami_abap::block_pairs::Role;
use origami_abap::kinds::{
    CHAR_LITERAL, LPAREN, PERIOD, RPAREN, SELECTOR, STRING_LITERAL, TEMPLATE_FULL, TEMPLATE_HEAD,
    TEMPLATE_MIDDLE, TEMPLATE_TAIL, WORD,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// The statements that insert code into P ("Closed", item 3).
const INSERTING: &[&str] = &[
    "TEST-SEAM",
    "ENHANCEMENT-POINT",
    "ENHANCEMENT-SECTION",
    "ENHANCEMENT",
];

/// The words that start or end a section of a method's parameters.
const SECTIONS: &[&str] = &[
    "IMPORTING",
    "EXPORTING",
    "CHANGING",
    "RETURNING",
    "RAISING",
    "EXCEPTIONS",
];

/// The kind of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Variable,
    Static,
    Constant,
    FieldSymbol,
    Type,
    ExpressionName,
    Parameter,
}

impl Kind {
    /// Whether entries of this kind are data-object entries: every kind but
    /// types, which are in a namespace of their own.
    pub fn data_object(self) -> bool {
        self != Kind::Type
    }
}

/// What declares an entry: the lead word of its declaration statement, the
/// form of its inline declaration, an expression, or the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Data,
    Ranges,
    Statics,
    Constants,
    FieldSymbols,
    Types,
    /// `DATA(x)`.
    InlineData,
    /// `FINAL(x)`.
    InlineFinal,
    /// `FIELD-SYMBOL(<x>)`.
    InlineFieldSymbol,
    /// A helper field of `FOR`, `LET`, `INIT`, `GROUPS`, `INDEX INTO`.
    Expression,
    Parameter,
}

/// The type of an entry as the tokens state it ("Type").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Type {
    String,
    C,
    Csequence,
    Unknown,
}

/// The section of a parameter: of a method, or `TABLES`, `USING` or
/// `CHANGING` of a `FORM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Importing,
    Exporting,
    Changing,
    Returning,
    Tables,
    Using,
}

/// A method's declaration in the file: the `METHODS` or `CLASS-METHODS`
/// statement and the chain element.
pub(super) type Declaration = (usize, Range<usize>);

/// One parameter of a known signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameter {
    /// The name in lower case, a leading `!` removed.
    pub name: String,
    /// The token of the name in the declaration (the `METHODS` element or
    /// the `FORM` statement).
    pub token: usize,
    pub section: Section,
    /// Written `VALUE(p)`.
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043")]
    pub by_value: bool,
    pub ty: Type,
}

/// One entry of P ("Entries").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// The name in lower case, a leading `!` removed.
    pub name: String,
    /// The token of the name.
    pub token: usize,
    pub kind: Kind,
    pub source: Source,
    /// The statement that declares the entry; for a parameter P's opener.
    pub statement: usize,
    /// The tokens that declare it: the chain element, the inline
    /// declaration, the expression name, the parameter's name.
    pub element: Range<usize>,
    /// For a `BEGIN OF` at level 0, from its element to the end of the
    /// element `END OF` that closes it (ABAP-FIX-044's extent); for every
    /// other entry its element.
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-044")]
    pub extent: Range<usize>,
    pub ty: Type,
}

/// E5 for one procedure P.
#[derive(Debug)]
pub(super) struct Procedure {
    /// The statements of P's opener and closer.
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub opener: usize,
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub closer: usize,
    /// `METHOD`, `FORM` or `FUNCTION`.
    pub lead: String,
    /// For a procedure in the block of `CLASS c IMPLEMENTATION.`: that
    /// statement and c in lower case.
    pub class: Option<(usize, String)>,
    /// For a method: the statement and the chain element of its `METHODS`
    /// or `CLASS-METHODS` declaration in the file, when exactly one is found
    /// (also for a redefinition or a handler, whose signature is unknown).
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043")]
    pub declaration: Option<Declaration>,
    /// The parameters of a known signature, or why it is unknown.
    pub signature: Result<Vec<Parameter>, String>,
    /// Every entry: the parameters first, then in the order of the file.
    pub entries: Vec<Entry>,
    /// `Err` with the reason when P is not readable ("Closed", item 4).
    #[allow(dead_code, reason = "read by the tests; closed holds it")]
    pub readable: Result<(), String>,
    /// `Err` with the reason when P is not closed ("Closed").
    pub closed: Result<(), String>,
    /// The first `(` of a dynamic access ("Dynamic access").
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub dynamic: Option<usize>,
    /// The `WORD`s of P that are no component, by the name they would be an
    /// occurrence of ("Occurrences").
    words: HashMap<String, Vec<usize>>,
}

/// A name as entries are compared: lower case, a leading `!` removed.
pub(super) fn key(name: &str) -> String {
    name.strip_prefix('!').unwrap_or(name).to_ascii_lowercase()
}

impl Procedure {
    /// The statements of P: those between its opener and its closer (its
    /// body).
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub fn statements(&self) -> Range<usize> {
        self.opener + 1..self.closer
    }

    /// The entries of every kind named `name`.
    pub fn named<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Entry> + 'a {
        let n = key(name);
        self.entries.iter().filter(move |e| e.name == n)
    }

    /// "Resolution (presence)": the entry the name `name` used in statement
    /// `s` of P resolves to, the only data-object entry named so, when it is
    /// a parameter or declared in a statement in front of `s`.
    pub fn resolve(&self, name: &str, s: usize) -> Option<&Entry> {
        let mut found = self.named(name).filter(|e| e.kind.data_object());
        let e = found.next()?;
        if found.next().is_some() {
            return None;
        }
        (e.kind == Kind::Parameter || e.statement < s).then_some(e)
    }

    /// "Occurrences": the `WORD`s of P outside the entry's element whose
    /// text, a leading `!` removed and cut at the first `-` or `+`, is the
    /// entry's name, and that are not glued to a selector in front of them.
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub fn occurrences(&self, e: &Entry) -> Vec<usize> {
        self.occurrences_outside(&e.name, &e.element)
    }

    /// As [`Self::occurrences`] for the name `name`, the tokens of
    /// `excluded` left out (an element, or ABAP-FIX-044's extent).
    pub fn occurrences_outside(&self, name: &str, excluded: &Range<usize>) -> Vec<usize> {
        self.words
            .get(&key(name))
            .map(|ws| {
                ws.iter()
                    .copied()
                    .filter(|k| !excluded.contains(k))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// What the file holds besides its procedures, as E5 reads it.
#[derive(Debug)]
pub(super) struct File {
    /// The step's text: the memo's key.
    text: String,
    /// The lead word of each statement.
    leads: Vec<Option<String>>,
    /// For each statement, the opener of the innermost block it lies in.
    parents: Vec<Option<usize>>,
    /// The `CLASS c DEFINITION` statements by c, in lower case.
    definitions: HashMap<String, Vec<usize>>,
    /// The `INTERFACE i` statements that open a block, by i.
    interfaces: HashMap<String, Vec<usize>>,
    /// The first `DEFINE` statement ("Closed", item 1).
    define: Option<usize>,
    /// The first `INCLUDE` statement of another file ("Closed", item 2).
    include: Option<usize>,
    /// The first token that names a chain element of a `DATA`,
    /// `CLASS-DATA`, `STATICS` or `CONSTANTS` statement or a parameter
    /// `data` or `final` ("Closed", item 4).
    data_named: Option<usize>,
    procedures: RefCell<HashMap<usize, Rc<Procedure>>>,
    classes: RefCell<HashMap<String, Rc<ClassFacts>>>,
}

/// What ABAP-FIX-040 and 041 (condition 5) read about a class c: its
/// `CLASS c DEFINITION` statements and their blocks.
#[derive(Debug)]
pub(super) struct ClassFacts {
    /// Some `CLASS c DEFINITION` opens a block.
    pub block: bool,
    /// Some `CLASS c DEFINITION` holds the free word `INHERITING`.
    pub inherits: bool,
    /// The texts of the `WORD`s in the blocks, in lower case.
    words: HashSet<String>,
}

impl ClassFacts {
    /// Whether a token of the definition's block is the `WORD` `word`, in
    /// any letter case.
    pub fn has_word(&self, word: &str) -> bool {
        self.words.contains(&word.to_ascii_lowercase())
    }
}

thread_local! {
    /// The E5 of the last step input asked for.
    static MEMO: RefCell<Option<Rc<File>>> = const { RefCell::new(None) };
    /// How often a file and a procedure were built on this thread.
    static BUILDS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// E5 for the file of `step`, built once per step input.
pub(super) fn file(step: &Step) -> Rc<File> {
    MEMO.with(|memo| {
        if let Some(f) = memo.borrow().as_ref().filter(|f| f.text == step.text) {
            return Rc::clone(f);
        }
        let f = Rc::new(File::build(step));
        *memo.borrow_mut() = Some(Rc::clone(&f));
        f
    })
}

/// How often a file and a procedure were built on this thread.
#[cfg(test)]
pub(super) fn builds() -> (usize, usize) {
    BUILDS.with(Cell::get)
}

fn count(file: usize, procedure: usize) {
    BUILDS.with(|b| {
        let (f, p) = b.get();
        b.set((f + file, p + procedure));
    });
}

/// Whether statement `s` opens a block.
fn opens(step: &Step, s: usize) -> bool {
    matches!(step.block_role(s), Some(Role::Opener(_)))
}

/// The first token of statement `s` that is not a pragma.
fn first(step: &Step, s: usize) -> usize {
    let r = &step.statements[s];
    r.clone()
        .find(|&i| kind(step, i) != origami_abap::kinds::PRAGMA)
        .unwrap_or(r.start)
}

impl File {
    fn build(step: &Step) -> File {
        count(1, 0);
        let n = step.statements.len();
        let leads: Vec<Option<String>> =
            step.statements.iter().map(|r| lead_word(step, r)).collect();
        let lead = |s: usize| leads[s].as_deref();
        let mut parents = vec![None; n];
        let mut open: Vec<usize> = Vec::new();
        for (s, parent) in parents.iter_mut().enumerate() {
            match step.block_role(s) {
                Some(Role::Opener(_)) => {
                    *parent = open.last().copied();
                    open.push(s);
                }
                Some(Role::Closer) => {
                    open.pop();
                    *parent = open.last().copied();
                }
                _ => *parent = open.last().copied(),
            }
        }
        let mut definitions: HashMap<String, Vec<usize>> = HashMap::new();
        let mut interfaces: HashMap<String, Vec<usize>> = HashMap::new();
        let mut define = None;
        let mut include = None;
        let mut data_named = None;
        let named = |i: usize| {
            kind(step, i) == WORD && matches!(key(text(step, i)).as_str(), "data" | "final")
        };
        for (s, r) in step.statements.iter().enumerate() {
            let p = first(step, s);
            let at = |k: usize| (p + k < r.end).then_some(p + k);
            match lead(s) {
                Some("CLASS") => {
                    if let (Some(c), Some(d)) = (at(1), at(2))
                        && kind(step, c) == WORD
                        && free(step, d, &["DEFINITION"])
                    {
                        definitions.entry(key(text(step, c))).or_default().push(s);
                    }
                }
                Some("INTERFACE") => {
                    if let Some(i) = at(1)
                        && kind(step, i) == WORD
                        && opens(step, s)
                    {
                        interfaces.entry(key(text(step, i))).or_default().push(s);
                    }
                }
                Some("DEFINE") => {
                    define.get_or_insert(s);
                }
                Some("INCLUDE") => {
                    if !at(1).is_some_and(|k| free(step, k, &["TYPE", "STRUCTURE"])) {
                        include.get_or_insert(s);
                    }
                }
                Some("DATA" | "CLASS-DATA" | "STATICS" | "CONSTANTS") => {
                    for e in elements(step, r) {
                        let name = if e.start < e.end && of_after(step, e.start, "BEGIN") {
                            after_of(step, e.start, e.end)
                        } else {
                            (e.start < e.end).then_some(e.start)
                        };
                        if let Some(k) = name.filter(|&k| named(k)) {
                            data_named.get_or_insert(k);
                        }
                    }
                }
                Some("METHODS" | "CLASS-METHODS") => {
                    for e in elements(step, r) {
                        let event = e.clone().any(|k| free(step, k, &["FOR"]))
                            && !e.clone().any(|k| word_in(step, k, &["TESTING"]));
                        if let Some(p) = read_parameters(step, &e, event)
                            .into_iter()
                            .find(|p| matches!(p.name.as_str(), "data" | "final"))
                        {
                            data_named.get_or_insert(p.token);
                        }
                    }
                }
                // Reading: every word `data` or `final` of a `FORM`
                // statement that does not name a type counts as a
                // parameter name, also when the parameter part is not
                // simple.
                Some("FORM") => {
                    let typing = |k: usize| {
                        k > r.start && free(step, k - 1, &["TYPE", "LIKE", "STRUCTURE", "TO", "OF"])
                    };
                    if let Some(k) = r.clone().find(|&k| named(k) && !typing(k)) {
                        data_named.get_or_insert(k);
                    }
                }
                _ => {}
            }
        }
        File {
            text: step.text.clone(),
            leads,
            parents,
            definitions,
            interfaces,
            define,
            include,
            data_named,
            procedures: RefCell::new(HashMap::new()),
            classes: RefCell::new(HashMap::new()),
        }
    }

    /// The lead word of statement `s`.
    pub fn lead(&self, s: usize) -> Option<&str> {
        self.leads[s].as_deref()
    }

    /// The opener of the procedure statement `s` lies in: a block whose
    /// opener has the lead word `METHOD`, `FORM` or `FUNCTION`.
    pub fn procedure_of(&self, s: usize) -> Option<usize> {
        let mut p = self.parents.get(s).copied().flatten();
        while let Some(o) = p {
            if matches!(self.lead(o), Some("METHOD" | "FORM" | "FUNCTION")) {
                return Some(o);
            }
            p = self.parents[o];
        }
        None
    }

    /// The openers of every procedure of the file, in order.
    #[allow(dead_code, reason = "for the checks of ABAP-FIX-043 and 044")]
    pub fn procedures(&self, step: &Step) -> Vec<usize> {
        (0..self.leads.len())
            .filter(|&s| {
                matches!(self.lead(s), Some("METHOD" | "FORM" | "FUNCTION")) && opens(step, s)
            })
            .collect()
    }

    /// E5 for the procedure opened by statement `o`, built once per step
    /// input and opener.
    pub fn procedure(&self, step: &Step, o: usize) -> Rc<Procedure> {
        debug_assert!(self.text == step.text, "E5 of another step");
        if let Some(p) = self.procedures.borrow().get(&o) {
            return Rc::clone(p);
        }
        let p = Rc::new(Procedure::build(step, self, o));
        self.procedures.borrow_mut().insert(o, Rc::clone(&p));
        p
    }

    /// The facts of class `c` (lower case) for condition 5 of ABAP-FIX-040
    /// and 041, built once per step input and class.
    pub fn class(&self, step: &Step, c: &str) -> Rc<ClassFacts> {
        if let Some(f) = self.classes.borrow().get(c) {
            return Rc::clone(f);
        }
        let defs = self.definitions.get(c).cloned().unwrap_or_default();
        let mut words = HashSet::new();
        for &d in &defs {
            if let Some(closer) = step.block_pair(d).filter(|_| opens(step, d)) {
                let tokens = step.statements[d].start..step.statements[closer].end;
                words.extend(
                    tokens
                        .filter(|&k| kind(step, k) == WORD)
                        .map(|k| text(step, k).to_ascii_lowercase()),
                );
            }
        }
        let f = Rc::new(ClassFacts {
            block: defs.iter().any(|&d| opens(step, d)),
            inherits: defs.iter().any(|&d| {
                step.statements[d]
                    .clone()
                    .any(|k| free(step, k, &["INHERITING"]))
            }),
            words,
        });
        self.classes
            .borrow_mut()
            .insert(c.to_string(), Rc::clone(&f));
        f
    }

    /// The statement `CLASS c IMPLEMENTATION.` whose block statement `o`
    /// lies in, with c in lower case. Reading: the statement is exactly
    /// these four tokens (no pragma).
    fn implementation(&self, step: &Step, o: usize) -> Option<(usize, String)> {
        let mut p = self.parents[o];
        while let Some(a) = p {
            if self.lead(a) == Some("CLASS") {
                let r = &step.statements[a];
                let s = r.start;
                return (r.len() == 4
                    && word_in(step, s, &["CLASS"])
                    && kind(step, s + 1) == WORD
                    && word_in(step, s + 2, &["IMPLEMENTATION"])
                    && kind(step, s + 3) == PERIOD)
                    .then(|| (a, key(text(step, s + 1))));
            }
            p = self.parents[a];
        }
        None
    }

    /// The chain elements of the `METHODS` and `CLASS-METHODS` statements
    /// in the block opened by statement `d` that start with a `WORD` named
    /// `m`.
    fn method_elements(&self, step: &Step, d: usize, m: &str) -> Vec<(usize, Range<usize>)> {
        let Some(closer) = step.block_pair(d) else {
            return Vec::new();
        };
        (d + 1..closer)
            .filter(|&s| matches!(self.lead(s), Some("METHODS" | "CLASS-METHODS")))
            .flat_map(|s| {
                elements(step, &step.statements[s])
                    .into_iter()
                    .map(move |e| (s, e))
            })
            .filter(|(_, e)| {
                e.start < e.end && kind(step, e.start) == WORD && key(text(step, e.start)) == m
            })
            .collect()
    }

    /// The declaration and the signature of the method opened by `o`
    /// ("Signature"). Reading: the opener is exactly `METHOD m.` or `METHOD
    /// i~m.` (no pragma), and `FOR` is "followed by" `TESTING` or `EVENT`
    /// when the token after it is that word.
    fn method_signature(
        &self,
        step: &Step,
        o: usize,
        class: Option<&(usize, String)>,
    ) -> (Option<Declaration>, Result<Vec<Parameter>, String>) {
        let r = &step.statements[o];
        let s = r.start;
        let shape = |kinds: &[u16]| {
            r.len() == kinds.len() + 2
                && word_in(step, s, &["METHOD"])
                && kinds
                    .iter()
                    .enumerate()
                    .all(|(i, &k)| kind(step, s + 1 + i) == k)
        };
        let (blocks, m, what) = if shape(&[WORD]) {
            let Some((_, c)) = class else {
                return (
                    None,
                    Err("the method lies in no block of `CLASS c IMPLEMENTATION.`".into()),
                );
            };
            let defs = self.definitions.get(c).map_or(&[][..], Vec::as_slice);
            let defs: Vec<usize> = defs.iter().copied().filter(|&d| opens(step, d)).collect();
            (
                defs,
                key(text(step, s + 1)),
                format!("`CLASS {c} DEFINITION`"),
            )
        } else if shape(&[WORD, SELECTOR, WORD]) && text(step, s + 2) == "~" {
            let i = key(text(step, s + 1));
            let defs = self.interfaces.get(&i).cloned().unwrap_or_default();
            (defs, key(text(step, s + 3)), format!("`INTERFACE {i}`"))
        } else {
            return (
                None,
                Err("the opener is neither `METHOD m.` nor `METHOD i~m.`".into()),
            );
        };
        let [d] = blocks[..] else {
            return (
                None,
                Err(format!(
                    "the file holds {} statements {what} that open a block, not one",
                    blocks.len()
                )),
            );
        };
        let found = self.method_elements(step, d, &m);
        let [declaration] = &found[..] else {
            return (
                None,
                Err(format!(
                    "the block of {what} declares the method `{m}` {} times, not once",
                    found.len()
                )),
            );
        };
        let e = &declaration.1;
        let signature = if e.clone().any(|k| free(step, k, &["REDEFINITION"])) {
            Err("the declaration holds `REDEFINITION`".into())
        } else if let Some(k) = e.clone().find(|&k| {
            free(step, k, &["FOR"])
                && !(k + 1 < e.end && word_in(step, k + 1, &["TESTING", "EVENT"]))
        }) {
            Err(format!(
                "the declaration holds `FOR` followed by `{}`, not `TESTING` or `EVENT`",
                if k + 1 < e.end { text(step, k + 1) } else { "" }
            ))
        } else {
            let event = e
                .clone()
                .any(|k| free(step, k, &["FOR"]) && word_in(step, k + 1, &["EVENT"]));
            Ok(read_parameters(step, e, event))
        };
        (Some(declaration.clone()), signature)
    }
}

/// The token after the `OF` of the `BEGIN OF` at `b`, pragmas skipped
/// before `OF`, when it is a `WORD` before `end`.
fn after_of(step: &Step, b: usize, end: usize) -> Option<usize> {
    let of = (b + 1..end).find(|&k| kind(step, k) != origami_abap::kinds::PRAGMA)?;
    (of + 1 < end && kind(step, of + 1) == WORD).then_some(of + 1)
}

/// The type a parameter gets from the tokens after its name or its `)`:
/// the free word `TYPE`, then the `WORD` `string`, `c` or `csequence`.
fn typed_by(step: &Step, after: usize, end: usize) -> Type {
    if after + 1 < end && free(step, after, &["TYPE"]) && kind(step, after + 1) == WORD {
        match text(step, after + 1).to_ascii_lowercase().as_str() {
            "string" => Type::String,
            "c" => Type::C,
            "csequence" => Type::Csequence,
            _ => Type::Unknown,
        }
    } else {
        Type::Unknown
    }
}

/// The parameter names of the method element `e` ("Signature"): in its
/// sections after `IMPORTING`, `EXPORTING`, `CHANGING` and `RETURNING`,
/// the word inside `VALUE( )` or `REFERENCE( )`, each other word at depth
/// 0 directly followed by the free word `TYPE` or `LIKE`, and with `event`
/// (`FOR EVENT`) each word of the `IMPORTING` section.
fn read_parameters(step: &Step, e: &Range<usize>, event: bool) -> Vec<Parameter> {
    let Some(st) = Statement::of(step, e.start) else {
        return Vec::new();
    };
    let marks: Vec<usize> = st
        .walk(e.start, e.end)
        .into_iter()
        .filter(|&(k, d)| d == 0 && free(step, k, SECTIONS))
        .map(|(k, _)| k)
        .collect();
    let mut out: Vec<Parameter> = Vec::new();
    for (j, &m) in marks.iter().enumerate() {
        let section = match text(step, m).to_ascii_uppercase().as_str() {
            "IMPORTING" => Section::Importing,
            "EXPORTING" => Section::Exporting,
            "CHANGING" => Section::Changing,
            "RETURNING" => Section::Returning,
            _ => continue,
        };
        let end = marks.get(j + 1).copied().unwrap_or(e.end);
        let mut push = |token: usize, by_value: bool, ty: Type| {
            if !out.iter().any(|p| p.token == token) {
                out.push(Parameter {
                    name: key(text(step, token)),
                    token,
                    section,
                    by_value,
                    ty,
                });
            }
        };
        for (k, d) in st.walk(m + 1, end) {
            if word_in(step, k, &["VALUE", "REFERENCE"])
                && k + 3 < end
                && kind(step, k + 1) == LPAREN
                && glued(step, k + 1)
                && kind(step, k + 2) == WORD
                && kind(step, k + 3) == RPAREN
            {
                let by_value = word_in(step, k, &["VALUE"]);
                push(k + 2, by_value, typed_by(step, k + 4, e.end));
            } else if d == 0
                && kind(step, k) == WORD
                && k + 1 < end
                && free(step, k + 1, &["TYPE", "LIKE"])
            {
                push(k, false, typed_by(step, k + 1, e.end));
            }
        }
        if event && section == Section::Importing {
            for k in (m + 1..end).filter(|&k| kind(step, k) == WORD) {
                push(k, false, Type::Unknown);
            }
        }
    }
    out
}

/// The words that are no parameter of a simple `FORM`: the words of a
/// typing or of additions it does not take.
const NOT_NAMES: &[&str] = &[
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

/// The parameters of the `FORM` statement `o` when its parameter part is
/// simple ("Signature"). Reading: the sections stand in the order `TABLES`,
/// `USING`, `CHANGING`, each at most once and with at least one parameter,
/// no pragma stands in the statement, and a parameter is a name (no
/// number) that is none of [`NOT_NAMES`].
fn form_signature(step: &Step, o: usize) -> Result<Vec<Parameter>, String> {
    let r = &step.statements[o];
    let period = r.end - 1;
    let not_simple = |why: &str| {
        Err(format!(
            "the parameter part of the `FORM` is not simple: {why}"
        ))
    };
    if !word_in(step, r.start, &["FORM"])
        || r.start + 1 >= period
        || kind(step, r.start + 1) != WORD
    {
        return not_simple("no `FORM` name");
    }
    let mut out: Vec<Parameter> = Vec::new();
    let mut section: Option<(Section, usize)> = None;
    let mut rank = 0;
    let mut i = r.start + 2;
    let word = |k: usize| k < period && kind(step, k) == WORD;
    while i < period {
        if free(step, i, &["TABLES", "USING", "CHANGING", "RAISING"]) {
            if section.is_some_and(|(_, n)| n == out.len()) {
                return not_simple("a section without parameters");
            }
            let (next, order) = match text(step, i).to_ascii_uppercase().as_str() {
                "TABLES" => (Section::Tables, 1),
                "USING" => (Section::Using, 2),
                "CHANGING" => (Section::Changing, 3),
                _ => return Ok(out),
            };
            if order <= rank {
                return not_simple(
                    "the sections are not in the order `TABLES`, `USING`, `CHANGING`",
                );
            }
            rank = order;
            section = Some((next, out.len()));
            i += 1;
            continue;
        }
        let Some((s, _)) = section else {
            return not_simple(&format!("`{}` stands in front of a section", text(step, i)));
        };
        let (name, by_value, mut j) = if word_in(step, i, &["VALUE"])
            && i + 3 < period
            && kind(step, i + 1) == LPAREN
            && glued(step, i + 1)
            && word(i + 2)
            && glued(step, i + 2)
            && kind(step, i + 3) == RPAREN
            && glued(step, i + 3)
        {
            (i + 2, true, i + 4)
        } else if word(i) && name(step, i) && !word_in(step, i, NOT_NAMES) {
            (i, false, i + 1)
        } else {
            return not_simple(&format!("`{}` is no parameter", text(step, i)));
        };
        let mut ty = Type::Unknown;
        if by_value {
            if free(step, j, &["TYPE"]) && word(j + 1) {
                ty = typed_by(step, j, period);
                j += 2;
            }
        } else if free(step, j, &["TYPE"])
            && word_in(step, j + 1, &["REF"])
            && word_in(step, j + 2, &["TO"])
            && word(j + 3)
        {
            j += 4;
        } else if free(step, j, &["TYPE", "LIKE", "STRUCTURE"]) && word(j + 1) {
            ty = typed_by(step, j, period);
            j += 2;
        }
        out.push(Parameter {
            name: key(text(step, name)),
            token: name,
            section: s,
            by_value,
            ty,
        });
        i = j;
    }
    if section.is_some_and(|(_, n)| n == out.len()) {
        return not_simple("a section without parameters");
    }
    Ok(out)
}

/// How an entry's type is found once all entries are known.
enum Typing {
    Fixed(Type),
    /// A variable, static or constant of a declaration element: its first
    /// token and the element's end.
    Element(usize, usize),
    /// A variable of an inline declaration at this token.
    Inline(usize),
}

impl Procedure {
    fn build(step: &Step, file: &File, o: usize) -> Procedure {
        count(0, 1);
        let closer = step.block_pair(o).unwrap_or(step.statements.len());
        let lead = file.lead(o).unwrap_or_default().to_string();
        let class = file.implementation(step, o);
        let (declaration, signature) = match lead.as_str() {
            "METHOD" => file.method_signature(step, o, class.as_ref()),
            "FORM" => (None, form_signature(step, o)),
            _ => (
                None,
                Err("a function module: its interface stands in comment lines".into()),
            ),
        };
        let mut b = Builder {
            step,
            entries: Vec::new(),
            typings: Vec::new(),
            unreadable: None,
        };
        for p in signature.iter().flatten() {
            b.push(
                p.token,
                Kind::Parameter,
                Source::Parameter,
                o,
                p.token..p.token + 1,
                Typing::Fixed(p.ty),
            );
        }
        let mut level: i64 = 0;
        let mut group: Option<usize> = None;
        for s in o + 1..closer.min(step.statements.len()) {
            // "Entries", item 1: the lead words whose chain elements
            // declare entries.
            let source = match file.lead(s) {
                Some("DATA") => Some(Source::Data),
                Some("RANGES") => Some(Source::Ranges),
                Some("STATICS") => Some(Source::Statics),
                Some("CONSTANTS") => Some(Source::Constants),
                Some("FIELD-SYMBOLS") => Some(Source::FieldSymbols),
                Some("TYPES") => Some(Source::Types),
                _ => None,
            };
            if let Some(source) = source {
                b.declaration(s, source, &mut level, &mut group);
            }
            b.inline_and_expressions(s);
        }
        let Builder {
            mut entries,
            typings,
            unreadable,
            ..
        } = b;

        // "Closed", item 4.
        let readable = match (
            unreadable,
            entries
                .iter()
                .find(|e| e.kind.data_object() && matches!(e.name.as_str(), "data" | "final")),
            file.data_named,
        ) {
            (Some(why), _, _) => Err(why),
            (None, Some(e), _) => Err(format!(
                "P is not readable: the entry `{}` is named `data` or `final`",
                text(step, e.token)
            )),
            (None, None, Some(k)) => Err(format!(
                "P is not readable: `{}` of the file is named `data` or `final`",
                text(step, k)
            )),
            (None, None, None) => Ok(()),
        };

        // Types, in the order of the entries: a `LIKE` refers to a
        // parameter or to an earlier statement.
        for (i, typing) in typings.iter().enumerate() {
            let ty = match *typing {
                Typing::Fixed(ty) => ty,
                Typing::Element(f, end) => {
                    element_type(step, &entries, entries[i].statement, f, end)
                }
                // Reading: an inline declaration has its type only where
                // `DATA(x)` cannot be an offset and length access of a
                // data object `data`: P is readable and its signature
                // known (an unknown parameter may be named `data`).
                Typing::Inline(k) if readable.is_ok() && signature.is_ok() => {
                    inline_type(step, entries[i].statement, k)
                }
                Typing::Inline(_) => Type::Unknown,
            };
            entries[i].ty = ty;
        }

        let statements = o + 1..closer.min(step.statements.len());
        let closed = if let Some(d) = file.define {
            Err(format!(
                "P is not closed: the file holds a `DEFINE` statement at token {}",
                step.statements[d].start
            ))
        } else if let Some(d) = file.include {
            Err(format!(
                "P is not closed: the file holds an `INCLUDE` of another file at token {}",
                step.statements[d].start
            ))
        } else if let Some(s) = statements
            .clone()
            .find(|&s| file.lead(s).is_some_and(|w| INSERTING.contains(&w)))
        {
            Err(format!(
                "P is not closed: it holds `{}`",
                file.lead(s).unwrap_or_default()
            ))
        } else {
            readable.clone()
        };

        let tokens = || statements.clone().flat_map(|s| step.statements[s].clone());
        let component = |k: usize| k > 0 && glued(step, k) && kind(step, k - 1) == SELECTOR;
        // Reading: the lexer reads `lo->(name)` as the `WORD` `lo->` and a
        // glued `(`; a `(` glued to a `WORD` that ends in a selector counts
        // as glued to a selector.
        let after_selector = |k: usize| {
            component(k)
                || (k > 0
                    && glued(step, k)
                    && kind(step, k - 1) == WORD
                    && ["->", "=>", "~"]
                        .iter()
                        .any(|x| text(step, k - 1).ends_with(x)))
        };
        let dynamic = tokens().find(|&k| {
            kind(step, k) == LPAREN
                && (!glued(step, k) || after_selector(k))
                && k + 2 < step.tokens().len()
                && matches!(kind(step, k + 1), WORD | CHAR_LITERAL | STRING_LITERAL)
                && kind(step, k + 2) == RPAREN
        });
        let mut words: HashMap<String, Vec<usize>> = HashMap::new();
        for k in tokens().filter(|&k| kind(step, k) == WORD && !component(k)) {
            let t = text(step, k);
            let t = t.strip_prefix('!').unwrap_or(t);
            let cut = t.find(['-', '+']).map_or(t, |at| &t[..at]);
            words.entry(cut.to_ascii_lowercase()).or_default().push(k);
        }

        Procedure {
            opener: o,
            closer,
            lead,
            class,
            declaration,
            signature,
            entries,
            readable,
            closed,
            dynamic,
            words,
        }
    }
}

/// Collects the entries of one procedure.
struct Builder<'a> {
    step: &'a Step,
    entries: Vec<Entry>,
    typings: Vec<Typing>,
    unreadable: Option<String>,
}

impl Builder<'_> {
    fn push(
        &mut self,
        token: usize,
        kind: Kind,
        source: Source,
        statement: usize,
        element: Range<usize>,
        typing: Typing,
    ) {
        self.entries.push(Entry {
            name: key(text(self.step, token)),
            token,
            kind,
            source,
            statement,
            extent: element.clone(),
            element,
            ty: Type::Unknown,
        });
        self.typings.push(typing);
    }

    fn not_readable(&mut self, why: String) {
        self.unreadable
            .get_or_insert(format!("P is not readable: {why}"));
    }

    /// "Entries", item 1: the elements of the declaration statement `s`.
    /// Reading: the structure level of an element is that of its statement
    /// within P plus the balance of the elements in front of it in the
    /// chain, so that the components of `DATA: BEGIN OF s, a …, END OF s.`
    /// stand at level 1.
    fn declaration(
        &mut self,
        s: usize,
        source: Source,
        level: &mut i64,
        group: &mut Option<usize>,
    ) {
        let step = self.step;
        let r = step.statements[s].clone();
        let Some(st) = Statement::of(step, r.start) else {
            return;
        };
        let kind_of = match source {
            Source::Data | Source::Ranges => Kind::Variable,
            Source::Statics => Kind::Static,
            Source::Constants => Kind::Constant,
            Source::FieldSymbols => Kind::FieldSymbol,
            _ => Kind::Type,
        };
        for e in elements(step, &r) {
            let at = *level;
            *level += e
                .clone()
                .filter(|&k| !st.in_bracket(k))
                .map(|k| {
                    i64::from(of_after(step, k, "BEGIN")) - i64::from(of_after(step, k, "END"))
                })
                .sum::<i64>();
            if e.is_empty() {
                self.not_readable(format!(
                    "an element of the statement at token {} is empty",
                    r.start
                ));
                continue;
            }
            let f = e.start;
            // Reading: an element below level 0 (an `END OF` without its
            // `BEGIN OF` in P) makes P not readable.
            if at < 0 {
                self.not_readable(format!(
                    "the element at `{}` stands below level 0",
                    text(step, f)
                ));
                continue;
            }
            if of_after(step, f, "BEGIN") {
                if at == 0 {
                    match after_of(step, f, e.end) {
                        Some(w) => {
                            self.push(
                                w,
                                kind_of,
                                source,
                                s,
                                e.clone(),
                                Typing::Fixed(Type::Unknown),
                            );
                            *group = Some(self.entries.len() - 1);
                        }
                        None => self
                            .not_readable(format!("no `WORD` follows the `BEGIN OF` at token {f}")),
                    }
                }
            } else if !of_after(step, f, "END") && at == 0 {
                let fs = source == Source::FieldSymbols;
                if kind(step, f) != WORD || (fs && !text(step, f).starts_with('<')) {
                    self.not_readable(format!(
                        "the element at `{}` does not start with the name it declares",
                        text(step, f)
                    ));
                } else {
                    let typing = match kind_of {
                        Kind::Variable | Kind::Static | Kind::Constant => Typing::Element(f, e.end),
                        _ => Typing::Fixed(Type::Unknown),
                    };
                    self.push(f, kind_of, source, s, e.clone(), typing);
                }
            }
            // The extent of an open `BEGIN OF` group ends with the element
            // that brings the level back to 0.
            if *level == 0
                && let Some(g) = group.take()
            {
                self.entries[g].extent = self.entries[g].element.start..e.end;
            }
        }
    }

    /// "Entries", items 2 and 3, in statement `s`.
    fn inline_and_expressions(&mut self, s: usize) {
        let step = self.step;
        let r = step.statements[s].clone();
        let Some(st) = Statement::of(step, r.start) else {
            return;
        };
        let end = r.end;
        let is = |k: usize, want: u16| k < end && kind(step, k) == want;
        let glued_is = |k: usize, want: u16| is(k, want) && glued(step, k);
        let word = |k: usize| is(k, WORD);
        for k in r.clone() {
            if inline_declaration(step, k) {
                let source = if word_in(step, k, &["DATA"]) {
                    Source::InlineData
                } else {
                    Source::InlineFinal
                };
                self.push(
                    k + 2,
                    Kind::Variable,
                    source,
                    s,
                    k..k + 4,
                    Typing::Inline(k),
                );
            } else if word_in(step, k, &["FIELD-SYMBOL"])
                && glued_is(k + 1, LPAREN)
                && glued_is(k + 2, WORD)
                && text(step, k + 2).starts_with('<')
                && glued_is(k + 3, RPAREN)
            {
                self.push(
                    k + 2,
                    Kind::FieldSymbol,
                    Source::InlineFieldSymbol,
                    s,
                    k..k + 4,
                    Typing::Fixed(Type::Unknown),
                );
            }
            let expression = |b: &mut Self, w: usize| {
                b.push(
                    w,
                    Kind::ExpressionName,
                    Source::Expression,
                    s,
                    w..w + 1,
                    Typing::Fixed(Type::Unknown),
                );
            };
            if free(step, k, &["FOR", "GROUPS"]) && word(k + 1) {
                expression(self, k + 1);
            }
            if free(step, k, &["INDEX"])
                && k + 1 < end
                && free(step, k + 1, &["INTO"])
                && word(k + 2)
            {
                expression(self, k + 2);
            }
            if free(step, k, &["FOR"])
                && k + 1 < end
                && word_in(step, k + 1, &["GROUPS"])
                && word(k + 2)
                && k + 3 < end
                && word_in(step, k + 3, &["OF"])
                && word(k + 4)
            {
                expression(self, k + 4);
            }
            if free(step, k, &["LET", "INIT"]) {
                // Up to the next free `IN`, `FOR` or `NEXT` at the same
                // depth, or the end of the bracket the word stands in.
                let limit = st
                    .enclosing(k)
                    .and_then(|o| st.closer(o))
                    .unwrap_or(st.period());
                let walked = st.walk(k + 1, limit);
                let stop = walked
                    .iter()
                    .find(|&&(i, d)| d == 0 && free(step, i, &["IN", "FOR", "NEXT"]))
                    .map_or(limit, |&(i, _)| i);
                // Reading: every name of the assignment list's form counts,
                // also where the range is no assignment list.
                for &(i, d) in walked.iter().filter(|&&(i, _)| i < stop) {
                    if d == 0
                        && kind(step, i) == WORD
                        && !glued(step, i)
                        && i + 1 < stop
                        && free(step, i + 1, &["="])
                    {
                        expression(self, i);
                    }
                }
            }
        }
    }
}

/// "Type" of a variable, static or constant of a declaration element whose
/// first token is `f` and which ends before `end`, declared in statement
/// `s`.
fn element_type(step: &Step, entries: &[Entry], s: usize, f: usize, end: usize) -> Type {
    let Some(st) = Statement::of(step, f) else {
        return Type::Unknown;
    };
    let mut k = f + 1;
    let mut bracket = false;
    if k < end && kind(step, k) == LPAREN && glued(step, k) {
        // A glued length bracket: `(`, one token, `)`, all glued.
        if k + 2 < end && glued(step, k + 1) && kind(step, k + 2) == RPAREN && glued(step, k + 2) {
            k += 3;
            bracket = true;
        } else {
            return Type::Unknown;
        }
    }
    let cut = st
        .walk(k, end)
        .into_iter()
        .find(|&(i, d)| d == 0 && free(step, i, &["VALUE", "READ-ONLY"]))
        .map_or(end, |(i, _)| i);
    let r: Vec<usize> = (k..cut).collect();
    let is = |i: usize, w: &str| free(step, r[i], &[w]);
    let word = |i: usize, w: &str| word_in(step, r[i], &[w]);
    match r.len() {
        0 => Type::C,
        2 if is(0, "LENGTH") => Type::C,
        2 if is(0, "TYPE") && word(1, "STRING") && !bracket => Type::String,
        2 if is(0, "TYPE") && word(1, "C") => Type::C,
        4 if is(0, "TYPE") && word(1, "C") && is(2, "LENGTH") => Type::C,
        2 if is(0, "LIKE") && kind(step, r[1]) == WORD && !text(step, r[1]).contains('-') => {
            // Reading: y names exactly one data-object entry of P at all,
            // and that entry is of one of the four kinds.
            let y = key(text(step, r[1]));
            let mut named = entries
                .iter()
                .filter(|e| e.kind.data_object() && e.name == y);
            match (named.next(), named.next()) {
                (Some(e), None)
                    if matches!(
                        e.kind,
                        Kind::Variable | Kind::Static | Kind::Constant | Kind::Parameter
                    ) && (e.kind == Kind::Parameter || e.statement < s) =>
                {
                    e.ty
                }
                _ => Type::Unknown,
            }
        }
        _ => Type::Unknown,
    }
}

/// "Type" of a variable of the inline declaration at `k` in statement `s`.
fn inline_type(step: &Step, s: usize, k: usize) -> Type {
    let r = &step.statements[s];
    let period = r.end - 1;
    if k != r.start || k + 4 >= period || !free(step, k + 4, &["="]) {
        return Type::Unknown;
    }
    let Some(st) = Statement::of(step, k) else {
        return Type::Unknown;
    };
    let rest = k + 5..tail(step, period);
    if rest.is_empty() {
        return Type::Unknown;
    }
    if rest.len() == 1 {
        match kind(step, rest.start) {
            STRING_LITERAL | TEMPLATE_FULL => return Type::String,
            CHAR_LITERAL => return Type::C,
            _ => {}
        }
    }
    if kind(step, rest.start) == TEMPLATE_HEAD {
        let mut c = rest.start;
        let whole = loop {
            match st.closer(c) {
                Some(x) if kind(step, x) == TEMPLATE_MIDDLE => c = x,
                Some(x) if kind(step, x) == TEMPLATE_TAIL => break x == rest.end - 1,
                _ => break false,
            }
        };
        if whole {
            return Type::String;
        }
    }
    if st
        .walk(rest.start, rest.end)
        .into_iter()
        .any(|(i, d)| d == 0 && free(step, i, &["&&"]))
    {
        return Type::String;
    }
    Type::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    /// E5 of the `nth` procedure (from 0) of `src`, with its step.
    fn proc(src: &str, nth: usize) -> (Step, Rc<Procedure>) {
        let step = Step::new(src.to_string()).unwrap();
        let f = file(&step);
        let o = f.procedures(&step)[nth];
        let p = f.procedure(&step, o);
        (step, p)
    }

    /// The single entry named `name`: kind, source and type.
    fn entry(p: &Procedure, name: &str) -> (Kind, Source, Type) {
        let found: Vec<&Entry> = p.named(name).collect();
        assert_eq!(found.len(), 1, "{name}: {:?}", p.entries);
        (found[0].kind, found[0].source, found[0].ty)
    }

    fn names(p: &Procedure) -> Vec<String> {
        p.entries.iter().map(|e| e.name.clone()).collect()
    }

    fn form(body: &str) -> String {
        format!("FORM f.\n{body}ENDFORM.\n")
    }

    /// `body` in method `m` of a local class whose definition declares
    /// `methods`.
    fn class(methods: &str, body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{methods}ENDCLASS.\n\
             CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    #[test]
    fn declaration_statements_give_entries_of_their_kind() {
        let (_, p) = proc(
            &form(
                "DATA lv_d TYPE i.\nRANGES lr_r FOR lv_o.\nSTATICS ls_s TYPE i.\n\
                 CONSTANTS lc_c TYPE i VALUE 1.\nFIELD-SYMBOLS <lf> TYPE any.\nTYPES ty_t TYPE i.\n\
                 RANGES lr_x FOR ls_s.\n",
            ),
            0,
        );
        assert_eq!(
            entry(&p, "lv_d"),
            (Kind::Variable, Source::Data, Type::Unknown)
        );
        assert_eq!(
            entry(&p, "lr_r"),
            (Kind::Variable, Source::Ranges, Type::Unknown)
        );
        // The wide reading of "Entries", item 3: `RANGES … FOR x` gives an
        // expression name x as well.
        assert_eq!(
            p.named("ls_s").map(|e| e.kind).collect::<Vec<_>>(),
            [Kind::Static, Kind::ExpressionName]
        );
        assert_eq!(
            p.named("lv_o").next().map(|e| e.kind),
            Some(Kind::ExpressionName)
        );
        assert_eq!(
            entry(&p, "lc_c"),
            (Kind::Constant, Source::Constants, Type::Unknown)
        );
        assert_eq!(
            entry(&p, "<lf>"),
            (Kind::FieldSymbol, Source::FieldSymbols, Type::Unknown)
        );
        assert_eq!(
            entry(&p, "ty_t"),
            (Kind::Type, Source::Types, Type::Unknown)
        );
        assert!(p.readable.is_ok() && p.closed.is_ok());
    }

    #[test]
    fn chains_structures_and_levels() {
        let (step, p) = proc(
            &form(
                "DATA: lv_a TYPE string, !lv_b TYPE c LENGTH 5,\n\
                 BEGIN OF ls_s,\n  comp TYPE string,\n  BEGIN OF inner,\n    x TYPE i,\n  END OF inner,\n\
                 INCLUDE TYPE ty_x,\nEND OF ls_s,\nlv_c TYPE string.\n\
                 TYPES BEGIN OF ty_s.\nTYPES a TYPE i.\nINCLUDE STRUCTURE ty_x.\nTYPES END OF ty_s.\n\
                 DATA BEGIN OF ls_old OCCURS 10.\nDATA y TYPE i.\nDATA END OF ls_old.\n",
            ),
            0,
        );
        assert_eq!(
            names(&p),
            ["lv_a", "lv_b", "ls_s", "lv_c", "ty_s", "ls_old"],
            "components, `INCLUDE`s and `END OF` give no entry"
        );
        assert_eq!(entry(&p, "!LV_B").2, Type::C);
        assert_eq!(
            entry(&p, "ls_s"),
            (Kind::Variable, Source::Data, Type::Unknown)
        );
        assert_eq!(entry(&p, "ty_s").0, Kind::Type);
        // The extent of a `BEGIN OF` group runs to its `END OF`, across
        // statements too.
        let ls = p.named("ls_s").next().unwrap();
        assert_eq!(text(&step, ls.extent.end - 1), "ls_s");
        assert!(ls.element.len() < ls.extent.len());
        let old = p.named("ls_old").next().unwrap();
        assert_eq!(text(&step, old.extent.end - 1), "ls_old");
        assert!(p.readable.is_ok());
    }

    #[test]
    fn elements_that_do_not_start_with_their_name_make_p_not_readable() {
        for body in [
            "DATA ##NEEDED lv TYPE i.\n",
            "FIELD-SYMBOLS lv TYPE any.\n",
            "DATA: lv TYPE i, .\n",
            "DATA BEGIN OF 'x'.\nDATA END OF 'x'.\n",
            "DATA END OF ls.\nDATA lv TYPE i.\n",
        ] {
            let (_, p) = proc(&form(body), 0);
            assert!(p.readable.is_err(), "{body}");
            assert!(p.closed.is_err(), "{body}");
        }
    }

    #[test]
    fn inline_declarations_and_expression_names() {
        let (_, p) = proc(
            &form(
                "DATA(lv_a) = 1.\nFINAL(lv_b) = 2.\nSELECT * FROM t INTO TABLE @DATA(lt_c).\n\
                 LOOP AT lt_c ASSIGNING FIELD-SYMBOL(<ls_d>).\nENDLOOP.\n\
                 lt_e = VALUE #( FOR ls_f IN lt_c INDEX INTO lv_g ( ls_f ) ).\n\
                 lt_h = VALUE #( FOR GROUPS lv_grp OF ls_i IN lt_c GROUP BY ls_i-a ( lv_grp ) ).\n\
                 lv_j = REDUCE i( INIT lv_sum = 0 lv_n = 1 FOR lv_k = 1 UNTIL lv_k > 3 NEXT lv_sum = lv_sum + lv_k ).\n\
                 lv_l = VALUE #( LET lv_x = 1 lv_y = 2 IN ( lv_x + lv_y ) ).\n",
            ),
            0,
        );
        assert_eq!(
            entry(&p, "lv_a"),
            (Kind::Variable, Source::InlineData, Type::Unknown)
        );
        assert_eq!(
            entry(&p, "lv_b"),
            (Kind::Variable, Source::InlineFinal, Type::Unknown)
        );
        assert_eq!(entry(&p, "lt_c").1, Source::InlineData);
        assert_eq!(
            entry(&p, "<ls_d>"),
            (Kind::FieldSymbol, Source::InlineFieldSymbol, Type::Unknown)
        );
        for name in [
            "ls_f", "lv_g", "lv_grp", "ls_i", "lv_sum", "lv_n", "lv_k", "lv_x", "lv_y",
        ] {
            assert_eq!(entry(&p, name).0, Kind::ExpressionName, "{name}");
        }
        // The wide reading: `FOR GROUPS` gives `groups` as well; `NEXT`'s
        // assignment names no helper field.
        assert_eq!(entry(&p, "groups").0, Kind::ExpressionName);
        assert!(p.named("lt_e").next().is_none());
    }

    #[test]
    fn types_of_declarations() {
        let (_, p) = proc(
            &form(
                "DATA a1.\nDATA a2(10).\nDATA a3 LENGTH 5.\nDATA a4 TYPE string.\nDATA a5 TYPE c.\n\
                 DATA a6 TYPE c LENGTH 10.\nDATA a7(10) TYPE c.\nDATA a8 TYPE string VALUE `x`.\n\
                 DATA a9 TYPE c LENGTH 3 VALUE 'abc' READ-ONLY.\nDATA a10 LIKE a4.\nDATA a11 LIKE a6.\n\
                 STATICS a12 TYPE string.\nCONSTANTS a13 TYPE c LENGTH 1 VALUE 'X'.\n\
                 DATA b1(10) TYPE string.\nDATA b2 TYPE n LENGTH 5.\nDATA b3 TYPE char10.\n\
                 DATA b4 TYPE string_table.\nDATA b5 LIKE ls-comp.\nDATA b6 LIKE b7.\nDATA b7 TYPE string.\n\
                 DATA b8 TYPE c LENGTH 10 DECIMALS 2.\nDATA b9 TYPE REF TO string.\n\
                 DATA b10 LIKE LINE OF lt.\nDATA b11 TYPE string ##NEEDED.\nDATA b12(lv) TYPE c.\n\
                 DATA b13 LIKE a12x.\nDATA: c1 TYPE string, c2 LIKE c1.\n",
            ),
            0,
        );
        for (name, ty) in [
            ("a1", Type::C),
            ("a2", Type::C),
            ("a3", Type::C),
            ("a4", Type::String),
            ("a5", Type::C),
            ("a6", Type::C),
            ("a7", Type::C),
            ("a8", Type::String),
            ("a9", Type::C),
            ("a10", Type::String),
            ("a11", Type::C),
            ("a12", Type::String),
            ("a13", Type::C),
            ("b1", Type::Unknown),
            ("b2", Type::Unknown),
            ("b3", Type::Unknown),
            ("b4", Type::Unknown),
            ("b5", Type::Unknown),
            // `LIKE` an entry declared after it.
            ("b6", Type::Unknown),
            ("b8", Type::Unknown),
            ("b9", Type::Unknown),
            ("b10", Type::Unknown),
            ("b11", Type::Unknown),
            ("b12", Type::C),
            ("b13", Type::Unknown),
            ("c1", Type::String),
            // `LIKE` an entry of the same statement: not in front of it.
            ("c2", Type::Unknown),
        ] {
            assert_eq!(entry(&p, name).2, ty, "{name}");
        }
    }

    #[test]
    fn like_needs_exactly_one_data_object_entry() {
        let (_, p) = proc(
            &form(
                "DATA lv TYPE string.\nDATA lv_a LIKE lv.\nFIELD-SYMBOLS <x> TYPE any.\n\
                 DATA lv_b LIKE <x>.\nLOOP AT lt INTO DATA(lv).\nENDLOOP.\n",
            ),
            0,
        );
        // Two entries `lv`: none is "exactly one".
        assert_eq!(entry(&p, "lv_a").2, Type::Unknown);
        assert_eq!(entry(&p, "lv_b").2, Type::Unknown);
    }

    #[test]
    fn types_of_inline_declarations() {
        let methods = "    METHODS m.\n";
        let cases = [
            ("DATA(x) = `abc`.\n", Type::String),
            ("DATA(x) = 'abc'.\n", Type::C),
            ("FINAL(x) = 'abc'.\n", Type::C),
            ("DATA(x) = |abc|.\n", Type::String),
            ("DATA(x) = |a{ lv }b{ lv }c|.\n", Type::String),
            ("DATA(x) = lv_a && lv_b.\n", Type::String),
            ("DATA(x) = to_upper( lv ) && `b` ##NEEDED.\n", Type::String),
            ("DATA(x) = `abc` ##NEEDED.\n", Type::String),
            ("DATA(x) = 'Total'(001).\n", Type::Unknown),
            ("DATA(x) = |a{ lv }b| && lv.\n", Type::String),
            ("DATA(x) = |a{ lv }b| & lv.\n", Type::Unknown),
            ("DATA(x) = concat( a = 1 b = 2 && 3 ).\n", Type::Unknown),
            ("DATA(x) = lv.\n", Type::Unknown),
            ("DATA(x) = 1.\n", Type::Unknown),
            ("lv = 1. DATA(x) = `a`.\n", Type::String),
            ("##P DATA(x) = `a`.\n", Type::Unknown),
            ("SELECT SINGLE a FROM t INTO @DATA(x).\n", Type::Unknown),
        ];
        for (body, ty) in cases {
            for src in [class(methods, body), form(body)] {
                let (_, p) = proc(&src, 0);
                assert_eq!(entry(&p, "x").2, ty, "{src}");
            }
        }
        // Where `DATA(x)` may be an offset and length access: P not
        // readable, or its signature unknown (a function module).
        for src in [
            format!("DATA data TYPE string.\n{}", form("DATA(x) = `abc`.\n")),
            "FUNCTION z.\nDATA(x) = `abc`.\nENDFUNCTION.\n".to_string(),
            class("    METHODS m REDEFINITION.\n", "DATA(x) = `abc`.\n"),
            form("DATA final TYPE i.\nDATA(x) = `abc`.\n"),
        ] {
            let (_, p) = proc(&src, 0);
            assert_eq!(entry(&p, "x").2, Type::Unknown, "{src}");
        }
    }

    #[test]
    fn method_signatures_are_known_from_the_class_definition() {
        let (step, p) = proc(
            &class(
                "    METHODS m IMPORTING iv_a TYPE string !iv_b TYPE c iv_c TYPE csequence\n\
                 VALUE(iv_d) TYPE string REFERENCE(iv_e) TYPE i iv_f LIKE lv\n\
                 EXPORTING ev_a TYPE i CHANGING cv_a TYPE string\n\
                 RETURNING VALUE(rv) TYPE c RAISING cx_a cx_b.\n    METHODS other IMPORTING x TYPE i.\n",
                "",
            ),
            0,
        );
        let ps = p.signature.as_ref().unwrap();
        let got: Vec<(&str, Section, bool, Type)> = ps
            .iter()
            .map(|p| (p.name.as_str(), p.section, p.by_value, p.ty))
            .collect();
        assert_eq!(
            got,
            [
                ("iv_a", Section::Importing, false, Type::String),
                ("iv_b", Section::Importing, false, Type::C),
                ("iv_c", Section::Importing, false, Type::Csequence),
                ("iv_d", Section::Importing, true, Type::String),
                ("iv_e", Section::Importing, false, Type::Unknown),
                ("iv_f", Section::Importing, false, Type::Unknown),
                ("ev_a", Section::Exporting, false, Type::Unknown),
                ("cv_a", Section::Changing, false, Type::String),
                ("rv", Section::Returning, true, Type::C),
            ]
        );
        assert_eq!(text(&step, ps[1].token), "!iv_b");
        assert_eq!(
            entry(&p, "iv_c"),
            (Kind::Parameter, Source::Parameter, Type::Csequence)
        );
        assert!(p.declaration.is_some());
        assert_eq!(p.class.as_ref().map(|c| c.1.as_str()), Some("lcl"));
        assert!(p.closed.is_ok());
    }

    #[test]
    fn interface_methods_event_handlers_and_tests_are_known() {
        let src = "INTERFACE zif_x.\n  METHODS run IMPORTING iv TYPE string.\nENDINTERFACE.\n\
                   CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES zif_x.\n\
                   METHODS on_x FOR EVENT changed OF zcl_y IMPORTING sender !value.\n\
                   METHODS t FOR TESTING RAISING cx_static_check.\nENDCLASS.\n\
                   CLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n  ENDMETHOD.\n\
                   METHOD on_x.\n  ENDMETHOD.\n  METHOD t.\n  ENDMETHOD.\nENDCLASS.\n";
        let (_, p) = proc(src, 0);
        assert_eq!(
            entry(&p, "iv"),
            (Kind::Parameter, Source::Parameter, Type::String)
        );
        let (_, p) = proc(src, 1);
        assert_eq!(
            p.signature
                .as_ref()
                .unwrap()
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["sender", "value"]
        );
        let (_, p) = proc(src, 2);
        assert_eq!(p.signature, Ok(Vec::new()));
    }

    #[test]
    fn unknown_signatures() {
        let cases = [
            // `REDEFINITION`.
            class("    METHODS m REDEFINITION.\n", ""),
            // RAP handlers.
            class(
                "    METHODS m FOR MODIFY IMPORTING keys FOR ACTION z~go RESULT result.\n",
                "",
            ),
            class("    METHODS m FOR DETERMINE ON SAVE IMPORTING keys FOR z~d.\n", ""),
            class("    METHODS m FOR READ IMPORTING keys FOR READ z RESULT r.\n", ""),
            // No declaration, two declarations, a class defined elsewhere.
            class("    METHODS other.\n", ""),
            class("    METHODS m.\n    METHODS m IMPORTING x TYPE i.\n", ""),
            "CLASS lcl IMPLEMENTATION.\n  METHOD m.\n  ENDMETHOD.\nENDCLASS.\n".to_string(),
            format!(
                "CLASS lcl DEFINITION.\nENDCLASS.\n{}",
                class("    METHODS m.\n", "")
            ),
            // A definition that is deferred only.
            "CLASS lcl DEFINITION DEFERRED.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n  ENDMETHOD.\nENDCLASS.\n"
                .to_string(),
            // An interface defined elsewhere.
            "CLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n  ENDMETHOD.\nENDCLASS.\n".to_string(),
            // Openers of another shape.
            class("    METHODS m.\n", "").replace("METHOD m.", "METHOD m BY KERNEL MODULE x."),
            class("    METHODS m.\n", "").replace("METHOD m.", "METHOD m ##NEEDED."),
            // Function modules.
            "FUNCTION z_f.\nENDFUNCTION.\n".to_string(),
        ];
        for src in &cases {
            let (_, p) = proc(src, 0);
            assert!(p.signature.is_err(), "{src}");
            assert!(p.named("keys").next().is_none(), "{src}");
        }
        // The declaration is found for a redefinition and a handler.
        let (_, p) = proc(&cases[0], 0);
        assert!(p.declaration.is_some());
    }

    #[test]
    fn form_signatures() {
        let (_, p) = proc(
            "FORM f TABLES t_a STRUCTURE ty USING p_a p_b TYPE string VALUE(p_c) TYPE c\n\
             p_d LIKE lv p_e TYPE REF TO data VALUE(p_f) CHANGING p_g TYPE csequence\n\
             RAISING cx_a RESUMABLE(cx_b).\nENDFORM.\n",
            0,
        );
        let got: Vec<(&str, Section, bool, Type)> = p
            .signature
            .as_ref()
            .unwrap()
            .iter()
            .map(|p| (p.name.as_str(), p.section, p.by_value, p.ty))
            .collect();
        assert_eq!(
            got,
            [
                ("t_a", Section::Tables, false, Type::Unknown),
                ("p_a", Section::Using, false, Type::Unknown),
                ("p_b", Section::Using, false, Type::String),
                ("p_c", Section::Using, true, Type::C),
                ("p_d", Section::Using, false, Type::Unknown),
                ("p_e", Section::Using, false, Type::Unknown),
                ("p_f", Section::Using, true, Type::Unknown),
                ("p_g", Section::Changing, false, Type::Csequence),
            ]
        );
        assert!(p.readable.is_ok(), "`TYPE REF TO data` names a type");
        assert_eq!(proc("FORM f.\nENDFORM.\n", 0).1.signature, Ok(Vec::new()));
        for opener in [
            "FORM f USING p TYPE STANDARD TABLE.",
            "FORM f USING p TYPE ty-comp OPTIONAL.",
            "FORM f CHANGING a USING b.",
            "FORM f USING.",
            "FORM f USING p ##NEEDED.",
            "FORM f USING VALUE(p) LIKE x.",
            "FORM f p.",
        ] {
            let (_, p) = proc(&format!("{opener}\nENDFORM.\n"), 0);
            assert!(p.signature.is_err(), "{opener}");
        }
    }

    #[test]
    fn resolution_is_by_order_and_uniqueness() {
        let src = class(
            "    METHODS m IMPORTING iv TYPE string.\n",
            "lv_a = 1.\nDATA lv_a TYPE string.\nlv_a = 2.\nDATA(lv_b) = `x`.\n\
             lv_b = 3.\nDATA lv_c TYPE string.\nLOOP AT lt INTO DATA(lv_c).\nENDLOOP.\nlv_c = 4.\n",
        );
        let (step, p) = proc(&src, 0);
        let s = |n: usize| {
            step.statements
                .iter()
                .position(|r| r.len() == 4 && text(&step, r.start + 2) == n.to_string())
                .unwrap()
        };
        assert!(p.resolve("lv_a", s(1)).is_none(), "not declared in front");
        assert_eq!(p.resolve("LV_A", s(2)).map(|e| e.ty), Some(Type::String));
        assert_eq!(p.resolve("lv_b", s(3)).map(|e| e.ty), Some(Type::String));
        assert!(p.resolve("lv_c", s(4)).is_none(), "two entries");
        assert_eq!(
            p.resolve("!iv", s(1)).map(|e| e.kind),
            Some(Kind::Parameter)
        );
        // An inline declaration resolves only after its statement.
        let decl = step
            .statements
            .iter()
            .position(|r| text(&step, r.start) == "DATA" && text(&step, r.start + 2) == "lv_b")
            .unwrap();
        assert!(p.resolve("lv_b", decl).is_none());
        // Types are no data objects.
        let (step, p) = proc(
            &form("TYPES lv TYPE string.\nDATA lv TYPE string.\nlv = 1.\n"),
            0,
        );
        let last = step.statements.len() - 2;
        assert_eq!(p.resolve("lv", last).map(|e| e.kind), Some(Kind::Variable));
    }

    #[test]
    fn closed_procedures() {
        let open = [
            format!("DEFINE mac.\n  WRITE 1.\nEND-OF-DEFINITION.\n{}", form("")),
            format!("INCLUDE zinc.\n{}", form("")),
            form("INCLUDE zinc IF FOUND.\n"),
            form("TEST-SEAM s.\n  lv = 1.\nEND-TEST-SEAM.\n"),
            form("ENHANCEMENT-POINT ep SPOTS es.\n"),
            form("ENHANCEMENT-SECTION es SPOTS sp.\n  lv = 1.\nEND-ENHANCEMENT-SECTION.\n"),
            form("ENHANCEMENT 1 zenh.\n  lv = 1.\nENDENHANCEMENT.\n"),
            // Named `data` or `final`: an entry, a chain element of the
            // file, a parameter of the file.
            form("DATA data TYPE i.\n"),
            form("LOOP AT lt INTO DATA(final).\nENDLOOP.\n"),
            form("lt = VALUE #( FOR data IN lt2 ( data ) ).\n"),
            format!(
                "DATA: BEGIN OF data,\n  a TYPE i,\nEND OF data.\n{}",
                form("")
            ),
            format!("CONSTANTS final TYPE i VALUE 1.\n{}", form("")),
            class("    CLASS-DATA data TYPE i.\n    METHODS m.\n", ""),
            class(
                "    METHODS m.\n    METHODS n IMPORTING !data TYPE i.\n",
                "",
            ),
            class(
                "    METHODS m.\n    METHODS n RETURNING VALUE(final) TYPE i.\n",
                "",
            ),
            format!("{}FORM g USING data TYPE i.\nENDFORM.\n", form("")),
            format!(
                "{}FORM g USING x TYPE STANDARD TABLE data.\nENDFORM.\n",
                form("")
            ),
        ];
        for src in &open {
            let (_, p) = proc(src, 0);
            assert!(p.closed.is_err(), "{src}");
        }
        let closed = [
            form("DATA lv TYPE i.\n"),
            format!("INCLUDE TYPE ty_x.\n{}", form("")),
            form("DATA BEGIN OF ls.\nINCLUDE STRUCTURE ty_x.\nDATA END OF ls.\n"),
            format!("{}FORM g USING x TYPE REF TO data.\nENDFORM.\n", form("")),
            class(
                "    METHODS m IMPORTING ir TYPE REF TO data.\n",
                "DATA lr TYPE REF TO data.\n",
            ),
            // In another procedure: not in this P.
            format!("{}{}", form(""), form("TEST-SEAM s.\nEND-TEST-SEAM.\n")),
        ];
        for src in &closed {
            let (_, p) = proc(src, 0);
            assert_eq!(p.closed, Ok(()), "{src}");
        }
    }

    #[test]
    fn dynamic_access() {
        for body in [
            "ASSIGN (lv_name) TO <fs>.\n",
            "ASSIGN lo->(lv_name) TO <fs>.\n",
            "ASSIGN ('LV_X') TO <fs>.\n",
            "CALL METHOD (lv_m).\n",
            "LOOP AT lt INTO ls WHERE (lv_cond).\nENDLOOP.\n",
            "IMPORT (lt_tab) FROM MEMORY ID 'X'.\n",
        ] {
            let (_, p) = proc(&form(body), 0);
            assert!(p.dynamic.is_some(), "{body}");
        }
        for body in [
            "lv = get( lv_name ).\n",
            "lv = lv_x+2(3).\n",
            "WRITE 'Total'(001).\n",
            "DATA(lv) = 1.\n",
            "lv = a * ( b + c ).\n",
        ] {
            let (_, p) = proc(&form(body), 0);
            assert!(p.dynamic.is_none(), "{body}");
        }
    }

    #[test]
    fn occurrences() {
        let (step, p) = proc(
            &form(
                "DATA lv TYPE i.\nDATA ls TYPE ty.\nlv = 1.\nls-lv = !lv + 2.\nlo->lv = lv+1.\n\
                 x = zcl=>lv.\nWRITE |{ lv }|.\nWRITE 'lv'.\nIF lv IS INITIAL.\nENDIF.\n",
            ),
            0,
        );
        let lv = p.named("lv").next().unwrap();
        let got: Vec<String> = p
            .occurrences(lv)
            .iter()
            .map(|&k| text(&step, k).to_string())
            .collect();
        // `ls-lv` is an occurrence of `ls`, `lo->lv` and `zcl=>lv` are
        // components, a literal is no `WORD`.
        assert_eq!(got, ["lv", "!lv", "lv+1", "lv", "lv"]);
        let ls = p.named("ls").next().unwrap();
        assert_eq!(p.occurrences(ls).len(), 1);
        assert!(
            p.occurrences_outside("lv", &(0..step.tokens().len()))
                .is_empty()
        );
    }

    #[test]
    fn the_class_facts_of_condition_5() {
        let src = class("    METHODS m.\n    DATA Condense TYPE i.\n", "");
        let step = Step::new(src).unwrap();
        let f = file(&step);
        let c = f.class(&step, "lcl");
        assert!(c.block && !c.inherits && c.has_word("CONDENSE") && !c.has_word("lines"));
        let src = format!(
            "CLASS lcl DEFINITION DEFERRED.\n{}",
            class("    METHODS m.\n", "")
                .replace("lcl DEFINITION.", "lcl DEFINITION INHERITING FROM x.")
        );
        let step = Step::new(src).unwrap();
        let f = file(&step);
        let c = f.class(&step, "lcl");
        assert!(c.block && c.inherits);
        assert!(!f.class(&step, "other").block);
    }

    #[test]
    fn built_once_per_step_input_and_procedure() {
        let src = class("    METHODS m.\n", "DATA lv TYPE i.\n");
        let step = Step::new(src.clone()).unwrap();
        let before = builds();
        let f = file(&step);
        let o = f.procedures(&step)[0];
        for _ in 0..100 {
            let g = file(&step);
            let p = g.procedure(&step, o);
            assert_eq!(p.opener, o);
        }
        assert_eq!(builds(), (before.0 + 1, before.1 + 1));
        // Another input builds again, and so does the first text after it
        // (the memo holds the last input), once.
        let other = Step::new(src.replace("lv", "lv2")).unwrap();
        file(&other).procedure(&other, o);
        let again = Step::new(src).unwrap();
        file(&again).procedure(&again, o);
        file(&again).procedure(&again, o);
        assert_eq!(builds(), (before.0 + 3, before.1 + 3));
    }
}
