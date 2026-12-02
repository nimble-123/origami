//! The F.3 checks of ABAP-FIX-018 and 019 against docs/REWRITES.md, through
//! the real pipeline (see `checks.rs`): each must accept every rewrite of
//! the specification and reject every excluded form, wrong report and wrong
//! result (W005, statement unchanged), with the number of the failed
//! condition. The rules do not exist yet.

mod common;

use common::{accepted, edit, find, ix, kept, new, rejected_for, run};
use origami_fix::{Edit, Rewritten, Step};
use std::ops::Range;

const R18: &str = "ABAP-FIX-018";
const R19: &str = "ABAP-FIX-019";

/// The edit of `rule` that writes, in the place of `range` of `before`,
/// the tokens that stand there in `after` (the same source with the edit
/// made). A token of `after` is kept when the range has an unused token of
/// the same kind and text (the one after the token kept last, if it
/// matches, else the first); otherwise it is new. Its anchor is `anchor`.
fn planned(
    rule: &'static str,
    before: &Step,
    after: &str,
    range: Range<usize>,
    anchor: usize,
) -> Edit {
    let a = Step::new(after.to_string()).expect("the expected output lexes");
    let (nb, na) = (before.tokens().len(), a.tokens().len());
    let mut used = vec![false; nb];
    let mut last: Option<usize> = None;
    let mut with = Vec::new();
    for j in range.start..na - (nb - range.end) {
        let tok = &a.tokens()[j];
        let txt = a.token_text(ix(j));
        let same = |i: usize| {
            !used[i] && before.tokens()[i].kind == tok.kind && before.token_text(ix(i)) == txt
        };
        let i = last
            .map(|l| l + 1)
            .filter(|&i| range.contains(&i) && same(i))
            .or_else(|| range.clone().find(|&i| same(i)));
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
    edit(rule, anchor, range, with)
}

/// A token by its text and occurrence (from 0).
type At = (&'static str, usize);

/// The method name M: the first token whose text starts with `assert_` in
/// any letter case.
fn method(s: &Step) -> usize {
    (0..s.tokens().len())
        .find(|&i| {
            s.token_text(ix(i))
                .to_ascii_lowercase()
                .starts_with("assert_")
        })
        .expect("a method name")
}

/// Runs `rule` on `before` with the edit that writes `after` in the place
/// of the tokens from M to `to`, anchored at M.
fn rewrite_as(rule: &'static str, before: &str, after: &str, to: At) -> Rewritten {
    let after = after.to_string();
    run(rule, before, move |s| {
        let m = method(s);
        vec![planned(rule, s, &after, m..find(s, to.0, to.1) + 1, m)]
    })
}

fn ok(rule: &'static str, before: &str, after: &str, to: At) {
    accepted(&rewrite_as(rule, before, after, to), after);
}

fn no(rule: &'static str, before: &str, after: &str, to: At, why: &str) {
    rejected_for(&rewrite_as(rule, before, after, to), rule, why);
}

const A: &str = "cl_abap_unit_assert=>assert_equals";

// ---- ABAP-FIX-018 -------------------------------------------------------------

#[test]
fn fix_018_examples_pass() {
    let cases: [(&str, &str, At); 5] = [
        (
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ).\n",
            "cl_abap_unit_assert=>assert_true( lv_is_json ).\n",
            ("=", 1),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = ls_result-valid exp = abap_false msg = 'must be invalid' ).\n",
            "cl_abap_unit_assert=>assert_false( act = ls_result-valid msg = 'must be invalid' ).\n",
            ("abap_false", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = lv_flag ).\n",
            "cl_abap_unit_assert=>assert_true( EXPORTING act = lv_flag ).\n",
            ("abap_true", 0),
        ),
        (
            "CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = ABAP_FALSE ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).\n",
            "CL_ABAP_UNIT_ASSERT=>ASSERT_FALSE( ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).\n",
            ("ABAP_FALSE", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = lo_cut->mv_done \" after run\n                                    exp = abap_true ).\n",
            "cl_abap_unit_assert=>assert_true( lo_cut->mv_done \" after run\n                                    ).\n",
            ("abap_true", 0),
        ),
    ];
    for (before, after, to) in cases {
        ok(R18, before, after, to);
    }
}

#[test]
fn fix_018_accepts_the_other_forms() {
    let cases: [(String, String, At); 14] = [
        // `act` in front of `exp`, alone: `act =` goes as well.
        (
            format!("{A}( act = lv_flag exp = abap_false ).\n"),
            "cl_abap_unit_assert=>assert_false( lv_flag ).\n".into(),
            ("abap_false", 0),
        ),
        // Mixed letter case of M gives lower case; `exp` in any letter case.
        (
            "cl_abap_unit_assert=>Assert_Equals( exp = Abap_True act = lv_flag ).\n".into(),
            "cl_abap_unit_assert=>assert_true( lv_flag ).\n".into(),
            ("=", 1),
        ),
        // Every kind of named data object: a component, a static attribute,
        // an attribute through a reference, an interface component, a
        // constant, an escaped name.
        (
            format!("{A}( exp = abap_true act = ls_s-comp-flag ).\n"),
            "cl_abap_unit_assert=>assert_true( ls_s-comp-flag ).\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( exp = abap_true act = zcl_c=>gv_flag ).\n"),
            "cl_abap_unit_assert=>assert_true( zcl_c=>gv_flag ).\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( exp = abap_true act = me->mv_flag ).\n"),
            "cl_abap_unit_assert=>assert_true( me->mv_flag ).\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( exp = abap_false act = lo->if_x~flag ).\n"),
            "cl_abap_unit_assert=>assert_false( lo->if_x~flag ).\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( exp = abap_true act = abap_false ).\n"),
            "cl_abap_unit_assert=>assert_true( abap_false ).\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( !exp = abap_true !act = !lv_flag ).\n"),
            "cl_abap_unit_assert=>assert_true( !lv_flag ).\n".into(),
            ("=", 1),
        ),
        // `msg`, `level` and `quit` in any place and of any form; `exp`
        // between two that stay.
        (
            format!("{A}( msg = lo->text( ) exp = abap_true act = lv level = if_aunit_constants=>critical quit = 1 ).\n"),
            "cl_abap_unit_assert=>assert_true( msg = lo->text( ) act = lv level = if_aunit_constants=>critical quit = 1 ).\n".into(),
            ("abap_true", 0),
        ),
        (
            format!("{A}( act = lv exp = abap_true msg = 'm' ).\n"),
            "cl_abap_unit_assert=>assert_true( act = lv msg = 'm' ).\n".into(),
            ("abap_true", 0),
        ),
        // A pragma in the tail; comments outside the removed tokens.
        (
            format!("\" check the flag\n{A}( exp = abap_true act = lv ) ##NEEDED. \" done\n"),
            "\" check the flag\ncl_abap_unit_assert=>assert_true( lv ) ##NEEDED. \" done\n".into(),
            ("=", 1),
        ),
        (
            format!("{A}( exp = abap_true\n* the flag\n    act = lv msg = 'm' ).\n"),
            "cl_abap_unit_assert=>assert_true(\n* the flag\n    act = lv msg = 'm' ).\n".into(),
            ("abap_true", 0),
        ),
        (
            format!("{A}( exp = abap_true act = lv \" flag\n    msg = 'm' ).\n"),
            "cl_abap_unit_assert=>assert_true( act = lv \" flag\n    msg = 'm' ).\n".into(),
            ("abap_true", 0),
        ),
        // Inside a method of a test class.
        (
            format!("CLASS ltc IMPLEMENTATION.\n  METHOD t.\n    {A}( exp = abap_true act = lv ).\n  ENDMETHOD.\nENDCLASS.\n"),
            "CLASS ltc IMPLEMENTATION.\n  METHOD t.\n    cl_abap_unit_assert=>assert_true( lv ).\n  ENDMETHOD.\nENDCLASS.\n".into(),
            ("=", 1),
        ),
    ];
    for (before, after, to) in &cases {
        ok(R18, before, after, *to);
    }
}

#[test]
fn fix_018_rejects_what_the_specification_does_not_rewrite() {
    let t = "cl_abap_unit_assert=>assert_true";
    let cases: Vec<(String, String, At, &str)> = vec![
        // The specification's "Not rewritten".
        (
            format!("{A}( exp = abap_true act = lo_cut->is_valid( ) ).\n"),
            format!("{t}( lo_cut->is_valid( ) ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = <lv_flag> ).\n"),
            format!("{t}( <lv_flag> ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = sy-batch ).\n"),
            format!("{t}( sy-batch ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_flag tol = 1 ).\n"),
            format!("{t}( act = lv_flag tol = 1 ).\n"),
            ("abap_true", 0),
            "condition 4",
        ),
        (
            format!("{A}( exp = abap_undefined act = lv_flag ).\n"),
            format!("{t}( lv_flag ).\n"),
            ("=", 1),
            "condition 5",
        ),
        (
            format!("lv_failed = {A}( exp = abap_true act = lv_flag ).\n"),
            format!("lv_failed = {t}( lv_flag ).\n"),
            ("=", 2),
            "condition 1",
        ),
        (
            format!("{A}(\n*   act = lv_old\n    exp = abap_true act = lv_flag ).\n"),
            format!("{t}(\n*   act = lv_old\n    lv_flag ).\n"),
            ("=", 1),
            "condition 7",
        ),
        // Condition 5: any other expectation.
        (
            format!("{A}( exp = space act = lv_flag ).\n"),
            format!("{t}( lv_flag ).\n"),
            ("=", 1),
            "condition 5",
        ),
        (
            format!("{A}( exp = 'X' act = lv_flag ).\n"),
            format!("{t}( lv_flag ).\n"),
            ("=", 1),
            "condition 5",
        ),
        (
            format!("{A}( exp = lc_true act = lv_flag ).\n"),
            format!("{t}( lv_flag ).\n"),
            ("=", 1),
            "condition 5",
        ),
        (
            format!("{A}( exp = abap_true ##P act = lv_flag ).\n"),
            format!("{t}( ##P act = lv_flag ).\n"),
            ("abap_true", 0),
            "condition 5",
        ),
        (
            format!("{A}( exp = xsdbool( 1 = 1 ) act = lv_flag ).\n"),
            format!("{t}( lv_flag ).\n"),
            ("=", 2),
            "condition 5",
        ),
        // Condition 6: no named data object of a static type.
        (
            format!("{A}( exp = abap_true act = 'X' ).\n"),
            format!("{t}( 'X' ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = `X` ).\n"),
            format!("{t}( `X` ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_false act = 0 ).\n"),
            "cl_abap_unit_assert=>assert_false( 0 ).\n".into(),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lt_flags[ 1 ] ).\n"),
            format!("{t}( lt_flags[ 1 ] ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = xsdbool( a = b ) ).\n"),
            format!("{t}( xsdbool( a = b ) ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = VALUE abap_bool( ) ).\n"),
            format!("{t}( VALUE abap_bool( ) ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_a && lv_b ).\n"),
            format!("{t}( lv_a && lv_b ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = <ls_line>-flag ).\n"),
            format!("{t}( <ls_line>-flag ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lr_flag->* ).\n"),
            format!("{t}( lr_flag->* ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lr_line->*-flag ).\n"),
            format!("{t}( lr_line->*-flag ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_flags+1(1) ).\n"),
            format!("{t}( lv_flags+1(1) ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_flags(1) ).\n"),
            format!("{t}( lv_flags(1) ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_flags+1 ).\n"),
            format!("{t}( lv_flags+1 ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = syst-batch ).\n"),
            format!("{t}( syst-batch ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = SY-SUBRC ).\n"),
            format!("{t}( SY-SUBRC ).\n"),
            ("=", 1),
            "condition 6",
        ),
        (
            format!("{A}( exp = abap_true act = lv_flag ##P ).\n"),
            format!("{t}( lv_flag ##P ).\n"),
            ("=", 1),
            "condition 6",
        ),
        // Condition 4: other parameters; a missing `exp` or `act`.
        (
            format!("{A}( exp = abap_true act = lt_a ignore_hash_sequence = abap_true ).\n"),
            format!("{t}( act = lt_a ignore_hash_sequence = abap_true ).\n"),
            ("abap_true", 0),
            "condition 4",
        ),
        (
            format!("{A}( exp = abap_true msg = 'm' ).\n"),
            format!("{t}( msg = 'm' ).\n"),
            ("abap_true", 0),
            "condition 4",
        ),
        // Condition 3: a name twice (also with `!`), other additions,
        // `EXPORTING` not first, no assignment list.
        (
            format!("{A}( exp = abap_true act = lv exp = abap_true ).\n"),
            format!("{t}( act = lv exp = abap_true ).\n"),
            ("abap_true", 0),
            "condition 3",
        ),
        (
            format!("{A}( exp = abap_true act = lv !act = lv ).\n"),
            format!("{t}( act = lv !act = lv ).\n"),
            ("abap_true", 0),
            "condition 3",
        ),
        (
            format!(
                "{A}( EXPORTING exp = abap_true act = lv RECEIVING assertion_failed = lv_f ).\n"
            ),
            format!("{t}( EXPORTING act = lv RECEIVING assertion_failed = lv_f ).\n"),
            ("abap_true", 0),
            "condition 3",
        ),
        (
            format!("{A}( act = lv EXPORTING exp = abap_true ).\n"),
            format!("{t}( act = lv EXPORTING ).\n"),
            ("abap_true", 0),
            "condition 3",
        ),
        (
            format!("{A}( lv ).\n"),
            format!("{t}( lv ).\n"),
            ("assert_equals", 0),
            "condition 3",
        ),
        // Condition 2: a chain.
        (
            format!("{A}( exp = abap_true act = lv msg = : 'a', 'b' ).\n"),
            format!("{t}( act = lv msg = : 'a', 'b' ).\n"),
            ("abap_true", 0),
            "condition 2",
        ),
        // Condition 1: another class, an alias, an instance, `CALL
        // METHOD`, another method, a bracket that is no call bracket, more
        // after the call.
        (
            "zcl_assert=>assert_equals( exp = abap_true act = lv ).\n".into(),
            "zcl_assert=>assert_true( lv ).\n".into(),
            ("=", 1),
            "condition 1",
        ),
        (
            "lo_assert->assert_equals( exp = abap_true act = lv ).\n".into(),
            "lo_assert->assert_true( lv ).\n".into(),
            ("=", 1),
            "condition 1",
        ),
        (
            "cl_aunit_assert=>assert_equals( exp = abap_true act = lv ).\n".into(),
            "cl_aunit_assert=>assert_true( lv ).\n".into(),
            ("=", 1),
            "condition 1",
        ),
        (
            format!("CALL METHOD {A} EXPORTING exp = abap_true act = lv.\n"),
            format!("CALL METHOD {t} EXPORTING act = lv.\n"),
            ("abap_true", 0),
            "condition 1",
        ),
        (
            "cl_abap_unit_assert=>assert_differs( exp = abap_true act = lv ).\n".into(),
            format!("{t}( lv ).\n"),
            ("=", 1),
            "condition 1",
        ),
        (
            format!("{A}(exp = abap_true act = lv ).\n"),
            format!("{t}(lv ).\n"),
            ("=", 1),
            "condition 1",
        ),
        (
            format!("{A}( exp = abap_true act = lv )->x( ).\n"),
            format!("{t}( lv )->x( ).\n"),
            ("=", 1),
            "condition 1",
        ),
        // Condition 7: a comment on a removed token; a glued token after a
        // run of removed tokens.
        (
            format!("{A}( exp = abap_true \" yes\n    act = lv ).\n"),
            format!("{t}( \" yes\n    lv ).\n"),
            ("=", 1),
            "condition 7",
        ),
        (
            format!("{A}( exp = abap_true\n* the flag\n    act = lv ).\n"),
            format!("{t}(\n* the flag\n    lv ).\n"),
            ("=", 1),
            "condition 7",
        ),
        (
            format!("{A}( act = lv\n* old\n    exp = abap_true msg = 'm' ).\n"),
            format!("{t}( act = lv\n* old\n    msg = 'm' ).\n"),
            ("abap_true", 0),
            "condition 7",
        ),
        (
            format!("{A}( act = lv exp = abap_true).\n"),
            format!("{t}( lv).\n"),
            ("abap_true", 0),
            "condition 7",
        ),
        // Condition 8: a class of that name in the file, in any form.
        (
            format!(
                "CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS.\n{A}( exp = abap_true act = lv ).\n"
            ),
            format!("CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS.\n{t}( lv ).\n"),
            ("=", 1),
            "condition 8",
        ),
        (
            format!(
                "{A}( exp = abap_true act = lv ).\nclass CL_ABAP_UNIT_ASSERT implementation.\nendclass.\n"
            ),
            format!("{t}( lv ).\nclass CL_ABAP_UNIT_ASSERT implementation.\nendclass.\n"),
            ("=", 1),
            "condition 8",
        ),
        (
            format!(
                "CLASS: cl_abap_unit_assert DEFINITION DEFERRED.\n{A}( exp = abap_true act = lv ).\n"
            ),
            format!("CLASS: cl_abap_unit_assert DEFINITION DEFERRED.\n{t}( lv ).\n"),
            ("=", 1),
            "condition 8",
        ),
    ];
    for (before, after, to, why) in &cases {
        no(R18, before, after, *to, why);
    }
}

/// The call of ABAP-FIX-018 behind `context`, and the call rewritten.
fn behind(context: &str) -> (String, String) {
    (
        format!("{context}{A}( exp = abap_true act = lv ).\n"),
        format!("{context}cl_abap_unit_assert=>assert_true( lv ).\n"),
    )
}

#[test]
fn fix_018_condition_9_accepts_uses_of_the_constants() {
    for context in [
        "DATA lv TYPE abap_bool VALUE abap_true.\n",
        "CONSTANTS c_on TYPE abap_bool VALUE ABAP_FALSE.\n",
        "CLASS ltc DEFINITION FOR TESTING.\n  PRIVATE SECTION.\n    METHODS m IMPORTING iv TYPE abap_bool DEFAULT abap_true.\nENDCLASS.\n",
        "PARAMETERS p_x AS CHECKBOX DEFAULT abap_true.\n",
        "DATA lv_abap_true TYPE abap_bool.\n",
        "DATA(lv) = abap_true.\n",
        "lv = abap_false.\n",
        "\" DATA abap_true TYPE c.\n",
    ] {
        let (before, after) = behind(context);
        ok(
            R18,
            &before,
            &after,
            ("=", 1 + context.matches(" = ").count()),
        );
    }
}

#[test]
fn fix_018_condition_9_rejects_declarations_of_the_constants() {
    for context in [
        "CONSTANTS abap_true TYPE abap_bool VALUE '-'.\n",
        "DATA: lv TYPE c, Abap_False TYPE c.\n",
        "DATA: BEGIN OF abap_true,\n        x TYPE c,\n      END OF abap_true.\n",
        "STATICS abap_false TYPE c.\n",
        "CLASS-DATA abap_true TYPE c.\n",
        "TYPES: BEGIN OF ENUM tf, abap_false, abap_true, END OF ENUM tf.\n",
        "ALIASES abap_true FOR zif_c~yes.\n",
        "CLASS ltc DEFINITION FOR TESTING.\n  PRIVATE SECTION.\n    METHODS m IMPORTING !abap_true TYPE c.\nENDCLASS.\n",
        "CLASS ltc DEFINITION FOR TESTING.\n  PRIVATE SECTION.\n    CLASS-METHODS m RETURNING VALUE(abap_false) TYPE c.\nENDCLASS.\n",
        "FORM f USING abap_true TYPE c.\nENDFORM.\n",
        "DATA(abap_true) = '-'.\n",
        "READ TABLE lt INDEX 1 INTO FINAL(ABAP_FALSE).\n",
        "SELECT SINGLE x FROM t INTO @DATA(abap_true).\n",
        "DEFINE decl.\n  DATA &1 TYPE c.\nEND-OF-DEFINITION.\n",
    ] {
        let (before, after) = behind(context);
        no(
            R18,
            &before,
            &after,
            ("=", 1 + context.matches(" = ").count()),
            "condition 9",
        );
    }
}

#[test]
fn fix_018_rejects_wrong_reports_and_results() {
    let src = format!("{A}( exp = abap_true act = lv ).\n");
    let with_msg = format!("{A}( exp = abap_true act = lv msg = 'm' ).\n");
    let exporting = format!("{A}( EXPORTING exp = abap_true act = lv ).\n");
    let upper = "CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = ABAP_TRUE ACT = LV ).\n".to_string();
    let cases: Vec<(&String, &str, At, &str)> = vec![
        // The other method; another letter case.
        (
            &src,
            "cl_abap_unit_assert=>assert_false( lv ).\n",
            ("=", 1),
            "method name",
        ),
        (
            &src,
            "cl_abap_unit_assert=>ASSERT_TRUE( lv ).\n",
            ("=", 1),
            "method name",
        ),
        (
            &src,
            "cl_abap_unit_assert=>Assert_True( lv ).\n",
            ("=", 1),
            "method name",
        ),
        // `act =` kept although alone; removed although `msg` stays;
        // removed with `EXPORTING`.
        (
            &src,
            "cl_abap_unit_assert=>assert_true( act = lv ).\n",
            ("abap_true", 0),
            "the bracket must hold",
        ),
        (
            &with_msg,
            "cl_abap_unit_assert=>assert_true( lv msg = 'm' ).\n",
            ("=", 1),
            "the bracket must hold",
        ),
        (
            &exporting,
            "cl_abap_unit_assert=>assert_true( EXPORTING lv ).\n",
            ("=", 1),
            "the bracket must hold",
        ),
        // `EXPORTING` dropped; `msg` dropped or moved; `exp` kept.
        (
            &exporting,
            "cl_abap_unit_assert=>assert_true( lv ).\n",
            ("=", 1),
            "the bracket must hold",
        ),
        (
            &with_msg,
            "cl_abap_unit_assert=>assert_true( act = lv ).\n",
            ("'m'", 0),
            "the bracket must hold",
        ),
        (
            &with_msg,
            "cl_abap_unit_assert=>assert_true( msg = 'm' act = lv ).\n",
            ("'m'", 0),
            "the bracket must hold",
        ),
        (
            &with_msg,
            "cl_abap_unit_assert=>assert_true( exp = abap_true act = lv msg = 'm' ).\n",
            ("assert_equals", 0),
            "the bracket must hold",
        ),
    ];
    for (before, after, to, why) in cases {
        no(R18, before, after, to, why);
    }
    // ABAP Cleaner's lower case for the class name.
    let plan = move |s: &Step| {
        vec![planned(
            R18,
            s,
            "cl_abap_unit_assert=>ASSERT_TRUE( LV ).\n",
            0..find(s, "=", 1) + 1,
            method(s),
        )]
    };
    rejected_for(&run(R18, &upper, plan), R18, "in front of the method name");
    // The anchor is not M.
    let plan = move |s: &Step| {
        let m = method(s);
        let open = m + 1;
        vec![planned(
            R18,
            s,
            "cl_abap_unit_assert=>assert_true( lv ).\n",
            m..find(s, "=", 1) + 1,
            open,
        )]
    };
    rejected_for(&run(R18, &src, plan), R18, "anchor");
}

// ---- ABAP-FIX-019 -------------------------------------------------------------

#[test]
fn fix_019_examples_pass() {
    let cases: [(&str, &str, At); 6] = [
        (
            "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            ("sy-subrc", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 ).\n",
            ("sy-subrc", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 msg = 'not found' ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 msg = 'not found' ).\n",
            ("sy-subrc", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            ("0", 0),
        ),
        (
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 quit = if_abap_unit_constant=>quit-no ).\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING quit = if_abap_unit_constant=>quit-no ).\n",
            ("0", 0),
        ),
        (
            "CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = 16 ACT = SY-SUBRC ).\n",
            "CL_ABAP_UNIT_ASSERT=>ASSERT_SUBRC( EXP = 16 ).\n",
            ("SY-SUBRC", 0),
        ),
    ];
    for (before, after, to) in cases {
        ok(R19, before, after, to);
    }
}

#[test]
fn fix_019_accepts_the_other_forms() {
    let s = "cl_abap_unit_assert=>assert_subrc";
    let cases: [(String, String, At); 10] = [
        // `exp = 0` behind `act`, with `msg`; `exp` stays for other numbers,
        // also with leading zeros and at the top of the range of `i`.
        (
            format!("{A}( act = sy-subrc exp = 0 msg = lv_msg ).\n"),
            format!("{s}( msg = lv_msg ).\n"),
            ("0", 0),
        ),
        (
            format!("{A}( exp = 00 act = sy-subrc ).\n"),
            format!("{s}( exp = 00 ).\n"),
            ("sy-subrc", 0),
        ),
        (
            format!("{A}( exp = 2147483647 act = sy-subrc ).\n"),
            format!("{s}( exp = 2147483647 ).\n"),
            ("sy-subrc", 0),
        ),
        // `msg`, `level` and `quit` as constants and data objects, fallible
        // ones included.
        (
            format!(
                "{A}( exp = 1 act = sy-subrc msg = 'not found' level = if_aunit_constants=>critical quit = if_aunit_constants=>no ).\n"
            ),
            format!(
                "{s}( exp = 1 msg = 'not found' level = if_aunit_constants=>critical quit = if_aunit_constants=>no ).\n"
            ),
            ("sy-subrc", 0),
        ),
        (
            format!("{A}( msg = <ls_case>-text exp = 4 act = sy-subrc ).\n"),
            format!("{s}( msg = <ls_case>-text exp = 4 ).\n"),
            ("sy-subrc", 0),
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc msg = TEXT-001 ).\n"),
            format!("{s}( msg = TEXT-001 ).\n"),
            ("sy-subrc", 0),
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc msg = |no entry| ).\n"),
            format!("{s}( msg = |no entry| ).\n"),
            ("sy-subrc", 0),
        ),
        // Letter case of `sy-subrc` and M; escaped names.
        (
            "cl_abap_unit_assert=>Assert_Equals( !exp = 4 !act = Sy-Subrc ).\n".into(),
            format!("{s}( !exp = 4 ).\n"),
            ("Sy-Subrc", 0),
        ),
        // Comments outside the removed tokens; a pragma in the tail.
        (
            format!("{A}( exp = 4 \" not found\n    act = sy-subrc ) ##NEEDED.\n"),
            format!("{s}( exp = 4 \" not found\n    ) ##NEEDED.\n"),
            ("sy-subrc", 0),
        ),
        (
            format!(
                "CLASS ltc IMPLEMENTATION.\n  METHOD t.\n    {A}( exp = 0 act = sy-subrc ).\n  ENDMETHOD.\nENDCLASS.\n"
            ),
            format!(
                "CLASS ltc IMPLEMENTATION.\n  METHOD t.\n    {s}( ).\n  ENDMETHOD.\nENDCLASS.\n"
            ),
            ("sy-subrc", 0),
        ),
    ];
    for (before, after, to) in &cases {
        ok(R19, before, after, *to);
    }
}

#[test]
fn fix_019_rejects_what_the_specification_does_not_rewrite() {
    let s = "cl_abap_unit_assert=>assert_subrc";
    let cases: Vec<(String, String, At, &str)> = vec![
        // The specification's "Not rewritten".
        (
            format!("{A}( act = sy-subrc exp = lc_not_found ).\n"),
            format!("{s}( exp = lc_not_found ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = 0 msg = get_text( ) ).\n"),
            format!("{s}( msg = get_text( ) ).\n"),
            ("0", 0),
            "condition 7",
        ),
        (
            format!("{A}( act = sy-tabix exp = 1 ).\n"),
            format!("{s}( exp = 1 ).\n"),
            ("sy-tabix", 0),
            "condition 5",
        ),
        (
            format!("{A}( act = lv_subrc exp = 0 ).\n"),
            format!("{s}( ).\n"),
            ("0", 0),
            "condition 5",
        ),
        // Condition 5: `sy-subrc` in another form.
        (
            format!("{A}( act = syst-subrc exp = 0 ).\n"),
            format!("{s}( ).\n"),
            ("0", 0),
            "condition 5",
        ),
        (
            format!("{A}( act = sy-subrc+0(1) exp = 0 ).\n"),
            format!("{s}( ).\n"),
            ("0", 0),
            "condition 5",
        ),
        (
            format!("{A}( act = sy-subrc + 0 exp = 0 ).\n"),
            format!("{s}( ).\n"),
            ("0", 1),
            "condition 5",
        ),
        (
            format!("{A}( act = sy-subrc ##P exp = 4 ).\n"),
            format!("{s}( ##P exp = 4 ).\n"),
            ("sy-subrc", 0),
            "condition 5",
        ),
        // Condition 6: `exp` no number of type `i`.
        (
            format!("{A}( act = sy-subrc exp = sy-subrc ).\n"),
            format!("{s}( exp = sy-subrc ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = '4' ).\n"),
            format!("{s}( exp = '4' ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = -4 ).\n"),
            format!("{s}( exp = -4 ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = 2 * 2 ).\n"),
            format!("{s}( exp = 2 * 2 ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = 2147483648 ).\n"),
            format!("{s}( exp = 2147483648 ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = 000000000099999999999 ).\n"),
            format!("{s}( exp = 000000000099999999999 ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        (
            format!("{A}( act = sy-subrc exp = abap_true ).\n"),
            format!("{s}( exp = abap_true ).\n"),
            ("sy-subrc", 0),
            "condition 6",
        ),
        // Condition 7: a call or an expression in `msg`, `level`, `quit`.
        (
            format!("{A}( exp = 4 act = sy-subrc msg = |rc {{ sy-subrc }}| ).\n"),
            format!("{s}( exp = 4 msg = |rc {{ sy-subrc }}| ).\n"),
            ("sy-subrc", 0),
            "condition 7",
        ),
        (
            format!("{A}( exp = 4 act = sy-subrc msg = lv_a && lv_b ).\n"),
            format!("{s}( exp = 4 msg = lv_a && lv_b ).\n"),
            ("sy-subrc", 0),
            "condition 7",
        ),
        (
            format!("{A}( exp = 4 act = sy-subrc level = lo->level( ) ).\n"),
            format!("{s}( exp = 4 level = lo->level( ) ).\n"),
            ("sy-subrc", 0),
            "condition 7",
        ),
        (
            format!("{A}( exp = 4 act = sy-subrc quit = lt_quit[ 1 ] ).\n"),
            format!("{s}( exp = 4 quit = lt_quit[ 1 ] ).\n"),
            ("sy-subrc", 0),
            "condition 7",
        ),
        // Condition 4: other parameters.
        (
            format!("{A}( exp = 0 act = sy-subrc tol = 1 ).\n"),
            format!("{s}( tol = 1 ).\n"),
            ("sy-subrc", 0),
            "condition 4",
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc symsg = ls_msg ).\n"),
            format!("{s}( symsg = ls_msg ).\n"),
            ("sy-subrc", 0),
            "condition 4",
        ),
        (
            format!("{A}( act = sy-subrc ).\n"),
            format!("{s}( ).\n"),
            ("sy-subrc", 0),
            "condition 4",
        ),
        // Conditions 1 to 3.
        (
            format!("lv_failed = {A}( exp = 0 act = sy-subrc ).\n"),
            format!("lv_failed = {s}( ).\n"),
            ("sy-subrc", 0),
            "condition 1",
        ),
        (
            "zcl_assert=>assert_equals( exp = 0 act = sy-subrc ).\n".into(),
            "zcl_assert=>assert_subrc( ).\n".into(),
            ("sy-subrc", 0),
            "condition 1",
        ),
        (
            format!("CALL METHOD {A} EXPORTING exp = 0 act = sy-subrc.\n"),
            format!("CALL METHOD {s}.\n"),
            ("sy-subrc", 0),
            "condition 1",
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc msg = : 'a', 'b' ).\n"),
            format!("{s}( msg = : 'a', 'b' ).\n"),
            ("sy-subrc", 0),
            "condition 2",
        ),
        (
            format!("{A}( EXPORTING exp = 0 act = sy-subrc RECEIVING assertion_failed = lv_f ).\n"),
            format!("{s}( RECEIVING assertion_failed = lv_f ).\n"),
            ("sy-subrc", 0),
            "condition 3",
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc !exp = 0 ).\n"),
            format!("{s}( !exp = 0 ).\n"),
            ("sy-subrc", 0),
            "condition 3",
        ),
        // Condition 8: a comment on a removed token; `)` glued to the last.
        (
            format!("{A}( exp = 0 \" ok\n    act = sy-subrc ).\n"),
            format!("{s}( \" ok\n    ).\n"),
            ("sy-subrc", 0),
            "condition 8",
        ),
        (
            format!("{A}( exp = 4\n* found\n    act = sy-subrc ).\n"),
            format!("{s}( exp = 4\n* found\n    ).\n"),
            ("sy-subrc", 0),
            "condition 8",
        ),
        (
            format!("{A}( exp = 4 act = sy-subrc \" rc\n    ).\n"),
            format!("{s}( exp = 4 \" rc\n    ).\n"),
            ("sy-subrc", 0),
            "condition 8",
        ),
        (
            format!("{A}( exp = 0 act = sy-subrc).\n"),
            format!("{s}( ).\n"),
            ("sy-subrc", 0),
            "condition 8",
        ),
        // Condition 9.
        (
            format!(
                "CLASS cl_abap_unit_assert DEFINITION FINAL.\nENDCLASS.\n{A}( exp = 0 act = sy-subrc ).\n"
            ),
            format!("CLASS cl_abap_unit_assert DEFINITION FINAL.\nENDCLASS.\n{s}( ).\n"),
            ("sy-subrc", 0),
            "condition 9",
        ),
        // ABAP-FIX-018's statements.
        (
            format!("{A}( exp = abap_true act = lv_flag ).\n"),
            format!("{s}( ).\n"),
            ("lv_flag", 0),
            "condition 5",
        ),
    ];
    for (before, after, to, why) in &cases {
        no(R19, before, after, *to, why);
    }
    // And the other way round.
    no(
        R18,
        &format!("{A}( exp = 0 act = sy-subrc ).\n"),
        "cl_abap_unit_assert=>assert_true( sy-subrc ).\n",
        ("=", 1),
        "condition 5",
    );
}

#[test]
fn fix_019_rejects_wrong_reports_and_results() {
    let zero = format!("{A}( exp = 0 act = sy-subrc ).\n");
    let four = format!("{A}( act = sy-subrc exp = 4 ).\n");
    let quit = format!("{A}( EXPORTING act = sy-subrc exp = 0 quit = lv_q ).\n");
    let exporting = format!("{A}( EXPORTING act = sy-subrc exp = 0 ).\n");
    let cases: Vec<(&String, &str, At, &str)> = vec![
        // Another method or letter case.
        (
            &zero,
            "cl_abap_unit_assert=>assert_return_code( ).\n",
            ("sy-subrc", 0),
            "method name",
        ),
        (
            &zero,
            "cl_abap_unit_assert=>ASSERT_SUBRC( ).\n",
            ("sy-subrc", 0),
            "method name",
        ),
        // `exp = 0` kept; `exp = 4` removed; the short form; `act` kept.
        (
            &zero,
            "cl_abap_unit_assert=>assert_subrc( exp = 0 ).\n",
            ("sy-subrc", 0),
            "the bracket must hold",
        ),
        (
            &four,
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            ("4", 0),
            "the bracket must hold",
        ),
        (
            &four,
            "cl_abap_unit_assert=>assert_subrc( 4 ).\n",
            ("4", 0),
            "the bracket must hold",
        ),
        (
            &four,
            "cl_abap_unit_assert=>assert_subrc( act = sy-subrc exp = 4 ).\n",
            ("assert_equals", 0),
            "the bracket must hold",
        ),
        // ABAP Cleaner's `EXPORTING` without parameters; `EXPORTING`
        // dropped although `quit` stays.
        (
            &exporting,
            "cl_abap_unit_assert=>assert_subrc( EXPORTING ).\n",
            ("0", 0),
            "the bracket must hold",
        ),
        (
            &quit,
            "cl_abap_unit_assert=>assert_subrc( quit = lv_q ).\n",
            ("0", 0),
            "the bracket must hold",
        ),
    ];
    for (before, after, to, why) in cases {
        no(R19, before, after, to, why);
    }
    // The anchor is not M; two edits, the second one anchored at `act`.
    let plan = move |s: &Step| {
        let m = method(s);
        vec![planned(
            R19,
            s,
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            m..find(s, "sy-subrc", 0) + 1,
            find(s, "sy-subrc", 0),
        )]
    };
    rejected_for(&run(R19, &zero, plan), R19, "anchor");
    let plan = move |s: &Step| {
        let m = method(s);
        let act = find(s, "act", 0);
        vec![
            edit(R19, m, m..m + 1, vec![new("assert_subrc", true)]),
            edit(R19, act, act..act + 3, vec![]),
        ]
    };
    rejected_for(
        &run(R19, &format!("{A}( exp = 4 act = sy-subrc ).\n"), plan),
        R19,
        "anchor",
    );
}
