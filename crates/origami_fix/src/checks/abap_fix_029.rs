//! ABAP-FIX-029: `RETURN` instead of `EXIT` outside loops.

use super::abap_fix_027::condition_3;
use super::context::Blocks;
use super::terms::{Statement, fail, glued, new_tokens_lex};
use crate::{Edit, Item, Transition, Violation};

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();
    let st = Statement::of(step, range.start).ok_or_else(|| fail("the statement is missing"))?;
    // Pattern 1.
    if st.keyword().as_deref() != Some("EXIT") || range.len() != 2 {
        return Err(fail(
            "Pattern 1: the statement is not `EXIT` in keyword position and its period alone",
        ));
    }
    // Pattern 2.
    let blocks = Blocks::of(step)?;
    if blocks.procedure(s).is_none() {
        return Err(fail("Pattern 2: the `EXIT` lies in no procedure"));
    }
    if blocks.in_loop(s) {
        return Err(fail("Pattern 2: the `EXIT` lies in a loop"));
    }
    // Patterns 3 and 4.
    condition_3(&blocks, s)?;
    if blocks.defines_macro() {
        return Err(fail("Pattern 4: the file holds a `DEFINE` statement"));
    }
    // The report: `EXIT` alone, replaced by a new `RETURN` with its `glued`
    // flag.
    let x = range.start;
    let expected = [Item::New {
        text: "RETURN".to_string(),
        glued: glued(step, x),
    }];
    if edit.anchor.0 as usize != x || edit.range != (x..x + 1) || edit.with != expected {
        return Err(fail(format!(
            "`EXIT` alone must be replaced by `RETURN`; the edit at {} replaces {:?} by {:?}",
            edit.anchor.0, edit.range, edit.with
        )));
    }
    new_tokens_lex(t, edit)
}
