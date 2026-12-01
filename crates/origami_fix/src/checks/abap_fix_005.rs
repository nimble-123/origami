//! ABAP-FIX-005: calculation assignment instead of `ADD`, `SUBTRACT`,
//! `MULTIPLY`, `DIVIDE`, and their chains (E2).

use super::terms::{
    Statement, data_object, fail, free, glued, has_leading_comment, has_trailing_comment, kind,
    name, output_kind, text,
};
use crate::{Edit, Item, Release, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PERIOD, PRAGMA, WORD};
use origami_syntax::TokenIndex;
use std::ops::Range;

/// Each keyword with its word J, its calculation assignment and its
/// arithmetic operator.
const FORMS: &[Form] = &[
    ("ADD", "TO", "+=", "+"),
    ("SUBTRACT", "FROM", "-=", "-"),
    ("MULTIPLY", "BY", "*=", "*"),
    ("DIVIDE", "BY", "/=", "/"),
];

type Form = (&'static str, &'static str, &'static str, &'static str);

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
    let &form = FORMS
        .iter()
        .find(|f| keyword.as_deref() == Some(f.0))
        .ok_or_else(|| {
            fail(format!(
                "Pattern 1: `{}` is not the statement's first token `ADD`, `SUBTRACT`, `MULTIPLY` or `DIVIDE` in keyword position",
                text(step, k)
            ))
        })?;
    let (word, j_word, ..) = form;
    if range.clone().any(|i| kind(step, i) == COLON) {
        return chain(t, edit, &st, form);
    }
    // Pattern 2.
    if range.clone().any(|i| kind(step, i) == COMMA) {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Patterns 3 and 4, with the tokens between K and the period.
    let e = element(step, form, k + 1, period)?;
    let (j, z) = (e.j, e.b.end);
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
    if e.add
        && glued(step, z)
        && (has_trailing_comment(step, j - 1) || has_trailing_comment(step, j))
    {
        return Err(fail(format!(
            "Pattern 5: `{}` after the second operand is glued, and the first operand or `{j_word}` has an end-of-line comment",
            text(step, z)
        )));
    }

    // The report, by release: `D op= S`, or `D = D op S` with D copied.
    let long = long(t);
    let out = e.items(step, form, long, glued(step, k));
    if edit.range != (k..z) || edit.with != out.items {
        return Err(fail(format!(
            "`{word}` must become `{}` (abap_release {}), the edit replaces {:?} by {:?}",
            shape(form, long),
            release(t),
            edit.range,
            edit.with
        )));
    }
    out.verify(t, edit, step, 0)
}

/// Below 7.54, or without `abap_release`, the long form `D = D op S`.
fn long(t: &Transition) -> bool {
    !t.before
        .release
        .is_some_and(|r| r >= CALCULATION_ASSIGNMENT)
}

fn release(t: &Transition) -> String {
    t.before
        .release
        .map_or("not set".to_string(), |r| r.to_string())
}

fn shape(form: Form, long: bool) -> String {
    let (_, _, assign, op) = form;
    if long {
        format!("D = D {op} S")
    } else {
        format!("D {assign} S")
    }
}

/// `K A J B` within a statement: the operands A and B, the word J, and
/// whether D is B (`ADD`, `SUBTRACT`) or A.
struct Element {
    a: Range<usize>,
    j: usize,
    b: Range<usize>,
    add: bool,
}

/// The items of one element's "After", with the indices of the items that
/// are new words and of the copies of D (with the token they copy).
struct Items {
    items: Vec<Item>,
    words: Vec<usize>,
    copies: Vec<(usize, usize)>,
}

impl Items {
    /// The output: the operators are words, the copies have D's kinds;
    /// `offset` is the index of the first item in the edit's sequence.
    fn verify(
        &self,
        t: &Transition,
        edit: &Edit,
        step: &Step,
        offset: usize,
    ) -> Result<(), Violation> {
        for &w in &self.words {
            if output_kind(t, edit, offset + w)? != WORD {
                return Err(fail("an operator is no word in the output"));
            }
        }
        for &(c, i) in &self.copies {
            if output_kind(t, edit, offset + c)? != kind(step, i) {
                return Err(fail(format!(
                    "the copy of `{}` has another kind in the output",
                    text(step, i)
                )));
            }
        }
        Ok(())
    }
}

impl Element {
    /// The target D and the source S.
    fn parts(&self) -> (Range<usize>, Range<usize>) {
        if self.add {
            (self.b.clone(), self.a.clone())
        } else {
            (self.a.clone(), self.b.clone())
        }
    }

    /// "After" for the element: D kept, its first token with
    /// `first_glued`; the operator (and in the long form `=`, the copy of D
    /// and the arithmetic operator); S kept, its first token not glued.
    fn items(&self, step: &Step, form: Form, long: bool, first_glued: bool) -> Items {
        let (_, _, assign, op) = form;
        let (d, s) = self.parts();
        let new = |text: &str| Item::New {
            text: text.to_string(),
            glued: false,
        };
        let mut items: Vec<Item> = d
            .clone()
            .map(|i| Item::Kept {
                token: TokenIndex(i as u32),
                glued: if i == d.start {
                    first_glued
                } else {
                    glued(step, i)
                },
            })
            .collect();
        let mut words = Vec::new();
        let mut copies = Vec::new();
        if long {
            words.push(items.len());
            items.push(new("="));
            for i in d.clone() {
                copies.push((items.len(), i));
                items.push(Item::New {
                    text: text(step, i).to_string(),
                    glued: i != d.start && glued(step, i),
                });
            }
            words.push(items.len());
            items.push(new(op));
        } else {
            words.push(items.len());
            items.push(new(assign));
        }
        items.extend(s.clone().map(|i| Item::Kept {
            token: TokenIndex(i as u32),
            glued: i != s.start && glued(step, i),
        }));
        Items {
            items,
            words,
            copies,
        }
    }
}

/// Conditions 3 and 4 for the tokens from `from` to `end` (exclusive) in
/// the place of the tokens after K.
fn element(step: &Step, form: Form, from: usize, end: usize) -> Result<Element, Violation> {
    let (word, j_word, ..) = form;
    // Pattern 3: A is from .. j, B is j + 1 .. z.
    let operand = |i: usize, which: &str| {
        data_object(step, i).filter(|_| i < end).ok_or_else(|| {
            fail(format!(
                "Pattern 3: `{}` does not start a data object {which}",
                text(step, i)
            ))
        })
    };
    let j = operand(from, "after the keyword")?;
    if j >= end || !free(step, j, &[j_word]) {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the first operand, not a free `{j_word}`",
            text(step, j)
        )));
    }
    let b = j + 1;
    let z = operand(b, &format!("after `{j_word}`"))?;
    if let Some(i) = (z..end).find(|&i| kind(step, i) != PRAGMA) {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the second operand",
            text(step, i)
        )));
    }
    // Pattern 4.
    let e = Element {
        a: from..j,
        j,
        b: b..z,
        add: matches!(word, "ADD" | "SUBTRACT"),
    };
    let d = e.parts().0;
    if !name(step, d.start) {
        return Err(fail(format!(
            "Pattern 4: the head of the target `{}` is no name",
            text(step, d.start)
        )));
    }
    Ok(e)
}

/// Section "Chains (E2)": `K: e1, e2, … en.` with the colon directly behind
/// K, rewritten as a chain of ABAP-FIX-004: each element's "After", each
/// comma kept as a period.
fn chain(t: &Transition, edit: &Edit, st: &Statement, form: Form) -> Result<(), Violation> {
    let step = t.before;
    let range = st.range();
    let k = range.start;
    let word = form.0;
    let colons: Vec<usize> = range.clone().filter(|&i| kind(step, i) == COLON).collect();
    if colons != [k + 1] {
        return Err(fail(format!(
            "Chains: the colon does not directly follow `{word}`, or the statement has another colon"
        )));
    }
    if let Some(i) = st.comma_in_bracket() {
        return Err(fail(format!(
            "Chains: the comma at {i} stands inside a bracket"
        )));
    }
    let elements = st.split(k + 2);
    if elements.len() < 2 {
        return Err(fail("Chains: a chain of one element"));
    }
    if elements.iter().any(|(r, _)| r.is_empty()) {
        return Err(fail("Chains: an element is empty"));
    }
    if let Some(i) = range.clone().find(|&i| {
        (i != k && has_leading_comment(step, i))
            || (!matches!(kind(step, i), COMMA | PERIOD) && has_trailing_comment(step, i))
    }) {
        return Err(fail(format!(
            "Chains: a comment is attached to `{}`",
            text(step, i)
        )));
    }
    if let Some(i) = range.clone().find(|&i| kind(step, i) == PRAGMA) {
        return Err(fail(format!(
            "Chains: the statement holds the pragma `{}`",
            text(step, i)
        )));
    }
    let mut parsed = Vec::with_capacity(elements.len());
    for (n, (r, _)) in elements.iter().enumerate() {
        let e = element(step, form, r.start, r.end)
            .map_err(|v| fail(format!("Chains, element {}: {}", n + 1, v.message)))?;
        parsed.push(e);
    }

    // The report: each element's "After" for the release, each comma kept
    // as a period; the first item of e1 with K's `glued` flag, the first
    // item of every later element not glued (as in ABAP-FIX-004).
    let long = long(t);
    let mut after = Vec::new();
    let mut parts = Vec::new();
    for (n, (e, (_, comma))) in parsed.iter().zip(&elements).enumerate() {
        let items = e.items(step, form, long, n == 0 && glued(step, k));
        let offset = after.len();
        after.extend(items.items.iter().cloned());
        parts.push((offset, items));
        if let Some(c) = *comma {
            after.push(Item::converted(step, c));
        }
    }
    let end = parsed.last().map_or(k, |e| e.b.end);
    if edit.range != (k..end) || edit.with != after {
        return Err(fail(format!(
            "`{word}: …` must become `{}. …` for each element (abap_release {}), the edit replaces {:?} by {:?}",
            shape(form, long),
            release(t),
            edit.range,
            edit.with
        )));
    }
    for (offset, items) in parts {
        items.verify(t, edit, step, offset)?;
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

    /// `ADD: a TO b, c TO d.` as `b = b + a. d = d + c.` (no release), one
    /// token per operand.
    fn chain(src: &str) -> String {
        let edits = |step: &Step| {
            let text = |i: usize| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase();
            let js: Vec<usize> = (0..step.tokens().len())
                .filter(|&i| text(i) == "TO")
                .collect();
            let new = |t: &str| Item::New {
                text: t.into(),
                glued: false,
            };
            let unglued = |i: usize| Item::Kept {
                token: TokenIndex(i as u32),
                glued: false,
            };
            let mut with = Vec::new();
            for (n, &j) in js.iter().enumerate() {
                with.push(unglued(j + 1));
                with.push(new("="));
                with.push(new(step.token_text(TokenIndex(j as u32 + 1))));
                with.push(new("+"));
                with.push(unglued(j - 1));
                if n + 1 < js.len() {
                    with.push(Item::converted(step, j + 2));
                }
            }
            vec![Edit {
                rule: "ABAP-FIX-005",
                anchor: TokenIndex(0),
                range: 0..js[js.len() - 1] + 2,
                with,
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    /// Comments inside a chain: the generic checks reject most of them
    /// first (F.4, F.2); asked directly, the check rejects them too.
    #[test]
    fn rejects_comments_in_a_chain() {
        for src in [
            "ADD: \" c\n  a TO b, c TO d.\n",
            "ADD \" c\n  : a TO b, c TO d.\n",
            "ADD: a \" c\n  TO b, c TO d.\n",
            "ADD: a TO b,\n  \" c\n  c TO d.\n",
            "ADD: a TO b, c TO \" c\n  d.\n",
        ] {
            let message = chain(src);
            assert!(message.starts_with("Chains: a comment"), "{src}: {message}");
        }
    }
}
