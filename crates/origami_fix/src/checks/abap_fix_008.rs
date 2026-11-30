//! ABAP-FIX-008: no `EXPORTING` in a call that only passes inputs.

use super::terms::{Statement, fail, free, glued, has_trailing_comment, kind, neighbours, text};
use crate::{Edit, Transition, Violation};
use origami_abap::kinds::{LPAREN, WORD};

/// The constructor operators in front of a bracket that is no method call.
const CONSTRUCTORS: &[&str] = &[
    "NEW",
    "VALUE",
    "CONV",
    "CORRESPONDING",
    "CAST",
    "REF",
    "EXACT",
    "REDUCE",
    "FILTER",
    "COND",
    "SWITCH",
];

const ADDITIONS: &[&str] = &["IMPORTING", "CHANGING", "RECEIVING", "EXCEPTIONS"];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let e = edit.anchor.0 as usize;
    let st = Statement::of(step, e).ok_or_else(|| fail("the anchor is in no statement"))?;

    // Pattern 1.
    if !st.in_scope_with(&["CASE", "MESSAGE", "WRITE"]) {
        return Err(fail("Pattern 1: the statement is out of scope"));
    }
    // Pattern 2.
    if !free(step, e, &["EXPORTING"]) || glued(step, e) {
        return Err(fail(format!(
            "Pattern 2: `{}` is no free, unglued `EXPORTING`",
            text(step, e)
        )));
    }
    // Pattern 3: B is the `(` before E, glued to the word H, and the
    // previous neighbour of H (pragmas skipped) is no constructor word.
    let call = |b: usize| {
        kind(step, b) == LPAREN
            && glued(step, b)
            && b > 0
            && kind(step, b - 1) == WORD
            && !neighbours(step, b - 1)
                .0
                .is_some_and(|p| free(step, p, CONSTRUCTORS))
    };
    let b = e
        .checked_sub(1)
        .filter(|&b| call(b))
        .ok_or_else(|| fail("Pattern 3: `EXPORTING` does not follow the `(` of a method call"))?;
    // Pattern 4.
    let p = e + 1;
    if kind(step, p) != WORD || glued(step, p) || !free(step, p + 1, &["="]) {
        return Err(fail(format!(
            "Pattern 4: `{}` after `EXPORTING` is no unglued word followed by `=`",
            text(step, p)
        )));
    }
    // Pattern 5.
    let close = st
        .closer(b)
        .ok_or_else(|| fail("Pattern 5: the `(` is not closed"))?;
    if let Some((k, _)) = st
        .walk(b + 1, close)
        .into_iter()
        .find(|&(k, _)| free(step, k, ADDITIONS) || (k != e && free(step, k, &["EXPORTING"])))
    {
        return Err(fail(format!(
            "Pattern 5: the call's bracket holds `{}`",
            text(step, k)
        )));
    }
    // Pattern 6.
    if has_trailing_comment(step, e) && has_trailing_comment(step, b) {
        return Err(fail(
            "Pattern 6: `EXPORTING` and the `(` both have an end-of-line comment",
        ));
    }

    // The report: E alone, removed.
    if edit.range != (e..e + 1) || !edit.with.is_empty() {
        return Err(fail(format!(
            "`EXPORTING` alone must be removed, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Step};
    use origami_syntax::TokenIndex;

    /// The generic checks reject this edit first (F.4: two end-of-line
    /// comments on the bracket), so the pipeline never asks the check;
    /// asked directly, it must reject it too.
    #[test]
    fn rejects_two_end_of_line_comments() {
        let src = "lo->m( \" c1\n  EXPORTING \" c2\n  a = 1 ).\n";
        let edits = |step: &Step| {
            let e = (0..)
                .find(|&i| step.token_text(TokenIndex(i as u32)) == "EXPORTING")
                .unwrap();
            vec![Edit {
                rule: "ABAP-FIX-008",
                anchor: TokenIndex(e as u32),
                range: e..e + 1,
                with: Vec::new(),
            }]
        };
        let message = check_directly(src, edits, super::check)
            .unwrap_err()
            .message;
        assert!(message.starts_with("Pattern 6"), "{message}");
    }
}
