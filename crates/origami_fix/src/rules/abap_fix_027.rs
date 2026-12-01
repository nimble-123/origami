//! ABAP-FIX-027: `IF … CONTINUE` instead of `CHECK` in a loop
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::flow::{check_edit, check_negation, in_cleanup};
use super::terms::Terms;
use crate::{Edit, Step};

const ID: &str = "ABAP-FIX-027";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let checks: Vec<usize> = (0..step.statements.len())
        .filter(|&k| terms.keyword(&step.statements[k]).as_deref() == Some("CHECK"))
        .collect();
    if checks.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    checks
        .into_iter()
        .filter_map(|k| {
            let stmt = &step.statements[k];
            // 2, 3
            if !blocks.in_loop(k) || in_cleanup(&blocks, k) {
                return None;
            }
            // 1, 4, 5
            let items = check_negation(step, &terms, stmt)?;
            Some(check_edit(step, &terms, ID, stmt, items, "CONTINUE"))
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

    /// `body` in a loop.
    fn looped(body: &str) -> String {
        format!("LOOP AT lt INTO ls.\n{body}ENDLOOP.\n")
    }

    fn rewritten(body: &str, after: &str, expected: &[&str]) {
        case(&looped(body), &looped(after), expected);
    }

    #[test]
    fn the_examples_of_the_specification() {
        rewritten(
            "CHECK ls_item-active = abap_true.\n",
            "IF ls_item-active <> abap_true. CONTINUE. ENDIF.\n",
            &[
                "CHECK ls_item-active = abap_true . → +IF ls_item-active +<> abap_true . +CONTINUE +. +ENDIF +.",
            ],
        );
        rewritten(
            "CHECK lo_x->is_valid( ls_item ).\n",
            "IF NOT lo_x->is_valid( ls_item ). CONTINUE. ENDIF.\n",
            &[
                "CHECK lo_x -> is_valid ( ls_item ) . → +IF +NOT lo_x -> is_valid ( ls_item ) . +CONTINUE +. +ENDIF +.",
            ],
        );
        rewritten(
            "CHECK lv_object <> 'SICF' AND lv_object <> 'CPUB'.\n",
            "IF NOT ( lv_object <> 'SICF' AND lv_object <> 'CPUB' ). CONTINUE. ENDIF.\n",
            &[
                "CHECK lv_object <> 'SICF' AND lv_object <> 'CPUB' . → +IF +NOT +( lv_object <> 'SICF' AND lv_object <> 'CPUB' +) . +CONTINUE +. +ENDIF +.",
            ],
        );
        rewritten(
            "CHECK ls_item-id NOT IN lt_range.\n",
            "IF ls_item-id IN lt_range. CONTINUE. ENDIF.\n",
            &[
                "CHECK ls_item-id NOT IN lt_range . → +IF ls_item-id IN lt_range . +CONTINUE +. +ENDIF +.",
            ],
        );
        case(
            "LOOP AT lt INTO ls.\nTRY.\n  TRY.\n    lv_x = 1.\n  CLEANUP.\n    CLEAR lv_x.\n  ENDTRY.\n  CHECK lv_x = 1.\nCATCH cx_root.\nENDTRY.\nENDLOOP.\n",
            "LOOP AT lt INTO ls.\nTRY.\n  TRY.\n    lv_x = 1.\n  CLEANUP.\n    CLEAR lv_x.\n  ENDTRY.\n  IF lv_x <> 1. CONTINUE. ENDIF.\nCATCH cx_root.\nENDTRY.\nENDLOOP.\n",
            &["CHECK lv_x = 1 . → +IF lv_x +<> 1 . +CONTINUE +. +ENDIF +."],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(&looped("CHECK.\n"));
        none(&looped("CHECK: lv_a IS BOUND, lv_b IS BOUND.\n"));
        none(&looped("CHECK sel.\n"));
        none(&looped("CHECK lv_x = 1 \" the first\n  AND lv_y = 2.\n"));
    }

    #[test]
    fn every_kind_of_loop_and_nothing_else() {
        for (open, close) in [
            ("LOOP AT lt INTO ls", "ENDLOOP"),
            ("LOOP AT SCREEN", "ENDLOOP"),
            ("DO 3 TIMES", "ENDDO"),
            ("WHILE a < 3", "ENDWHILE"),
            ("SELECT * FROM t INTO ls", "ENDSELECT"),
            ("PROVIDE a FROM t1 INTO ls BETWEEN 1 AND 2", "ENDPROVIDE"),
        ] {
            case(
                &format!("{open}.\nCHECK a = 1.\n{close}.\n"),
                &format!("{open}.\nIF a <> 1. CONTINUE. ENDIF.\n{close}.\n"),
                &["CHECK a = 1 . → +IF a +<> 1 . +CONTINUE +. +ENDIF +."],
            );
        }
        // not in a loop
        none("CHECK a = 1.\n");
        none("METHOD m.\n  CHECK a = 1.\nENDMETHOD.\n");
        none("IF b = 2.\n  CHECK a = 1.\nENDIF.\n");
        // in a loop behind another block
        case(
            "METHOD m.\nDO 2 TIMES.\n  IF b = 2.\n    CHECK a = 1.\n  ENDIF.\nENDDO.\nENDMETHOD.\n",
            "METHOD m.\nDO 2 TIMES.\n  IF b = 2.\n    IF a <> 1. CONTINUE. ENDIF.\n  ENDIF.\nENDDO.\nENDMETHOD.\n",
            &["CHECK a = 1 . → +IF a +<> 1 . +CONTINUE +. +ENDIF +."],
        );
        // an event block
        case(
            "START-OF-SELECTION.\nLOOP AT lt INTO ls.\n  CHECK a = 1.\nENDLOOP.\n",
            "START-OF-SELECTION.\nLOOP AT lt INTO ls.\n  IF a <> 1. CONTINUE. ENDIF.\nENDLOOP.\n",
            &["CHECK a = 1 . → +IF a +<> 1 . +CONTINUE +. +ENDIF +."],
        );
    }

    #[test]
    fn cleanup_blocks() {
        // the CLEANUP of the TRY block around the CHECK
        none(&looped(
            "TRY.\n  a = 1.\nCLEANUP.\n  CHECK b = 1.\nENDTRY.\n",
        ));
        none(&looped(
            "TRY.\n  a = 1.\nCLEANUP.\n  IF c = 1.\n    CHECK b = 1.\n  ENDIF.\nENDTRY.\n",
        ));
        // before the CLEANUP
        case(
            &looped("TRY.\n  CHECK b = 1.\nCLEANUP.\n  a = 1.\nENDTRY.\n"),
            &looped("TRY.\n  IF b <> 1. CONTINUE. ENDIF.\nCLEANUP.\n  a = 1.\nENDTRY.\n"),
            &["CHECK b = 1 . → +IF b +<> 1 . +CONTINUE +. +ENDIF +."],
        );
        // a TRY block that ended in front of the CHECK
        case(
            &looped("TRY.\n  a = 1.\nCLEANUP.\n  a = 2.\nENDTRY.\nCHECK b = 1.\n"),
            &looped("TRY.\n  a = 1.\nCLEANUP.\n  a = 2.\nENDTRY.\nIF b <> 1. CONTINUE. ENDIF.\n"),
            &["CHECK b = 1 . → +IF b +<> 1 . +CONTINUE +. +ENDIF +."],
        );
    }

    #[test]
    fn the_excluded_forms() {
        none(&looped("CHECK SELECT-OPTIONS.\n"));
        none(&looped("check select-options.\n"));
        none(&looped("CHECK a = 1 ##NEEDED.\n"));
        none(&looped("CHECK a = 1, b = 2.\n"));
        none(&looped("CHECK: a = 1.\n"));
        // a data object alone
        none(&looped("CHECK lv_flag.\n"));
        none(&looped("CHECK lo->attr.\n"));
        none(&looped("CHECK 'X'.\n"));
        // not the first word
        none(&looped("my_macro CHECK a = 1.\n"));
        none(&looped("##P CHECK a = 1.\n"));
        none(&looped("check = 1.\n"));
        none("DEFINE m.\n  CHECK &1.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn comments() {
        // in front of CHECK and behind the period
        case(
            &looped("\" skip it\nCHECK a = 1. \" why\n"),
            &looped("\" skip it\nIF a <> 1. \" why\nCONTINUE. ENDIF.\n"),
            &["CHECK a = 1 . → +IF a +<> 1 . +CONTINUE +. +ENDIF +."],
        );
        // inside the statement
        none(&looped("CHECK a = 1 \" c\n  .\n"));
        none(&looped("CHECK \" c\n  a = 1.\n"));
        none(&looped("CHECK a = 1\n  \" c\n  .\n"));
    }

    #[test]
    fn negations_by_line() {
        for (c, n) in [
            ("a IS INITIAL", "a IS NOT INITIAL"),
            ("a IS NOT INITIAL", "a IS INITIAL"),
            ("NOT a IS INITIAL", "a IS INITIAL"),
            ("a BETWEEN 1 AND 5", "a NOT BETWEEN 1 AND 5"),
            ("a < b", "a >= b"),
            ("a CP 'x*'", "a NP 'x*'"),
            ("a = 1 OR b = 2", "NOT ( a = 1 OR b = 2 )"),
            ("a BYTE-CO b", "NOT a BYTE-CO b"),
        ] {
            testing::registered(
                ID,
                &looped(&format!("CHECK {c}.\n")),
                &looped(&format!("IF {n}. CONTINUE. ENDIF.\n")),
            );
        }
    }

    #[test]
    fn layout_and_case() {
        // the new IF takes the flag of CHECK; new words are upper case
        case(
            &looped("a = 1.check b = 2.\n"),
            &looped("a = 1.IF b <> 2. CONTINUE. ENDIF.\n"),
            &["check b = 2 . → +IF b +<> 2 . +CONTINUE +. +ENDIF +."],
        );
        case(
            &looped("check b eq 2.\n"),
            &looped("IF b <> 2. CONTINUE. ENDIF.\n"),
            &["check b eq 2 . → +IF b +<> 2 . +CONTINUE +. +ENDIF +."],
        );
        // two in a row
        case(
            &looped("CHECK a = 1.\nCHECK b = 2.\n"),
            &looped("IF a <> 1. CONTINUE. ENDIF.\nIF b <> 2. CONTINUE. ENDIF.\n"),
            &[
                "CHECK a = 1 . → +IF a +<> 1 . +CONTINUE +. +ENDIF +.",
                "CHECK b = 2 . → +IF b +<> 2 . +CONTINUE +. +ENDIF +.",
            ],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 takes the colon of a chain of one first, 002 the NOT
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-027"],
            None,
            &looped("CHECK: a = 1.\n"),
            &looped("IF a <> 1. CONTINUE. ENDIF.\n"),
        );
        testing::together(
            &["ABAP-FIX-001", "ABAP-FIX-027"],
            None,
            &looped("CHECK a EQ 1.\n"),
            &looped("IF a <> 1. CONTINUE. ENDIF.\n"),
        );
        // the IF they write is written as ABAP-FIX-002 wants it
        testing::together(
            &["ABAP-FIX-002", "ABAP-FIX-027"],
            None,
            &looped("CHECK NOT a IS INITIAL.\n"),
            &looped("IF a IS INITIAL. CONTINUE. ENDIF.\n"),
        );
    }
}
