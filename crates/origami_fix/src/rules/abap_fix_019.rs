//! ABAP-FIX-019: `assert_subrc` instead of `assert_equals`
//! (docs/REWRITES.md). Proof basis: released SAP class.

use super::assert_call;
use super::shared::{is_constant, is_data_object};
use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use std::ops::Range;

const ID: &str = "ABAP-FIX-019";

/// The largest value of type `i`.
const MAX_I: u64 = 2_147_483_647;

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let edits: Vec<Edit> = step
        .statements
        .iter()
        .filter_map(|stmt| edit(&terms, stmt))
        .collect();
    // 9 reads the whole file; only a file with a candidate needs it
    if edits.is_empty() || assert_call::defines_assert_class(step, &terms) {
        return Vec::new();
    }
    edits
}

/// Conditions 1 to 8 for the statement `stmt`.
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
    let value = &act.a.value;
    if value.len() != 1
        || terms.kind(value.start) != WORD
        || !terms.text(value.start).eq_ignore_ascii_case("sy-subrc")
    {
        return None;
    }
    // 6
    let value = &exp.a.value;
    if value.len() != 1 || !is_number_up_to_max(terms, value.start) {
        return None;
    }
    let exp_is_zero = terms.text(value.start) == "0";
    // 7
    for name in ["msg", "level", "quit"] {
        if let Some(p) = call.param(name)
            && !(is_constant(terms, &p.a.value) || is_data_object(terms, &p.a.value))
        {
            return None;
        }
    }
    // After
    let mut removed: Vec<usize> = act.a.tokens().collect();
    if exp_is_zero {
        removed.extend(exp.a.tokens());
    }
    let left = call.params.len() - 1 - usize::from(exp_is_zero);
    if left == 0 {
        removed.extend(call.exporting);
    }
    // 8
    let name = assert_call::new_name(terms, &call, "assert_subrc");
    assert_call::edit(ID, terms, &call, name, removed)
}

/// Condition 6: the token is a `WORD` of digits only with a value of at
/// most 2147483647.
fn is_number_up_to_max(terms: &Terms, i: usize) -> bool {
    let text = terms.text(i);
    if terms.kind(i) != WORD || text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let digits = text.trim_start_matches('0');
    // korsai-ignore[silent-error]: at most ten digits always fit a u64
    digits.len() <= 10 && digits.parse::<u64>().unwrap_or(0) <= MAX_I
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
            "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            &["assert_equals ( exp = 0 act = sy-subrc → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 ).\n",
            &["assert_equals ( act = sy-subrc → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 msg = 'not found' ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 msg = 'not found' ).\n",
            &["assert_equals ( act = sy-subrc → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            &["assert_equals ( EXPORTING act = sy-subrc exp = 0 → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 quit = if_abap_unit_constant=>quit-no ).\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING quit = if_abap_unit_constant=>quit-no ).\n",
            &["assert_equals ( EXPORTING act = sy-subrc exp = 0 → +assert_subrc ( EXPORTING"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = lc_not_found ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 3000000000 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 0 msg = get_text( ) ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = sy-tabix exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = lv_subrc exp = 0 ).\n");
    }

    #[test]
    fn conditions_1_to_3_are_those_of_abap_fix_018() {
        case(
            "CL_ABAP_UNIT_ASSERT=>Assert_Equals( EXP = 0 ACT = SY-SUBRC ).\n",
            "CL_ABAP_UNIT_ASSERT=>assert_subrc( ).\n",
            &["Assert_Equals ( EXP = 0 ACT = SY-SUBRC → +assert_subrc ("],
        );
        case(
            "CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = 0 ACT = SY-SUBRC ).\n",
            "CL_ABAP_UNIT_ASSERT=>ASSERT_SUBRC( ).\n",
            &["ASSERT_EQUALS ( EXP = 0 ACT = SY-SUBRC → +ASSERT_SUBRC ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ) ##NEEDED.\n",
            "cl_abap_unit_assert=>assert_subrc( ) ##NEEDED.\n",
            &["assert_equals ( exp = 0 act = sy-subrc → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( !exp = 4 !act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( !exp = 4 ).\n",
            &["assert_equals ( !exp = 4 !act = sy-subrc → +assert_subrc ( !exp = 4"],
        );
        none("lv = cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc )->m( ).\n");
        none("CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING exp = 0 act = sy-subrc.\n");
        none("cl_abap_unit_assert=>assert_equals: ( exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ), foo.\n");
        none("cl_abap_unit_assert=>assert_equals(exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc !act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc EXPORTING msg = 'x' ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc IMPORTING r = x ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc CHANGING c = x ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc RECEIVING r = x ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc EXCEPTIONS e = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( 0 act = sy-subrc ).\n");
        none("lo_assert->assert_equals( exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals_float( exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_subrc( exp = 0 act = sy-subrc ).\n");
    }

    #[test]
    fn condition_4_the_five_names() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 4 act = sy-subrc msg = 'm' level = l quit = q ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 msg = 'm' level = l quit = q ).\n",
            &["assert_equals ( exp = 4 act = sy-subrc → +assert_subrc ( exp = 4"],
        );
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc tol = 1 ).\n");
        none(
            "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ignore_hash_sequence = abap_true ).\n",
        );
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc symsg = x ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = sy-subrc msg = 'm' ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 msg = 'm' ).\n");
    }

    #[test]
    fn condition_5_the_value_of_act() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = SY-SUBRC ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 1 ).\n",
            &["assert_equals ( exp = 1 act = SY-SUBRC → +assert_subrc ( exp = 1"],
        );
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-tabix ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = syst-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = lv_rc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc+1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = ls_s-sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = 'sy-subrc' ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = lo->get( ) ).\n");
    }

    #[test]
    fn condition_6_the_value_of_exp() {
        // zero, only the text 0 lets exp go
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 00 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 00 ).\n",
            &["assert_equals ( exp = 00 act = sy-subrc → +assert_subrc ( exp = 00"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 16 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 16 ).\n",
            &["assert_equals ( exp = 16 act = sy-subrc → +assert_subrc ( exp = 16"],
        );
        // the bound of type i
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 2147483647 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 2147483647 ).\n",
            &["assert_equals ( exp = 2147483647 act = sy-subrc → +assert_subrc ( exp = 2147483647"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 0000000000002147483647 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 0000000000002147483647 ).\n",
            &[
                "assert_equals ( exp = 0000000000002147483647 act = sy-subrc → +assert_subrc ( exp = 0000000000002147483647",
            ],
        );
        none("cl_abap_unit_assert=>assert_equals( exp = 2147483648 act = sy-subrc ).\n");
        none(
            "cl_abap_unit_assert=>assert_equals( exp = 99999999999999999999999 act = sy-subrc ).\n",
        );
        none("cl_abap_unit_assert=>assert_equals( exp = -4 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = +4 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = '4' act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = `4` act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = lc_rc act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = sy-subrc act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 1 + 1 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 4a act = sy-subrc ).\n");
    }

    #[test]
    fn condition_7_msg_level_quit() {
        for (name, value) in [
            ("msg", "'m'"),
            ("msg", "lv_msg"),
            ("msg", "lo->mv_msg"),
            ("msg", "|text|"),
            ("level", "if_abap_unit_constant=>severity-low"),
            ("quit", "if_abap_unit_constant=>quit-no"),
            ("quit", "1"),
            ("msg", "<fs>"),
        ] {
            case(
                &format!(
                    "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc {name} = {value} ).\n"
                ),
                &format!("cl_abap_unit_assert=>assert_subrc( {name} = {value} ).\n"),
                &["assert_equals ( exp = 0 act = sy-subrc → +assert_subrc ("],
            );
        }
        for (name, value) in [
            ("msg", "get_text( )"),
            ("msg", "lo->get_text( )"),
            ("msg", "lt_t[ 1 ]"),
            ("msg", "|a { b }|"),
            ("msg", "a && b"),
            ("msg", "lv_a+1(2) && 'x'"),
            ("level", "COND i( WHEN a = b THEN 1 )"),
            ("quit", "lo->q( )"),
        ] {
            none(&format!(
                "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc {name} = {value} ).\n"
            ));
        }
    }

    #[test]
    fn condition_8_comments_and_glue() {
        none("cl_abap_unit_assert=>assert_equals(\n*  c\n  exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 \" c\n  act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc \" c\n  ).\n");
        none("cl_abap_unit_assert=>assert_equals( EXPORTING \" c\n  exp = 0 act = sy-subrc ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = sy-subrc \" c\n  exp = 4 ).\n");
        none("cl_abap_unit_assert=>assert_equals \" c\n( exp = 0 act = sy-subrc ).\n");
        // the comment of a kept parameter stays where it is
        case(
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc\n  exp = 4 \" c\n  ).\n",
            "cl_abap_unit_assert=>assert_subrc(\n  exp = 4 \" c\n  ).\n",
            &["assert_equals ( act = sy-subrc → +assert_subrc ("],
        );
        // the token after a run is glued
        none("cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 4 act = sy-subrc).\n");
        // a glued token behind a kept token is no problem
        case(
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4).\n",
            &["assert_equals ( act = sy-subrc → +assert_subrc ("],
        );
    }

    #[test]
    fn exporting_goes_with_the_last_parameter() {
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = 0 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
            &["assert_equals ( EXPORTING exp = 0 act = sy-subrc → +assert_subrc ("],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = 4 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING exp = 4 ).\n",
            &[
                "assert_equals ( EXPORTING exp = 4 act = sy-subrc → +assert_subrc ( EXPORTING exp = 4",
            ],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = 00 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING exp = 00 ).\n",
            &[
                "assert_equals ( EXPORTING exp = 00 act = sy-subrc → +assert_subrc ( EXPORTING exp = 00",
            ],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING msg = 'm' act = sy-subrc exp = 0 ).\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING msg = 'm' ).\n",
            &[
                "assert_equals ( EXPORTING msg = 'm' act = sy-subrc exp = 0 → +assert_subrc ( EXPORTING msg = 'm'",
            ],
        );
    }

    #[test]
    fn the_order_of_the_parameters() {
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'm' act = sy-subrc exp = 0 level = l ).\n",
            "cl_abap_unit_assert=>assert_subrc( msg = 'm' level = l ).\n",
            &["assert_equals ( msg = 'm' act = sy-subrc exp = 0 → +assert_subrc ( msg = 'm'"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'm' exp = 3 act = sy-subrc ).\n",
            "cl_abap_unit_assert=>assert_subrc( msg = 'm' exp = 3 ).\n",
            &[
                "assert_equals ( msg = 'm' exp = 3 act = sy-subrc → +assert_subrc ( msg = 'm' exp = 3",
            ],
        );
    }

    #[test]
    fn condition_9_a_local_class_of_the_name() {
        let call = "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).\n";
        for class in [
            "CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS.\n",
            "CLASS CL_ABAP_UNIT_ASSERT IMPLEMENTATION.\nENDCLASS.\n",
            "CLASS cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS: cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "##NEEDED CLASS cl_abap_unit_assert DEFINITION DEFERRED.\n",
            "CLASS ##X cl_abap_unit_assert DEFINITION DEFERRED.\n",
        ] {
            none(&format!("{class}{call}"));
            none(&format!("{call}{class}"));
        }
        case(
            &format!("CLASS ltc_x DEFINITION FRIENDS cl_abap_unit_assert.\nENDCLASS.\n{call}"),
            "CLASS ltc_x DEFINITION FRIENDS cl_abap_unit_assert.\nENDCLASS.\ncl_abap_unit_assert=>assert_subrc( ).\n",
            &["assert_equals ( exp = 0 act = sy-subrc → +assert_subrc ("],
        );
        // a declaration of abap_true or a macro does not matter here
        case(
            &format!(
                "CONSTANTS abap_true TYPE c VALUE '-'.\nDEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\n{call}"
            ),
            "CONSTANTS abap_true TYPE c VALUE '-'.\nDEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION.\ncl_abap_unit_assert=>assert_subrc( ).\n",
            &["assert_equals ( exp = 0 act = sy-subrc → +assert_subrc ("],
        );
    }

    #[test]
    fn several_statements() {
        case(
            "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).\ncl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 ).\ncl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\ncl_abap_unit_assert=>assert_subrc( exp = 4 ).\ncl_abap_unit_assert=>assert_equals( exp = abap_true act = a ).\n",
            &[
                "assert_equals ( exp = 0 act = sy-subrc → +assert_subrc (",
                "assert_equals ( act = sy-subrc → +assert_subrc (",
            ],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        use crate::Release;
        let r = Some(Release::new(7, 58));
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-019"],
            r,
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 ).\n",
            "cl_abap_unit_assert=>assert_subrc( ).\n",
        );
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-019"],
            r,
            "CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING act = sy-subrc exp = 4.\n",
            "cl_abap_unit_assert=>assert_subrc( EXPORTING exp = 4 ).\n",
        );
        testing::together(
            &["ABAP-FIX-017", "ABAP-FIX-019"],
            r,
            "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 msg = 'm' ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 msg = 'm' ).\n",
        );
    }
}
