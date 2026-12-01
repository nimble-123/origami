//! ABAP-FIX-007: no brackets around a whole logical expression.

use super::terms::{
    Statement, data_object, fail, free, glued, has_leading_comment, has_trailing_comment, kind,
    text,
};
use crate::{Edit, Transition, Violation};
use origami_abap::kinds::{COMMA, LPAREN, PERIOD, PRAGMA, RPAREN};
use origami_syntax::TokenIndex;

/// One edit removes L, the other M; each anchor is its own range, and the
/// edit for M finds its L and checks the pattern there.
pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let a = edit.anchor.0 as usize;
    let st = Statement::of(step, a).ok_or_else(|| fail("the anchor is in no statement"))?;
    let l = match kind(step, a) {
        LPAREN => a,
        RPAREN => st
            .opener(a)
            .ok_or_else(|| fail("the `)` closes no bracket"))?,
        _ => {
            return Err(fail(format!(
                "the anchor `{}` is neither `(` nor `)`",
                text(step, a)
            )));
        }
    };

    // Pattern 1.
    if kind(step, l) != LPAREN || st.nested(l) {
        return Err(fail("Pattern 1: the bracket is no plain `(`"));
    }
    let region = st
        .regions()
        .into_iter()
        .find(|r| r.start == l)
        .ok_or_else(|| fail("Pattern 1: the `(` is not the first token of a logical region"))?;
    // Pattern 2: the opener is the token before the region.
    let opener = l - 1;
    if free(step, opener, &["WHERE"]) && st.enclosing(opener).is_some_and(|o| st.nested(o)) {
        return Err(fail(
            "Pattern 2: the region's opener is a `WHERE` in a nested bracket",
        ));
    }
    // Pattern 3.
    let m = st
        .closer(l)
        .ok_or_else(|| fail("Pattern 3: the `(` is not closed"))?;
    let at = region
        .members
        .binary_search(&m)
        .map_err(|_| fail("Pattern 3: the `)` that closes the `(` is not in the region"))?;
    if let Some(&k) = region.members[at + 1..]
        .iter()
        .find(|&&k| kind(step, k) != PRAGMA)
    {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the `)` in the region",
            text(step, k)
        )));
    }
    // Pattern 4: the content C is l + 1 .. m.
    if m == l + 1 {
        return Err(fail("Pattern 4: the brackets are empty"));
    }
    if data_object(step, l + 1) == Some(m) {
        return Err(fail("Pattern 4: the content is one data object"));
    }
    if kind(step, l + 1) == LPAREN && !st.nested(l + 1) && st.closer(l + 1) == Some(m - 1) {
        return Err(fail(
            "Pattern 4: the content is enclosed by one pair of plain brackets",
        ));
    }
    // Pattern 5.
    if glued(step, l + 1) || glued(step, m) {
        return Err(fail("Pattern 5: the content is glued to a bracket"));
    }
    let after_m = glued(step, m + 1);
    if after_m && !matches!(kind(step, m + 1), PERIOD | COMMA) {
        return Err(fail(format!(
            "Pattern 5: `{}` is glued to the `)`",
            text(step, m + 1)
        )));
    }
    // Pattern 6.
    if has_trailing_comment(step, l) && has_trailing_comment(step, l - 1) {
        return Err(fail(
            "Pattern 6: the `(` and the token before it both have an end-of-line comment",
        ));
    }
    if has_trailing_comment(step, m) && has_trailing_comment(step, m - 1) {
        return Err(fail(
            "Pattern 6: the `)` and the last token of the content both have an end-of-line comment",
        ));
    }
    if after_m && (has_leading_comment(step, m) || has_trailing_comment(step, m - 1)) {
        return Err(fail(format!(
            "Pattern 6: `{}` after the `)` is glued, and a comment stands in front of the `)`",
            text(step, m + 1)
        )));
    }

    // The report: the anchor alone, removed; the other bracket of the pair
    // is gone from the output as well (its own edit).
    if edit.range != (a..a + 1) || !edit.with.is_empty() {
        return Err(fail(format!(
            "the `{}` alone must be removed, the edit replaces {:?} by {:?}",
            text(step, a),
            edit.range,
            edit.with
        )));
    }
    let other = if a == l { m } else { l };
    if t.after_index(TokenIndex(other as u32)).is_some() {
        return Err(fail(format!(
            "the `{}` of the pair stays in the output",
            text(step, other)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Step};
    use origami_abap::kinds::{LPAREN, RPAREN};
    use origami_syntax::TokenIndex;

    /// Removes the first `(` and the last `)`. The generic checks reject
    /// these inputs first (F.2: a token glued after a comment or merged
    /// with its neighbour), so the pipeline never asks the check; asked
    /// directly, it must reject them too.
    fn unbracket(src: &str) -> String {
        let edits = |step: &Step| {
            let k = |kind| (0..step.tokens().len()).filter(move |&i| step.tokens()[i].kind == kind);
            let (l, m) = (k(LPAREN).next().unwrap(), k(RPAREN).next_back().unwrap());
            [l, m]
                .map(|a| Edit {
                    rule: "ABAP-FIX-007",
                    anchor: TokenIndex(a as u32),
                    range: a..a + 1,
                    with: Vec::new(),
                })
                .to_vec()
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_glued_brackets() {
        for src in [
            "CHECK (a = b ).\n",
            "CHECK ( a = b )##P.\n",
            "CHECK ( a = b).\n",
        ] {
            assert!(unbracket(src).starts_with("Pattern 5"), "{src}");
        }
    }

    #[test]
    fn rejects_a_dynamic_condition() {
        let src = "LOOP AT itab INTO wa WHERE (lv_cond).\nENDLOOP.\n";
        assert!(unbracket(src).starts_with("Pattern 4"));
    }

    #[test]
    fn rejects_comments_the_edits_cannot_place() {
        for src in [
            "CHECK ( a = b \" still needed?\n   ).\n",
            "CHECK ( a = b\n  \" c\n  ).\n",
            "CHECK \" c1\n  ( \" c2\n  a = b ) .\n",
            "CHECK ( a = b \" c1\n  ) \" c2\n  .\n",
        ] {
            assert!(unbracket(src).starts_with("Pattern 6"), "{src}");
        }
    }
}
