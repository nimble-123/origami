//! The pipeline (F.7) and its fallback (docs/REWRITES.md, "What happens on
//! a violation").
//!
//! The rules run in the order of their IDs, each on the text the one
//! before produced, and every step is checked against its own input. When
//! a check fails in a statement, all edits of all rules in that statement
//! are discarded, those of earlier steps too: the pipeline starts again
//! from the input and leaves out every edit whose anchor lies in a
//! discarded statement. Statements correspond one to one from step to step
//! (F.6), so a statement index names the same statement in every step.
//! Every round discards at least one more statement or ends, so the rounds
//! are bounded by the number of statements; in practice a round reports
//! all failures of its step at once.

use crate::check::{self, Failures, Transition};
use crate::{Rule, Step, Violation, apply};
use origami_syntax::{Code, Diagnostic, TokenIndex};
use std::collections::BTreeMap;

/// The result of [`rewrite`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rewritten {
    /// The rewritten source (normalized), or `None` when no edit was
    /// applied.
    pub text: Option<String>,
    /// The applied edits, in the order of the rules.
    pub applied: Vec<Applied>,
    /// W005, with byte ranges in the input.
    pub diagnostics: Vec<Diagnostic>,
}

/// An applied edit, located in the rewritten source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub rule: &'static str,
    /// The anchor's index in the rewritten source; for a removed anchor,
    /// the token that followed it.
    pub token: TokenIndex,
}

/// Rewrites normalized ABAP source text with `rules`. A source with a
/// structural error (E001 to E004) is not rewritten (F.9).
pub fn rewrite(text: &str, rules: &[Rule]) -> Rewritten {
    let mut rules = rules.to_vec();
    rules.sort_by_key(|r| r.id);
    rules.dedup_by_key(|r| r.id);
    let Ok(input) = Step::new(text.to_string()) else {
        return Rewritten::default();
    };
    // Statements whose edits are discarded, with the rule whose step failed.
    let mut discarded: BTreeMap<usize, (&'static str, Violation)> = BTreeMap::new();
    loop {
        let (rule, failures) = match run(&input, &rules, &discarded) {
            Ok((step, applied)) => {
                let diagnostics = discarded
                    .iter()
                    .map(|(&s, (rule, v))| {
                        let r = &input.statements[s];
                        let range = input.tokens()[r.start].start..input.tokens()[r.end - 1].end;
                        warning("statement", rule, v, range)
                    })
                    .collect();
                return Rewritten {
                    text: (!applied.is_empty()).then_some(step.text),
                    applied,
                    diagnostics,
                };
            }
            Err(failed) => failed,
        };
        let before = discarded.len();
        let file = failures.get(&None).cloned();
        for (s, v) in failures {
            if let Some(s) = s {
                discarded.entry(s).or_insert((rule, v));
            }
        }
        // A difference outside every statement, or one that discarding
        // statements does not remove, discards all edits of the file.
        let file = file.or_else(|| {
            (discarded.len() == before)
                .then(|| Violation::new("F.2", "a difference remained in a discarded statement"))
        });
        if let Some(v) = file {
            return Rewritten {
                text: None,
                applied: Vec::new(),
                diagnostics: vec![warning("file", rule, &v, 0..0)],
            };
        }
    }
}

/// The passes over the rules end when one makes no edit; a rule can make
/// room for an earlier one (ABAP-FIX-003 removes a colon in front of a
/// `NOT` that ABAP-FIX-002 then matches), and `fix` must not need a second
/// run for that (F.8). Real rule sets settle in the second pass.
const MAX_PASSES: usize = 4;

/// One round: all rules from the input, without the edits in `discarded`
/// statements, in passes until a pass makes no edit. Fails with the rule whose step failed.
fn run(
    input: &Step,
    rules: &[Rule],
    discarded: &BTreeMap<usize, (&'static str, Violation)>,
) -> Result<(Step, Vec<Applied>), (&'static str, Failures)> {
    let mut step = input.clone();
    let mut applied: Vec<Applied> = Vec::new();
    for _ in 0..MAX_PASSES {
        let mut edited = false;
        for rule in rules {
            let mut edits = (rule.edits)(&step);
            edits.retain(|e| {
                step.statement_of(e.anchor)
                    .is_none_or(|s| !discarded.contains_key(&s))
            });
            if edits.is_empty() {
                continue;
            }
            edited = true;
            let failed = |failures| Err((rule.id, failures));
            let file = |v| Failures::from([(None, v)]);
            let failures = check::report(&step, rule.id, rule.check.is_some(), &edits);
            if !failures.is_empty() {
                return failed(failures);
            }
            let after = match Step::new(apply::apply(&step, &edits)) {
                Ok(after) if after.statements.len() == step.statements.len() => after,
                Ok(_) => {
                    return failed(file(Violation::new(
                        "F.6",
                        "the number of statements changed",
                    )));
                }
                Err(d) => {
                    return failed(file(Violation::new(
                        "F.2",
                        format!("the rewritten source has a structural error: {}", d.message),
                    )));
                }
            };
            let (mut failures, map) = check::compare(&step, &after, &edits);
            let t = Transition::new(&step, &after, &map);
            if let Some(check) = rule.check {
                for e in &edits {
                    let s = step.statement_of(e.anchor);
                    if !failures.contains_key(&s)
                        && let Err(v) = check(&t, e)
                    {
                        failures.insert(s, v);
                    }
                }
            }
            if !failures.is_empty() {
                return failed(failures);
            }
            for a in &mut applied {
                a.token = follow(&map, a.token);
            }
            applied.extend(edits.iter().map(|e| Applied {
                rule: rule.id,
                token: follow(&map, e.anchor),
            }));
            step = after;
        }
        if !edited {
            break;
        }
    }
    Ok((step, applied))
}

/// Where input token `i` stands in a step's output; a removed token is
/// followed to the next token that stayed (the period at the latest).
fn follow(map: &[Option<TokenIndex>], i: TokenIndex) -> TokenIndex {
    map[i.0 as usize..].iter().find_map(|&k| k).unwrap_or(i)
}

fn warning(scope: &str, rule: &str, v: &Violation, range: std::ops::Range<u32>) -> Diagnostic {
    Diagnostic::new(
        Code::W005,
        format!(
            "Rewrites of this {scope} discarded: {rule} failed check {} ({})",
            v.invariant, v.message
        ),
        range,
    )
}
