//! ABAP-FIX-025: one declaration per statement.

use super::context::{Blocks, begin_or_end};
use super::terms::{Statement, fail, kind, output_kind, text};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, PRAGMA};
use origami_syntax::{TokenIndex, TriviaPosition};

/// The keywords K of the declarations the rule unchains.
const KEYWORDS: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "INTERFACES",
    "ALIASES",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();
    let st = Statement::of(step, range.start).ok_or_else(|| fail("the statement is missing"))?;
    let k = range.start;
    let c = k + 1;

    // Pattern 1.
    if !st.keyword().is_some_and(|w| KEYWORDS.contains(&w.as_str())) {
        return Err(fail(format!(
            "Pattern 1: `{}` is no declaration keyword in keyword position",
            text(step, k)
        )));
    }
    let colons: Vec<usize> = range.clone().filter(|&i| kind(step, i) == COLON).collect();
    if colons != [c] {
        return Err(fail(
            "Pattern 1: the second token is not a colon, or the statement has another colon",
        ));
    }
    // Pattern 2.
    if let Some(i) = st.comma_in_bracket() {
        return Err(fail(format!(
            "Pattern 2: the comma at {i} stands inside a bracket"
        )));
    }
    let elements = st.split(c + 1);
    if elements.len() < 2 {
        return Err(fail("Pattern 2: a chain of one element"));
    }
    if elements.iter().any(|(r, _)| r.is_empty()) {
        return Err(fail("Pattern 2: an element is empty"));
    }
    // Pattern 3.
    if begin_or_end(step, &range) {
        return Err(fail(
            "Pattern 3: the statement holds `BEGIN OF` or `END OF`",
        ));
    }
    let blocks = Blocks::of(step)?;
    if blocks.level(s) != 0 {
        return Err(fail(format!(
            "Pattern 3: the statement is at structure level {}",
            blocks.level(s)
        )));
    }
    // Pattern 4 (nothing stands between K and C).
    if let Some((r, _)) = elements.iter().find(|(r, _)| kind(step, r.start) == PRAGMA) {
        return Err(fail(format!(
            "Pattern 4: an element starts with the pragma `{}`",
            text(step, r.start)
        )));
    }
    // Pattern 5, read wide: any comment after the colon that names the
    // pseudo comment, in any letter case and spacing.
    if step
        .comments(TokenIndex(c as u32), TriviaPosition::Trailing)
        .any(|x| {
            x.text(&step.text)
                .to_ascii_uppercase()
                .contains("CHAIN_DECL_USAG")
        })
    {
        return Err(fail(
            "Pattern 5: the pseudo comment `\"#EC CHAIN_DECL_USAG` trails the colon",
        ));
    }

    // The report: `K e1. K e2. …`, K new for every element but the first.
    let mut after = Vec::new();
    let mut copies = Vec::new();
    for (n, (r, comma)) in elements.iter().enumerate() {
        if n == 0 {
            after.push(Item::keep(step, k));
        } else {
            copies.push(after.len());
            after.push(Item::New {
                text: text(step, k).to_string(),
                glued: false,
            });
        }
        after.push(Item::Kept {
            token: TokenIndex(r.start as u32),
            glued: false,
        });
        after.extend((r.start + 1..r.end).map(|i| Item::keep(step, i)));
        if let Some(comma) = *comma {
            after.push(Item::converted(step, comma));
        }
    }
    let end = st.period();
    if edit.anchor.0 as usize != k || edit.range != (k..end) || edit.with != after {
        return Err(fail(format!(
            "`{}: e1, e2, …` must become `{0} e1. {0} e2. …` from the keyword, the edit at {} replaces {:?} by {:?}",
            text(step, k),
            edit.anchor.0,
            edit.range,
            edit.with
        )));
    }
    for i in copies {
        if output_kind(t, edit, i)? != kind(step, k) {
            return Err(fail(format!(
                "the copy of `{}` has another kind in the output",
                text(step, k)
            )));
        }
    }
    Ok(())
}
