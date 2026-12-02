//! ABAP-FIX-022: no empty statements (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-022";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let statements = &step.statements;
    // the last statement that condition 1 does not take: the empty
    // statements behind it may be removed in the same step
    let last = statements.iter().rposition(|stmt| !empty(&terms, stmt));
    // conditions 1 and 2, read on the input of the step
    let taken: Vec<bool> = statements
        .iter()
        .enumerate()
        .map(|(k, stmt)| taken(&terms, stmt, last.is_some_and(|l| l > k)))
        .collect();
    // Condition 3, from the back: the token behind a statement is the first
    // token of the first statement after it that conditions 1 and 2 do not
    // take. Statements that they take and that follow each other directly
    // have the same token behind them, so they are removed whole or not at all.
    let mut behind: Option<usize> = None;
    let mut edits = Vec::new();
    for (k, stmt) in statements.iter().enumerate().rev() {
        if !taken[k] {
            behind = Some(stmt.start);
        } else if behind.is_none_or(|i| !terms.glued(i)) {
            edits.push(Edit {
                rule: ID,
                anchor: TokenIndex(stmt.start as u32),
                range: stmt.clone(),
                with: Vec::new(),
            });
        }
    }
    edits.reverse();
    edits
}

/// Condition 1: every token is a `PERIOD`, `COLON` or `COMMA`.
fn empty(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.clone()
        .all(|i| matches!(terms.kind(i), PERIOD | COLON | COMMA))
}

/// Conditions 1 and 2; `followed` says whether a statement that condition 1
/// does not take stands after `stmt`.
fn taken(terms: &Terms, stmt: &Range<usize>, followed: bool) -> bool {
    // 1
    if !empty(terms, stmt) {
        return false;
    }
    // 2
    let comments = |i: usize| {
        (i != stmt.start && terms.has_leading_comment(i)) || terms.has_trailing_comment(i)
    };
    !stmt.clone().any(comments) && (followed || !terms.has_leading_comment(stmt.start))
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
        // the third period carries the comment and stays, glued to the second:
        // all three stay (condition 3)
        none("LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n");
    }

    #[test]
    fn removed_where_the_token_behind_is_not_glued() {
        case("x = 1..\n", "x = 1.\n", &[". → "]);
        case("...\ny = 2.\n", "\ny = 2.\n", &[". → ", ". → ", ". → "]);
        case(":,.\n", "\n", &[": , . → "]);
        case("...\n", "\n", &[". → ", ". → ", ". → "]);
        case(". y = 2.\n", "y = 2.\n", &[". → "]);
    }

    #[test]
    fn left_where_the_token_behind_is_glued() {
        none("\" c\n.y = 2.\n");
        none(".REPORT z.\n");
        none("x = 1.\n.y = 2.\n");
        none("x = 1..y = 2.\n");
        none("...y = 2.\n");
        none("... \" c\n");
        none(":,.y = 1.\n");
        none("x = 1.\n. \" c\n.y = 2.\n");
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
