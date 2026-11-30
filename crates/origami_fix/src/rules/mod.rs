//! The rewrite rules of docs/REWRITES.md.
//!
//! To add a rule: a file `abap_fix_NNN.rs` with
//! `pub fn edits(step: &Step) -> Vec<Edit>`, its `mod` line below and its
//! entry in [`RULES`], in ID order. Its check goes into `src/checks/`.

use crate::RuleFn;

mod abap_fix_001;
mod abap_fix_002;
mod abap_fix_003;
mod structure_level;
mod terms;

#[cfg(test)]
mod testing;

/// Every rule by ID, in ID order.
pub static RULES: &[(&str, RuleFn)] = &[
    ("ABAP-FIX-001", abap_fix_001::edits),
    ("ABAP-FIX-002", abap_fix_002::edits),
    ("ABAP-FIX-003", abap_fix_003::edits),
];
