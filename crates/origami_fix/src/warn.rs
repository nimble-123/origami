//! Warning rules (docs/REWRITES.md, "Warnings without a change"): rules
//! that report a warning and change nothing in the file.
//!
//! A warning rule runs once, after the last pass of the rewrite rules, on
//! the rewritten source of that pass, the source the formatter receives. It
//! reports [`Finding`]s; each is confirmed by the rule's check, written
//! apart from the rule, before it is reported. A finding that fails its
//! check is withdrawn and reported as W005 for the statement that holds its
//! token. A rule without a registered check reports nothing: every finding
//! it makes is withdrawn.

use crate::{Rewritten, Step, Violation};
use origami_syntax::{Code, Diagnostic, TokenIndex};
use std::ops::Range;

/// A warning rule's search: its findings in the rewritten source.
pub type FindingsFn = fn(&Step) -> Vec<Finding>;

/// The check of one warning rule (proof at run time): whether `finding`
/// meets the conditions of the rule's pattern in `step`, the rewritten
/// source. Written from docs/REWRITES.md, not from the rule's code; a
/// failure names the condition, `"043.6"` for condition 6 of ABAP-FIX-043.
pub type FindingCheckFn = fn(step: &Step, finding: &Finding) -> Result<(), Violation>;

/// A warning rule as the pipeline runs it.
#[derive(Debug, Clone, Copy)]
pub struct WarningRule {
    /// `ABAP-FIX-043` etc.
    pub id: &'static str,
    /// The code its findings are reported with (W006, W007).
    pub code: Code,
    pub findings: FindingsFn,
    /// `None` when no check is registered: every finding is withdrawn.
    pub check: Option<FindingCheckFn>,
}

/// What a warning rule reports: one name that the file shows to be unused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The ID of the rule that reports it.
    pub rule: &'static str,
    /// The token of the name in its declaration, in the rewritten source.
    pub token: TokenIndex,
    /// The name, as the message gives it (`IV_ID`).
    pub name: String,
    /// The whole message, ``ABAP-FIX-043: parameter `IV_ID` is never used
    /// in method `GET` ``.
    pub message: String,
}

/// A finding its check confirmed, located in the rewritten source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub code: Code,
    pub rule: &'static str,
    pub token: TokenIndex,
    /// The byte range of `token` in the rewritten source.
    pub range: Range<u32>,
    pub name: String,
    pub message: String,
}

impl Confirmed {
    /// The diagnostic, with its range in the rewritten source.
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(self.code, self.message.clone(), self.range.clone())
    }
}

/// Runs `rules` on `step`, the rewritten source, whose statements belong
/// to the statements of `input` as `origin` says (one entry per statement
/// of `step`). Confirmed findings go to `out.findings`, in source order;
/// each withdrawn one adds a W005 to `out.diagnostics`, with its range in
/// `input` like every W005.
pub(crate) fn run(
    input: &Step,
    step: &Step,
    origin: &[usize],
    rules: &[WarningRule],
    out: &mut Rewritten,
) {
    let mut rules = rules.to_vec();
    rules.sort_by_key(|r| r.id);
    rules.dedup_by_key(|r| r.id);
    let mut confirmed = Vec::new();
    for rule in &rules {
        for f in (rule.findings)(step) {
            match confirm(step, rule, &f) {
                Ok(range) => confirmed.push(Confirmed {
                    code: rule.code,
                    rule: rule.id,
                    token: f.token,
                    range,
                    name: f.name,
                    message: f.message,
                }),
                Err(v) => out
                    .diagnostics
                    .push(withdrawn(input, step, origin, rule.id, f.token, &v)),
            }
        }
    }
    confirmed.sort_by_key(|c| (c.token, c.rule));
    confirmed.dedup_by(|a, b| (a.token, a.rule) == (b.token, b.rule));
    out.findings = confirmed;
}

/// The finding's range in `step` when it names `rule`, lies in a statement
/// and passes the rule's check.
fn confirm(step: &Step, rule: &WarningRule, f: &Finding) -> Result<Range<u32>, Violation> {
    let n = number(rule.id);
    if f.rule != rule.id {
        return Err(Violation::new(n, format!("the finding names {}", f.rule)));
    }
    if step.statement_of(f.token).is_none() {
        return Err(Violation::new(n, "its token lies in no statement"));
    }
    let check = rule
        .check
        .ok_or_else(|| Violation::new(n, format!("no check is registered for {}", rule.id)))?;
    check(step, f)?;
    let t = step.token(f.token);
    Ok(t.start..t.end)
}

/// The number of a rule ID, `043` of `ABAP-FIX-043`.
fn number(id: &'static str) -> &'static str {
    id.rsplit('-').next().unwrap_or(id)
}

/// W005 for a withdrawn finding of `rule` at `token` of `step`: at the
/// statement of `input` that the token's statement belongs to, or, when
/// the token lies in no statement, for the file.
fn withdrawn(
    input: &Step,
    step: &Step,
    origin: &[usize],
    rule: &str,
    token: TokenIndex,
    v: &Violation,
) -> Diagnostic {
    let range = step
        .statement_of(token)
        .and_then(|s| origin.get(s))
        .and_then(|&s| input.statements.get(s))
        .map_or(0..0, |r| {
            input.tokens()[r.start].start..input.tokens()[r.end - 1].end
        });
    Diagnostic::new(
        Code::W005,
        format!(
            "Warning of {rule} withdrawn: failed check {} ({})",
            v.invariant, v.message
        ),
        range,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edit, Item, Rule, rewrite_and_warn};
    use origami_syntax::Code;

    /// Test-only rule: the name of each `DATA` statement.
    fn names(step: &Step) -> Vec<Finding> {
        step.statements
            .iter()
            .filter(|s| {
                step.token_text(TokenIndex(s.start as u32))
                    .eq_ignore_ascii_case("DATA")
            })
            .map(|s| {
                let token = TokenIndex(s.start as u32 + 1);
                let name = step.token_text(token).to_ascii_uppercase();
                Finding {
                    rule: "TEST-WARN",
                    token,
                    message: format!("TEST-WARN: variable `{name}` is never used"),
                    name,
                }
            })
            .collect()
    }

    /// Test-only check: the token is the second of a `DATA` statement and
    /// its name starts with `lv_unused`.
    fn check(step: &Step, f: &Finding) -> Result<(), Violation> {
        let i = f.token.0 as usize;
        let s = step.statement_of(f.token).map(|s| &step.statements[s]);
        if s.is_none_or(|s| s.start + 1 != i) {
            return Err(Violation::new("TEST.1", "not the name of a DATA statement"));
        }
        if !step
            .token_text(f.token)
            .to_ascii_lowercase()
            .starts_with("lv_unused")
        {
            return Err(Violation::new("TEST.2", "the name is used"));
        }
        Ok(())
    }

    const WARN: WarningRule = WarningRule {
        id: "TEST-WARN",
        code: Code::W007,
        findings: names,
        check: Some(check),
    };

    #[test]
    fn a_confirmed_finding_is_reported_at_its_token() {
        let src = "DATA lv_unused TYPE i.\n";
        let r = rewrite_and_warn(src, &[], &[WARN], None);
        assert_eq!(r.diagnostics, []);
        assert_eq!(r.text, None);
        assert_eq!(
            r.findings,
            [Confirmed {
                code: Code::W007,
                rule: "TEST-WARN",
                token: TokenIndex(1),
                range: 5..14,
                name: "LV_UNUSED".into(),
                message: "TEST-WARN: variable `LV_UNUSED` is never used".into(),
            }]
        );
    }

    #[test]
    fn a_rejected_finding_is_withdrawn_as_w005_at_its_statement() {
        let src = "DATA lv_unused TYPE i.\nDATA lv_used TYPE i.\n";
        let r = rewrite_and_warn(src, &[], &[WARN], None);
        assert_eq!(r.findings.len(), 1);
        assert_eq!(
            r.diagnostics,
            [Diagnostic::new(
                Code::W005,
                "Warning of TEST-WARN withdrawn: failed check TEST.2 (the name is used)",
                23..43,
            )]
        );
    }

    #[test]
    fn without_a_check_every_finding_is_withdrawn() {
        let rule = WarningRule {
            check: None,
            ..WARN
        };
        let r = rewrite_and_warn("DATA lv_unused TYPE i.\n", &[], &[rule], None);
        assert_eq!(r.findings, []);
        assert_eq!(r.diagnostics.len(), 1);
        assert_eq!(
            r.diagnostics[0].message,
            "Warning of TEST-WARN withdrawn: failed check WARN (no check is registered for TEST-WARN)"
        );
    }

    #[test]
    fn a_finding_that_names_another_rule_or_no_statement_is_withdrawn() {
        fn other(_: &Step) -> Vec<Finding> {
            vec![Finding {
                rule: "TEST-OTHER",
                token: TokenIndex(1),
                name: "X".into(),
                message: "x".into(),
            }]
        }
        fn outside(_: &Step) -> Vec<Finding> {
            vec![Finding {
                rule: "TEST-WARN",
                token: TokenIndex(99),
                name: "X".into(),
                message: "x".into(),
            }]
        }
        let src = "DATA lv_unused TYPE i.\n";
        let r = rewrite_and_warn(
            src,
            &[],
            &[WarningRule {
                findings: other,
                ..WARN
            }],
            None,
        );
        assert_eq!(r.findings, []);
        assert_eq!(
            r.diagnostics[0].message,
            "Warning of TEST-WARN withdrawn: failed check WARN (the finding names TEST-OTHER)"
        );
        assert_eq!(r.diagnostics[0].start..r.diagnostics[0].end, 0..22);
        let r = rewrite_and_warn(
            src,
            &[],
            &[WarningRule {
                findings: outside,
                ..WARN
            }],
            None,
        );
        assert_eq!(r.findings, []);
        assert_eq!(r.diagnostics[0].start..r.diagnostics[0].end, 0..0);
    }

    #[test]
    fn a_structural_error_gets_no_finding() {
        let r = rewrite_and_warn("DATA lv_unused TYPE i\n", &[], &[WARN], None);
        assert_eq!(r, Rewritten::default());
        let r = rewrite_and_warn("IF a = b.\nDATA lv_unused TYPE i.\n", &[], &[WARN], None);
        assert_eq!(r, Rewritten::default());
    }

    #[test]
    fn a_rule_not_switched_on_reports_nothing() {
        let r = rewrite_and_warn("DATA lv_unused TYPE i.\n", &[], &[], None);
        assert_eq!(r, Rewritten::default());
    }

    /// Test-only rewrite: `DATA lv_x TYPE i.` becomes `DATA lv_unused_x
    /// TYPE i.`, so the warning rule finds only what the rewrite wrote.
    fn rename(step: &Step) -> Vec<Edit> {
        step.statements
            .iter()
            .filter(|s| step.token_text(TokenIndex(s.start as u32 + 1)) == "lv_x")
            .map(|s| Edit {
                rule: "TEST-RENAME",
                anchor: TokenIndex(s.start as u32 + 1),
                range: s.start + 1..s.start + 2,
                with: vec![Item::New {
                    text: "lv_unused_x".into(),
                    glued: false,
                }],
            })
            .collect()
    }

    #[test]
    fn a_warning_rule_runs_after_the_rewrites_on_their_output() {
        let rule = Rule {
            id: "TEST-RENAME",
            edits: rename,
            check: Some(|_, _| Ok(())),
            min_release: None,
        };
        let src = "WRITE 1.\nDATA lv_x TYPE i.\n";
        let r = rewrite_and_warn(src, &[rule], &[WARN], None);
        assert_eq!(
            r.text.as_deref(),
            Some("WRITE 1.\nDATA lv_unused_x TYPE i.\n")
        );
        assert_eq!(r.applied.len(), 1);
        assert_eq!(r.diagnostics, []);
        assert_eq!(r.findings.len(), 1);
        assert_eq!(r.findings[0].name, "LV_UNUSED_X");
        // The range is that of the token in the rewritten source.
        assert_eq!(r.findings[0].range, 14..25);
        // The same rewrite and warnings without the warning rule.
        let plain = rewrite_and_warn(src, &[rule], &[], None);
        assert_eq!(plain.findings, []);
        assert_eq!(plain.text, r.text);
    }

    #[test]
    fn a_withdrawn_finding_in_a_rewritten_statement_names_the_input_statement() {
        // TEST-RENAME splits nothing, so the statement keeps its place; the
        // check rejects a name that is not `lv_unused…` in the output.
        fn keep_name(step: &Step) -> Vec<Edit> {
            rename(step)
                .into_iter()
                .map(|mut e| {
                    e.with = vec![Item::New {
                        text: "lv_y".into(),
                        glued: false,
                    }];
                    e
                })
                .collect()
        }
        let rule = Rule {
            id: "TEST-RENAME",
            edits: keep_name,
            check: Some(|_, _| Ok(())),
            min_release: None,
        };
        let src = "WRITE 1.\nDATA lv_x TYPE i.\n";
        let r = rewrite_and_warn(src, &[rule], &[WARN], None);
        assert_eq!(r.findings, []);
        assert_eq!(r.diagnostics.len(), 1);
        // `DATA lv_x TYPE i.` in the input.
        assert_eq!(r.diagnostics[0].start..r.diagnostics[0].end, 9..26);
    }
}
