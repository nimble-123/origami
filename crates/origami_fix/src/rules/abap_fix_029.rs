//! ABAP-FIX-029: `RETURN` instead of `EXIT` outside loops (docs/REWRITES.md).

use super::blocks::Blocks;
use super::flow::{has_define, in_cleanup};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-029";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let exits: Vec<usize> = (0..step.statements.len())
        .filter(|&k| {
            let stmt = &step.statements[k];
            // 1
            stmt.len() == 2
                && terms.keyword(stmt).as_deref() == Some("EXIT")
                && terms.kind(stmt.end - 1) == PERIOD
        })
        .collect();
    if exits.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    // 4
    if has_define(&blocks, step.statements.len()) {
        return Vec::new();
    }
    exits
        .into_iter()
        // 2, 3
        .filter(|&k| blocks.procedure(k).is_some() && !blocks.in_loop(k) && !in_cleanup(&blocks, k))
        .map(|k| {
            let exit = step.statements[k].start;
            Edit {
                rule: ID,
                anchor: TokenIndex(exit as u32),
                range: exit..exit + 1,
                with: vec![Item::New {
                    text: "RETURN".to_string(),
                    glued: terms.glued(exit),
                }],
            }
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

    #[test]
    fn the_example_of_the_specification() {
        case(
            "FORM f.\n  DO 3 TIMES.\n    EXIT.\n  ENDDO.\n  EXIT.\nENDFORM.\n",
            "FORM f.\n  DO 3 TIMES.\n    EXIT.\n  ENDDO.\n  RETURN.\nENDFORM.\n",
            &["EXIT → +RETURN"],
        );
    }

    #[test]
    fn the_not_rewritten_example_of_the_specification() {
        none("START-OF-SELECTION.\n  EXIT.\n");
    }

    #[test]
    fn procedures() {
        for (open, close) in [
            ("METHOD m", "ENDMETHOD"),
            ("FORM f", "ENDFORM"),
            ("FUNCTION f", "ENDFUNCTION"),
        ] {
            case(
                &format!("{open}.\n  a = 1.\n  EXIT.\n{close}.\n"),
                &format!("{open}.\n  a = 1.\n  RETURN.\n{close}.\n"),
                &["EXIT → +RETURN"],
            );
        }
        // in blocks that are no loops
        case(
            "METHOD m.\n  IF a = 1.\n    exit.\n  ENDIF.\n  TRY.\n    EXIT.\n  CATCH cx_root.\n  ENDTRY.\nENDMETHOD.\n",
            "METHOD m.\n  IF a = 1.\n    RETURN.\n  ENDIF.\n  TRY.\n    RETURN.\n  CATCH cx_root.\n  ENDTRY.\nENDMETHOD.\n",
            &["exit → +RETURN", "EXIT → +RETURN"],
        );
        case(
            "METHOD m.\n  a = 1.EXIT.\nENDMETHOD.\n",
            "METHOD m.\n  a = 1.RETURN.\nENDMETHOD.\n",
            &["EXIT → +RETURN"],
        );
    }

    #[test]
    fn loops_and_event_blocks() {
        for (open, close) in [
            ("LOOP AT lt INTO ls", "ENDLOOP"),
            ("DO", "ENDDO"),
            ("WHILE a < 3", "ENDWHILE"),
            ("SELECT * FROM t INTO ls", "ENDSELECT"),
        ] {
            none(&format!(
                "METHOD m.\n  {open}.\n    EXIT.\n  {close}.\nENDMETHOD.\n"
            ));
            none(&format!(
                "METHOD m.\n  {open}.\n    IF a = 1.\n      EXIT.\n    ENDIF.\n  {close}.\nENDMETHOD.\n"
            ));
        }
        none("a = 1.\nEXIT.\n");
        none("MODULE m.\n  EXIT.\nENDMODULE.\n");
        none("LOAD-OF-PROGRAM.\n  EXIT.\n");
    }

    #[test]
    fn other_forms_of_exit() {
        none("FORM f.\n  EXIT FROM STEP-LOOP.\nENDFORM.\n");
        none("FORM f.\n  EXIT FROM SQL.\nENDFORM.\n");
        none("FORM f.\n  EXIT ##NEEDED.\nENDFORM.\n");
        none("FORM f.\n  ##NEEDED EXIT.\nENDFORM.\n");
        none("FORM f.\n  EXIT: .\nENDFORM.\n");
        none("FORM f.\n  my_macro EXIT.\nENDFORM.\n");
    }

    #[test]
    fn cleanup_and_define() {
        none("METHOD m.\n  TRY.\n    a = 1.\n  CLEANUP.\n    EXIT.\n  ENDTRY.\nENDMETHOD.\n");
        case(
            "METHOD m.\n  TRY.\n    EXIT.\n  CLEANUP.\n    a = 1.\n  ENDTRY.\nENDMETHOD.\n",
            "METHOD m.\n  TRY.\n    RETURN.\n  CLEANUP.\n    a = 1.\n  ENDTRY.\nENDMETHOD.\n",
            &["EXIT → +RETURN"],
        );
        none("DEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\nFORM f.\n  EXIT.\nENDFORM.\n");
    }

    #[test]
    fn comments() {
        case(
            "FORM f.\n  \" leave\n  EXIT. \" now\nENDFORM.\n",
            "FORM f.\n  \" leave\n  RETURN. \" now\nENDFORM.\n",
            &["EXIT → +RETURN"],
        );
        case(
            "FORM f.\n  EXIT \" now\n  .\nENDFORM.\n",
            "FORM f.\n  RETURN \" now\n  .\nENDFORM.\n",
            &["EXIT → +RETURN"],
        );
    }
}
