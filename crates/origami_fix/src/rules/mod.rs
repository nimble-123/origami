//! The rewrite rules of docs/REWRITES.md.
//!
//! To add a rule: a file `abap_fix_NNN.rs` with
//! `pub fn edits(step: &Step) -> Vec<Edit>`, its `mod` line below and its
//! entry in [`RULES`], in ID order, with its minimum release (for example
//! `Some(Release::new(7, 54))`) or `None`. Its check goes into
//! `src/checks/`.
//!
//! To add a warning rule (docs/REWRITES.md, "Warnings without a change"):
//! a file `abap_fix_NNN.rs` with `pub fn findings(step: &Step) ->
//! Vec<Finding>`, its `mod` line below and its entry in [`WARNING_RULES`],
//! in ID order, with the code of its findings. Its check goes into
//! `src/checks/`, its entry into `checks::WARNING_CHECKS`.

use crate::{FindingsFn, Release, RuleFn};
use origami_syntax::Code;

mod abap_fix_001;
mod abap_fix_002;
mod abap_fix_003;
mod abap_fix_004;
mod abap_fix_005;
mod abap_fix_006;
mod abap_fix_007;
mod abap_fix_008;
mod abap_fix_009;
mod abap_fix_010;
mod abap_fix_011;
mod abap_fix_012;
mod abap_fix_013;
mod abap_fix_014;
mod abap_fix_015;
mod abap_fix_016;
mod abap_fix_017;
mod abap_fix_018;
mod abap_fix_019;
mod abap_fix_020;
mod abap_fix_021;
mod abap_fix_022;
mod abap_fix_023;
mod abap_fix_024;
mod abap_fix_025;
mod abap_fix_026;
mod abap_fix_027;
mod abap_fix_028;
mod abap_fix_029;
mod abap_fix_030;
mod abap_fix_031;
mod abap_fix_032;
mod abap_fix_033;
mod abap_fix_034;
#[cfg(feature = "cds-names")]
mod abap_fix_038;
mod abap_fix_039;
mod abap_fix_040;
mod abap_fix_041;
mod abap_fix_042;
mod abap_fix_043;
mod abap_fix_044;
mod abap_fix_045;
mod assert_call;
mod blocks;
pub(crate) mod cds_fix_001;
mod e5;
mod end_blocks;
mod flow;
mod negation;
mod shared;
mod structure_level;
mod terms;
mod text_statements;
mod unused;

#[cfg(test)]
mod testing;

/// Every rule by ID, in ID order, with its minimum `abap_release`.
pub static RULES: &[(&str, RuleFn, Option<Release>)] = &[
    ("ABAP-FIX-001", abap_fix_001::edits, None),
    ("ABAP-FIX-002", abap_fix_002::edits, None),
    ("ABAP-FIX-003", abap_fix_003::edits, None),
    ("ABAP-FIX-004", abap_fix_004::edits, None),
    ("ABAP-FIX-005", abap_fix_005::edits, None),
    (
        "ABAP-FIX-006",
        abap_fix_006::edits,
        Some(Release::new(7, 54)),
    ),
    ("ABAP-FIX-007", abap_fix_007::edits, None),
    ("ABAP-FIX-008", abap_fix_008::edits, None),
    ("ABAP-FIX-009", abap_fix_009::edits, None),
    (
        "ABAP-FIX-010",
        abap_fix_010::edits,
        Some(Release::new(7, 40)),
    ),
    (
        "ABAP-FIX-011",
        abap_fix_011::edits,
        Some(Release::new(7, 52)),
    ),
    ("ABAP-FIX-012", abap_fix_012::edits, None),
    ("ABAP-FIX-013", abap_fix_013::edits, None),
    ("ABAP-FIX-014", abap_fix_014::edits, None),
    ("ABAP-FIX-015", abap_fix_015::edits, None),
    ("ABAP-FIX-016", abap_fix_016::edits, None),
    ("ABAP-FIX-017", abap_fix_017::edits, None),
    ("ABAP-FIX-018", abap_fix_018::edits, None),
    ("ABAP-FIX-019", abap_fix_019::edits, None),
    ("ABAP-FIX-020", abap_fix_020::edits, None),
    ("ABAP-FIX-021", abap_fix_021::edits, None),
    ("ABAP-FIX-022", abap_fix_022::edits, None),
    ("ABAP-FIX-023", abap_fix_023::edits, None),
    ("ABAP-FIX-024", abap_fix_024::edits, None),
    ("ABAP-FIX-025", abap_fix_025::edits, None),
    ("ABAP-FIX-026", abap_fix_026::edits, None),
    ("ABAP-FIX-027", abap_fix_027::edits, None),
    ("ABAP-FIX-028", abap_fix_028::edits, None),
    ("ABAP-FIX-029", abap_fix_029::edits, None),
    ("ABAP-FIX-030", abap_fix_030::edits, None),
    ("ABAP-FIX-031", abap_fix_031::edits, None),
    ("ABAP-FIX-032", abap_fix_032::edits, None),
    ("ABAP-FIX-033", abap_fix_033::edits, None),
    (
        "ABAP-FIX-034",
        abap_fix_034::edits,
        Some(Release::new(7, 2)),
    ),
    #[cfg(feature = "cds-names")]
    ("ABAP-FIX-038", abap_fix_038::edits, None),
    ("ABAP-FIX-039", abap_fix_039::edits, None),
    (
        "ABAP-FIX-040",
        abap_fix_040::edits,
        Some(Release::new(7, 2)),
    ),
    (
        "ABAP-FIX-041",
        abap_fix_041::edits,
        Some(Release::new(7, 2)),
    ),
    ("ABAP-FIX-042", abap_fix_042::edits, None),
    (
        "ABAP-FIX-045",
        abap_fix_045::edits,
        Some(Release::new(7, 40)),
    ),
];

/// Every warning rule by ID, in ID order, with the code of its findings
/// (W006, W007).
pub static WARNING_RULES: &[(&str, Code, FindingsFn)] = &[
    ("ABAP-FIX-043", Code::W006, abap_fix_043::findings),
    ("ABAP-FIX-044", Code::W007, abap_fix_044::findings),
];
