//! ABAP-FIX-019: `assert_subrc` instead of `assert_equals`.
//! Proof basis: released SAP class (`CL_ABAP_UNIT_ASSERT`).
//!
//! As for ABAP-FIX-018, the check does not use the edit's range, and where
//! the specification leaves a reading open it takes the stricter one (see
//! `abap_fix_018.rs`), and also:
//!
//! * Condition 6: the number is at most 2147483647, so that it is a literal
//!   of type `i` (a larger one has type `p`).
//! * `exp` goes only when its value is the word `0` itself, not `00`.

use super::abap_fix_018::{
    assert_equals_call, new_name, no_local_class, output_is, param_name, removable,
};
use super::terms::{constant_operand, fail, kind, text, whole_data_object, word_in};
use crate::{Edit, Transition, Violation};
use origami_abap::kinds::WORD;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let call = assert_equals_call(step, edit.anchor.0 as usize)?;
    let (exp, act) = (&call.params[call.exp], &call.params[call.act]);

    // Condition 5.
    if !(act.value.len() == 1 && word_in(step, act.value.start, &["sy-subrc"])) {
        return Err(fail(
            "condition 5: the value of act is not the word `sy-subrc`",
        ));
    }
    // Condition 6.
    let k = exp.value.start;
    let digits = text(step, k);
    let number = exp.value.len() == 1
        && kind(step, k) == WORD
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit());
    if !number {
        return Err(fail("condition 6: the value of exp is no number"));
    }
    let digits = digits.trim_start_matches('0');
    if digits.len() > 10 || digits.parse::<u64>().is_ok_and(|n| n > i32::MAX as u64) {
        return Err(fail(format!(
            "condition 6: the number `{}` is no literal of type i",
            text(step, k)
        )));
    }
    // Condition 7.
    for a in &call.params {
        if !matches!(param_name(step, a.name).as_str(), "msg" | "level" | "quit") {
            continue;
        }
        if !(constant_operand(step, &a.value) || whole_data_object(step, &a.value)) {
            return Err(fail(format!(
                "condition 7: the value of `{}` is no constant and no data object",
                text(step, a.name)
            )));
        }
    }
    // Condition 9.
    no_local_class(step, "condition 9")?;

    // The removed tokens: `act`; `exp` when its value is the word `0`;
    // `EXPORTING` when then no parameter is left.
    let drop_exp = text(step, k) == "0";
    let mut removed: Vec<usize> = act.tokens().collect();
    if drop_exp {
        removed.extend(exp.tokens());
    }
    let left = call.params.len() - 1 - usize::from(drop_exp);
    if left == 0 {
        removed.extend(call.exporting);
    }
    removed.sort_unstable();
    // Condition 8.
    removable(step, &call, &removed, "condition 8")?;

    let n = new_name(step, call.m, "assert_subrc");
    output_is(t, edit, &call, &n, &removed)
}
