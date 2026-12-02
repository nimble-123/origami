//! The F.3 checks of ABAP-FIX-022 to 026 against docs/REWRITES.md, through
//! the real pipeline (see `checks.rs`): each must accept every rewrite of
//! the specification and reject every excluded form, wrong report and wrong
//! result (W005, statement unchanged). These rules remove and split
//! statements (engine stage E2).

mod common;

use common::{accepted, edit, find, ix, kept, new, rejected, rejected_by, rejected_for, run};
use origami_abap::kinds::{COLON, COMMA};
use origami_fix::{Edit, Item, Step};
use origami_syntax::Code;
use std::ops::Range;

fn text(step: &Step, i: usize) -> &str {
    step.token_text(ix(i))
}

fn glued(step: &Step, i: usize) -> bool {
    step.tokens()[i].glued
}

fn kind(step: &Step, i: usize) -> u16 {
    step.tokens()[i].kind
}

/// The statements whose first token is `word` (any letter case), by
/// occurrence.
fn statement(step: &Step, word: &str, nth: usize) -> Range<usize> {
    step.statements
        .iter()
        .filter(|r| text(step, r.start).eq_ignore_ascii_case(word))
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}. statement `{word}`"))
        .clone()
}

/// Removes the statements `nths` (indices into the statements of the
/// input) under `rule`, each anchored at its first token.
fn removing(rule: &'static str, nths: &'static [usize]) -> impl Fn(&Step) -> Vec<Edit> {
    move |s| {
        nths.iter()
            .map(|&n| {
                let r = s.statements[n].clone();
                edit(rule, r.start, r, Vec::new())
            })
            .collect()
    }
}

/// The token ranges after `from` up to the period of the statement `r`,
/// separated by the commas outside brackets, each with the comma after it.
fn elements(step: &Step, from: usize, r: &Range<usize>) -> Vec<(Range<usize>, Option<usize>)> {
    let mut depth = 0i32;
    let mut start = from;
    let mut out = Vec::new();
    for k in from..r.end - 1 {
        match text(step, k) {
            t if t.ends_with('(') || t == "(" || t == "[" => depth += 1,
            ")" | "]" => depth -= 1,
            _ => {}
        }
        if kind(step, k) == COMMA && depth == 0 {
            out.push((start..k, Some(k)));
            start = k + 1;
        }
    }
    out.push((start..r.end - 1, None));
    out
}

// ---- ABAP-FIX-022 -------------------------------------------------------------

const R22: &str = "ABAP-FIX-022";

fn ok22(src: &str, nths: &'static [usize], expected: &str) {
    accepted(&run(R22, src, removing(R22, nths)), expected);
}

#[test]
fn fix_022_examples_pass() {
    ok22("lv_percent = '0.1'..\n", &[1], "lv_percent = '0.1'.\n");
    ok22(
        "LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).\n  ...\nENDLOOP.\n",
        &[1, 2, 3],
        "LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).\nENDLOOP.\n",
    );
    ok22(
        "\" next step\n:,.\nlv_x = 2.\n",
        &[0],
        "\" next step\nlv_x = 2.\n",
    );
}

#[test]
fn fix_022_accepts_a_token_behind_that_is_not_glued() {
    // Condition 3: the token behind is not glued, or there is none.
    ok22("x = 1..\n", &[1], "x = 1.\n");
    ok22("...\ny = 2.\n", &[0, 1, 2], "\ny = 2.\n");
    ok22("x = 1.\n:,.\n", &[1], "x = 1.\n");
    ok22("x = 1.\n...\n", &[1, 2, 3], "x = 1.\n");
    ok22(". y = 2.\n", &[0], "y = 2.\n");
    // A run with a comment in front: the token behind starts the next line.
    ok22(
        "x = 1.\n\" c\n..\ny = 2.\n",
        &[1, 2],
        "x = 1.\n\" c\ny = 2.\n",
    );
}

/// Each removed statement rejected by F.3 for condition 3, nothing
/// rewritten. The pipeline may blame the statement behind as well (F.2:
/// the glue of its first token changes when the statement in front goes).
fn no22_glued(src: &str, nths: &'static [usize]) {
    let r = run(R22, src, removing(R22, nths));
    assert_eq!(r.text, None, "{src}: rewritten although rejected");
    let ours = |m: &str| m.contains(R22) && m.contains("F.3") && m.contains("Pattern 3");
    let messages: Vec<&str> = r.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages.iter().filter(|m| ours(m)).count(),
        nths.len(),
        "{src} {nths:?}: {messages:?}"
    );
    assert!(
        r.diagnostics.iter().all(|d| d.code == Code::W005
            && d.message.contains(R22)
            && (ours(&d.message) || d.message.contains("F.2"))),
        "{src} {nths:?}: {messages:?}"
    );
}

#[test]
fn fix_022_rejects_a_glued_token_behind() {
    // Condition 3. Behind a comment line, at the start of the file.
    no22_glued("\" c\n.y = 2.\n", &[0]);
    no22_glued(".REPORT z.\n", &[0]);
    // Behind another statement, also in one line.
    no22_glued("x = 1.\n.y = 2.\n", &[1]);
    no22_glued("x = 1..y = 2.\n", &[1]);
    no22_glued("...y = 2.\n", &[0, 1, 2]);
    no22_glued(":,.y = 1.\n", &[0]);
    // The specification's "Not rewritten": the third period carries the
    // comment and stays (condition 2), glued to the second.
    no22_glued(
        "LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n",
        &[1, 2],
    );
    // The period with the end-of-line comment is not taken; the one after
    // the line break is, and `y` is glued to it.
    no22_glued("x = 1.\n. \" c\n.y = 2.\n", &[2]);
    // Only a part of a run: the token behind the whole run counts.
    no22_glued("...y = 2.\n", &[0]);
    no22_glued("...y = 2.\n", &[2]);
    no22_glued("x = 1.\n..y = 2.\n", &[1]);
    no22_glued(
        "LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n",
        &[1],
    );
}

#[test]
fn fix_022_accepts_the_other_empty_statements() {
    // `ENDIF..`; a colon and commas only; a lone period at the end of the
    // file; one of several empty statements; comments in front of the
    // statement and a token after it.
    ok22("IF a = b.\nENDIF..\n", &[2], "IF a = b.\nENDIF.\n");
    ok22("x = 1.\n:.\ny = 2.\n", &[1], "x = 1.\ny = 2.\n");
    ok22("x = 1.\n,,.\ny = 2.\n", &[1], "x = 1.\ny = 2.\n");
    ok22("x = 1.\n.\n", &[1], "x = 1.\n");
    ok22("x = 1.\n. .\ny = 2.\n", &[2], "x = 1.\n.\ny = 2.\n");
    ok22(
        "x = 1.\n\" a\n.\n\" b\n.\ny = 2.\n",
        &[1, 2],
        "x = 1.\n\" a\n\" b\ny = 2.\n",
    );
}

#[test]
fn fix_022_rejects_what_the_specification_does_not_rewrite() {
    // The third period of `... " comment`: the generic check rejects it
    // first (F.4); the check's unit test asks the check directly.
    rejected_by(
        &run(
            R22,
            "LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n",
            removing(R22, &[3]),
        ),
        R22,
        "F.4",
    );
    // A pragma (F.4 first), a comment inside (F.4 first).
    rejected_by(
        &run(R22, "x = 1.\n##NEEDED.\ny = 2.\n", removing(R22, &[1])),
        R22,
        "F.4",
    );
    rejected_by(
        &run(
            R22,
            "x = 1.\n:\n\" inside\n,.\ny = 2.\n",
            removing(R22, &[1]),
        ),
        R22,
        "F.4",
    );
    // Any other token: a word, a literal, a bracket.
    for (src, nth) in [
        ("x = 1.\ny.\n", 1),
        ("x = 1.\n'a'.\n", 1),
        ("x = 1.\n.\n", 0),
        ("x = 1.\n: y.\n", 1),
        ("x = 1.\n().\n", 1),
    ] {
        let nths: &'static [usize] = if nth == 0 { &[0] } else { &[1] };
        rejected_for(&run(R22, src, removing(R22, nths)), R22, "Pattern 1");
    }
}

#[test]
fn fix_022_needs_a_real_statement_behind_leading_comments() {
    // The comment leads the first period; the empty statements behind it
    // may go in the same step, so they keep no token behind it.
    // The three without a comment go; the first period alone is asked of
    // the check directly in its unit test (removing it from `....` changes
    // the glue of the next one, F.2).
    let src = "INCLUDE zx.\n* note\n....\n";
    ok22(src, &[2, 3, 4], "INCLUDE zx.\n* note\n.\n");
    // The first alone, with blanks between the periods: tokens of the file
    // stand behind it, but only empty statements.
    rejected_for(
        &run(R22, "INCLUDE zx.\n* note\n. . . .\n", removing(R22, &[1])),
        R22,
        "Pattern 2",
    );
    // A statement condition 1 does not take behind them keeps a token.
    ok22(
        "INCLUDE zx.\n* note\n....\ny = 1.\n",
        &[1, 2, 3, 4],
        "INCLUDE zx.\n* note\ny = 1.\n",
    );
}

#[test]
fn fix_022_rejects_wrong_reports() {
    let src = "x = 1.\n:,.\ny = 2.\n";
    // Part of the statement: the colon alone, the colon and the comma.
    for range in [|c: usize| c..c + 1, |c: usize| c..c + 2] {
        rejected(
            &run(R22, src, move |s| {
                let c = find(s, ":", 0);
                vec![edit(R22, c, range(c), Vec::new())]
            }),
            R22,
        );
    }
    // The whole statement, anchored at its period.
    rejected(
        &run(R22, src, |s| {
            let r = s.statements[1].clone();
            vec![edit(R22, r.end - 1, r, Vec::new())]
        }),
        R22,
    );
    // A comma of an empty chain removed alone.
    rejected(
        &run(R22, src, |s| {
            let c = find(s, ",", 0);
            vec![edit(R22, c, c..c + 1, Vec::new())]
        }),
        R22,
    );
}

// ---- ABAP-FIX-023 -------------------------------------------------------------

const R23: &str = "ABAP-FIX-023";

/// Removes the section statements starting with `words` (by first
/// occurrence) under ABAP-FIX-023.
fn sections(words: &'static [&'static str]) -> impl Fn(&Step) -> Vec<Edit> {
    move |s| {
        words
            .iter()
            .map(|w| {
                let r = statement(s, w, 0);
                edit(R23, r.start, r, Vec::new())
            })
            .collect()
    }
}

fn ok23(src: &str, words: &'static [&'static str], expected: &str) {
    accepted(&run(R23, src, sections(words)), expected);
}

fn no23(src: &str, words: &'static [&'static str], why: &str) {
    rejected_for(&run(R23, src, sections(words)), R23, why);
}

#[test]
fn fix_023_examples_pass() {
    ok23(
        "CLASS lcl_reader DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS read.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
        &["PROTECTED", "PRIVATE"],
        "CLASS lcl_reader DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS read.\nENDCLASS.\n",
    );
    ok23(
        "CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n  PUBLIC SECTION.\n  PRIVATE SECTION.\n    METHODS read FOR TESTING.\nENDCLASS.\n",
        &["PUBLIC"],
        "CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n  PRIVATE SECTION.\n    METHODS read FOR TESTING.\nENDCLASS.\n",
    );
    ok23(
        "CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS read.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
        &["PROTECTED", "PRIVATE"],
        "CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS read.\nENDCLASS.\n",
    );
    // The specification's third "Not rewritten": PRIVATE SECTION is
    // removed.
    ok23(
        "CLASS lcl_c DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" nothing here yet\n  PRIVATE SECTION.\nENDCLASS.\n",
        &["PRIVATE"],
        "CLASS lcl_c DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" nothing here yet\nENDCLASS.\n",
    );
}

#[test]
fn fix_023_accepts_the_other_forms() {
    // Local classes that are not final, that inherit, `CREATE PUBLIC` (no
    // `PUBLIC` addition); lower case; a comment line in front of the
    // section, which stays where it was; a section followed by another.
    ok23(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n  PRIVATE SECTION.\n    DATA x TYPE i.\nENDCLASS.\n",
        &["PUBLIC"],
        "CLASS lcl DEFINITION.\n  PRIVATE SECTION.\n    DATA x TYPE i.\nENDCLASS.\n",
    );
    ok23(
        "CLASS lcl DEFINITION INHERITING FROM lcl_base CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS m.\n  PRIVATE SECTION.\nENDCLASS.\n",
        &["PRIVATE"],
        "CLASS lcl DEFINITION INHERITING FROM lcl_base CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\n",
    );
    ok23(
        "class lcl definition final.\n  public section.\n    methods m.\n  protected section.\nendclass.\n",
        &["protected"],
        "class lcl definition final.\n  public section.\n    methods m.\nendclass.\n",
    );
    ok23(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\n  \" protected\n  PROTECTED SECTION.\n  PRIVATE SECTION.\n    DATA x TYPE i.\nENDCLASS.\n",
        &["PROTECTED"],
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\n  \" protected\n  PRIVATE SECTION.\n    DATA x TYPE i.\nENDCLASS.\n",
    );
    // A global final class with `FRIENDS`, a global final class whose
    // `FINAL` stands after `CREATE`.
    ok23(
        "CLASS zcl DEFINITION PUBLIC CREATE PRIVATE FINAL FRIENDS zcl_f.\n  PUBLIC SECTION.\n    METHODS m.\n  PROTECTED SECTION.\nENDCLASS.\n",
        &["PROTECTED"],
        "CLASS zcl DEFINITION PUBLIC CREATE PRIVATE FINAL FRIENDS zcl_f.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\n",
    );
}

#[test]
fn fix_023_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten".
    let empty = "CLASS lcl_empty DEFINITION.\n  PUBLIC SECTION.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n";
    for w in ["PUBLIC", "PROTECTED", "PRIVATE"] {
        let words: &'static [&'static str] = match w {
            "PUBLIC" => &["PUBLIC"],
            "PROTECTED" => &["PROTECTED"],
            _ => &["PRIVATE"],
        };
        no23(empty, words, "Pattern 4");
    }
    let base = "CLASS zcl_base DEFINITION PUBLIC CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n";
    no23(base, &["PROTECTED"], "Pattern 5");
    no23(base, &["PRIVATE"], "Pattern 5");
    no23(
        "CLASS lcl_c DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" nothing here yet\n  PRIVATE SECTION.\nENDCLASS.\n",
        &["PROTECTED"],
        "Pattern 6",
    );
}

#[test]
fn fix_023_rejects_the_excluded_forms() {
    // A statement in the section: a declaration, an `INCLUDE`, a macro
    // call, an empty statement.
    for body in [
        "    METHODS m.\n",
        "    INCLUDE zinc.\n",
        "    my_macro.\n",
        "    .\n",
    ] {
        no23(
            &format!(
                "CLASS lcl DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\n{body}ENDCLASS.\n"
            ),
            &["PRIVATE"],
            "Pattern 3",
        );
    }
    // Global classes that are not final, that inherit, whose only `FINAL`
    // is a friend's name (the stricter reading).
    for o in [
        "CLASS zcl DEFINITION PUBLIC.",
        "CLASS zcl DEFINITION PUBLIC FINAL INHERITING FROM zcl_base.",
        "CLASS zcl DEFINITION PUBLIC INHERITING FROM zcl_base FINAL CREATE PUBLIC.",
        "CLASS zcl DEFINITION PUBLIC CREATE PUBLIC FRIENDS final.",
    ] {
        no23(
            &format!("{o}\n  PUBLIC SECTION.\n    METHODS m.\n  PRIVATE SECTION.\nENDCLASS.\n"),
            &["PRIVATE"],
            "Pattern 5",
        );
    }
    // A comment line in front of `ENDCLASS` belongs to the section.
    no23(
        "CLASS lcl DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS m.\n  PRIVATE SECTION.\n  \" todo\nENDCLASS.\n",
        &["PRIVATE"],
        "Pattern 6",
    );
    // An end-of-line comment or a pragma on the section: the generic check
    // rejects it first (F.4); the check's unit test asks the check directly.
    for section in [
        "  PRIVATE SECTION. \" none\n",
        "  PRIVATE SECTION ##NEEDED.\n",
    ] {
        rejected_by(
            &run(
                R23,
                &format!(
                    "CLASS lcl DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS m.\n{section}ENDCLASS.\n"
                ),
                sections(&["PRIVATE"]),
            ),
            R23,
            "F.4",
        );
    }
    // Not in a class definition: a class implementation, an interface.
    no23(
        "CLASS lcl IMPLEMENTATION.\n  PRIVATE SECTION.\n  METHOD m.\n  ENDMETHOD.\nENDCLASS.\n",
        &["PRIVATE"],
        "Pattern 2",
    );
    no23(
        "INTERFACE lif.\n  PUBLIC SECTION.\n  METHODS m.\nENDINTERFACE.\n",
        &["PUBLIC"],
        "Pattern 2",
    );
}

#[test]
fn fix_023_rejects_wrong_reports() {
    let src = "CLASS lcl DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS m.\n  PRIVATE SECTION.\nENDCLASS.\n";
    // Another statement: the declaration, the `ENDCLASS` (F.6 first).
    no23(src, &["METHODS"], "Pattern 1");
    rejected_by(&run(R23, src, sections(&["ENDCLASS"])), R23, "F.6");
    // A section that is not empty.
    no23(src, &["PUBLIC"], "Pattern 3");
    // Anchored at `SECTION`.
    rejected(
        &run(R23, src, |s| {
            let r = statement(s, "PRIVATE", 0);
            vec![edit(R23, r.start + 1, r, Vec::new())]
        }),
        R23,
    );
    // Without its period: `PRIVATE SECTION` removed, the period left.
    rejected(
        &run(R23, src, |s| {
            let r = statement(s, "PRIVATE", 0);
            vec![edit(R23, r.start, r.start..r.end - 1, Vec::new())]
        }),
        R23,
    );
    // `SECTION` alone.
    rejected(
        &run(R23, src, |s| {
            let r = statement(s, "PRIVATE", 0);
            vec![edit(R23, r.start + 1, r.start + 1..r.start + 2, Vec::new())]
        }),
        R23,
    );
}

// ---- ABAP-FIX-024 -------------------------------------------------------------

const R24: &str = "ABAP-FIX-024";

fn method(body: &str) -> String {
    format!("METHOD m.\n{body}ENDMETHOD.\n")
}

/// Removes the `nth` statement `CLEAR` as a whole.
fn clear_removed(nth: usize) -> impl Fn(&Step) -> Vec<Edit> {
    move |s| {
        let r = statement(s, "CLEAR", nth);
        vec![edit(R24, r.start, r, Vec::new())]
    }
}

/// A token by its text and occurrence (from 0).
type At = (&'static str, usize);

/// Runs of `CLEAR` elements to remove: first token, last token, anchor.
type Runs = &'static [(At, At, At)];

/// Removes the tokens from `from` to `to` (inclusive) of the first `CLEAR`,
/// anchored at `anchor`, for each run; the occurrences count from `CLEAR`.
fn clear_runs(runs: Runs) -> impl Fn(&Step) -> Vec<Edit> {
    move |s| {
        runs.iter()
            .map(|&(from, to, anchor)| {
                let c = statement(s, "CLEAR", 0).start;
                let at = |a: At| {
                    (c..s.tokens().len())
                        .filter(|&k| text(s, k) == a.0)
                        .nth(a.1)
                        .unwrap()
                };
                edit(R24, at(anchor), at(from)..at(to) + 1, Vec::new())
            })
            .collect()
    }
}

fn ok24(body: &str, after: &str) {
    accepted(&run(R24, &method(body), clear_removed(0)), &method(after));
}

fn no24(body: &str, why: &str) {
    rejected_for(&run(R24, &method(body), clear_removed(0)), R24, why);
}

#[test]
fn fix_024_examples_pass() {
    ok24(
        "DATA lv_count TYPE i.\nCLEAR lv_count.\nlv_count = lines( lt_items ).\n",
        "DATA lv_count TYPE i.\nlv_count = lines( lt_items ).\n",
    );
    let body = "DATA lv_text TYPE string.\nDATA lv_max TYPE i VALUE 5.\nCLEAR: ev_result, lv_text, lv_max.\n";
    accepted(
        &run(
            R24,
            &method(body),
            clear_runs(&[(("lv_text", 0), (",", 1), ("lv_text", 0))]),
        ),
        &method(
            "DATA lv_text TYPE string.\nDATA lv_max TYPE i VALUE 5.\nCLEAR: ev_result, lv_max.\n",
        ),
    );
}

#[test]
fn fix_024_accepts_the_other_forms() {
    // `CLEAR:` of one and of all; behind other `CLEAR`s, `TYPES`,
    // `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS`; `VALUE IS INITIAL`; a
    // declaration in a chain; a `FORM` and a `FUNCTION`; a comment line in
    // front of `CLEAR`; the next statement assigns to another variable
    // whose name starts like V; lower case.
    ok24("DATA lv_a TYPE i.\nCLEAR: lv_a.\n", "DATA lv_a TYPE i.\n");
    ok24(
        "DATA: lv_a TYPE i, lv_b TYPE string.\nCLEAR: lv_a, lv_b.\nx = 1.\n",
        "DATA: lv_a TYPE i, lv_b TYPE string.\nx = 1.\n",
    );
    accepted(
        &run(
            R24,
            &method(
                "TYPES ty TYPE i.\nCONSTANTS c TYPE i VALUE 1.\nSTATICS s TYPE i.\nFIELD-SYMBOLS <f> TYPE i.\nDATA lv_a TYPE ty.\nCLEAR s.\nCLEAR lv_a.\n",
            ),
            clear_removed(1),
        ),
        &method(
            "TYPES ty TYPE i.\nCONSTANTS c TYPE i VALUE 1.\nSTATICS s TYPE i.\nFIELD-SYMBOLS <f> TYPE i.\nDATA lv_a TYPE ty.\nCLEAR s.\n",
        ),
    );
    ok24(
        "DATA lv_a TYPE i VALUE IS INITIAL.\nCLEAR lv_a.\n",
        "DATA lv_a TYPE i VALUE IS INITIAL.\n",
    );
    ok24(
        "DATA ls_line TYPE ty_line.\n\" reset\nCLEAR ls_line.\nls_line_count = 1.\n",
        "DATA ls_line TYPE ty_line.\n\" reset\nls_line_count = 1.\n",
    );
    ok24(
        "data lt_tab type string_table.\nclear lt_tab.\n",
        "data lt_tab type string_table.\n",
    );
    for (open, close) in [("FORM f.", "ENDFORM."), ("FUNCTION z_f.", "ENDFUNCTION.")] {
        accepted(
            &run(
                R24,
                &format!("{open}\nDATA lv_a TYPE i.\nCLEAR lv_a.\n{close}\n"),
                clear_removed(0),
            ),
            &format!("{open}\nDATA lv_a TYPE i.\n{close}\n"),
        );
    }
    // Two runs, one of them the last element (with the comma in front of
    // it); a run of two elements next to each other.
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: lv_a, ev_x, lv_b.\n";
    accepted(
        &run(
            R24,
            &method(body),
            clear_runs(&[
                (("lv_a", 0), (",", 0), ("lv_a", 0)),
                ((",", 1), ("lv_b", 0), ("lv_b", 0)),
            ]),
        ),
        &method("DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x.\n"),
    );
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x, lv_a, lv_b, ev_y.\n";
    accepted(
        &run(
            R24,
            &method(body),
            clear_runs(&[(("lv_a", 0), (",", 2), ("lv_a", 0))]),
        ),
        &method("DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x, ev_y.\n"),
    );
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x, lv_a, lv_b.\n";
    accepted(
        &run(
            R24,
            &method(body),
            clear_runs(&[((",", 0), ("lv_b", 0), ("lv_a", 0))]),
        ),
        &method("DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x.\n"),
    );
}

#[test]
fn fix_024_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten".
    no24(
        "DATA ls_line TYPE ty_line.\nCLEAR ls_line.\nls_line-id = 1.\n",
        "assigns to a component",
    );
    no24(
        "DATA lv_count TYPE i.\nlv_count = 1.\nCLEAR lv_count.\n",
        "Pattern 2",
    );
    no24(
        "DATA lv_flag TYPE abap_bool VALUE abap_true.\nCLEAR lv_flag.\n",
        "declared with `VALUE`",
    );
}

#[test]
fn fix_024_rejects_the_excluded_forms() {
    // Behind other statements: an assertion, a call, a macro call, a test
    // seam, an `IF` block.
    for front in [
        "ASSERT lv_a = 0.\n",
        "BREAK-POINT.\n",
        "fill( lv_a ).\n",
        "my_macro lv_a.\n",
        "TEST-SEAM s.\nEND-TEST-SEAM.\n",
        "IF a = b.\nENDIF.\n",
    ] {
        no24(
            &format!("DATA lv_a TYPE i.\n{front}CLEAR lv_a.\n"),
            "Pattern 2",
        );
    }
    // Outside procedures: an event block, a class definition section.
    rejected_for(
        &run(
            R24,
            "START-OF-SELECTION.\n  DATA lv_a TYPE i.\n  CLEAR lv_a.\n",
            clear_removed(0),
        ),
        R24,
        "Pattern 2",
    );
    // Not local variables: a parameter, a global variable, a `STATICS`, a
    // component of `BEGIN OF`, a structure of `BEGIN OF`, a variable
    // declared after the `CLEAR`, a variable in a structure at level 1.
    no24("CLEAR ev_result.\n", "no local variable");
    rejected_for(
        &run(
            R24,
            "DATA gv_a TYPE i.\nFORM f.\nCLEAR gv_a.\nENDFORM.\n",
            clear_removed(0),
        ),
        R24,
        "no local variable",
    );
    no24("STATICS lv_s TYPE i.\nCLEAR lv_s.\n", "no local variable");
    no24(
        "DATA: BEGIN OF ls_s, a TYPE i, END OF ls_s.\nCLEAR ls_s.\n",
        "no local variable",
    );
    no24(
        "DATA BEGIN OF ls_s.\nDATA a TYPE i.\nDATA END OF ls_s.\nCLEAR a.\n",
        "no local variable",
    );
    // Components, field symbols, dereferences, `CLEAR … WITH`.
    no24("DATA ls_s TYPE ty.\nCLEAR ls_s-a.\n", "Pattern 3");
    no24("FIELD-SYMBOLS <ls> TYPE ty.\nCLEAR <ls>.\n", "Pattern 3");
    no24(
        "DATA lr TYPE REF TO i.\nCLEAR lr->*.\n",
        "more than one token",
    );
    no24(
        "DATA lv_a TYPE c LENGTH 3.\nCLEAR lv_a WITH 'x'.\n",
        "more than one token",
    );
    no24(
        "DATA lv_a TYPE c LENGTH 3.\nCLEAR lv_a WITH NULL.\n",
        "more than one token",
    );
    // The next statement assigns to a component, in other letter case.
    no24(
        "DATA ls_line TYPE ty_line.\nCLEAR ls_line.\nLS_LINE-id = 1.\n",
        "assigns to a component",
    );
    // A pragma (F.4 first for the whole statement).
    rejected_by(
        &run(
            R24,
            &method("DATA lv_a TYPE i.\nCLEAR lv_a ##NEEDED.\n"),
            clear_removed(0),
        ),
        R24,
        "F.4",
    );
    rejected_for(
        &run(
            R24,
            &method("DATA lv_a TYPE i.\nCLEAR: ev_x, lv_a ##NEEDED.\n"),
            clear_runs(&[((",", 0), ("lv_a", 0), ("lv_a", 0))]),
        ),
        R24,
        "Pattern 1",
    );
    // A comment on a removed element or comma.
    rejected_for(
        &run(
            R24,
            &method("DATA lv_a TYPE i.\nCLEAR: ev_x, \" the counter\n  lv_a .\n"),
            clear_runs(&[((",", 0), ("lv_a", 0), ("lv_a", 0))]),
        ),
        R24,
        "Pattern 5",
    );
    rejected_for(
        &run(
            R24,
            &method("DATA lv_a TYPE i.\nCLEAR: lv_a \" the counter\n  , ev_x.\n"),
            clear_runs(&[(("lv_a", 0), (",", 0), ("lv_a", 0))]),
        ),
        R24,
        "Pattern 5",
    );
    // An empty element; a colon that does not follow `CLEAR`.
    no24("DATA lv_a TYPE i.\nCLEAR: lv_a, , ev_x.\n", "Pattern 1");
    no24("DATA lv_a TYPE i.\nCLEAR: lv_a, ev_x: ev_y.\n", "Pattern 1");
}

#[test]
fn fix_024_rejects_a_variable_a_clear_in_front_names() {
    // `CLEAR … WITH` of the variable or of an offset of it, a `CLEAR` of an
    // offset of a structure (type `c` over a component of type `n`): the
    // variable is not initial when the second `CLEAR` runs.
    for front in [
        "CLEAR lv_a WITH 'A'.\n",
        "CLEAR lv_a+2(1) WITH 'A'.\n",
        "CLEAR lv_a(2) WITH NULL.\n",
        "CLEAR LV_A+2.\n",
    ] {
        rejected_for(
            &run(
                R24,
                &method(&format!("DATA lv_a TYPE c LENGTH 5.\n{front}CLEAR lv_a.\n")),
                clear_removed(1),
            ),
            R24,
            "in a `CLEAR` in front of the statement names `lv_a`",
        );
    }
    // A `CLEAR` in front that names another variable is no obstacle.
    accepted(
        &run(
            R24,
            &method("DATA lv_a TYPE c LENGTH 5.\nCLEAR lv_ab+2(1) WITH 'A'.\nCLEAR lv_a.\n"),
            clear_removed(1),
        ),
        &method("DATA lv_a TYPE c LENGTH 5.\nCLEAR lv_ab+2(1) WITH 'A'.\n"),
    );
    // An offset is no variable.
    no24("DATA lv_a TYPE c LENGTH 5.\nCLEAR lv_a+2.\n", "Pattern 3");
}

#[test]
fn fix_024_rejects_wrong_reports() {
    // The whole statement where only an element is needless.
    no24(
        "DATA lv_a TYPE i.\nCLEAR: ev_x, lv_a.\n",
        "is not the first word of a run",
    );
    // An element where every element is needless.
    rejected_for(
        &run(
            R24,
            &method("DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: lv_a, lv_b.\n"),
            clear_runs(&[(("lv_a", 0), (",", 0), ("lv_a", 0))]),
        ),
        R24,
        "every element is needless",
    );
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x, lv_a, lv_b, ev_y.\n";
    let cases: [(Runs, &str); 5] = [
        // Half of a run of two.
        (
            &[(("lv_a", 0), (",", 1), ("lv_a", 0))],
            "must be removed as",
        ),
        // Two edits for one run (they touch: F.2 first) are covered by the
        // generic check; here the run anchored at its second word.
        (
            &[(("lv_a", 0), (",", 2), ("lv_b", 0))],
            "not the first word",
        ),
        // The run without its comma.
        (
            &[(("lv_a", 0), ("lv_b", 0), ("lv_a", 0))],
            "must be removed as",
        ),
        // The run with the comma in front instead of the one after.
        (
            &[((",", 0), ("lv_b", 0), ("lv_a", 0))],
            "must be removed as",
        ),
        // A needed element removed.
        (
            &[(("ev_y", 0), ("ev_y", 0), ("ev_y", 0))],
            "not the first word",
        ),
    ];
    for (runs, why) in cases {
        rejected_for(&run(R24, &method(body), clear_runs(runs)), R24, why);
    }
    // One of two runs missing.
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: lv_a, ev_x, lv_b.\n";
    rejected_for(
        &run(
            R24,
            &method(body),
            clear_runs(&[(("lv_a", 0), (",", 0), ("lv_a", 0))]),
        ),
        R24,
        "must be removed from the output",
    );
    // The last run without the comma in front: `CLEAR: ev_x, .`.
    let body = "DATA: lv_a TYPE i, lv_b TYPE i.\nCLEAR: ev_x, lv_a, lv_b.\n";
    rejected_for(
        &run(
            R24,
            &method(body),
            clear_runs(&[(("lv_a", 0), ("lv_b", 0), ("lv_a", 0))]),
        ),
        R24,
        "must be removed as",
    );
    // A whole removal anchored at the element.
    rejected_for(
        &run(R24, &method("DATA lv_a TYPE i.\nCLEAR lv_a.\n"), |s| {
            let r = statement(s, "CLEAR", 0);
            vec![edit(R24, r.start + 1, r, Vec::new())]
        }),
        R24,
        "must be removed from `CLEAR`",
    );
    // Another statement: the declaration.
    rejected_for(
        &run(R24, &method("DATA lv_a TYPE i.\nCLEAR lv_a.\n"), |s| {
            let r = statement(s, "DATA", 0);
            vec![edit(R24, r.start, r, Vec::new())]
        }),
        R24,
        "Pattern 1",
    );
}

// ---- ABAP-FIX-025 -------------------------------------------------------------

const R25: &str = "ABAP-FIX-025";

/// `K: e1, e2.` of the statement at `r` as `K e1. K e2.`.
fn unchain_edit(s: &Step, r: &Range<usize>) -> Edit {
    let k = r.start;
    let mut with = Vec::new();
    for (n, (e, comma)) in elements(s, k + 2, r).into_iter().enumerate() {
        if n == 0 {
            with.push(Item::keep(s, k));
        } else {
            with.push(new(text(s, k), false));
        }
        with.push(kept(e.start, false));
        with.extend((e.start + 1..e.end).map(|i| Item::keep(s, i)));
        if let Some(c) = comma {
            with.push(Item::converted(s, c));
        }
    }
    edit(R25, k, k..r.end - 1, with)
}

/// Unchains the first statement of the file whose second token is a colon.
fn unchain(s: &Step) -> Vec<Edit> {
    let r = s
        .statements
        .iter()
        .find(|r| r.len() > 2 && kind(s, r.start + 1) == COLON)
        .expect("a chain")
        .clone();
    vec![unchain_edit(s, &r)]
}

fn ok25(src: &str, expected: &str) {
    accepted(&run(R25, src, unchain), expected);
}

fn no25(src: &str, why: &str) {
    rejected_for(&run(R25, src, unchain), R25, why);
}

#[test]
fn fix_025_examples_pass() {
    ok25(
        "DATA: lv_count TYPE i, \" counter\n      \" the result\n      lv_text TYPE string.\n",
        "DATA lv_count TYPE i. \" counter\n      \" the result\nDATA lv_text TYPE string.\n",
    );
    ok25(
        "METHODS: read IMPORTING iv_id TYPE i, write.\n",
        "METHODS read IMPORTING iv_id TYPE i. METHODS write.\n",
    );
    ok25(
        "CONSTANTS: c_on TYPE abap_bool VALUE abap_true, c_off TYPE abap_bool VALUE abap_false.\n",
        "CONSTANTS c_on TYPE abap_bool VALUE abap_true. CONSTANTS c_off TYPE abap_bool VALUE abap_false.\n",
    );
    ok25(
        "DATA: a TYPE i, b TYPE string.\n",
        "DATA a TYPE i. DATA b TYPE string.\n",
    );
}

#[test]
fn fix_025_accepts_every_keyword_and_the_other_forms() {
    for k in [
        "DATA",
        "TYPES",
        "CONSTANTS",
        "STATICS",
        "CLASS-DATA",
        "FIELD-SYMBOLS",
        "METHODS",
        "CLASS-METHODS",
        "EVENTS",
        "CLASS-EVENTS",
        "INTERFACES",
        "ALIASES",
    ] {
        ok25(
            &format!("{k}: a, b, c.\n"),
            &format!("{k} a. {k} b. {k} c.\n"),
        );
    }
    // Lower case; a pragma inside an element; a comment behind the colon
    // trails K; a comment line in front of the statement; a comment behind
    // the period; inside a class and a method; brackets in an element.
    ok25(
        "data: a type i, b type i.\n",
        "data a type i. data b type i.\n",
    );
    ok25(
        "DATA: a TYPE i ##NEEDED, b TYPE i.\n",
        "DATA a TYPE i ##NEEDED. DATA b TYPE i.\n",
    );
    ok25(
        "DATA: \" two\n  a TYPE i, b TYPE i.\n",
        "DATA \" two\n  a TYPE i. DATA b TYPE i.\n",
    );
    ok25(
        "\" two\nDATA: a TYPE i, b TYPE i. \" end\n",
        "\" two\nDATA a TYPE i. DATA b TYPE i. \" end\n",
    );
    ok25(
        "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    METHODS: a, b.\nENDCLASS.\n",
        "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    METHODS a. METHODS b.\nENDCLASS.\n",
    );
    ok25(
        "METHOD m.\n  DATA: a TYPE c LENGTH 10, b LIKE a.\nENDMETHOD.\n",
        "METHOD m.\n  DATA a TYPE c LENGTH 10. DATA b LIKE a.\nENDMETHOD.\n",
    );
    ok25(
        "TYPES: t1 TYPE p LENGTH 8 DECIMALS 2, t2 TYPE c LENGTH 3.\n",
        "TYPES t1 TYPE p LENGTH 8 DECIMALS 2. TYPES t2 TYPE c LENGTH 3.\n",
    );
    // A structure before and after: level 0 again.
    ok25(
        "TYPES BEGIN OF ty.\nTYPES a TYPE i.\nTYPES END OF ty.\nDATA: a TYPE ty, b TYPE ty.\n",
        "TYPES BEGIN OF ty.\nTYPES a TYPE i.\nTYPES END OF ty.\nDATA a TYPE ty. DATA b TYPE ty.\n",
    );
}

#[test]
fn fix_025_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten".
    no25(
        "TYPES: BEGIN OF ty_s, a TYPE i, END OF ty_s, tt TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
        "Pattern 3",
    );
    no25("DATA: a TYPE i, ##NEEDED b TYPE i.\n", "Pattern 4");
    no25("CLEAR: lv_a, lv_b.\n", "Pattern 1");
    rejected_for(
        &run(R25, "lv_x = : 1, 2.\n", |s| {
            let r = s.statements[0].clone();
            let mut e = unchain_edit(s, &r);
            e.range.start = r.start;
            vec![e]
        }),
        R25,
        "Pattern 1",
    );
}

#[test]
fn fix_025_rejects_the_excluded_forms() {
    // Inside a structure; `END OF` alone; `BEGIN OF` alone.
    no25(
        "DATA BEGIN OF s.\nDATA: a TYPE i, b TYPE i.\nDATA END OF s.\n",
        "Pattern 3",
    );
    no25("TYPES: a TYPE i, END OF ty.\n", "Pattern 3");
    no25("DATA: BEGIN OF s, a TYPE i.\n", "Pattern 3");
    // Other statements with a colon after the keyword; a colon after more
    // than the keyword; a pragma in front of the keyword.
    for src in [
        "WRITE: a, b.\n",
        "PARAMETERS: p1 TYPE i, p2 TYPE i.\n",
        "TABLES: t1, t2.\n",
        "RANGES: r1 FOR x, r2 FOR y.\n",
    ] {
        no25(src, "Pattern 1");
    }
    rejected_for(
        &run(R25, "DATA a: TYPE i, TYPE string.\n", |s| {
            let r = s.statements[0].clone();
            let c = find(s, ":", 0);
            let mut with = vec![Item::keep(s, r.start), Item::keep(s, r.start + 1)];
            with.extend(elements(s, c + 1, &r).into_iter().enumerate().flat_map(
                |(n, (e, comma))| {
                    let mut v: Vec<Item> = Vec::new();
                    if n > 0 {
                        v.push(new("DATA", false));
                        v.push(new("a", false));
                    }
                    v.extend(e.map(|i| kept(i, false)));
                    v.extend(comma.map(|c| Item::converted(s, c)));
                    v
                },
            ));
            vec![edit(R25, r.start, r.start..r.end - 1, with)]
        }),
        R25,
        "Pattern 1",
    );
    rejected_for(
        &run(R25, "##NEEDED DATA: a TYPE i, b TYPE i.\n", |s| {
            let r = s.statements[0].clone();
            let k = r.start + 1;
            let mut e = unchain_edit(s, &(k..r.end));
            e.anchor = ix(k);
            vec![e]
        }),
        R25,
        "Pattern 1",
    );
    // A comma inside a bracket.
    no25(
        "METHODS: m IMPORTING a TYPE i DEFAULT f( x, y ), n.\n",
        "Pattern 2",
    );
    // The pseudo comment after the colon.
    no25(
        "DATA: \"#EC CHAIN_DECL_USAG\n  a TYPE i, b TYPE i.\n",
        "Pattern 5",
    );
    // A chain of one is ABAP-FIX-003's.
    no25("DATA: a TYPE i.\n", "Pattern 2");
    // An empty element, dropped with its comma.
    rejected_for(
        &run(R25, "DATA: a TYPE i, , b TYPE i.\n", |s| {
            let (k, c1, c2) = (find(s, "DATA", 0), find(s, ",", 0), find(s, ",", 1));
            let p = s.statements[0].end - 1;
            let mut with = vec![Item::keep(s, k), kept(k + 2, false)];
            with.extend((k + 3..c1).map(|i| Item::keep(s, i)));
            with.push(Item::converted(s, c1));
            with.push(new("DATA", false));
            with.push(kept(c2 + 1, false));
            with.extend((c2 + 2..p).map(|i| Item::keep(s, i)));
            vec![edit(R25, k, k..p, with)]
        }),
        R25,
        "Pattern 2",
    );
}

#[test]
fn fix_025_rejects_wrong_reports() {
    let src = "DATA: a TYPE i, b TYPE i, c TYPE i.\n";
    let at = |s: &Step| {
        let r = s.statements[0].clone();
        (r.clone(), unchain_edit(s, &r))
    };
    type Plan = Box<dyn Fn(&Step) -> Vec<Edit>>;
    let cases: [Plan; 7] = [
        // Partial: the second comma stays a comma.
        Box::new(move |s| {
            let (_, mut e) = at(s);
            let c = find(s, ",", 1);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with[p] = Item::keep(s, c);
            e.with.remove(p + 1);
            vec![e]
        }),
        // K new for the first element, the original removed.
        Box::new(move |s| {
            let (_, mut e) = at(s);
            e.with[0] = new("DATA", false);
            vec![e]
        }),
        // The copy of K in another letter case.
        Box::new(move |s| {
            let (_, mut e) = at(s);
            let p = e
                .with
                .iter()
                .position(|x| matches!(x, Item::New { .. }))
                .unwrap();
            e.with[p] = new("data", false);
            vec![e]
        }),
        // The copy of K glued to the period.
        Box::new(move |s| {
            let (_, mut e) = at(s);
            let p = e
                .with
                .iter()
                .position(|x| matches!(x, Item::New { .. }))
                .unwrap();
            e.with[p] = new("DATA", true);
            vec![e]
        }),
        // The colon kept: `DATA: a TYPE i.`.
        Box::new(move |s| {
            let (r, mut e) = at(s);
            e.with.insert(1, Item::keep(s, r.start + 1));
            vec![e]
        }),
        // A new period in the place of a comma.
        Box::new(move |s| {
            let (_, mut e) = at(s);
            let c = find(s, ",", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with[p] = Item::period(true);
            vec![e]
        }),
        // Anchored at the colon.
        Box::new(move |s| {
            let (r, mut e) = at(s);
            e.anchor = ix(r.start + 1);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R25, src, plan), R25);
    }
    // The elements in another order.
    rejected(
        &run(R25, "DATA: a TYPE i, b TYPE i.\n", |s| {
            let (k, c) = (find(s, "DATA", 0), find(s, ",", 0));
            let p = s.statements[0].end - 1;
            let mut with = vec![Item::keep(s, k), kept(c + 1, false)];
            with.extend((c + 2..p).map(|i| Item::keep(s, i)));
            with.push(Item::converted(s, c));
            with.push(new("DATA", false));
            with.push(kept(k + 2, false));
            with.extend((k + 3..c).map(|i| Item::keep(s, i)));
            vec![edit(R25, k, k..p, with)]
        }),
        R25,
    );
    // The first element glued to K, as it was glued to the colon: `DATAa`
    // lexes as one token, so the generic check rejects it first (F.2).
    rejected_by(
        &run(R25, "DATA:a TYPE i, b TYPE i.\n", |s| {
            let r = s.statements[0].clone();
            let mut e = unchain_edit(s, &r);
            e.with[1] = kept(r.start + 2, true);
            vec![e]
        }),
        R25,
        "F.2",
    );
}

// ---- ABAP-FIX-026 -------------------------------------------------------------

const R26: &str = "ABAP-FIX-026";

/// `D1 = … = Dn = R.` of the first statement as `Dn = R. … D1 = D2`: the
/// `=` at depth 0 are the free words `=` outside brackets.
fn assignments(s: &Step) -> Vec<Edit> {
    let r = s.statements[0].clone();
    let f = r.start;
    let period = r.end - 1;
    let mut depth = 0i32;
    let mut es = Vec::new();
    for k in f..period {
        match text(s, k) {
            t if t.ends_with('(') || t == "(" || t == "[" => depth += 1,
            ")" | "]" => depth -= 1,
            "=" if depth == 0 => es.push(k),
            _ => {}
        }
    }
    let n = es.len();
    if n < 2 {
        // Nothing to split: every token kept in place.
        let with = (f..period).map(|k| Item::keep(s, k)).collect();
        return vec![edit(R26, es.first().copied().unwrap_or(f), f..period, with)];
    }
    let ds: Vec<Range<usize>> = (0..n)
        .map(|i| if i == 0 { f } else { es[i - 1] + 1 }..es[i])
        .collect();
    let copy = |d: &Range<usize>| -> Vec<Item> {
        d.clone()
            .map(|k| new(text(s, k), k != d.start && glued(s, k)))
            .collect()
    };
    let mut with = Vec::new();
    let dn = &ds[n - 1];
    with.extend(dn.clone().map(|k| {
        kept(
            k,
            if k == dn.start {
                glued(s, f)
            } else {
                glued(s, k)
            },
        )
    }));
    with.push(Item::keep(s, es[n - 1]));
    with.extend((es[n - 1] + 1..period).map(|k| Item::keep(s, k)));
    with.push(Item::period(true));
    for i in (1..n - 1).rev() {
        let di = &ds[i];
        with.extend(di.clone().map(|k| kept(k, k != di.start && glued(s, k))));
        with.push(Item::keep(s, es[i]));
        with.extend(copy(&ds[i + 1]));
        with.push(Item::period(true));
    }
    with.extend(copy(&ds[0]));
    with.push(Item::keep(s, es[0]));
    with.extend(copy(&ds[1]));
    vec![edit(R26, es[0], f..period, with)]
}

fn ok26(src: &str, expected: &str) {
    accepted(&run(R26, src, assignments), expected);
}

fn no26(src: &str, why: &str) {
    rejected_for(&run(R26, src, assignments), R26, why);
}

#[test]
fn fix_026_examples_pass() {
    ok26("a = b = c.\n", "b = c. a = b.\n");
    ok26("a = b = c = 1.\n", "c = 1. b = c. a = b.\n");
    ok26(
        "<lf_list>-key = <lf_list>-text = <lf_archtab>-variant.\n",
        "<lf_list>-text = <lf_archtab>-variant. <lf_list>-key = <lf_list>-text.\n",
    );
    ok26(
        "\" both rights alike\nupdate_granted = delete_granted = is_create_granted( ).\n",
        "\" both rights alike\ndelete_granted = is_create_granted( ). update_granted = delete_granted.\n",
    );
}

#[test]
fn fix_026_accepts_the_other_forms() {
    // Selectors, offsets, R with brackets and `=` inside them, a comment
    // behind the period, lower case, the interaction example.
    ok26(
        "ls-a = lo->b = zcl=>c.\n",
        "lo->b = zcl=>c. ls-a = lo->b.\n",
    );
    ok26(
        "lv_x+1(2) = lv_y = 'ab'.\n",
        "lv_y = 'ab'. lv_x+1(2) = lv_y.\n",
    );
    ok26(
        "a = b = xsdbool( c = 1 ).\n",
        "b = xsdbool( c = 1 ). a = b.\n",
    );
    ok26("a = b = ( c + d ) * 2.\n", "b = ( c + d ) * 2. a = b.\n");
    ok26("a = b = c. \" both\n", "b = c. a = b. \" both\n");
    ok26(
        "lv_x = lv_y = lv_y + 1.\n",
        "lv_y = lv_y + 1. lv_x = lv_y.\n",
    );
    ok26("a = b = c = d = e.\n", "d = e. c = d. b = c. a = b.\n");
}

#[test]
fn fix_026_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten".
    no26("lt_tab[ 1 ]-a = lv_b = 1.\n", "Pattern 2");
    no26("lv_a = lv_b \" the second\n  = 1.\n", "Pattern 3");
    // The excluded forms: a call as a destination, inline declarations,
    // chains, pragmas, a calculation assignment, one `=`, a destination
    // that is no name, an expression as a destination, a keyword
    // statement.
    for (src, why) in [
        ("a = get( ) = 1.\n", "Pattern 2"),
        ("DATA(a) = b = 1.\n", "Pattern 2"),
        ("a = DATA(b) = 1.\n", "Pattern 2"),
        ("a = b = 1 ##NEEDED.\n", "Pattern 1"),
        ("a += b = c.\n", "Pattern 2"),
        ("a = b.\n", "Pattern 2"),
        ("a = 1 = b.\n", "Pattern 2"),
        ("a = 'x' = b.\n", "Pattern 2"),
        ("a = b + c = d.\n", "Pattern 2"),
        ("a = lo->get( )->x = 1.\n", "Pattern 2"),
    ] {
        no26(src, why);
    }
    rejected_for(
        &run(R26, "a = b = : 1, 2.\n", |s| {
            let mut e = assignments(s);
            e.truncate(1);
            e
        }),
        R26,
        "Pattern 1",
    );
}

#[test]
fn fix_026_rejects_wrong_reports() {
    let src = "a = b = c = 1.\n";
    type Plan = Box<dyn Fn(&Step) -> Vec<Edit>>;
    let cases: [Plan; 7] = [
        // Left to right: `a = b. b = c. c = 1.`.
        Box::new(|s| {
            let (a, e1, b, e2, c, e3, one) = (0, 1, 2, 3, 4, 5, 6);
            let with = vec![
                Item::keep(s, a),
                Item::keep(s, e1),
                new(text(s, b), false),
                Item::period(true),
                Item::keep(s, b),
                Item::keep(s, e2),
                new(text(s, c), false),
                Item::period(true),
                Item::keep(s, c),
                Item::keep(s, e3),
                Item::keep(s, one),
            ];
            vec![edit(R26, e1, 0..7, with)]
        }),
        // R repeated: `c = 1. b = 1. a = 1.`.
        Box::new(|s| {
            let with = vec![
                kept(4, false),
                Item::keep(s, 5),
                Item::keep(s, 6),
                Item::period(true),
                kept(2, false),
                Item::keep(s, 3),
                new("1", false),
                Item::period(true),
                new("a", false),
                Item::keep(s, 1),
                new("1", false),
            ];
            vec![edit(R26, 1, 0..7, with)]
        }),
        // D1 kept instead of new.
        Box::new(|s| {
            let mut e = assignments(s).remove(0);
            let p = e.with.len() - 3;
            e.with[p] = kept(0, false);
            vec![e]
        }),
        // A new period not glued.
        Box::new(|s| {
            let mut e = assignments(s).remove(0);
            let p = e.with.iter().position(Item::is_period).unwrap();
            e.with[p] = Item::period(false);
            vec![e]
        }),
        // Anchored at the first token.
        Box::new(|s| {
            let mut e = assignments(s);
            e[0].anchor = ix(0);
            e
        }),
        // Partial: only `c = 1.` split off, `a = b = c` left.
        Box::new(|s| {
            let with = vec![
                kept(4, false),
                Item::keep(s, 5),
                Item::keep(s, 6),
                Item::period(true),
                new("a", false),
                Item::keep(s, 1),
                new("b", false),
                Item::keep(s, 3),
                new("c", false),
            ];
            vec![edit(R26, 1, 0..7, with)]
        }),
        // A middle statement with Di new and the copy kept: `b = c` from
        // the input's `b` and a new `c`, but `b` glued.
        Box::new(|s| {
            let mut e = assignments(s).remove(0);
            let p = e.with.iter().position(|x| x.kept() == Some(2)).unwrap();
            e.with[p] = kept(2, true);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R26, src, plan), R26);
    }
    // Another statement under ABAP-FIX-026: a removed empty statement.
    rejected_for(
        &run(R26, "a = 1..\n", removing(R26, &[1])),
        R26,
        "Pattern 1",
    );
}
