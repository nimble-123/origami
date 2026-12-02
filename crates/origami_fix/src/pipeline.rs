//! The pipeline (F.7) and its fallback (docs/REWRITES.md, "What happens on
//! a violation").
//!
//! The rules run in the order of their IDs, each on the text the one
//! before produced, and every step is checked against its own input. When
//! a check fails in a statement, all edits of all rules in that statement
//! are discarded, those of earlier steps too: the pipeline starts again
//! from the input and leaves out every edit whose anchor lies in a
//! discarded statement. Each input statement becomes a group of output
//! statements in every step (F.6; none when it is removed, several when it
//! is split), so each statement of a step belongs to one statement of the
//! input, and the fallback discards that statement with its whole group: a
//! removed statement comes back, a split one is restored as one. An edit
//! unit of re-closing (E2b), an opener and the closer removed with it, is
//! discarded as one: W005 names the opener, the closer goes silently. Every
//! round discards at least one more statement or ends, so the rounds
//! are bounded by the number of statements; in practice a round reports
//! all failures of its step at once.
//!
//! The warning rules run once after the last pass, on its output (see
//! [`crate::warn`]).

use crate::check::{self, Failures, Mapping, Transition};
use crate::warn::{self, Confirmed, WarningRule};
use crate::{CommentChange, CommentEdit, Edit, Item, Release, Rule, Step, Violation, apply};
use origami_syntax::{Code, Diagnostic, TokenIndex, TriviaPosition};
use std::collections::{BTreeMap, BTreeSet};

/// The result of [`rewrite`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rewritten {
    /// The rewritten source (normalized), or `None` when no edit was
    /// applied.
    pub text: Option<String>,
    /// The applied edits, in the order of the rules.
    pub applied: Vec<Applied>,
    /// W005, with byte ranges in the input: for discarded rewrites, and
    /// for findings of warning rules that their check withdrew.
    pub diagnostics: Vec<Diagnostic>,
    /// With `text`, for each statement of the input the number of
    /// statements of `text` it became (F.6): 0 for a removed statement, more
    /// than 1 for a split one. Empty without `text`.
    pub groups: Vec<usize>,
    /// The confirmed findings of the warning rules, in source order, with
    /// byte ranges in the rewritten source (`text`, or the input without
    /// it).
    pub findings: Vec<Confirmed>,
}

/// An applied edit, located in the rewritten source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub rule: &'static str,
    /// The edit's position in the rewritten source: its first new token or
    /// converted comma; without one, its first token; without any, the
    /// token after its range, for a removed statement the first token after
    /// it, and the number of tokens when no token follows it. For a comment
    /// edit (E3), the token of the comment (that of a removed one).
    pub token: TokenIndex,
    /// For a comment edit that changes or adds a comment (E3): whether the
    /// comment leads `token`, and its index there; the position is the
    /// comment's line.
    pub comment: Option<(bool, usize)>,
}

/// Rewrites normalized ABAP source text with `rules` at `release`, the
/// configured `abap_release`. A rule that does not run at `release` (see
/// [`Rule::runs_at`]) is left out. A source with a structural error (E001
/// to E004) is not rewritten (F.9).
pub fn rewrite(text: &str, rules: &[Rule], release: Option<Release>) -> Rewritten {
    rewrite_and_warn(text, rules, &[], release)
}

/// [`rewrite`], then the warning rules `warnings` once on the rewritten
/// source, the source the formatter receives (docs/REWRITES.md, "Warnings
/// without a change"): the input when no rewrite was applied. A source
/// with a structural error gets no finding (F.9).
pub fn rewrite_and_warn(
    text: &str,
    rules: &[Rule],
    warnings: &[WarningRule],
    release: Option<Release>,
) -> Rewritten {
    let mut rules: Vec<Rule> = rules
        .iter()
        .filter(|r| r.runs_at(release))
        .copied()
        .collect();
    rules.sort_by_key(|r| r.id);
    rules.dedup_by_key(|r| r.id);
    let Ok(mut input) = Step::new(text.to_string()) else {
        return Rewritten::default();
    };
    input.release = release;
    let (mut rewritten, last) = passes(&input, &rules);
    if !warnings.is_empty() {
        let (step, origin) =
            last.unwrap_or_else(|| (input.clone(), (0..input.statements.len()).collect()));
        warn::run(&input, &step, &origin, warnings, &mut rewritten);
    }
    rewritten
}

/// The rewrite of `input` with `rules`, and the output of the last pass
/// with, for each of its statements, the statement of the input it belongs
/// to; `None` when all edits of the file were discarded (the output is the
/// input).
fn passes(input: &Step, rules: &[Rule]) -> (Rewritten, Option<(Step, Vec<usize>)>) {
    // Statements whose edits are discarded; those reported, with the rule
    // whose step failed (the closer of an edit unit is not reported).
    let mut discarded: BTreeSet<usize> = BTreeSet::new();
    let mut reported: BTreeMap<usize, (&'static str, Violation)> = BTreeMap::new();
    loop {
        let (rule, failures, units) = match run(input, rules, &discarded) {
            Ok((step, applied, origin)) => {
                let diagnostics = reported
                    .iter()
                    .map(|(&s, (rule, v))| match input.statements.get(s) {
                        Some(r) => {
                            let range =
                                input.tokens()[r.start].start..input.tokens()[r.end - 1].end;
                            warning("statement", rule, v, range)
                        }
                        // The comments in front of the end of the file (E3).
                        None => {
                            let eof = input.stream.eof_anchor();
                            let mut all = input.comments(eof, TriviaPosition::Leading);
                            let first = all.next().map_or(0, |c| c.start);
                            let last = all.last().map_or(first, |c| c.end);
                            warning("comment", rule, v, first..last)
                        }
                    })
                    .collect();
                if applied.is_empty() {
                    let rewritten = Rewritten {
                        diagnostics,
                        ..Rewritten::default()
                    };
                    return (rewritten, Some((step, origin)));
                }
                let mut groups = vec![0; input.statements.len()];
                for &o in &origin {
                    groups[o] += 1;
                }
                let rewritten = Rewritten {
                    text: Some(step.text.clone()),
                    applied,
                    diagnostics,
                    groups,
                    findings: Vec::new(),
                };
                return (rewritten, Some((step, origin)));
            }
            Err(failed) => failed,
        };
        let before = discarded.len();
        let file = failures.get(&None).cloned();
        let opener_of: BTreeMap<usize, usize> = units.iter().map(|(&o, &c)| (c, o)).collect();
        for (s, v) in failures {
            if let Some(s) = s {
                // An edit unit is discarded whole and reported at its opener.
                let at = opener_of.get(&s).copied().unwrap_or(s);
                reported.entry(at).or_insert((rule, v));
                discarded.extend([s, at]);
                discarded.extend(units.get(&at));
            }
        }
        // A difference outside every statement, or one that discarding
        // statements does not remove, discards all edits of the file.
        let file = file.or_else(|| {
            (discarded.len() == before)
                .then(|| Violation::new("F.2", "a difference remained in a discarded statement"))
        });
        if let Some(v) = file {
            let rewritten = Rewritten {
                diagnostics: vec![warning("file", rule, &v, 0..0)],
                ..Rewritten::default()
            };
            return (rewritten, None);
        }
    }
}

/// The passes over the rules end when one makes no edit; a rule can make
/// room for an earlier one (ABAP-FIX-003 removes a colon in front of a
/// `NOT` that ABAP-FIX-002 then matches), and `fix` must not need a second
/// run for that (F.8). Real rule sets settle in the second pass.
const MAX_PASSES: usize = 4;

/// What a round that passed gives: the output, the applied edits, and the
/// statement of the input that each statement of the output belongs to.
type Round = (Step, Vec<Applied>, Vec<usize>);

/// What a round that failed gives: the rule whose step failed, the failed
/// statements of the input, and the edit units of re-closing (E2b) of the
/// round so far, opener to closer, as statements of the input.
type Failed = (&'static str, Failures, BTreeMap<usize, usize>);

/// One round: all rules from the input, without the edits in `discarded`
/// statements, in passes until a pass makes no edit. Returns the output,
/// the applied edits and, for each statement of the output, the statement
/// of the input whose group it belongs to.
fn run(input: &Step, rules: &[Rule], discarded: &BTreeSet<usize>) -> Result<Round, Failed> {
    let mut step = input.clone();
    // For each statement of `step`, the statement of the input whose group
    // it belongs to.
    let mut origin: Vec<usize> = (0..input.statements.len()).collect();
    let mut applied: Vec<Applied> = Vec::new();
    let mut units: BTreeMap<usize, usize> = BTreeMap::new();
    for _ in 0..MAX_PASSES {
        let mut edited = false;
        for rule in rules {
            // The statement of the input an edit belongs to; the comments
            // in front of the end of the file are a unit of their own (E3).
            let eof = input.statements.len();
            let lift = |s: usize| origin.get(s).copied().unwrap_or(eof);
            let all = (rule.edits)(&step);
            let unit = |e: &Edit| check::comment_unit(&step, e).or(step.statement_of(e.anchor));
            let (comments, edits): (Vec<Edit>, Vec<Edit>) = all
                .into_iter()
                .filter(|e| unit(e).is_none_or(|s| !discarded.contains(&lift(s))))
                .partition(|e| e.comment_edit().is_some());
            if edits.is_empty() && comments.is_empty() {
                continue;
            }
            edited = true;
            let step_units = check::units(&step, &edits);
            units.extend(step_units.iter().map(|&(o, c)| (origin[o], origin[c])));
            let failed = |failures: Failures| {
                let failures = failures
                    .into_iter()
                    .map(|(s, v)| (s.map(lift), v))
                    .collect();
                Err((rule.id, failures, units.clone()))
            };
            let has_check = rule.check.is_some();
            let failures = check::report(&step, rule.id, has_check, &edits, &comments);
            if !failures.is_empty() {
                return failed(failures);
            }
            let after = match next(&step, &edits, &comments) {
                Ok(after) => after,
                Err(v) => return failed(localize(&step, &edits, &comments, v)),
            };
            let (mut failures, mapping) = check::compare(&step, &after, &edits, &comments);
            let t = Transition::new(&step, &after, &mapping);
            if let Some(check) = rule.check {
                for e in edits.iter().chain(&comments) {
                    let s = unit(e);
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
            // An earlier edit's token that this step removes follows to
            // where the edit that removed it stands.
            let end = after.tokens().len();
            for a in &mut applied {
                let i = a.token.0 as usize;
                a.token = match edits.iter().find(|e| e.range.contains(&i)) {
                    Some(e) if mapping.tokens[i].is_none() => position(&mapping, e),
                    _ => follow(&mapping.tokens, a.token, end),
                };
            }
            // An edit unit gets one note, at its opener, or at its created
            // pragma.
            let closers: BTreeSet<usize> = step_units.iter().map(|&(_, c)| c).collect();
            applied.extend(
                edits
                    .iter()
                    .filter(|e| {
                        step.statement_of(e.anchor)
                            .is_none_or(|s| !closers.contains(&s))
                    })
                    .map(|e| Applied {
                        rule: rule.id,
                        token: position(&mapping, e),
                        comment: None,
                    }),
            );
            applied.extend(
                comments
                    .iter()
                    .filter_map(Edit::comment_edit)
                    .filter(|c| !mapping.pragmas.contains_key(&(c.token.0 as usize)))
                    .map(|c| comment_position(&mapping, c, rule.id, end)),
            );
            origin = mapping
                .groups
                .iter()
                .zip(&origin)
                .flat_map(|(g, &o)| std::iter::repeat_n(o, g.len()))
                .collect();
            step = after;
        }
        if !edited {
            break;
        }
    }
    Ok((step, applied, origin))
}

/// The output of `edits` applied to `step`: lexed, with the structural pass
/// and the statements its groups must have (F.6), and with the step's
/// release.
fn next(step: &Step, edits: &[Edit], comments: &[Edit]) -> Result<Step, Violation> {
    let statements: usize = check::group_sizes(step, edits).iter().sum();
    match Step::new(apply::apply(step, edits, comments)) {
        Ok(mut after) if after.statements.len() == statements => {
            after.release = step.release;
            Ok(after)
        }
        Ok(_) => Err(Violation::new(
            "F.6",
            "the statements of the output do not form the groups",
        )),
        Err(d) => Err(Violation::new(
            "F.2",
            format!("the rewritten source has a structural error: {}", d.message),
        )),
    }
}

/// The statements to blame when the output of all `edits` together fails
/// `next` with `v`: those whose edits fail it on their own (a new token
/// that opens a literal, a period that ends no statement). An edit unit of
/// re-closing is applied as one, and blamed at its opener. If none fails,
/// the whole file.
fn localize(step: &Step, edits: &[Edit], comments: &[Edit], v: Violation) -> Failures {
    let opener_of: BTreeMap<usize, usize> = check::units(step, edits)
        .into_iter()
        .map(|(o, c)| (c, o))
        .collect();
    type Unit = (Vec<Edit>, Vec<Edit>);
    let mut by_statement: BTreeMap<Option<usize>, Unit> = BTreeMap::new();
    for e in edits {
        let s = step
            .statement_of(e.anchor)
            .map(|s| opener_of.get(&s).copied().unwrap_or(s));
        by_statement.entry(s).or_default().0.push(e.clone());
    }
    for e in comments {
        let s = check::comment_unit(step, e);
        by_statement.entry(s).or_default().1.push(e.clone());
    }
    let failures: Failures = by_statement
        .into_iter()
        .filter_map(|(s, (edits, comments))| next(step, &edits, &comments).err().map(|v| (s, v)))
        .collect();
    if failures.is_empty() {
        Failures::from([(None, v)])
    } else {
        failures
    }
}

/// Where an edit stands in its step's output: its first new token or
/// converted comma, else its first token, else the token after its range
/// (`mapping` holds it), for a removed statement the first token after it.
fn position(mapping: &Mapping, e: &Edit) -> TokenIndex {
    let start = mapping.edits[&e.range.start];
    let first = e
        .with
        .iter()
        .position(|x| matches!(x, Item::New { .. } | Item::Converted { .. }));
    TokenIndex((start + first.unwrap_or(0)) as u32)
}

/// Where a comment edit stands in its step's output (E3): the changed or
/// added comment, or for a removed one the token it was attached to (the
/// end, `end`, for the end of the file).
fn comment_position(mapping: &Mapping, c: &CommentEdit, rule: &'static str, end: usize) -> Applied {
    let lead = c.position == TriviaPosition::Leading;
    let added = matches!(c.change, CommentChange::Add(_));
    match mapping.comments.get(&(c.token.0, lead, c.index, added)) {
        Some(&(token, l, k)) => Applied {
            rule,
            token,
            comment: Some((l, k)),
        },
        None => Applied {
            rule,
            token: follow(&mapping.tokens, c.token, end),
            comment: None,
        },
    }
}

/// Where input token `i` stands in a step's output; a removed token is
/// followed to the next token that stayed, or to the end, `end`, the
/// number of output tokens.
fn follow(map: &[Option<TokenIndex>], i: TokenIndex, end: usize) -> TokenIndex {
    map.get(i.0 as usize..)
        .and_then(|rest| rest.iter().find_map(|&k| k))
        .unwrap_or(TokenIndex(end as u32))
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
