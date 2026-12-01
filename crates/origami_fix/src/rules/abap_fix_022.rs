//! ABAP-FIX-022: no empty statements (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-022";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    // the last statement that condition 1 does not take: the empty
    // statements behind it may be removed in the same step
    let last = step
        .statements
        .iter()
        .rposition(|stmt| !empty(&terms, stmt));
    step.statements
        .iter()
        .enumerate()
        .filter_map(|(k, stmt)| edit(&terms, stmt, last.is_some_and(|l| l > k)))
        .collect()
}

/// Condition 1: every token is a `PERIOD`, `COLON` or `COMMA`.
fn empty(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.clone()
        .all(|i| matches!(terms.kind(i), PERIOD | COLON | COMMA))
}

/// The edit of `stmt`; `followed` says whether a statement that condition 1
/// does not take stands after it.
fn edit(terms: &Terms, stmt: &Range<usize>, followed: bool) -> Option<Edit> {
    // 1
    if !empty(terms, stmt) {
        return None;
    }
    // 2
    let comments = |i: usize| {
        (i != stmt.start && terms.has_leading_comment(i)) || terms.has_trailing_comment(i)
    };
    if stmt.clone().any(comments) {
        return None;
    }
    if terms.has_leading_comment(stmt.start) && !followed {
        return None;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(stmt.start as u32),
        range: stmt.clone(),
        with: Vec::new(),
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
        case("lv_x = 1..\n", "lv_x = 1.\n", &[". → "]);
        case("...\n", "\n", &[". → ", ". → ", ". → "]);
        case(":,.\n", "\n", &[": , . → "]);
        case("lv_percent = '0.1'..\n", "lv_percent = '0.1'.\n", &[". → "]);
        case(
            "LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).\n  ...\nENDLOOP.\n",
            "LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).\nENDLOOP.\n",
            &[". → ", ". → ", ". → "],
        );
        case(
            "\" next step\n:,.\nlv_x = 2.\n",
            "\" next step\nlv_x = 2.\n",
            &[": , . → "],
        );
        // the third period carries the comment and stays
        case(
            "LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n",
            "LOOP AT lt_items INTO ls_item.. \" handle the item\nENDLOOP.\n",
            &[". → ", ". → "],
        );
    }

    #[test]
    fn the_excluded_forms() {
        // a comment behind the statement or inside it
        none(". \" c\n");
        none(":, \" c\n.\n");
        none(": \" c\n.\n");
        // a comment line before a period inside the statement
        none(":\n\" c\n,.\n");
        // leading comments with nothing behind the statement
        none("lv_x = 1.\n\" c\n.\n");
        // other tokens
        none("##NEEDED.\n");
        none("x = 1.\n");
        none("DEFINE m.\n  ..\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn leading_comments_lead_the_next_token() {
        case(
            "a = 1.\n\" c\n.\nb = 2.\n",
            "a = 1.\n\" c\nb = 2.\n",
            &[". → "],
        );
        case(
            "\" one\n.\n\" two\nb = 2.\n",
            "\" one\n\" two\nb = 2.\n",
            &[". → "],
        );
    }

    #[test]
    fn two_in_a_row_and_next_to_other_edits() {
        case("a = 1...\nb = 2.\n", "a = 1.\nb = 2.\n", &[". → ", ". → "]);
    }
}
