//! ABAP-FIX-004: assignment instead of `MOVE … TO`, and its chains (E2).

use super::terms::{
    Statement, data_object, fail, free, glued, has_leading_comment, has_trailing_comment, kind,
    name, output_kind, text,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PERIOD, PRAGMA, WORD};
use origami_syntax::TokenIndex;
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let m = edit.anchor.0 as usize;
    let st = Statement::of(step, m).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    // Pattern 1.
    if m != range.start || st.keyword().as_deref() != Some("MOVE") {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `MOVE` in keyword position",
            text(step, m)
        )));
    }
    if range.clone().any(|k| kind(step, k) == COLON) {
        return chain(t, edit, &st);
    }
    // Pattern 2.
    if range.clone().any(|k| kind(step, k) == COMMA) {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Patterns 3 to 5, with the tokens between M and the period.
    let e = element(step, &st, m + 1, period)?;
    let (to, z) = (e.to, e.dest.end);
    // Pattern 6.
    let last = to - 1;
    if has_trailing_comment(step, m) {
        return Err(fail("Pattern 6: `MOVE` has an end-of-line comment"));
    }
    if has_trailing_comment(step, to) && has_trailing_comment(step, last) {
        return Err(fail(
            "Pattern 6: `TO` and the last token of the source both have an end-of-line comment",
        ));
    }
    if glued(step, z) && (has_trailing_comment(step, last) || has_trailing_comment(step, to)) {
        return Err(fail(format!(
            "Pattern 6: `{}` after the destination is glued, and the source or `TO` has an end-of-line comment",
            text(step, z)
        )));
    }

    // The report: `MOVE S TO D` becomes `D = S`, `?TO` gives `?=`.
    let after = e.items(step, glued(step, m));
    if edit.range != (m..z) || edit.with != after {
        return Err(fail(format!(
            "`MOVE S TO D` must become `D {} S`, the edit replaces {:?} by {:?}",
            e.op(step),
            edit.range,
            edit.with
        )));
    }
    if output_kind(t, edit, e.dest.len())? != WORD {
        return Err(fail(format!("`{}` is no word in the output", e.op(step))));
    }
    Ok(())
}

/// `MOVE S TO D` within a statement: the source, the `TO` or `?TO`, the
/// destination.
struct Element {
    source: Range<usize>,
    to: usize,
    dest: Range<usize>,
}

impl Element {
    fn op(&self, step: &Step) -> &'static str {
        if free(step, self.to, &["?TO"]) {
            "?="
        } else {
            "="
        }
    }

    /// Items 1 to 3 of "After": D kept, the first with `first_glued`; a new
    /// `=` or `?=`; S kept, its first token not glued.
    fn items(&self, step: &Step, first_glued: bool) -> Vec<Item> {
        let keep = |k: usize, glued: bool| Item::Kept {
            token: TokenIndex(k as u32),
            glued,
        };
        let (d, s) = (&self.dest, &self.source);
        let mut out: Vec<Item> = d
            .clone()
            .map(|k| {
                keep(
                    k,
                    if k == d.start {
                        first_glued
                    } else {
                        glued(step, k)
                    },
                )
            })
            .collect();
        out.push(Item::New {
            text: self.op(step).to_string(),
            glued: false,
        });
        out.extend(s.clone().map(|k| keep(k, k != s.start && glued(step, k))));
        out
    }
}

/// Conditions 3 to 5 for the tokens from `from` to `end` (exclusive) in the
/// place of the tokens between M and the period.
fn element(step: &Step, st: &Statement, from: usize, end: usize) -> Result<Element, Violation> {
    // Pattern 3.
    let tos: Vec<usize> = st
        .walk(from, end)
        .into_iter()
        .filter(|&(k, d)| d == 0 && free(step, k, &["TO", "?TO"]))
        .map(|(k, _)| k)
        .collect();
    let [to] = tos[..] else {
        return Err(fail(format!(
            "Pattern 3: {} free `TO` or `?TO` at depth 0, not one",
            tos.len()
        )));
    };
    // Pattern 4: the source S is from .. to.
    let first = (from..to)
        .find(|&k| kind(step, k) != PRAGMA)
        .ok_or_else(|| fail("Pattern 4: no source in front of `TO`"))?;
    if free(step, first, &["EXACT"]) {
        return Err(fail("Pattern 4: the source starts with `EXACT`"));
    }
    // Pattern 5: the destination D is to + 1 .. z.
    let d = to + 1;
    let z = data_object(step, d)
        .filter(|_| d < end && name(step, d))
        .ok_or_else(|| {
            fail(format!(
                "Pattern 5: `{}` after `TO` is no data object with a name as its head",
                text(step, d)
            ))
        })?;
    if let Some(k) = (z..end).find(|&k| kind(step, k) != PRAGMA) {
        return Err(fail(format!(
            "Pattern 5: `{}` follows the destination",
            text(step, k)
        )));
    }
    Ok(Element {
        source: from..to,
        to,
        dest: d..z,
    })
}

/// Section "Chains (E2)": `MOVE: e1, e2, … en.` with the colon directly
/// behind `MOVE` becomes `D1 = S1. D2 = S2. …`, each comma kept as a
/// period.
fn chain(t: &Transition, edit: &Edit, st: &Statement) -> Result<(), Violation> {
    let step = t.before;
    let range = st.range();
    let m = range.start;
    let colons: Vec<usize> = range.clone().filter(|&k| kind(step, k) == COLON).collect();
    if colons != [m + 1] {
        return Err(fail(
            "Chains: the colon does not directly follow `MOVE`, or the statement has another colon",
        ));
    }
    if let Some(k) = st.comma_in_bracket() {
        return Err(fail(format!(
            "Chains: the comma at {k} stands inside a bracket"
        )));
    }
    let elements = st.split(m + 2);
    if elements.len() < 2 {
        return Err(fail("Chains: a chain of one element"));
    }
    if elements.iter().any(|(r, _)| r.is_empty()) {
        return Err(fail("Chains: an element is empty"));
    }
    if let Some(k) = range.clone().find(|&k| {
        (k != m && has_leading_comment(step, k))
            || (!matches!(kind(step, k), COMMA | PERIOD) && has_trailing_comment(step, k))
    }) {
        return Err(fail(format!(
            "Chains: a comment is attached to `{}`",
            text(step, k)
        )));
    }
    if let Some(k) = range.clone().find(|&k| kind(step, k) == PRAGMA) {
        return Err(fail(format!(
            "Chains: the statement holds the pragma `{}`",
            text(step, k)
        )));
    }
    let mut parsed = Vec::with_capacity(elements.len());
    for (n, (r, _)) in elements.iter().enumerate() {
        let e = element(step, st, r.start, r.end)
            .map_err(|v| fail(format!("Chains, element {}: {}", n + 1, v.message)))?;
        parsed.push(e);
    }

    // The report: each element's items, each comma kept as a period.
    let mut after = Vec::new();
    let mut words = Vec::new();
    for (n, (e, (_, comma))) in parsed.iter().zip(&elements).enumerate() {
        words.push(after.len() + e.dest.len());
        after.extend(e.items(step, n == 0 && glued(step, m)));
        if let Some(c) = *comma {
            after.push(Item::converted(step, c));
        }
    }
    let end = parsed.last().map_or(m, |e| e.dest.end);
    if edit.range != (m..end) || edit.with != after {
        return Err(fail(format!(
            "`MOVE: S1 TO D1, …` must become `D1 = S1. …`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    for w in words {
        if output_kind(t, edit, w)? != WORD {
            return Err(fail("an assignment operator is no word in the output"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Item, Step};
    use origami_syntax::TokenIndex;

    /// `MOVE S TO D.` as `D = S`, D up to the period. The generic checks
    /// reject these inputs first (F.4, F.2), so the pipeline never asks the
    /// check; asked directly, it must reject them too.
    fn move_to(src: &str) -> String {
        let edits = |step: &Step| {
            let text = |i: usize| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase();
            let to = (1..).find(|&i| text(i) == "TO").unwrap();
            let z = step.statements[0].end - 1;
            let mut with: Vec<Item> = (to + 1..z).map(|k| Item::keep(step, k)).collect();
            with.push(Item::New {
                text: "=".into(),
                glued: false,
            });
            with.extend((1..to).map(|k| Item::Kept {
                token: TokenIndex(k as u32),
                glued: k != 1 && step.tokens()[k].glued,
            }));
            vec![Edit {
                rule: "ABAP-FIX-004",
                anchor: TokenIndex(0),
                range: 0..z,
                with,
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_the_edit_cannot_place() {
        for src in [
            "MOVE \" c\n  a TO b.\n",
            "MOVE a \" source\n  TO b.\n",
            "MOVE a TO \" c\n  b.\n",
            "MOVE a \" c1\n  TO \" c2\n  b .\n",
        ] {
            assert!(move_to(src).starts_with("Pattern 6"), "{src}");
        }
    }

    #[test]
    fn rejects_a_source_of_pragmas_only() {
        assert!(move_to("MOVE ##P TO b.\n").starts_with("Pattern 4"));
    }

    /// `MOVE: a TO b, c TO d.` as `b = a. d = c.`, one token per operand.
    fn chain(src: &str) -> String {
        let edits = |step: &Step| {
            let text = |i: usize| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase();
            let tos: Vec<usize> = (0..step.tokens().len())
                .filter(|&i| text(i) == "TO")
                .collect();
            let mut with = Vec::new();
            for (n, &to) in tos.iter().enumerate() {
                with.push(Item::Kept {
                    token: TokenIndex(to as u32 + 1),
                    glued: false,
                });
                with.push(Item::New {
                    text: "=".into(),
                    glued: false,
                });
                with.push(Item::Kept {
                    token: TokenIndex(to as u32 - 1),
                    glued: false,
                });
                if n + 1 < tos.len() {
                    with.push(Item::converted(step, to + 2));
                }
            }
            vec![Edit {
                rule: "ABAP-FIX-004",
                anchor: TokenIndex(0),
                range: 0..tos[tos.len() - 1] + 2,
                with,
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    /// Comments inside a chain, a pragma: the generic checks reject most of
    /// them first (F.4, F.2); asked directly, the check rejects them too.
    #[test]
    fn rejects_comments_and_pragmas_in_a_chain() {
        for src in [
            "MOVE: \" c\n  a TO b, c TO d.\n",
            "MOVE \" c\n  : a TO b, c TO d.\n",
            "MOVE: a \" c\n  TO b, c TO d.\n",
            "MOVE: a TO b,\n  \" c\n  c TO d.\n",
            "MOVE: a TO b, c TO \" c\n  d.\n",
        ] {
            let message = chain(src);
            assert!(message.starts_with("Chains: a comment"), "{src}: {message}");
        }
    }
}
