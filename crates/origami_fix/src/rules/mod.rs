//! The rewrite rules of docs/REWRITES.md.
//!
//! To add a rule: a file `abap_fix_NNN.rs` with
//! `pub fn edits(step: &Step) -> Vec<Edit>`, its `mod` line below and its
//! entry in [`RULES`], in ID order, with its minimum release (for example
//! `Some(Release::new(7, 54))`) or `None`. Its check goes into
//! `src/checks/`.

use crate::{Release, RuleFn};

mod abap_fix_001;
mod abap_fix_002;
mod abap_fix_003;
mod abap_fix_004;
mod abap_fix_005;
mod abap_fix_007;
mod abap_fix_008;
mod abap_fix_009;
mod structure_level;
mod terms;

#[cfg(test)]
mod testing;

/// Every rule by ID, in ID order, with its minimum `abap_release`.
pub static RULES: &[(&str, RuleFn, Option<Release>)] = &[
    ("ABAP-FIX-001", abap_fix_001::edits, None),
    ("ABAP-FIX-002", abap_fix_002::edits, None),
    ("ABAP-FIX-003", abap_fix_003::edits, None),
    ("ABAP-FIX-004", abap_fix_004::edits, None),
    ("ABAP-FIX-005", abap_fix_005::edits, None),
    ("ABAP-FIX-007", abap_fix_007::edits, None),
    ("ABAP-FIX-008", abap_fix_008::edits, None),
    ("ABAP-FIX-009", abap_fix_009::edits, None),
];
