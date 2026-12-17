//! The rewrite engine of `origami fix` (docs/REWRITES.md, ADR 0001).
//!
//! A rule reads the tokens of one ABAP source ([`Step`]) and reports
//! [`Edit`]s: each replaces a token range of one statement by a sequence of
//! kept and new tokens. The engine applies them by editing the source text,
//! lexes the result again, and checks it against the step's input twice:
//! the generic checker (F.1, F.2, F.4 to F.6), which knows the edit model
//! but no rule, and the rule's own check (F.3), which knows the rule's
//! pattern but is written apart from the rule. A statement that fails
//! either keeps its input (W005). The core formats the rewritten source
//! afterwards.
//!
//! Adding a rule takes a file in `src/rules/` and a line in
//! [`rules::RULES`]; adding its check takes a file in `src/checks/` and a
//! line in [`checks::CHECKS`]. A rule without a check never changes code:
//! every edit it reports fails F.3.
//!
//! A warning rule ([`WarningRule`], docs/REWRITES.md, "Warnings without a
//! change") makes no edit: it runs once on the rewritten source and reports
//! [`Finding`]s, each confirmed by its own check before it is reported; a
//! finding the check rejects is withdrawn (W005). Adding one takes a file in
//! `src/rules/` and a line in [`rules::WARNING_RULES`]; its check a file in
//! `src/checks/` and a line in [`checks::WARNING_CHECKS`]. A warning rule
//! without a check reports nothing.

mod apply;
pub mod catalog;
pub mod cds;
mod check;
pub mod checks;
mod notes;
mod pipeline;
mod release;
pub mod rules;
mod step;
mod warn;

pub use check::Transition;
pub use notes::{rewrite_note, rule_note};
pub use pipeline::{Applied, Rewritten, rewrite, rewrite_and_warn};
pub use release::Release;
pub use step::Step;
pub use warn::{Confirmed, Finding, FindingCheckFn, FindingsFn, WarningRule};

use origami_syntax::{TokenIndex, TriviaPosition};
use std::ops::Range;

/// A rewrite rule: finds the places to rewrite in one step's input.
pub type RuleFn = fn(&Step) -> Vec<Edit>;

/// The F.3 check of one rule: whether `edit` satisfies the rule's
/// preconditions in `t.before`, and its range and sequence are exactly the
/// rule's "after" for its anchor. It is called only after the generic
/// checks of the edit's statement passed, so `t.after` holds exactly the
/// declared sequence in the place of the range.
pub type CheckFn = fn(t: &Transition, edit: &Edit) -> Result<(), Violation>;

/// A rule as the pipeline runs it.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    /// `ABAP-FIX-001` etc.; rules run in the order of their IDs (F.7).
    pub id: &'static str,
    pub edits: RuleFn,
    /// `None` when no check is registered: every edit of the rule fails F.3.
    pub check: Option<CheckFn>,
    /// The lowest `abap_release` the rule runs at; `None` when it runs
    /// without the setting.
    pub min_release: Option<Release>,
}

impl Rule {
    /// Whether the rule runs at `release`: it has no minimum release, or
    /// the release is set and at least the minimum.
    pub fn runs_at(&self, release: Option<Release>) -> bool {
        self.min_release
            .is_none_or(|min| release.is_some_and(|r| r >= min))
    }

    /// The W102 message when the rule does not run at `release`, naming
    /// `key`, the setting or argument the rules came from.
    pub fn not_running(&self, key: &str, release: Option<Release>) -> Option<String> {
        if self.runs_at(release) {
            return None;
        }
        let min = self.min_release?;
        let release = match release {
            Some(r) => format!("is {r}"),
            None => "is not set".into(),
        };
        Some(format!(
            "`{}` in `{key}` does not run: it needs `abap_release` {min} or later, and `abap_release` {release}",
            self.id
        ))
    }
}

/// The rule with this ID and its check, if the ID is registered.
pub fn rule(id: &str) -> Option<Rule> {
    let &(id, edits, min_release) = rules::RULES.iter().find(|(r, ..)| *r == id)?;
    let check = checks::CHECKS
        .iter()
        .find(|(c, _)| *c == id)
        .map(|&(_, f)| f);
    Some(Rule {
        id,
        edits,
        check,
        min_release,
    })
}

/// The IDs of all registered rules, in order.
pub fn rule_ids() -> impl Iterator<Item = &'static str> {
    rules::RULES.iter().map(|(id, ..)| *id)
}

/// The warning rule with this ID and its check, if the ID is registered.
pub fn warning_rule(id: &str) -> Option<WarningRule> {
    let &(id, code, findings) = rules::WARNING_RULES.iter().find(|(r, ..)| *r == id)?;
    let check = checks::WARNING_CHECKS
        .iter()
        .find(|(c, _)| *c == id)
        .map(|&(_, f)| f);
    Some(WarningRule {
        id,
        code,
        findings,
        check,
    })
}

/// The IDs of all registered warning rules, in order.
pub fn warning_rule_ids() -> impl Iterator<Item = &'static str> {
    rules::WARNING_RULES.iter().map(|(id, ..)| *id)
}

/// One change a rule makes (F.1): the tokens of `range`, all of one
/// statement, are replaced by `with`. A token of the range that `with` does
/// not keep is removed.
///
/// Engine stage E2 (docs/REWRITES.md, "Edits"): a range that is a whole
/// statement, its period included, with an empty `with` removes the
/// statement; a `with` that holds periods ([`Item::period`],
/// [`Item::Converted`]) splits it, each period ending one output statement.
///
/// Engine stage E2b: a range that is a whole statement with a sequence that
/// keeps the statement's period and has only new tokens behind it, each
/// added statement ended by a new period, adds statements. An `IF` whose
/// added statements end with `ENDIF.` re-closes its block when an edit of
/// the same step removes the `ENDIF` it pairs with ([`Step::block_pair`]).
///
/// Engine stage E3: an edit with an empty range and one [`Item::Comment`]
/// is a comment edit ([`Edit::comment`]); a created or moved pragma is a
/// token edit of a fixed shape (docs/REWRITES.md, "Comment and pragma
/// edits").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The ID of the rule that reports the edit.
    pub rule: &'static str,
    /// The token the rule's pattern starts from; it lies in `range`.
    pub anchor: TokenIndex,
    /// The input tokens the edit replaces, as token indices; not empty,
    /// except for a comment edit, where it is empty at the comment's token.
    pub range: Range<usize>,
    /// What stands in their place in the output, in order.
    pub with: Vec<Item>,
}

/// One token of an edit's output sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A token of the edit's range, with its kind, text and comments; each
    /// at most once.
    Kept { token: TokenIndex, glued: bool },
    /// A token that is not in the input, with this text. The text `.` is a
    /// period that splits the statement (E2).
    New { text: String, glued: bool },
    /// A `COMMA` of the edit's range kept as a period (a converted comma,
    /// E2): kind `PERIOD`, text `.`, with the comma's comments; it splits
    /// the statement. It counts as a kept token, so each token of the range
    /// is kept at most once, as `Kept` or as `Converted`.
    Converted { token: TokenIndex, glued: bool },
    /// The only item of a comment edit (E3): no token.
    Comment(CommentEdit),
}

/// A comment edit (E3): one comment, named by the token it is attached to
/// (the end-of-file anchor, the number of tokens, for the comments after
/// the last token), its side and its index among the comments on that side
/// of that token, and what happens to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentEdit {
    pub token: TokenIndex,
    pub position: TriviaPosition,
    /// For an added comment, the index it gets among the comments that lead
    /// `token`, counted in the input.
    pub index: usize,
    pub change: CommentChange,
}

/// What a comment edit does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommentChange {
    /// The comment gets this text, one line, its whole text (`" new`,
    /// `* new`); it keeps its token, side, index and placement.
    Text(String),
    /// The comment is removed, a comment line with its line.
    Remove,
    /// A comment line with this text (starting with `"`) is inserted at
    /// `index` among the comments that lead `token`.
    Add(String),
}

impl Edit {
    /// The comment edit `c` of rule `rule`.
    pub fn comment(rule: &'static str, c: CommentEdit) -> Edit {
        let t = c.token.0 as usize;
        Edit {
            rule,
            anchor: c.token,
            range: t..t,
            with: vec![Item::Comment(c)],
        }
    }

    /// The comment edit, for an edit made by [`Edit::comment`].
    pub fn comment_edit(&self) -> Option<&CommentEdit> {
        match self.with.as_slice() {
            [Item::Comment(c)] if self.range.is_empty() => Some(c),
            _ => None,
        }
    }
}

impl Item {
    /// Input token `i` of `step`, kept with its `glued` flag.
    pub fn keep(step: &Step, i: usize) -> Item {
        Item::Kept {
            token: TokenIndex(i as u32),
            glued: step.tokens()[i].glued,
        }
    }

    /// The comma `i` of `step` kept as a period, with its `glued` flag.
    pub fn converted(step: &Step, i: usize) -> Item {
        Item::Converted {
            token: TokenIndex(i as u32),
            glued: step.tokens()[i].glued,
        }
    }

    /// A new period, which splits the statement.
    pub fn period(glued: bool) -> Item {
        Item::New {
            text: ".".into(),
            glued,
        }
    }

    pub fn glued(&self) -> bool {
        match self {
            Item::Kept { glued, .. } | Item::New { glued, .. } | Item::Converted { glued, .. } => {
                *glued
            }
            Item::Comment(_) => false,
        }
    }

    /// The input token, for a kept one (a converted comma included).
    pub fn kept(&self) -> Option<usize> {
        match self {
            Item::Kept { token, .. } | Item::Converted { token, .. } => Some(token.0 as usize),
            Item::New { .. } | Item::Comment(_) => None,
        }
    }

    /// Whether the item is a period that ends an output statement: a new
    /// `.` or a converted comma.
    pub fn is_period(&self) -> bool {
        match self {
            Item::New { text, .. } => text == ".",
            Item::Converted { .. } => true,
            Item::Kept { .. } | Item::Comment(_) => false,
        }
    }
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
            super::rules::WARNING_RULES.iter().map(|r| r.0).collect(),
            super::checks::WARNING_CHECKS.iter().map(|c| c.0).collect(),
        ] {
            assert!(ids.iter().all(|id| ok(id)), "{ids:?}");
            assert!(ids.windows(2).all(|w| w[0] < w[1]), "not sorted: {ids:?}");
        }
    }

    /// A warning rule reports W006 or W007 and is no rewrite rule; a
    /// warning check is no check of a rewrite rule. A check may come before
    /// its rule, which is written apart from it.
    #[test]
    fn warning_rules_are_apart_from_rewrite_rules() {
        use origami_syntax::Code;
        for &(id, code, _) in super::rules::WARNING_RULES {
            assert!(matches!(code, Code::W006 | Code::W007), "{id}");
            assert!(super::rule(id).is_none(), "{id}");
        }
        for &(id, _) in super::checks::WARNING_CHECKS {
            assert!(super::rule(id).is_none(), "{id}");
            assert!(super::checks::CHECKS.iter().all(|c| c.0 != id), "{id}");
        }
        assert!(super::warning_rule("ABAP-FIX-001").is_none());
    }
}
