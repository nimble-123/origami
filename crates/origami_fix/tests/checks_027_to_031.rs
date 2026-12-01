//! The F.3 checks of ABAP-FIX-027 to 031 against docs/REWRITES.md, through
//! the real pipeline (see `checks.rs`): each must accept every rewrite of
//! the specification and reject every excluded form, wrong report and wrong
//! result (W005, statement unchanged). ABAP-FIX-027, 028, 030 and 031 add
//! statements and re-close blocks (engine stage E2b); the conditions they
//! write are given here token by token, apart from the checks' N(c).

mod common;

use common::{Plan, accepted, edit, find, new, rejected, rejected_by, rejected_for, run};
use origami_fix::{Edit, Item, Rewritten, Step};
use std::ops::Range;

fn first_word(step: &Step, s: usize) -> String {
    let r = &step.statements[s];
    step.token_text(common::ix(r.start)).to_ascii_uppercase()
}

/// The `nth` statement (from 0) whose first word is `word`.
fn statement(step: &Step, word: &str, nth: usize) -> usize {
    (0..step.statements.len())
        .filter(|&s| first_word(step, s) == word)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}. statement `{word}`"))
}

/// Rewritten without a diagnostic.
fn passes(r: &Rewritten) {
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert!(r.text.is_some(), "nothing rewritten");
}

/// How a test writes the condition c of a statement, by token offsets in c.
#[derive(Debug, Clone, Copy)]
enum Neg {
    /// `NOT ( c )`.
    Wrap,
    /// `NOT c`.
    Prefix,
    /// c without the token at the offset.
    Drop(usize),
    /// c with the token at the offset replaced by a new token.
    Swap(usize, &'static str),
    /// c with a new `NOT` in front of the token at the offset.
    NotAt(usize),
    /// c unchanged.
    Same,
}

fn condition(step: &Step, c: Range<usize>, neg: Neg) -> Vec<Item> {
    let keep = |r: Range<usize>| r.map(|i| Item::keep(step, i)).collect::<Vec<_>>();
    let at = |k: usize| c.start + k;
    match neg {
        Neg::Wrap => [
            vec![new("NOT", false), new("(", false)],
            keep(c.clone()),
            vec![new(")", false)],
        ]
        .concat(),
        Neg::Prefix => [vec![new("NOT", false)], keep(c)].concat(),
        Neg::Drop(k) => [keep(c.start..at(k)), keep(at(k) + 1..c.end)].concat(),
        Neg::Swap(k, w) => [
            keep(c.start..at(k)),
            vec![new(w, false)],
            keep(at(k) + 1..c.end),
        ]
        .concat(),
        Neg::NotAt(k) => [
            keep(c.start..at(k)),
            vec![new("NOT", false)],
            keep(at(k)..c.end),
        ]
        .concat(),
        Neg::Same => keep(c),
    }
}

/// The added statements `word.` and `ENDIF.`, the periods glued.
fn added(word: &str) -> Vec<Item> {
    vec![
        new(word, false),
        Item::period(true),
        new("ENDIF", false),
        Item::period(true),
    ]
}

/// The edit of statement `s`: its first token replaced by `first`, c
/// negated by `neg`, the period kept, then `then`.
fn guard_edit(
    step: &Step,
    rule: &'static str,
    s: usize,
    first: Item,
    neg: Neg,
    then: Vec<Item>,
) -> Edit {
    let r = step.statements[s].clone();
    let mut with = vec![first];
    with.extend(condition(step, r.start + 1..r.end - 1, neg));
    with.push(Item::keep(step, r.end - 1));
    with.extend(then);
    edit(rule, r.start, r, with)
}

/// The `nth` `CHECK` as `IF N(c). word. ENDIF.`, with c written by `neg`.
fn guard(
    rule: &'static str,
    nth: usize,
    neg: Neg,
    word: &'static str,
) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let s = statement(step, "CHECK", nth);
        vec![guard_edit(
            step,
            rule,
            s,
            new("IF", false),
            neg,
            added(word),
        )]
    }
}

/// The `IF` blocks opened by the `nth` `IF` statements, each as an edit
/// unit: `IF N(c). word. ENDIF.`, `IF` and the period kept, and its `ENDIF`
/// removed.
fn reclose(
    rule: &'static str,
    blocks: &[(usize, Neg)],
    word: &'static str,
) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    let blocks = blocks.to_vec();
    move |step| {
        blocks
            .iter()
            .flat_map(|&(nth, neg)| {
                let f = statement(step, "IF", nth);
                let d = step.block_pair(f).expect("a closer");
                let r = step.statements[f].clone();
                let dr = step.statements[d].clone();
                [
                    guard_edit(step, rule, f, Item::keep(step, r.start), neg, added(word)),
                    edit(rule, dr.start, dr, Vec::new()),
                ]
            })
            .collect()
    }
}

/// `n` assignments `x1 = 1.` …, each on its own line with `indent`.
fn stmts(n: usize, indent: &str) -> String {
    (1..=n).map(|i| format!("{indent}x{i} = {i}.\n")).collect()
}

// ---- ABAP-FIX-027 -------------------------------------------------------------

const R27: &str = "ABAP-FIX-027";

/// `check` in a `LOOP`, with an assignment after it.
fn in_loop(check: &str) -> String {
    format!("LOOP AT lt_items INTO ls_item.\n  {check}\n  x = 1.\nENDLOOP.\n")
}

fn ok27(src: &str, neg: Neg, expected: &str) {
    accepted(&run(R27, src, guard(R27, 0, neg, "CONTINUE")), expected);
}

fn no27(src: &str, neg: Neg, why: &str) {
    rejected_for(&run(R27, src, guard(R27, 0, neg, "CONTINUE")), R27, why);
}

#[test]
fn fix_027_examples_pass() {
    for (check, neg, after) in [
        (
            "CHECK ls_item-active = abap_true.",
            Neg::Swap(1, "<>"),
            "IF ls_item-active <> abap_true. CONTINUE. ENDIF.",
        ),
        (
            "CHECK lo_x->is_valid( ls_item ).",
            Neg::Prefix,
            "IF NOT lo_x->is_valid( ls_item ). CONTINUE. ENDIF.",
        ),
        (
            "CHECK lv_object <> 'SICF' AND lv_object <> 'CPUB'.",
            Neg::Wrap,
            "IF NOT ( lv_object <> 'SICF' AND lv_object <> 'CPUB' ). CONTINUE. ENDIF.",
        ),
        (
            "CHECK ls_item-id NOT IN lt_range.",
            Neg::Drop(1),
            "IF ls_item-id IN lt_range. CONTINUE. ENDIF.",
        ),
    ] {
        ok27(&in_loop(check), neg, &in_loop(after));
    }
}

#[test]
fn fix_027_accepts_every_line_of_the_negation() {
    for (check, neg, after) in [
        // Line 3, line 5 both ways, line 6, line 7 both ways, line 4 for
        // `EQ` and `CP`.
        (
            "CHECK NOT a IS INITIAL.",
            Neg::Drop(0),
            "IF a IS INITIAL. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a IS BOUND.",
            Neg::NotAt(2),
            "IF a IS NOT BOUND. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a IS NOT INITIAL.",
            Neg::Drop(2),
            "IF a IS INITIAL. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a IN r.",
            Neg::NotAt(1),
            "IF a NOT IN r. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a BETWEEN 1 AND 9.",
            Neg::NotAt(1),
            "IF a NOT BETWEEN 1 AND 9. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a NOT BETWEEN 1 AND 9.",
            Neg::Drop(1),
            "IF a BETWEEN 1 AND 9. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a EQ b.",
            Neg::Swap(1, "<>"),
            "IF a <> b. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a cp b.",
            Neg::Swap(1, "NP"),
            "IF a NP b. CONTINUE. ENDIF.",
        ),
        // Line 8 for a byte comparison, line 2 for `OR`; a variable `eq`.
        (
            "CHECK a BYTE-CO b.",
            Neg::Prefix,
            "IF NOT a BYTE-CO b. CONTINUE. ENDIF.",
        ),
        (
            "CHECK a = 1 OR b = 2.",
            Neg::Wrap,
            "IF NOT ( a = 1 OR b = 2 ). CONTINUE. ENDIF.",
        ),
        (
            "CHECK eq = 1.",
            Neg::Prefix,
            "IF NOT eq = 1. CONTINUE. ENDIF.",
        ),
    ] {
        ok27(&in_loop(check), neg, &in_loop(after));
    }
}

#[test]
fn fix_027_accepts_every_loop_and_the_comments_it_keeps() {
    let check = "CHECK a = 1.";
    let after = "IF a <> 1. CONTINUE. ENDIF.";
    for (open, close) in [
        ("DO 3 TIMES.", "ENDDO."),
        ("WHILE i < 3.", "ENDWHILE."),
        ("SELECT * FROM sflight INTO ls_f.", "ENDSELECT."),
        (
            "WITH +a AS ( SELECT carrid FROM scarr ) SELECT * FROM +a INTO @DATA(ls_a).",
            "ENDWITH.",
        ),
        (
            "PROVIDE FIELDS * FROM it1 INTO wa1 VALID f1 BOUNDS b1 AND e1 BETWEEN lo AND hi.",
            "ENDPROVIDE.",
        ),
        ("LOOP AT SCREEN.", "ENDLOOP."),
        ("LOOP AT GROUP <g> INTO DATA(m).", "ENDLOOP."),
    ] {
        let src = |c: &str| format!("{open}\n  {c}\n{close}\n");
        ok27(&src(check), Neg::Swap(1, "<>"), &src(after));
    }
    // In a loop of a method, of an event block, in an `IF` of a loop, in
    // a `TRY` (not in its `CLEANUP`), after the `CLEANUP` of a `TRY` that
    // has ended.
    for (head, tail) in [
        (
            "METHOD m.\n  LOOP AT t INTO l.\n",
            "  ENDLOOP.\nENDMETHOD.\n",
        ),
        ("START-OF-SELECTION.\n  DO.\n", "  ENDDO.\n"),
        ("DO.\n  IF b = 2.\n", "  ENDIF.\nENDDO.\n"),
        ("DO.\n  TRY.\n", "    CATCH cx_root.\n  ENDTRY.\nENDDO.\n"),
        (
            "DO.\n  TRY.\n      x = 1.\n    CLEANUP.\n      y = 1.\n  ENDTRY.\n",
            "ENDDO.\n",
        ),
    ] {
        let src = |c: &str| format!("{head}    {c}\n{tail}");
        ok27(&src(check), Neg::Swap(1, "<>"), &src(after));
    }
    // Comments that lead `CHECK` lead `IF`; an end-of-line comment behind
    // the period stays behind `IF … .`.
    ok27(
        &in_loop("\" skip\n  CHECK a = 1. \" why"),
        Neg::Swap(1, "<>"),
        &in_loop("\" skip\n  IF a <> 1. \" why\n  CONTINUE. ENDIF."),
    );
}

#[test]
fn fix_027_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten": a chain, a selection table, a
    // comment inside.
    no27(
        &in_loop("CHECK: lv_a IS BOUND, lv_b IS BOUND."),
        Neg::Wrap,
        "Pattern 1",
    );
    no27(&in_loop("CHECK sel."), Neg::Prefix, "Pattern 4");
    no27(
        &in_loop("CHECK lv_x = 1 \" the first\n    AND lv_y = 2."),
        Neg::Wrap,
        "Pattern 5",
    );
    // A pragma, `CHECK SELECT-OPTIONS`, a comment line inside.
    no27(&in_loop("CHECK a = 1 ##NEEDED."), Neg::Wrap, "Pattern 1");
    no27(&in_loop("CHECK SELECT-OPTIONS."), Neg::Prefix, "Pattern 1");
    no27(
        &in_loop("CHECK a = 1\n\" inside\n    AND b = 2."),
        Neg::Wrap,
        "Pattern 5",
    );
    // Outside loops: in a method, behind a loop, in an event block.
    for src in [
        "METHOD m.\n  x = 1.\n  CHECK a = 1.\nENDMETHOD.\n",
        "DO.\nENDDO.\nCHECK a = 1.\n",
        "START-OF-SELECTION.\n  CHECK a = 1.\n",
    ] {
        no27(src, Neg::Swap(1, "<>"), "Pattern 2");
    }
    // In a `CLEANUP` block, also in a block inside it.
    for src in [
        "DO.\n  TRY.\n      x = 1.\n    CLEANUP.\n      CHECK a = 1.\n  ENDTRY.\nENDDO.\n",
        "TRY.\n    x = 1.\n  CLEANUP.\n    LOOP AT t INTO l.\n      CHECK a = 1.\n    ENDLOOP.\nENDTRY.\n",
    ] {
        no27(src, Neg::Swap(1, "<>"), "Pattern 3");
    }
}

#[test]
fn fix_027_rejects_wrong_reports() {
    let wrong = |check: &str, plan: Plan| {
        rejected(&run(R27, &in_loop(check), plan), R27);
    };
    let g = |neg: Neg, word: &'static str| -> Plan { Box::new(guard(R27, 0, neg, word)) };
    // `RETURN` where `CONTINUE` belongs.
    wrong("CHECK a = 1.", g(Neg::Swap(1, "<>"), "RETURN"));
    // The operator not flipped, flipped to the wrong word, written as `NE`.
    wrong("CHECK a = 1.", g(Neg::Same, "CONTINUE"));
    wrong("CHECK a < 1.", g(Neg::Swap(1, ">"), "CONTINUE"));
    wrong("CHECK a = 1.", g(Neg::Swap(1, "NE"), "CONTINUE"));
    wrong("CHECK a = 1.", g(Neg::Swap(1, "ne"), "CONTINUE"));
    // `abap_true` swapped to `abap_false` (ABAP Cleaner's `abap-bool`).
    wrong(
        "CHECK ls_item-active = abap_true.",
        g(Neg::Swap(2, "abap_false"), "CONTINUE"),
    );
    // `NOT` missing; brackets missing around `AND`; De Morgan's laws.
    wrong("CHECK lo_x->is_valid( ls_item ).", g(Neg::Same, "CONTINUE"));
    wrong("CHECK a = 1 AND b = 2.", g(Neg::Prefix, "CONTINUE"));
    wrong("CHECK a = 1 OR b = 2.", g(Neg::Prefix, "CONTINUE"));
    wrong(
        "CHECK a <> 1 AND b <> 2.",
        Box::new(|s: &Step| {
            let st = statement(s, "CHECK", 0);
            let r = s.statements[st].clone();
            let k = |o: usize| Item::keep(s, r.start + 1 + o);
            let mut with = vec![new("IF", false), k(0), new("=", false), k(2)];
            with.extend([new("OR", false), k(4), new("=", false), k(6)]);
            with.push(Item::keep(s, r.end - 1));
            with.extend(added("CONTINUE"));
            vec![edit(R27, r.start, r, with)]
        }),
    );
    // `NOT` in front where the table drops or inserts an inner one;
    // brackets where `NOT` alone is the line.
    wrong("CHECK a IS NOT INITIAL.", g(Neg::Prefix, "CONTINUE"));
    wrong("CHECK a IS INITIAL.", g(Neg::Prefix, "CONTINUE"));
    wrong("CHECK a NOT IN r.", g(Neg::Prefix, "CONTINUE"));
    wrong("CHECK NOT a IS INITIAL.", g(Neg::Wrap, "CONTINUE"));
    wrong("CHECK lo_x->is_valid( ls_item ).", g(Neg::Wrap, "CONTINUE"));
    // ABAP Cleaner's `byte`: `BYTE-CO` swapped with `BYTE-CN`.
    wrong("CHECK a BYTE-CO b.", g(Neg::Swap(1, "BYTE-CN"), "CONTINUE"));
    // `CHECK` kept, `if` in lower case, an unglued period.
    let src = in_loop("CHECK a = 1.");
    let unglued = vec![
        new("CONTINUE", false),
        Item::period(false),
        new("ENDIF", false),
        Item::period(true),
    ];
    for (first, then) in [
        (None, added("CONTINUE")),
        (Some(new("if", false)), added("CONTINUE")),
        (Some(new("IF", false)), unglued),
    ] {
        // `CHECK` kept leaves the added `ENDIF` without its `IF`: the
        // structural pass over the output rejects it first.
        let invariant = if first.is_none() { "F.2" } else { "F.3" };
        let r = run(R27, &src, move |s: &Step| {
            let st = statement(s, "CHECK", 0);
            let first = first
                .clone()
                .unwrap_or_else(|| Item::keep(s, s.statements[st].start));
            vec![guard_edit(
                s,
                R27,
                st,
                first,
                Neg::Swap(1, "<>"),
                then.clone(),
            )]
        });
        rejected_by(&r, R27, invariant);
    }
    // No `ENDIF`: the structural pass over the output rejects it first.
    rejected_by(
        &run(R27, &src, |s: &Step| {
            let st = statement(s, "CHECK", 0);
            let then = added("CONTINUE")[..2].to_vec();
            vec![guard_edit(
                s,
                R27,
                st,
                new("IF", false),
                Neg::Swap(1, "<>"),
                then,
            )]
        }),
        R27,
        "F.2",
    );
    // Anchored at the period.
    rejected(
        &run(R27, &src, |s: &Step| {
            let mut e = guard(R27, 0, Neg::Swap(1, "<>"), "CONTINUE")(s);
            e[0].anchor = common::ix(e[0].range.end - 1);
            e
        }),
        R27,
    );
    // Only the operator replaced, without the added statements.
    rejected(
        &run(R27, &src, |s: &Step| {
            let k = find(s, "=", 0);
            vec![edit(R27, k, k..k + 1, vec![new("<>", false)])]
        }),
        R27,
    );
}

// ---- ABAP-FIX-028 -------------------------------------------------------------

const R28: &str = "ABAP-FIX-028";

fn ok28(src: &str, nth: usize, neg: Neg, expected: &str) {
    accepted(&run(R28, src, guard(R28, nth, neg, "RETURN")), expected);
}

fn no28(src: &str, nth: usize, neg: Neg, why: &str) {
    rejected_for(&run(R28, src, guard(R28, nth, neg, "RETURN")), R28, why);
}

fn in_method(body: &str) -> String {
    format!("METHOD m.\n{body}ENDMETHOD.\n")
}

#[test]
fn fix_028_examples_pass() {
    let before =
        "  DATA lv_x TYPE i.\n  CHECK iv_a IS NOT INITIAL.\n  lv_x = 1.\n  CHECK lv_x EQ iv_b.\n";
    let after = "  DATA lv_x TYPE i.\n  CHECK iv_a IS NOT INITIAL.\n  lv_x = 1.\n  IF lv_x <> iv_b. RETURN. ENDIF.\n";
    ok28(&in_method(before), 1, Neg::Swap(1, "<>"), &in_method(after));
    ok28(
        &in_method("  CLEAR et_messages.\n  CHECK it_booking IS NOT INITIAL.\n"),
        0,
        Neg::Drop(2),
        &in_method("  CLEAR et_messages.\n  IF it_booking IS INITIAL. RETURN. ENDIF.\n"),
    );
}

#[test]
fn fix_028_accepts_every_procedure_and_any_statement_in_front() {
    let body = |front: &str, c: &str| format!("  {front}\n  {c}\n");
    let check = "CHECK a = 1.";
    let after = "IF a <> 1. RETURN. ENDIF.";
    for (open, close) in [
        ("METHOD m.", "ENDMETHOD."),
        ("FORM f.", "ENDFORM."),
        ("FUNCTION z_f.", "ENDFUNCTION."),
    ] {
        let src = |c: &str| format!("{open}\n{}{close}\n", body("x = 1.", c));
        ok28(&src(check), 0, Neg::Swap(1, "<>"), &src(after));
    }
    // P the `ENDIF` or `ENDLOOP` of a block in front, a `CLEAR`, a call;
    // checks and checkpoints in front of S passed over.
    for front in [
        "IF b = 1.\n    x = 1.\n  ENDIF.",
        "LOOP AT t INTO l.\n  ENDLOOP.",
        "CLEAR x.",
        "DATA lv_x TYPE i.\n  x = 1.\n  CHECK b = 2.\n  ASSERT c = 3.\n  BREAK-POINT.\n  LOG-POINT ID z.",
        "DATA(lv_y) = 1.",
    ] {
        let src = |c: &str| in_method(&body(front, c));
        let nth = front.matches("CHECK").count();
        ok28(&src(check), nth, Neg::Swap(1, "<>"), &src(after));
    }
    // In a `TRY` (not in its `CLEANUP`), in an `IF`.
    for (head, tail) in [
        ("  x = 1.\n  TRY.\n", "    CATCH cx_root.\n  ENDTRY.\n"),
        ("  IF b = 2.\n", "  ENDIF.\n"),
    ] {
        let src = |c: &str| in_method(&format!("{head}    {c}\n{tail}"));
        ok28(&src(check), 0, Neg::Swap(1, "<>"), &src(after));
    }
}

#[test]
fn fix_028_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten": at the start of a procedure, in
    // an event block.
    no28(
        &in_method("  DATA lt_ids TYPE tt_id.\n  CHECK it_items IS NOT INITIAL.\n"),
        0,
        Neg::Drop(2),
        "Pattern 4",
    );
    no28(
        "START-OF-SELECTION.\n  lv_x = 1.\n  CHECK lv_x = 1.\n",
        0,
        Neg::Swap(1, "<>"),
        "Pattern 2",
    );
    // At the start: first in the procedure, behind each declaration word,
    // behind declarations and checks and checkpoints only.
    no28(
        &in_method("  CHECK a = 1.\n"),
        0,
        Neg::Swap(1, "<>"),
        "Pattern 4",
    );
    for front in [
        "TYPES ty TYPE i.",
        "CONSTANTS c TYPE i VALUE 1.",
        "STATICS s TYPE i.",
        "FIELD-SYMBOLS <f> TYPE any.",
        "INCLUDE zinc.",
        "DATA: a TYPE i,\n        b TYPE i.",
        "DATA x TYPE i.\n  CHECK b = 2.\n  ASSERT c = 3.\n  BREAK-POINT.\n  LOG-POINT ID z.",
        "CHECK b = 2.",
    ] {
        let nth = front.matches("CHECK").count();
        no28(
            &in_method(&format!("  {front}\n  CHECK a = 1.\n")),
            nth,
            Neg::Swap(1, "<>"),
            "Pattern 4",
        );
    }
    // In a loop inside a procedure (ABAP-FIX-027's), any loop kind.
    for (open, close) in [
        ("LOOP AT t INTO l.", "ENDLOOP."),
        ("DO.", "ENDDO."),
        ("WHILE i < 3.", "ENDWHILE."),
        ("SELECT * FROM sflight INTO ls_f.", "ENDSELECT."),
    ] {
        no28(
            &in_method(&format!(
                "  x = 1.\n  {open}\n    CHECK a = 1.\n  {close}\n"
            )),
            0,
            Neg::Swap(1, "<>"),
            "Pattern 2",
        );
    }
    // Outside procedures: a dialog module, no block at all.
    for src in [
        "MODULE m OUTPUT.\n  x = 1.\n  CHECK a = 1.\nENDMODULE.\n",
        "x = 1.\nCHECK a = 1.\n",
    ] {
        no28(src, 0, Neg::Swap(1, "<>"), "Pattern 2");
    }
    // In a `CLEANUP` block.
    no28(
        &in_method(
            "  TRY.\n      x = 1.\n    CLEANUP.\n      y = 1.\n      CHECK a = 1.\n  ENDTRY.\n",
        ),
        0,
        Neg::Swap(1, "<>"),
        "Pattern 3",
    );
    // A `DEFINE` anywhere in the file.
    for src in [
        "DEFINE start_loop.\n  DO.\nEND-OF-DEFINITION.\nMETHOD m.\n  x = 1.\n  CHECK a = 1.\nENDMETHOD.\n",
        "METHOD m.\n  x = 1.\n  CHECK a = 1.\nENDMETHOD.\nDEFINE m2.\n  x = 1.\nEND-OF-DEFINITION.\n",
    ] {
        no28(src, 0, Neg::Swap(1, "<>"), "Pattern 5");
    }
    // As ABAP-FIX-027: a selection table, a comment inside, a chain, a
    // pragma.
    let body = |c: &str| in_method(&format!("  x = 1.\n  {c}\n"));
    no28(&body("CHECK sel."), 0, Neg::Prefix, "Pattern 6");
    no28(
        &body("CHECK a = 1 \" one\n    AND b = 2."),
        0,
        Neg::Wrap,
        "Pattern 6",
    );
    no28(&body("CHECK: a = 1, b = 2."), 0, Neg::Wrap, "Pattern 1");
    no28(&body("CHECK a = 1 ##NEEDED."), 0, Neg::Wrap, "Pattern 1");
}

#[test]
fn fix_028_rejects_wrong_reports() {
    let src = in_method("  x = 1.\n  CHECK a IS BOUND.\n");
    // `CONTINUE` where `RETURN` belongs; the wrong negation.
    rejected(
        &run(R28, &src, guard(R28, 0, Neg::NotAt(2), "CONTINUE")),
        R28,
    );
    rejected(&run(R28, &src, guard(R28, 0, Neg::Same, "RETURN")), R28);
    rejected(&run(R28, &src, guard(R28, 0, Neg::Wrap, "RETURN")), R28);
    accepted(
        &run(R28, &src, guard(R28, 0, Neg::NotAt(2), "RETURN")),
        &in_method("  x = 1.\n  IF a IS NOT BOUND. RETURN. ENDIF.\n"),
    );
    // A `CHECK` in a loop reported by ABAP-FIX-027's check is not 028's,
    // and the reverse.
    let looped = in_method("  x = 1.\n  DO.\n    CHECK a = 1.\n  ENDDO.\n");
    rejected(
        &run(R28, &looped, guard(R28, 0, Neg::Swap(1, "<>"), "RETURN")),
        R28,
    );
    passes(&run(
        R27,
        &looped,
        guard(R27, 0, Neg::Swap(1, "<>"), "CONTINUE"),
    ));
    rejected(
        &run(R27, &src, guard(R27, 0, Neg::NotAt(2), "CONTINUE")),
        R27,
    );
}

// ---- ABAP-FIX-029 -------------------------------------------------------------

const R29: &str = "ABAP-FIX-029";

/// The `nth` `EXIT` replaced by `with`.
fn exit(nth: usize, with: &'static str, glued: bool) -> impl Fn(&Step) -> Vec<Edit> {
    move |s| {
        let x = s.statements[statement(s, "EXIT", nth)].start;
        vec![edit(R29, x, x..x + 1, vec![new(with, glued)])]
    }
}

#[test]
fn fix_029_examples_pass() {
    let src = "FORM f.\n  DO 3 TIMES.\n    EXIT.\n  ENDDO.\n  EXIT.\nENDFORM.\n";
    accepted(
        &run(R29, src, exit(1, "RETURN", false)),
        "FORM f.\n  DO 3 TIMES.\n    EXIT.\n  ENDDO.\n  RETURN.\nENDFORM.\n",
    );
    rejected_for(&run(R29, src, exit(0, "RETURN", false)), R29, "Pattern 2");
    rejected_for(
        &run(
            R29,
            "START-OF-SELECTION.\n  EXIT.\n",
            exit(0, "RETURN", false),
        ),
        R29,
        "Pattern 2",
    );
}

#[test]
fn fix_029_accepts_every_procedure_and_keeps_comments() {
    for (open, close) in [
        ("METHOD m.", "ENDMETHOD."),
        ("FUNCTION z_f.", "ENDFUNCTION."),
        ("FORM f.", "ENDFORM."),
    ] {
        let src = |w: &str| format!("{open}\n  IF a = 1.\n    {w}.\n  ENDIF.\n{close}\n");
        accepted(
            &run(R29, &src("EXIT"), exit(0, "RETURN", false)),
            &src("RETURN"),
        );
    }
    // After a loop, in a `TRY`, comments in front and behind.
    for (body, after) in [
        ("  DO.\n  ENDDO.\n  EXIT.\n", "  DO.\n  ENDDO.\n  RETURN.\n"),
        (
            "  TRY.\n      EXIT.\n    CATCH cx_root.\n  ENDTRY.\n",
            "  TRY.\n      RETURN.\n    CATCH cx_root.\n  ENDTRY.\n",
        ),
        (
            "  \" done\n  exit. \" now\n",
            "  \" done\n  RETURN. \" now\n",
        ),
    ] {
        accepted(
            &run(R29, &in_method(body), exit(0, "RETURN", false)),
            &in_method(after),
        );
    }
}

#[test]
fn fix_029_rejects_what_the_specification_does_not_rewrite() {
    let no = |src: &str, why: &str| {
        rejected_for(&run(R29, src, exit(0, "RETURN", false)), R29, why);
    };
    // More than `EXIT.`: `FROM STEP-LOOP`, `FROM SQL`, a pragma.
    no(&in_method("  EXIT FROM STEP-LOOP.\n"), "Pattern 1");
    no(&in_method("  EXIT FROM SQL.\n"), "Pattern 1");
    no(&in_method("  EXIT ##NEEDED.\n"), "Pattern 1");
    // In loops of a procedure, any kind; outside procedures.
    for (open, close) in [
        ("LOOP AT t INTO l.", "ENDLOOP."),
        ("WHILE i < 3.", "ENDWHILE."),
        ("SELECT * FROM sflight INTO ls_f.", "ENDSELECT."),
        ("LOOP AT t INTO l.\n    IF a = 1.", "ENDIF.\n  ENDLOOP."),
    ] {
        no(
            &in_method(&format!("  {open}\n    EXIT.\n  {close}\n")),
            "Pattern 2",
        );
    }
    no("MODULE m INPUT.\n  EXIT.\nENDMODULE.\n", "Pattern 2");
    no("LOAD-OF-PROGRAM.\n  EXIT.\n", "Pattern 2");
    // `CLEANUP`, `DEFINE`.
    no(
        &in_method("  TRY.\n      x = 1.\n    CLEANUP.\n      EXIT.\n  ENDTRY.\n"),
        "Pattern 3",
    );
    no(
        &format!(
            "DEFINE end_loop.\n  ENDDO.\nEND-OF-DEFINITION.\n{}",
            in_method("  EXIT.\n")
        ),
        "Pattern 4",
    );
}

#[test]
fn fix_029_rejects_wrong_reports() {
    let src = in_method("  EXIT.\n");
    for (with, glued) in [("return", false), ("CONTINUE", false), ("RETURN", true)] {
        rejected(&run(R29, &src, exit(0, with, glued)), R29);
    }
    // The whole statement, its period included.
    rejected_by(
        &run(R29, &src, |s: &Step| {
            let r = s.statements[statement(s, "EXIT", 0)].clone();
            vec![edit(R29, r.start, r, vec![new("RETURN", false)])]
        }),
        R29,
        "F.",
    );
}

// ---- ABAP-FIX-030 -------------------------------------------------------------

const R30: &str = "ABAP-FIX-030";

/// A loop `open … close` with `front` statements, then `IF cond.` with
/// `body` statements and `ENDIF.`.
fn loop_src(open: &str, close: &str, front: usize, cond: &str, body: usize) -> String {
    format!(
        "{open}\n{}  IF {cond}.\n{}  ENDIF.\n{close}\n",
        stmts(front, "  "),
        stmts(body, "    ")
    )
}

/// As [`loop_src`], after the rewrite: `IF neg. word. ENDIF.`.
fn loop_after(open: &str, close: &str, front: usize, neg: &str, word: &str, body: usize) -> String {
    format!(
        "{open}\n{}  IF {neg}. {word}. ENDIF.\n{}{close}\n",
        stmts(front, "  "),
        stmts(body, "    ")
    )
}

const LOOP: (&str, &str) = ("LOOP AT lt_items INTO ls_item.", "ENDLOOP.");

#[test]
fn fix_030_examples_pass() {
    let src = "LOOP AT lt_items INTO ls_item.\n  lv_count = lv_count + 1.\n  IF ls_item-active = abap_true.\n    a = 1.\n    b = 2.\n    c = 3.\n    d = 4.\n    e = 5.\n    f = 6.\n    g = 7.\n    h = 8.\n  ENDIF.\nENDLOOP.\n";
    accepted(
        &run(
            R30,
            src,
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        "LOOP AT lt_items INTO ls_item.\n  lv_count = lv_count + 1.\n  IF ls_item-active <> abap_true. CONTINUE. ENDIF.\n    a = 1.\n    b = 2.\n    c = 3.\n    d = 4.\n    e = 5.\n    f = 6.\n    g = 7.\n    h = 8.\nENDLOOP.\n",
    );
    // The specification's "Not rewritten": one statement; exceptional
    // logic.
    rejected_for(
        &run(
            R30,
            &loop_src(LOOP.0, LOOP.1, 0, "ls_item-active = abap_true", 1),
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R30,
        "Pattern 2",
    );
    let raise = format!(
        "{}\n  IF ls_item-active = abap_true.\n{}    RAISE EXCEPTION NEW cx_failed( ).\n  ENDIF.\n{}\n",
        LOOP.0,
        stmts(8, "    "),
        LOOP.1
    );
    rejected_for(
        &run(
            R30,
            &raise,
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R30,
        "Pattern 3",
    );
}

#[test]
fn fix_030_counts_statements_against_the_threshold() {
    let one = |front: usize, body: usize| {
        run(
            R30,
            &loop_src(LOOP.0, LOOP.1, front, "a = 1", body),
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        )
    };
    // B = 8 and A = 2 + 8 + front: at least A / 2 up to front = 6.
    accepted(
        &one(6, 8),
        &loop_after(LOOP.0, LOOP.1, 6, "a <> 1", "CONTINUE", 8),
    );
    rejected_for(&one(7, 8), R30, "Pattern 2");
    // B = 7 is below 8 even when it is all of the loop.
    rejected_for(&one(0, 7), R30, "Pattern 2");
    accepted(
        &one(0, 8),
        &loop_after(LOOP.0, LOOP.1, 0, "a <> 1", "CONTINUE", 8),
    );
    // Nested statements count in B; a chain is one statement.
    let nested = format!(
        "{}\n  IF a = 1.\n{}    DO.\n{}    ENDDO.\n  ENDIF.\n{}\n",
        LOOP.0,
        stmts(3, "    "),
        stmts(3, "      "),
        LOOP.1
    );
    passes(&run(
        R30,
        &nested,
        reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
    ));
    let chained = format!(
        "{}\n  IF a = 1.\n{}    CLEAR: x, y.\n  ENDIF.\n{}\n",
        LOOP.0,
        stmts(6, "    "),
        LOOP.1
    );
    rejected_for(
        &run(
            R30,
            &chained,
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R30,
        "Pattern 2",
    );
}

#[test]
fn fix_030_accepts_do_while_and_nested_end_chains() {
    for (open, close) in [
        ("DO 3 TIMES.", "ENDDO."),
        ("WHILE i < 3.", "ENDWHILE."),
        ("LOOP AT SCREEN.", "ENDLOOP."),
    ] {
        accepted(
            &run(
                R30,
                &loop_src(open, close, 1, "a IS INITIAL", 8),
                reclose(R30, &[(0, Neg::NotAt(2))], "CONTINUE"),
            ),
            &loop_after(open, close, 1, "a IS NOT INITIAL", "CONTINUE", 8),
        );
    }
    // The innermost loop: an `IF` at the end of a `DO` that is not at the
    // end of its `LOOP`.
    let inner = format!(
        "LOOP AT t INTO l.\n  DO.\n  IF a = 1.\n{}  ENDIF.\n  ENDDO.\n  y = 1.\nENDLOOP.\n",
        stmts(8, "    ")
    );
    passes(&run(
        R30,
        &inner,
        reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
    ));
    // An end chain of two blocks, both taken; exceptional logic in a block
    // nested in the block is not its own.
    let chain = format!(
        "DO.\n  IF a = 1.\n{}    IF b = 2.\n{}      IF c = 3.\n        RETURN.\n      ENDIF.\n    ENDIF.\n  ENDIF.\nENDDO.\n",
        stmts(1, "    "),
        stmts(7, "      ")
    );
    let both = reclose(
        R30,
        &[(0, Neg::Swap(1, "<>")), (1, Neg::Swap(1, "<>"))],
        "CONTINUE",
    );
    accepted(
        &run(R30, &chain, both),
        &format!(
            "DO.\n  IF a <> 1. CONTINUE. ENDIF.\n{}    IF b <> 2. CONTINUE. ENDIF.\n{}      IF c = 3.\n        RETURN.\n      ENDIF.\nENDDO.\n",
            stmts(1, "    "),
            stmts(7, "      ")
        ),
    );
    // The outer block alone when the inner one does not qualify.
    let small = format!(
        "DO.\n  IF a = 1.\n{}    IF b = 2.\n      x = 1.\n    ENDIF.\n  ENDIF.\nENDDO.\n",
        stmts(7, "    ")
    );
    passes(&run(
        R30,
        &small,
        reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
    ));
    // A comment line in front of `ENDIF` and in front of `IF`, an
    // end-of-line comment behind `IF … .`.
    let commented = format!(
        "DO.\n  \" guard\n  IF a = 1. \" why\n{}    \" last\n  ENDIF.\nENDDO.\n",
        stmts(8, "    ")
    );
    passes(&run(
        R30,
        &commented,
        reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
    ));
}

#[test]
fn fix_030_rejects_what_the_specification_does_not_rewrite() {
    let no = |src: &str, neg: Neg, why: &str| {
        rejected_for(
            &run(R30, src, reclose(R30, &[(0, neg)], "CONTINUE")),
            R30,
            why,
        );
    };
    let swap = Neg::Swap(1, "<>");
    // `SELECT`, `WITH` and `PROVIDE` loops, also inside a `LOOP`.
    for (open, close) in [
        ("SELECT * FROM sflight INTO ls_f.", "ENDSELECT."),
        (
            "WITH +a AS ( SELECT carrid FROM scarr ) SELECT * FROM +a INTO @DATA(ls_a).",
            "ENDWITH.",
        ),
        (
            "PROVIDE FIELDS * FROM it1 INTO wa1 VALID f1 BOUNDS b1 AND e1 BETWEEN lo AND hi.",
            "ENDPROVIDE.",
        ),
        (
            "LOOP AT t INTO l.\n  SELECT * FROM sflight INTO ls_f.",
            "  ENDSELECT.\nENDLOOP.",
        ),
    ] {
        no(&loop_src(open, close, 0, "a = 1", 8), swap, "Pattern");
    }
    // Not at the end of the loop; at the end of a procedure, a `TRY`, an
    // `IF` with more behind it.
    for src in [
        format!(
            "{}\n  IF a = 1.\n{}  ENDIF.\n  x = 1.\n{}\n",
            LOOP.0,
            stmts(8, "    "),
            LOOP.1
        ),
        format!(
            "METHOD m.\n  IF a = 1.\n{}  ENDIF.\nENDMETHOD.\n",
            stmts(8, "    ")
        ),
        format!(
            "DO.\n  TRY.\n  IF a = 1.\n{}  ENDIF.\n  ENDTRY.\nENDDO.\n",
            stmts(8, "    ")
        ),
    ] {
        no(&src, swap, "end chain");
    }
    let behind = format!(
        "DO.\n  IF b = 1.\n  IF a = 1.\n{}  ENDIF.\n  x = 1.\n  ENDIF.\nENDDO.\n",
        stmts(8, "    ")
    );
    rejected_for(
        &run(R30, &behind, reclose(R30, &[(1, swap)], "CONTINUE")),
        R30,
        "end chain",
    );
    // A pragma in `IF`; a condition of one data object; a comment inside
    // `IF`.
    no(
        &loop_src(LOOP.0, LOOP.1, 0, "a = 1 ##NEEDED", 8),
        Neg::Wrap,
        "Pattern 1",
    );
    no(
        &loop_src(LOOP.0, LOOP.1, 0, "sel", 8),
        Neg::Prefix,
        "Pattern 4",
    );
    no(
        &loop_src(LOOP.0, LOOP.1, 0, "a = 1 \" one\n    AND b = 2", 8),
        Neg::Wrap,
        "Pattern 5",
    );
    // Exceptional logic directly in the block: `MESSAGE`, `RETURN`,
    // `EXIT`.
    for w in ["MESSAGE e001(zz).", "RETURN.", "EXIT."] {
        let src = format!(
            "{}\n  IF a = 1.\n{}    {w}\n  ENDIF.\n{}\n",
            LOOP.0,
            stmts(8, "    "),
            LOOP.1
        );
        no(&src, swap, "Pattern 3");
    }
    // `ELSE` or `ELSEIF`: the generic check rejects the unit first (F.6);
    // the check's unit test asks the check directly.
    for w in ["ELSE.", "ELSEIF b = 1."] {
        let src = format!(
            "{}\n  IF a = 1.\n{}  {w}\n    x = 1.\n  ENDIF.\n{}\n",
            LOOP.0,
            stmts(8, "    "),
            LOOP.1
        );
        rejected_by(
            &run(R30, &src, reclose(R30, &[(0, swap)], "CONTINUE")),
            R30,
            "F.6",
        );
    }
}

#[test]
fn fix_030_rejects_wrong_reports() {
    let src = loop_src(LOOP.0, LOOP.1, 1, "a = abap_true", 8);
    let wrong = |plan: Plan| rejected(&run(R30, &src, plan), R30);
    // `RETURN` where `CONTINUE` belongs; the wrong negations.
    wrong(Box::new(reclose(R30, &[(0, Neg::Swap(1, "<>"))], "RETURN")));
    wrong(Box::new(reclose(R30, &[(0, Neg::Same)], "CONTINUE")));
    wrong(Box::new(reclose(
        R30,
        &[(0, Neg::Swap(2, "abap_false"))],
        "CONTINUE",
    )));
    wrong(Box::new(reclose(R30, &[(0, Neg::Prefix)], "CONTINUE")));
    // A new `IF` in the place of the kept one.
    wrong(Box::new(|s: &Step| {
        let mut e = reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE")(s);
        e[0].with[0] = new("IF", false);
        e
    }));
    // The removed `ENDIF` anchored at its period.
    wrong(Box::new(|s: &Step| {
        let mut e = reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE")(s);
        e[1].anchor = common::ix(e[1].range.end - 1);
        e
    }));
    // The inner block of a chain taken without the outer one.
    let chain = format!(
        "DO.\n  IF a = 1.\n{}    IF b = 2.\n{}    ENDIF.\n  ENDIF.\nENDDO.\n",
        stmts(1, "    "),
        stmts(8, "      ")
    );
    rejected_for(
        &run(
            R30,
            &chain,
            reclose(R30, &[(1, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R30,
        "End chain",
    );
    // An `IF` statement without a block edit: `IF N(c).` alone.
    let r = run(R30, &src, |s: &Step| {
        let f = statement(s, "IF", 0);
        let r = s.statements[f].clone();
        let k = find(s, "=", 1);
        let _ = r;
        vec![edit(R30, k, k..k + 1, vec![new("<>", false)])]
    });
    rejected(&r, R30);
}

// ---- ABAP-FIX-031 -------------------------------------------------------------

const R31: &str = "ABAP-FIX-031";

#[test]
fn fix_031_examples_pass() {
    let src = "METHOD m.\n  lv_count = lv_count + 1.\n  IF iv_a < 5.\n    a = 1.\n    b = 2.\n    c = 3.\n    d = 4.\n    e = 5.\n    f = 6.\n    g = 7.\n    h = 8.\n  ENDIF.\nENDMETHOD.\n";
    accepted(
        &run(R31, src, reclose(R31, &[(0, Neg::Swap(1, ">="))], "RETURN")),
        "METHOD m.\n  lv_count = lv_count + 1.\n  IF iv_a >= 5. RETURN. ENDIF.\n    a = 1.\n    b = 2.\n    c = 3.\n    d = 4.\n    e = 5.\n    f = 6.\n    g = 7.\n    h = 8.\nENDMETHOD.\n",
    );
    // The specification's "Not rewritten": an `ELSE` (F.6 first).
    let src = format!(
        "METHOD m.\n  IF iv_a < 5.\n{}  ELSE.\n    lv_x = 1.\n  ENDIF.\nENDMETHOD.\n",
        stmts(8, "    ")
    );
    rejected_by(
        &run(
            R31,
            &src,
            reclose(R31, &[(0, Neg::Swap(1, ">="))], "RETURN"),
        ),
        R31,
        "F.6",
    );
}

#[test]
fn fix_031_accepts_every_procedure() {
    for (open, close) in [
        ("METHOD m.", "ENDMETHOD."),
        ("FORM f.", "ENDFORM."),
        ("FUNCTION z_f.", "ENDFUNCTION."),
    ] {
        accepted(
            &run(
                R31,
                &loop_src(open, close, 2, "a IN r", 8),
                reclose(R31, &[(0, Neg::NotAt(1))], "RETURN"),
            ),
            &loop_after(open, close, 2, "a NOT IN r", "RETURN", 8),
        );
    }
    // Statements of ABAP-FIX-028 and 030 count in A and B like any other.
    let src = format!(
        "METHOD m.\n  IF a = 1.\n{}    IF b = 2. RETURN. ENDIF.\n  ENDIF.\nENDMETHOD.\n",
        stmts(4, "    ")
    );
    rejected_for(
        &run(
            R31,
            &src,
            reclose(R31, &[(0, Neg::Swap(1, "<>"))], "RETURN"),
        ),
        R31,
        "Pattern 2",
    );
    let src = format!(
        "METHOD m.\n  IF a = 1.\n{}    IF b = 2. RETURN. ENDIF.\n  ENDIF.\nENDMETHOD.\n",
        stmts(5, "    ")
    );
    passes(&run(
        R31,
        &src,
        reclose(R31, &[(0, Neg::Swap(1, "<>"))], "RETURN"),
    ));
}

#[test]
fn fix_031_rejects_what_the_specification_does_not_rewrite() {
    let no = |src: &str, why: &str| {
        rejected_for(
            &run(R31, src, reclose(R31, &[(0, Neg::Swap(1, "<>"))], "RETURN")),
            R31,
            why,
        );
    };
    let body = stmts(8, "    ");
    // Not procedures: a dialog module, an event block, a loop at the end
    // of a method, a class.
    no(
        &format!("MODULE m OUTPUT.\n  IF a = 1.\n{body}  ENDIF.\nENDMODULE.\n"),
        "end chain",
    );
    no(
        &format!("START-OF-SELECTION.\n  IF a = 1.\n{body}  ENDIF.\nEND-OF-SELECTION.\n  x = 1.\n"),
        "end chain",
    );
    no(
        &format!(
            "METHOD m.\n  LOOP AT t INTO l.\n  IF a = 1.\n{body}  ENDIF.\n  ENDLOOP.\nENDMETHOD.\n"
        ),
        "end chain",
    );
    // Small, exceptional, a statement behind it.
    no(
        &loop_src("METHOD m.", "ENDMETHOD.", 9, "a = 1", 8),
        "Pattern 2",
    );
    no(
        &format!("FORM f.\n  IF a = 1.\n{body}    MESSAGE e001(zz).\n  ENDIF.\nENDFORM.\n"),
        "Pattern 3",
    );
    no(
        &format!("FORM f.\n  IF a = 1.\n{body}  ENDIF.\n  x = 1.\nENDFORM.\n"),
        "end chain",
    );
}

#[test]
fn fix_031_rejects_wrong_reports() {
    let src = loop_src("METHOD m.", "ENDMETHOD.", 0, "a = 1", 8);
    // `CONTINUE` where `RETURN` belongs, a wrong negation, only the opener.
    rejected(
        &run(
            R31,
            &src,
            reclose(R31, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R31,
    );
    rejected(
        &run(
            R31,
            &src,
            reclose(R31, &[(0, Neg::Swap(1, "NE"))], "RETURN"),
        ),
        R31,
    );
    rejected_by(
        &run(R31, &src, |s: &Step| {
            reclose(R31, &[(0, Neg::Swap(1, "<>"))], "RETURN")(s)[..1].to_vec()
        }),
        R31,
        "F.6",
    );
    // A procedure's block reported under ABAP-FIX-030, and a loop's under
    // 031.
    rejected(
        &run(
            R30,
            &src,
            reclose(R30, &[(0, Neg::Swap(1, "<>"))], "CONTINUE"),
        ),
        R30,
    );
    rejected(
        &run(
            R31,
            &loop_src(LOOP.0, LOOP.1, 0, "a = 1", 8),
            reclose(R31, &[(0, Neg::Swap(1, "<>"))], "RETURN"),
        ),
        R31,
    );
}
