//! ABAP-FIX-002: `IS NOT` instead of `NOT … IS`.

use super::terms::{
    ASSIGNMENT, COMPARISON, ENDERS, LOGICAL, OPENERS, Statement, fail, free, glued,
    has_trailing_comment, kind, names_exactly, text,
};
use crate::{Change, Edit, Transition, Violation};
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

    // The report: move N behind IS, name N, IS and P.
    if edit.change != Change::MoveAfter(TokenIndex(is as u32)) {
        return Err(fail(format!(
            "`NOT` must move behind `IS`, the edit reports {:?}",
            edit.change
        )));
    }
    if !names_exactly(edit, &[n, is, pred]) {
        return Err(fail(
            "the edit must name `NOT`, `IS` and the predicate, and no other token",
        ));
    }

    // The output: `IS NOT P`, each with its text and kind, unglued, and the
    // operand's first token unglued.
    let at = |i: usize| {
        t.after_index(TokenIndex(i as u32))
            .ok_or_else(|| fail(format!("`{}` is missing from the output", text(step, i))))
    };
    let (out_is, out_not, out_pred, out_x) = (at(is)?, at(n)?, at(pred)?, at(n + 1)?);
    if out_not.0 != out_is.0 + 1 || out_pred.0 != out_not.0 + 1 {
        return Err(fail("the output does not read `IS NOT P`"));
    }
    for (i, o) in [(n, out_not), (is, out_is), (pred, out_pred)] {
        let (a, b) = (&step.tokens()[i], t.after.token(o));
        if a.kind != b.kind || text(step, i) != t.after.token_text(o) {
            return Err(fail(format!(
                "`{}` became `{}`",
                text(step, i),
                t.after.token_text(o)
            )));
        }
    }
    if [out_not, out_is, out_pred, out_x]
        .iter()
        .any(|&o| t.after.token(o).glued)
    {
        return Err(fail(
            "`NOT`, the operand's first token, `IS` or the predicate is glued in the output",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Change, Edit};
    use origami_syntax::TokenIndex;

    /// Moves the first `NOT` behind the first `IS`. The generic checks
    /// reject both inputs first (F.2, F.4), so the pipeline never asks the
    /// check; asked directly, it must reject them too.
    fn not_is(src: &str) -> String {
        let edits = |step: &crate::Step| {
            let find = |w: &str| {
                (0..step.tokens().len() as u32)
                    .map(TokenIndex)
                    .find(|&i| step.token_text(i) == w)
                    .unwrap()
            };
            let (n, is) = (find("NOT"), find("IS"));
            vec![Edit {
                rule: "ABAP-FIX-002",
                anchor: n,
                change: Change::MoveAfter(is),
                names: vec![n, is, TokenIndex(is.0 + 1)],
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
