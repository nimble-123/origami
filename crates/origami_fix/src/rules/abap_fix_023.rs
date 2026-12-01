//! ABAP-FIX-023: no empty visibility sections (docs/REWRITES.md).

use super::blocks::Blocks;
use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-023";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let sections: Vec<usize> = (0..step.statements.len())
        .filter(|&k| is_section(&terms, &step.statements[k]))
        .collect();
    if sections.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    sections
        .into_iter()
        .filter_map(|k| edit(step, &terms, &blocks, k))
        .collect()
}

/// A free `WORD` `PUBLIC`, `PROTECTED` or `PRIVATE` and the free `WORD`
/// `SECTION` at the start of `stmt`.
fn starts_section(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.len() >= 3
        && ["PUBLIC", "PROTECTED", "PRIVATE"]
            .iter()
            .any(|w| terms.free_is(stmt.start, w))
        && terms.free_is(stmt.start + 1, "SECTION")
}

/// Condition 1 (and the shape of condition 3): the two free words and the
/// period, in keyword position, nothing else.
fn is_section(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.len() == 3 && starts_section(terms, stmt) && terms.keyword(stmt).is_some()
}

fn edit(step: &Step, terms: &Terms, blocks: &Blocks, k: usize) -> Option<Edit> {
    let stmt = &step.statements[k];
    // 2
    let o = blocks.enclosing(k).next()?;
    let opener = &step.statements[o];
    if blocks.lead(o) != Some("CLASS")
        || opener.len() < 4
        || terms.kind(opener.start + 1) != WORD
        || !terms.free_is(opener.start + 2, "DEFINITION")
    {
        return None;
    }
    // 3
    let closer = blocks.closer(o)?;
    let next = k + 1;
    if next != closer
        && !(next < step.statements.len() && is_section(terms, &step.statements[next]))
    {
        return None;
    }
    // 4
    if !(o + 1..closer).any(|j| !starts_section(terms, &step.statements[j])) {
        return None;
    }
    // 5
    if !allows_global(terms, opener) {
        return None;
    }
    // 6
    if stmt
        .clone()
        .any(|i| (i != stmt.start && terms.has_leading_comment(i)) || terms.has_trailing_comment(i))
        || terms.has_leading_comment(step.statements.get(next)?.start)
    {
        return None;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(stmt.start as u32),
        range: stmt.clone(),
        with: Vec::new(),
    })
}

/// Condition 5 for the opener `o`: with the addition `PUBLIC` it also has
/// `FINAL` and no `INHERITING`.
fn allows_global(terms: &Terms, o: &Range<usize>) -> bool {
    let public = (o.start..o.end)
        .any(|i| terms.free_is(i, "PUBLIC") && !(i > o.start && terms.free_is(i - 1, "CREATE")));
    if !public {
        return true;
    }
    if (o.start..o.end).any(|i| terms.free_is(i, "INHERITING")) {
        return false;
    }
    let friends = (o.start..o.end).find(|&i| terms.free_is(i, "FRIENDS"));
    (o.start + 3..o.end).any(|i| {
        terms.free_is(i, "FINAL") && !terms.free_is(i - 1, "FROM") && friends.is_none_or(|f| i < f)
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
            "CLASS lcl_reader DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS read.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_reader DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS read.\nENDCLASS.\n",
            &["PROTECTED SECTION . → ", "PRIVATE SECTION . → "],
        );
        case(
            "CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n  PUBLIC SECTION.\n  PRIVATE SECTION.\n    METHODS read FOR TESTING.\nENDCLASS.\n",
            "CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n  PRIVATE SECTION.\n    METHODS read FOR TESTING.\nENDCLASS.\n",
            &["PUBLIC SECTION . → "],
        );
        case(
            "CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS read.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS read.\nENDCLASS.\n",
            &["PROTECTED SECTION . → ", "PRIVATE SECTION . → "],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(
            "CLASS lcl_empty DEFINITION.\n  PUBLIC SECTION.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        none(
            "CLASS zcl_base DEFINITION PUBLIC CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        case(
            "CLASS lcl_c DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" nothing here yet\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_c DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" nothing here yet\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
    }

    #[test]
    fn global_classes() {
        // final, not inheriting
        case(
            "CLASS zcl_a DEFINITION PUBLIC FINAL.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS zcl_a DEFINITION PUBLIC FINAL.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
        // not final, inheriting, final of the superclass, final in a friends list
        none(
            "CLASS zcl_a DEFINITION PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        none(
            "CLASS zcl_a DEFINITION PUBLIC FINAL INHERITING FROM zcl_b.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        none(
            "CLASS zcl_a DEFINITION PUBLIC INHERITING FROM final.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        none(
            "CLASS zcl_a DEFINITION PUBLIC GLOBAL FRIENDS final.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
        // CREATE PUBLIC is no PUBLIC addition
        case(
            "CLASS lcl_a DEFINITION CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_a DEFINITION CREATE PUBLIC.\n  PUBLIC SECTION.\n    METHODS run.\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
        // a PUBLIC anywhere else counts
        none(
            "CLASS lcl_a DEFINITION FRIENDS public.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\nENDCLASS.\n",
        );
    }

    #[test]
    fn classes_without_other_statements() {
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n  PRIVATE SECTION ##NEEDED.\nENDCLASS.\n",
        );
        case(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    my_macro.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    my_macro.\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
        case(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    INCLUDE zinc.\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    INCLUDE zinc.\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
    }

    #[test]
    fn sections_that_are_not_removed() {
        // a statement after the section
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION.\n    DATA a TYPE i.\nENDCLASS.\n",
        );
        // a pragma, a section with a macro call in it, the ENDCLASS of the implementation
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION ##NEEDED.\nENDCLASS.\n",
        );
        none("CLASS lcl_a IMPLEMENTATION.\n  PUBLIC SECTION.\nENDCLASS.\n");
        // sections in the same position as others
        none("PUBLIC SECTION.\n");
        // an interface has no sections
        none("INTERFACE if_a.\n  PUBLIC SECTION.\nENDINTERFACE.\n");
        // verbatim
        none("DEFINE m.\n  PUBLIC SECTION.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn comments() {
        // comment lines in front of the section stay in front of what follows
        case(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  \" last\n  PRIVATE SECTION.\nENDCLASS.\n",
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  \" last\nENDCLASS.\n",
            &["PRIVATE SECTION . → "],
        );
        // a comment behind the section, inside it, or in front of the next statement
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE SECTION. \" none\nENDCLASS.\n",
        );
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PRIVATE \" none\n  SECTION.\nENDCLASS.\n",
        );
        none(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n    METHODS run.\n  PROTECTED SECTION.\n    \" c\n  PRIVATE SECTION.\n    DATA a TYPE i.\nENDCLASS.\n",
        );
    }

    #[test]
    fn two_empty_sections_in_a_row() {
        case(
            "CLASS lcl_a DEFINITION.\n  PUBLIC SECTION.\n  PROTECTED SECTION.\n  PRIVATE SECTION.\n    METHODS run.\nENDCLASS.\n",
            "CLASS lcl_a DEFINITION.\n  PRIVATE SECTION.\n    METHODS run.\nENDCLASS.\n",
            &["PUBLIC SECTION . → ", "PROTECTED SECTION . → "],
        );
    }

    #[test]
    fn letter_case_and_layout() {
        case(
            "class lcl_a definition.\n  public section.\n    methods run.\n  private section.\nendclass.\n",
            "class lcl_a definition.\n  public section.\n    methods run.\nendclass.\n",
            &["private section . → "],
        );
    }
}
