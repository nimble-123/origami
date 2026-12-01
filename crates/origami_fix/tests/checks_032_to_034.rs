//! The F.3 checks of ABAP-FIX-032 to 034 against docs/REWRITES.md, through
//! the real pipeline (see `checks.rs`): each must accept every rewrite of
//! the specification and reject every excluded form, wrong report and wrong
//! result (W005, nothing rewritten). These rules change and remove comments
//! and create pragmas (engine stage E3); the edits are given here comment by
//! comment, apart from the checks.

mod common;

use common::{accepted, find, ix, rejected, rejected_by, rejected_for, run, run_at};
use origami_fix::{CommentChange, CommentEdit, Edit, Item, Rewritten, Step};
use origami_syntax::{Code, TokenIndex, TriviaPosition};

const LEAD: TriviaPosition = TriviaPosition::Leading;
const TRAIL: TriviaPosition = TriviaPosition::Trailing;

/// The comment whose text is `text`: its token, side and index.
fn comment(step: &Step, text: &str) -> (TokenIndex, TriviaPosition, usize) {
    for t in 0..=step.tokens().len() {
        for side in [LEAD, TRAIL] {
            if let Some(k) = step
                .comments(ix(t), side)
                .position(|c| c.text(&step.text) == text)
            {
                return (ix(t), side, k);
            }
        }
    }
    panic!("no comment `{text}`")
}

fn comment_edit(
    rule: &'static str,
    at: (TokenIndex, TriviaPosition, usize),
    change: CommentChange,
) -> Edit {
    let (token, position, index) = at;
    Edit::comment(
        rule,
        CommentEdit {
            token,
            position,
            index,
            change,
        },
    )
}

/// Each comment `old` changed to `new`.
fn changes(
    rule: &'static str,
    pairs: &'static [(&'static str, &'static str)],
) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        pairs
            .iter()
            .map(|&(old, new)| {
                comment_edit(rule, comment(step, old), CommentChange::Text(new.into()))
            })
            .collect()
    }
}

/// Each comment of `old` removed.
fn removals(rule: &'static str, old: &'static [&'static str]) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        old.iter()
            .map(|&o| comment_edit(rule, comment(step, o), CommentChange::Remove))
            .collect()
    }
}

/// W005 for the comments in front of the end of the file, by F.3, and
/// nothing rewritten.
fn rejected_at_end(r: &Rewritten, id: &str, what: &str) {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    let m = &d.message;
    assert!(
        m.contains(id) && m.contains("F.3") && m.contains("comment") && m.contains(what),
        "{m}"
    );
}

// ---- ABAP-FIX-032 -------------------------------------------------------------

const R32: &str = "ABAP-FIX-032";

fn ok32(src: &str, pairs: &'static [(&'static str, &'static str)], expected: &str) {
    accepted(&run(R32, src, changes(R32, pairs)), expected);
}

fn no32(src: &str, pairs: &'static [(&'static str, &'static str)], why: &str) {
    rejected_for(&run(R32, src, changes(R32, pairs)), R32, why);
}

#[test]
fn fix_032_examples_pass() {
    ok32(
        "* compute the total\nlv_total = lv_net + lv_tax.\n",
        &[("* compute the total", "\" compute the total")],
        "\" compute the total\nlv_total = lv_net + lv_tax.\n",
    );
    ok32(
        "**** heading ****\nx = 1.\n",
        &[("**** heading ****", "\" heading ----")],
        "\" heading ----\nx = 1.\n",
    );
}

#[test]
fn fix_032_converts_runs_as_a_whole_with_their_text_handling() {
    // A run of several lines: relative indentation kept, an empty line `"`.
    ok32(
        "METHOD m.\n*   first\n*     indented\n*\n*   last\n  x = 1.\nENDMETHOD.\n",
        &[
            ("*   first", "\" first"),
            ("*     indented", "\"   indented"),
            ("*", "\""),
            ("*   last", "\" last"),
        ],
        "METHOD m.\n\" first\n\"   indented\n\"\n\" last\n  x = 1.\nENDMETHOD.\n",
    );
    // A separator of `*` only becomes all `-`, and as a non-empty line
    // without indentation it keeps that of the others.
    ok32(
        "*****\n*   first\nx = 1.\n",
        &[("*****", "\" ----"), ("*   first", "\"    first")],
        "\" ----\n\"    first\nx = 1.\n",
    );
    // Leading `*` removed only when text follows; the blank behind them
    // is the line's indentation, measured against the run's other lines.
    ok32("*** x\nx = 1.\n", &[("*** x", "\" x")], "\" x\nx = 1.\n");
    ok32(
        "*** x\n*text\nx = 1.\n",
        &[("*** x", "\"  x"), ("*text", "\" text")],
        "\"  x\n\" text\nx = 1.\n",
    );
    // A run in front of the end of the file.
    ok32(
        "x = 1.\n* the end\n",
        &[("* the end", "\" the end")],
        "x = 1.\n\" the end\n",
    );
    // A blank line ends a run, and so does a `"` line: each run alone.
    ok32(
        "* one\n\n* two\nx = 1.\n",
        &[("* two", "\" two")],
        "* one\n\n\" two\nx = 1.\n",
    );
    ok32(
        "* one\n\" between\n* two\nx = 1.\n",
        &[("* one", "\" one")],
        "\" one\n\" between\n* two\nx = 1.\n",
    );
    // A code-like line in another run does not hold this one.
    ok32(
        "* lv_x = 1.\n\n* text\nx = 1.\n",
        &[("* text", "\" text")],
        "* lv_x = 1.\n\n\" text\nx = 1.\n",
    );
    // Text that looks like code only to a reader: mixed case, no blanks
    // around `=`, one quote.
    ok32(
        "* If the total is zero, stop\n* a=b and don't\n* Data: see below.\nx = 1.\n",
        &[
            (
                "* If the total is zero, stop",
                "\" If the total is zero, stop",
            ),
            ("* a=b and don't", "\" a=b and don't"),
            ("* Data: see below.", "\" Data: see below."),
        ],
        "\" If the total is zero, stop\n\" a=b and don't\n\" Data: see below.\nx = 1.\n",
    );
    // A near miss of each other condition: `<=` and an arrow between
    // blanks (2), a bracket with text in it (3), a bracket inside (5), an
    // upper-case first word without the end punctuation and one of one
    // letter (7).
    ok32(
        "* a <= b, go -> there\n* see run(x) now\n* the (main) part\n* TODO rework this\n* X.\nx = 1.\n",
        &[
            ("* a <= b, go -> there", "\" a <= b, go -> there"),
            ("* see run(x) now", "\" see run(x) now"),
            ("* the (main) part", "\" the (main) part"),
            ("* TODO rework this", "\" TODO rework this"),
            ("* X.", "\" X."),
        ],
        "\" a <= b, go -> there\n\" see run(x) now\n\" the (main) part\n\" TODO rework this\n\" X.\nx = 1.\n",
    );
}

#[test]
fn fix_032_rejects_the_lines_the_specification_does_not_rewrite() {
    for (line, why) in [
        (
            "*    lo_contract_exp->assert_equals( lo_contract_act ).",
            "condition 2",
        ),
        (
            "*&---------------------------------------------------------------------*",
            "generated",
        ),
        ("*&      Form  create_fieldcat", "generated"),
        ("*\"  IMPORTING", "generated"),
        ("*\"     VALUE(IV_NAME) TYPE  STRING", "generated"),
        ("* call run(", "condition 3"),
    ] {
        let src = format!("{line}\nx = 1.\n");
        let content = line.trim_start_matches('*').trim();
        let new = format!("\" {content}");
        let r = run(R32, &src, move |step: &Step| {
            vec![comment_edit(
                R32,
                comment(step, line),
                CommentChange::Text(new.clone()),
            )]
        });
        rejected_for(&r, R32, why);
    }
}

#[test]
fn fix_032_rejects_runs_with_a_code_like_line_by_each_condition() {
    for (line, n) in [
        ("* \"lv_x = 1.", 1),
        ("* a = b", 2),
        ("* total += 1", 2),
        ("* zcl_x=>run", 2),
        ("* call run( ) here", 3),
        ("* the value 'X' is set", 4),
        ("* (see below", 5),
        ("* see the note (below).", 5),
        ("* DATA lv_x TYPE i", 6),
        ("* endloop", 6),
        ("* data(lv_x) TYPE i", 6),
        ("* TODO: rework.", 7),
    ] {
        // The code-like line is the other line of the run: the text line
        // is converted, the run is not.
        let src = format!("* plain text\n{line}\nx = 1.\n");
        let r = run(R32, &src, |step: &Step| {
            vec![comment_edit(
                R32,
                comment(step, "* plain text"),
                CommentChange::Text("\" plain text".into()),
            )]
        });
        rejected_for(&r, R32, &format!("condition {n}"));
    }
}

#[test]
fn fix_032_reads_letters_digits_and_upper_case_as_unicode() {
    // Each line is code-like only by a non-ASCII character of condition 7
    // (digits of Nd and No, an upper-case letter) or 2: the whole run
    // converted with the right text is still rejected.
    for (line, n) in [("* ٣٤.", 7), ("* ²³:", 7), ("* ÄÖ.", 7), ("* ä = b", 2)] {
        let src = format!("* plain text\n{line}\nx = 1.\n");
        let content = line.trim_start_matches('*').trim();
        let new = format!("\" {content}");
        let r = run(R32, &src, move |step: &Step| {
            vec![
                comment_edit(
                    R32,
                    comment(step, "* plain text"),
                    CommentChange::Text("\" plain text".into()),
                ),
                comment_edit(R32, comment(step, line), CommentChange::Text(new.clone())),
            ]
        });
        rejected_for(&r, R32, &format!("condition {n}"));
    }
    // A near miss: digits without the end punctuation of condition 7.
    ok32(
        "* plain text\n* 34 is the count\nx = 1.\n",
        &[
            ("* plain text", "\" plain text"),
            ("* 34 is the count", "\" 34 is the count"),
        ],
        "\" plain text\n\" 34 is the count\nx = 1.\n",
    );
}

#[test]
fn fix_032_rejects_runs_with_a_generated_line() {
    for line in [
        "* <SIGNATURE>---",
        "* | text",
        "* +-----+",
        "*& head",
        "*\" sig",
    ] {
        let src = format!("* plain text\n{line}\nx = 1.\n");
        let r = run(R32, &src, |step: &Step| {
            vec![comment_edit(
                R32,
                comment(step, "* plain text"),
                CommentChange::Text("\" plain text".into()),
            )]
        });
        rejected_for(&r, R32, "generated");
    }
}

#[test]
fn fix_032_rejects_one_line_of_a_run_alone() {
    no32(
        "* first\n* second\nx = 1.\n",
        &[("* first", "\" first")],
        "as a whole",
    );
    no32(
        "* first\n* second\n* third\nx = 1.\n",
        &[("* first", "\" first"), ("* third", "\" third")],
        "as a whole",
    );
    let r = run(R32, "x = 1.\n* a\n* b\n", changes(R32, &[("* b", "\" b")]));
    rejected_at_end(&r, R32, "as a whole");
}

#[test]
fn fix_032_rejects_wrong_text_handling() {
    for (old, new) in [
        // Leading `*` kept, trailing `*` kept, `-` count wrong.
        ("**** heading ****", "\" *** heading ----"),
        ("**** heading ****", "\" heading ****"),
        ("**** heading ****", "\" heading ---"),
        // No blank after `"`, a blank after an empty one, indentation kept.
        ("* text", "\"text"),
        ("*   text", "\"   text"),
        // The leading `*` of a separator removed.
        ("*****", "\""),
        // A `*` line kept as `*`.
        ("* text", "* text"),
        // Another text.
        ("* text", "\" Text"),
    ] {
        let src = format!("{old}\nx = 1.\n");
        let r = run(R32, &src, move |step: &Step| {
            vec![comment_edit(
                R32,
                comment(step, old),
                CommentChange::Text(new.into()),
            )]
        });
        rejected_for(&r, R32, "After");
    }
    // An empty line of a run written with a blank: the lexer drops the
    // blank, so the generic checker finds another text first (F.4).
    rejected_by(
        &run(
            R32,
            "* a\n*\nx = 1.\n",
            changes(R32, &[("* a", "\" a"), ("*", "\" ")]),
        ),
        R32,
        "F.4",
    );
    // The relative indentation of the run lost.
    no32(
        "* a\n*   b\nx = 1.\n",
        &[("* a", "\" a"), ("*   b", "\" b")],
        "After",
    );
    // A tab, which the specification does not settle as a blank.
    no32("*\ttext\nx = 1.\n", &[("*\ttext", "\" text")], "tab");
}

#[test]
fn fix_032_rejects_other_comments_and_places() {
    // An end-of-line comment.
    no32("x = 1. \" note\n", &[("\" note", "\" Note")], "Pattern");
    // A `"` comment line, ABAP Doc.
    no32("\" note\nx = 1.\n", &[("\" note", "\" Note")], "Pattern");
    no32("\"! doc\nx = 1.\n", &[("\"! doc", "\"! Doc")], "Pattern");
    // A `*` line inside a statement.
    no32(
        "lv_x = 1 +\n* inside\n  2.\n",
        &[("* inside", "\" inside")],
        "inside a statement",
    );
    // A `*` line removed instead of changed.
    rejected_for(
        &run(R32, "* text\nx = 1.\n", removals(R32, &["* text"])),
        R32,
        "After",
    );
    // A token edit under the rule's ID.
    let r = run(R32, "* text\nx = a.\n", |step: &Step| {
        let a = find(step, "a", 0);
        vec![common::edit(
            R32,
            a,
            a..a + 1,
            vec![common::new("b", false)],
        )]
    });
    rejected(&r, R32);
}

// ---- ABAP-FIX-033 -------------------------------------------------------------

const R33: &str = "ABAP-FIX-033";

fn ok33(src: &str, old: &'static [&'static str], expected: &str) {
    accepted(&run(R33, src, removals(R33, old)), expected);
}

fn no33(src: &str, old: &'static [&'static str], why: &str) {
    rejected_for(&run(R33, src, removals(R33, old)), R33, why);
}

/// `n` assignments, each on its own line.
fn stmts(n: usize) -> String {
    (1..=n).map(|i| format!("  x{i} = {i}.\n")).collect()
}

#[test]
fn fix_033_examples_pass() {
    ok33(
        "IF <lft_tab> IS ASSIGNED.\n  x = 1.\nENDIF. \" IF <lft_tab> IS ASSIGNED.\n",
        &["\" IF <lft_tab> IS ASSIGNED."],
        "IF <lft_tab> IS ASSIGNED.\n  x = 1.\nENDIF.\n",
    );
    ok33(
        "FORM set_requests.\n  x = 1.\nENDFORM.                    \"set_requests\n",
        &["\"set_requests"],
        "FORM set_requests.\n  x = 1.\nENDFORM.\n",
    );
    ok33(
        "CLASS lcl_Adf_Service_Reprocess_T IMPLEMENTATION.\nENDCLASS.       \"lcl_Adf_Service_Reprocess_T\n",
        &["\"lcl_Adf_Service_Reprocess_T"],
        "CLASS lcl_Adf_Service_Reprocess_T IMPLEMENTATION.\nENDCLASS.\n",
    );
}

#[test]
fn fix_033_accepts_each_reading_of_the_match() {
    let src = |c: &str| format!("IF <lft_tab> IS ASSIGNED.\n  x = 1.\nENDIF. {c}\n");
    for c in [
        // From the second token, a prefix, any letter case, up to four
        // dots, blanks anywhere or none.
        "\" <lft_tab> IS ASSIGNED",
        "\" IF <lft_tab>",
        "\"if <LFT_TAB> is assigned",
        "\" IF <lft_tab> IS ASSIGNED....",
        "\"   IF<lft_tab>IS   ASSIGNED",
        "\" IF",
    ] {
        let r = run(R33, &src(c), move |step: &Step| {
            vec![comment_edit(
                R33,
                (ix(step.tokens().len() - 1), TRAIL, 0),
                CommentChange::Remove,
            )]
        });
        accepted(&r, &src("").replace("ENDIF. \n", "ENDIF.\n"));
    }
    // Every closer of a block, nested blocks each with its own opener.
    ok33(
        "LOOP AT lt_items INTO ls_item.\n  IF a = 1.\n    x = 1.\n  ENDIF. \" IF a = 1\nENDLOOP. \" LOOP AT lt_items INTO ls_item\n",
        &["\" IF a = 1", "\" LOOP AT lt_items INTO ls_item"],
        "LOOP AT lt_items INTO ls_item.\n  IF a = 1.\n    x = 1.\n  ENDIF.\nENDLOOP.\n",
    );
    ok33(
        "METHOD run.\n  x = 1.\nENDMETHOD. \"run\n",
        &["\"run"],
        "METHOD run.\n  x = 1.\nENDMETHOD.\n",
    );
    ok33(
        "TRY.\n  x = 1.\nENDTRY. \" try\n",
        &["\" try"],
        "TRY.\n  x = 1.\nENDTRY.\n",
    );
}

#[test]
fn fix_033_rejects_what_the_specification_does_not_rewrite() {
    // The "Not rewritten" examples.
    no33(
        "LOOP AT lt_items INTO ls_item.\n  x = 1.\nENDLOOP. \" at items\n",
        &["\" at items"],
        "Pattern 3",
    );
    no33(
        "IF a = 1.\n  x = 1.\nENDIF. \"#EC NEEDED\n",
        &["\"#EC NEEDED"],
        "Pattern 2",
    );
    no33(
        "CLASS lcl_x IMPLEMENTATION.\nENDCLASS. \" lcl_x DEFINITION\n",
        &["\" lcl_x DEFINITION"],
        "Pattern 3",
    );
    // ABAP Doc, a `""` comment, a pseudo comment in lower case.
    no33(
        "IF a = 1.\nENDIF. \"! IF a = 1\n",
        &["\"! IF a = 1"],
        "Pattern 2",
    );
    no33(
        "IF a = 1.\nENDIF. \"\" IF a = 1\n",
        &["\"\" IF a = 1"],
        "Pattern 2",
    );
    no33(
        "IF a = 1.\nENDIF. \"#ec needed\n",
        &["\"#ec needed"],
        "Pattern 2",
    );
    // Statements that close and open, and others.
    no33(
        "IF a = 1.\n  x = 1.\nELSE. \" IF a = 1\n  x = 2.\nENDIF.\n",
        &["\" IF a = 1"],
        "Pattern 1",
    );
    no33(
        "CASE a.\n  WHEN 1. \" CASE a\n    x = 1.\nENDCASE.\n",
        &["\" CASE a"],
        "Pattern 1",
    );
    no33("x = 1. \" x = 1\n", &["\" x = 1"], "Pattern 1");
    // A comment line in front of a closer.
    no33(
        "IF a = 1.\n  x = 1.\n\" IF a = 1\nENDIF.\n",
        &["\" IF a = 1"],
        "Pattern 2",
    );
    // An end-of-line comment behind another token of the closer.
    no33(
        "IF a = 1.\n  x = 1.\nENDIF \" IF a = 1\n.\n",
        &["\" IF a = 1"],
        "Pattern 2",
    );
}

#[test]
fn fix_033_rejects_comments_that_do_not_repeat_their_opener() {
    let src = |c: &str| format!("IF <lft_tab> IS ASSIGNED.\n  x = 1.\nENDIF. {c}\n");
    for c in [
        // From the third token, more than the opener, other words, five
        // dots, only dots, a part of a token.
        "\" IS ASSIGNED",
        "\" IF <lft_tab> IS ASSIGNED AND more",
        "\" end of the check",
        "\" IF <lft_tab>.....",
        "\" ...",
        "\" IF <lft",
    ] {
        let r = run(R33, &src(c), move |step: &Step| {
            vec![comment_edit(
                R33,
                (ix(step.tokens().len() - 1), TRAIL, 0),
                CommentChange::Remove,
            )]
        });
        rejected_for(&r, R33, "Pattern 3");
    }
    // The wrong block: the inner closer named by the outer opener.
    no33(
        "LOOP AT lt_items INTO ls_item.\n  IF a = 1.\n    x = 1.\n  ENDIF. \" LOOP AT lt_items\nENDLOOP.\n",
        &["\" LOOP AT lt_items"],
        "Pattern 3",
    );
    // Blanks inside a literal are part of the token.
    no33(
        "IF a = 'x y'.\nENDIF. \" IF a = 'xy'\n",
        &["\" IF a = 'xy'"],
        "Pattern 3",
    );
    // The section's examples of the two readings: dots apart from each
    // other (c1 `IFx.`), and a literal with a blank (c1 `IFx='ab'`).
    no33("IF x.\nENDIF. \" IF x. .\n", &["\" IF x. ."], "Pattern 3");
    no33(
        "IF x = 'a b'.\nENDIF. \" IF x = 'a b'\n",
        &["\" IF x = 'a b'"],
        "Pattern 3",
    );
    // Letter case is ignored for ASCII letters only.
    no33(
        "IF ä = 1.\nENDIF. \" IF Ä = 1\n",
        &["\" IF Ä = 1"],
        "Pattern 3",
    );
    ok33(
        "IF ä = 1.\nENDIF. \" if ä = 1\n",
        &["\" if ä = 1"],
        "IF ä = 1.\nENDIF.\n",
    );
}

#[test]
fn fix_033_limits_blocks_to_20_statements_but_not_procedures() {
    let block = |n: usize| format!("IF a = 1.\n{}ENDIF. \" IF a = 1\n", stmts(n));
    ok33(
        &block(20),
        &["\" IF a = 1"],
        &format!("IF a = 1.\n{}ENDIF.\n", stmts(20)),
    );
    no33(&block(21), &["\" IF a = 1"], "Pattern 4");
    // Inside a method too.
    no33(
        &format!("METHOD m.\n{}ENDMETHOD.\n", block(21)),
        &["\" IF a = 1"],
        "Pattern 4",
    );
    // Nested statements count.
    no33(
        &format!(
            "LOOP AT t INTO s.\n  IF b = 1.\n{}  ENDIF.\nENDLOOP. \" LOOP AT t\n",
            stmts(19)
        ),
        &["\" LOOP AT t"],
        "Pattern 4",
    );
    // Procedures, classes and interfaces have no limit.
    for (open, close, c) in [
        ("METHOD m.", "ENDMETHOD.", "\" m"),
        ("FORM f.", "ENDFORM.", "\" f"),
        ("FUNCTION z_f.", "ENDFUNCTION.", "\" z_f"),
        ("MODULE pbo OUTPUT.", "ENDMODULE.", "\" pbo"),
    ] {
        let src = format!("{open}\n{}{close} {c}\n", stmts(25));
        let r = run(R33, &src, move |step: &Step| {
            vec![comment_edit(
                R33,
                (ix(step.tokens().len() - 1), TRAIL, 0),
                CommentChange::Remove,
            )]
        });
        accepted(&r, &format!("{open}\n{}{close}\n", stmts(25)));
    }
    let class = format!(
        "CLASS c IMPLEMENTATION.\n{}ENDCLASS. \" c\n",
        (1..=21)
            .map(|i| format!("  METHOD m{i}.\n  ENDMETHOD.\n"))
            .collect::<String>()
    );
    accepted(
        &run(R33, &class, removals(R33, &["\" c"])),
        &class.replace("ENDCLASS. \" c", "ENDCLASS."),
    );
}

#[test]
fn fix_033_rejects_wrong_reports() {
    // Changed instead of removed.
    rejected_for(
        &run(
            R33,
            "IF a = 1.\nENDIF. \" IF a = 1\n",
            changes(R33, &[("\" IF a = 1", "\" end")]),
        ),
        R33,
        "After",
    );
    // A token edit under the rule's ID.
    let r = run(R33, "IF a = 1.\nENDIF. \" IF a = 1\n", |step: &Step| {
        let a = find(step, "a", 0);
        vec![common::edit(
            R33,
            a,
            a..a + 1,
            vec![common::new("b", false)],
        )]
    });
    rejected(&r, R33);
}

// ---- ABAP-FIX-034 -------------------------------------------------------------

const R34: &str = "ABAP-FIX-034";

/// The edit unit at the `nth` token `p` (`.` or `,`): `pragma` created in
/// front of it, and its pseudo comment changed by `change`.
fn unit(
    p: &'static str,
    nth: usize,
    pragma: &'static str,
    change: Option<CommentChange>,
) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let i = find(step, p, nth);
        let mut edits = vec![common::edit(
            R34,
            i,
            i..i + 1,
            vec![
                Item::New {
                    text: pragma.into(),
                    glued: false,
                },
                Item::Kept {
                    token: ix(i),
                    glued: true,
                },
            ],
        )];
        if let Some(c) = &change {
            edits.push(comment_edit(R34, (ix(i), TRAIL, 0), c.clone()));
        }
        edits
    }
}

fn remove() -> Option<CommentChange> {
    Some(CommentChange::Remove)
}

fn to(text: &str) -> Option<CommentChange> {
    Some(CommentChange::Text(text.into()))
}

fn ok34(src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static, expected: &str) {
    accepted(&run_at(R34, src, Some("7.02"), plan), expected);
}

fn no34(src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static, why: &str) {
    rejected_for(&run_at(R34, src, Some("7.54"), plan), R34, why);
}

#[test]
fn fix_034_examples_pass() {
    ok34(
        "DATA: a TYPE string, \"#EC NEEDED\n      b TYPE string.\n",
        unit(",", 0, "##NEEDED", remove()),
        "DATA: a TYPE string ##NEEDED,\n      b TYPE string.\n",
    );
    ok34(
        "lv_x = 'abc'. \"#EC NOTEXT some text\n",
        unit(".", 0, "##NO_TEXT", to("\" some text")),
        "lv_x = 'abc' ##NO_TEXT. \" some text\n",
    );
    ok34(
        "DATA d TYPE string. \"#EC NEEDED .\n",
        unit(".", 0, "##NEEDED", remove()),
        "DATA d TYPE string ##NEEDED.\n",
    );
}

#[test]
fn fix_034_accepts_each_form_the_specification_allows() {
    // `"#EC` in any letter case, the rest `.` removed, a shared pragma, the
    // same pragma in another part of the chain.
    ok34(
        "lv_x = 'abc'. \"#ec NOTEXT\n",
        unit(".", 0, "##NO_TEXT", remove()),
        "lv_x = 'abc' ##NO_TEXT.\n",
    );
    ok34(
        "lv_x = 'abc'. \"#EC NOTEXT .\n",
        unit(".", 0, "##NO_TEXT", remove()),
        "lv_x = 'abc' ##NO_TEXT.\n",
    );
    ok34(
        "x = 1. \"#EC CURS_PERF\n",
        unit(".", 0, "##CURSOR_LOST", remove()),
        "x = 1 ##CURSOR_LOST.\n",
    );
    ok34(
        "DATA: a TYPE string ##NEEDED,\n      b TYPE string. \"#EC NEEDED\n",
        unit(".", 0, "##NEEDED", remove()),
        "DATA: a TYPE string ##NEEDED,\n      b TYPE string ##NEEDED.\n",
    );
    // Every release from 7.02 on.
    accepted(
        &run_at(
            R34,
            "x = 1. \"#EC NEEDED\n",
            Some("8.16"),
            unit(".", 0, "##NEEDED", remove()),
        ),
        "x = 1 ##NEEDED.\n",
    );
}

#[test]
fn fix_034_rejects_what_the_specification_does_not_rewrite() {
    // Behind a colon: the comment edit alone (a pragma there is no created
    // pragma of E3).
    let src = "DATA: \"#EC NEEDED\n  c TYPE string.\n";
    no34(src, removals(R34, &["\"#EC NEEDED"]), "Pattern 1");
    // The section's other examples: a SQL column list without a colon, two
    // blanks behind the ID, the same code in lower case.
    no34(
        "SELECT carrid, \"#EC NEEDED\n       connid FROM spfli INTO TABLE @lt.\n",
        unit(",", 0, "##NEEDED", remove()),
        "Pattern 1",
    );
    no34(
        "lv_x = 'abc'. \"#EC NOTEXT  some text\n",
        unit(".", 0, "##NO_TEXT", to("\" some text")),
        "Pattern 2",
    );
    no34(
        "DATA e TYPE string ##needed. \"#EC NEEDED\n",
        unit(".", 0, "##NEEDED", remove()),
        "Pattern 4",
    );
    no34(
        "DATA e TYPE string ##NEEDED[x]. \"#EC NEEDED\n",
        unit(".", 0, "##NEEDED", remove()),
        "Pattern 4",
    );
    // Code Inspector, mid-statement.
    no34(
        "CALL METHOD lo_x->m \"#EC CI_SUBRC\n  EXPORTING a = 1.\n",
        removals(R34, &["\"#EC CI_SUBRC"]),
        "Pattern 1",
    );
    no34(
        "CALL METHOD lo_x->m. \"#EC CI_SUBRC\n",
        unit(".", 0, "##SUBRC_OK", remove()),
        "Pattern 3",
    );
    // Two pragmas.
    for pragma in ["##LIT_COMPATIBLE", "##LIT_INCOMP"] {
        no34(
            "zcl_x=>m( 'a' ). \"#EC LIT_INCOMP\n",
            unit(".", 0, pragma, remove()),
            "Pattern 3",
        );
    }
    // No pragma, `*`, `"#AU`, an unknown ID, the ID ABAP Cleaner corrects.
    for (c, why) in [
        ("\"#EC *", "Pattern 2"),
        ("\"#EC FOO_BAR", "Pattern 3"),
        ("\"#EC ENHOK", "Pattern 3"),
    ] {
        let src = format!("x = 1. {c}\n");
        no34(&src, unit(".", 0, "##NEEDED", remove()), why);
    }
    // A test class pseudo comment: no created pragma goes with it (F.4), so
    // the comment edit alone.
    no34(
        "x = 1. \"#AU RISK_LEVEL\n",
        removals(R34, &["\"#AU RISK_LEVEL"]),
        "Pattern 2",
    );
    // A pseudo comment on a line of its own.
    no34(
        "x = 1.\n\"#EC NEEDED\ny = 2.\n",
        removals(R34, &["\"#EC NEEDED"]),
        "Pattern 1",
    );
}

#[test]
fn fix_034_rejects_near_misses_of_each_condition() {
    for (c, why) in [
        // Lower-case ID, two blanks, none, a period glued to the ID, two
        // blanks in front of the rest.
        ("\"#EC needed", "Pattern 2"),
        ("\"#EC  NEEDED", "Pattern 2"),
        ("\"#ECNEEDED", "Pattern 2"),
        ("\"#EC NEEDED.", "Pattern 2"),
        ("\"#EC NEEDED  text", "Pattern 2"),
    ] {
        let src = format!("x = 1. {c}\n");
        no34(&src, unit(".", 0, "##NEEDED", remove()), why);
    }
    // Pattern 4: the pragma already in the part, in any letter case.
    no34(
        "x = 1 ##NEEDED. \"#EC NEEDED\n",
        unit(".", 0, "##NEEDED", remove()),
        "Pattern 4",
    );
    no34(
        "x = 1 ##needed. \"#EC NEEDED\n",
        unit(".", 0, "##NEEDED", remove()),
        "Pattern 4",
    );
    // A comma that ends no element of a chain.
    no34(
        "WRITE / a, \"#EC NOTEXT\n  b.\n",
        unit(",", 0, "##NO_TEXT", remove()),
        "Pattern 1",
    );
    no34(
        "WRITE: f( a, \"#EC NOTEXT\n  b ), c.\n",
        unit(",", 0, "##NO_TEXT", remove()),
        "Pattern 1",
    );
}

#[test]
fn fix_034_needs_release_7_02() {
    let src = "x = 1. \"#EC NEEDED\n";
    for release in [None, Some("7.00"), Some("7.01")] {
        let r = run_at(R34, src, release, unit(".", 0, "##NEEDED", remove()));
        rejected_for(&r, R34, "minimum release");
    }
}

#[test]
fn fix_034_rejects_wrong_reports() {
    let src = "lv_x = 'abc'. \"#EC NOTEXT some text\n";
    // The wrong pragma, in lower case.
    no34(src, unit(".", 0, "##NEEDED", to("\" some text")), "After");
    no34(src, unit(".", 0, "##no_text", to("\" some text")), "After");
    // The rest of the comment lost, or written otherwise.
    no34(src, unit(".", 0, "##NO_TEXT", remove()), "After");
    no34(src, unit(".", 0, "##NO_TEXT", to("\"some text")), "After");
    no34(src, unit(".", 0, "##NO_TEXT", to("\" some text.")), "After");
    // A rest of `.` kept.
    no34(
        "x = 1. \"#EC NEEDED .\n",
        unit(".", 0, "##NEEDED", to("\" .")),
        "After",
    );
    // The pseudo comment removed without its pragma.
    no34(
        "x = 1. \"#EC NEEDED\n",
        removals(R34, &["\"#EC NEEDED"]),
        "After",
    );
    // The pseudo comment left in place: the generic checker rejects the
    // pragma first (F.4).
    let r = run_at(
        R34,
        "x = 1. \"#EC NEEDED\n",
        Some("7.54"),
        unit(".", 0, "##NEEDED", None),
    );
    rejected_by(&r, R34, "F.4");
    // The pragma in front of the other period or comma: no unit (F.4).
    let r = run_at(
        R34,
        "DATA: a TYPE string, \"#EC NEEDED\n      b TYPE string.\n",
        Some("7.54"),
        |step: &Step| {
            let mut e = unit(".", 0, "##NEEDED", None)(step);
            let comma = find(step, ",", 0);
            e.push(comment_edit(
                R34,
                (ix(comma), TRAIL, 0),
                CommentChange::Remove,
            ));
            e
        },
    );
    rejected_by(&r, R34, "F.4");
}

// ---- the settled readings -------------------------------------------------------

/// The run `* plain text` and `line` in front of `x = 1.`, both converted
/// with the text "After" gives them.
fn whole_run(line: &'static str) -> Rewritten {
    let src = format!("* plain text\n{line}\nx = 1.\n");
    let new = format!("\" {}", line.trim_start_matches('*').trim());
    run(R32, &src, move |step: &Step| {
        vec![
            comment_edit(
                R32,
                comment(step, "* plain text"),
                CommentChange::Text("\" plain text".into()),
            ),
            comment_edit(R32, comment(step, line), CommentChange::Text(new.clone())),
        ]
    })
}

#[test]
fn fix_032_condition_2_takes_the_ends_of_k_as_blanks_only_next_to_assignments() {
    for line in ["* = b", "* a ="] {
        rejected_for(&whole_run(line), R32, "condition 2");
    }
    // Another character next to `=`, and an arrow at an end of K.
    for line in ["* a == b", "* a <= b", "* ->x", "* x=>"] {
        let r = whole_run(line);
        assert!(r.diagnostics.is_empty(), "{line}: {:?}", r.diagnostics);
        assert!(r.text.is_some(), "{line}: nothing rewritten");
    }
}

#[test]
fn fix_032_condition_7_needs_no_upper_case_letter() {
    for line in ["* 10:", "* --,"] {
        rejected_for(&whole_run(line), R32, "condition 7");
    }
    // One character without the trailing one is not enough.
    let r = whole_run("* 1.");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn fix_033_removes_the_longest_dot_suffix_only() {
    // Four dots go; of five, one stays and the comment repeats nothing.
    ok33(
        "IF a = 1.\nENDIF. \" IF a = 1....\n",
        &["\" IF a = 1...."],
        "IF a = 1.\nENDIF.\n",
    );
    no33(
        "IF a = 1.\nENDIF. \" IF a = 1.....\n",
        &["\" IF a = 1....."],
        "Pattern 3",
    );
}

#[test]
fn fix_034_reads_r_as_the_lexer_gives_the_comment() {
    // A blank behind the ID and nothing else: the lexer drops it, so
    // nothing remains and the comment goes.
    ok34(
        "x = 1. \"#EC NEEDED \n",
        unit(".", 0, "##NEEDED", remove()),
        // The blank behind the comment is no part of it and stays for
        // `format`.
        "x = 1 ##NEEDED. \n",
    );
    // Blanks at the end of the line are no part of the comment, so none of
    // R (they stay as whitespace for `format`); blanks inside R stay.
    ok34(
        "x = 1. \"#EC NEEDED a  b  \n",
        unit(".", 0, "##NEEDED", to("\" a  b")),
        "x = 1 ##NEEDED. \" a  b  \n",
    );
    no34(
        "x = 1. \"#EC NEEDED a  b\n",
        unit(".", 0, "##NEEDED", to("\" a b")),
        "After",
    );
    // `#EC` in any letter case, though the lexer gives only `"#EC` its own
    // kind of comment.
    for c in ["\"#Ec NEEDED", "\"#eC NEEDED"] {
        let src = format!("x = 1. {c}\n");
        ok34(
            &src,
            unit(".", 0, "##NEEDED", remove()),
            "x = 1 ##NEEDED.\n",
        );
    }
}
