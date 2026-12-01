//! ABAP-FIX-009: no `!` before parameter names that cannot be ABAP words.

use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, kind, lead_word,
    neighbours, output_kind, text,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA, WORD};
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let w = edit.anchor.0 as usize;
    let st = Statement::of(step, w).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();

    // Pattern 1.
    if !matches!(
        lead_word(step, &range).as_deref(),
        Some("METHODS" | "CLASS-METHODS")
    ) {
        return Err(fail(
            "Pattern 1: the lead word of the statement is not `METHODS` or `CLASS-METHODS`",
        ));
    }
    // Patterns 2 and 3 for the anchor.
    candidate(step, &range, w).map_err(fail)?;
    // The run: the anchor is its first candidate, the candidates directly
    // after it belong to it.
    if w > range.start && candidate(step, &range, w - 1).is_ok() {
        return Err(fail(
            "the anchor is not the first candidate of its run: a candidate stands directly before it",
        ));
    }
    let end = (w + 1..st.period())
        .find(|&k| candidate(step, &range, k).is_err())
        .unwrap_or(st.period());
    if end - w > 1 {
        let inner = (w..end).find(|&k| {
            (k != w && has_leading_comment(step, k))
                || (k + 1 != end && has_trailing_comment(step, k))
        });
        if let Some(k) = inner {
            return Err(fail(format!(
                "a comment is attached to `{}` inside a run of {} candidates",
                text(step, k),
                end - w
            )));
        }
    }

    // The report: each candidate of the run written without its `!`.
    let after: Vec<Item> = (w..end)
        .map(|k| Item::New {
            text: text(step, k)[1..].to_string(),
            glued: glued(step, k),
        })
        .collect();
    if edit.range != (w..end) || edit.with != after {
        return Err(fail(format!(
            "the run of {} candidates must lose its `!`, the edit replaces {:?} by {:?}",
            end - w,
            edit.range,
            edit.with
        )));
    }
    for k in 0..after.len() {
        if output_kind(t, edit, k)? != WORD {
            return Err(fail("a name is no word in the output"));
        }
    }
    Ok(())
}

/// Whether token `w` of statement `range` is a candidate (conditions 2 and
/// 3); if not, which condition fails.
fn candidate(step: &Step, range: &Range<usize>, w: usize) -> Result<(), String> {
    // Pattern 2.
    let name = text(step, w)
        .strip_prefix('!')
        .filter(|_| kind(step, w) == WORD);
    let Some(n) = name else {
        return Err(format!(
            "Pattern 2: `{}` is no word with `!`",
            text(step, w)
        ));
    };
    if !n.contains('_')
        || ["TABLE_LINE", "CLASS_CONSTRUCTOR"]
            .iter()
            .any(|x| x.eq_ignore_ascii_case(n))
    {
        return Err(format!(
            "Pattern 2: `{n}` has no underscore, or is `TABLE_LINE` or `CLASS_CONSTRUCTOR`"
        ));
    }
    // Pattern 3: in front of `TYPE` or `LIKE` …
    if neighbours(step, w)
        .1
        .is_some_and(|k| free(step, k, &["TYPE", "LIKE"]))
    {
        return Ok(());
    }
    // … or in the `IMPORTING` list of an event handler: in the chain
    // element, `FOR EVENT`, later `IMPORTING`, then only words and pragmas
    // up to W.
    let element = (range.start..w)
        .rfind(|&k| matches!(kind(step, k), COLON | COMMA))
        .map_or(range.start, |k| k + 1);
    let importing = (element..w).rfind(|&k| free(step, k, &["IMPORTING"]));
    let handler = importing.is_some_and(|i| {
        (element..i).any(|k| free(step, k, &["FOR"]) && k + 1 < i && free(step, k + 1, &["EVENT"]))
            && (i + 1..w).all(|k| matches!(kind(step, k), WORD | PRAGMA))
    });
    if handler {
        Ok(())
    } else {
        Err(format!(
            "Pattern 3: `{}` is not in front of `TYPE` or `LIKE`, nor in the `IMPORTING` list of `FOR EVENT`",
            text(step, w)
        ))
    }
}
