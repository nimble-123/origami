//! ABAP-FIX-005: calculation assignment instead of `ADD`, `SUBTRACT`,
//! `MULTIPLY`, `DIVIDE`.

use super::terms::{
    Statement, data_object, fail, free, glued, has_trailing_comment, kind, output_kind, text,
};
use crate::{Edit, Item, Release, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA, WORD};
use origami_syntax::TokenIndex;

/// Each keyword with its word J, its calculation assignment and its
/// arithmetic operator.
const FORMS: &[(&str, &str, &str, &str)] = &[
    ("ADD", "TO", "+=", "+"),
    ("SUBTRACT", "FROM", "-=", "-"),
    ("MULTIPLY", "BY", "*=", "*"),
    ("DIVIDE", "BY", "/=", "/"),
];

/// From this release on the rule writes the calculation assignment.
const CALCULATION_ASSIGNMENT: Release = Release::new(7, 54);

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let k = edit.anchor.0 as usize;
    let st = Statement::of(step, k).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    // Pattern 1.
    let keyword = st.keyword().filter(|_| k == range.start);
    let &(word, j_word, assign, op) = FORMS
        .iter()
        .find(|f| keyword.as_deref() == Some(f.0))
        .ok_or_else(|| {
            fail(format!(
                "Pattern 1: `{}` is not the statement's first token `ADD`, `SUBTRACT`, `MULTIPLY` or `DIVIDE` in keyword position",
                text(step, k)
            ))
        })?;
    // Pattern 2.
    if range
        .clone()
        .any(|i| matches!(kind(step, i), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3: A is k + 1 .. j, B is j + 1 .. z.
    let operand = |i: usize, which: &str| {
        data_object(step, i).ok_or_else(|| {
            fail(format!(
                "Pattern 3: `{}` does not start a data object {which}",
                text(step, i)
            ))
        })
    };
    let a = k + 1;
    let j = operand(a, "after the keyword")?;
    if !free(step, j, &[j_word]) {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the first operand, not a free `{j_word}`",
            text(step, j)
        )));
    }
    let b = j + 1;
    let z = operand(b, &format!("after `{j_word}`"))?;
    if let Some(i) = (z..period).find(|&i| kind(step, i) != PRAGMA) {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the second operand",
            text(step, i)
        )));
    }
    // Pattern 4: the target D and the source S.
    let add = matches!(word, "ADD" | "SUBTRACT");
    let (d, s) = if add { (b..z, a..j) } else { (a..j, b..z) };
    if kind(step, d.start) != WORD {
        return Err(fail(format!(
            "Pattern 4: the head of the target `{}` is no word",
            text(step, d.start)
        )));
    }
    // Pattern 5.
    if has_trailing_comment(step, k) {
        return Err(fail(format!(
            "Pattern 5: `{word}` has an end-of-line comment"
        )));
    }
    if has_trailing_comment(step, j) && has_trailing_comment(step, j - 1) {
        return Err(fail(format!(
            "Pattern 5: `{j_word}` and the last token of the first operand both have an end-of-line comment"
        )));
    }
    if add && glued(step, z) && (has_trailing_comment(step, j - 1) || has_trailing_comment(step, j))
    {
        return Err(fail(format!(
            "Pattern 5: `{}` after the second operand is glued, and the first operand or `{j_word}` has an end-of-line comment",
            text(step, z)
        )));
    }

    // The report, by release: `D op= S`, or `D = D op S` with D copied.
    let long = !t
        .before
        .release
        .is_some_and(|r| r >= CALCULATION_ASSIGNMENT);
    let new = |text: &str| Item::New {
        text: text.to_string(),
        glued: false,
    };
    let mut after: Vec<Item> = d
        .clone()
        .map(|i| Item::Kept {
            token: TokenIndex(i as u32),
            glued: if i == d.start {
                glued(step, k)
            } else {
                glued(step, i)
            },
        })
        .collect();
    // The items that are new words, and the copies of D.
    let mut words = Vec::new();
    let mut copies = Vec::new();
    if long {
        words.push(after.len());
        after.push(new("="));
        for i in d.clone() {
            copies.push((after.len(), i));
            after.push(Item::New {
                text: text(step, i).to_string(),
                glued: i != d.start && glued(step, i),
            });
        }
        words.push(after.len());
        after.push(new(op));
    } else {
        words.push(after.len());
        after.push(new(assign));
    }
    after.extend(s.clone().map(|i| Item::Kept {
        token: TokenIndex(i as u32),
        glued: i != s.start && glued(step, i),
    }));
    let form = if long {
        format!("D = D {op} S")
    } else {
        format!("D {assign} S")
    };
    let release = t
        .before
        .release
        .map_or("not set".to_string(), |r| r.to_string());
    if edit.range != (k..z) || edit.with != after {
        return Err(fail(format!(
            "`{word}` must become `{form}` (abap_release {release}), the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    // The output: the operators are words, the copies have D's kinds.
    for w in words {
        if output_kind(t, edit, w)? != WORD {
            return Err(fail("an operator is no word in the output"));
        }
    }
    for (c, i) in copies {
        if output_kind(t, edit, c)? != kind(step, i) {
            return Err(fail(format!(
                "the copy of `{}` has another kind in the output",
                text(step, i)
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

    /// `ADD A TO B.` as `B += A`, or `MULTIPLY A BY B.` as `A *= B`, each
    /// operand one token. The generic checks reject these inputs first (F.4,
    /// F.2), so the pipeline never asks the check; asked directly, it must
    /// reject them too, before it reads the release.
    fn calc(src: &str) -> String {
        let edits = |step: &Step| {
            let at = |w: &str| {
                (0..)
                    .find(|&i| step.token_text(TokenIndex(i as u32)) == w)
                    .unwrap()
            };
            let (d, s, op, j) = if step.token_text(TokenIndex(0)) == "ADD" {
                let j = at("TO");
                (j + 1, 1, "+=", j)
            } else {
                let j = at("BY");
                (1, j + 1, "*=", j)
            };
            vec![Edit {
                rule: "ABAP-FIX-005",
                anchor: TokenIndex(0),
                range: 0..j + 2,
                with: vec![
                    Item::keep(step, d),
                    Item::New {
                        text: op.into(),
                        glued: false,
                    },
                    Item::Kept {
                        token: TokenIndex(s as u32),
                        glued: false,
                    },
                ],
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_the_edit_cannot_place() {
        for src in [
            "ADD 1 \" one more\n  TO x.\n",
            "ADD \" c\n  1 TO x.\n",
            "ADD 1 TO \" c\n  x.\n",
            "MULTIPLY a \" c1\n  BY \" c2\n  2.\n",
        ] {
            assert!(calc(src).starts_with("Pattern 5"), "{src}");
        }
    }
}
