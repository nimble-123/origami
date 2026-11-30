//! Helpers of the rules' unit tests.

use crate::{Edit, Item, Release, Rule, RuleFn, Step, rewrite};

/// One line per edit: the tokens of its range, `→`, and its sequence, a
/// new token with a `+` in front. `glued` flags are not shown.
fn describe(step: &Step, e: &Edit) -> String {
    let text = |i: usize| step.token_text(origami_syntax::TokenIndex(i as u32));
    let range: Vec<&str> = e.range.clone().map(text).collect();
    let with: Vec<String> = e
        .with
        .iter()
        .map(|x| match x {
            Item::Kept { token, .. } => text(token.0 as usize).to_string(),
            Item::New { text, .. } => format!("+{text}"),
        })
        .collect();
    format!("{} → {}", range.join(" "), with.join(" "))
}

/// Checks `before` against the edits of one rule: the descriptions of the
/// edits in token order, and the source the engine writes when it applies
/// them with a check that accepts every edit (the generic checks still run,
/// so a W005 fails the test).
#[track_caller]
pub fn case(id: &'static str, edits: RuleFn, before: &str, after: &str, expected: &[&str]) {
    case_at(id, edits, None, before, after, expected);
}

/// [`case`] with `abap_release` set to `release`.
#[track_caller]
pub fn case_at(
    id: &'static str,
    edits: RuleFn,
    release: Option<Release>,
    before: &str,
    after: &str,
    expected: &[&str],
) {
    let mut step = Step::new(before.to_string()).expect("the test source is valid");
    step.release = release;
    let reported = edits(&step);
    assert!(
        reported.iter().all(|e| e.rule == id),
        "wrong rule in {before:?}"
    );
    let described: Vec<String> = reported.iter().map(|e| describe(&step, e)).collect();
    assert_eq!(described, expected, "edits of {before:?}");
    let rule = Rule {
        id,
        edits,
        check: Some(|_, _| Ok(())),
        min_release: None,
    };
    let rewritten = rewrite(before, &[rule], release);
    assert_eq!(rewritten.diagnostics, [], "diagnostics for {before:?}");
    assert_eq!(
        rewritten.text.as_deref().unwrap_or(before),
        after,
        "rewrite of {before:?}"
    );
    assert_eq!(rewritten.text.is_some(), !expected.is_empty());
    // the registered check agrees with every edit
    // TEMPORARY (phase A of ABAP-FIX-004 to 009): the checks of those rules
    // are not merged yet; the rules above ran with an accepting check.
    if crate::rule(id).is_some_and(|r| r.check.is_some()) {
        registered_at(id, release, before, after);
    }
    // F.8: a second run changes nothing.
    let mut again = Step::new(after.to_string()).expect("the rewritten source is valid");
    again.release = release;
    assert!(edits(&again).is_empty(), "second run on {after:?}");
}

/// The registry's rule, with its real check, rewrites `before` to `after`
/// without a W005.
#[track_caller]
pub fn registered(id: &'static str, before: &str, after: &str) {
    registered_at(id, None, before, after);
}

/// [`registered`] with `abap_release` set to `release`.
#[track_caller]
pub fn registered_at(id: &'static str, release: Option<Release>, before: &str, after: &str) {
    let rule = crate::rule(id).expect("the rule is registered");
    assert!(rule.check.is_some(), "{id} has no check");
    let rewritten = rewrite(before, &[rule], release);
    assert_eq!(rewritten.diagnostics, [], "diagnostics for {before:?}");
    assert_eq!(
        rewritten.text.as_deref().unwrap_or(before),
        after,
        "rewrite of {before:?}"
    );
}

/// `before` yields no edit.
#[track_caller]
pub fn none(id: &'static str, edits: RuleFn, before: &str) {
    case(id, edits, before, before, &[]);
}

/// The registry's rules `ids` together, each with its check, rewrite
/// `before` to `after` without a W005. TEMPORARY (phase A of ABAP-FIX-004 to
/// 009): a rule whose check is not merged yet runs with an accepting one.
#[track_caller]
pub fn together(ids: &[&str], release: Option<Release>, before: &str, after: &str) {
    let rules: Vec<Rule> = ids
        .iter()
        .map(|id| {
            let mut rule = crate::rule(id).expect("the rule is registered");
            rule.check.get_or_insert(|_, _| Ok(()));
            rule
        })
        .collect();
    let rewritten = rewrite(before, &rules, release);
    assert_eq!(rewritten.diagnostics, [], "diagnostics for {before:?}");
    assert_eq!(
        rewritten.text.as_deref().unwrap_or(before),
        after,
        "rewrite of {before:?}"
    );
    // F.8: a second run changes nothing.
    let again = rewrite(after, &rules, release);
    assert_eq!(again.text, None, "second run on {after:?}");
}
