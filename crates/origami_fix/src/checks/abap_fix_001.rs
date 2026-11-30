//! ABAP-FIX-001: comparison operators as symbols.

use super::terms::{
    Statement, fail, free, glued, kind, neighbours, operand_end, operand_start, text,
};
use crate::{Edit, Item, Transition, Violation};

/// The table of "After": each operator word and its symbol.
const AFTER: &[(&str, &str)] = &[
    ("EQ", "="),
    ("NE", "<>"),
    ("><", "<>"),
    ("LT", "<"),
    ("GT", ">"),
    ("LE", "<="),
    ("=<", "<="),
    ("GE", ">="),
    ("=>", ">="),
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let a = edit.anchor.0 as usize;
    let word = text(step, a);

    // Pattern 1: a free operator word.
    let symbol = AFTER
        .iter()
        .find(|(from, _)| free(step, a, &[from]))
        .map(|&(_, to)| to)
        .ok_or_else(|| {
            fail(format!(
                "Pattern 1: `{word}` is not a free EQ, NE, LT, GT, LE, GE, ><, =< or =>"
            ))
        })?;
    // Pattern 2.
    if glued(step, a) || glued(step, a + 1) {
        return Err(fail(format!(
            "Pattern 2: `{word}` is glued to the token before or after it"
        )));
    }
    // Pattern 3.
    let st = Statement::of(step, a).ok_or_else(|| fail("the anchor is in no statement"))?;
    if !st.in_scope() {
        return Err(fail(format!(
            "Pattern 3: `{word}` is in a statement out of scope"
        )));
    }
    if st.region_of(a).is_none() {
        return Err(fail(format!(
            "Pattern 3: `{word}` is in no logical region (no opener before it, or inside a nested bracket)"
        )));
    }
    // Pattern 4.
    let (prev, next) = neighbours(step, a);
    if !prev.is_some_and(|p| operand_end(step, p)) {
        let p = prev.map_or("", |p| text(step, p));
        return Err(fail(format!(
            "Pattern 4: `{p}` before `{word}` is no operand end"
        )));
    }
    if !next.is_some_and(|n| operand_start(step, n)) {
        let n = next.map_or("", |n| text(step, n));
        return Err(fail(format!(
            "Pattern 4: `{n}` after `{word}` is no operand start"
        )));
    }

    // The report: the anchor alone, replaced by a new token with the table's
    // symbol and the anchor's `glued` flag.
    let after = [Item::New {
        text: symbol.to_string(),
        glued: glued(step, a),
    }];
    if edit.range != (a..a + 1) || edit.with != after {
        return Err(fail(format!(
            "`{word}` alone must be replaced by `{symbol}`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    // The output (the generic checks put the symbol there): a word.
    let out = t
        .output(edit)
        .ok_or_else(|| fail("the edit is missing from the output"))?;
    if t.after.tokens()[out.start].kind != kind(step, a) {
        return Err(fail(format!("`{symbol}` is no word in the output")));
    }
    Ok(())
}
