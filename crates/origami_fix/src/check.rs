//! The generic checker: F.1, F.2 and F.4 to F.6 of docs/REWRITES.md.
//!
//! It reads the edits as the rule reported them, the step's input, and the
//! step's output as lexed from the rewritten text. It never calls the code
//! that applied the edits (`apply`). From the report alone it derives the
//! tokens each statement of the output must have (the input's, with each
//! edit's range replaced by its sequence) and where each comment must be
//! ("Comments of removed and kept tokens"), then compares the output with
//! that token by token.

use crate::{Edit, Item, Step, Violation};
use origami_abap::kinds::{COLON, COMMA, OPAQUE, PERIOD, PRAGMA};
use origami_syntax::{TokenIndex, Trivia, TriviaPosition};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Failed checks by statement; the key `None` stands for the whole file.
pub(crate) type Failures = BTreeMap<Option<usize>, Violation>;

/// Where the input went, valid in the statements that passed [`compare`].
#[derive(Debug, Default)]
pub(crate) struct Mapping {
    /// For each input token, its index in the output; `None` for a removed
    /// token.
    pub tokens: Vec<Option<TokenIndex>>,
    /// For each edit, by the start of its range, the output index of its
    /// first item.
    pub edits: BTreeMap<usize, usize>,
}

/// One step as a rule's check (F.3) sees it, after the generic checks of
/// the edit's statement passed: the step's input, its output, and where
/// each input token and each edit's sequence went.
pub struct Transition<'a> {
    pub before: &'a Step,
    pub after: &'a Step,
    mapping: &'a Mapping,
}

impl<'a> Transition<'a> {
    pub(crate) fn new(before: &'a Step, after: &'a Step, mapping: &'a Mapping) -> Transition<'a> {
        Transition {
            before,
            after,
            mapping,
        }
    }

    /// Where token `i` of the input stands in the output; `None` for a
    /// removed token.
    pub fn after_index(&self, i: TokenIndex) -> Option<TokenIndex> {
        self.mapping.tokens.get(i.0 as usize).copied().flatten()
    }

    /// The output tokens that hold `edit`'s sequence, item `k` at index
    /// `start + k`.
    pub fn output(&self, edit: &Edit) -> Option<Range<usize>> {
        let start = *self.mapping.edits.get(&edit.range.start)?;
        Some(start..start + edit.with.len())
    }
}

/// Checks the report before anything is applied: each edit carries the
/// step's rule ID and its anchor lies in its range (F.1), the rule has a
/// check (F.3), its range is not empty, lies in one statement and holds no
/// period (F.6) and no verbatim token (F.5), it keeps only tokens of its
/// range and each once (F.2), it keeps every pragma of its range next to a
/// token that stood next to it (F.4), and the ranges of two edits neither
/// overlap nor touch (F.2).
pub(crate) fn report(step: &Step, rule: &str, has_check: bool, edits: &[Edit]) -> Failures {
    let mut failures = Failures::new();
    // The ranges of the edits that pass on their own.
    let mut ranges: Vec<&Range<usize>> = Vec::new();
    for e in edits {
        match step.statement_of(e.anchor) {
            None => {
                failures
                    .entry(None)
                    .or_insert_with(|| Violation::new("F.1", "anchor outside the source"));
            }
            Some(s) => match report_one(step, rule, has_check, e, s) {
                Ok(()) => ranges.push(&e.range),
                Err(v) => {
                    failures.entry(Some(s)).or_insert(v);
                }
            },
        }
    }
    ranges.sort_by_key(|r| r.start);
    for w in ranges.windows(2) {
        if w[0].end >= w[1].start {
            let s = step.statement_of(TokenIndex(w[1].start as u32));
            failures.entry(s).or_insert_with(|| {
                Violation::new("F.2", "the ranges of two edits overlap or touch")
            });
        }
    }
    failures
}

fn report_one(
    step: &Step,
    rule: &str,
    has_check: bool,
    e: &Edit,
    s: usize,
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
    let (r, statement) = (&e.range, &step.statements[s]);
    if r.is_empty() {
        return Err(Violation::new("F.2", "an edit with an empty range"));
    }
    if r.start < statement.start || r.end > statement.end {
        return Err(Violation::new("F.6", "an edit spans statements"));
    }
    if !r.contains(&(e.anchor.0 as usize)) {
        return Err(Violation::new("F.1", "the anchor lies outside the range"));
    }
    for i in r.clone() {
        match step.tokens()[i].kind {
            PERIOD => return Err(Violation::new("F.6", "an edit names a period")),
            OPAQUE => return Err(Violation::new("F.5", "an edit names a verbatim region")),
            _ => {}
        }
    }
    let mut kept = BTreeSet::new();
    for k in e.with.iter().filter_map(Item::kept) {
        if !r.contains(&k) {
            return Err(Violation::new(
                "F.2",
                "an edit keeps a token of another range",
            ));
        }
        if !kept.insert(k) {
            return Err(Violation::new("F.2", "an edit keeps a token twice"));
        }
    }
    // A pragma stays, next to a token it stood next to: the token before it
    // still stands before it, or the token after it still after it.
    let kept_at = |j: usize| e.with.get(j).and_then(Item::kept);
    for p in r.clone().filter(|&i| step.tokens()[i].kind == PRAGMA) {
        let Some(j) = e.with.iter().position(|x| x.kept() == Some(p)) else {
            return Err(Violation::new("F.4", "an edit removes a pragma"));
        };
        let before = if j == 0 {
            p == r.start
        } else {
            kept_at(j - 1) == Some(p - 1)
        };
        let after = if j + 1 == e.with.len() {
            p + 1 == r.end
        } else {
            kept_at(j + 1) == Some(p + 1)
        };
        if !before && !after {
            return Err(Violation::new(
                "F.4",
                "a pragma moves away from the tokens around it",
            ));
        }
    }
    Ok(())
}

/// Compares the output with the input statement by statement (F.2, F.4,
/// and F.5 for verbatim regions no edit names). The edits passed
/// [`report`], and both steps have the same number of statements.
pub(crate) fn compare(before: &Step, after: &Step, edits: &[Edit]) -> (Failures, Mapping) {
    let mut mapping = Mapping {
        tokens: vec![None; before.tokens().len()],
        edits: BTreeMap::new(),
    };
    let mut failures = Failures::new();
    let mut by_statement: BTreeMap<usize, Vec<&Edit>> = BTreeMap::new();
    for e in edits {
        if let Some(s) = before.statement_of(e.anchor) {
            by_statement.entry(s).or_default().push(e);
        }
    }
    for s in 0..before.statements.len() {
        let edits = by_statement.get(&s).map_or(&[][..], Vec::as_slice);
        match statement(before, after, s, edits, &mut mapping) {
            Ok(()) => {}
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
    (failures, mapping)
}

/// One token the output must have: an input token (outside every range, or
/// kept by an edit) or a new one, each with its `glued` flag.
enum Expected<'a> {
    Input(usize, bool),
    New(&'a str, bool),
}

/// Checks statement `s` of the output against the input and its edits, and
/// records in `mapping` where its tokens and edits went.
fn statement(
    before: &Step,
    after: &Step,
    s: usize,
    edits: &[&Edit],
    mapping: &mut Mapping,
) -> Result<(), Violation> {
    let range = before.statements[s].clone();
    let out = after.statements[s].clone();
    let tokens = before.tokens();
    let by_start: BTreeMap<usize, &Edit> = edits.iter().map(|e| (e.range.start, *e)).collect();
    let mut expected = Vec::with_capacity(range.len());
    let mut starts = BTreeMap::new();
    let mut i = range.start;
    while i < range.end {
        if let Some(e) = by_start.get(&i) {
            starts.insert(i, expected.len());
            expected.extend(e.with.iter().map(|x| match x {
                Item::Kept { token, glued } => Expected::Input(token.0 as usize, *glued),
                Item::New { text, glued } => Expected::New(text, *glued),
            }));
            i = e.range.end;
        } else {
            expected.push(Expected::Input(i, tokens[i].glued));
            i += 1;
        }
    }
    if out.len() != expected.len() {
        return Err(Violation::new(
            "F.2",
            format!("{} tokens expected, {} found", expected.len(), out.len()),
        ));
    }
    // Where each input token of the statement stands, as an index into
    // `expected`; `None` for a removed one.
    let mut pos = vec![None; range.len()];
    for (j, x) in expected.iter().enumerate() {
        if let Expected::Input(i, _) = *x {
            pos[i - range.start] = Some(j);
        }
    }
    let (leading, trailing) =
        expected_comments(before, &range, edits, &pos, &starts, expected.len())?;
    for (j, x) in expected.iter().enumerate() {
        let o = TokenIndex((out.start + j) as u32);
        let b = after.token(o);
        let found = b.text(&after.text);
        match *x {
            Expected::Input(i, glued) => {
                let a = &tokens[i];
                let text = a.text(&before.text);
                if a.kind != b.kind || text != found || glued != b.glued {
                    return Err(Violation::new(
                        "F.2",
                        format!("`{text}` is `{found}` in the output, or its glue changed"),
                    ));
                }
            }
            Expected::New(text, glued) => {
                if text != found || glued != b.glued {
                    return Err(Violation::new(
                        "F.2",
                        format!(
                            "the new token `{text}` is `{found}` in the output, or its glue differs"
                        ),
                    ));
                }
                let (invariant, what) = match b.kind {
                    PERIOD => ("F.6", "a period"),
                    COMMA => ("F.6", "a comma"),
                    COLON => ("F.6", "a colon"),
                    PRAGMA => ("F.4", "a pragma"),
                    OPAQUE => ("F.5", "a verbatim region"),
                    _ => ("", ""),
                };
                if !what.is_empty() {
                    return Err(Violation::new(
                        invariant,
                        format!("the new token `{text}` is {what}"),
                    ));
                }
            }
        }
        if !same(
            before,
            &leading[j],
            after,
            after.comments(o, TriviaPosition::Leading),
        ) || !same(
            before,
            &trailing[j],
            after,
            after.comments(o, TriviaPosition::Trailing),
        ) {
            return Err(Violation::new(
                "F.4",
                format!("the comments of `{found}` changed"),
            ));
        }
    }
    for (i, j) in pos.iter().enumerate() {
        if let Some(j) = j {
            mapping.tokens[range.start + i] = Some(TokenIndex((out.start + j) as u32));
        }
    }
    for (r, j) in starts {
        mapping.edits.insert(r, out.start + j);
    }
    Ok(())
}

type ByToken<'a> = Vec<Vec<&'a Trivia>>;

/// Where the comments of a statement's tokens must be, by index into the
/// expected output (`pos` maps input tokens to it, `starts` the edits). A
/// token that stays, or that an edit keeps, keeps its comments. Of a
/// removed token, the leading comments lead the next token that stays
/// (kept by its edit, or the token after the range) and the trailing ones
/// trail the previous one (kept, or the token before the range); but those
/// that lead the first token of a range lead the edit's first item, and
/// those that trail the last token trail its last item.
fn expected_comments<'a>(
    before: &'a Step,
    range: &Range<usize>,
    edits: &[&Edit],
    pos: &[Option<usize>],
    starts: &BTreeMap<usize, usize>,
    n: usize,
) -> Result<(ByToken<'a>, ByToken<'a>), Violation> {
    let (mut leading, mut trailing): (ByToken, ByToken) =
        (vec![Vec::new(); n], vec![Vec::new(); n]);
    let lost = || Violation::new("F.4", "a comment would leave its statement");
    let at = |k: usize| pos[k - range.start];
    for i in range.clone() {
        let (lead_to, trail_to) = match (at(i), edits.iter().find(|e| e.range.contains(&i))) {
            (Some(j), _) => (Some(j), Some(j)),
            (None, Some(e)) => {
                let r = &e.range;
                let (first, len) = (starts[&r.start], e.with.len());
                let lead = if i == r.start && len > 0 {
                    Some(first)
                } else {
                    (i + 1..r.end).find_map(at).or_else(|| at(r.end))
                };
                let trail = if i + 1 == r.end && len > 0 {
                    Some(first + len - 1)
                } else {
                    (r.start..i)
                        .rev()
                        .find_map(at)
                        .or_else(|| (r.start > range.start).then(|| at(r.start - 1)).flatten())
                };
                (lead, trail)
            }
            (None, None) => return Err(Violation::new("F.2", "a token no edit names is missing")),
        };
        let token = TokenIndex(i as u32);
        for c in before.comments(token, TriviaPosition::Leading) {
            leading[lead_to.ok_or_else(lost)?].push(c);
        }
        for c in before.comments(token, TriviaPosition::Trailing) {
            trailing[trail_to.ok_or_else(lost)?].push(c);
        }
    }
    if trailing.iter().any(|t| t.len() > 1) {
        return Err(Violation::new(
            "F.4",
            "a token would carry two end-of-line comments",
        ));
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
