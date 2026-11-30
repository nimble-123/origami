//! ABAP-FIX-004: assignment instead of `MOVE … TO`.

use super::terms::{
    Statement, data_object, fail, free, glued, has_trailing_comment, kind, output_kind, text,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA, WORD};
use origami_syntax::TokenIndex;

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
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let tos: Vec<usize> = st
        .walk(m, period)
        .into_iter()
        .filter(|&(k, d)| d == 0 && free(step, k, &["TO", "?TO"]))
        .map(|(k, _)| k)
        .collect();
    let [to] = tos[..] else {
        return Err(fail(format!(
            "Pattern 3: the statement has {} free `TO` or `?TO` at depth 0, not one",
            tos.len()
        )));
    };
    // Pattern 4: the source S is m + 1 .. to.
    let first = (m + 1..to)
        .find(|&k| kind(step, k) != PRAGMA)
        .ok_or_else(|| fail("Pattern 4: no source between `MOVE` and `TO`"))?;
    if free(step, first, &["EXACT"]) {
        return Err(fail("Pattern 4: the source starts with `EXACT`"));
    }
    // Pattern 5: the destination D is to + 1 .. z.
    let d = to + 1;
    let z = data_object(step, d)
        .filter(|_| kind(step, d) == WORD)
        .ok_or_else(|| {
            fail(format!(
                "Pattern 5: `{}` after `TO` is no data object with a word as its head",
                text(step, d)
            ))
        })?;
    if let Some(k) = (z..period).find(|&k| kind(step, k) != PRAGMA) {
        return Err(fail(format!(
            "Pattern 5: `{}` follows the destination",
            text(step, k)
        )));
    }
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
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let op = if free(step, to, &["?TO"]) { "?=" } else { "=" };
    let mut after: Vec<Item> = (d..z)
        .map(|k| {
            keep(
                k,
                if k == d {
                    glued(step, m)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    after.push(Item::New {
        text: op.to_string(),
        glued: false,
    });
    after.extend((m + 1..to).map(|k| keep(k, k != m + 1 && glued(step, k))));
    if edit.range != (m..z) || edit.with != after {
        return Err(fail(format!(
            "`MOVE S TO D` must become `D {op} S`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    if output_kind(t, edit, z - d)? != WORD {
        return Err(fail(format!("`{op}` is no word in the output")));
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
}
