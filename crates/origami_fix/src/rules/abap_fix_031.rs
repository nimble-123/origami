//! ABAP-FIX-031: `IF … RETURN` instead of a long `IF` block at the end of a
//! procedure (docs/REWRITES.md).

use super::end_blocks;
use crate::{Edit, Step};

const ID: &str = "ABAP-FIX-031";

pub fn edits(step: &Step) -> Vec<Edit> {
    end_blocks::edits(step, ID, &["METHOD", "FORM", "FUNCTION"], "RETURN")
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

    /// `n` assignments `<p>1 = 1. … <p>n = 1.`, one per line.
    fn stmts(p: &str, n: usize) -> String {
        (1..=n).map(|k| format!("{p}{k} = 1.\n")).collect()
    }

    /// The description of the opener's edit of `IF c.` with the negation `n`.
    fn opener(c: &str, n: &str) -> String {
        format!("IF {c} . → IF {n} . +RETURN +. +ENDIF +.")
    }

    /// The description of the removed `ENDIF`.
    const CLOSER: &str = "ENDIF . → ";

    fn looped(body: &str) -> String {
        format!("METHOD m.\n{body}ENDMETHOD.\n")
    }

    #[test]
    fn the_example_of_the_specification() {
        case(
            &looped(&format!(
                "lv_count = lv_count + 1.\nIF ls_item-active = abap_true.\n{}ENDIF.\n",
                stmts("h", 8)
            )),
            &looped(&format!(
                "lv_count = lv_count + 1.\nIF ls_item-active <> abap_true. RETURN. ENDIF.\n{}",
                stmts("h", 8)
            )),
            &[
                &opener("ls_item-active = abap_true", "ls_item-active +<> abap_true"),
                CLOSER,
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(&looped(
            "IF ls_item-active = abap_true.\n  process( ls_item ).\nENDIF.\n",
        ));
        none(&looped(&format!(
            "IF ls_item-active = abap_true.\n{}RAISE EXCEPTION NEW cx_failed( ).\nENDIF.\n",
            stmts("h", 8)
        )));
    }

    #[test]
    fn the_threshold_is_two_b_against_a() {
        // A = 16 with B = 8 qualifies, A = 17 does not, B = 9 does
        case(
            &looped(&format!(
                "{}IF a = 1.\n{}ENDIF.\n",
                stmts("o", 6),
                stmts("h", 8)
            )),
            &looped(&format!(
                "{}IF a <> 1. RETURN. ENDIF.\n{}",
                stmts("o", 6),
                stmts("h", 8)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        none(&looped(&format!(
            "{}IF a = 1.\n{}ENDIF.\n",
            stmts("o", 7),
            stmts("h", 8)
        )));
        case(
            &looped(&format!(
                "{}IF a = 1.\n{}ENDIF.\n",
                stmts("o", 7),
                stmts("h", 9)
            )),
            &looped(&format!(
                "{}IF a <> 1. RETURN. ENDIF.\n{}",
                stmts("o", 7),
                stmts("h", 9)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        // fewer than eight statements never qualify
        none(&looped(&format!("IF a = 1.\n{}ENDIF.\n", stmts("h", 7))));
        // nested statements count for B and A
        case(
            &looped(&format!(
                "IF a = 1.\n  IF b = 1.\n{}  ENDIF.\n{}ENDIF.\n",
                stmts("n", 4),
                stmts("h", 3)
            )),
            &looped(&format!(
                "IF a <> 1. RETURN. ENDIF.\n  IF b = 1.\n{}  ENDIF.\n{}",
                stmts("n", 4),
                stmts("h", 3)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
    }

    #[test]
    fn procedures() {
        for (open, close) in [("FORM f", "ENDFORM"), ("FUNCTION f", "ENDFUNCTION")] {
            case(
                &format!("{open}.\nIF b = 1.\n{}ENDIF.\n{close}.\n", stmts("h", 8)),
                &format!(
                    "{open}.\nIF b <> 1. RETURN. ENDIF.\n{}{close}.\n",
                    stmts("h", 8)
                ),
                &[&opener("b = 1", "b +<> 1"), CLOSER],
            );
        }
        // loops, event blocks and dialog modules have another rule or none
        none(&format!(
            "LOOP AT lt INTO ls.\nIF b = 1.\n{}ENDIF.\nENDLOOP.\n",
            stmts("h", 8)
        ));
        none(&format!(
            "START-OF-SELECTION.\nIF b = 1.\n{}ENDIF.\n",
            stmts("h", 8)
        ));
        none(&format!(
            "MODULE m.\nIF b = 1.\n{}ENDIF.\nENDMODULE.\n",
            stmts("h", 8)
        ));
        // a block that ends a TRY block inside the procedure
        none(&format!(
            "METHOD m.\nTRY.\nIF b = 1.\n{}ENDIF.\nCATCH cx_root.\nENDTRY.\nENDMETHOD.\n",
            stmts("h", 8)
        ));
    }

    #[test]
    fn the_end_chain() {
        // I1 holds I2 at its end: both qualify, in one step
        case(
            &looped(&format!(
                "IF a = 1.\n{}IF b = 1.\n{}ENDIF.\nENDIF.\n",
                stmts("x", 2),
                stmts("y", 8)
            )),
            &looped(&format!(
                "IF a <> 1. RETURN. ENDIF.\n{}IF b <> 1. RETURN. ENDIF.\n{}",
                stmts("x", 2),
                stmts("y", 8)
            )),
            &[
                &opener("a = 1", "a +<> 1"),
                &opener("b = 1", "b +<> 1"),
                CLOSER,
                CLOSER,
            ],
        );
        // I2 has too few statements: only I1
        case(
            &looped(&format!(
                "IF a = 1.\n{}IF b = 1.\n{}ENDIF.\nENDIF.\n",
                stmts("x", 9),
                stmts("y", 3)
            )),
            &looped(&format!(
                "IF a <> 1. RETURN. ENDIF.\n{}IF b = 1.\n{}ENDIF.\n",
                stmts("x", 9),
                stmts("y", 3)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        // I1 does not qualify (too small against A): nothing
        none(&looped(&format!(
            "{}IF a = 1.\n{}IF b = 1.\n{}ENDIF.\nENDIF.\n",
            stmts("o", 20),
            stmts("x", 1),
            stmts("y", 8)
        )));
        // a statement behind the block ends the chain
        none(&looped(&format!(
            "IF a = 1.\n{}ENDIF.\nz = 1.\n",
            stmts("h", 8)
        )));
        // a block in front of the chain is not a part of it
        case(
            &looped(&format!(
                "IF c = 1.\n{}ENDIF.\nIF a = 1.\n{}ENDIF.\n",
                stmts("p", 1),
                stmts("h", 8)
            )),
            &looped(&format!(
                "IF c = 1.\n{}ENDIF.\nIF a <> 1. RETURN. ENDIF.\n{}",
                stmts("p", 1),
                stmts("h", 8)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
    }

    #[test]
    fn the_conditions_on_the_block() {
        // ELSE and ELSEIF
        none(&looped(&format!(
            "IF a = 1.\n{}ELSE.\n  z = 1.\nENDIF.\n",
            stmts("h", 8)
        )));
        none(&looped(&format!(
            "IF a = 1.\n{}ELSEIF b = 1.\n  z = 1.\nENDIF.\n",
            stmts("h", 8)
        )));
        // any other statement of the block itself that stands in it
        for w in ["WHEN 2.", "CATCH cx_root.", "CLEANUP."] {
            none(&looped(&format!(
                "IF a = 1.\n{}{w}\nENDIF.\n",
                stmts("h", 8)
            )));
        }
        // an ELSE of an IF block inside belongs to that one
        case(
            &looped(&format!(
                "IF a = 1.\n{}IF c = 1.\n  z = 1.\nELSE.\n  z = 2.\nENDIF.\nENDIF.\n",
                stmts("h", 8)
            )),
            &looped(&format!(
                "IF a <> 1. RETURN. ENDIF.\n{}IF c = 1.\n  z = 1.\nELSE.\n  z = 2.\nENDIF.\n",
                stmts("h", 8)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        // exceptional logic directly in the block
        for w in [
            "RAISE EXCEPTION NEW cx( ).",
            "MESSAGE e001(zz).",
            "RETURN.",
            "EXIT.",
        ] {
            none(&looped(&format!(
                "IF a = 1.\n{}{w}\nENDIF.\n",
                stmts("h", 8)
            )));
        }
        // and nested deeper: it belongs to the inner block
        case(
            &looped(&format!(
                "IF a = 1.\n{}IF c = 1.\n  RETURN.\nENDIF.\nENDIF.\n",
                stmts("h", 8)
            )),
            &looped(&format!(
                "IF a <> 1. RETURN. ENDIF.\n{}IF c = 1.\n  RETURN.\nENDIF.\n",
                stmts("h", 8)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        // a condition of one data object, a pragma, a chain
        none(&looped(&format!("IF lv_flag.\n{}ENDIF.\n", stmts("h", 8))));
        none(&looped(&format!(
            "IF a = 1 ##NEEDED.\n{}ENDIF.\n",
            stmts("h", 8)
        )));
        none(&looped(&format!("IF: a = 1.\n{}ENDIF.\n", stmts("h", 8))));
    }

    #[test]
    fn comments() {
        // in front of the IF and behind its period; in front of ENDIF
        case(
            &looped(&format!(
                "\" guard\nIF a = 1. \" why\n{}\" end\nENDIF.\n",
                stmts("h", 8)
            )),
            &looped(&format!(
                "\" guard\nIF a <> 1. \" why\nRETURN. ENDIF.\n{}\" end\n",
                stmts("h", 8)
            )),
            &[&opener("a = 1", "a +<> 1"), CLOSER],
        );
        // inside the IF statement, behind the ENDIF
        none(&looped(&format!(
            "IF a = 1 \" c\n  AND b = 2.\n{}ENDIF.\n",
            stmts("h", 8)
        )));
        none(&looped(&format!(
            "IF a = 1.\n{}ENDIF. \" end if\n",
            stmts("h", 8)
        )));
        none(&looped(&format!(
            "IF a = 1.\n{}ENDIF\n  \" c\n  .\n",
            stmts("h", 8)
        )));
    }

    #[test]
    fn the_conditions_are_negated_as_for_check() {
        for (c, n) in [
            ("a IS INITIAL", "a IS NOT INITIAL"),
            ("NOT a IS INITIAL", "a IS INITIAL"),
            ("a IN r", "a NOT IN r"),
            ("a = 1 AND b = 2", "NOT ( a = 1 AND b = 2 )"),
            ("lo->check( )", "NOT lo->check( )"),
        ] {
            testing::registered(
                ID,
                &looped(&format!("IF {c}.\n{}ENDIF.\n", stmts("h", 8))),
                &looped(&format!("IF {n}. RETURN. ENDIF.\n{}", stmts("h", 8))),
            );
        }
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-028 first: its statements count in A and B
        testing::together(
            &["ABAP-FIX-028", "ABAP-FIX-031"],
            None,
            &looped(&format!(
                "a = 1.\nCHECK b = 1.\nIF c = 1.\n{}ENDIF.\n",
                stmts("h", 8)
            )),
            &looped(&format!(
                "a = 1.\nIF b <> 1. RETURN. ENDIF.\nIF c <> 1. RETURN. ENDIF.\n{}",
                stmts("h", 8)
            )),
        );
        // the IF written by ABAP-FIX-002 is rewritten in the same pass
        testing::together(
            &["ABAP-FIX-002", "ABAP-FIX-031"],
            None,
            &looped(&format!("IF NOT a IS INITIAL.\n{}ENDIF.\n", stmts("h", 8))),
            &looped(&format!(
                "IF a IS INITIAL. RETURN. ENDIF.\n{}",
                stmts("h", 8)
            )),
        );
    }
}
