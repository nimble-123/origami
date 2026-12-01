//! ABAP-FIX-027: `IF … CONTINUE` instead of `CHECK` in a loop. Its
//! conditions 1, 3 and 5 and its "After" are shared with ABAP-FIX-028.

use super::context::Blocks;
use super::terms::{
    Negation, Statement, fail, glued, has_leading_comment, has_trailing_comment, kind, negation,
    new_tokens_lex, text,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA};
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let (s, c) = condition_1(step, edit)?;
    let blocks = Blocks::of(step)?;
    // Pattern 2.
    if !blocks.in_loop(s) {
        return Err(fail("Pattern 2: the `CHECK` lies in no loop"));
    }
    condition_3(&blocks, s)?;
    let n = condition_4_and_5(step, s, &c, "4", "5")?;
    report(t, edit, s, &n, "CONTINUE")
}

/// Condition 1: statement `s` of the anchor starts with `CHECK` in keyword
/// position, not followed by `SELECT-OPTIONS`, and holds no colon, comma or
/// pragma. Returns `s` and c, the tokens after `CHECK` without the period.
pub(super) fn condition_1(step: &Step, edit: &Edit) -> Result<(usize, Range<usize>), Violation> {
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();
    let st = Statement::of(step, range.start).ok_or_else(|| fail("the statement is missing"))?;
    if st.keyword().as_deref() != Some("CHECK") {
        return Err(fail(
            "Pattern 1: the first token is not `CHECK` in keyword position",
        ));
    }
    let c = range.start + 1..range.end - 1;
    if c.is_empty() {
        return Err(fail("Pattern 1: `CHECK` has no condition"));
    }
    if text(step, c.start).eq_ignore_ascii_case("SELECT-OPTIONS") {
        return Err(fail("Pattern 1: `CHECK SELECT-OPTIONS`"));
    }
    if let Some(k) = range
        .clone()
        .find(|&k| matches!(kind(step, k), COLON | COMMA | PRAGMA))
    {
        return Err(fail(format!(
            "Pattern 1: the statement holds `{}` (a colon, comma or pragma)",
            text(step, k)
        )));
    }
    Ok((s, c))
}

/// Condition 3: statement `s` lies in no `CLEANUP` block.
pub(super) fn condition_3(blocks: &Blocks, s: usize) -> Result<(), Violation> {
    if blocks.in_cleanup(s) {
        return Err(fail("Pattern 3: the statement lies in a `CLEANUP` block"));
    }
    Ok(())
}

/// Conditions 4 and 5 (numbered `four` and `five` in the calling rule):
/// N(c) exists, and no comment is attached to statement `s` but those that
/// lead its first token and an end-of-line comment behind its period.
pub(super) fn condition_4_and_5(
    step: &Step,
    s: usize,
    c: &Range<usize>,
    four: &str,
    five: &str,
) -> Result<Negation, Violation> {
    let n = negation(step, c.clone()).ok_or_else(|| {
        fail(format!(
            "Pattern {four}: the condition has no negation (one data object, line 1)"
        ))
    })?;
    let range = step.statements[s].clone();
    let period = range.end - 1;
    if let Some(k) = range.clone().find(|&k| {
        (k != range.start && has_leading_comment(step, k))
            || (k != period && has_trailing_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern {five}: a comment is attached to `{}` inside the statement",
            text(step, k)
        )));
    }
    Ok(n)
}

/// The "After" of ABAP-FIX-027 and 028: one edit, anchored at `CHECK`, its
/// range the statement `s` with its period, its sequence a new `IF` in the
/// place of `CHECK`, N(c), the kept period, and the added statements
/// `word.` and `ENDIF.` (new tokens, the periods glued).
pub(super) fn report(
    t: &Transition,
    edit: &Edit,
    s: usize,
    n: &Negation,
    word: &str,
) -> Result<(), Violation> {
    let step = t.before;
    let range = step.statements[s].clone();
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut expected = vec![new("IF", glued(step, range.start))];
    expected.extend(n.items.iter().cloned());
    expected.push(Item::keep(step, range.end - 1));
    expected.extend([
        new(word, false),
        Item::period(true),
        new("ENDIF", false),
        Item::period(true),
    ]);
    if edit.anchor.0 as usize != range.start || edit.range != range || edit.with != expected {
        return Err(fail(format!(
            "the statement {range:?} must become `IF N(c).` (line {} of \"Negated conditions\") with `{word}.` and `ENDIF.`, anchored at `CHECK`; the edit at {} replaces {:?} by {:?}",
            n.line, edit.anchor.0, edit.range, edit.with
        )));
    }
    new_tokens_lex(t, edit)?;
    if t.reclosed(edit).is_some() {
        return Err(fail("the edit re-closes a block"));
    }
    Ok(())
}
