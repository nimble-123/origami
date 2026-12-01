//! ABAP-FIX-016: additions of `CLASS … DEFINITION` in the documented order.

use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, keep_all, kind, tail,
    text,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, WORD};
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let anchor = edit.anchor.0 as usize;
    let st = Statement::of(step, anchor).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let f = range.start;

    // Pattern 1.
    if st.keyword().as_deref() != Some("CLASS")
        || f + 2 >= st.period()
        || kind(step, f + 1) != WORD
        || !free(step, f + 2, &["DEFINITION"])
    {
        return Err(fail(
            "Pattern 1: the statement is no `CLASS name DEFINITION` in keyword position",
        ));
    }
    let d = f + 2;
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let additions = additions(step, d + 1, tail(step, st.period()))?;
    // Pattern 4: the additions sorted by rank (each rank occurs once).
    let mut sorted = additions.clone();
    sorted.sort_by_key(|a| a.0);
    let moved: Vec<usize> = (0..additions.len())
        .filter(|&j| additions[j] != sorted[j])
        .collect();
    let (Some(&p), Some(&q)) = (moved.first(), moved.last()) else {
        return Err(fail("Pattern 4: the additions are ordered by rank"));
    };
    let span = additions[p].1.start..additions[q].1.end;
    // Pattern 5.
    if let Some(k) = span
        .clone()
        .find(|&k| has_leading_comment(step, k) || has_trailing_comment(step, k))
    {
        return Err(fail(format!(
            "Pattern 5: a comment is attached to `{}`",
            text(step, k)
        )));
    }

    // The report: the additions from P to Q in the order of their ranks.
    let after: Vec<Item> = sorted[p..=q]
        .iter()
        .flat_map(|a| keep_all(step, a.1.clone()))
        .collect();
    if edit.anchor.0 as usize != span.start || edit.range != span || edit.with != after {
        return Err(fail(format!(
            "the additions {span:?} must be sorted by rank, the edit at {} replaces {:?} by {:?}",
            edit.anchor.0, edit.range, edit.with
        )));
    }
    Ok(())
}

/// The additions from `from` to the tail `z` with their ranks, in the
/// order of the input (Pattern 3).
fn additions(step: &Step, from: usize, z: usize) -> Result<Vec<(u8, Range<usize>)>, Violation> {
    if let Some(k) = (from..z).find(|&k| kind(step, k) != WORD || glued(step, k)) {
        return Err(fail(format!(
            "Pattern 3: `{}` after `DEFINITION` is no unglued word",
            text(step, k)
        )));
    }
    // The table's words are free; the names (c, b, the friends) any word.
    let is = |k: usize, w: &str| k < z && free(step, k, &[w]);
    let one_of = |k: usize, ws: &[&str]| k < z && free(step, k, ws);
    let mut out: Vec<(u8, Range<usize>)> = Vec::new();
    let mut k = from;
    while k < z {
        let (rank, len) = if is(k, "PUBLIC") {
            (1, 1)
        } else if is(k, "INHERITING") && is(k + 1, "FROM") && k + 2 < z {
            (2, 3)
        } else if is(k, "ABSTRACT") {
            (3, 1)
        } else if is(k, "FINAL") {
            (4, 1)
        } else if is(k, "CREATE") && one_of(k + 1, &["PUBLIC", "PROTECTED", "PRIVATE"]) {
            (5, 2)
        } else if is(k, "SHARED") && is(k + 1, "MEMORY") && is(k + 2, "ENABLED") {
            (6, 3)
        } else if is(k, "FOR") && is(k + 1, "TESTING") {
            (7, 2)
        } else if is(k, "RISK")
            && is(k + 1, "LEVEL")
            && one_of(k + 2, &["CRITICAL", "DANGEROUS", "HARMLESS"])
        {
            (8, 3)
        } else if is(k, "DURATION") && one_of(k + 1, &["SHORT", "MEDIUM", "LONG"]) {
            (9, 2)
        } else if is(k, "FOR")
            && one_of(k + 1, &["BEHAVIOR", "EVENTS"])
            && is(k + 2, "OF")
            && k + 3 < z
        {
            (10, 4)
        } else if (is(k, "FRIENDS") && k + 1 < z)
            || (is(k, "GLOBAL") && is(k + 1, "FRIENDS") && k + 2 < z)
        {
            // The friends list runs to the tail.
            (11, z - k)
        } else {
            return Err(fail(format!(
                "Pattern 3: `{}` starts no addition of the table",
                text(step, k)
            )));
        };
        // Each rank once: two forms of one rank (`CREATE PUBLIC CREATE
        // PRIVATE`, `FOR BEHAVIOR OF … FOR EVENTS OF …`) have no order.
        if out.iter().any(|a| a.0 == rank) {
            return Err(fail(format!(
                "Pattern 3: the addition at `{}` occurs twice",
                text(step, k)
            )));
        }
        out.push((rank, k..k + len));
        k += len;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Item, Step};
    use origami_syntax::TokenIndex;

    /// The specification's "Not rewritten" with a comment in the range:
    /// the generic checks reject the edit first (F.2: the period, glued,
    /// would follow the end-of-line comment), so the pipeline never asks
    /// the check; asked directly, it must reject it too.
    #[test]
    fn rejects_a_comment_in_the_range() {
        let src = "CLASS ltcl_b DEFINITION FOR TESTING \" test double\n  FINAL.\nENDCLASS.\n";
        let edits = |step: &Step| {
            let at = |w: &str| {
                (0..)
                    .find(|&i| step.token_text(TokenIndex(i as u32)) == w)
                    .unwrap()
            };
            let (f, z) = (at("FOR"), at("FINAL"));
            vec![Edit {
                rule: "ABAP-FIX-016",
                anchor: TokenIndex(f as u32),
                range: f..z + 1,
                with: [z, f, f + 1].map(|k| Item::keep(step, k)).to_vec(),
            }]
        };
        let message = check_directly(src, edits, super::check)
            .unwrap_err()
            .message;
        assert!(message.starts_with("Pattern 5"), "{message}");
    }
}
