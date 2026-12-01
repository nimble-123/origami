//! ABAP-FIX-028: `IF … RETURN` instead of `CHECK` in a procedure.

use super::abap_fix_027::{condition_1, condition_3, condition_4_and_5, report};
use super::context::Blocks;
use super::terms::{fail, text};
use crate::{Edit, Transition, Violation};

/// The lead words that condition 4 passes over to find P.
const PASSED_OVER: &[&str] = &["CHECK", "ASSERT", "BREAK-POINT", "LOG-POINT"];

/// The lead words P must not have.
const DECLARATIONS: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "INCLUDE",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let (s, c) = condition_1(step, edit)?;
    let blocks = Blocks::of(step)?;
    // Pattern 2.
    let (o, _) = blocks
        .procedure(s)
        .ok_or_else(|| fail("Pattern 2: the `CHECK` lies in no procedure"))?;
    if blocks.in_loop(s) {
        return Err(fail("Pattern 2: the `CHECK` lies in a loop"));
    }
    condition_3(&blocks, s)?;
    // Pattern 4: P, the nearest statement in front of S, in the order of
    // the file, whose lead word is no `CHECK` or checkpoint.
    let p = (0..s)
        .rev()
        .find(|&k| {
            !blocks
                .lead(k)
                .is_some_and(|w| PASSED_OVER.contains(&w.as_str()))
        })
        .ok_or_else(|| fail("Pattern 4: no statement stands in front of the `CHECK`"))?;
    if p == o {
        return Err(fail(
            "Pattern 4: at the start of the procedure (only checks and checkpoints in front)",
        ));
    }
    if let Some(w) = blocks
        .lead(p)
        .filter(|w| DECLARATIONS.contains(&w.as_str()))
    {
        return Err(fail(format!(
            "Pattern 4: at the start of the procedure (`{w}` at `{}` in front)",
            text(step, step.statements[p].start)
        )));
    }
    // Pattern 5.
    if blocks.defines_macro() {
        return Err(fail("Pattern 5: the file holds a `DEFINE` statement"));
    }
    // Pattern 6.
    let n = condition_4_and_5(step, s, &c, "6", "6")?;
    report(t, edit, s, &n, "RETURN")
}
