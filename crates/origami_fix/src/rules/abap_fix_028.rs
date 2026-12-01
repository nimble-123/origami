//! ABAP-FIX-028: `IF … RETURN` instead of `CHECK` in a procedure
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::flow::{check_edit, check_negation, has_define, in_cleanup};
use super::terms::Terms;
use crate::{Edit, Step};

const ID: &str = "ABAP-FIX-028";

/// The lead words of the statements that may stand in front of a `CHECK` at
/// the start of a procedure besides other checks and checkpoints.
const AT_START: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "INCLUDE",
];

/// The lead words of the checks and checkpoints that do not count as P.
const CHECKPOINTS: &[&str] = &["CHECK", "ASSERT", "BREAK-POINT", "LOG-POINT"];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let checks: Vec<usize> = (0..step.statements.len())
        .filter(|&k| terms.keyword(&step.statements[k]).as_deref() == Some("CHECK"))
        .collect();
    if checks.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    // 5
    if has_define(&blocks, step.statements.len()) {
        return Vec::new();
    }
    checks
        .into_iter()
        .filter_map(|k| {
            let stmt = &step.statements[k];
            // 2, 3
            let procedure = blocks.procedure(k)?;
            if blocks.in_loop(k) || in_cleanup(&blocks, k) {
                return None;
            }
            // 4
            let p = (0..k)
                .rev()
                .find(|&j| blocks.lead(j).is_none_or(|w| !CHECKPOINTS.contains(&w)))?;
            if p == procedure || blocks.lead(p).is_some_and(|w| AT_START.contains(&w)) {
                return None;
            }
            // 1, 6
            let items = check_negation(step, &terms, stmt)?;
            Some(check_edit(step, &terms, ID, stmt, items, "RETURN"))
        })
        .collect()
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

    /// `body` in a method.
    fn method(body: &str) -> String {
        format!("METHOD m.\n{body}ENDMETHOD.\n")
    }

    const RETURN: &str = "+RETURN +. +ENDIF +.";

    #[test]
    fn the_examples_of_the_specification() {
        case(
            &method(
                "DATA lv_x TYPE i.\nCHECK iv_a IS NOT INITIAL.\nlv_x = 1.\nCHECK lv_x EQ iv_b.\n",
            ),
            &method(
                "DATA lv_x TYPE i.\nCHECK iv_a IS NOT INITIAL.\nlv_x = 1.\nIF lv_x <> iv_b. RETURN. ENDIF.\n",
            ),
            &[&format!(
                "CHECK lv_x EQ iv_b . → +IF lv_x +<> iv_b . {RETURN}"
            )],
        );
        case(
            &method("CLEAR et_messages.\nCHECK it_booking IS NOT INITIAL.\n"),
            &method("CLEAR et_messages.\nIF it_booking IS INITIAL. RETURN. ENDIF.\n"),
            &[&format!(
                "CHECK it_booking IS NOT INITIAL . → +IF it_booking IS INITIAL . {RETURN}"
            )],
        );
        case(
            &method("DATA(lv_n) = lines( it_items ).\nCHECK lv_n > 0.\n"),
            &method("DATA(lv_n) = lines( it_items ).\nIF lv_n <= 0. RETURN. ENDIF.\n"),
            &[&format!("CHECK lv_n > 0 . → +IF lv_n +<= 0 . {RETURN}")],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(&method(
            "DATA lt_ids TYPE tt_id.\nCHECK it_items IS NOT INITIAL.\n",
        ));
        none("START-OF-SELECTION.\nlv_x = 1.\nCHECK lv_x = 1.\n");
    }

    #[test]
    fn the_start_of_a_procedure() {
        // declarations, other checks and checkpoints in front
        none(&method("CHECK a = 1.\n"));
        none(&method(
            "DATA a TYPE i.\nTYPES t TYPE i.\nCONSTANTS c TYPE i VALUE 1.\nSTATICS s TYPE i.\nFIELD-SYMBOLS <f> TYPE any.\nCHECK a = 1.\n",
        ));
        none(&method("INCLUDE zinc.\nCHECK a = 1.\n"));
        none(&method("CHECK a = 1.\nCHECK b = 1.\n"));
        none(&method(
            "ASSERT a = 1.\nBREAK-POINT.\nLOG-POINT ID zz.\nCHECK b = 1.\n",
        ));
        none(&method(
            "DATA a TYPE i.\nCHECK a = 1.\nASSERT b = 1.\nCHECK c = 1.\n",
        ));
        // any other statement
        let one = "+IF b +<> 1 . +RETURN +. +ENDIF +.";
        case(
            &method("a = 1.\nCHECK b = 1.\n"),
            &method("a = 1.\nIF b <> 1. RETURN. ENDIF.\n"),
            &[&format!("CHECK b = 1 . → {one}")],
        );
        case(
            &method("CLEAR a.\nCHECK b = 1.\n"),
            &method("CLEAR a.\nIF b <> 1. RETURN. ENDIF.\n"),
            &[&format!("CHECK b = 1 . → {one}")],
        );
        case(
            &method("a = 1.\nCHECK b = 1.\nCHECK c = 1.\n"),
            &method("a = 1.\nIF b <> 1. RETURN. ENDIF.\nIF c <> 1. RETURN. ENDIF.\n"),
            &[
                &format!("CHECK b = 1 . → {one}"),
                "CHECK c = 1 . → +IF c +<> 1 . +RETURN +. +ENDIF +.",
            ],
        );
        // an empty statement and a block in front
        case(
            &method("DATA a TYPE i.\n.\nCHECK b = 1.\n"),
            &method("DATA a TYPE i.\n.\nIF b <> 1. RETURN. ENDIF.\n"),
            &[&format!("CHECK b = 1 . → {one}")],
        );
        case(
            &method("IF a = 1.\n  a = 2.\nENDIF.\nCHECK b = 1.\n"),
            &method("IF a = 1.\n  a = 2.\nENDIF.\nIF b <> 1. RETURN. ENDIF.\n"),
            &[&format!("CHECK b = 1 . → {one}")],
        );
        // behind the declarations of another block: a CHECK in an IF
        case(
            &method("DATA a TYPE i.\nIF a = 1.\n  CHECK b = 1.\nENDIF.\n"),
            &method("DATA a TYPE i.\nIF a = 1.\n  IF b <> 1. RETURN. ENDIF.\nENDIF.\n"),
            &[&format!("CHECK b = 1 . → {one}")],
        );
    }

    #[test]
    fn procedures_loops_and_event_blocks() {
        let one = "+IF b +<> 1 . +RETURN +. +ENDIF +.";
        for (open, close) in [("FORM f", "ENDFORM"), ("FUNCTION f", "ENDFUNCTION")] {
            case(
                &format!("{open}.\na = 1.\nCHECK b = 1.\n{close}.\n"),
                &format!("{open}.\na = 1.\nIF b <> 1. RETURN. ENDIF.\n{close}.\n"),
                &[&format!("CHECK b = 1 . → {one}")],
            );
        }
        // loops belong to ABAP-FIX-027
        none(&method(
            "a = 1.\nLOOP AT lt INTO ls.\n  CHECK b = 1.\nENDLOOP.\n",
        ));
        none(&method(
            "a = 1.\nDO 2 TIMES.\n  IF c = 1.\n    CHECK b = 1.\n  ENDIF.\nENDDO.\n",
        ));
        // event blocks and dialog modules
        none("START-OF-SELECTION.\na = 1.\nCHECK b = 1.\n");
        none("MODULE m.\na = 1.\nCHECK b = 1.\nENDMODULE.\n");
        none("a = 1.\nCHECK b = 1.\n");
        // a method inside a class
        case(
            "CLASS c IMPLEMENTATION.\nMETHOD m.\n  a = 1.\n  CHECK b = 1.\nENDMETHOD.\nENDCLASS.\n",
            "CLASS c IMPLEMENTATION.\nMETHOD m.\n  a = 1.\n  IF b <> 1. RETURN. ENDIF.\nENDMETHOD.\nENDCLASS.\n",
            &[&format!("CHECK b = 1 . → {one}")],
        );
    }

    #[test]
    fn cleanup_and_define() {
        none(&method(
            "a = 1.\nTRY.\n  a = 2.\nCLEANUP.\n  CHECK b = 1.\nENDTRY.\n",
        ));
        case(
            &method("a = 1.\nTRY.\n  CHECK b = 1.\nCLEANUP.\n  a = 2.\nENDTRY.\n"),
            &method("a = 1.\nTRY.\n  IF b <> 1. RETURN. ENDIF.\nCLEANUP.\n  a = 2.\nENDTRY.\n"),
            &["CHECK b = 1 . → +IF b +<> 1 . +RETURN +. +ENDIF +."],
        );
        // a macro definition anywhere in the file leaves the whole file
        none(&format!(
            "DEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\n{}",
            method("a = 1.\nCHECK b = 1.\n")
        ));
        none(&format!(
            "{}DEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\n",
            method("a = 1.\nCHECK b = 1.\n")
        ));
    }

    #[test]
    fn the_excluded_forms_of_the_check() {
        none(&method("a = 1.\nCHECK.\n"));
        none(&method("a = 1.\nCHECK SELECT-OPTIONS.\n"));
        none(&method("a = 1.\nCHECK: b = 1, c = 2.\n"));
        none(&method("a = 1.\nCHECK sel.\n"));
        none(&method("a = 1.\nCHECK b = 1 ##NEEDED.\n"));
        none(&method("a = 1.\nCHECK b = 1 \" c\n  AND c = 2.\n"));
    }

    #[test]
    fn interaction_with_the_other_rules() {
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-028"],
            None,
            &method("a = 1.\nCHECK: b = 1.\n"),
            &method("a = 1.\nIF b <> 1. RETURN. ENDIF.\n"),
        );
        testing::together(
            &["ABAP-FIX-002", "ABAP-FIX-028"],
            None,
            &method("a = 1.\nCHECK NOT b IS INITIAL.\n"),
            &method("a = 1.\nIF b IS INITIAL. RETURN. ENDIF.\n"),
        );
    }
}
