//! The generic checker: F.1, F.2 and F.4 to F.6 of docs/REWRITES.md.
//!
//! It reads the edits as the rule reported them, the step's input, and the
//! step's output as lexed from the rewritten text. It never calls the code
//! that applied the edits (`apply`). From the report alone it derives which
//! input token each output token must be (a removed anchor is missing, a
//! moved anchor stands after its target) and where each comment must be,
//! then compares the two token sequences token by token: tokens no edit
//! names must be identical, and every comment must be where the section
//! "Comments of removed and moved tokens" puts it.

use crate::{Change, Edit, Step, Violation};
use origami_abap::kinds::{OPAQUE, PERIOD, PRAGMA};
use origami_syntax::{TokenIndex, Trivia, TriviaPosition};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Failed checks by statement; the key `None` stands for the whole file.
pub(crate) type Failures = BTreeMap<Option<usize>, Violation>;

/// One step as a rule's check (F.3) sees it, after the generic checks of
/// the edit's statement passed: the step's input, its output, and where
/// each input token went.
pub struct Transition<'a> {
    pub before: &'a Step,
    pub after: &'a Step,
    map: &'a [Option<TokenIndex>],
}

impl<'a> Transition<'a> {
    pub(crate) fn new(
        before: &'a Step,
        after: &'a Step,
        map: &'a [Option<TokenIndex>],
    ) -> Transition<'a> {
        Transition { before, after, map }
    }

    /// Where token `i` of the input stands in the output; `None` for a
    /// removed token.
    pub fn after_index(&self, i: TokenIndex) -> Option<TokenIndex> {
        self.map.get(i.0 as usize).copied().flatten()
    }
}

/// Checks the report before anything is applied: each edit carries the
/// step's rule ID (F.1) and has a check (F.3); the tokens it names or
/// changes lie in one statement and are no period (F.6), no verbatim region
/// (F.5) and no pragma (F.4); and no token is changed by two edits.
pub(crate) fn report(step: &Step, rule: &str, has_check: bool, edits: &[Edit]) -> Failures {
    let mut failures = Failures::new();
    let mut seen = BTreeSet::new();
    for e in edits {
        let s = step.statement_of(e.anchor);
        if s.is_none() {
            failures
                .entry(None)
                .or_insert_with(|| Violation::new("F.1", "anchor outside the source"));
        } else if let Err(v) = report_one(step, rule, has_check, e, s, &mut seen) {
            failures.entry(s).or_insert(v);
        }
    }
    failures
}

fn report_one(
    step: &Step,
    rule: &str,
    has_check: bool,
    e: &Edit,
    statement: Option<usize>,
    seen: &mut BTreeSet<TokenIndex>,
) -> Result<(), Violation> {
    if e.rule != rule {
        return Err(Violation::new(
            "F.1",
            format!("{rule} reported an edit of {}", e.rule),
        ));
    }
    if !has_check {
        return Err(Violation::new(
            "F.3",
            format!("no check is registered for {rule}"),
        ));
    }
    // The anchor and a move's target change too, and so does the token
    // after a removed anchor (its `glued` flag).
    let mut touched: BTreeSet<TokenIndex> = e.names.iter().copied().collect();
    touched.insert(e.anchor);
    match e.change {
        Change::Replace(_) => {}
        Change::MoveAfter(t) if t == e.anchor => {
            return Err(Violation::new("F.2", "a token moved behind itself"));
        }
        Change::MoveAfter(t) => {
            touched.insert(t);
        }
        Change::Remove => {
            touched.insert(TokenIndex(e.anchor.0 + 1));
        }
    }
    for &t in &touched {
        if (t.0 as usize) >= step.tokens().len() || step.statement_of(t) != statement {
            return Err(Violation::new("F.6", "an edit spans statements"));
        }
        match step.token(t).kind {
            PERIOD => return Err(Violation::new("F.6", "an edit names a period")),
            OPAQUE => return Err(Violation::new("F.5", "an edit names a verbatim region")),
            PRAGMA => return Err(Violation::new("F.4", "an edit names a pragma")),
            _ => {}
        }
    }
    if !touched.is_disjoint(seen) {
        return Err(Violation::new("F.2", "two edits change the same token"));
    }
    seen.extend(touched);
    Ok(())
}

/// Compares the output with the input statement by statement (F.2, F.4,
/// and F.5 for verbatim regions no edit names). The edits passed
/// [`report`], and both steps have the same number of statements. Also
/// returns where each input token went, valid in the statements that
/// passed.
pub(crate) fn compare(
    before: &Step,
    after: &Step,
    edits: &[Edit],
) -> (Failures, Vec<Option<TokenIndex>>) {
    let mut map = vec![None; before.tokens().len()];
    let mut failures = Failures::new();
    let mut by_statement: BTreeMap<usize, Vec<&Edit>> = BTreeMap::new();
    for e in edits {
        if let Some(s) = before.statement_of(e.anchor) {
            by_statement.entry(s).or_default().push(e);
        }
    }
    for s in 0..before.statements.len() {
        let edits = by_statement.get(&s).map_or(&[][..], Vec::as_slice);
        match statement(before, after, s, edits) {
            Ok(order) => {
                let start = after.statements[s].start;
                for (j, i) in order.into_iter().enumerate() {
                    map[i] = Some(TokenIndex((start + j) as u32));
                }
            }
            Err(v) => {
                failures.insert(Some(s), v);
            }
        }
    }
    // Comments after the last token belong to no statement.
    let lead = TriviaPosition::Leading;
    let eof: Vec<&Trivia> = before.comments(before.stream.eof_anchor(), lead).collect();
    if !same(
        before,
        &eof,
        after,
        after.comments(after.stream.eof_anchor(), lead),
    ) {
        failures.insert(
            None,
            Violation::new("F.4", "the comments at the end of the file changed"),
        );
    }
    (failures, map)
}

/// The input tokens of statement `s` in the order the output must have
/// them, if the output has them so.
fn statement(
    before: &Step,
    after: &Step,
    s: usize,
    edits: &[&Edit],
) -> Result<Vec<usize>, Violation> {
    let range = before.statements[s].clone();
    let out = after.statements[s].clone();
    let named: BTreeSet<usize> = edits
        .iter()
        .flat_map(|e| &e.names)
        .map(|t| t.0 as usize)
        .collect();
    let mut taken = BTreeSet::new();
    let mut moved_to = BTreeMap::new();
    for e in edits {
        match e.change {
            Change::Replace(_) => {}
            Change::MoveAfter(t) => {
                taken.insert(e.anchor.0 as usize);
                moved_to.insert(t.0 as usize, e.anchor.0 as usize);
            }
            Change::Remove => {
                taken.insert(e.anchor.0 as usize);
            }
        }
    }
    let mut order = Vec::with_capacity(range.len());
    for i in range.clone() {
        if !taken.contains(&i) {
            order.push(i);
        }
        if let Some(&m) = moved_to.get(&i) {
            order.push(m);
        }
    }
    let unnamed = |i: &usize| !named.contains(i);
    if !range
        .clone()
        .filter(unnamed)
        .eq(order.iter().copied().filter(unnamed))
    {
        return Err(Violation::new(
            "F.2",
            "a token no edit names was removed or moved",
        ));
    }
    if out.len() != order.len() {
        return Err(Violation::new(
            "F.2",
            format!("{} tokens expected, {} found", order.len(), out.len()),
        ));
    }
    let (leading, trailing) = expected_comments(before, &range, &taken)?;
    let none = Vec::new();
    for (j, &i) in order.iter().enumerate() {
        let o = TokenIndex((out.start + j) as u32);
        let (a, b) = (&before.tokens()[i], after.token(o));
        let text = a.text(&before.text);
        if unnamed(&i) && (a.kind != b.kind || text != b.text(&after.text) || a.glued != b.glued) {
            return Err(Violation::new(
                "F.2",
                format!("`{text}` changed, but no edit names it"),
            ));
        }
        let lead = leading.get(&i).unwrap_or(&none);
        let trail = trailing.get(&i).unwrap_or(&none);
        if !same(
            before,
            lead,
            after,
            after.comments(o, TriviaPosition::Leading),
        ) || !same(
            before,
            trail,
            after,
            after.comments(o, TriviaPosition::Trailing),
        ) {
            return Err(Violation::new(
                "F.4",
                format!("the comments of `{text}` changed"),
            ));
        }
    }
    Ok(order)
}

type ByToken<'a> = BTreeMap<usize, Vec<&'a Trivia>>;

/// Where the comments of a statement's tokens must be: on the same token,
/// except for a removed or moved token, whose leading comments lead the
/// next remaining token (in front of that token's own) and whose trailing
/// comments trail the previous one (after that token's own).
fn expected_comments<'a>(
    before: &'a Step,
    range: &Range<usize>,
    taken: &BTreeSet<usize>,
) -> Result<(ByToken<'a>, ByToken<'a>), Violation> {
    let (mut leading, mut trailing) = (ByToken::new(), ByToken::new());
    let lost = || Violation::new("F.4", "a comment would leave its statement");
    for i in range.clone() {
        let (lead_to, trail_to) = if taken.contains(&i) {
            (
                (i + 1..range.end).find(|k| !taken.contains(k)),
                (range.start..i).rev().find(|k| !taken.contains(k)),
            )
        } else {
            (Some(i), Some(i))
        };
        let at = TokenIndex(i as u32);
        for c in before.comments(at, TriviaPosition::Leading) {
            leading
                .entry(lead_to.ok_or_else(lost)?)
                .or_default()
                .push(c);
        }
        for c in before.comments(at, TriviaPosition::Trailing) {
            trailing
                .entry(trail_to.ok_or_else(lost)?)
                .or_default()
                .push(c);
        }
    }
    Ok((leading, trailing))
}

/// Same comments: same number, and each with the same text, syntax and
/// placement.
fn same<'b>(
    before: &Step,
    expected: &[&Trivia],
    after: &'b Step,
    found: impl Iterator<Item = &'b Trivia>,
) -> bool {
    let found: Vec<&Trivia> = found.collect();
    expected.len() == found.len()
        && expected
            .iter()
            .zip(&found)
            .all(|(a, b)| a.kind == b.kind && a.text(&before.text) == b.text(&after.text))
}
