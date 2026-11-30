//! ABAP-FIX-009: no `!` before parameter names that cannot be ABAP words
//! (docs/REWRITES.md).

use super::structure_level::lead;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-009";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits = Vec::new();
    for stmt in &step.statements {
        if !matches!(
            lead(step, stmt).as_deref(),
            Some("METHODS" | "CLASS-METHODS")
        ) || stmt.clone().any(|i| terms.kind(i) == OPAQUE)
        {
            continue;
        }
        let mut i = stmt.start;
        while i < stmt.end {
            if !candidate(&terms, stmt, i) {
                i += 1;
                continue;
            }
            let end = (i..stmt.end)
                .find(|&k| !candidate(&terms, stmt, k))
                .unwrap_or(stmt.end);
            // a run of two or more has no comment between its candidates
            let between = (i..end).any(|k| {
                (k > i && terms.has_leading_comment(k))
                    || (k + 1 < end && terms.has_trailing_comment(k))
            });
            if !between {
                edits.push(run(step, &terms, i..end));
            }
            i = end;
        }
    }
    edits
}

/// The edit that writes the candidates of `run` without their `!`.
fn run(step: &Step, terms: &Terms, run: Range<usize>) -> Edit {
    let with = run
        .clone()
        .map(|i| Item::New {
            text: terms.text(i)[1..].to_string(),
            glued: step.tokens()[i].glued,
        })
        .collect();
    Edit {
        rule: ID,
        anchor: TokenIndex(run.start as u32),
        range: run,
        with,
    }
}

/// Whether token `w` of `stmt` is a candidate (conditions 2 and 3).
fn candidate(terms: &Terms, stmt: &Range<usize>, w: usize) -> bool {
    // 2
    if terms.kind(w) != WORD {
        return false;
    }
    let Some(name) = terms.text(w).strip_prefix('!') else {
        return false;
    };
    if !name.contains('_')
        || name.eq_ignore_ascii_case("TABLE_LINE")
        || name.eq_ignore_ascii_case("CLASS_CONSTRUCTOR")
    {
        return false;
    }
    // 3
    let typed = terms
        .next(w)
        .is_some_and(|n| terms.free_is(n, "TYPE") || terms.free_is(n, "LIKE"));
    typed || in_event_handler_parameters(terms, stmt, w)
}

/// Whether `w` stands in the parameter list of an event handler: in its
/// chain element `FOR EVENT` and later a free `IMPORTING`, with only words
/// and pragmas between that `IMPORTING` and `w`.
fn in_event_handler_parameters(terms: &Terms, stmt: &Range<usize>, w: usize) -> bool {
    let element = (stmt.start..w)
        .rev()
        .find(|&i| matches!(terms.kind(i), COLON | COMMA))
        .map_or(stmt.start, |i| i + 1);
    let Some(event) = (element..w)
        .find(|&i| terms.free_is(i, "FOR") && i + 1 < w && terms.free_is(i + 1, "EVENT"))
        .map(|i| i + 1)
    else {
        return false;
    };
    let Some(importing) = (event + 1..w)
        .rev()
        .find(|&i| terms.free_is(i, "IMPORTING"))
    else {
        return false;
    };
    (importing + 1..w).all(|i| matches!(terms.kind(i), WORD | PRAGMA))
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
            "METHODS m IMPORTING !iv_a TYPE i !iv_b LIKE iv_a OPTIONAL !text TYPE string.\n",
            "METHODS m IMPORTING iv_a TYPE i iv_b LIKE iv_a OPTIONAL !text TYPE string.\n",
            &["!iv_a → +iv_a", "!iv_b → +iv_b"],
        );
        case(
            "METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING !e_row !e_column !sender.\n",
            "METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING e_row e_column !sender.\n",
            &["!e_row !e_column → +e_row +e_column"],
        );
        case(
            "METHODS: a IMPORTING !iv_a TYPE i, b IMPORTING !iv_b TYPE i.\n",
            "METHODS: a IMPORTING iv_a TYPE i, b IMPORTING iv_b TYPE i.\n",
            &["!iv_a → +iv_a", "!iv_b → +iv_b"],
        );
        case(
            "CLASS-METHODS m IMPORTING !iv_a ##NEEDED TYPE i.\n",
            "CLASS-METHODS m IMPORTING iv_a ##NEEDED TYPE i.\n",
            &["!iv_a → +iv_a"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("METHODS m EXPORTING VALUE(!ev_c) TYPE i.\n");
        none("METHODS m IMPORTING !table_line TYPE i.\n");
        none("METHODS !m_x IMPORTING iv_a TYPE i.\n");
        none("EVENTS e EXPORTING VALUE(!ev_p) TYPE i.\n");
        none("METHODS m FOR MODIFY IMPORTING !it_entities FOR CREATE travel.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // names without an underscore
        none("METHODS m IMPORTING !textid TYPE i !sender TYPE i !text TYPE string.\n");
        // the two names that are ABAP words with an underscore
        none("METHODS m IMPORTING !TABLE_LINE TYPE i !class_constructor TYPE i.\n");
        case(
            "METHODS m IMPORTING !table_line_x TYPE i.\n",
            "METHODS m IMPORTING table_line_x TYPE i.\n",
            &["!table_line_x → +table_line_x"],
        );
        // REFERENCE( ) and VALUE( ), a type name, an exception class
        none("METHODS m IMPORTING REFERENCE(!iv_a) TYPE i.\n");
        none("METHODS m IMPORTING VALUE(!iv_a) TYPE i.\n");
        none("METHODS m IMPORTING iv_a TYPE !ty_a.\n");
        none("METHODS m RAISING !cx_a.\n");
        none("METHODS m IMPORTING !iv_a OPTIONAL.\n");
        // other statements
        none("EVENTS e EXPORTING !ev_a TYPE i.\n");
        none("CLASS-EVENTS e EXPORTING !ev_a TYPE i.\n");
        none("FORM f USING !pv_a TYPE i.\nENDFORM.\n");
        none("DATA !lv_a TYPE i.\n");
        none("my_macro METHODS m IMPORTING !iv_a TYPE i.\n");
        // an event handler without FOR EVENT, with a statement in between
        none("METHODS m FOR TESTING IMPORTING !e_row.\n");
        none("METHODS m IMPORTING !e_row !e_column.\n");
        none("METHODS on_x FOR EVENT x OF y IMPORTING VALUE(a) !e_row.\n");
    }

    #[test]
    fn the_places_of_the_candidates() {
        // a pragma between W and TYPE does not matter
        case(
            "METHODS m IMPORTING !iv_a ##P1 ##P2 LIKE b.\n",
            "METHODS m IMPORTING iv_a ##P1 ##P2 LIKE b.\n",
            &["!iv_a → +iv_a"],
        );
        // the keyword in any case, EXPORTING, CHANGING and RETURNING
        case(
            "methods m exporting !ev_a type i changing !cv_b type i.\n",
            "methods m exporting ev_a type i changing cv_b type i.\n",
            &["!ev_a → +ev_a", "!cv_b → +cv_b"],
        );
        // the escape of the name in a TYPE REF TO is not touched
        case(
            "METHODS m IMPORTING !io_a TYPE REF TO !cl_b.\n",
            "METHODS m IMPORTING io_a TYPE REF TO !cl_b.\n",
            &["!io_a → +io_a"],
        );
        // in an event handler in a chain, the second element has no FOR EVENT
        case(
            "METHODS: a FOR EVENT e OF c IMPORTING !x_y, b IMPORTING !z_w.\n",
            "METHODS: a FOR EVENT e OF c IMPORTING x_y, b IMPORTING !z_w.\n",
            &["!x_y → +x_y"],
        );
        // a pragma between IMPORTING and the name
        case(
            "METHODS a FOR EVENT e OF c IMPORTING ##P !x_y.\n",
            "METHODS a FOR EVENT e OF c IMPORTING ##P x_y.\n",
            &["!x_y → +x_y"],
        );
        // a run in front of TYPE: only the last candidate has TYPE as its neighbour,
        // the first is in the event handler's list
        case(
            "METHODS a FOR EVENT e OF c IMPORTING !x_y !z_w TYPE i.\n",
            "METHODS a FOR EVENT e OF c IMPORTING x_y z_w TYPE i.\n",
            &["!x_y !z_w → +x_y +z_w"],
        );
    }

    #[test]
    fn runs_of_adjacent_names() {
        case(
            "METHODS a FOR EVENT e OF c IMPORTING !a_b !c_d !e_f !g_h.\n",
            "METHODS a FOR EVENT e OF c IMPORTING a_b c_d e_f g_h.\n",
            &["!a_b !c_d !e_f !g_h → +a_b +c_d +e_f +g_h"],
        );
        // a name without an underscore ends the run
        case(
            "METHODS a FOR EVENT e OF c IMPORTING !a_b !c_d !sender !e_f !g_h.\n",
            "METHODS a FOR EVENT e OF c IMPORTING a_b c_d !sender e_f g_h.\n",
            &["!a_b !c_d → +a_b +c_d", "!e_f !g_h → +e_f +g_h"],
        );
        // a pragma ends it too: the ranges of two edits never touch
        case(
            "METHODS a FOR EVENT e OF c IMPORTING !a_b ##P !c_d.\n",
            "METHODS a FOR EVENT e OF c IMPORTING a_b ##P c_d.\n",
            &["!a_b → +a_b", "!c_d → +c_d"],
        );
        // the glued flag of each candidate is kept
        case(
            "METHODS a FOR EVENT e OF c IMPORTING !a_b !c_d.\n",
            "METHODS a FOR EVENT e OF c IMPORTING a_b c_d.\n",
            &["!a_b !c_d → +a_b +c_d"],
        );
    }

    #[test]
    fn comments_in_a_run_and_around_it() {
        // a comment that leads the first and one that trails the last
        case(
            "METHODS a FOR EVENT e OF c IMPORTING\n  \" lead\n  !a_b !c_d \" trail\n  .\n",
            "METHODS a FOR EVENT e OF c IMPORTING\n  \" lead\n  a_b c_d \" trail\n  .\n",
            &["!a_b !c_d → +a_b +c_d"],
        );
        // a comment between the candidates keeps the run as written
        none("METHODS a FOR EVENT e OF c IMPORTING !a_b \" between\n  !c_d.\n");
        none("METHODS a FOR EVENT e OF c IMPORTING !a_b\n  \" between\n  !c_d.\n");
        // a run of one keeps its comments
        case(
            "METHODS m IMPORTING\n  \" lead\n  !iv_a \" trail\n  TYPE i.\n",
            "METHODS m IMPORTING\n  \" lead\n  iv_a \" trail\n  TYPE i.\n",
            &["!iv_a → +iv_a"],
        );
        // a trailing comment of the first candidate in a run of three
        none("METHODS a FOR EVENT e OF c IMPORTING !a_b !c_d \" c\n  !e_f.\n");
    }

    #[test]
    fn several_statements() {
        case(
            "METHODS a IMPORTING !iv_a TYPE i.\nMETHODS b IMPORTING !text TYPE i.\nCLASS-METHODS c IMPORTING !iv_c TYPE i.\n",
            "METHODS a IMPORTING iv_a TYPE i.\nMETHODS b IMPORTING !text TYPE i.\nCLASS-METHODS c IMPORTING iv_c TYPE i.\n",
            &["!iv_a → +iv_a", "!iv_c → +iv_c"],
        );
        case(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING !iv_a TYPE i.\nENDCLASS.\n",
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING iv_a TYPE i.\nENDCLASS.\n",
            &["!iv_a → +iv_a"],
        );
    }

    #[test]
    fn a_chain_of_one_is_left_to_abap_fix_003() {
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-009"],
            None,
            "METHODS: m IMPORTING !iv_a TYPE i.\n",
            "METHODS m IMPORTING iv_a TYPE i.\n",
        );
    }
}
