//! ABAP-FIX-017: expectation in front of the actual value in
//! `cl_abap_unit_assert` calls (docs/REWRITES.md).

use super::shared::{assignment_list, commute, tail_start};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-017";

/// The methods and their lead parameters, in the order of the table.
const METHODS: &[(&[&str], &[&str])] = &[
    (
        &[
            "assert_equals",
            "assert_equals_float",
            "assert_differs",
            "assert_char_cp",
            "assert_char_np",
        ],
        &["exp", "act"],
    ),
    (
        &["assert_that", "assume_that"],
        &["exp", "act", "act_as_text"],
    ),
    (&["assert_number_between"], &["lower", "upper", "number"]),
    (
        &["assert_text_matches", "assert_text_not_matches"],
        &["pattern", "text"],
    ),
    (
        &["assert_table_contains", "assert_table_not_contains"],
        &["line", "table"],
    ),
    (
        &["assert_subrc", "assert_return_code", "assume_return_code"],
        &["exp", "act"],
    ),
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(&terms, stmt))
        .collect()
}

fn edit(terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    let s = stmt.start;
    if stmt.len() < 6
        || terms.kind(s) != WORD
        || !terms.text(s).eq_ignore_ascii_case("cl_abap_unit_assert")
        || terms.kind(s + 1) != SELECTOR
        || terms.text(s + 1) != "=>"
        || !terms.glued(s + 1)
        || terms.kind(s + 2) != WORD
        || !terms.glued(s + 2)
        || terms.kind(s + 3) != LPAREN
        || !terms.glued(s + 3)
    {
        return None;
    }
    let lead_names = METHODS
        .iter()
        .find(|(names, _)| {
            names
                .iter()
                .any(|n| terms.text(s + 2).eq_ignore_ascii_case(n))
        })?
        .1;
    let open = s + 3;
    let tail = tail_start(terms, stmt);
    let close = tail.checked_sub(1)?;
    if terms.kind(close) != RPAREN
        || terms.matching_close(open) != Some(close)
        || open + 1 >= close
        || terms.glued(open + 1)
    {
        return None;
    }
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let first = if terms.free_is(open + 1, "EXPORTING") {
        open + 2
    } else {
        open + 1
    };
    let params = assignment_list(terms, first..close)?;
    if terms.at_depth_0(open + 1..close).into_iter().any(|i| {
        i >= first
            && [
                "EXPORTING",
                "IMPORTING",
                "CHANGING",
                "RECEIVING",
                "EXCEPTIONS",
            ]
            .iter()
            .any(|w| terms.free_is(i, w))
    }) {
        return None;
    }
    let names: Vec<String> = params
        .iter()
        .map(|p| terms.text(p.name).to_ascii_lowercase())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    // 4
    let mut order: Vec<usize> = lead_names
        .iter()
        .filter_map(|l| names.iter().position(|n| n == l))
        .collect();
    let others: Vec<usize> = (0..params.len()).filter(|k| !order.contains(k)).collect();
    order.extend(others);
    let moved: Vec<usize> = (0..order.len()).filter(|&k| order[k] != k).collect();
    let (p, q) = (*moved.first()?, *moved.last()?);
    // 5
    let mut new_pos = vec![0; params.len()];
    for (at, &k) in order.iter().enumerate() {
        new_pos[k] = at;
    }
    for a in 0..params.len() {
        for b in a + 1..params.len() {
            if new_pos[a] > new_pos[b] && !commute(terms, &params[a].value, &params[b].value) {
                return None;
            }
        }
    }
    // 6
    let range = params[p].name..params[q].value.end;
    if range
        .clone()
        .any(|i| terms.kind(i) == PRAGMA || terms.has_leading_comment(i))
    {
        return None;
    }
    let with: Vec<Item> = order[p..=q]
        .iter()
        .flat_map(|&k| params[k].tokens())
        .map(|i| Item::Kept {
            token: TokenIndex(i as u32),
            glued: terms.glued(i),
        })
        .collect();
    // a comment at the end of the line must not be followed by a glued token
    let last = with.last().and_then(Item::kept)?;
    if terms.has_trailing_comment(last) && terms.glued(range.end) {
        return None;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(range.start as u32),
        range,
        with,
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
            "cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count ).\n",
            &["act = lv_count exp = 3 → exp = 3 act = lv_count"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'wrong total' exp = 5 act = lo_cut->sum( ) ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 5 act = lo_cut->sum( ) msg = 'wrong total' ).\n",
            &[
                "msg = 'wrong total' exp = 5 act = lo_cut -> sum ( ) → exp = 5 act = lo_cut -> sum ( ) msg = 'wrong total'",
            ],
        );
        case(
            "cl_abap_unit_assert=>assert_number_between( number = lv_n upper = 10 lower = 5 ).\n",
            "cl_abap_unit_assert=>assert_number_between( lower = 5 upper = 10 number = lv_n ).\n",
            &["number = lv_n upper = 10 lower = 5 → lower = 5 upper = 10 number = lv_n"],
        );
        case(
            "cl_abap_unit_assert=>assert_subrc( act = lv_rc exp = 4 ).\n",
            "cl_abap_unit_assert=>assert_subrc( exp = 4 act = lv_rc ).\n",
            &["act = lv_rc exp = 4 → exp = 4 act = lv_rc"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = <ls_line>-amount exp = lv_total ).\n",
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = lv_total act = <ls_line>-amount ).\n",
            &["act = <ls_line>-amount exp = lv_total → exp = lv_total act = <ls_line>-amount"],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( act = lv_a \" actual\n  exp = 1 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = lv_a \" actual\n  ).\n",
            &["act = lv_a exp = 1 → exp = 1 act = lv_a"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("cl_abap_unit_assert=>assert_equals( act = lo_cut->get_total( ) exp = lv_total ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = <ls_a>-x exp = lr_b->y ).\n");
        none("cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count msg = 'm' ).\n");
        none(
            "cl_abap_unit_assert=>assert_equals(\n*   msg = 'old message'\n    act = lv_count exp = 3 ).\n",
        );
        none("lo_assert->assert_equals( act = lv_count exp = 3 ).\n");
    }

    #[test]
    fn the_methods_and_their_lead_parameters() {
        for (method, before, after) in [
            ("assert_equals_float", "act = a exp = b", "exp = b act = a"),
            ("assert_differs", "act = a exp = b", "exp = b act = a"),
            ("assert_char_cp", "act = a exp = b", "exp = b act = a"),
            ("assert_char_np", "act = a exp = b", "exp = b act = a"),
            ("assert_that", "act = a exp = b", "exp = b act = a"),
            (
                "assume_that",
                "act_as_text = c act = a exp = b",
                "exp = b act = a act_as_text = c",
            ),
            (
                "assert_text_matches",
                "text = a pattern = b",
                "pattern = b text = a",
            ),
            (
                "assert_text_not_matches",
                "text = a pattern = b",
                "pattern = b text = a",
            ),
            (
                "assert_table_contains",
                "table = a line = b",
                "line = b table = a",
            ),
            (
                "assert_table_not_contains",
                "table = a line = b",
                "line = b table = a",
            ),
            ("assert_return_code", "act = a exp = b", "exp = b act = a"),
            ("assume_return_code", "act = a exp = b", "exp = b act = a"),
            ("ASSERT_EQUALS", "act = a exp = b", "exp = b act = a"),
        ] {
            let m = format!("cl_abap_unit_assert=>{method}");
            case(
                &format!("{m}( {before} ).\n"),
                &format!("{m}( {after} ).\n"),
                &[&format!("{before} → {after}")],
            );
        }
        none("cl_abap_unit_assert=>assert_true( act = a ).\n");
        none("cl_abap_unit_assert=>fail( msg = 'x' ).\n");
        none("cl_abap_unit_assert=>assert_subrc( ).\n");
        none("cl_abap_unit_assert=>assert_equals( ).\n");
        // a lead parameter that the call does not pass
        none("cl_abap_unit_assert=>assert_equals( act = a ).\n");
        case(
            "CL_ABAP_UNIT_ASSERT=>assert_equals( msg = 'm' act = a ).\n",
            "CL_ABAP_UNIT_ASSERT=>assert_equals( act = a msg = 'm' ).\n",
            &["msg = 'm' act = a → act = a msg = 'm'"],
        );
    }

    #[test]
    fn the_call_must_be_the_statement() {
        // after the bracket only the tail and the period
        none("lv_x = cl_abap_unit_assert=>assert_equals( act = a exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a exp = 1 )->m( ).\n");
        none("CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING act = a exp = 1.\n");
        none("cl_abap_unit_assert=>assert_equals( act = a exp = 1 ), foo.\n");
        none("cl_abap_unit_assert=>assert_equals: ( act = a exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals(act = a exp = 1 ).\n");
        case(
            "cl_abap_unit_assert=>assert_equals( act = a exp = 1 ) ##NEEDED.\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = a ) ##NEEDED.\n",
            &["act = a exp = 1 → exp = 1 act = a"],
        );
        // a pragma in front, a macro call
        none("##P cl_abap_unit_assert=>assert_equals( act = a exp = 1 ).\n");
        none("my_macro cl_abap_unit_assert=>assert_equals( act = a exp = 1 ).\n");
    }

    #[test]
    fn the_parameter_list() {
        // a parameter twice, other additions, no assignment list
        none("cl_abap_unit_assert=>assert_equals( act = a act = b exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a exp = 1 EXPORTING msg = 'x' ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a exp = 1 IMPORTING r = x ).\n");
        none("cl_abap_unit_assert=>assert_equals( EXPORTING act = a exp = 1 CHANGING c = y ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a exp ).\n");
        none("cl_abap_unit_assert=>assert_equals( a act = a exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( EXPORTING ).\n");
        // a nested call has its own additions
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'm' act = lo->get( IMPORTING e = x ) exp = 1 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = lo->get( IMPORTING e = x ) msg = 'm' ).\n",
            &[
                "msg = 'm' act = lo -> get ( IMPORTING e = x ) exp = 1 → exp = 1 act = lo -> get ( IMPORTING e = x ) msg = 'm'",
            ],
        );
    }

    #[test]
    fn commuting_actual_parameters() {
        // a constant commutes with everything
        case(
            "cl_abap_unit_assert=>assert_equals( act = lo->get( ) exp = 3 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 3 act = lo->get( ) ).\n",
            &["act = lo -> get ( ) exp = 3 → exp = 3 act = lo -> get ( )"],
        );
        // two data objects, one of them not fallible
        case(
            "cl_abap_unit_assert=>assert_equals( act = lr_a->x exp = lv_b ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = lv_b act = lr_a->x ).\n",
            &["act = lr_a -> x exp = lv_b → exp = lv_b act = lr_a -> x"],
        );
        none("cl_abap_unit_assert=>assert_equals( act = lr_a->x exp = lr_b->y ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = lv_a+2(1) exp = lv_b+1 ).\n");
        // field symbols with one variable name and nothing else fallible
        case(
            "cl_abap_unit_assert=>assert_equals( act = <ls>-a exp = <ls>-b ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = <ls>-b act = <ls>-a ).\n",
            &["act = <ls>-a exp = <ls>-b → exp = <ls>-b act = <ls>-a"],
        );
        none("cl_abap_unit_assert=>assert_equals( act = <ls>-a exp = <lt>-b ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = <ls>-a exp = <ls>-b+1 ).\n");
        // a call and a variable, a table expression
        none("cl_abap_unit_assert=>assert_equals( act = lo->get( ) exp = lv_total ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = lt_tab[ 1 ] exp = lv_total ).\n");
        // a pair whose order stays does not matter
        case(
            "cl_abap_unit_assert=>assert_equals( exp = lv_b act = lr_a->x msg = lo->msg( ) ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = lv_b act = lr_a->x msg = lo->msg( ) ).\n",
            &[],
        );
        // static attributes count as data objects
        case(
            "cl_abap_unit_assert=>assert_equals( act = lv_a exp = zcl_c=>c_max ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = zcl_c=>c_max act = lv_a ).\n",
            &["act = lv_a exp = zcl_c => c_max → exp = zcl_c => c_max act = lv_a"],
        );
    }

    #[test]
    fn comments_and_pragmas_in_the_range() {
        none("cl_abap_unit_assert=>assert_equals( act = a\n*  msg = 'x'\n  exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = a ##P exp = 1 ).\n");
        none("cl_abap_unit_assert=>assert_equals( act = ##P a exp = 1 ).\n");
        // a comment lines in front of the range or behind it stays out
        case(
            "cl_abap_unit_assert=>assert_equals(\n*  msg = 'x'\n  exp = 1 act = a msg = 'y' ).\n",
            "cl_abap_unit_assert=>assert_equals(\n*  msg = 'x'\n  exp = 1 act = a msg = 'y' ).\n",
            &[],
        );
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'x' exp = 1 act = a\n*  msg2 = 'y'\n  ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = a msg = 'x'\n*  msg2 = 'y'\n  ).\n",
            &["msg = 'x' exp = 1 act = a → exp = 1 act = a msg = 'x'"],
        );
        // an end-of-line comment moves with its parameter
        case(
            "cl_abap_unit_assert=>assert_equals( msg = 'x' \" why\n  exp = 1 act = a ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = a msg = 'x' \" why\n  ).\n",
            &["msg = 'x' exp = 1 act = a → exp = 1 act = a msg = 'x'"],
        );
        // an end-of-line comment that would stand in front of a glued token
        none("cl_abap_unit_assert=>assert_equals( act = a \" c\n  exp = 1).\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        use crate::Release;
        let r = Some(Release::new(7, 58));
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-017"],
            r,
            "cl_abap_unit_assert=>assert_equals( EXPORTING act = a exp = 1 ).\n",
            "cl_abap_unit_assert=>assert_equals( exp = 1 act = a ).\n",
        );
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-017"],
            r,
            "CALL METHOD cl_abap_unit_assert=>assert_equals EXPORTING act = a exp = 1.\n",
            "cl_abap_unit_assert=>assert_equals( EXPORTING exp = 1 act = a ).\n",
        );
    }
}
