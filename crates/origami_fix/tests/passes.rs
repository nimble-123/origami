//! F.7 and F.8 of docs/REWRITES.md: the pass over the rules is repeated
//! until it makes no edit, so one run reaches the fixed point.

use origami_fix::{Rule, rewrite, rule};

fn rules(ids: &[&str]) -> Vec<Rule> {
    ids.iter().map(|id| rule(id).unwrap()).collect()
}

#[test]
fn a_later_rule_makes_room_for_an_earlier_one_in_the_same_run() {
    let rules = rules(&["ABAP-FIX-002", "ABAP-FIX-003"]);
    let first = rewrite("CHECK a AND: NOT b IS INITIAL.\n", &rules, None);
    assert!(first.diagnostics.is_empty(), "{:?}", first.diagnostics);
    let text = first.text.expect("rewritten");
    assert_eq!(text, "CHECK a AND b IS NOT INITIAL.\n");
    let rules_applied: Vec<&str> = first.applied.iter().map(|a| a.rule).collect();
    assert_eq!(rules_applied, ["ABAP-FIX-003", "ABAP-FIX-002"]);

    let second = rewrite(&text, &rules, None);
    assert_eq!(second.text, None);
    assert!(second.applied.is_empty() && second.diagnostics.is_empty());
}

#[test]
fn one_rule_alone_is_not_run_into_the_other_rules_work() {
    let only_002 = rewrite(
        "CHECK a AND: NOT b IS INITIAL.\n",
        &rules(&["ABAP-FIX-002"]),
        None,
    );
    assert_eq!(only_002.text, None);
}
