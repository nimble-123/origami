//! The F.3 checks of ABAP-FIX-016, 017, 020 and 021 against
//! docs/REWRITES.md, through the real pipeline (see `checks.rs`): each must
//! accept every rewrite of the specification and reject every excluded
//! form, wrong report and wrong result (W005, statement unchanged).

mod common;

use common::{accepted, edit, find, ix, kept, new, rejected, rejected_by, rejected_for, run};
use origami_abap::kinds::{TEMPLATE_FULL, TEMPLATE_HEAD, TEMPLATE_MIDDLE, TEMPLATE_TAIL};
use origami_fix::{Edit, Item, Rewritten, Step};
use std::ops::Range;

/// The edit of `rule` that writes, in the place of `range` of `before`,
/// the tokens that stand there in `after` (the same source with the edit
/// made). A token of `after` is kept when the range has an unused token of
/// the same kind and text (the one after the token kept last, if it
/// matches, else the first); otherwise it is new. With `templates`, every
/// template part is new.
fn planned(
    rule: &'static str,
    before: &Step,
    after: &str,
    range: Range<usize>,
    templates: bool,
) -> Edit {
    let a = Step::new(after.to_string()).expect("the expected output lexes");
    let (nb, na) = (before.tokens().len(), a.tokens().len());
    let mut used = vec![false; nb];
    let mut last: Option<usize> = None;
    let mut with = Vec::new();
    for j in range.start..na - (nb - range.end) {
        let tok = &a.tokens()[j];
        let txt = a.token_text(ix(j));
        let part = matches!(
            tok.kind,
            TEMPLATE_FULL | TEMPLATE_HEAD | TEMPLATE_MIDDLE | TEMPLATE_TAIL
        );
        let same = |i: usize| {
            !used[i] && before.tokens()[i].kind == tok.kind && before.token_text(ix(i)) == txt
        };
        let i = last
            .map(|l| l + 1)
            .filter(|&i| range.contains(&i) && same(i))
            .or_else(|| range.clone().find(|&i| same(i)))
            .filter(|_| !(templates && part));
        match i {
            Some(i) => {
                used[i] = true;
                last = Some(i);
                with.push(kept(i, tok.glued));
            }
            None => {
                last = None;
                with.push(new(txt, tok.glued));
            }
        }
    }
    edit(rule, range.start, range, with)
}

/// A token by its text and occurrence (from 0).
type At = (&'static str, usize);

/// Runs `rule` on `before` with the edit that writes `after` in the place
/// of the tokens from `from` to `to`.
fn rewrite_as(
    rule: &'static str,
    before: &str,
    after: &str,
    from: At,
    to: At,
    templates: bool,
) -> Rewritten {
    let after = after.to_string();
    run(rule, before, move |s| {
        let range = find(s, from.0, from.1)..find(s, to.0, to.1) + 1;
        vec![planned(rule, s, &after, range, templates)]
    })
}

/// Runs `rule` with the edits `plan` makes on the input.
fn with_plan(
    rule: &'static str,
    before: &str,
    plan: impl Fn(&Step) -> Vec<Edit> + 'static,
) -> Rewritten {
    run(rule, before, plan)
}

// ---- ABAP-FIX-016 -------------------------------------------------------------

const R16: &str = "ABAP-FIX-016";

/// A class definition `statement` with its `ENDCLASS`.
fn class(statement: &str) -> String {
    format!("{statement}\nENDCLASS.\n")
}

fn ok16(before: &str, after: &str, from: At, to: At) {
    accepted(
        &rewrite_as(R16, &class(before), &class(after), from, to, false),
        &class(after),
    );
}

fn no16(before: &str, after: &str, from: At, to: At, why: &str) {
    rejected_for(&rewrite_as(R16, before, after, from, to, false), R16, why);
}

#[test]
fn fix_016_examples_pass() {
    ok16(
        "CLASS c DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL.",
        "CLASS c DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.",
        ("FOR", 0),
        ("FINAL", 0),
    );
    ok16(
        "CLASS ltcl_reader DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL.",
        "CLASS ltcl_reader DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.",
        ("FOR", 0),
        ("FINAL", 0),
    );
    ok16(
        "CLASS lcl_buffer DEFINITION CREATE PRIVATE FINAL.",
        "CLASS lcl_buffer DEFINITION FINAL CREATE PRIVATE.",
        ("CREATE", 0),
        ("FINAL", 0),
    );
    ok16(
        "CLASS zcl_reader DEFINITION PUBLIC FINAL INHERITING FROM zcl_base CREATE PUBLIC.",
        "CLASS zcl_reader DEFINITION PUBLIC INHERITING FROM zcl_base FINAL CREATE PUBLIC.",
        ("FINAL", 0),
        ("zcl_base", 0),
    );
    ok16(
        "CLASS c DEFINITION PUBLIC FINAL INHERITING FROM b CREATE PUBLIC.",
        "CLASS c DEFINITION PUBLIC INHERITING FROM b FINAL CREATE PUBLIC.",
        ("FINAL", 0),
        ("b", 0),
    );
    ok16(
        "CLASS lcl_util DEFINITION ABSTRACT INHERITING FROM lcl_base FRIENDS lcl_test.",
        "CLASS lcl_util DEFINITION INHERITING FROM lcl_base ABSTRACT FRIENDS lcl_test.",
        ("ABSTRACT", 0),
        ("lcl_base", 0),
    );
    ok16(
        "CLASS zcl_flights DEFINITION SHARED MEMORY ENABLED FINAL PUBLIC CREATE PRIVATE.",
        "CLASS zcl_flights DEFINITION PUBLIC FINAL CREATE PRIVATE SHARED MEMORY ENABLED.",
        ("SHARED", 0),
        ("PRIVATE", 0),
    );
    ok16(
        "\" buffer of the reader\nCLASS lcl_buffer DEFINITION FINAL INHERITING FROM lcl_base. \" local",
        "\" buffer of the reader\nCLASS lcl_buffer DEFINITION INHERITING FROM lcl_base FINAL. \" local",
        ("FINAL", 0),
        ("lcl_base", 0),
    );
}

#[test]
fn fix_016_accepts_the_other_forms_of_the_table() {
    // Lower case; a pragma in the tail; a comment outside the range (the
    // `comment` difference from ABAP Cleaner).
    ok16(
        "class lcl definition create private final.",
        "class lcl definition final create private.",
        ("create", 0),
        ("final", 0),
    );
    ok16(
        "CLASS lcl DEFINITION CREATE PRIVATE FINAL ##NEEDED.",
        "CLASS lcl DEFINITION FINAL CREATE PRIVATE ##NEEDED.",
        ("CREATE", 0),
        ("FINAL", 0),
    );
    ok16(
        "CLASS c DEFINITION \" c\n  FINAL INHERITING FROM x.",
        "CLASS c DEFINITION \" c\n  INHERITING FROM x FINAL.",
        ("FINAL", 0),
        ("x", 0),
    );
    // Every rank but 10, reversed but for `FRIENDS`; rank 10.
    ok16(
        "CLASS c DEFINITION DURATION LONG RISK LEVEL CRITICAL FOR TESTING SHARED MEMORY ENABLED CREATE PROTECTED FINAL ABSTRACT INHERITING FROM s PUBLIC GLOBAL FRIENDS f1 f2.",
        "CLASS c DEFINITION PUBLIC INHERITING FROM s ABSTRACT FINAL CREATE PROTECTED SHARED MEMORY ENABLED FOR TESTING RISK LEVEL CRITICAL DURATION LONG GLOBAL FRIENDS f1 f2.",
        ("DURATION", 0),
        ("PUBLIC", 0),
    );
    ok16(
        "CLASS c DEFINITION FOR BEHAVIOR OF b ABSTRACT FINAL PUBLIC.",
        "CLASS c DEFINITION PUBLIC ABSTRACT FINAL FOR BEHAVIOR OF b.",
        ("FOR", 0),
        ("PUBLIC", 0),
    );
    ok16(
        "CLASS c DEFINITION FOR EVENTS OF e PUBLIC FRIENDS f.",
        "CLASS c DEFINITION PUBLIC FOR EVENTS OF e FRIENDS f.",
        ("FOR", 0),
        ("PUBLIC", 0),
    );
    ok16(
        "CLASS c DEFINITION FINAL DURATION MEDIUM FOR TESTING RISK LEVEL DANGEROUS.",
        "CLASS c DEFINITION FINAL FOR TESTING RISK LEVEL DANGEROUS DURATION MEDIUM.",
        ("DURATION", 0),
        ("DANGEROUS", 0),
    );
}

#[test]
fn fix_016_rejects_what_the_specification_does_not_rewrite() {
    // The specification's "Not rewritten" (the comment inside the range is
    // rejected by the generic checks first; see the unit test of the
    // check).
    no16(
        &class("CLASS ltcl_a DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT."),
        &class("CLASS ltcl_a DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS."),
        ("RISK", 0),
        ("SHORT", 0),
        "Pattern 4",
    );
    no16(
        &class("CLASS lcl_c DEFINITION FINAL ##NEEDED INHERITING FROM lcl_x."),
        &class("CLASS lcl_c DEFINITION INHERITING FROM lcl_x FINAL ##NEEDED."),
        ("FINAL", 0),
        ("lcl_x", 0),
        "Pattern 3",
    );
    no16(
        "CLASS lcl_d DEFINITION DEFERRED.\n",
        "CLASS lcl_d DEFINITION DEFERRED.\n",
        ("DEFERRED", 0),
        ("DEFERRED", 0),
        "Pattern 3",
    );
    no16(
        "CLASS lcl_d DEFINITION LOAD.\n",
        "CLASS lcl_d DEFINITION LOAD.\n",
        ("LOAD", 0),
        ("LOAD", 0),
        "Pattern 3",
    );
    no16(
        "CLASS zcl_e DEFINITION LOCAL FRIENDS ltcl_e.\n",
        "CLASS zcl_e DEFINITION LOCAL FRIENDS ltcl_e.\n",
        ("LOCAL", 0),
        ("FRIENDS", 0),
        "Pattern 3",
    );
    // A comment that the edit could move: still condition 5; the generic
    // checks reject the specification's example first.
    no16(
        &class("CLASS c DEFINITION CREATE \" c\n  PRIVATE FINAL."),
        &class("CLASS c DEFINITION FINAL CREATE \" c\n  PRIVATE."),
        ("CREATE", 0),
        ("FINAL", 0),
        "Pattern 5",
    );
    rejected_by(
        &rewrite_as(
            R16,
            &class("CLASS ltcl_b DEFINITION FOR TESTING \" test double\n  FINAL."),
            &class("CLASS ltcl_b DEFINITION FINAL FOR TESTING \" test double\n  ."),
            ("FOR", 0),
            ("FINAL", 0),
            false,
        ),
        R16,
        "F.2",
    );
    // An addition not in the table, one written twice, two forms of one
    // rank, an incomplete addition, a glued word.
    for (before, after, from, to) in [
        (
            "CLASS c DEFINITION FINAL UNKNOWN PUBLIC.",
            "CLASS c DEFINITION PUBLIC UNKNOWN FINAL.",
            ("FINAL", 0),
            ("PUBLIC", 0),
        ),
        (
            "CLASS c DEFINITION FINAL PUBLIC FINAL.",
            "CLASS c DEFINITION PUBLIC FINAL FINAL.",
            ("FINAL", 0),
            ("PUBLIC", 0),
        ),
        (
            "CLASS c DEFINITION CREATE PRIVATE FINAL CREATE PUBLIC.",
            "CLASS c DEFINITION FINAL CREATE PRIVATE CREATE PUBLIC.",
            ("CREATE", 0),
            ("FINAL", 0),
        ),
        (
            "CLASS c DEFINITION FOR EVENTS OF e FINAL FOR BEHAVIOR OF b.",
            "CLASS c DEFINITION FINAL FOR EVENTS OF e FOR BEHAVIOR OF b.",
            ("FOR", 0),
            ("FINAL", 0),
        ),
        (
            "CLASS c DEFINITION FINAL PUBLIC INHERITING FROM.",
            "CLASS c DEFINITION PUBLIC FINAL INHERITING FROM.",
            ("FINAL", 0),
            ("PUBLIC", 0),
        ),
        (
            "CLASS c DEFINITION FINAL RISK LEVEL.",
            "CLASS c DEFINITION RISK LEVEL FINAL.",
            ("FINAL", 0),
            ("LEVEL", 0),
        ),
        (
            "CLASS c DEFINITION FINAL PUBLIC FRIENDS.",
            "CLASS c DEFINITION PUBLIC FINAL FRIENDS.",
            ("FINAL", 0),
            ("PUBLIC", 0),
        ),
        (
            "CLASS c DEFINITION FINAL INHERITING FROM zcl=>x.",
            "CLASS c DEFINITION INHERITING FROM zcl=>x FINAL.",
            ("FINAL", 0),
            ("x", 0),
        ),
    ] {
        no16(&class(before), &class(after), from, to, "Pattern 3");
    }
    // `FRIENDS` in front of another addition: the friends list runs to the
    // tail, so `FINAL` is a friend's name and the additions are in order.
    no16(
        &class("CLASS c DEFINITION PUBLIC FRIENDS f FINAL."),
        &class("CLASS c DEFINITION FINAL FRIENDS f PUBLIC."),
        ("PUBLIC", 0),
        ("FINAL", 0),
        "Pattern 4",
    );
    // Not `CLASS name DEFINITION` in keyword position.
    no16(
        &class("##P CLASS c DEFINITION CREATE PRIVATE FINAL."),
        &class("##P CLASS c DEFINITION FINAL CREATE PRIVATE."),
        ("CREATE", 0),
        ("FINAL", 0),
        "Pattern 1",
    );
    no16(
        "INTERFACE c PUBLIC FINAL.\nENDINTERFACE.\n",
        "INTERFACE c FINAL PUBLIC.\nENDINTERFACE.\n",
        ("PUBLIC", 0),
        ("FINAL", 0),
        "Pattern 1",
    );
    // A chain: condition 2.
    no16(
        &class("CLASS c DEFINITION: CREATE PRIVATE FINAL."),
        &class("CLASS c DEFINITION: FINAL CREATE PRIVATE."),
        ("CREATE", 0),
        ("FINAL", 0),
        "Pattern 2",
    );
}

#[test]
fn fix_016_rejects_wrong_reports_and_results() {
    let src = class("CLASS c DEFINITION PUBLIC FINAL INHERITING FROM b CREATE PUBLIC.");
    // The range up to `CREATE PUBLIC`, which keeps its place.
    no16(
        &src,
        &class("CLASS c DEFINITION PUBLIC INHERITING FROM b FINAL CREATE PUBLIC."),
        ("FINAL", 0),
        ("PUBLIC", 1),
        "must be sorted",
    );
    // From `PUBLIC`, which keeps its place.
    no16(
        &src,
        &class("CLASS c DEFINITION PUBLIC INHERITING FROM b FINAL CREATE PUBLIC."),
        ("PUBLIC", 0),
        ("b", 0),
        "must be sorted",
    );
    // Another order.
    no16(
        &class("CLASS c DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL."),
        &class("CLASS c DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS."),
        ("FOR", 0),
        ("FINAL", 0),
        "must be sorted",
    );
    // The anchor on another token; a word written anew.
    let fix = |f: fn(&mut Edit)| {
        move |s: &Step| {
            let range = find(s, "FINAL", 0)..find(s, "b", 0) + 1;
            let mut e = planned(
                R16,
                s,
                &class("CLASS c DEFINITION PUBLIC INHERITING FROM b FINAL CREATE PUBLIC."),
                range,
                false,
            );
            f(&mut e);
            vec![e]
        }
    };
    for f in [
        (|e: &mut Edit| e.anchor = ix(e.range.start + 1)) as fn(&mut Edit),
        |e| e.with[0] = new("INHERITING", false),
        |e| e.with[3] = new("FINAL", false),
    ] {
        rejected(&with_plan(R16, &src, fix(f)), R16);
    }
}

// ---- ABAP-FIX-017 -------------------------------------------------------------

const R17: &str = "ABAP-FIX-017";

fn ok17(before: &str, after: &str, from: At, to: At) {
    accepted(&rewrite_as(R17, before, after, from, to, false), after);
}

fn no17(before: &str, after: &str, from: At, to: At, why: &str) {
    rejected_for(&rewrite_as(R17, before, after, from, to, false), R17, why);
}

#[test]
fn fix_017_examples_pass() {
    let cases: [(&str, &str, At, At); 7] = [
        (
            "cl_abap_unit_assert=>assert_equals( act = A exp = E ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = E act = A ).\n",
            ("act", 0),
            ("E", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count ).\n",
            ("act", 0),
            ("3", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( msg = 'wrong total' exp = 5 act = lo_cut->sum( ) ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 5 act = lo_cut->sum( ) msg = 'wrong total' ).\n",
            ("msg", 0),
            (")", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_number_between( number = lv_n upper = 10 lower = 5 ).\n",
            "cl_abap_unit_assert=>assert_number_between( lower = 5 upper = 10 number = lv_n ).\n",
            ("number", 0),
            ("5", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_subrc( act = lv_rc exp = 4 ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 act = lv_rc ).\n",
            ("act", 0),
            ("4", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = <ls_line>-amount exp = lv_total ).\n",
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = lv_total act = <ls_line>-amount ).\n",
            ("act", 0),
            ("lv_total", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = lv_a \" actual\n                                    exp = 1 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = lv_a \" actual\n                                    ).\n",
            ("act", 0),
            ("1", 0),
        ),
    ];
    for (before, after, from, to) in cases {
        ok17(before, after, from, to);
    }
}

#[test]
fn fix_017_accepts_the_other_methods_and_operands() {
    let cases: [(&str, &str, At, At); 9] = [
        // Every group of the table.
        (
            "cl_abap_unit_assert=>assert_that( act_as_text = 'x' act = lv_a exp = lo_c ).\n",
            "cl_abap_unit_assert=>assert_that( exp = lo_c act = lv_a act_as_text = 'x' ).\n",
            ("act_as_text", 0),
            ("lo_c", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_text_matches( text = lv_t pattern = 'a*' ).\n",
            "cl_abap_unit_assert=>assert_text_matches( pattern = 'a*' text = lv_t ).\n",
            ("text", 0),
            ("'a*'", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_table_not_contains( table = lt line = ls ).\n",
            "cl_abap_unit_assert=>assert_table_not_contains( line = ls table = lt ).\n",
            ("table", 0),
            ("ls", 0),
        ),
        (
            "cl_abap_unit_assert=>assume_return_code( act = sy-subrc exp = 0 ).\n",
            "cl_abap_unit_assert=>assume_return_code( exp = 0 act = sy-subrc ).\n",
            ("act", 0),
            ("0", 0),
        ),
        // Letter case; a pragma in the tail; a lead parameter alone.
        (
            "CL_ABAP_UNIT_ASSERT=>ASSERT_DIFFERS( ACT = lv_a EXP = lv_b ) ##NEEDED.\n",
            "CL_ABAP_UNIT_ASSERT=>ASSERT_DIFFERS( EXP = lv_b ACT = lv_a ) ##NEEDED.\n",
            ("ACT", 0),
            ("lv_b", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( msg = lo->m( ) exp = 1 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 msg = lo->m( ) ).\n",
            ("msg", 0),
            ("1", 0),
        ),
        // Two field symbols of one variable; a fallible data object and one
        // that is not, past a parameter that keeps its place.
        (
            "cl_abap_unit_assert=>assert_equals( act = <ls>-a exp = <ls>-b ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = <ls>-b act = <ls>-a ).\n",
            ("act", 0),
            ("<ls>-b", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( msg = 'm' act = lr->x exp = zcl=>c ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = zcl=>c act = lr->x msg = 'm' ).\n",
            ("msg", 0),
            ("c", 0),
        ),
        // A call commutes with a constant.
        (
            "cl_abap_unit_assert=>assert_equals( act = lo->get( ) exp = `x` ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = `x` act = lo->get( ) ).\n",
            ("act", 0),
            ("`x`", 0),
        ),
    ];
    for (before, after, from, to) in cases {
        ok17(before, after, from, to);
    }
}

#[test]
fn fix_017_rejects_what_the_specification_does_not_rewrite() {
    let a = "cl_abap_unit_assert=>assert_equals";
    let cases: [(String, String, At, At, &str); 18] = [
        // The specification's "Not rewritten".
        (
            format!("{a}( act = lo_cut->get_total( ) exp = lv_total ).\n"),
            format!("{a}( exp = lv_total act = lo_cut->get_total( ) ).\n"),
            ("act", 0),
            ("lv_total", 0),
            "Pattern 5",
        ),
        (
            format!("{a}( act = <ls_a>-x exp = lr_b->y ).\n"),
            format!("{a}( exp = lr_b->y act = <ls_a>-x ).\n"),
            ("act", 0),
            ("y", 0),
            "Pattern 5",
        ),
        (
            format!("{a}( exp = 3 act = lv_count msg = 'm' ).\n"),
            format!("{a}( msg = 'm' exp = 3 act = lv_count ).\n"),
            ("exp", 0),
            ("'m'", 0),
            "Pattern 4",
        ),
        (
            format!("{a}(\n*   msg = 'old message'\n    act = lv_count exp = 3 ).\n"),
            format!("{a}(\n    exp = 3\n*   msg = 'old message'\n    act = lv_count ).\n"),
            ("act", 0),
            ("3", 0),
            "Pattern 6",
        ),
        (
            "lo_assert->assert_equals( act = lv_count exp = 3 ).\n".to_string(),
            "lo_assert->assert_equals( exp = 3 act = lv_count ).\n".to_string(),
            ("act", 0),
            ("3", 0),
            "Pattern 1",
        ),
        // Excluded: another class, a call in an expression, `CALL METHOD`,
        // a method not in the table, a bracket that is no call bracket,
        // more after the call.
        (
            "zcl_assert=>assert_equals( act = a exp = 1 ).\n".to_string(),
            "zcl_assert=>assert_equals( exp = 1 act = a ).\n".to_string(),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        (
            format!("lv_ok = {a}( act = a exp = 1 ).\n"),
            format!("lv_ok = {a}( exp = 1 act = a ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        (
            format!("CALL METHOD {a} EXPORTING act = a exp = 1.\n"),
            format!("CALL METHOD {a} EXPORTING exp = 1 act = a.\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        (
            "cl_abap_unit_assert=>assert_true( act = a exp = 1 ).\n".to_string(),
            "cl_abap_unit_assert=>assert_true( exp = 1 act = a ).\n".to_string(),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        (
            format!("{a}(act = a exp = 1 ).\n"),
            format!("{a}(exp = 1 act = a ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        (
            format!("{a}( act = a exp = 1 )->x( ).\n"),
            format!("{a}( exp = 1 act = a )->x( ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 1",
        ),
        // A comma; other additions; `EXPORTING` not first; no assignment
        // list; a parameter twice.
        (
            format!("{a}( act = a exp = VALUE t( ( 1 ), ( 2 ) ) ).\n"),
            format!("{a}( exp = VALUE t( ( 1 ), ( 2 ) ) act = a ).\n"),
            ("act", 0),
            (")", 2),
            "Pattern 2",
        ),
        (
            format!("{a}( act = a exp = 1 IMPORTING x = y ).\n"),
            format!("{a}( exp = 1 act = a IMPORTING x = y ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 3",
        ),
        (
            format!("{a}( act = a EXPORTING exp = 1 ).\n"),
            format!("{a}( EXPORTING exp = 1 act = a ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 3",
        ),
        (
            format!("{a}( a exp = 1 act = 2 ).\n"),
            format!("{a}( a act = 2 exp = 1 ).\n"),
            ("exp", 0),
            ("2", 0),
            "Pattern 3",
        ),
        (
            format!("{a}( act = a exp = 1 act = b ).\n"),
            format!("{a}( exp = 1 act = a act = b ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 3",
        ),
        // Two fallible data objects in a pair the order reverses, past a
        // parameter that keeps its place.
        (
            format!("{a}( msg = 'm' act = lr->x exp = lv_x+1(2) ).\n"),
            format!("{a}( exp = lv_x+1(2) act = lr->x msg = 'm' ).\n"),
            ("msg", 0),
            (")", 0),
            "Pattern 5",
        ),
        // A pragma in the range.
        (
            format!("{a}( act = lv_a ##P exp = 1 ).\n"),
            format!("{a}( exp = 1 act = lv_a ##P ).\n"),
            ("act", 0),
            ("1", 0),
            "Pattern 6",
        ),
    ];
    for (before, after, from, to, why) in &cases {
        no17(before, after, *from, *to, why);
    }
}

#[test]
fn fix_017_rejects_wrong_reports_and_results() {
    let a = "cl_abap_unit_assert=>assert_number_between";
    let src = format!("{a}( number = lv_n upper = 10 lower = 5 msg = 'm' ).\n");
    let sorted = format!("{a}( lower = 5 upper = 10 number = lv_n msg = 'm' ).\n");
    // Another order; the range past `msg`, which keeps its place; from
    // `(`.
    no17(
        &src,
        &format!("{a}( upper = 10 lower = 5 number = lv_n msg = 'm' ).\n"),
        ("number", 0),
        ("5", 0),
        "must stand in the new order",
    );
    no17(
        &src,
        &sorted,
        ("number", 0),
        ("'m'", 0),
        "must stand in the new order",
    );
    no17(
        &src,
        &sorted,
        ("(", 0),
        ("5", 0),
        "must stand in the new order",
    );
    // A name written anew.
    let plan = move |s: &Step| {
        let range = find(s, "number", 0)..find(s, "5", 0) + 1;
        let mut e = planned(R17, s, &sorted, range, false);
        e.with[0] = new("lower", false);
        vec![e]
    };
    rejected(&with_plan(R17, &src, plan), R17);
}

// ---- ABAP-FIX-021 -------------------------------------------------------------

const R21: &str = "ABAP-FIX-021";

fn ok21(before: &str, after: &str, from: At, to: At) {
    accepted(&rewrite_as(R21, before, after, from, to, false), after);
}

fn no21(before: &str, after: &str, from: At, to: At, why: &str) {
    rejected_for(&rewrite_as(R21, before, after, from, to, false), R21, why);
}

#[test]
fn fix_021_examples_pass() {
    let cases: [(&str, &str, At, At); 8] = [
        (
            "x = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ).\n",
            "x = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
        (
            "x = VALUE #( BASE t ( b = 2 a = 1 ) ( a = 1 b = 3 ) ).\n",
            "x = VALUE #( BASE t a = 1 ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
        (
            "x = VALUE #( ( a = 1 ) ( a = 1 ) ).\n",
            "x = VALUE #( a = 1 ( ) ( ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
        (
            "lt_range = VALUE #( ( sign = 'I' option = 'EQ' low = 'A' ) ( sign = 'I' option = 'EQ' low = 'B' ) ).\n",
            "lt_range = VALUE #( sign = 'I' option = 'EQ' ( low = 'A' ) ( low = 'B' ) ).\n",
            ("(", 1),
            ("'EQ'", 1),
        ),
        (
            "lt_seats = VALUE #( ( carrid = lv_carrier seatsmax = 100 ) ( carrid = lv_carrier seatsmax = 200 ) ).\n",
            "lt_seats = VALUE #( carrid = lv_carrier ( seatsmax = 100 ) ( seatsmax = 200 ) ).\n",
            ("(", 1),
            ("lv_carrier", 1),
        ),
        (
            "lt_x = VALUE #( BASE lt_x ( b = 2 a = 'X' ) ( a = 'X' b = 3 ) ).\n",
            "lt_x = VALUE #( BASE lt_x a = 'X' ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("'X'", 1),
        ),
        (
            "lt_x = VALUE #( ( a = 1 b = 2 ) d = 7 ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 ) d = 7 ( b = 3 ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
        (
            "lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ).\n",
            "lt_x = VALUE #( a = 1 ( ) ( ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
    ];
    for (before, after, from, to) in cases {
        ok21(before, after, from, to);
    }
}

#[test]
fn fix_021_accepts_the_other_forms() {
    let cases: [(&str, &str, At, At); 8] = [
        // Three rows, letter case of words, a typed `VALUE`, in a call.
        (
            "lt = VALUE ty( ( A = lv_a b = 1 ) ( a = LV_A b = 2 ) ( b = 3 a = lv_a ) ).\n",
            "lt = VALUE ty( A = lv_a ( b = 1 ) ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("lv_a", 1),
        ),
        (
            "lo->m( it = VALUE #( ( a = zcl=>c ) ( a = zcl=>c ) ) ).\n",
            "lo->m( it = VALUE #( a = zcl=>c ( ) ( ) ) ).\n",
            ("(", 2),
            ("c", 1),
        ),
        (
            "APPEND LINES OF VALUE ty( ( a = 1 ) ( a = 1 ) ) TO lt.\n",
            "APPEND LINES OF VALUE ty( a = 1 ( ) ( ) ) TO lt.\n",
            ("(", 1),
            ("1", 1),
        ),
        // A constant moves although a value may run code; the call stays.
        (
            "x = VALUE #( ( a = 1 b = get( ) ) ( a = 1 b = get( ) ) ).\n",
            "x = VALUE #( a = 1 ( b = get( ) ) ( b = get( ) ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
        // Constructor expressions run no code.
        (
            "x = VALUE #( ( a = lv_a b = CONV i( 1 ) ) ( a = lv_a b = VALUE #( ) ) ).\n",
            "x = VALUE #( a = lv_a ( b = CONV i( 1 ) ) ( b = VALUE #( ) ) ).\n",
            ("(", 1),
            ("lv_a", 1),
        ),
        // A fallible data object behind constants only.
        (
            "x = VALUE #( ( b = 1 a = <ls>-x ) ( a = <ls>-x b = 'y' ) ).\n",
            "x = VALUE #( a = <ls>-x ( b = 1 ) ( b = 'y' ) ).\n",
            ("(", 1),
            ("<ls>-x", 1),
        ),
        // `LET` in front of the rows; a value that is not common stays.
        (
            "x = VALUE #( LET n = 1 IN ( a = 1 b = n ) ( a = 1 b = 2 ) ).\n",
            "x = VALUE #( LET n = 1 IN a = 1 ( b = n ) ( b = 2 ) ).\n",
            ("(", 1),
            ("1", 2),
        ),
        // A comment and a pragma outside the assignments that move or go.
        (
            "x = VALUE #( ( a = 1 b = 2 ) \" c\n            ( a = 1 b = 3 ##P ) ).\n",
            "x = VALUE #( a = 1 ( b = 2 ) \" c\n            ( b = 3 ##P ) ).\n",
            ("(", 1),
            ("1", 1),
        ),
    ];
    for (before, after, from, to) in cases {
        ok21(before, after, from, to);
    }
}

#[test]
fn fix_021_rejects_what_the_specification_does_not_rewrite() {
    let cases: [(&str, &str, At, At, &str); 23] = [
        // The specification's "Not rewritten".
        (
            "lt_x = VALUE #( ( a = lv_a b = get( ) ) ( a = lv_a b = get( ) ) ).\n",
            "lt_x = VALUE #( a = lv_a ( b = get( ) ) ( b = get( ) ) ).\n",
            ("(", 1),
            ("lv_a", 1),
            "Pattern 7",
        ),
        (
            "lt_x = VALUE #( ( a = VALUE #( ) b = 1 ) ( a = VALUE #( ) b = 2 ) ).\n",
            "lt_x = VALUE #( a = VALUE #( ) ( b = 1 ) ( b = 2 ) ).\n",
            ("(", 1),
            (")", 2),
            "Pattern 7",
        ),
        (
            "lt_x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = i b = 1 ) ( a = i b = 1 ) ).\n",
            "lt_x = VALUE #( FOR i = 1 UNTIL i > 2 b = 1 ( a = i ) ( a = i ) ).\n",
            ("(", 1),
            ("1", 2),
            "Pattern 3",
        ),
        (
            "lt_x = VALUE #( ( a = 'x' b = 2 ) ( a = 'X' b = 3 ) ).\n",
            "lt_x = VALUE #( a = 'x' ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("'X'", 0),
            "Pattern 7",
        ),
        (
            "lt_x = VALUE #( ( a = 1 b = 2 )\n*               ( a = 2 b = 3 )\n                ( a = 1 b = 4 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 )\n*               ( a = 2 b = 3 )\n                ( b = 4 ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 5",
        ),
        // Values that are no data object or not common.
        (
            "x = VALUE #( ( a = b + 1 ) ( a = b + 1 ) ).\n",
            "x = VALUE #( a = b + 1 ( ) ( ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 7",
        ),
        (
            "x = VALUE #( ( a = lt[ 1 ] ) ( a = lt[ 1 ] ) ).\n",
            "x = VALUE #( a = lt[ 1 ] ( ) ( ) ).\n",
            ("(", 1),
            ("]", 1),
            "Pattern 7",
        ),
        (
            "x = VALUE #( ( a = 1 b = 2 ) ( b = 3 ) ).\n",
            "x = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("2", 0),
            "Pattern 7",
        ),
        // Data objects that are no constants next to code, anywhere in
        // the bracket (also in front of the rows).
        (
            "x = VALUE #( ( a = lv_a ) ( a = lv_a b = NEW zcl( ) ) ).\n",
            "x = VALUE #( a = lv_a ( ) ( b = NEW zcl( ) ) ).\n",
            ("(", 1),
            ("lv_a", 1),
            "Pattern 7",
        ),
        (
            "x = VALUE #( d = lines( lt ) ( a = lv_a ) ( a = lv_a ) ).\n",
            "x = VALUE #( d = lines( lt ) a = lv_a ( ) ( ) ).\n",
            ("(", 2),
            ("lv_a", 1),
            "Pattern 7",
        ),
        // A fallible data object behind a value that is no constant.
        (
            "x = VALUE #( ( b = lv_b a = <ls>-x ) ( a = <ls>-x b = 1 ) ).\n",
            "x = VALUE #( a = <ls>-x ( b = lv_b ) ( b = 1 ) ).\n",
            ("(", 1),
            ("<ls>-x", 1),
            "Pattern 7",
        ),
        // Rows that are no assignment lists, one row, `LINES OF`, more
        // after the last row, no assignment list between rows.
        (
            "x = VALUE #( ( 1 ) ( 1 ) ).\n",
            "x = VALUE #( ( 1 ) ( 1 ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 4",
        ),
        (
            "x = VALUE #( ( a = 1 b = 2 ) ).\n",
            "x = VALUE #( a = 1 ( b = 2 ) ).\n",
            ("(", 1),
            ("b", 0),
            "Pattern 3",
        ),
        (
            "x = VALUE #( ( a = 1 ) ( a = 1 ) ( LINES OF lt ) ).\n",
            "x = VALUE #( a = 1 ( ) ( ) ( LINES OF lt ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 4",
        ),
        (
            "x = VALUE #( ( a = 1 ) ( a = 1 ) b = 2 ).\n",
            "x = VALUE #( a = 1 ( ) ( ) b = 2 ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 3",
        ),
        (
            "x = VALUE #( ( a = 1 ) BASE t ( a = 1 ) ).\n",
            "x = VALUE #( a = 1 ( ) BASE t ( ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 3",
        ),
        // Comments on an assignment that moves or goes; a glued token
        // after one that goes.
        (
            "x = VALUE #( ( a = 1 \" c\n  b = 2 ) ( a = 1 b = 3 ) ).\n",
            "x = VALUE #( a = 1 \" c\n  ( b = 2 ) ( b = 3 ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 8",
        ),
        (
            "x = VALUE #( ( a = 1 b = 2 ) ( a = 1 \" c\n  b = 3 ) ).\n",
            "x = VALUE #( a = 1 ( b = 2 ) ( \" c\n  b = 3 ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 8",
        ),
        (
            "x = VALUE #( ( a = 1 ) ( a = 1) ).\n",
            "x = VALUE #( a = 1 ( ) () ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 8",
        ),
        // A row that names a component twice.
        (
            "x = VALUE #( ( a = 1 ) ( a = 1 a = 2 ) ).\n",
            "x = VALUE #( a = 1 ( ) ( a = 2 ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 4",
        ),
        // Chains, statements that are no expression statements.
        (
            "x = VALUE #( ( a = 1 ) ( a = 1 ) ), y = 2.\n",
            "x = VALUE #( a = 1 ( ) ( ) ), y = 2.\n",
            ("(", 1),
            ("1", 1),
            "Pattern 1",
        ),
        (
            "zmacro VALUE #( ( a = 1 ) ( a = 1 ) ).\n",
            "zmacro VALUE #( a = 1 ( ) ( ) ).\n",
            ("(", 1),
            ("1", 1),
            "Pattern 1",
        ),
        (
            "DATA(x) = value_x #( ( a = 1 ) ( a = 1 ) ).\n",
            "DATA(x) = value_x #( a = 1 ( ) ( ) ).\n",
            ("(", 2),
            ("1", 1),
            "Pattern 2",
        ),
    ];
    for (before, after, from, to, why) in cases {
        no21(before, after, from, to, why);
    }
    no21(
        "##P x = VALUE #( ( a = 1 ) ( a = 1 ) ).\n",
        "##P x = VALUE #( a = 1 ( ) ( ) ).\n",
        ("(", 1),
        ("1", 1),
        "Pattern 1",
    );
}

#[test]
fn fix_021_takes_the_first_of_two_value_expressions_that_overlap() {
    // The outer `VALUE` moves `a = 1`; its range holds the inner `VALUE`
    // of the first row but not that of the second.
    let src = "x = VALUE #( ( a = 1 t = VALUE #( ( b = 1 ) ( b = 1 ) ) ) ( a = 1 t = VALUE #( ( b = 1 ) ( b = 1 ) ) ) ).\n";
    let outer = |s: &Step| {
        planned(
            R21,
            s,
            "x = VALUE #( a = 1 ( t = VALUE #( ( b = 1 ) ( b = 1 ) ) ) ( t = VALUE #( ( b = 1 ) ( b = 1 ) ) ) ).\n",
            find(s, "(", 1)..find(s, "1", 3) + 1,
            false,
        )
    };
    let inner = |s: &Step, n: usize| {
        let (k, mut after) = (find(s, "(", 3 + 4 * n), s.text.clone());
        let at = s.tokens()[k].start as usize;
        let end = s.tokens()[find(s, "1", 2 + 3 * n)].end as usize;
        after.replace_range(at..end, "b = 1 ( ) (");
        planned(R21, s, &after, k..find(s, "1", 2 + 3 * n) + 1, false)
    };
    accepted(
        &with_plan(R21, src, move |s| vec![outer(s), inner(s, 1)]),
        "x = VALUE #( a = 1 ( t = VALUE #( ( b = 1 ) ( b = 1 ) ) ) ( t = VALUE #( b = 1 ( ) ( ) ) ) ).\n",
    );
    rejected_for(
        &with_plan(R21, src, move |s| vec![inner(s, 0)]),
        R21,
        "comes first",
    );
}

#[test]
fn fix_021_rejects_wrong_reports_and_results() {
    let src = "x = VALUE #( BASE t ( b = 2 a = 1 c = 3 ) ( a = 1 b = 3 c = 3 ) ).\n";
    // `c` before `a`; `c` kept in the last row; the range from `VALUE`'s
    // bracket; the range past the last removed assignment.
    no21(
        src,
        "x = VALUE #( BASE t c = 3 a = 1 ( b = 2 ) ( b = 3 ) ).\n",
        ("(", 1),
        ("3", 2),
        "must move in front of the rows",
    );
    no21(
        src,
        "x = VALUE #( BASE t a = 1 c = 3 ( b = 2 ) ( b = 3 c = 3 ) ).\n",
        ("(", 1),
        ("3", 2),
        "must move in front of the rows",
    );
    no21(
        src,
        "x = VALUE #( a = 1 c = 3 BASE t ( b = 2 ) ( b = 3 ) ).\n",
        ("BASE", 0),
        ("3", 2),
        "the anchor",
    );
    no21(
        src,
        "x = VALUE #( BASE t a = 1 c = 3 ( b = 2 ) ( b = 3 ) ).\n",
        ("(", 1),
        (")", 1),
        "must move in front of the rows",
    );
}

// ---- ABAP-FIX-020 -------------------------------------------------------------

const R20: &str = "ABAP-FIX-020";

fn ok20(before: &str, after: &str, from: At, to: At) {
    accepted(&rewrite_as(R20, before, after, from, to, true), after);
}

fn no20(before: &str, after: &str, from: At, to: At, why: &str) {
    rejected_for(&rewrite_as(R20, before, after, from, to, true), R20, why);
}

#[test]
fn fix_020_examples_pass() {
    let cases: [(&str, &str, At, At); 8] = [
        (
            "lv_x = 'a  ' && lv_b && `c `.\n",
            "lv_x = |a{ lv_b }c |.\n",
            ("'a  '", 0),
            ("`c `", 0),
        ),
        (
            "lv_x = |{ lv_a }-| && lv_b.\n",
            "lv_x = |{ lv_a }-{ lv_b }|.\n",
            ("|{", 0),
            ("lv_b", 0),
        ),
        (
            "lv_text = 'Name: ' && ` ` && lv_name.\n",
            "lv_text = |Name: { lv_name }|.\n",
            ("'Name: '", 0),
            ("lv_name", 0),
        ),
        (
            "lv_url = mv_base && `/items/` && lv_id && '?x=1'.\n",
            "lv_url = |{ mv_base }/items/{ lv_id }?x=1|.\n",
            ("mv_base", 0),
            ("'?x=1'", 0),
        ),
        (
            "lv_key = ls_key-bukrs && '|' && ls_key-belnr.\n",
            "lv_key = |{ ls_key-bukrs }\\|{ ls_key-belnr }|.\n",
            ("ls_key-bukrs", 0),
            ("ls_key-belnr", 0),
        ),
        (
            "rv_html = rv_html && |<td>{ lv_cell }</td>|.\n",
            "rv_html = |{ rv_html }<td>{ lv_cell }</td>|.\n",
            ("rv_html", 1),
            ("}</td>|", 0),
        ),
        (
            "lv_x = 'a\\b{c}' && <ls_line>-name && 'Total'(001).\n",
            "lv_x = |a\\\\b\\{c\\}{ <ls_line>-name }{ 'Total'(001) }|.\n",
            ("'a\\b{c}'", 0),
            (")", 0),
        ),
        (
            "lv_x = lv_a && |\\n| && 'b'.\n",
            "lv_x = |{ lv_a }\\n| && 'b'.\n",
            ("lv_a", 0),
            ("|\\n|", 0),
        ),
    ];
    for (before, after, from, to) in cases {
        ok20(before, after, from, to);
    }
    // Over two lines: the line break in front of `lv_b` stays, inside the
    // embedded expression, where a template may break (`format` joins the
    // line afterwards).
    ok20(
        "lv_x = `first ` && lv_a\n            && `second ` && lv_b.\n",
        "lv_x = |first { lv_a }second {\n            lv_b }|.\n",
        ("`first `", 0),
        ("lv_b", 0),
    );
}

#[test]
fn fix_020_accepts_the_other_positions_and_operands() {
    let cases: [(String, String, At, At); 10] = [
        (
            "lo->m( iv = 'a' && lv_b ).\n".into(),
            "lo->m( iv = |a{ lv_b }| ).\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
        ),
        (
            "APPEND 'x' && lv_a TO lt.\n".into(),
            "APPEND |x{ lv_a }| TO lt.\n".into(),
            ("'x'", 0),
            ("lv_a", 0),
        ),
        (
            "INSERT 'x' && lv_a INTO TABLE lt.\n".into(),
            "INSERT |x{ lv_a }| INTO TABLE lt.\n".into(),
            ("'x'", 0),
            ("lv_a", 0),
        ),
        (
            "IF lv_a && 'x' = lv_b.\nENDIF.\n".into(),
            "IF |{ lv_a }x| = lv_b.\nENDIF.\n".into(),
            ("lv_a", 0),
            ("'x'", 0),
        ),
        // Field symbols of one variable; a number; doubled quotes; escapes
        // in a template; a template of control characters on the other
        // side, kept apart.
        (
            "lv_x = <ls>-a && ':' && <ls>-b.\n".into(),
            "lv_x = |{ <ls>-a }:{ <ls>-b }|.\n".into(),
            ("<ls>-a", 0),
            ("<ls>-b", 0),
        ),
        (
            "lv_x = 'n=' && 1 && 'it''s' && `a``b`.\n".into(),
            "lv_x = |n={ 1 }it'sa`b|.\n".into(),
            ("'n='", 0),
            ("`a``b`", 0),
        ),
        (
            "lv_x = |a\\|{ lv_a }\\}| && lv_b && 'x' && |\\r\\n|.\n".into(),
            "lv_x = |a\\|{ lv_a }\\}{ lv_b }x| && |\\r\\n|.\n".into(),
            ("|a\\|{", 0),
            ("'x'", 0),
        ),
        // Comments that lead the first or trail the last token of the run
        // when it is a text literal.
        (
            "lv_x =\n  \" c\n  'a' && lv_b.\n".into(),
            "lv_x =\n  \" c\n  |a{ lv_b }|.\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
        ),
        (
            "lv_x = lv_b && 'a' \" c\n  .\n".into(),
            "lv_x = |{ lv_b }a| \" c\n  .\n".into(),
            ("lv_b", 0),
            ("'a'", 0),
        ),
        // A pragma in the tail.
        (
            "lv_x = 'a' && lv_b ##NO_TEXT.\n".into(),
            "lv_x = |a{ lv_b }| ##NO_TEXT.\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
        ),
    ];
    for (before, after, from, to) in &cases {
        ok20(before, after, *from, *to);
    }
    // A template of exactly 120 characters.
    let (before, after) = long(110);
    accepted(&with_plan(R20, &before, long_plan(after.clone())), &after);
    // Two embedding runs, one edit each, in one step.
    let src = "lv_x = lv_a && |\\n| && |\\t| && lv_b.\n";
    let first = "lv_x = |{ lv_a }\\n| && |\\t| && lv_b.\n";
    let second = "lv_x = lv_a && |\\n| && |\\t{ lv_b }|.\n";
    let r = with_plan(R20, src, move |s| {
        vec![
            planned(
                R20,
                s,
                first,
                find(s, "lv_a", 0)..find(s, "|\\n|", 0) + 1,
                true,
            ),
            planned(
                R20,
                s,
                second,
                find(s, "|\\t|", 0)..find(s, "lv_b", 0) + 1,
                true,
            ),
        ]
    });
    accepted(&r, "lv_x = |{ lv_a }\\n| && |\\t{ lv_b }|.\n");
}

/// `lv_x = '…' && lv_b.` with a literal of `n` characters, and its
/// rewrite: a template of `n + 10` characters.
fn long(n: usize) -> (String, String) {
    let text = "a".repeat(n);
    (
        format!("lv_x = '{text}' && lv_b.\n"),
        format!("lv_x = |{text}{{ lv_b }}|.\n"),
    )
}

fn long_plan(after: String) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    move |s| {
        let b = find(s, "lv_b", 0);
        vec![planned(R20, s, &after, b - 2..b + 1, true)]
    }
}

#[test]
fn fix_020_rejects_what_the_specification_does_not_rewrite() {
    let cases: [(String, String, At, At, &str); 23] = [
        // The specification's "Not rewritten".
        (
            "lv_x = lv_a && lv_b.\n".into(),
            "lv_x = |{ lv_a }{ lv_b }|.\n".into(),
            ("lv_a", 0),
            ("lv_b", 0),
            "Pattern 3",
        ),
        (
            "lv_x = 'x' && lo_obj->get( ).\n".into(),
            "lv_x = |x{ lo_obj->get( ) }|.\n".into(),
            ("'x'", 0),
            (")", 0),
            "no chain",
        ),
        (
            "lv_x = <ls_a>-x && ':' && <ls_b>-y.\n".into(),
            "lv_x = |{ <ls_a>-x }:{ <ls_b>-y }|.\n".into(),
            ("<ls_a>-x", 0),
            ("<ls_b>-y", 0),
            "Pattern 5",
        ),
        (
            "lv_x = 'a' & 'b' && lv_c.\n".into(),
            "lv_x = 'a' & |b{ lv_c }|.\n".into(),
            ("'b'", 0),
            ("lv_c", 0),
            "no chain",
        ),
        (
            "lv_x = `abc` && `def`.\n".into(),
            "lv_x = |abcdef|.\n".into(),
            ("`abc`", 0),
            ("`def`", 0),
            "Pattern 3",
        ),
        (
            "SELECT carrid && '_' && carrname AS name FROM scarr INTO TABLE @DATA(lt_names).\n"
                .into(),
            "SELECT |{ carrid }_{ carrname }| AS name FROM scarr INTO TABLE @DATA(lt_names).\n"
                .into(),
            ("carrid", 0),
            ("carrname", 0),
            "Pattern 1",
        ),
        // Excluded: embedded expressions that are not one data object,
        // two offsets, a table expression, a chain inside a template.
        (
            "lv_x = |{ lv_a WIDTH = 5 }| && lv_b.\n".into(),
            "lv_x = |{ lv_a WIDTH = 5 }{ lv_b }|.\n".into(),
            ("|{", 0),
            ("lv_b", 0),
            "Pattern 4",
        ),
        (
            "lv_x = |{ get( ) }| && lv_b.\n".into(),
            "lv_x = |{ get( ) }{ lv_b }|.\n".into(),
            ("|{", 0),
            ("lv_b", 0),
            "Pattern 4",
        ),
        (
            "lv_x = lv_date+0(4) && '-' && lv_date+4(2).\n".into(),
            "lv_x = |{ lv_date+0(4) }-{ lv_date+4(2) }|.\n".into(),
            ("lv_date+0", 0),
            (")", 1),
            "Pattern 5",
        ),
        (
            "lv_x = 'a' && lt[ 1 ].\n".into(),
            "lv_x = |a{ lt[ 1 ] }|.\n".into(),
            ("'a'", 0),
            ("]", 0),
            "no chain",
        ),
        (
            "lv_x = |{ COND #( WHEN a = 1 THEN `a` && lv ) }|.\n".into(),
            "lv_x = |{ COND #( WHEN a = 1 THEN |a{ lv }| ) }|.\n".into(),
            ("`a`", 0),
            ("lv", 0),
            "Pattern 2",
        ),
        // Statements: SQL forms, `INSERT` without `INTO TABLE`, macro calls,
        // chains.
        (
            "DELETE lt WHERE a = 'x' && lv_b.\n".into(),
            "DELETE lt WHERE a = |x{ lv_b }|.\n".into(),
            ("'x'", 0),
            ("lv_b", 0),
            "Pattern 1",
        ),
        (
            "MODIFY lt FROM ls TRANSPORTING a WHERE b = 'x' && lv_b.\n".into(),
            "MODIFY lt FROM ls TRANSPORTING a WHERE b = |x{ lv_b }|.\n".into(),
            ("'x'", 0),
            ("lv_b", 0),
            "Pattern 1",
        ),
        (
            "INSERT 'x' && lv_a INTO lt INDEX 1.\n".into(),
            "INSERT |x{ lv_a }| INTO lt INDEX 1.\n".into(),
            ("'x'", 0),
            ("lv_a", 0),
            "Pattern 1",
        ),
        (
            "zmacro 'x' && lv_a.\n".into(),
            "zmacro |x{ lv_a }|.\n".into(),
            ("'x'", 0),
            ("lv_a", 0),
            "Pattern 1",
        ),
        (
            "lv_x = 'a' && lv_b, lv_y.\n".into(),
            "lv_x = |a{ lv_b }|, lv_y.\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
            "Pattern 1",
        ),
        // Next to `&&` that continues with another operand; a data object
        // that is glued to the token after it; a pragma.
        (
            "lv_x = 'a' && lv_b && get( ).\n".into(),
            "lv_x = |a{ lv_b }| && get( ).\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
            "no chain",
        ),
        (
            "lo->m( 'a' && lv_b).\n".into(),
            "lo->m( |a{ lv_b }|).\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
            "no chain",
        ),
        (
            "lv_x = |{ lv_a ##P }| && lv_b.\n".into(),
            "lv_x = |{ lv_a ##P }{ lv_b }|.\n".into(),
            ("|{", 0),
            ("lv_b", 0),
            "Pattern 4",
        ),
        // A control character; a comment inside the run; a template of
        // 121 characters.
        (
            "lv_x = 'a\tb' && lv_b.\n".into(),
            "lv_x = |a\tb{ lv_b }|.\n".into(),
            ("'a\tb'", 0),
            ("lv_b", 0),
            "Pattern 4",
        ),
        (
            "lv_x = 'a' \" c\n  && lv_b.\n".into(),
            "lv_x = \" c\n  |a{ lv_b }|.\n".into(),
            ("'a'", 0),
            ("lv_b", 0),
            "Pattern 7",
        ),
        // A run that embeds nothing, next to one that does.
        (
            "lv_x = lv_a && |\\n| && 'b'.\n".into(),
            "lv_x = lv_a && |\\n| && |b|.\n".into(),
            ("'b'", 0),
            ("'b'", 0),
            "not the first token of an embedding run",
        ),
        (
            "lv_x = lv_a && |\\n| && 'b'.\n".into(),
            "lv_x = lv_a && |\\n| && |b|.\n".into(),
            ("|\\n|", 0),
            ("'b'", 0),
            "not the first token of an embedding run",
        ),
    ];
    for (before, after, from, to, why) in &cases {
        no20(before, after, *from, *to, why);
    }
    // A template of 121 characters.
    let (before, after) = long(111);
    rejected_for(&with_plan(R20, &before, long_plan(after)), R20, "Pattern 8");
    // A statement whose first token is a pragma: no `WORD` in name
    // position, so no expression statement.
    no20(
        "##P lv_x = 'a' && lv_b.\n",
        "##P lv_x = |a{ lv_b }|.\n",
        ("'a'", 0),
        ("lv_b", 0),
        "Pattern 1",
    );
    // Comments inside the run: on `&&`; leading a data object that is the
    // run's first token; trailing one that is its last.
    let cases: [(&str, &str, &str, Vec<Item>); 3] = [
        (
            "lv_x = lv_a && \" c\n  'a'.\n",
            "lv_a",
            "'a'",
            vec![new("|{", false), kept(0, false), new("}a|", false)],
        ),
        (
            "lv_x =\n  \" c\n  lv_a && 'a'.\n",
            "lv_a",
            "'a'",
            vec![new("|{", false), kept(0, false), new("}a|", false)],
        ),
        (
            "lv_x = 'a' && lv_a \" c\n  .\n",
            "'a'",
            "lv_a",
            vec![new("|a{", false), kept(2, false), new("}|", false)],
        ),
    ];
    for (src, from, to, with) in cases {
        let r = with_plan(R20, src, move |s| {
            let (a, b) = (find(s, from, 0), find(s, to, 0));
            let with = with
                .iter()
                .map(|x| match x {
                    Item::Kept { token, glued } => kept(a + token.0 as usize, *glued),
                    other => other.clone(),
                })
                .collect();
            vec![edit(R20, a, a..b + 1, with)]
        });
        rejected_for(&r, R20, "Pattern 7");
    }
}

#[test]
fn fix_020_rejects_a_run_of_one_operand() {
    // The documented example: the run `lv_a && |\n|` is rewritten.
    ok20(
        "lv_x = lv_a && |\\n| && 'b'.\n",
        "lv_x = |{ lv_a }\\n| && 'b'.\n",
        ("lv_a", 0),
        ("|\\n|", 0),
    );
    // A template on its own, kept apart from the `'b'` behind it: no run
    // has two operands, so none is embedding.
    no20(
        "lv_x = |{ lv_a }\\n| && 'b'.\n",
        "lv_x = |{ lv_a }\\n| && 'b'.\n",
        ("|{", 0),
        ("}\\n|", 0),
        "Pattern 3",
    );
    // A template on its own behind an embedding run.
    no20(
        "lv_x = lv_a && |\\n| && |{ lv_b }|.\n",
        "lv_x = lv_a && |\\n| && |{ lv_b }|.\n",
        ("|{", 0),
        ("}|", 0),
        "not the first token of an embedding run",
    );
}

#[test]
fn fix_020_rejects_an_operand_that_starts_with_a_reserved_word_or_constructor() {
    // A documented example is still accepted.
    ok20(
        "lv_x = 'a  ' && lv_b && `c `.\n",
        "lv_x = |a{ lv_b }c |.\n",
        ("'a  '", 0),
        ("`c `", 0),
    );
    // The constructor operators, in either letter case.
    let ops = [
        "NEW",
        "VALUE",
        "CONV",
        "CORRESPONDING",
        "CAST",
        "REF",
        "EXACT",
        "REDUCE",
        "FILTER",
        "COND",
        "SWITCH",
        "new",
        "value",
        "conv",
        "corresponding",
        "cast",
        "ref",
        "exact",
        "reduce",
        "filter",
        "cond",
        "switch",
    ];
    for op in ops {
        no20(
            &format!("lv_x = 'a' && {op} #( lv_b ).\n"),
            &format!("lv_x = |a{{ {op} }}| #( lv_b ).\n"),
            ("'a'", 0),
            (op, 0),
            "no chain",
        );
    }
    // Reserved words.
    no20(
        "lv_x = 'a' && div.\n",
        "lv_x = |a{ div }|.\n",
        ("'a'", 0),
        ("div", 0),
        "no chain",
    );
    no20(
        "lv_x = 'a' && lv_b && THEN.\n",
        "lv_x = |a{ lv_b }{ THEN }|.\n",
        ("'a'", 0),
        ("THEN", 0),
        "no chain",
    );
}

#[test]
fn fix_020_rejects_wrong_reports_and_results() {
    // Across two runs kept apart.
    no20(
        "lv_x = lv_a && |\\n| && 'b'.\n",
        "lv_x = |{ lv_a }\\nb|.\n",
        ("lv_a", 0),
        ("'b'", 0),
        "must become one template",
    );
    // The trailing blanks of a character literal kept; a string literal's
    // dropped; a `|` not escaped as text.
    no20(
        "lv_x = 'a  ' && lv_b.\n",
        "lv_x = |a  { lv_b }|.\n",
        ("'a  '", 0),
        ("lv_b", 0),
        "must become one template",
    );
    no20(
        "lv_x = `a  ` && lv_b.\n",
        "lv_x = |a{ lv_b }|.\n",
        ("`a  `", 0),
        ("lv_b", 0),
        "must become one template",
    );
    // The first embedded token glued; the first new token glued; the
    // range without the last literal.
    no20(
        "lv_x = 'a' && lv_b && 'c'.\n",
        "lv_x = |a{lv_b }c|.\n",
        ("'a'", 0),
        ("'c'", 0),
        "must become one template",
    );
    no20(
        "lv_x = 'a' && lv_b && 'c'.\n",
        "lv_x =|a{ lv_b }c|.\n",
        ("'a'", 0),
        ("'c'", 0),
        "must become one template",
    );
    // A template part kept instead of written anew.
    rejected_for(
        &rewrite_as(
            R20,
            "rv_html = rv_html && |<td>{ lv_cell }</td>|.\n",
            "rv_html = |{ rv_html }<td>{ lv_cell }</td>|.\n",
            ("rv_html", 1),
            ("}</td>|", 0),
            false,
        ),
        R20,
        "must become one template",
    );
    // The range without the last literal: then it ends inside the run.
    rejected(
        &with_plan(R20, "lv_x = 'a' && lv_b && 'c'.\n", |s| {
            let a = find(s, "'a'", 0);
            vec![edit(
                R20,
                a,
                a..a + 3,
                vec![new("|a{", false), kept(a + 2, false), new("}|", false)],
            )]
        }),
        R20,
    );
}
