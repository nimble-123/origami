//! ABAP-FIX-013: assignment instead of `RECEIVING`.

use super::context::{Blocks, names_variable, variable_name};
use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, inline_declaration,
    kind, name, output_kind, tail, text,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PRAGMA, RPAREN, SELECTOR, WORD};
use origami_syntax::TokenIndex;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let r = edit.anchor.0 as usize;
    let st = Statement::of(step, r).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();
    let f = range.start;
    let z = tail(step, period);

    // Pattern 1: every token outside brackets up to the tail glued (a
    // closing bracket excepted), the last of them the `)` of a call
    // bracket B.
    let after_f = |want: u16| f + 1 < z && kind(step, f + 1) == want && glued(step, f + 1);
    if kind(step, f) != WORD || !(after_f(LPAREN) || after_f(SELECTOR)) {
        return Err(fail(format!(
            "Pattern 1: the first token `{}` is no word followed by a glued `(` or selector",
            text(step, f)
        )));
    }
    // A closing bracket counts as inside its bracket here, so the tokens
    // outside every bracket are the openers and what stands between them.
    if let Some(k) = (f + 1..z).find(|&k| !st.in_bracket(k) && !glued(step, k)) {
        return Err(fail(format!(
            "Pattern 1: `{}` is not glued: the statement is not one call",
            text(step, k)
        )));
    }
    let close = z - 1;
    let b = st
        .opener(close)
        .filter(|&b| {
            kind(step, close) == RPAREN
                && !st.in_bracket(b)
                && glued(step, b)
                && kind(step, b - 1) == WORD
                && !glued(step, b + 1)
        })
        .ok_or_else(|| fail("Pattern 1: the statement does not end with a call bracket"))?;
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let depth0: Vec<usize> = st
        .walk(b + 1, close)
        .into_iter()
        .filter(|&(_, d)| d == 0)
        .map(|(k, _)| k)
        .collect();
    if !free(step, r, &["RECEIVING"]) || !depth0.contains(&r) {
        return Err(fail(format!(
            "Pattern 3: `{}` is no free `RECEIVING` at depth 0 of the call bracket",
            text(step, r)
        )));
    }
    // Pattern 4.
    if depth0.iter().any(|&k| free(step, k, &["EXCEPTIONS"])) {
        return Err(fail("Pattern 4: the call bracket holds `EXCEPTIONS`"));
    }
    if (f..r).any(|k| inline_declaration(step, k)) {
        return Err(fail(
            "Pattern 4: an inline declaration stands in front of `RECEIVING`",
        ));
    }
    // Pattern 5: r, `=`, X, the `)` of B.
    let (formal, eq, x) = (r + 1, r + 2, r + 3);
    if x >= close || kind(step, formal) != WORD || glued(step, formal) || !free(step, eq, &["="]) {
        return Err(fail(
            "Pattern 5: `RECEIVING` is not followed by an unglued word and `=`",
        ));
    }
    let inline = inline_declaration(step, x);
    let x_end = if inline { x + 4 } else { x + 1 };
    let single =
        !inline && name(step, x) && !text(step, x).starts_with('<') && !text(step, x).contains('+');
    if !(inline || single) || x_end != close {
        return Err(fail(format!(
            "Pattern 5: the receiver `{}` is no inline declaration and no single name without `+` before the `)`",
            text(step, x)
        )));
    }
    // Pattern 6.
    if single {
        let var = variable_name(text(step, x));
        if let Some(k) = (b + 1..r).find(|&k| {
            kind(step, k) == WORD
                && names_variable(text(step, k), var)
                && !free(step, k + 1, &["="])
        }) {
            return Err(fail(format!(
                "Pattern 6: `{}` in the call names the receiver",
                text(step, k)
            )));
        }
    }
    // Pattern 7.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let blocks = Blocks::of(step)?;
    let (opener, _) = blocks
        .procedure(s)
        .ok_or_else(|| fail("Pattern 7: the statement lies in no procedure"))?;
    if blocks.inside(s, &["TRY"]).is_some() {
        return Err(fail("Pattern 7: the statement lies in a `TRY` block"));
    }
    if single && blocks.local(opener, s, text(step, x)).is_none() {
        return Err(fail(format!(
            "Pattern 7: the receiver `{}` is no local variable of the procedure",
            text(step, x)
        )));
    }
    // Pattern 8.
    if (r..x_end).any(|k| kind(step, k) == PRAGMA) {
        return Err(fail(
            "Pattern 8: a pragma stands from `RECEIVING` to the receiver",
        ));
    }
    if let Some(k) =
        (r..x_end).find(|&k| has_leading_comment(step, k) || has_trailing_comment(step, k))
    {
        return Err(fail(format!(
            "Pattern 8: a comment is attached to `{}`",
            text(step, k)
        )));
    }

    // The report: `F… RECEIVING r = X )` becomes `X = F…( )`.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let mut after: Vec<Item> = (x..x_end)
        .map(|k| {
            keep(
                k,
                if k == x {
                    glued(step, f)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    let eq_at = after.len();
    after.push(Item::New {
        text: "=".to_string(),
        glued: false,
    });
    after.push(Item::New {
        text: text(step, f).to_string(),
        glued: false,
    });
    after.extend((f + 1..r).map(|k| keep(k, glued(step, k))));
    if edit.range != (f..x_end) || edit.with != after {
        return Err(fail(format!(
            "`F( … RECEIVING r = X )` must become `X = F( … )`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    if output_kind(t, edit, eq_at)? != WORD || output_kind(t, edit, eq_at + 1)? != kind(step, f) {
        return Err(fail(
            "`=` or the call's first word has another kind in the output",
        ));
    }
    Ok(())
}
