//! The rewrite engine of `origami fix` (docs/REWRITES.md, ADR 0001).
//!
//! A rule reads the tokens of one ABAP source ([`Step`]) and reports
//! [`Edit`]s. The engine applies them by editing the source text, lexes the
//! result again, and checks it against the step's input twice: the generic
//! checker (F.1, F.2, F.4 to F.6), which knows the three kinds of change but
//! no rule, and the rule's own check (F.3), which knows the rule's pattern
//! but is written apart from the rule. A statement that fails either keeps
//! its input (W005). The core formats the rewritten source afterwards.
//!
//! Adding a rule takes a file in `src/rules/` and a line in
//! [`rules::RULES`]; adding its check takes a file in `src/checks/` and a
//! line in [`checks::CHECKS`]. A rule without a check never changes code:
//! every edit it reports fails F.3.

mod apply;
mod check;
pub mod checks;
mod pipeline;
pub mod rules;
mod step;

pub use check::Transition;
pub use pipeline::{Applied, Rewritten, rewrite};
pub use step::Step;

use origami_syntax::TokenIndex;

/// A rewrite rule: finds the places to rewrite in one step's input.
pub type RuleFn = fn(&Step) -> Vec<Edit>;

/// The F.3 check of one rule: whether `edit` satisfies the rule's
/// preconditions in `t.before` and the tokens it names are exactly the
/// rule's "after" in `t.after`. It is called only after the generic checks
/// of the edit's statement passed.
pub type CheckFn = fn(t: &Transition, edit: &Edit) -> Result<(), Violation>;

/// A rule as the pipeline runs it.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    /// `ABAP-FIX-001` etc.; rules run in the order of their IDs (F.7).
    pub id: &'static str,
    pub edits: RuleFn,
    /// `None` when no check is registered: every edit of the rule fails F.3.
    pub check: Option<CheckFn>,
}

/// The rule with this ID and its check, if the ID is registered.
pub fn rule(id: &str) -> Option<Rule> {
    let &(id, edits) = rules::RULES.iter().find(|(r, _)| *r == id)?;
    let check = checks::CHECKS
        .iter()
        .find(|(c, _)| *c == id)
        .map(|&(_, f)| f);
    Some(Rule { id, edits, check })
}

/// The IDs of all registered rules, in order.
pub fn rule_ids() -> impl Iterator<Item = &'static str> {
    rules::RULES.iter().map(|(id, _)| *id)
}

/// One change a rule makes, reported at its anchor token (F.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The ID of the rule that reports the edit.
    pub rule: &'static str,
    /// The token the rule's pattern starts from; the change applies to it.
    pub anchor: TokenIndex,
    pub change: Change,
    /// The tokens the edit changes (F.2): all tokens other than these keep
    /// their kind, text, `glued` flag and place. The generic checker does
    /// not derive them from `change`; the rule's check confirms them (F.3).
    pub names: Vec<TokenIndex>,
}

/// The three kinds of change of docs/REWRITES.md, all applied to the anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The anchor gets this text; kind, `glued` flag, place and comments
    /// stay (ABAP-FIX-001).
    Replace(String),
    /// The anchor moves to directly after this token of its statement,
    /// behind that token's trailing comments and in front of the next
    /// token's leading comments (ABAP-FIX-002).
    MoveAfter(TokenIndex),
    /// The anchor is removed, and the token after it is no longer glued
    /// (ABAP-FIX-003).
    Remove,
}

/// A failed check: the invariant (`"F.2"` etc.) and what was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub invariant: &'static str,
    pub message: String,
}

impl Violation {
    pub fn new(invariant: &'static str, message: impl Into<String>) -> Violation {
        Violation {
            invariant,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn registries_hold_rule_ids_once_each() {
        let ok = |id: &str| {
            id.strip_prefix("ABAP-FIX-")
                .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
        };
        for ids in [
            super::rules::RULES.iter().map(|r| r.0).collect::<Vec<_>>(),
            super::checks::CHECKS.iter().map(|c| c.0).collect(),
        ] {
            assert!(ids.iter().all(|id| ok(id)), "{ids:?}");
            assert!(ids.windows(2).all(|w| w[0] < w[1]), "not sorted: {ids:?}");
        }
    }
}
