//! The F.3 checks: one per rule, written from docs/REWRITES.md and not
//! from the rule's code.
//!
//! To add a check: a file `abap_fix_NNN.rs` with
//! `pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation>`,
//! its `mod` line below and its entry in [`CHECKS`], in ID order. A CDS
//! rule's check: a file `cds_fix_NNN.rs` with
//! `pub fn check(t: &CdsTransition, edit: &Edit) -> Result<(), Violation>`
//! and its entry in [`CDS_CHECKS`]. A warning rule's check (docs/REWRITES.md,
//! "Warnings without a change"): a file `abap_fix_NNN.rs` with
//! `pub fn check(step: &Step, finding: &Finding) -> Result<(), Violation>`,
//! which derives the conditions of the rule's pattern for the one finding
//! from the tokens of `step`, the rewritten source, with code of its own,
//! and its entry in [`WARNING_CHECKS`].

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
// ABAP-FIX-038 reads the name tables, which only the feature `cds-names`
// builds (not the WebAssembly playground).
#[cfg(feature = "cds-names")]
mod abap_fix_038;
mod abap_fix_039;
mod abap_fix_040;
mod abap_fix_041;
mod abap_fix_042;
mod abap_fix_043;
mod abap_fix_044;
mod abap_fix_045;
mod cds_fix_001;
mod context;
mod e5;
mod terms;
mod warnings;

use crate::cds::CdsCheckFn;
use crate::{CheckFn, FindingCheckFn};

/// Every check by rule ID, in ID order. A rule without an entry fails F.3.
pub static CHECKS: &[(&str, CheckFn)] = &[
    ("ABAP-FIX-001", abap_fix_001::check),
    ("ABAP-FIX-002", abap_fix_002::check),
    ("ABAP-FIX-003", abap_fix_003::check),
    ("ABAP-FIX-004", abap_fix_004::check),
    ("ABAP-FIX-005", abap_fix_005::check),
    ("ABAP-FIX-006", abap_fix_006::check),
    ("ABAP-FIX-007", abap_fix_007::check),
    ("ABAP-FIX-008", abap_fix_008::check),
    ("ABAP-FIX-009", abap_fix_009::check),
    ("ABAP-FIX-010", abap_fix_010::check),
    ("ABAP-FIX-011", abap_fix_011::check),
    ("ABAP-FIX-012", abap_fix_012::check),
    ("ABAP-FIX-013", abap_fix_013::check),
    ("ABAP-FIX-014", abap_fix_014::check),
    ("ABAP-FIX-015", abap_fix_015::check),
    ("ABAP-FIX-016", abap_fix_016::check),
    ("ABAP-FIX-017", abap_fix_017::check),
    ("ABAP-FIX-018", abap_fix_018::check),
    ("ABAP-FIX-019", abap_fix_019::check),
    ("ABAP-FIX-020", abap_fix_020::check),
    ("ABAP-FIX-021", abap_fix_021::check),
    ("ABAP-FIX-022", abap_fix_022::check),
    ("ABAP-FIX-023", abap_fix_023::check),
    ("ABAP-FIX-024", abap_fix_024::check),
    ("ABAP-FIX-025", abap_fix_025::check),
    ("ABAP-FIX-026", abap_fix_026::check),
    ("ABAP-FIX-027", abap_fix_027::check),
    ("ABAP-FIX-028", abap_fix_028::check),
    ("ABAP-FIX-029", abap_fix_029::check),
    ("ABAP-FIX-030", abap_fix_030::check),
    ("ABAP-FIX-031", abap_fix_031::check),
    ("ABAP-FIX-032", abap_fix_032::check),
    ("ABAP-FIX-033", abap_fix_033::check),
    ("ABAP-FIX-034", abap_fix_034::check),
    #[cfg(feature = "cds-names")]
    ("ABAP-FIX-038", abap_fix_038::check),
    ("ABAP-FIX-039", abap_fix_039::check),
    ("ABAP-FIX-040", abap_fix_040::check),
    ("ABAP-FIX-041", abap_fix_041::check),
    ("ABAP-FIX-042", abap_fix_042::check),
    ("ABAP-FIX-045", abap_fix_045::check),
];

/// Every check of a CDS rule by rule ID, in ID order. A CDS rule without an
/// entry fails F.3.
pub static CDS_CHECKS: &[(&str, CdsCheckFn)] = &[("CDS-FIX-001", cds_fix_001::check)];

/// Every check of a warning rule by rule ID, in ID order. A warning rule
/// without an entry reports nothing: each of its findings is withdrawn
/// (W005).
pub static WARNING_CHECKS: &[(&str, FindingCheckFn)] = &[
    ("ABAP-FIX-043", abap_fix_043::check),
    ("ABAP-FIX-044", abap_fix_044::check),
];
