//! The test-only rule of the F.3 check tests: it reports hand-chosen edits
//! on hand-written ABAP under a rule's ID, so the registered check judges
//! them through the real pipeline.

// Each test file uses a part of this module.
#![allow(dead_code)]

use origami_fix::{
    Edit, Finding, Item, Release, Rewritten, Rule, Step, WarningRule, rewrite, rewrite_and_warn,
};
use origami_syntax::{Code, TokenIndex};
use std::cell::RefCell;
use std::ops::Range;

pub type Plan = Box<dyn Fn(&Step) -> Vec<Edit>>;

thread_local! {
    /// The edits the test-only rule reports, set per test, with the source
    /// they are planned for.
    static PLAN: RefCell<Option<(String, Plan)>> = RefCell::new(None);
}

fn planned(step: &Step) -> Vec<Edit> {
    // The plan is made for the input; in a later pass over the rewritten
    // text (F.7) the test-only rule has nothing more to report.
    PLAN.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

/// Runs the pipeline with a rule `id` that reports `plan`, judged by the
/// check registered for `id`, without `abap_release`.
pub fn run(id: &'static str, src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static) -> Rewritten {
    run_at(id, src, None, plan)
}

/// As [`run`], with `abap_release` set to `release` (`"7.54"`).
pub fn run_at(
    id: &'static str,
    src: &str,
    release: Option<&str>,
    plan: impl Fn(&Step) -> Vec<Edit> + 'static,
) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    let check = origami_fix::checks::CHECKS
        .iter()
        .find(|c| c.0 == id)
        .map(|c| c.1);
    assert!(check.is_some(), "no check registered for {id}");
    rewrite(
        src,
        &[Rule {
            id,
            edits: planned,
            check,
            min_release: None,
        }],
        release.map(|r| Release::parse(r).expect("a release")),
    )
}

pub type FindingPlan = Box<dyn Fn(&Step) -> Vec<Finding>>;

thread_local! {
    /// The findings the test-only warning rule reports, set per test, with
    /// the source they are planned for.
    static FINDINGS: RefCell<Option<(String, FindingPlan)>> = RefCell::new(None);
}

fn planned_findings(step: &Step) -> Vec<Finding> {
    FINDINGS.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

/// Runs the pipeline without rewrite rules and with a warning rule `id`
/// that reports `plan`, judged by the warning check registered for `id`.
pub fn warn(
    id: &'static str,
    src: &str,
    plan: impl Fn(&Step) -> Vec<Finding> + 'static,
) -> Rewritten {
    FINDINGS.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    let check = origami_fix::checks::WARNING_CHECKS
        .iter()
        .find(|c| c.0 == id)
        .map(|c| c.1);
    assert!(check.is_some(), "no warning check registered for {id}");
    let code = if id == "ABAP-FIX-043" {
        Code::W006
    } else {
        Code::W007
    };
    rewrite_and_warn(
        src,
        &[],
        &[WarningRule {
            id,
            code,
            findings: planned_findings,
            check,
        }],
        None,
    )
}

pub fn accepted(r: &Rewritten, expected: &str) {
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected));
}

/// W005 for the statement by `invariant`, and nothing rewritten.
pub fn rejected_by(r: &Rewritten, id: &str, invariant: &str) {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(
        d.message.contains(id) && d.message.contains(invariant) && d.message.contains("statement"),
        "{}",
        d.message
    );
}

pub fn rejected(r: &Rewritten, id: &str) {
    rejected_by(r, id, "F.3");
}

/// Rejected by F.3 for the reason `what` (`"Pattern 7"`): for the
/// conditions that read other statements, where a wrong reason would
/// hide a wrong check.
pub fn rejected_for(r: &Rewritten, id: &str, what: &str) {
    rejected(r, id);
    let message = &r.diagnostics[0].message;
    assert!(message.contains(what), "not for {what}: {message}");
}

/// The `nth` token (from 0) whose text is `text`, letter case included.
pub fn find(step: &Step, text: &str, nth: usize) -> usize {
    (0..step.tokens().len())
        .filter(|&i| step.token_text(TokenIndex(i as u32)) == text)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}. `{text}`"))
}

pub fn ix(i: usize) -> TokenIndex {
    TokenIndex(i as u32)
}

pub fn edit(rule: &'static str, anchor: usize, range: Range<usize>, with: Vec<Item>) -> Edit {
    Edit {
        rule,
        anchor: ix(anchor),
        range,
        with,
    }
}

/// Token `i` kept, with `glued` set.
pub fn kept(i: usize, glued: bool) -> Item {
    Item::Kept {
        token: ix(i),
        glued,
    }
}

pub fn new(text: &str, glued: bool) -> Item {
    Item::New {
        text: text.into(),
        glued,
    }
}
