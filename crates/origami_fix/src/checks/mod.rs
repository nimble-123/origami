//! The F.3 checks: one per rule, written from docs/REWRITES.md and not
//! from the rule's code.
//!
//! To add a check: a file `abap_fix_NNN.rs` with
//! `pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation>`,
//! its `mod` line below and its entry in [`CHECKS`], in ID order.

use crate::CheckFn;

/// Every check by rule ID, in ID order. A rule without an entry fails F.3.
pub static CHECKS: &[(&str, CheckFn)] = &[];
