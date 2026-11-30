//! The F.3 checks: one per rule, written from docs/REWRITES.md and not
//! from the rule's code.
//!
//! To add a check: a file `abap_fix_NNN.rs` with
//! `pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation>`,
//! its `mod` line below and its entry in [`CHECKS`], in ID order.

mod abap_fix_001;
mod abap_fix_002;
mod abap_fix_003;
mod abap_fix_004;
mod abap_fix_005;
mod abap_fix_007;
mod abap_fix_008;
mod abap_fix_009;
mod terms;

use crate::CheckFn;

/// Every check by rule ID, in ID order. A rule without an entry fails F.3.
pub static CHECKS: &[(&str, CheckFn)] = &[
    ("ABAP-FIX-001", abap_fix_001::check),
    ("ABAP-FIX-002", abap_fix_002::check),
    ("ABAP-FIX-003", abap_fix_003::check),
    ("ABAP-FIX-004", abap_fix_004::check),
    ("ABAP-FIX-005", abap_fix_005::check),
    ("ABAP-FIX-007", abap_fix_007::check),
    ("ABAP-FIX-008", abap_fix_008::check),
    ("ABAP-FIX-009", abap_fix_009::check),
];
