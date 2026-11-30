//! ABAP-FIX-002: `IS NOT` instead of `NOT … IS`.

use super::terms::{
    ASSIGNMENT, COMPARISON, ENDERS, LOGICAL, OPENERS, Statement, fail, free, glued,
    has_trailing_comment, kind, text,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, PRAGMA};
use origami_syntax::TokenIndex;

const PREDICATES: &[&str] = &[
    "INITIAL",
    "BOUND",
    "ASSIGNED",
    "SUPPLIED",
    "REQUESTED",
    "NULL",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let n = edit.anchor.0 as usize;

    // Pattern 1.
    if !free(step, n, &["NOT"]) {
        return Err(fail(format!(
            "Pattern 1: `{}` is not a free `NOT`",
            text(step, n)
        )));
    }
    if glued(step, n) || glued(step, n + 1) {
        return Err(fail(
            "Pattern 1: `NOT` is glued to the token before or after it",
        ));
    }
    let st = Statement::of(step, n).ok_or_else(|| fail("the anchor is in no statement"))?;
    let region = st.region_of(n).ok_or_else(|| {
        fail("Pattern 1: `NOT` is in no logical region (statement out of scope, no opener, or inside a nested bracket)")
    })?;
    // Pattern 2: a logical `NOT`.
    let p = n - 1;
    let logical = region.start == n
        || free(step, p, &["AND", "OR", "EQUIV", "NOT"])
        || (kind(step, p) == LPAREN && !st.nested(p) && region.contains(p))
        || (kind(step, p) == COLON && region.start == p);
    if !logical {
        return Err(fail(format!(
            "Pattern 2: `NOT` follows `{}`, so it is no logical `NOT`",
            text(step, p)
        )));
    }
    // Pattern 3: the first free `IS` at depth 0 after N inside the region.
    let level = st.walk(n + 1, st.range().end - 1);
    let level: Vec<(usize, usize)> = level
        .into_iter()
        .take_while(|&(k, _)| region.contains(k))
        .collect();
    let is = level
        .iter()
        .find(|&&(k, d)| d == 0 && free(step, k, &["IS"]))
        .map(|&(k, _)| k)
        .ok_or_else(|| fail("Pattern 3: no free `IS` at depth 0 after `NOT` in its region"))?;
    if glued(step, is) || glued(step, is + 1) {
        return Err(fail(
            "Pattern 3: `IS` is glued to the token before or after it",
        ));
    }
    // Pattern 4: the operand X is n + 1 .. is.
    if is == n + 1 {
        return Err(fail("Pattern 4: no operand between `NOT` and `IS`"));
    }
    if kind(step, n + 1) == LPAREN && !st.nested(n + 1) {
        return Err(fail("Pattern 4: the operand starts with a plain `(`"));
    }
    // Pattern 5.
    let forbidden = [COMPARISON, ASSIGNMENT, LOGICAL, OPENERS, ENDERS];
    if let Some(&(k, _)) = level
        .iter()
        .take_while(|&&(k, _)| k < is)
        .find(|&&(k, d)| d == 0 && forbidden.iter().any(|set| free(step, k, set)))
    {
        return Err(fail(format!(
            "Pattern 5: the operand holds `{}` at depth 0",
            text(step, k)
        )));
    }
    if let Some(k) = (n + 1..is).find(|&k| matches!(kind(step, k), PERIOD | COMMA | COLON | PRAGMA))
    {
        return Err(fail(format!(
            "Pattern 5: the operand holds `{}`",
            text(step, k)
        )));
    }
    // Pattern 6: the predicate P.
    let pred = is + 1;
    if !(free(step, pred, PREDICATES)
        || (free(step, pred, &["INSTANCE"]) && free(step, pred + 1, &["OF"])))
    {
        return Err(fail(format!(
            "Pattern 6: `IS` is followed by `{}`, no predicate of the rule",
            text(step, pred)
        )));
    }
    // Pattern 7.
    if has_trailing_comment(step, n) && has_trailing_comment(step, p) {
        return Err(fail(
            "Pattern 7: `NOT` and the token before it both have an end-of-line comment",
        ));
    }

    // The report: `NOT X IS` becomes `X IS NOT`. X and `IS` are kept with
    // their `glued` flags (the first token of X and `IS` are unglued, by
    // conditions 1 and 3); N goes without its comments, so it is written
    // anew, unglued and with its text. P is outside the range and does not
    // change.
    let mut after: Vec<Item> = (n + 1..=is)
        .map(|j| Item::Kept {
            token: TokenIndex(j as u32),
            glued: glued(step, j),
        })
        .collect();
    after.push(Item::New {
        text: text(step, n).to_string(),
        glued: false,
    });
    if edit.range != (n..is + 1) || edit.with != after {
        return Err(fail(format!(
            "`NOT X IS` must become `X IS NOT`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Item};
    use origami_syntax::TokenIndex;

    /// Moves the first `NOT` behind the first `IS`. For the second input
    /// the generic checks reject the edit first (F.4), so the pipeline
    /// never asks the check; asked directly, it must reject it too.
    fn not_is(src: &str) -> String {
        let edits = |step: &crate::Step| {
            let find = |w: &str| {
                (0..step.tokens().len())
                    .find(|&i| step.token_text(TokenIndex(i as u32)) == w)
                    .unwrap()
            };
            let (n, is) = (find("NOT"), find("IS"));
            let mut with: Vec<Item> = (n + 1..=is).map(|j| Item::keep(step, j)).collect();
            with.push(Item::New {
                text: "NOT".into(),
                glued: false,
            });
            vec![Edit {
                rule: "ABAP-FIX-002",
                anchor: TokenIndex(n as u32),
                range: n..is + 1,
                with,
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_a_glued_not() {
        assert!(not_is("IF (NOT a IS INITIAL ).\nENDIF.\n").starts_with("Pattern 1"));
    }

    #[test]
    fn rejects_two_end_of_line_comments() {
        let src = "IF \" c1\n  NOT \" c2\n  a IS INITIAL.\nENDIF.\n";
        assert!(not_is(src).starts_with("Pattern 7"));
    }
}
