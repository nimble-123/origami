//! ABAP-FIX-011: `RAISE … NEW` instead of `RAISE … TYPE`.

use super::context::min_release;
use super::terms::{
    Statement, fail, free, glued, has_trailing_comment, kind, output_kind, tail, text,
};
use crate::{Edit, Item, Release, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, RPAREN, WORD};
use origami_syntax::TokenIndex;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let ty = edit.anchor.0 as usize;
    let st = Statement::of(step, ty).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();
    let s = range.start;

    min_release(t, Release::new(7, 52))?;
    // Pattern 1.
    let at = |k: usize, w: &str| k < period && free(step, k, &[w]);
    let head = st.keyword().as_deref() == Some("RAISE")
        && match ty - s {
            2 => at(s + 1, "EXCEPTION") || at(s + 1, "SHORTDUMP"),
            3 => at(s + 1, "RESUMABLE") && at(s + 2, "EXCEPTION"),
            _ => false,
        };
    if ty <= s || !head || !at(ty, "TYPE") {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the `TYPE` after `RAISE EXCEPTION`, `RAISE RESUMABLE EXCEPTION` or `RAISE SHORTDUMP`",
            text(step, ty)
        )));
    }
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let x = ty + 1;
    if x >= period
        || kind(step, x) != WORD
        || glued(step, x)
        || !(kind(step, x + 1) == PERIOD || !glued(step, x + 1))
    {
        return Err(fail(format!(
            "Pattern 3: `{}` after `TYPE` is no unglued class name followed by a blank",
            text(step, x)
        )));
    }
    // Pattern 4.
    let z = tail(step, period);
    let exporting = (x + 1 < z && free(step, x + 1, &["EXPORTING"])).then_some(x + 1);
    match exporting {
        None if x + 1 != z => {
            return Err(fail(format!(
                "Pattern 4: `{}` follows the class instead of `EXPORTING` or the end of the statement",
                text(step, x + 1)
            )));
        }
        None => {}
        Some(e) => {
            let p = e + 1;
            if p + 1 >= z || kind(step, p) != WORD || !free(step, p + 1, &["="]) {
                return Err(fail(
                    "Pattern 4: the parameters after `EXPORTING` do not start with a word and `=`",
                ));
            }
            if let Some((k, _)) = st
                .walk(p, z)
                .into_iter()
                .find(|&(k, d)| d == 0 && free(step, k, &["EXCEPTIONS"]))
            {
                return Err(fail(format!(
                    "Pattern 4: the parameters hold `EXCEPTIONS` at {k}"
                )));
            }
        }
    }
    // Pattern 5.
    if let Some(k) = [Some(x), exporting]
        .into_iter()
        .flatten()
        .find(|&k| has_trailing_comment(step, k))
    {
        return Err(fail(format!(
            "Pattern 5: `{}` has an end-of-line comment",
            text(step, k)
        )));
    }

    // The report: `TYPE X EXPORTING P` becomes `NEW X( P )`.
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut after = vec![
        new("NEW", glued(step, ty)),
        Item::Kept {
            token: TokenIndex(x as u32),
            glued: false,
        },
        new("(", true),
    ];
    let p = exporting.map_or(z..z, |e| e + 1..z);
    after.extend(p.clone().map(|k| Item::Kept {
        token: TokenIndex(k as u32),
        glued: k != p.start && glued(step, k),
    }));
    after.push(new(")", false));
    let end = if exporting.is_some() { z } else { x + 1 };
    if edit.range != (ty..end) || edit.with != after {
        return Err(fail(format!(
            "`TYPE X` must become `NEW X( … )`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    for (k, want) in [(0, WORD), (2, LPAREN), (after.len() - 1, RPAREN)] {
        if output_kind(t, edit, k)? != want {
            return Err(fail(format!(
                "the new token at {k} has another kind in the output"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly_at;
    use crate::{Edit, Item, Release, Step};
    use origami_syntax::TokenIndex;

    /// The generic checks reject these inputs first (F.2: a glued `(` after
    /// a comment), so the pipeline never asks the check; asked directly, it
    /// must reject them too.
    #[test]
    fn rejects_comments_the_edit_cannot_place() {
        for src in [
            "RAISE EXCEPTION TYPE zcx_error \" class\n  EXPORTING textid = zcx_error=>c.\n",
            "RAISE EXCEPTION TYPE zcx_error EXPORTING \" c\n  textid = zcx_error=>c.\n",
        ] {
            let edits = |step: &Step| {
                let z = step.statements[0].end - 1;
                let keep = |i: usize, glued: bool| Item::Kept {
                    token: TokenIndex(i as u32),
                    glued,
                };
                let new = |t: &str, glued: bool| Item::New {
                    text: t.into(),
                    glued,
                };
                let mut with = vec![new("NEW", false), keep(3, false), new("(", true)];
                with.extend((5..z).map(|i| keep(i, i != 5 && step.tokens()[i].glued)));
                with.push(new(")", false));
                vec![Edit {
                    rule: "ABAP-FIX-011",
                    anchor: TokenIndex(2),
                    range: 2..z,
                    with,
                }]
            };
            let message = check_directly_at(src, Some(Release::new(7, 58)), edits, super::check)
                .unwrap_err()
                .message;
            assert!(message.starts_with("Pattern 5"), "{src}: {message}");
        }
    }
}
