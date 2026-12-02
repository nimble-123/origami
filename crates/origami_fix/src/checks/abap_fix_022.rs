//! ABAP-FIX-022: no empty statements.

use super::terms::{fail, glued, has_leading_comment, has_trailing_comment, kind, text};
use crate::{Edit, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PERIOD};

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();

    // Pattern 1.
    if let Some(k) = range
        .clone()
        .find(|&k| !matches!(kind(step, k), PERIOD | COLON | COMMA))
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is no period, colon or comma",
            text(step, k)
        )));
    }
    // Pattern 2.
    if let Some(k) = range.clone().find(|&k| {
        has_trailing_comment(step, k) || (k != range.start && has_leading_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 2: a comment is attached to `{}` other than in front of the statement",
            text(step, k)
        )));
    }
    // The empty statements behind it may go in the same step; only one
    // that condition 1 does not take is sure to keep a token behind it.
    let empty = |r: &std::ops::Range<usize>| {
        r.clone()
            .all(|k| matches!(kind(step, k), PERIOD | COLON | COMMA))
    };
    if has_leading_comment(step, range.start) && step.statements[s + 1..].iter().all(empty) {
        return Err(fail(
            "Pattern 2: comments lead the statement and no statement that condition 1 does not take stands after it",
        ));
    }
    // Pattern 3: the token behind, the first token of the first statement
    // after it that conditions 1 and 2 do not take, read on the input.
    let last_real = step.statements.iter().rposition(|r| !empty(r));
    let taken = |j: usize| {
        let r = &step.statements[j];
        empty(r)
            && !r.clone().any(|k| {
                has_trailing_comment(step, k) || (k != r.start && has_leading_comment(step, k))
            })
            && (!has_leading_comment(step, r.start) || last_real.is_some_and(|l| l > j))
    };
    if let Some(j) = (s + 1..step.statements.len()).find(|&j| !taken(j)) {
        let k = step.statements[j].start;
        if glued(step, k) {
            return Err(fail(format!(
                "Pattern 3: the token behind the statement, `{}`, is glued",
                text(step, k)
            )));
        }
    }

    // The report: the whole statement removed, anchored at its first token.
    if edit.anchor.0 as usize != range.start || edit.range != range || !edit.with.is_empty() {
        return Err(fail(format!(
            "the empty statement {range:?} must be removed from its first token, the edit at {} replaces {:?} by {:?}",
            edit.anchor.0, edit.range, edit.with
        )));
    }
    if t.group(edit).is_none_or(|g| !g.is_empty()) {
        return Err(fail("the statement is not removed from the output"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Step};
    use origami_syntax::TokenIndex;

    /// Statement `nth` removed. The generic checks reject these inputs
    /// first (F.4), so the pipeline never asks the check; asked directly, it
    /// must reject them too.
    fn removed(src: &str, nth: usize) -> String {
        let edits = move |step: &Step| {
            let r = step.statements[nth].clone();
            vec![Edit {
                rule: "ABAP-FIX-022",
                anchor: TokenIndex(r.start as u32),
                range: r,
                with: Vec::new(),
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_and_pragmas_the_generic_checks_reject_first() {
        // An end-of-line comment (the specification's "Not rewritten"), a
        // comment inside, a comment in front of the last statement of the
        // file.
        let cases = [
            (
                "LOOP AT lt_items INTO ls_item.\n  ... \" handle the item\nENDLOOP.\n",
                3,
                "Pattern 2",
            ),
            ("x = 1.\n:\n\" inside\n,.\n", 1, "Pattern 2"),
            ("x = 1.\n\" c\n.\n", 1, "Pattern 2"),
            ("x = 1.\n##NEEDED.\n", 1, "Pattern 1"),
            // Behind the comment only empty statements, which the same
            // step may remove.
            ("INCLUDE zx.\n* note\n....\n", 1, "Pattern 2"),
        ];
        for (src, nth, why) in cases {
            let message = removed(src, nth);
            assert!(message.starts_with(why), "{src}: {message}");
        }
    }
}
