//! The rewrite rules of docs/REWRITES.md.
//!
//! To add a rule: a file `abap_fix_NNN.rs` with
//! `pub fn edits(step: &Step) -> Vec<Edit>`, its `mod` line below and its
//! entry in [`RULES`], in ID order. Its check goes into `src/checks/`.

use crate::RuleFn;

/// Every rule by ID, in ID order.
pub static RULES: &[(&str, RuleFn)] = &[];
