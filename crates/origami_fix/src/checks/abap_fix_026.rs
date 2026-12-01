//! ABAP-FIX-026: one assignment per statement.

use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, kind, name,
    output_kind, text, whole_data_object,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PERIOD, PRAGMA, WORD};
use origami_syntax::TokenIndex;
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();
    let st = Statement::of(step, range.start).ok_or_else(|| fail("the statement is missing"))?;
    let f = range.start;
    let period = st.period();

    // Pattern 1.
    if kind(step, f) != WORD || st.keyword().is_some() {
        return Err(fail(
            "Pattern 1: the first token is no word in name position",
        ));
    }
    if let Some(k) = range
        .clone()
        .find(|&k| matches!(kind(step, k), COLON | COMMA | PRAGMA))
    {
        return Err(fail(format!(
            "Pattern 1: the statement holds `{}`",
            text(step, k)
        )));
    }
    // Pattern 2: D1 = D2 = … = Dn = R.
    let es: Vec<usize> = st
        .walk(f, period)
        .into_iter()
        .filter(|&(k, d)| d == 0 && free(step, k, &["="]))
        .map(|(k, _)| k)
        .collect();
    if es.len() < 2 {
        return Err(fail(format!(
            "Pattern 2: {} free `=` at depth 0, not two or more",
            es.len()
        )));
    }
    let n = es.len();
    let ds: Vec<Range<usize>> = (0..n)
        .map(|i| if i == 0 { f } else { es[i - 1] + 1 }..es[i])
        .collect();
    if let Some(d) = ds
        .iter()
        .find(|d| !whole_data_object(step, d) || !name(step, d.start))
    {
        return Err(fail(format!(
            "Pattern 2: the destination at `{}` is no data object whose head is a name",
            text(step, d.start)
        )));
    }
    let r = es[n - 1] + 1..period;
    if r.is_empty() {
        return Err(fail("Pattern 2: nothing follows the last `=`"));
    }
    // Pattern 3.
    if let Some(k) = range.clone().find(|&k| {
        (k != f && has_leading_comment(step, k)) || (k != period && has_trailing_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 3: a comment is attached to `{}`",
            text(step, k)
        )));
    }

    // The report: `Dn = R. Dn-1 = Dn. … D1 = D2`, right to left.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let mut after = Vec::new();
    let mut copies = Vec::new();
    let mut periods = Vec::new();
    let copy = |after: &mut Vec<Item>, copies: &mut Vec<(usize, usize)>, d: &Range<usize>| {
        for k in d.clone() {
            copies.push((after.len(), k));
            after.push(Item::New {
                text: text(step, k).to_string(),
                glued: k != d.start && glued(step, k),
            });
        }
    };
    // 1. `Dn = R.`
    let dn = &ds[n - 1];
    after.extend(dn.clone().map(|k| {
        keep(
            k,
            if k == dn.start {
                glued(step, f)
            } else {
                glued(step, k)
            },
        )
    }));
    after.push(Item::keep(step, es[n - 1]));
    after.extend(r.clone().map(|k| Item::keep(step, k)));
    periods.push(after.len());
    after.push(Item::period(true));
    // 2. `Di = Di+1.` for i from n - 1 down to 2.
    for i in (1..n - 1).rev() {
        let di = &ds[i];
        after.extend(di.clone().map(|k| keep(k, k != di.start && glued(step, k))));
        after.push(Item::keep(step, es[i]));
        copy(&mut after, &mut copies, &ds[i + 1]);
        periods.push(after.len());
        after.push(Item::period(true));
    }
    // 3. `D1 = D2`, D1 new.
    copy(&mut after, &mut copies, &ds[0]);
    after.push(Item::keep(step, es[0]));
    copy(&mut after, &mut copies, &ds[1]);
    if edit.anchor.0 as usize != es[0] || edit.range != (f..period) || edit.with != after {
        return Err(fail(format!(
            "`D1 = … = Dn = R.` must become `Dn = R. … D1 = D2.` from the first `=`, the edit at {} replaces {:?} by {:?}",
            edit.anchor.0, edit.range, edit.with
        )));
    }
    for (i, k) in copies {
        if output_kind(t, edit, i)? != kind(step, k) {
            return Err(fail(format!(
                "the copy of `{}` has another kind in the output",
                text(step, k)
            )));
        }
    }
    for i in periods {
        if output_kind(t, edit, i)? != PERIOD {
            return Err(fail("a new period is no period in the output"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Item, Step};
    use origami_syntax::TokenIndex;

    /// `a = b = c.` as `b = c. a = b.`, one token per operand. The generic
    /// checks reject these inputs first (F.4, F.2), so the pipeline never
    /// asks the check; asked directly, it must reject them too.
    fn split(src: &str) -> String {
        let edits = |step: &Step| {
            let text = |i: usize| step.token_text(TokenIndex(i as u32)).to_string();
            let eq: Vec<usize> = (0..step.tokens().len())
                .filter(|&i| text(i) == "=")
                .collect();
            let (e1, e2) = (eq[0], eq[1]);
            let new = |t: String, glued: bool| Item::New { text: t, glued };
            let with = vec![
                Item::Kept {
                    token: TokenIndex(e1 as u32 + 1),
                    glued: false,
                },
                Item::keep(step, e2),
                Item::keep(step, e2 + 1),
                Item::period(true),
                new(text(e1 - 1), false),
                Item::keep(step, e1),
                new(text(e1 + 1), false),
            ];
            vec![Edit {
                rule: "ABAP-FIX-026",
                anchor: TokenIndex(e1 as u32),
                range: 0..e2 + 2,
                with,
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_inside_the_statement() {
        for src in [
            "a = b \" the second\n  = c.\n",
            "a \" c\n  = b = c.\n",
            "a = b = \" c\n  c.\n",
            "a = b =\n  \" c\n  c.\n",
        ] {
            let message = split(src);
            assert!(message.starts_with("Pattern 3"), "{src}: {message}");
        }
    }
}
