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
            Item::Converted { .. } => "+.".to_string(),
            Item::Comment(c) => format!("+{c:?}"),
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
    registered_at(id, release, before, after);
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

/// The registry's warning rule `id` reports exactly the messages `expected`
/// for `source`, in token order, each at the token of its name; its check
/// confirms every finding (no W005) and the source stays as written.
#[track_caller]
pub fn warns(id: &'static str, source: &str, expected: &[&str]) {
    let rule = crate::warning_rule(id).expect("the warning rule is registered");
    assert!(rule.check.is_some(), "{id} has no check");
    let step = Step::new(source.to_string()).expect("the test source is valid");
    let mut found = (rule.findings)(&step);
    found.sort_by_key(|f| f.token);
    for f in &found {
        let text = step.token_text(f.token);
        assert!(
            text.trim_start_matches('!').eq_ignore_ascii_case(&f.name),
            "the token {text:?} is not the name {:?} in {source:?}",
            f.name
        );
        assert_eq!(f.rule, id);
    }
    let messages: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(messages, expected, "findings for {source:?}");
    let r = crate::rewrite_and_warn(source, &[], &[rule], None);
    assert_eq!(r.diagnostics, [], "diagnostics for {source:?}");
    assert_eq!(r.text, None);
    let confirmed: Vec<&str> = r.findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(confirmed, expected, "confirmed findings for {source:?}");
}

/// The registry's warning rule `id` reports nothing for `source`.
#[track_caller]
pub fn warns_not(id: &'static str, source: &str) {
    warns(id, source, &[]);
}

/// The registry's rules `ids` together, each with its check, rewrite
/// `before` to `after` without a W005.
#[track_caller]
pub fn together(ids: &[&str], release: Option<Release>, before: &str, after: &str) {
    let rules: Vec<Rule> = ids
        .iter()
        .map(|id| {
            let rule = crate::rule(id).expect("the rule is registered");
            assert!(rule.check.is_some(), "{id} has no check");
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
