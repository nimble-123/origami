//! What the control-flow rules ABAP-FIX-027 to 031 read alike
//! (docs/REWRITES.md): the conditions on comments, `CLEANUP` blocks and
//! `DEFINE`, the `CHECK` statement and the edit that replaces it.

use super::blocks::Blocks;
use super::negation;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

/// Whether no comment is attached to a token of `stmt` except comments that
/// lead its first token and an end-of-line comment behind its period.
pub fn comments_around_only(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.clone().all(|i| {
        (i == stmt.start || !terms.has_leading_comment(i))
            && (i + 1 == stmt.end || !terms.has_trailing_comment(i))
    })
}

/// Condition 3 of ABAP-FIX-027: whether a `CLEANUP` of a `TRY` block that
/// statement `k` lies in stands in front of it.
pub fn in_cleanup(blocks: &Blocks, k: usize) -> bool {
    blocks.enclosing(k).any(|o| {
        blocks.lead(o) == Some("TRY")
            && (o + 1..k).any(|j| blocks.lead(j) == Some("CLEANUP") && blocks.parent(j) == Some(o))
    })
}

/// Whether the file of `n` statements holds a `DEFINE` statement.
pub fn has_define(blocks: &Blocks, n: usize) -> bool {
    (0..n).any(|k| blocks.lead(k) == Some("DEFINE"))
}

/// Conditions 1, 4 and 5 of ABAP-FIX-027 for the `CHECK` statement `stmt`:
/// the items of N(c).
pub fn check_negation(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Vec<Item>> {
    let period = stmt.end - 1;
    // 1
    if terms.keyword(stmt).as_deref() != Some("CHECK")
        || stmt.len() < 3
        || terms.free_is(stmt.start + 1, "SELECT-OPTIONS")
        || stmt
            .clone()
            .any(|i| matches!(terms.kind(i), COLON | COMMA | PRAGMA | OPAQUE))
    {
        return None;
    }
    // 5
    if !comments_around_only(terms, stmt) {
        return None;
    }
    // 4
    let items = negation::negate(step, terms, stmt.start + 1..period)?;
    (!negation::starts_glued(&items)).then_some(items)
}

/// The edit that turns `CHECK c.` into `IF N(c). word. ENDIF.`, the added
/// statements `word.` and `ENDIF.`.
pub fn check_edit(
    step: &Step,
    terms: &Terms,
    id: &'static str,
    stmt: &Range<usize>,
    items: Vec<Item>,
    word: &str,
) -> Edit {
    let (check, period) = (stmt.start, stmt.end - 1);
    let mut with = vec![Item::New {
        text: "IF".to_string(),
        glued: terms.glued(check),
    }];
    with.extend(items);
    with.push(Item::keep(step, period));
    with.extend(added(word));
    Edit {
        rule: id,
        anchor: TokenIndex(check as u32),
        range: stmt.clone(),
        with,
    }
}

/// The added statements `word.` and `ENDIF.`: new tokens, none glued, the
/// periods glued.
pub fn added(word: &str) -> Vec<Item> {
    let new = |text: &str| Item::New {
        text: text.to_string(),
        glued: false,
    };
    vec![
        new(word),
        Item::period(true),
        new("ENDIF"),
        Item::period(true),
    ]
}
