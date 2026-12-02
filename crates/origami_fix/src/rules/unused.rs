//! The shared terms of the warning rules ABAP-FIX-043 and ABAP-FIX-044
//! (docs/REWRITES.md, "Warnings without a change"): the procedures of a
//! file, whether a procedure is **analysable**, whether a token of its body
//! **mentions** a name, whether a declaration is **marked as needed**, and
//! whether a body is **empty**.
//!
//! [`Warnings`] is built once per rule call. What a procedure needs (its
//! analysability, its index of mentions, its emptiness) is computed the first
//! time it is asked for and kept, so a procedure with thousands of
//! declarations or parameters is read once, not once per candidate. The facts
//! of the whole file (the macros it defines, the statements `format` does
//! not recognize) are read once as well.

use super::blocks::Blocks;
use super::shared::contains_word;
use super::structure_level::lead_at;
use super::terms::Terms;
use crate::Step;
use origami_abap::block_pairs::Role;
use origami_abap::kinds::*;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// The lead words of the statements that hide a use of a name
/// (condition 4 of "analysable").
const HIDING: &[&str] = &[
    "TEST-SEAM",
    "TEST-INJECTION",
    "ENHANCEMENT-POINT",
    "ENHANCEMENT-SECTION",
    "ENHANCEMENT",
];

/// The lead words of the statements that leave a body empty (condition 7
/// of ABAP-FIX-043).
const NOT_EXECUTABLE: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "ASSERT",
    "BREAK-POINT",
    "LOG-POINT",
];

/// The facts of the whole file.
struct Facts {
    /// The lower-case names of the macros that `DEFINE` statements define.
    macros: HashSet<String>,
}

/// One procedure: its body and what is known of it.
pub struct Body<'a> {
    /// The statements between the opener and the closer.
    pub statements: Range<usize>,
    /// The procedure is analysable.
    pub analysable: bool,
    /// Condition 7 of ABAP-FIX-043: no statement of the body does anything.
    pub empty: bool,
    step: &'a Step,
    terms: &'a Terms<'a>,
    /// The lower-case runs of letters, digits and `_` of the tokens of the
    /// body, each with the tokens that hold it, in token order. Built the
    /// first time a name is looked up.
    index: OnceCell<HashMap<String, Vec<usize>>>,
}

pub struct Warnings<'a> {
    step: &'a Step,
    terms: &'a Terms<'a>,
    blocks: &'a Blocks<'a>,
    facts: OnceCell<Facts>,
    bodies: RefCell<HashMap<usize, Rc<Body<'a>>>>,
}

impl<'a> Warnings<'a> {
    pub fn new(step: &'a Step, terms: &'a Terms<'a>, blocks: &'a Blocks<'a>) -> Warnings<'a> {
        Warnings {
            step,
            terms,
            blocks,
            facts: OnceCell::new(),
            bodies: RefCell::new(HashMap::new()),
        }
    }

    /// The openers of the procedures of the file: the statements with the
    /// lead word `METHOD`, `FORM` or `FUNCTION` that the structural pass
    /// pairs with a closer.
    pub fn procedures(&self) -> Vec<usize> {
        (0..self.step.statements.len())
            .filter(|&k| {
                matches!(self.blocks.lead(k), Some("METHOD" | "FORM" | "FUNCTION"))
                    && matches!(self.step.block_role(k), Some(Role::Opener(_)))
                    && self.blocks.closer(k).is_some()
            })
            .collect()
    }

    /// The body of the procedure whose opener is statement `opener`.
    pub fn body(&self, opener: usize) -> Rc<Body<'a>> {
        if let Some(b) = self.bodies.borrow().get(&opener) {
            return Rc::clone(b);
        }
        let b = Rc::new(self.read_body(opener));
        self.bodies.borrow_mut().insert(opener, Rc::clone(&b));
        b
    }

    fn facts(&self) -> &Facts {
        self.facts.get_or_init(|| self.read_facts())
    }

    fn read_facts(&self) -> Facts {
        let (step, terms) = (self.step, self.terms);
        let mut macros = HashSet::new();
        for k in 0..step.statements.len() {
            if self.blocks.lead(k) == Some("DEFINE")
                && let Some(lead) = lead_at(step, &step.statements[k])
                && let Some(name) =
                    (lead + 1..step.statements[k].end).find(|&i| terms.kind(i) != PRAGMA)
                && terms.kind(name) == WORD
            {
                macros.insert(terms.text(name).to_ascii_lowercase());
            }
        }
        Facts { macros }
    }

    fn read_body(&self, opener: usize) -> Body<'a> {
        let (step, terms, blocks) = (self.step, self.terms, self.blocks);
        let closer = blocks.closer(opener).unwrap_or(opener);
        let statements = opener + 1..closer;
        let mut body = Body {
            statements: statements.clone(),
            analysable: false,
            empty: true,
            step,
            terms,
            index: OnceCell::new(),
        };
        // 1. the opener is plain
        let stmt = &step.statements[opener];
        let kinds = |ks: &[u16]| {
            stmt.len() == ks.len() && stmt.clone().zip(ks).all(|(i, &k)| terms.kind(i) == k)
        };
        let plain = match blocks.lead(opener) {
            Some("METHOD") => {
                kinds(&[WORD, WORD, PERIOD]) || kinds(&[WORD, WORD, SELECTOR, WORD, PERIOD])
            }
            Some("FUNCTION") => kinds(&[WORD, WORD, PERIOD]),
            Some("FORM") => {
                stmt.len() >= 3
                    && terms.kind(stmt.start) == WORD
                    && terms.text(stmt.start).eq_ignore_ascii_case("FORM")
                    && terms.kind(stmt.start + 1) == WORD
            }
            _ => false,
        };
        // the emptiness does not depend on the other conditions
        body.empty = !statements.clone().any(|k| {
            let s = &step.statements[k];
            s.clone()
                .any(|i| !matches!(terms.kind(i), PERIOD | COLON | COMMA | PRAGMA))
                && !blocks.lead(k).is_some_and(|w| NOT_EXECUTABLE.contains(&w))
        });
        if !plain {
            return body;
        }
        let facts = self.facts();
        let recognition = step.recognition();
        if recognition.nothing {
            return body;
        }
        let tokens = step.tokens();
        for k in statements {
            let s = &step.statements[k];
            // 2. every statement is recognized: no W003, and not glued to
            // the statement in front of it
            if recognition.unrecognized.contains(&tokens[s.start].start) || tokens[s.start].glued {
                return body;
            }
            // 3. no macro call
            if let Some(first) = s.clone().find(|&i| terms.kind(i) != PRAGMA)
                && terms.kind(first) == WORD
                && facts
                    .macros
                    .contains(&terms.text(first).to_ascii_lowercase())
            {
                return body;
            }
            // 4. no include, test seam, enhancement, `ASSIGN … INCREMENT`
            match blocks.lead(k) {
                Some("INCLUDE") => {
                    let after = lead_at(step, s).map(|l| l + 1);
                    if !after.is_some_and(|a| {
                        a < s.end && (terms.free_is(a, "TYPE") || terms.free_is(a, "STRUCTURE"))
                    }) {
                        return body;
                    }
                }
                Some(w) if HIDING.contains(&w) => return body,
                Some("ASSIGN") if s.clone().any(|i| terms.free_is(i, "INCREMENT")) => {
                    return body;
                }
                _ => {}
            }
            for i in s.clone() {
                match terms.kind(i) {
                    // 3. no verbatim region
                    OPAQUE => return body,
                    // 5. no dynamic specification
                    LPAREN if i + 1 < tokens.len() && terms.glued(i + 1) => {
                        let selector = i > 0 && {
                            let before = terms.text(i - 1);
                            terms.kind(i - 1) == SELECTOR
                                || (terms.kind(i - 1) == WORD
                                    && ["->", "=>", "~"].iter().any(|e| before.ends_with(e)))
                        };
                        if !terms.glued(i) || (terms.glued(i) && selector) {
                            return body;
                        }
                    }
                    _ => {}
                }
            }
        }
        body.analysable = true;
        body
    }

    /// Whether a declaration is marked as needed ("Warnings without a
    /// change"): one of the tokens in `ranges` is a `PRAGMA` `##NEEDED`, or
    /// a comment attached to one starts with `"#EC NEEDED`.
    pub fn marked_needed(&self, ranges: &[Range<usize>]) -> bool {
        let (step, terms) = (self.step, self.terms);
        ranges.iter().any(|r| {
            r.clone().filter(|&i| i < terms.len()).any(|i| {
                (terms.kind(i) == PRAGMA && terms.text(i).eq_ignore_ascii_case("##NEEDED"))
                    || [TriviaPosition::Leading, TriviaPosition::Trailing]
                        .into_iter()
                        .any(|p| {
                            step.comments(TokenIndex(i as u32), p).any(|c| {
                                let t = c.text(&step.text);
                                t.len() >= 11
                                    && t.as_bytes()[..11].eq_ignore_ascii_case(b"\"#EC NEEDED")
                            })
                        })
            })
        })
    }

    /// The first token of the first element of the declaration statement
    /// `k`: behind the lead word, and behind a colon that follows it, pragmas
    /// in front of the colon apart. The tokens in front of it are the part of
    /// the statement that every element shares.
    pub fn first_element(&self, k: usize) -> Option<usize> {
        let stmt = &self.step.statements[k];
        let lead = lead_at(self.step, stmt)?;
        let colon = (lead + 1..stmt.end - 1).find(|&i| self.terms.kind(i) != PRAGMA);
        Some(match colon {
            Some(c) if self.terms.kind(c) == COLON => c + 1,
            _ => lead + 1,
        })
    }
}

impl<'a> Body<'a> {
    /// Whether a token of the body mentions `name` ("Warnings without a
    /// change"), leaving out the tokens in `outside` (the extent of a
    /// declaration), pragmas never counted. A name without a run of
    /// letters, digits or `_` is taken as mentioned.
    pub fn mentions(&self, name: &str, outside: Option<&Range<usize>>) -> bool {
        let Some(run) = runs(name).next() else {
            return true;
        };
        let index = self.index.get_or_init(|| self.build_index());
        let Some(tokens) = index.get(&run.to_ascii_lowercase()) else {
            return false;
        };
        tokens.iter().any(|&i| {
            !outside.is_some_and(|r| r.contains(&i)) && contains_word(self.terms.text(i), name)
        })
    }

    fn build_index(&self) -> HashMap<String, Vec<usize>> {
        let mut index: HashMap<String, Vec<usize>> = HashMap::new();
        for k in self.statements.clone() {
            for i in self.step.statements[k].clone() {
                if self.terms.kind(i) == PRAGMA {
                    continue;
                }
                for run in runs(self.terms.text(i)) {
                    let tokens = index.entry(run.to_ascii_lowercase()).or_default();
                    if tokens.last() != Some(&i) {
                        tokens.push(i);
                    }
                }
            }
        }
        index
    }
}

/// The maximal runs of ASCII letters, digits and `_` of `text`.
fn runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|r| !r.is_empty())
}
