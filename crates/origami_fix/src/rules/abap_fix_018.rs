//! ABAP-FIX-018: `assert_true` and `assert_false` instead of `assert_equals`
//! (docs/REWRITES.md). Proof basis: released SAP class.

use super::assert_call;
use super::shared::inline_declaration;
use super::structure_level::lead;
use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use std::ops::Range;

const ID: &str = "ABAP-FIX-018";

/// The lead words of the statements that declare a name (condition 9).
const DECLARING: &[&str] = &[
    "DATA",
    "CLASS-DATA",
    "CONSTANTS",
    "STATICS",
    "TYPES",
    "RANGES",
    "TABLES",
    "NODES",
    "PARAMETERS",
    "SELECT-OPTIONS",
    "ALIASES",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "FORM",
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let edits: Vec<Edit> = step
        .statements
        .iter()
        .filter_map(|stmt| edit(&terms, stmt))
        .collect();
    // 8 and 9 read the whole file; only a file with a candidate needs them
    if edits.is_empty()
        || assert_call::defines_assert_class(step, &terms)
        || declares_constant_or_defines_macro(step, &terms)
    {
        return Vec::new();
    }
    edits
}

/// Conditions 1 to 7 for the statement `stmt`.
fn edit(terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1 to 3
    let call = assert_call::call(terms, stmt)?;
    // 4
    if !assert_call::five_names(&call) {
        return None;
    }
    let exp = call.param("exp")?;
    let act = call.param("act")?;
    // 5
    let value = &exp.a.value;
    if value.len() != 1
        || !(terms.free_is(value.start, "abap_true") || terms.free_is(value.start, "abap_false"))
    {
        return None;
    }
    let new = if terms.text(value.start).eq_ignore_ascii_case("abap_true") {
        "assert_true"
    } else {
        "assert_false"
    };
    // 6
    if !actual_is_named_data_object(terms, &act.a.value) {
        return None;
    }
    // After
    let mut removed: Vec<usize> = exp.a.tokens().collect();
    if call.params.len() == 2 && call.exporting.is_none() {
        removed.extend(act.a.name..act.a.value.start);
    }
    // 7
    let name = assert_call::new_name(terms, &call, new);
    assert_call::edit(ID, terms, &call, name, removed)
}

/// Condition 6: the value of `act`.
fn actual_is_named_data_object(terms: &Terms, v: &Range<usize>) -> bool {
    if !super::shared::is_data_object(terms, v) || !terms.is_name(v.start) {
        return false;
    }
    let head = terms.text(v.start);
    if head.starts_with('<') {
        return false;
    }
    let variable = super::shared::variable_name(head);
    if variable.eq_ignore_ascii_case("sy") || variable.eq_ignore_ascii_case("syst") {
        return false;
    }
    // a dereference, an offset, a length
    if terms.kind(v.end - 1) == RPAREN {
        return false;
    }
    !v.clone().any(|i| {
        (terms.kind(i) == SELECTOR
            && terms.text(i) == "->"
            && i + 1 < v.end
            && terms.text(i + 1).starts_with('*'))
            || (terms.kind(i) == WORD && terms.text(i).contains('+'))
    })
}

/// Condition 9: a statement declares `abap_true` or `abap_false`, or the
/// file holds a `DEFINE` statement.
fn declares_constant_or_defines_macro(step: &Step, terms: &Terms) -> bool {
    step.statements.iter().any(|stmt| {
        let lead = lead(step, stmt);
        if lead.as_deref() == Some("DEFINE") {
            return true;
        }
        let declaring = lead.as_deref().is_some_and(|l| DECLARING.contains(&l));
        stmt.clone().any(|i| {
            if terms.kind(i) != WORD {
                return false;
            }
            let text = terms.text(i);
            let text = text.strip_prefix('!').unwrap_or(text);
            if !(text.eq_ignore_ascii_case("abap_true") || text.eq_ignore_ascii_case("abap_false"))
            {
                return false;
            }
            let inline =
                i >= stmt.start + 2 && inline_declaration(terms, i - 2, stmt.end) == Some(i + 2);
            let after_value = i > stmt.start
                && terms.kind(i - 1) == WORD
                && (terms.text(i - 1).eq_ignore_ascii_case("VALUE")
                    || terms.text(i - 1).eq_ignore_ascii_case("DEFAULT"));
            inline || (declaring && !after_value)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ).\n",
            "cl_abap_unit_assert=>assert_true( lv_is_json ).\n",
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = ls_result-valid exp = abap_false msg = 'must be invalid' ).\n",
            "cl_abap_unit_assert=>assert_false( act = ls_result-valid msg = 'must be invalid' ).\n",
            &[
                "assert_equals ( act = ls_result-valid exp = abap_false → +assert_false ( act = ls_result-valid",
            ],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = lv_flag ).\n",
            "cl_abap_unit_assert=>assert_true( EXPORTING act = lv_flag ).\n",
            &["assert_equals ( EXPORTING exp = abap_true → +assert_true ( EXPORTING"],
        );
        case(
            "CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = ABAP_FALSE ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).\n",
            "CL_ABAP_UNIT_ASSERT=>ASSERT_FALSE( ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).\n",
            &["ASSERT_EQUALS ( EXP = ABAP_FALSE → +ASSERT_FALSE ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = lo_cut->mv_done \" after run\n                                            exp = abap_true ).\n",
            "cl_abap_unit_assert=>assert_true( lo_cut->mv_done \" after run\n                                            ).\n",
            &[
                "assert_equals ( act = lo_cut -> mv_done exp = abap_true → +assert_true ( lo_cut -> mv_done",
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lo_cut->is_valid( ) ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = <lv_flag> ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = sy-batch ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flags+1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag tol = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_undefined act = lv_flag ).\n");
        none("lv_failed = cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag ).\n");
        none(
            "cl_abap_unit_assert=>assert_equals(\n*   act = lv_old\n    exp = abap_true act = lv_flag ).\n",
        );
    }

    #[test]
    fn condition_1_a_standalone_call() {
        case(
            "CL_ABAP_UNIT_ASSERT=>Assert_Equals( exp = ABAP_TRUE act = a ).\n",
            "CL_ABAP_UNIT_ASSERT=>assert_true( a ).\n",
            &["Assert_Equals ( exp = ABAP_TRUE act = → +assert_true ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ) ##NEEDED.\n",
            "cl_abap_unit_assert=>assert_true( a ) ##NEEDED.\n",
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a )->m( ).\n");
        none("CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING exp = abap_true act = a.\n");
        none("cl_abap_unit_assert=>assert_equals(exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( ).\n");
        none("##P cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\n");
        none("lo_assert->assert_equals( exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals_float( exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_that( exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals ( exp = abap_true act = a ).\n");
        none("zcl_assert=>assert_equals( exp = abap_true act = a ).\n");
    }

    #[test]
    fn condition_2_no_chain() {
        none("cl_abap_unit_assert=>assert_equals: ( exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ), foo.\n");
    }

    #[test]
    fn condition_3_the_parameter_list() {
        // a name twice, also with and without the exclamation mark
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a act = b ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a !act = b ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true exp = abap_true act = a ).\n");
        // other additions
        none(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a EXPORTING msg = 'x' ).\n",
        );
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a IMPORTING r = x ).\n");
        none(
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = a CHANGING c = y ).\n",
        );
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a RECEIVING r = y ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a EXCEPTIONS x = 1 ).\n");
        // not an assignment list
        none("cl_abap_unit_assert=>assert_equals( a exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( EXPORTING ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act ).\n");
        // an exclamation mark in front of a name
        case(
            "cl_abap_unit_assert=>assert_equals( !exp = abap_true !act = a ).\n",
            "cl_abap_unit_assert=>assert_true( a ).\n",
            &["assert_equals ( !exp = abap_true !act = → +assert_true ("],
        );
    }

    #[test]
    fn condition_4_the_five_names() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a msg = 'm' level = l quit = q ).\n",
            "cl_abap_unit_assert=>assert_true( act = a msg = 'm' level = l quit = q ).\n",
            &["assert_equals ( exp = abap_true → +assert_true ("],
        );
        none(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ignore_hash_sequence = abap_true ).\n",
        );
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a tol = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = a symsg = x ).\n");
        // exp and act must both be passed
        none("cl_abap_unit_assert=>assert_equals( act = a msg = 'm' ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true msg = 'm' ).\n");
    }

    #[test]
    fn condition_5_the_value_of_exp() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_false act = a ).\n",
            "cl_abap_unit_assert=>assert_false( a ).\n",
            &["assert_equals ( exp = abap_false act = → +assert_false ("],
        );
        none("cl_abap_unit_assert=>assert_equals( exp = space act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = ' ' act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 'X' act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = lv_exp act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true && 'x' act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = zcl_c=>abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true( ) act = a ).\n");
    }

    #[test]
    fn condition_6_the_value_of_act() {
        // data objects: a variable, a component, an attribute, a static one
        for act in [
            "lv_flag",
            "ls_result-valid",
            "lo_cut->mv_done",
            "lo_cut->ms_s-flag",
            "zcl_c=>gv_flag",
            "me->mv_flag",
            "abap_true",
            "sy_flag",
        ] {
            case(
                &format!("cl_abap_unit_assert=>assert_equals( exp = abap_true act = {act} ).\n"),
                &format!("cl_abap_unit_assert=>assert_true( {act} ).\n"),
                &["assert_equals ( exp = abap_true act = → +assert_true ("],
            );
        }
        // a call, an expression, a table expression, a constructor
        for act in [
            "lo_cut->is_valid( )",
            "is_valid( )",
            "lt_t[ 1 ]-flag",
            "xsdbool( a = b )",
            "boolc( a = b )",
            "COND abap_bool( WHEN a = b THEN abap_true )",
            "a && b",
            "|{ a }|",
            "NEW zcl_x( )",
            "VALUE #( )",
        ] {
            none(&format!(
                "cl_abap_unit_assert=>assert_equals( exp = abap_true act = {act} ).\n"
            ));
        }
        // a field symbol, also with a component
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = <lv_flag> ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = <ls_line>-flag ).\n");
        // a dereference
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lr->* ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lr->*-flag ).\n");
        // an offset, a length
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_x+1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_x+1(1) ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_x(1) ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_x+lv_off ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = ls_s-c+2 ).\n");
        // a literal
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = 'X' ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = -1 ).\n");
        // a system field, any case, also the long name
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = sy-batch ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = SY-BATCH ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = syst-batch ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act = sy ).\n");
    }

    #[test]
    fn condition_7_comments_and_glue() {
        // a comment line on a removed token
        none("cl_abap_unit_assert=>assert_equals(\n*  c\n  exp = abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a\n*  c\n  exp = abap_true ).\n");
        // an end-of-line comment on a removed token
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true \" c\n  act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = \" c\n  abap_true act = a ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = \" c\n  a exp = abap_true ).\n");
        none("cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true \" c\n  act = a ).\n");
        // a comment on the method name
        none("cl_abap_unit_assert=>assert_equals \" c\n( exp = abap_true act = a ).\n");
        // a comment on a kept token stays
        case(
            "cl_abap_unit_assert=>assert_equals( act = a \" c\n  exp = abap_true ).\n",
            "cl_abap_unit_assert=>assert_true( a \" c\n  ).\n",
            &["assert_equals ( act = a exp = abap_true → +assert_true ( a"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( \" c\n  exp = abap_true act = a ).\n",
            "cl_abap_unit_assert=>assert_true( \" c\n  a ).\n",
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true\n  act = a\n*  c\n  msg = 'm' ).\n",
            "cl_abap_unit_assert=>assert_true(\n  act = a\n*  c\n  msg = 'm' ).\n",
            &["assert_equals ( exp = abap_true → +assert_true ("],
        );
        // the token after a run of removed tokens is glued
        none("cl_abap_unit_assert=>assert_equals( act = a exp = abap_true).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = abap_true act =a ).\n");
    }

    #[test]
    fn the_order_of_the_parameters() {
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'm' exp = abap_true act = a ).\n",
            "cl_abap_unit_assert=>assert_true( msg = 'm' act = a ).\n",
            &["assert_equals ( msg = 'm' exp = abap_true → +assert_true ( msg = 'm'"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = a msg = 'm' exp = abap_true ).\n",
            "cl_abap_unit_assert=>assert_true( act = a msg = 'm' ).\n",
            &[
                "assert_equals ( act = a msg = 'm' exp = abap_true → +assert_true ( act = a msg = 'm'",
            ],
        );
        // two parameters and EXPORTING: act stays
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = a exp = abap_false ).\n",
            "cl_abap_unit_assert=>assert_false( EXPORTING act = a ).\n",
            &[
                "assert_equals ( EXPORTING act = a exp = abap_false → +assert_false ( EXPORTING act = a",
            ],
        );
    }

    #[test]
    fn condition_8_a_local_class_of_the_name() {
        let call = "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\n";
        for class in [
            "CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS.\n",
            "CLASS CL_ABAP_UNIT_ASSERT IMPLEMENTATION.\nENDCLASS.\n",
            "CLASS cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS: cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "##NEEDED CLASS cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS ##X cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS: ##X cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS cl_abap_unit_assert DEFINITION FINAL FOR TESTING.\nENDCLASS.\n",
        ] {
            none(&format!("{class}{call}"));
            none(&format!("{call}{class}"));
        }
        // another class, a class named elsewhere in a statement
        case(
            &format!("CLASS ltc_x DEFINITION.\nENDCLASS.\n{call}"),
            "CLASS ltc_x DEFINITION.\nENDCLASS.\ncl_abap_unit_assert=>assert_true( a ).\n",
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
        case(
            &format!("CLASS ltc_x DEFINITION FRIENDS cl_abap_unit_assert.\nENDCLASS.\n{call}"),
            "CLASS ltc_x DEFINITION FRIENDS cl_abap_unit_assert.\nENDCLASS.\ncl_abap_unit_assert=>assert_true( a ).\n",
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
    }

    #[test]
    fn condition_9_declared_names_and_macros() {
        let call = "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\n";
        let rewritten = "cl_abap_unit_assert=>assert_true( a ).\n";
        // declarations of either name, in front of or behind the call
        for decl in [
            "CONSTANTS abap_true TYPE abap_bool VALUE '-'.",
            "CONSTANTS ABAP_FALSE TYPE abap_bool VALUE '-'.",
            "DATA abap_true TYPE abap_bool.",
            "DATA: lv TYPE i, abap_false TYPE abap_bool.",
            "DATA: BEGIN OF abap_true, a TYPE i, END OF abap_true.",
            "CLASS-DATA abap_true TYPE abap_bool.",
            "STATICS abap_true TYPE abap_bool.",
            "TYPES abap_true TYPE i.",
            "TYPES: BEGIN OF abap_false, a TYPE i, END OF abap_false.",
            "RANGES abap_true FOR lv.",
            "TABLES abap_true.",
            "NODES abap_true.",
            "PARAMETERS abap_true TYPE c.",
            "SELECT-OPTIONS abap_true FOR lv.",
            "ALIASES abap_true FOR if_x~abap_true.",
            "METHODS m IMPORTING !abap_true TYPE c.",
            "METHODS m IMPORTING abap_true TYPE c.",
            "METHODS m RETURNING VALUE(abap_false) TYPE c.",
            "CLASS-METHODS m IMPORTING abap_true TYPE c.",
            "EVENTS e EXPORTING VALUE(abap_true) TYPE c.",
            "CLASS-EVENTS e EXPORTING VALUE(abap_true) TYPE c.",
            "FORM f USING abap_true.\nENDFORM.",
            "DATA(abap_true) = 1.",
            "FINAL(abap_false) = 1.",
            "lv = VALUE #( ( DATA(abap_true) ) ).",
            "DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.",
        ] {
            none(&format!("{decl}\n{call}"));
            none(&format!("{call}{decl}\n"));
        }
        // uses that declare nothing
        for use_ in [
            "DATA lv TYPE abap_bool VALUE abap_true.",
            "DATA lv TYPE abap_bool VALUE abap_false.",
            "METHODS m IMPORTING iv TYPE abap_bool DEFAULT abap_false.",
            "CONSTANTS c TYPE abap_bool VALUE ABAP_TRUE.",
            "lv = abap_true.",
            "IF lv = abap_true.\nENDIF.",
            "m( abap_true ).",
            "DATA(lv) = abap_true.",
        ] {
            case(
                &format!("{use_}\n{call}"),
                &format!("{use_}\n{rewritten}"),
                &["assert_equals ( exp = abap_true act = → +assert_true ("],
            );
        }
        // a macro call, without DEFINE in the file, is no definition
        case(
            &format!("my_macro abap_true.\n{call}"),
            &format!("my_macro abap_true.\n{rewritten}"),
            &["assert_equals ( exp = abap_true act = → +assert_true ("],
        );
    }

    #[test]
    fn several_statements_and_idempotence() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\ncl_abap_unit_assert=>assert_equals( act = b exp = abap_false msg = 'x' ).\ncl_abap_unit_assert=>assert_equals( exp = abap_true act = c->d( ) ).\n",
            "cl_abap_unit_assert=>assert_true( a ).\ncl_abap_unit_assert=>assert_false( act = b msg = 'x' ).\ncl_abap_unit_assert=>assert_equals( exp = abap_true act = c->d( ) ).\n",
            &[
                "assert_equals ( exp = abap_true act = → +assert_true (",
                "assert_equals ( act = b exp = abap_false → +assert_false ( act = b",
            ],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        use crate::Release;
        let r = Some(Release::new(7, 58));
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-018"],
            r,
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = a ).\n",
            "cl_abap_unit_assert=>assert_true( a ).\n",
        );
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-018"],
            r,
            "CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING exp = abap_true act = a.\n",
            "cl_abap_unit_assert=>assert_true( EXPORTING act = a ).\n",
        );
        testing::together(
            &["ABAP-FIX-017", "ABAP-FIX-018"],
            r,
            "cl_abap_unit_assert=>assert_equals( act = a exp = abap_true msg = 'm' ).\n",
            "cl_abap_unit_assert=>assert_true( act = a msg = 'm' ).\n",
        );
    }
}
