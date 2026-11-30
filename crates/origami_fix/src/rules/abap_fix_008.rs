//! ABAP-FIX-008: no `EXPORTING` in a call that only passes inputs
//! (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-008";

/// The first words of the statements in scope besides those of "Logical
/// regions".
const EXTRA_SCOPE: &[&str] = &["CASE", "MESSAGE", "WRITE"];
/// Operators in front of the bracket of a constructor expression.
const CONSTRUCTORS: &[&str] = &[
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
];
/// The additions that follow `EXPORTING` in a call.
const OTHER_ADDITIONS: &[&str] = &["IMPORTING", "CHANGING", "RECEIVING", "EXCEPTIONS"];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits = Vec::new();
    for stmt in &step.statements {
        // a verbatim token never belongs to a rewritten statement
        if !terms.in_scope_with(stmt, EXTRA_SCOPE) || stmt.clone().any(|i| terms.kind(i) == OPAQUE)
        {
            continue;
        }
        for e in stmt.start + 2..stmt.end.saturating_sub(2) {
            if call_of_inputs(&terms, e) {
                edits.push(Edit {
                    rule: ID,
                    anchor: TokenIndex(e as u32),
                    range: e..e + 1,
                    with: Vec::new(),
                });
            }
        }
    }
    edits
}

/// Whether the token `e` is an `EXPORTING` that the rule removes.
fn call_of_inputs(terms: &Terms, e: usize) -> bool {
    // 2
    if !terms.free_is(e, "EXPORTING") || terms.glued(e) {
        return false;
    }
    // 3
    let b = e - 1;
    if terms.kind(b) != LPAREN || !terms.glued(b) || terms.kind(b - 1) != WORD {
        return false;
    }
    let h = b - 1;
    if terms
        .prev(h)
        .is_some_and(|p| CONSTRUCTORS.iter().any(|w| terms.free_is(p, w)))
    {
        return false;
    }
    // 4
    if terms.kind(e + 1) != WORD || terms.glued(e + 1) || !terms.free_is(e + 2, "=") {
        return false;
    }
    // 5
    let Some(close) = terms.matching_close(b) else {
        return false;
    };
    let mut j = b + 1;
    while j < close {
        if terms.nested_open(j) {
            j = terms.skip_nested(j, close);
            continue;
        }
        if OTHER_ADDITIONS.iter().any(|w| terms.free_is(j, w)) {
            return false;
        }
        // any other free EXPORTING, a parameter named `exporting` included
        if j != e && terms.free_is(j, "EXPORTING") {
            return false;
        }
        j += 1;
    }
    // 6
    !(terms.has_trailing_comment(e) && terms.has_trailing_comment(b))
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    const ONE: &[&str] = &["EXPORTING → "];

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "lo_obj->m( EXPORTING a = 1 ).\n",
            "lo_obj->m( a = 1 ).\n",
            ONE,
        );
        case(
            "x = get( EXPORTING a = get( EXPORTING b = 1 ) ).\n",
            "x = get( a = get( b = 1 ) ).\n",
            &["EXPORTING → ", "EXPORTING → "],
        );
        case(
            "CALL METHOD lo_obj->m( EXPORTING a = 1 ).\n",
            "CALL METHOD lo_obj->m( a = 1 ).\n",
            ONE,
        );
        case(
            "lo_obj->m( EXPORTING a = n( IMPORTING b = c ) ).\n",
            "lo_obj->m( a = n( IMPORTING b = c ) ).\n",
            ONE,
        );
        case(
            "lo_obj->m(\n  EXPORTING\n    iv_a = 1\n    iv_b = 2 ).\n",
            "lo_obj->m(\n\n    iv_a = 1\n    iv_b = 2 ).\n",
            ONE,
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("lo_obj->m( EXPORTING a = 1 IMPORTING b = c ).\n");
        none("CALL METHOD lo_obj->m EXPORTING a = 1.\n");
        none("lo_obj = NEW cl_x( EXPORTING a = 1 ).\n");
        none("lo_obj->m( ##PRAGMA EXPORTING a = 1 ).\n");
        none("lo_obj->m( EXPORTING importing = 1 ).\n");
        none("lo_obj->m( EXPORTING exporting = 1 ).\n");
        none("my_macro lo_obj->m( EXPORTING a = 1 ).\n");
    }

    #[test]
    fn other_additions_in_the_same_bracket() {
        none("lo->m( EXPORTING a = 1 CHANGING b = c ).\n");
        none("lo->m( EXPORTING a = 1 RECEIVING r = c ).\n");
        none("lo->m( EXPORTING a = 1 EXCEPTIONS error = 1 ).\n");
        none("lo->m( EXPORTING a = 1 exporting = 2 IMPORTING b = c ).\n");
        // any other EXPORTING, a parameter named exporting included
        none("lo->m( EXPORTING a = 1 EXPORTING b = 2 ).\n");
        none("lo->m( EXPORTING exporting = 1 ).\n");
        none("lo->m( EXPORTING a = 1 exporting = 2 ).\n");
        // the other addition belongs to a nested call
        case(
            "lo->m( EXPORTING a = n( EXPORTING b = 1 IMPORTING c = d ) ).\n",
            "lo->m( a = n( EXPORTING b = 1 IMPORTING c = d ) ).\n",
            ONE,
        );
        // a plain bracket is not skipped
        none("lo->m( EXPORTING a = ( 1 + 2 ) IMPORTING b = c ).\n");
    }

    #[test]
    fn every_call_is_checked_on_its_own_level() {
        case(
            "a( EXPORTING p = b( IMPORTING q = r ) ).\n",
            "a( p = b( IMPORTING q = r ) ).\n",
            ONE,
        );
        case(
            "a( EXPORTING p = b( EXPORTING q = 1 ) IMPORTING r = s ).\n",
            "a( EXPORTING p = b( q = 1 ) IMPORTING r = s ).\n",
            ONE,
        );
        case(
            "lo->m( EXPORTING a = 1 )->n( EXPORTING b = 2 ).\n",
            "lo->m( a = 1 )->n( b = 2 ).\n",
            &["EXPORTING → ", "EXPORTING → "],
        );
    }

    #[test]
    fn constructor_expressions() {
        none("lo = NEW cl_x( EXPORTING a = 1 ).\n");
        none("lo = NEW #( EXPORTING a = 1 ).\n");
        // the constructor word is the previous neighbour of H, pragmas skipped
        none("lo = NEW ##P cl_x( EXPORTING a = 1 ).\n");
        none("lo = VALUE ##P #( EXPORTING a = 1 ).\n");
        // a statement that starts with NEW or with a pragma is out of scope
        none("NEW cl_x( )->m( EXPORTING a = 1 ).\n");
        none("##P lo->m( EXPORTING a = 1 ).\n");
        none("RAISE EXCEPTION NEW cx_x( EXPORTING a = 1 ).\n");
        none("x = VALUE #( EXPORTING a = 1 ).\n");
        none("x = CONV cl_x( EXPORTING a = 1 ).\n");
        none("x = CORRESPONDING #( EXPORTING a = 1 ).\n");
        none("x = CAST cl_x( EXPORTING a = 1 ).\n");
        none("x = REF #( EXPORTING a = 1 ).\n");
        none("x = EXACT #( EXPORTING a = 1 ).\n");
        none("x = REDUCE #( EXPORTING a = 1 ).\n");
        none("x = FILTER #( EXPORTING a = 1 ).\n");
        none("x = COND #( EXPORTING a = 1 ).\n");
        none("x = SWITCH #( EXPORTING a = 1 ).\n");
        none("x = new cl_x( exporting a = 1 ).\n");
        // a call that starts with NEW: H is the method
        case(
            "x = NEW cl_x( )->m( EXPORTING a = 1 ).\n",
            "x = NEW cl_x( )->m( a = 1 ).\n",
            ONE,
        );
        // a constructor in an argument of a call
        case(
            "lo->m( EXPORTING a = NEW cl_x( EXPORTING b = 1 ) ).\n",
            "lo->m( a = NEW cl_x( EXPORTING b = 1 ) ).\n",
            ONE,
        );
    }

    #[test]
    fn the_statements_in_scope() {
        for (before, after) in [
            (
                "IF lo->m( EXPORTING a = 1 ) = abap_true.\nENDIF.\n",
                "IF lo->m( a = 1 ) = abap_true.\nENDIF.\n",
            ),
            (
                "CASE lo->m( EXPORTING a = 1 ).\nENDCASE.\n",
                "CASE lo->m( a = 1 ).\nENDCASE.\n",
            ),
            (
                "MESSAGE lo->m( EXPORTING a = 1 ) TYPE 'I'.\n",
                "MESSAGE lo->m( a = 1 ) TYPE 'I'.\n",
            ),
            (
                "WRITE lo->m( EXPORTING a = 1 ).\n",
                "WRITE lo->m( a = 1 ).\n",
            ),
            ("x = lo->m( EXPORTING a = 1 ).\n", "x = lo->m( a = 1 ).\n"),
            (
                "DATA(x) = lo->m( EXPORTING a = 1 ).\n",
                "DATA(x) = lo->m( a = 1 ).\n",
            ),
            ("m( EXPORTING a = 1 ).\n", "m( a = 1 ).\n"),
            ("zcl_c=>m( EXPORTING a = 1 ).\n", "zcl_c=>m( a = 1 ).\n"),
            (
                "RETURN lo->m( EXPORTING a = 1 ).\n",
                "RETURN lo->m( a = 1 ).\n",
            ),
        ] {
            case(before, after, ONE);
        }
        // a keyword statement that is not in the list, a macro call
        none("DATA x TYPE i VALUE lo->m( EXPORTING a = 1 ).\n");
        none("PERFORM f USING lo->m( EXPORTING a = 1 ).\n");
        none("DEFINE m.\n  lo->m( EXPORTING &1 = &2 ).\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn exporting_without_a_bracket_or_a_parameter_after_it() {
        none("CALL FUNCTION 'F' EXPORTING a = 1.\n");
        none("CREATE OBJECT lo EXPORTING a = 1.\n");
        none("RAISE EXCEPTION TYPE cx_x EXPORTING a = 1.\n");
        none("RAISE EVENT e EXPORTING a = 1.\n");
        none("CALL BADI lo->m EXPORTING a = 1.\n");
        // glued to the bracket
        none("lo->m(EXPORTING a = 1 ).\n");
        // condition 4: a parameter and = must follow
        none("lo->m( EXPORTING ).\n");
        none("lo->m( EXPORTING a ).\n");
        none("lo->m( EXPORTING a b = 1 ).\n");
        none("lo->m( EXPORTING a= 1 ).\n");
        // a parenthesis that is no call bracket
        none("lv_x = ( EXPORTING a = 1 ).\n");
        // a blank in front of the bracket
        none("lo->m ( EXPORTING a = 1 ).\n");
    }

    #[test]
    fn pragmas_around_exporting() {
        none("lo->m( ##P EXPORTING a = 1 ).\n");
        none("lo->m( EXPORTING ##P a = 1 ).\n");
        // a pragma elsewhere in the bracket does not matter
        case(
            "lo->m( EXPORTING a = 1 ##P ).\n",
            "lo->m( a = 1 ##P ).\n",
            ONE,
        );
    }

    #[test]
    fn comments() {
        // a comment after EXPORTING trails the bracket
        case(
            "lo->m( EXPORTING \" c\n  a = 1 ).\n",
            "lo->m( \" c\n  a = 1 ).\n",
            ONE,
        );
        // a comment line before EXPORTING leads the parameter
        case(
            "lo->m(\n  \" c\n  EXPORTING a = 1 ).\n",
            "lo->m(\n  \" c\n  a = 1 ).\n",
            ONE,
        );
        // the bracket has a comment too: two end-of-line comments would meet
        none("lo->m( \" one\n  EXPORTING \" two\n  a = 1 ).\n");
        // the bracket's comment alone is fine
        case(
            "lo->m( \" one\n  EXPORTING a = 1 ).\n",
            "lo->m( \" one\n  a = 1 ).\n",
            ONE,
        );
    }

    #[test]
    fn several_statements() {
        case(
            "lo->a( EXPORTING x = 1 ).\nlo->b( EXPORTING x = 1 IMPORTING y = z ).\nlo->c( EXPORTING x = 1 ).\n",
            "lo->a( x = 1 ).\nlo->b( EXPORTING x = 1 IMPORTING y = z ).\nlo->c( x = 1 ).\n",
            &["EXPORTING → ", "EXPORTING → "],
        );
    }

    #[test]
    fn it_works_on_the_output_of_abap_fix_004() {
        testing::together(
            &["ABAP-FIX-004", "ABAP-FIX-008"],
            None,
            "MOVE get( EXPORTING a = 1 ) TO b.\n",
            "b = get( a = 1 ).\n",
        );
    }
}
