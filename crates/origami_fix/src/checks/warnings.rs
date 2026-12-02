//! The shared terms of the warning rules (docs/REWRITES.md, "Warnings
//! without a change") as the checks of ABAP-FIX-043 and 044 read them: the
//! mention of a name, the analysable procedure, the needed marking and the
//! empty body. E5 does not hold these; only the checks use this module.
//!
//! [`facts`] memoizes them like E5: once per step input (keyed by the step's
//! text) for what the file holds, and once per procedure opener for each
//! body ([`Facts::body`]), so that the checks of n findings in one procedure
//! build them once, not n times.
//!
//! Where docs/REWRITES.md is ambiguous, this module takes the stricter
//! reading (the one that reports less); each such place says so in its
//! comment ("Reading:").

use super::e5;
use super::terms::{free, glued, kind, text, word_in};
use crate::Step;
use origami_abap::kinds::{COLON, COMMA, LPAREN, OPAQUE, PERIOD, PRAGMA, SELECTOR, WORD};
use origami_syntax::{Code, LangOptions, SourceText, TokenIndex, TriviaPosition};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

/// The lead words that make a body not analysable (condition 4), besides
/// `INCLUDE` and `ASSIGN … INCREMENT`.
const INSERTING: &[&str] = &[
    "TEST-SEAM",
    "TEST-INJECTION",
    "ENHANCEMENT-POINT",
    "ENHANCEMENT-SECTION",
    "ENHANCEMENT",
];

/// The lead words of the statements that do not make a body non-empty
/// (ABAP-FIX-043, condition 7).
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

/// What the file holds for the warning checks, besides E5.
#[derive(Debug)]
pub(super) struct Facts {
    /// The step's text: the memo's key.
    text: String,
    /// The statements `format` does not recognize: those it reports W003
    /// for, and those it leaves as written because their first token is
    /// glued to the previous statement.
    unrecognized: HashSet<usize>,
    /// `format` leaves a statement nested too deep as written (W004).
    too_deep: bool,
    /// The names of the macros that `DEFINE` statements define, lower case.
    macros: HashSet<String>,
    /// The openers of the method implementations in a block of `CLASS c
    /// IMPLEMENTATION`, by c and the method's name, lower case.
    methods: HashMap<(String, String), Vec<usize>>,
    bodies: RefCell<HashMap<usize, Rc<Body>>>,
}

/// The body of one procedure: the statements between its opener and its
/// closer.
#[derive(Debug)]
pub(super) struct Body {
    /// `Err` with the condition that fails when the procedure is not
    /// analysable.
    pub analysable: Result<(), String>,
    /// No statement of the body is executable (ABAP-FIX-043, condition 7).
    pub empty: bool,
    /// The tokens of the body that are no pragma, by each maximal run of
    /// letters, digits and `_` in their text, lower case.
    runs: HashMap<String, Vec<usize>>,
}

thread_local! {
    /// The facts of the last step input asked for.
    static MEMO: RefCell<Option<Rc<Facts>>> = const { RefCell::new(None) };
    /// How often the facts of a file and of a body were built on this
    /// thread.
    static BUILDS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// The facts of the file of `step`, built once per step input.
pub(super) fn facts(step: &Step, file: &e5::File) -> Rc<Facts> {
    MEMO.with(|memo| {
        if let Some(f) = memo.borrow().as_ref().filter(|f| f.text == step.text) {
            return Rc::clone(f);
        }
        let f = Rc::new(Facts::build(step, file));
        *memo.borrow_mut() = Some(Rc::clone(&f));
        f
    })
}

/// How often the facts of a file and of a body were built on this thread.
#[cfg(test)]
pub(super) fn builds() -> (usize, usize) {
    BUILDS.with(Cell::get)
}

fn count(file: usize, body: usize) {
    BUILDS.with(|b| {
        let (f, p) = b.get();
        b.set((f + file, p + body));
    });
}

/// The first token of statement `s` that is not a pragma.
pub(super) fn first(step: &Step, s: usize) -> usize {
    let r = &step.statements[s];
    r.clone()
        .find(|&k| kind(step, k) != PRAGMA)
        .unwrap_or(r.start)
}

/// The name of the method that the `METHOD` statement `o` opens: the token
/// behind `METHOD` and every token glued to it up to the period or a pragma
/// (`get`, `if_x~get`), lower case.
pub(super) fn method_name(step: &Step, o: usize) -> String {
    let r = &step.statements[o];
    let mut k = first(step, o) + 1;
    let mut name = String::new();
    while k < r.end && kind(step, k) != PERIOD && kind(step, k) != PRAGMA {
        if !name.is_empty() && !glued(step, k) {
            break;
        }
        name.push_str(text(step, k));
        k += 1;
    }
    name.to_ascii_lowercase()
}

/// The class c of a statement `CLASS c DEFINITION` or `CLASS c
/// IMPLEMENTATION` (`what`), lower case.
pub(super) fn class_of(step: &Step, s: usize, what: &str) -> Option<String> {
    let r = &step.statements[s];
    let p = first(step, s);
    (word_in(step, p, &["CLASS"])
        && p + 2 < r.end
        && kind(step, p + 1) == WORD
        && free(step, p + 2, &[what]))
    .then(|| e5::key(text(step, p + 1)))
}

impl Facts {
    fn build(step: &Step, file: &e5::File) -> Facts {
        count(1, 0);
        // Reading of "analysable", condition 2: what `format` recognizes is
        // what its run on this text with the default options and nothing
        // quarantined parses.
        let none = BTreeSet::new();
        let laid = origami_abap::format(
            &SourceText::from_normalized(step.text.as_str()),
            &LangOptions::default(),
            &none,
            &none,
            false,
        );
        let starts: Vec<u32> = step
            .statements
            .iter()
            .map(|r| step.tokens()[r.start].start)
            .collect();
        let mut unrecognized = HashSet::new();
        let mut too_deep = false;
        for d in &laid.diagnostics {
            match d.code {
                Code::W003 => {
                    let s = starts.partition_point(|&x| x <= d.start);
                    unrecognized.insert(s.saturating_sub(1));
                }
                Code::W004 => too_deep = true,
                _ => {}
            }
        }
        // Reading: a statement whose first token is glued to the previous
        // statement is left as written by `format`, without W003; it is not
        // recognized either.
        for (s, r) in step.statements.iter().enumerate() {
            if s > 0 && glued(step, r.start) && kind(step, r.start) != OPAQUE {
                unrecognized.insert(s);
            }
        }
        let mut macros = HashSet::new();
        let mut methods: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for s in 0..step.statements.len() {
            if file.lead(s) == Some("DEFINE") {
                let p = first(step, s);
                if p + 1 < step.statements[s].end && kind(step, p + 1) == WORD {
                    macros.insert(text(step, p + 1).to_ascii_lowercase());
                }
            }
        }
        for o in file.procedures(step) {
            if file.lead(o) != Some("METHOD") {
                continue;
            }
            if let Some(c) = file
                .parent(o)
                .and_then(|a| class_of(step, a, "IMPLEMENTATION"))
            {
                methods
                    .entry((c, method_name(step, o)))
                    .or_default()
                    .push(o);
            }
        }
        Facts {
            text: step.text.clone(),
            unrecognized,
            too_deep,
            macros,
            methods,
            bodies: RefCell::new(HashMap::new()),
        }
    }

    /// The openers of the implementations of method `m` in the blocks of
    /// `CLASS c IMPLEMENTATION` (both lower case).
    pub fn methods(&self, c: &str, m: &str) -> &[usize] {
        self.methods
            .get(&(c.to_string(), m.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    /// The body of the procedure opened by statement `o`, built once per
    /// step input and opener.
    pub fn body(&self, step: &Step, file: &e5::File, o: usize) -> Rc<Body> {
        debug_assert!(self.text == step.text, "facts of another step");
        if let Some(b) = self.bodies.borrow().get(&o) {
            return Rc::clone(b);
        }
        let b = Rc::new(Body::build(step, file, self, o));
        self.bodies.borrow_mut().insert(o, Rc::clone(&b));
        b
    }
}

/// Whether the opener `o` is plain ("analysable", condition 1). Reading:
/// "`METHOD name.`" and "`FUNCTION name.`" are exactly these tokens, the
/// name one `WORD` or, for a method, `i~m` (a `WORD`, the selector `~`, a
/// `WORD`); "`FORM name …`" starts with the `WORD` `FORM` and a `WORD`. A
/// pragma anywhere in a `METHOD` or `FUNCTION` opener, or in front of
/// `FORM`, makes it not plain.
fn plain_opener(step: &Step, file: &e5::File, o: usize) -> bool {
    let r = &step.statements[o];
    let s = r.start;
    let at = |k: usize, want: u16| s + k < r.end && kind(step, s + k) == want;
    match file.lead(o) {
        Some("METHOD") => {
            word_in(step, s, &["METHOD"])
                && at(1, WORD)
                && ((r.len() == 3 && at(2, PERIOD))
                    || (r.len() == 5
                        && at(2, SELECTOR)
                        && text(step, s + 2) == "~"
                        && at(3, WORD)
                        && at(4, PERIOD)))
        }
        Some("FORM") => word_in(step, s, &["FORM"]) && at(1, WORD),
        Some("FUNCTION") => {
            word_in(step, s, &["FUNCTION"]) && r.len() == 3 && at(1, WORD) && at(2, PERIOD)
        }
        _ => false,
    }
}

/// Whether the `(` at `k` is a dynamic specification ("analysable",
/// condition 5): its next token is glued to it, and it is either not glued
/// to the token before it or glued to a selector. Reading: as in E5's
/// "Dynamic access", the lexer reads `lo->(name)` as the `WORD` `lo->` and a
/// glued `(`, so a `(` glued to a `WORD` that ends in `->`, `=>` or `~`
/// counts as glued to a selector.
fn dynamic(step: &Step, k: usize) -> bool {
    let after_selector = k > 0
        && (kind(step, k - 1) == SELECTOR
            || (kind(step, k - 1) == WORD
                && ["->", "=>", "~"]
                    .iter()
                    .any(|x| text(step, k - 1).ends_with(x))));
    kind(step, k) == LPAREN
        && k + 1 < step.tokens().len()
        && glued(step, k + 1)
        && (!glued(step, k) || after_selector)
}

impl Body {
    fn build(step: &Step, file: &e5::File, facts: &Facts, o: usize) -> Body {
        count(0, 1);
        let n = step.statements.len();
        let closer = step.block_pair(o).unwrap_or(n).min(n);
        let statements = o + 1..closer;
        let end = step
            .statements
            .get(closer)
            .map_or(step.tokens().len(), |r| r.start);
        let tokens = step.statements[o].end..end;

        let analysable = analysable(step, file, facts, o, statements.clone(), tokens.clone());

        // ABAP-FIX-043, condition 7. A statement without a lead word (an
        // assignment, a method call) is executable, as example 1 there
        // shows.
        let empty = !statements.clone().any(|s| {
            step.statements[s]
                .clone()
                .any(|k| !matches!(kind(step, k), PERIOD | COLON | COMMA | PRAGMA))
                && !file.lead(s).is_some_and(|w| NOT_EXECUTABLE.contains(&w))
        });

        let mut runs: HashMap<String, Vec<usize>> = HashMap::new();
        for k in tokens.filter(|&k| kind(step, k) != PRAGMA) {
            let lower = text(step, k).to_ascii_lowercase();
            for run in lower
                .split(|c: char| !inner(c as u32))
                .filter(|r| !r.is_empty())
            {
                let at = runs.entry(run.to_string()).or_default();
                if at.last() != Some(&k) {
                    at.push(k);
                }
            }
        }
        Body {
            analysable,
            empty,
            runs,
        }
    }

    /// The first token of the body outside `excluded` that mentions `name`.
    pub fn mention(&self, step: &Step, name: &str, excluded: &Range<usize>) -> Option<usize> {
        let name = name.to_ascii_lowercase();
        let run = name
            .split(|c: char| !inner(c as u32))
            .find(|r| !r.is_empty());
        let candidates: Vec<usize> = match run {
            // Each mention of the name holds its first run as a maximal run.
            Some(run) => self.runs.get(run).cloned().unwrap_or_default(),
            None => {
                let mut all: Vec<usize> = self.runs.values().flatten().copied().collect();
                all.sort_unstable();
                all.dedup();
                all
            }
        };
        candidates
            .into_iter()
            .filter(|k| !excluded.contains(k))
            .find(|&k| mentions(text(step, k), &name))
    }
}

/// "analysable" for the procedure opened by `o`, whose body is `statements`
/// and `tokens`: `Err` names the condition that fails.
fn analysable(
    step: &Step,
    file: &e5::File,
    facts: &Facts,
    o: usize,
    statements: Range<usize>,
    tokens: Range<usize>,
) -> Result<(), String> {
    let at = |s: usize| {
        let k = first(step, s);
        format!("`{}` at token {k}", text(step, k))
    };
    if !plain_opener(step, file, o) {
        return Err(format!(
            "condition 1 of \"analysable\": the opener `{}` is not plain",
            step.statements[o]
                .clone()
                .map(|k| text(step, k))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    // Reading: a statement nested too deep is left unparsed by `format`
    // (W004, reported once per file), so with one in the file no body is
    // known to be recognized.
    if facts.too_deep {
        return Err(
            "condition 2 of \"analysable\": `format` leaves a statement of the file nested too deep unparsed (W004)"
                .into(),
        );
    }
    if let Some(s) = statements.clone().find(|s| facts.unrecognized.contains(s)) {
        return Err(format!(
            "condition 2 of \"analysable\": the statement {} is not recognized",
            at(s)
        ));
    }
    for s in statements.clone() {
        let f = first(step, s);
        if kind(step, f) == WORD && facts.macros.contains(&text(step, f).to_ascii_lowercase()) {
            return Err(format!(
                "condition 3 of \"analysable\": the statement {} calls a macro",
                at(s)
            ));
        }
    }
    if let Some(k) = tokens.clone().find(|&k| kind(step, k) == OPAQUE) {
        return Err(format!(
            "condition 3 of \"analysable\": token {k} is a verbatim region"
        ));
    }
    for s in statements {
        let r = &step.statements[s];
        let f = first(step, s);
        let bad = match file.lead(s) {
            Some("INCLUDE") => !(f + 1 < r.end && free(step, f + 1, &["TYPE", "STRUCTURE"])),
            Some("ASSIGN") => r.clone().any(|k| free(step, k, &["INCREMENT"])),
            Some(w) => INSERTING.contains(&w),
            None => false,
        };
        if bad {
            return Err(format!(
                "condition 4 of \"analysable\": the statement {}",
                at(s)
            ));
        }
    }
    if let Some(k) = tokens.clone().find(|&k| dynamic(step, k)) {
        return Err(format!(
            "condition 5 of \"analysable\": the `(` at token {k} is a dynamic specification"
        ));
    }
    Ok(())
}

/// A letter `A` to `Z` or `a` to `z`, a digit or `_`.
fn inner(c: u32) -> bool {
    char::from_u32(c).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether a token text mentions `name` (lower case): contains it, letter
/// case ignored, where neither the character in front of it nor the one
/// behind it is a letter, a digit or `_`.
pub(super) fn mentions(token: &str, name: &str) -> bool {
    let hay = token.to_ascii_lowercase();
    let (b, n) = (hay.as_bytes(), name.as_bytes());
    if n.is_empty() || n.len() > b.len() {
        return false;
    }
    (0..=b.len() - n.len()).any(|at| {
        let end = at + n.len();
        &b[at..end] == n
            && (at == 0 || !inner(u32::from(b[at - 1])))
            && (end == b.len() || !inner(u32::from(b[end])))
    })
}

/// The tokens whose marking counts for the chain element `e` of statement
/// `s`, or for the extent `e` that starts in statement `s`: the tokens in
/// front of the statement's first element (the lead word, the pragmas in
/// front of the colon, the colon), those of `e`, and the comma or period
/// that ends it. Reading: the lead word's comments and the comma or period
/// behind the element count as well.
pub(super) fn marking_tokens(step: &Step, s: usize, e: &Range<usize>) -> Vec<usize> {
    let r = &step.statements[s];
    let first_element = super::context::elements(step, r)
        .first()
        .map_or(r.start, |x| x.start);
    let mut out: Vec<usize> = (r.start..first_element.min(e.start)).collect();
    out.extend(e.start..(e.end + 1).min(step.tokens().len()));
    out
}

/// What marks one of `tokens` as needed: a pragma `##NEEDED`, or a comment
/// attached to it that starts with `"#EC NEEDED` (letter case ignored).
pub(super) fn marked(step: &Step, tokens: &[usize]) -> Option<String> {
    const EC: &[u8] = b"\"#EC NEEDED";
    for &k in tokens {
        if kind(step, k) == PRAGMA && text(step, k).eq_ignore_ascii_case("##NEEDED") {
            return Some(format!("the pragma `{}` at token {k}", text(step, k)));
        }
        for position in [TriviaPosition::Leading, TriviaPosition::Trailing] {
            for c in step.comments(TokenIndex(k as u32), position) {
                let t = &step.text.as_bytes()[c.start as usize..c.end as usize];
                if t.len() >= EC.len() && t[..EC.len()].eq_ignore_ascii_case(EC) {
                    return Some(format!("a comment `\"#EC NEEDED` at token {k}"));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Finding, WarningRule, rewrite_and_warn};
    use std::time::Instant;

    /// A finding of ABAP-FIX-044 for the name of every `DATA` statement.
    fn every_data(step: &Step) -> Vec<Finding> {
        step.statements
            .iter()
            .filter(|r| text(step, r.start) == "DATA")
            .map(|r| {
                let name = text(step, r.start + 1).to_ascii_uppercase();
                Finding {
                    rule: "ABAP-FIX-044",
                    token: TokenIndex(r.start as u32 + 1),
                    message: format!("ABAP-FIX-044: variable `{name}` is never used"),
                    name,
                }
            })
            .collect()
    }

    /// A finding of ABAP-FIX-043 for every word `p…` in front of `TYPE`.
    fn every_parameter(step: &Step) -> Vec<Finding> {
        (1..step.tokens().len())
            .filter(|&k| text(step, k - 1).starts_with('p') && text(step, k) == "TYPE")
            .map(|k| {
                let name = text(step, k - 1).to_ascii_uppercase();
                Finding {
                    rule: "ABAP-FIX-043",
                    token: TokenIndex(k as u32 - 1),
                    message: format!(
                        "ABAP-FIX-043: parameter `{name}` is never used in method `GET`"
                    ),
                    name,
                }
            })
            .collect()
    }

    /// Runs `rule` with its registered check on `src`; every finding must
    /// be confirmed. Returns how often E5 and the facts were built.
    fn run(src: &str, id: &'static str, findings: fn(&Step) -> Vec<Finding>) -> [usize; 4] {
        let check = crate::checks::WARNING_CHECKS
            .iter()
            .find(|c| c.0 == id)
            .map(|c| c.1);
        let rule = WarningRule {
            id,
            code: Code::W007,
            findings,
            check,
        };
        let (e5_before, before) = (e5::builds(), builds());
        let start = Instant::now();
        let r = rewrite_and_warn(src, &[], &[rule], None);
        let took = start.elapsed();
        assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics.first());
        let n = r.findings.len();
        // A measurement for the record, not a bound that could flake.
        eprintln!("{n} findings of {id} in one procedure checked in {took:?}");
        let (e5_after, after) = (e5::builds(), builds());
        [
            e5_after.0 - e5_before.0,
            e5_after.1 - e5_before.1,
            after.0 - before.0,
            after.1 - before.1,
        ]
    }

    #[test]
    fn n_findings_in_one_procedure_build_e5_and_the_facts_once() {
        // E5 and the facts of "Warnings without a change" are built once per
        // step input and procedure, not once per finding.
        let n = 300;
        let body: String = (0..n).map(|i| format!("  DATA lv_{i} TYPE i.\n")).collect();
        let src = format!("FORM f.\n{body}  WRITE 1.\nENDFORM.\n");
        assert_eq!(every_data(&Step::new(src.clone()).unwrap()).len(), n);
        assert_eq!(run(&src, "ABAP-FIX-044", every_data), [1, 1, 1, 1]);

        let params: String = (0..n).map(|i| format!(" p{i} TYPE i")).collect();
        let src = format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING{params}.\nENDCLASS.\n\
             CLASS lcl IMPLEMENTATION.\n  METHOD get.\n    WRITE 1.\n  ENDMETHOD.\nENDCLASS.\n"
        );
        assert_eq!(every_parameter(&Step::new(src.clone()).unwrap()).len(), n);
        assert_eq!(run(&src, "ABAP-FIX-043", every_parameter), [1, 1, 1, 1]);
    }

    #[test]
    fn a_mention_is_bounded_by_no_letter_digit_or_underscore() {
        for t in [
            "iv_id",
            "!iv_id",
            "iv_id-comp",
            "lv_x+iv_id",
            "<iv_id>",
            "'IV_ID'",
            "ls_s-iv_id",
            "|id: {",
        ] {
            let want = t != "|id: {";
            assert_eq!(mentions(t, "iv_id"), want, "{t}");
        }
        for t in ["iv_id2", "xiv_id", "iv_idx", "_iv_id"] {
            assert!(!mentions(t, "iv_id"), "{t}");
        }
        assert!(mentions("<LS_LINE>-a", "<ls_line>"));
        assert!(mentions("a_a_a b a_a", "a_a"));
    }
}
