//! ABAP-FIX-012: method call without `CALL METHOD`.

use super::terms::{
    Statement, fail, free, glued, has_trailing_comment, kind, output_kind, tail, text,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, RPAREN, SELECTOR, WORD};
use origami_syntax::TokenIndex;

/// The additions a parameter list without brackets starts with.
const ADDITIONS: &[&str] = &[
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit.anchor.0 as usize;
    let st = Statement::of(step, c).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    // Pattern 1.
    if c != range.start
        || st.keyword().as_deref() != Some("CALL")
        || c + 1 >= period
        || !free(step, c + 1, &["METHOD"])
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `CALL` in keyword position followed by `METHOD`",
            text(step, c)
        )));
    }
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3: D is h .. d.
    let h = c + 2;
    if h >= period || kind(step, h) != WORD || free(step, h, &["OF"]) {
        return Err(fail(format!(
            "Pattern 3: `{}` after `METHOD` is no word, or `OF`",
            text(step, h)
        )));
    }
    let mut d = h + 1;
    while kind(step, d) == SELECTOR
        && glued(step, d)
        && kind(step, d + 1) == WORD
        && glued(step, d + 1)
    {
        d += 2;
    }
    if let Some(k) = (h..d).find(|&k| {
        kind(step, k) == WORD && (text(step, k).ends_with("->") || text(step, k).ends_with("=>"))
    }) {
        return Err(fail(format!(
            "Pattern 3: `{}` in the method name ends with a selector",
            text(step, k)
        )));
    }
    if d == h + 1 && !text(step, h).contains('_') {
        return Err(fail(format!(
            "Pattern 3: the method name `{}` has no selector and no underscore",
            text(step, h)
        )));
    }
    // Pattern 4.
    let z = tail(step, period);
    let call_bracket = kind(step, d) == LPAREN
        && glued(step, d)
        && d + 1 < period
        && !glued(step, d + 1)
        && st.closer(d).is_some();
    let form_a = call_bracket;
    if !form_a {
        let unglued = kind(step, d) == PERIOD || !glued(step, d);
        if !unglued || (d < z && !free(step, d, ADDITIONS)) {
            return Err(fail(format!(
                "Pattern 4: `{}` after the method name opens no call bracket and no parameter list",
                text(step, d)
            )));
        }
    }
    // Pattern 5.
    if has_trailing_comment(step, c) || has_trailing_comment(step, c + 1) {
        return Err(fail(
            "Pattern 5: `CALL` or `METHOD` has an end-of-line comment",
        ));
    }
    if !form_a && has_trailing_comment(step, d - 1) {
        return Err(fail(
            "Pattern 5: the method name has an end-of-line comment",
        ));
    }

    if form_a {
        // The report: `CALL METHOD` removed.
        if edit.range != (c..c + 2) || !edit.with.is_empty() {
            return Err(fail(format!(
                "`CALL METHOD` alone must be removed, the edit replaces {:?} by {:?}",
                edit.range, edit.with
            )));
        }
        return Ok(());
    }
    // The report: `CALL METHOD D P` becomes `D( P )`.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut after: Vec<Item> = (h..d)
        .map(|k| {
            keep(
                k,
                if k == h {
                    glued(step, c)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    let paren = after.len();
    after.push(new("(", true));
    after.extend((d..z).map(|k| keep(k, k != d && glued(step, k))));
    after.push(new(")", false));
    let end = if d < z { z } else { d };
    if edit.range != (c..end) || edit.with != after {
        return Err(fail(format!(
            "`CALL METHOD D P` must become `D( P )`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    for (k, want) in [(paren, LPAREN), (after.len() - 1, RPAREN)] {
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
    use super::super::terms::check_directly;
    use crate::{Edit, Item, Step};
    use origami_syntax::TokenIndex;

    fn message(src: &str, edits: &dyn Fn(&Step) -> Vec<Edit>) -> String {
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    /// The generic checks reject these inputs first (F.4: a comment would
    /// leave the statement; F.2: a glued `(` after a comment), so the
    /// pipeline never asks the check; asked directly, it must reject them
    /// too.
    #[test]
    fn rejects_comments_the_edit_cannot_place() {
        let form_a = |_: &Step| {
            vec![Edit {
                rule: "ABAP-FIX-012",
                anchor: TokenIndex(0),
                range: 0..2,
                with: Vec::new(),
            }]
        };
        for src in [
            "CALL \" c\n  METHOD lo->m( ).\n",
            "CALL METHOD \" c\n  lo->m( ).\n",
        ] {
            assert!(message(src, &form_a).starts_with("Pattern 5"), "{src}");
        }
        // `CALL METHOD lo_obj->m " comment` / `EXPORTING iv_a = 1.`
        let form_b = |step: &Step| {
            let z = step.statements[0].end - 1;
            let keep = |i: usize, glued: bool| Item::Kept {
                token: TokenIndex(i as u32),
                glued,
            };
            let mut with = vec![keep(2, false), keep(3, true), keep(4, true)];
            with.push(Item::New {
                text: "(".into(),
                glued: true,
            });
            with.extend((5..z).map(|i| keep(i, i != 5 && step.tokens()[i].glued)));
            with.push(Item::New {
                text: ")".into(),
                glued: false,
            });
            vec![Edit {
                rule: "ABAP-FIX-012",
                anchor: TokenIndex(0),
                range: 0..z,
                with,
            }]
        };
        let src = "CALL METHOD lo_obj->m \" comment\n  EXPORTING iv_a = 1.\n";
        assert!(message(src, &form_b).starts_with("Pattern 5"), "{src}");
    }
}
