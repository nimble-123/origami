//! The generic checker: F.1, F.2 and F.4 to F.6 of docs/REWRITES.md.
//!
//! It reads the edits as the rule reported them, the step's input, and the
//! step's output as lexed from the rewritten text. It never calls the code
//! that applied the edits (`apply`). From the report alone it derives the
//! group of output statements each input statement must have (none for a
//! removed statement, one more for each period its edits add), the tokens
//! of each group (the input's, with each edit's range replaced by its
//! sequence) and where each comment must be ("Comments of removed and moved
//! tokens"), then compares the output with that token by token. The blocks
//! of the output come from its structural pass: each statement keeps its
//! role in a block, and a group of several statements closes every block it
//! opens, a re-closed opener with the closer added behind it (E2b).
//! Comment edits (E3) change, remove or add exactly the comments they
//! name; every other comment is compared as before.

use crate::{CommentChange, Edit, Item, Step, Violation};
use origami_abap::block_pairs::Role;
use origami_abap::kinds::{COLON, COMMA, OPAQUE, PERIOD, PRAGMA};
use origami_syntax::{Placement, TokenIndex, Trivia, TriviaKind, TriviaPosition};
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
    /// first item; with an empty sequence, of the output token after its
    /// range (for a removed statement, the number of output tokens when no
    /// token follows).
    pub edits: BTreeMap<usize, usize>,
    /// For each input statement, its group: the indices of its output
    /// statements.
    pub groups: Vec<Range<usize>>,
    /// The edit units of re-closing (E2b): for the opener its removed
    /// closer, for the closer its opener, as input statements.
    pub units: BTreeMap<usize, usize>,
    /// For each comment a comment edit changes or adds (E3): its output
    /// token, whether it leads it, and its index there.
    pub comments: BTreeMap<Key, (TokenIndex, bool, usize)>,
    /// For each created pragma (E3), by the input index of its `PERIOD` or
    /// `COMMA`, the output index of the pragma.
    pub pragmas: BTreeMap<usize, usize>,
}

/// A comment a comment edit names (E3): its token, whether it leads that
/// token, its index, and whether the edit adds it.
pub(crate) type Key = (u32, bool, usize, bool);

/// The comment edits of a step by the comment they name.
pub(crate) type Named<'a> = BTreeMap<Key, &'a CommentChange>;

/// The comment edits of `edits` by the comment they name; one per comment
/// ([`report_comments`] rejects two).
pub(crate) fn named(edits: &[Edit]) -> Named<'_> {
    edits
        .iter()
        .filter_map(Edit::comment_edit)
        .map(|c| {
            let lead = c.position == TriviaPosition::Leading;
            let added = matches!(c.change, CommentChange::Add(_));
            ((c.token.0, lead, c.index, added), &c.change)
        })
        .collect()
}

/// A comment the output must have: an input comment, with its new text when
/// a comment edit changes it, or a comment line a comment edit adds; `key`
/// for the comments a comment edit names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Want<'a> {
    pub trivia: Option<&'a Trivia>,
    pub text: Option<&'a str>,
    pub key: Option<Key>,
}

/// The comments on `side` of token `t` of `step` after the comment edits:
/// removed ones left out, changed ones with their text, added ones at their
/// index.
pub(crate) fn wanted<'a>(
    step: &'a Step,
    t: TokenIndex,
    side: TriviaPosition,
    named: &Named<'a>,
) -> Vec<Want<'a>> {
    let input = step.comments(t, side).map(|c| Want {
        trivia: Some(c),
        text: None,
        key: None,
    });
    if named.is_empty() {
        return input.collect();
    }
    let lead = side == TriviaPosition::Leading;
    let mut out = Vec::new();
    let mut n = 0;
    let add = |out: &mut Vec<Want<'a>>, i: usize| {
        if let Some(CommentChange::Add(text)) = named.get(&(t.0, lead, i, true)) {
            out.push(Want {
                trivia: None,
                text: Some(text.as_str()),
                key: Some((t.0, lead, i, true)),
            });
        }
    };
    for (i, mut w) in input.enumerate() {
        add(&mut out, i);
        n = i + 1;
        let key = (t.0, lead, i, false);
        match named.get(&key) {
            Some(CommentChange::Remove) => continue,
            Some(CommentChange::Text(text)) => {
                (w.text, w.key) = (Some(text.as_str()), Some(key));
            }
            _ => {}
        }
        out.push(w);
    }
    add(&mut out, n);
    out
}

/// The prefix of a comment that tools read (section "Comment rules and the
/// admission bar"), in upper case; `None` for any other comment.
fn tool_read(text: &str) -> Option<&'static str> {
    let up = text.get(..4).unwrap_or(text).to_ascii_uppercase();
    ["\"!", "\"#EC", "\"#AU", "*\"", "*&"]
        .into_iter()
        .find(|p| up.starts_with(p))
}

/// Whether `text` is a pseudo comment, `"#EC …` in any letter case.
fn pseudo(text: &str) -> bool {
    tool_read(text) == Some("\"#EC")
}

/// The statement a comment edit belongs to (the statement of its token), or
/// for the comments in front of the end of the file `step.statements.len()`,
/// a unit of their own (E3).
pub(crate) fn comment_unit(step: &Step, e: &Edit) -> Option<usize> {
    let c = e.comment_edit()?;
    if c.token == step.stream.eof_anchor() {
        Some(step.statements.len())
    } else {
        step.statement_of(c.token)
    }
}

/// Checks the comment edits before anything is applied (F.1, F.3, F.4):
/// each names a comment that exists (an added one an index up to the
/// number of comments that lead its token), no comment is named twice, a
/// new text is one line, keeps the placement (an end-of-line comment starts
/// with `"`, a comment line with `"` or `*`) and makes no comment that tools
/// read unless the old text was of that kind, and an added comment is a
/// `"` line that is no ABAP Doc or pseudo comment.
pub(crate) fn report_comments(
    step: &Step,
    rule: &str,
    has_check: bool,
    edits: &[Edit],
) -> Failures {
    let mut failures = Failures::new();
    let mut seen = BTreeSet::new();
    for e in edits {
        let Some(c) = e.comment_edit() else { continue };
        let unit = comment_unit(step, e);
        let lead = c.position == TriviaPosition::Leading;
        let added = matches!(c.change, CommentChange::Add(_));
        let fail = |m: String| Err(Violation::new("F.4", m));
        let result = if e.rule != rule {
            Err(Violation::new(
                "F.1",
                format!("{rule} reported an edit of {}", e.rule),
            ))
        } else if !has_check {
            Err(Violation::new(
                "F.3",
                format!("no check is registered for {rule}"),
            ))
        } else if unit.is_none() || (!lead && c.token == step.stream.eof_anchor()) {
            Err(Violation::new(
                "F.1",
                "a comment edit names no token of the source",
            ))
        } else if !seen.insert((c.token.0, lead, c.index, added)) {
            Err(Violation::new("F.2", "two comment edits name one comment"))
        } else {
            let old = step.comments(c.token, c.position).nth(c.index);
            let count = step.comments(c.token, c.position).count();
            match (&c.change, old) {
                (CommentChange::Add(text), _) => {
                    if !lead || c.index > count {
                        fail("an added comment has no place among the leading comments".into())
                    } else if !text.starts_with('"')
                        || text.starts_with("\"!")
                        || text.starts_with("\"#")
                    {
                        fail(format!(
                            "the added comment `{text}` is no `\"` comment of text"
                        ))
                    } else if text.contains(['\n', '\r']) {
                        fail("an added comment holds a line break".into())
                    } else {
                        Ok(())
                    }
                }
                (_, None) => fail("a comment edit names a comment that does not exist".into()),
                (CommentChange::Remove, Some(_)) => Ok(()),
                (CommentChange::Text(text), Some(old)) => {
                    let old_text = old.text(&step.text);
                    let own_line = matches!(
                        old.kind,
                        TriviaKind::Comment {
                            placement: Placement::OwnLine,
                            ..
                        }
                    );
                    let made = tool_read(text);
                    if text.contains(['\n', '\r']) {
                        fail("a changed comment holds a line break".into())
                    } else if !(text.starts_with('"') || own_line && text.starts_with('*')) {
                        fail(format!(
                            "the changed comment `{text}` changes its kind or placement"
                        ))
                    } else if made.is_some() && made != tool_read(old_text) {
                        fail(format!(
                            "the changed comment `{text}` is of a kind tools read"
                        ))
                    } else {
                        Ok(())
                    }
                }
            }
        };
        if let Err(v) = result {
            failures.entry(unit).or_insert(v);
        }
    }
    failures
}

/// The `PERIOD` or `COMMA` in front of which `e` creates a pragma (E3): a
/// range of that token alone, a new token `##…` not glued, and the token
/// kept, glued.
pub(crate) fn created_pragma(step: &Step, e: &Edit) -> Option<usize> {
    let p = e.range.start;
    let one = e.range.len() == 1 && matches!(step.tokens()[p].kind, PERIOD | COMMA);
    let shape = matches!(e.with.as_slice(),
        [Item::New { text, glued: false }, Item::Kept { token, glued: true }]
            if text.starts_with("##") && token.0 as usize == p);
    (one && shape).then_some(p)
}

/// Whether `e` moves a pragma in front of a period (E3): a range from a
/// `PRAGMA` to a `PERIOD` with at least one token, no `COMMA`, `COLON`,
/// `PERIOD` or other `PRAGMA` in between, and the sequence of those tokens,
/// the pragma and the period, all kept.
fn moved_pragma(step: &Step, e: &Edit) -> bool {
    let (r, t) = (&e.range, step.tokens());
    if r.len() < 3 || t[r.start].kind != PRAGMA || t[r.end - 1].kind != PERIOD {
        return false;
    }
    let inner = r.start + 1..r.end - 1;
    if inner
        .clone()
        .any(|i| matches!(t[i].kind, COMMA | COLON | PERIOD | PRAGMA))
    {
        return false;
    }
    let order: Vec<usize> = inner.chain([r.start, r.end - 1]).collect();
    e.with.len() == order.len()
        && e.with
            .iter()
            .zip(&order)
            .all(|(x, &k)| matches!(x, Item::Kept { token, .. } if token.0 as usize == k))
}

/// One step as a rule's check (F.3) sees it, after the generic checks of
/// the edit's statement passed: the step's input, its output, and where
/// each input token, each edit's sequence and each statement went.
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

    /// The group of the input statement that holds `edit` (E2): the indices
    /// into `after.statements` of its output statements, in order. One for
    /// a statement that is neither removed nor split, more for a split, none
    /// for a removed statement (the empty range then starts at the output
    /// statement after it).
    pub fn group(&self, edit: &Edit) -> Option<Range<usize>> {
        let s = self.before.statement_of(edit.anchor)?;
        self.mapping.groups.get(s).cloned()
    }

    /// The other half of `edit`'s edit unit when it re-closes a block (E2b):
    /// for the edit of the opener, the input statement of the closer it
    /// removes with it; for the removal of that closer, the input statement
    /// of the opener. `None` for any other edit.
    pub fn reclosed(&self, edit: &Edit) -> Option<usize> {
        let s = self.before.statement_of(edit.anchor)?;
        self.mapping.units.get(&s).copied()
    }

    /// For a comment edit (E3): the comment in the input (`None` for an
    /// added one) and in the output (`None` for a removed one).
    pub fn comment(&self, edit: &Edit) -> Option<(Option<&'a Trivia>, Option<&'a Trivia>)> {
        let c = edit.comment_edit()?;
        let lead = c.position == TriviaPosition::Leading;
        let added = matches!(c.change, CommentChange::Add(_));
        let input = if added {
            None
        } else {
            self.before.comments(c.token, c.position).nth(c.index)
        };
        let side = |l: bool| {
            if l {
                TriviaPosition::Leading
            } else {
                TriviaPosition::Trailing
            }
        };
        let output = self
            .mapping
            .comments
            .get(&(c.token.0, lead, c.index, added))
            .and_then(|&(t, l, k)| self.after.comments(t, side(l)).nth(k));
        Some((input, output))
    }

    /// For a created pragma or the comment edit of its unit (E3): the output
    /// index of the pragma, and the pseudo comment in the input that trails
    /// the `PERIOD` or `COMMA` in front of which it stands.
    pub fn created_pragma(&self, edit: &Edit) -> Option<(TokenIndex, &'a Trivia)> {
        let p = match edit.comment_edit() {
            Some(c) => c.token.0 as usize,
            None => edit.range.start,
        };
        let at = *self.mapping.pragmas.get(&p)?;
        let pseudo = self
            .before
            .comments(TokenIndex(p as u32), TriviaPosition::Trailing)
            .next()?;
        Some((TokenIndex(at as u32), pseudo))
    }
}

/// Whether `e` removes statement `s` of `step` (E2): its range is the whole
/// statement, period included, and its sequence is empty.
pub(crate) fn removes(step: &Step, s: usize, e: &Edit) -> bool {
    e.with.is_empty() && e.range == step.statements[s]
}

/// Where `e` keeps the period of statement `s` with added statements behind
/// it (E2b): the index of the kept period in the sequence. Its range is the
/// whole statement.
pub(crate) fn extends(step: &Step, s: usize, e: &Edit) -> Option<usize> {
    let r = &step.statements[s];
    if e.range != *r {
        return None;
    }
    let period = r.end - 1;
    let k = e
        .with
        .iter()
        .position(|x| matches!(x, Item::Kept { token, .. } if token.0 as usize == period))?;
    (k + 1 < e.with.len()).then_some(k)
}

/// The edit units of re-closing (E2b) among `edits`, as statements of
/// `step`: an opener that an edit extends, and its closer, which an edit
/// removes. Whether they are valid, [`report`] decides.
pub(crate) fn units(step: &Step, edits: &[Edit]) -> Vec<(usize, usize)> {
    let statement = |e: &Edit| step.statement_of(e.anchor);
    let removed: BTreeSet<usize> = edits
        .iter()
        .filter_map(|e| statement(e).filter(|&s| removes(step, s, e)))
        .collect();
    if removed.is_empty() {
        return Vec::new();
    }
    edits
        .iter()
        .filter_map(|e| {
            let o = statement(e)?;
            extends(step, o, e)?;
            let c = step.block_pair(o)?;
            let opener = matches!(step.block_role(o), Some(Role::Opener(_)));
            (opener && removed.contains(&c)).then_some((o, c))
        })
        .collect()
}

/// Whether a statement between opener `o` and its closer `c` belongs to the
/// block itself (`ELSE`, `ELSEIF`, `WHEN`, `CATCH`).
fn holds_intermediate(step: &Step, o: usize, c: usize) -> bool {
    let mut depth = 0usize;
    for k in o + 1..c {
        match step.block_role(k) {
            Some(Role::Opener(_)) => depth += 1,
            Some(Role::Closer) => depth = depth.saturating_sub(1),
            Some(Role::Intermediate) if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// Whether the added statements of `e`, whose period stands at `k`, end with
/// the closer `closer` alone and a period: `ENDIF.`.
fn ends_with_closer(e: &Edit, k: usize, closer: &str) -> bool {
    let added = &e.with[k + 1..];
    matches!(added, [.., Item::New { text, .. }, Item::New { text: p, .. }]
        if added.len() >= 2
            && text.eq_ignore_ascii_case(closer)
            && p == "."
            && (added.len() == 2 || added[added.len() - 3].is_period()))
}

/// The size of the group of each statement of `step` (F.6): none for a
/// removed statement, otherwise one plus the periods its edits add. An edit
/// counts for the statement of its anchor.
pub(crate) fn group_sizes(step: &Step, edits: &[Edit]) -> Vec<usize> {
    let mut sizes = vec![1; step.statements.len()];
    let mut removed = Vec::new();
    for e in edits {
        if let Some(s) = step.statement_of(e.anchor) {
            if removes(step, s, e) {
                removed.push(s);
            }
            sizes[s] += e.with.iter().filter(|x| x.is_period()).count();
        }
    }
    for s in removed {
        sizes[s] = 0;
    }
    sizes
}

/// Checks the report before anything is applied: each edit carries the
/// step's rule ID and its anchor lies in its range (F.1), the rule has a
/// check (F.3), its range is not empty, lies in one statement and holds no
/// period unless it removes the statement (F.6) and no verbatim token
/// (F.5), it keeps only tokens of its range and each once, a converted
/// comma being a comma (F.2), it keeps every pragma of its range next to a
/// token that stood next to it (F.4), added statements stand behind the
/// kept period and hold new tokens only (F.6), it neither removes, splits
/// nor extends a statement that opens or closes a block, except as an edit
/// unit that re-closes an `IF` block (F.6, E2b), a removed statement has no
/// comment but those that lead it, and a token stays after it when it has
/// those (F.4), and the ranges of two edits neither overlap nor touch
/// unless they lie in different statements (F.2). A created pragma has the
/// removal or change of its pseudo comment among `comments`, and a moved
/// pragma its fixed shape (E3).
pub(crate) fn report(
    step: &Step,
    rule: &str,
    has_check: bool,
    edits: &[Edit],
    comments: &[Edit],
) -> Failures {
    let named = named(comments);
    let mut failures = report_comments(step, rule, has_check, comments);
    // The ranges of the edits that pass on their own, with their statement.
    let mut ranges: Vec<(&Range<usize>, usize)> = Vec::new();
    // The removed statements among them, and whether comments lead them.
    let mut removed: BTreeMap<usize, bool> = BTreeMap::new();
    for e in edits {
        match step.statement_of(e.anchor) {
            None => {
                failures
                    .entry(None)
                    .or_insert_with(|| Violation::new("F.1", "anchor outside the source"));
            }
            Some(s) => match report_one(step, rule, has_check, e, s, &named) {
                Ok(()) => {
                    ranges.push((&e.range, s));
                    if removes(step, s, e) {
                        let first = TokenIndex(e.range.start as u32);
                        let led = wanted(step, first, TriviaPosition::Leading, &named);
                        removed.insert(s, !led.is_empty());
                    }
                }
                Err(v) => {
                    failures.entry(Some(s)).or_insert(v);
                }
            },
        }
    }
    ranges.sort_by_key(|r| r.0.start);
    for w in ranges.windows(2) {
        let ((a, sa), (b, sb)) = (w[0], w[1]);
        if a.end > b.start || (a.end == b.start && sa == sb) {
            failures.entry(Some(sb)).or_insert_with(|| {
                Violation::new("F.2", "the ranges of two edits overlap or touch")
            });
        }
    }
    reclosing(step, edits, &mut failures);
    // The comments that lead a removed statement lead the first token that
    // stays after it; there must be one.
    if removed.values().any(|&led| led) {
        let staying = (0..step.statements.len())
            .rev()
            .find(|s| !removed.contains_key(s));
        for (&s, _) in removed.iter().filter(|(_, led)| **led) {
            if staying.is_none_or(|k| k < s) {
                failures.entry(Some(s)).or_insert_with(|| {
                    Violation::new(
                        "F.4",
                        "comments lead a removed statement after which no token stays",
                    )
                });
            }
        }
    }
    failures
}

/// The edit units of re-closing (E2b): an extended opener re-closes its
/// block, with a closer of its kind as its last added statement, only when
/// an edit of the step removes the closer it pairs with and no statement of
/// the block stands between them; a closer is removed only with such an
/// opener. Both edits passed [`report_one`].
fn reclosing(step: &Step, edits: &[Edit], failures: &mut Failures) {
    let removing = |e: &Edit| step.statement_of(e.anchor).filter(|&s| removes(step, s, e));
    // The closers removed by an edit, and those whose edit passed.
    let removed_by_edit: BTreeSet<usize> = edits.iter().filter_map(removing).collect();
    let passed = |s: usize| !failures.contains_key(&Some(s));
    let removed: BTreeSet<usize> = removed_by_edit
        .iter()
        .copied()
        .filter(|&s| passed(s))
        .collect();
    let mut openers = BTreeSet::new();
    let mut found: Vec<(usize, Violation)> = Vec::new();
    for e in edits {
        let Some(o) = step.statement_of(e.anchor).filter(|&o| passed(o)) else {
            continue;
        };
        let (Some(k), Some(Role::Opener(closer))) = (extends(step, o, e), step.block_role(o))
        else {
            continue;
        };
        let c = step.block_pair(o).unwrap_or(o);
        let fail = |m: &str| Some(Violation::new("F.6", m));
        let failed = if removed_by_edit.contains(&c) && !removed.contains(&c) {
            // The unit fails with its closer.
            failures.get(&Some(c)).cloned()
        } else if !removed.contains(&c) {
            fail("an opener gets added statements, but its closer is not removed in the step")
        } else if !ends_with_closer(e, k, closer) {
            fail("the last added statement of a re-closed opener is not its closer alone")
        } else if holds_intermediate(step, o, c) {
            fail("a statement of the block stands between the re-closed opener and its closer")
        } else {
            None
        };
        match failed {
            Some(v) => found.push((o, v)),
            None => {
                openers.insert(o);
            }
        }
    }
    for &c in &removed {
        let closer = step.block_role(c) == Some(Role::Closer);
        if closer && !step.block_pair(c).is_some_and(|o| openers.contains(&o)) {
            let v = Violation::new(
                "F.6",
                "a closer is removed without its opener re-closing the block",
            );
            found.push((c, v));
        }
    }
    for (s, v) in found {
        failures.entry(Some(s)).or_insert(v);
    }
}

fn report_one(
    step: &Step,
    rule: &str,
    has_check: bool,
    e: &Edit,
    s: usize,
    named: &Named,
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
    let whole = removes(step, s, e);
    let extended = extends(step, s, e);
    // Pragma edits (E3): a pragma created in front of a period or comma,
    // with the removal or change of the pseudo comment that trails it, or a
    // pragma moved in front of the period, carrying no comment.
    let created = created_pragma(step, e);
    let moved = moved_pragma(step, e);
    if let Some(p) = created {
        let token = TokenIndex(p as u32);
        let comment = step.comments(token, TriviaPosition::Trailing).next();
        let unit = match named.get(&(token.0, false, 0, false)) {
            Some(CommentChange::Remove) => true,
            Some(CommentChange::Text(text)) => !pseudo(text),
            _ => false,
        };
        if !unit || !comment.is_some_and(|c| pseudo(c.text(&step.text))) {
            return Err(Violation::new(
                "F.4",
                "a pragma is created without the removal or change of the pseudo comment behind its token",
            ));
        }
    }
    if moved {
        let t = TokenIndex(r.start as u32);
        let lead = step.comments(t, TriviaPosition::Leading).next();
        let trail = step.comments(t, TriviaPosition::Trailing).next();
        if lead.is_some() || trail.is_some() {
            return Err(Violation::new(
                "F.4",
                "a pragma that carries a comment is moved",
            ));
        }
    }
    let pragma_edit = created.is_some() || moved;
    for i in r.clone() {
        match step.tokens()[i].kind {
            PERIOD if !whole && extended.is_none() && !pragma_edit => {
                return Err(Violation::new("F.6", "an edit names a period"));
            }
            OPAQUE => return Err(Violation::new("F.5", "an edit names a verbatim region")),
            _ => {}
        }
    }
    let mut kept = BTreeSet::new();
    for x in &e.with {
        let Some(k) = x.kept() else { continue };
        if !r.contains(&k) {
            return Err(Violation::new(
                "F.2",
                "an edit keeps a token of another range",
            ));
        }
        if !kept.insert(k) {
            return Err(Violation::new("F.2", "an edit keeps a token twice"));
        }
        if matches!(x, Item::Converted { .. }) && step.tokens()[k].kind != COMMA {
            return Err(Violation::new(
                "F.2",
                "an edit keeps a token that is no comma as a period",
            ));
        }
    }
    // Added statements (E2b): the tokens in front of the kept period are
    // the first output statement; behind it stand statements of new tokens
    // only, each ended by a new period.
    if let Some(k) = extended {
        let added = &e.with[k + 1..];
        if e.with[..k].iter().any(Item::is_period) {
            return Err(Violation::new(
                "F.6",
                "a period stands in front of the kept period of added statements",
            ));
        }
        if added.iter().any(|x| !matches!(x, Item::New { .. })) {
            return Err(Violation::new(
                "F.6",
                "an added statement holds a kept token",
            ));
        }
        if !added.last().is_some_and(Item::is_period) {
            return Err(Violation::new(
                "F.6",
                "the added statements do not end with a period",
            ));
        }
    }
    // An opener or closer is removed, split or extended only to re-close an
    // `IF` block (E2b), whose pairing `reclosing` checks.
    if (whole || e.with.iter().any(Item::is_period)) && step.opens_or_closes_block(s) {
        let if_block = |o: usize| step.block_role(o) == Some(Role::Opener("ENDIF"));
        let reclosing = match step.block_role(s) {
            Some(Role::Opener(_)) => extended.is_some() && if_block(s),
            Some(Role::Closer) => whole && step.block_pair(s).is_some_and(if_block),
            _ => false,
        };
        if !reclosing {
            return Err(Violation::new(
                "F.6",
                "an edit removes or splits a statement that opens or closes a block",
            ));
        }
    }
    // A pragma stays, next to a token it stood next to: the token before it
    // still stands before it, or the token after it still after it.
    let kept_at = |j: usize| e.with.get(j).and_then(Item::kept);
    let pragmas = r
        .clone()
        .filter(|&i| !moved && step.tokens()[i].kind == PRAGMA);
    for p in pragmas {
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
    // Of a removed statement, only the comments that lead it have a place
    // to go.
    if whole {
        for i in r.clone() {
            let t = TokenIndex(i as u32);
            let lead = !wanted(step, t, TriviaPosition::Leading, named).is_empty();
            let trail = !wanted(step, t, TriviaPosition::Trailing, named).is_empty();
            if trail || (i > r.start && lead) {
                return Err(Violation::new(
                    "F.4",
                    "a comment of a removed statement cannot keep its place",
                ));
            }
        }
    }
    Ok(())
}

/// Compares the output with the input statement by statement, each with
/// its group of output statements (F.2, F.4, F.6, and F.5 for verbatim
/// regions no edit names). The edits passed [`report`].
pub(crate) fn compare(
    before: &Step,
    after: &Step,
    edits: &[Edit],
    comments: &[Edit],
) -> (Failures, Mapping) {
    let named = named(comments);
    let created: BTreeSet<usize> = edits
        .iter()
        .filter_map(|e| created_pragma(before, e))
        .collect();
    let cx = Cx {
        before,
        after,
        named: &named,
        created: &created,
    };
    let mut mapping = Mapping {
        tokens: vec![None; before.tokens().len()],
        edits: BTreeMap::new(),
        groups: Vec::with_capacity(before.statements.len()),
        units: BTreeMap::new(),
        comments: BTreeMap::new(),
        pragmas: BTreeMap::new(),
    };
    for (o, c) in units(before, edits) {
        mapping.units.insert(o, c);
        mapping.units.insert(c, o);
    }
    let mut failures = Failures::new();
    let mut by_statement: BTreeMap<usize, Vec<&Edit>> = BTreeMap::new();
    for e in edits {
        if let Some(s) = before.statement_of(e.anchor) {
            by_statement.entry(s).or_default().push(e);
        }
    }
    let sizes = group_sizes(before, edits);
    if sizes.iter().sum::<usize>() != after.statements.len() {
        failures.insert(
            None,
            Violation::new("F.6", "the statements of the output do not form the groups"),
        );
        return (failures, mapping);
    }
    // The comments that lead removed statements, waiting for the next token
    // that stays, and those statements.
    let mut carried: Vec<Want> = Vec::new();
    let mut carriers: Vec<usize> = Vec::new();
    let mut g = 0;
    for (s, &size) in sizes.iter().enumerate() {
        let group = g..g + size;
        g = group.end;
        mapping.groups.push(group.clone());
        let edits = by_statement.get(&s).map_or(&[][..], Vec::as_slice);
        if group.is_empty() {
            let next = after
                .statements
                .get(g)
                .map_or(after.tokens().len(), |o| o.start);
            for e in edits {
                mapping.edits.insert(e.range.start, next);
            }
            let first = TokenIndex(before.statements[s].start as u32);
            let n = carried.len();
            carried.extend(wanted(before, first, TriviaPosition::Leading, &named));
            if carried.len() > n {
                carriers.push(s);
            }
            continue;
        }
        let lead = std::mem::take(&mut carried);
        carriers.clear();
        if let Err(v) = statement(&cx, s, edits, group, &lead, &mut mapping) {
            failures.insert(Some(s), v);
        }
    }
    for s in carriers {
        failures.insert(
            Some(s),
            Violation::new(
                "F.4",
                "comments lead a removed statement after which no token stays",
            ),
        );
    }
    // Comments after the last token belong to no statement; comment edits
    // make them a unit of their own (E3).
    let lead = TriviaPosition::Leading;
    let (eof, out_eof) = (before.stream.eof_anchor(), after.stream.eof_anchor());
    let want = wanted(before, eof, lead, &named);
    let edited = named.keys().any(|k| k.0 == eof.0);
    if same(before, &want, after, after.comments(out_eof, lead)) {
        record(&mut mapping, out_eof, true, &want);
    } else {
        failures.insert(
            edited.then_some(before.statements.len()),
            Violation::new("F.4", "the comments at the end of the file changed"),
        );
    }
    for p in created {
        if let Some(&j) = mapping.edits.get(&p) {
            mapping.pragmas.insert(p, j);
        }
    }
    (failures, mapping)
}

/// Records where the named comments of `want` stand: on output token `t`.
fn record(mapping: &mut Mapping, t: TokenIndex, lead: bool, want: &[Want]) {
    for (k, w) in want.iter().enumerate() {
        if let Some(key) = w.key {
            mapping.comments.insert(key, (t, lead, k));
        }
    }
}

/// What the comparison of one statement reads besides it: the step's input
/// and output, the comment edits, and the created pragmas by their token.
struct Cx<'a> {
    before: &'a Step,
    after: &'a Step,
    named: &'a Named<'a>,
    created: &'a BTreeSet<usize>,
}

/// One token the output must have, with its `glued` flag: an input token,
/// outside every range or kept by an edit (`true`), a converted comma, or a
/// new token (`true` for a created pragma, E3).
enum Expected<'a> {
    Input(usize, bool, bool),
    Converted(usize, bool),
    New(&'a str, bool, bool),
}

impl Expected<'_> {
    fn input(&self) -> Option<usize> {
        match *self {
            Expected::Input(i, ..) | Expected::Converted(i, _) => Some(i),
            Expected::New(..) => None,
        }
    }
}

/// Checks statement `s` of the input against its `group` of output
/// statements and its edits, and records in `mapping` where its tokens and
/// edits went. `carried` are the comments that led the removed statements
/// directly in front of it; they lead its first output token.
fn statement(
    cx: &Cx,
    s: usize,
    edits: &[&Edit],
    group: Range<usize>,
    carried: &[Want],
    mapping: &mut Mapping,
) -> Result<(), Violation> {
    let (before, after) = (cx.before, cx.after);
    let range = before.statements[s].clone();
    let out = after.statements[group.start].start..after.statements[group.end - 1].end;
    let tokens = before.tokens();
    let by_start: BTreeMap<usize, &Edit> = edits.iter().map(|e| (e.range.start, *e)).collect();
    let mut expected = Vec::with_capacity(range.len());
    let mut starts = BTreeMap::new();
    // The last token of each output statement of the group, as an index
    // into `expected`: each period of a sequence, the statement's own when
    // added statements follow it (E2b), and the last token.
    let mut ends = Vec::with_capacity(group.len());
    let period = range.end - 1;
    let mut i = range.start;
    while i < range.end {
        if let Some(e) = by_start.get(&i) {
            starts.insert(i, expected.len());
            let pragma = cx.created.contains(&e.range.start);
            for x in &e.with {
                let kept_period =
                    matches!(x, Item::Kept { token, .. } if token.0 as usize == period);
                if x.is_period() || kept_period {
                    ends.push(expected.len());
                }
                expected.push(match x {
                    Item::Kept { token, glued } => Expected::Input(token.0 as usize, *glued, true),
                    Item::Converted { token, glued } => {
                        Expected::Converted(token.0 as usize, *glued)
                    }
                    Item::New { text, glued } => Expected::New(text, *glued, pragma),
                    // Comment edits are compared with the comments.
                    Item::Comment(_) => continue,
                });
            }
            i = e.range.end;
        } else {
            expected.push(Expected::Input(i, tokens[i].glued, false));
            i += 1;
        }
    }
    if out.len() != expected.len() {
        return Err(Violation::new(
            "F.2",
            format!("{} tokens expected, {} found", expected.len(), out.len()),
        ));
    }
    // Added statements end with a period of the sequence, other statements
    // with their own.
    if ends.last() != Some(&(expected.len() - 1)) {
        ends.push(expected.len() - 1);
    }
    if ends.len() != group.len()
        || group
            .clone()
            .zip(&ends)
            .any(|(o, &j)| after.statements[o].end != out.start + j + 1)
    {
        return Err(Violation::new(
            "F.6",
            "the output statements do not end at the periods of the sequence",
        ));
    }
    // Where each input token of the statement stands, as an index into
    // `expected`; `None` for a removed one.
    let mut pos = vec![None; range.len()];
    for (j, x) in expected.iter().enumerate() {
        if let Some(i) = x.input() {
            pos[i - range.start] = Some(j);
        }
    }
    let at = Places {
        expected: &expected,
        pos: &pos,
        starts: &starts,
        ends: &ends,
    };
    let (leading, trailing) = expected_comments(cx, &range, edits, &at, carried)?;
    for (j, x) in expected.iter().enumerate() {
        let o = TokenIndex((out.start + j) as u32);
        let b = after.token(o);
        let found = b.text(&after.text);
        match *x {
            Expected::Input(i, glued, _) => {
                let a = &tokens[i];
                let text = a.text(&before.text);
                if a.kind != b.kind || text != found || glued != b.glued {
                    return Err(Violation::new(
                        "F.2",
                        format!("`{text}` is `{found}` in the output, or its glue changed"),
                    ));
                }
            }
            Expected::Converted(i, glued) => {
                if b.kind != PERIOD || glued != b.glued {
                    return Err(Violation::new(
                        "F.2",
                        format!(
                            "the comma kept as a period is `{found}` in the output, or its glue changed (token {i})"
                        ),
                    ));
                }
            }
            Expected::New(text, glued, pragma) => {
                if text != found || glued != b.glued {
                    return Err(Violation::new(
                        "F.2",
                        format!(
                            "the new token `{text}` is `{found}` in the output, or its glue differs"
                        ),
                    ));
                }
                if pragma && b.kind != PRAGMA {
                    return Err(Violation::new(
                        "F.2",
                        format!("the created pragma `{text}` is no pragma in the output"),
                    ));
                }
                let (invariant, what) = match b.kind {
                    COMMA => ("F.6", "a comma"),
                    COLON => ("F.6", "a colon"),
                    PRAGMA if !pragma => ("F.4", "a pragma"),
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
    // Each period of a sequence ends an output statement that is not empty:
    // it follows a token that is no period, colon or comma, and a token that
    // is none of them stands between it and the next period.
    let punctuation =
        |j: usize| matches!(after.tokens()[out.start + j].kind, PERIOD | COLON | COMMA);
    for (k, &p) in ends[..ends.len() - 1].iter().enumerate() {
        if p == 0 || punctuation(p - 1) {
            return Err(Violation::new(
                "F.6",
                "a period of the sequence ends an empty statement",
            ));
        }
        if (p + 1..ends[k + 1]).all(punctuation) {
            return Err(Violation::new(
                "F.6",
                "a period of the sequence is followed by an empty statement",
            ));
        }
    }
    blocks(before, after, s, &group)?;
    for (j, (lead, trail)) in leading.iter().zip(&trailing).enumerate() {
        let o = TokenIndex((out.start + j) as u32);
        record(mapping, o, true, lead);
        record(mapping, o, false, trail);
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

/// The blocks of statement `s`'s group in the output, by the structural
/// pass over it (F.6): a group of one statement opens or closes a block
/// only as the statement did, of the same kind. In a larger group, every block a statement of the group opens
/// is closed in it, in the nesting the structural pass found, and no
/// statement of it closes or belongs to a block opened outside it; the first
/// statement of an opener or an intermediate keeps its role, and an opener
/// is closed by the last statement of its group (re-closing, E2b).
fn blocks(before: &Step, after: &Step, s: usize, group: &Range<usize>) -> Result<(), Violation> {
    let fail = |message: &str| Err(Violation::new("F.6", message));
    let role = before.block_role(s);
    if group.len() == 1 {
        let block = |r: Option<Role>| matches!(r, Some(Role::Opener(_) | Role::Closer));
        let found = after.block_role(group.start);
        if (block(role) || block(found)) && found != role {
            return fail("the statement changes its role in a block");
        }
        return Ok(());
    }
    let mut open: Vec<&str> = Vec::new();
    let mut rest = group.clone();
    if let Some(r @ (Role::Opener(_) | Role::Intermediate)) = role {
        if after.block_role(group.start) != Some(r) {
            return fail("the statement changes its role in a block");
        }
        if let Role::Opener(closer) = r {
            open.push(closer);
        }
        rest.start += 1;
    }
    for o in rest {
        match after.block_role(o) {
            Some(Role::Opener(closer)) => open.push(closer),
            Some(Role::Closer) if open.pop().is_none() => {
                return fail("an added closer closes a block opened outside its group");
            }
            Some(Role::Intermediate) if open.is_empty() => {
                return fail("an added statement belongs to a block opened outside its group");
            }
            _ => {}
        }
    }
    if !open.is_empty() {
        return fail("a block opened in the group is not closed in it");
    }
    if matches!(role, Some(Role::Opener(_))) && after.block_pair(group.start) != Some(group.end - 1)
    {
        return fail("the re-closed opener does not pair with the closer added behind it");
    }
    Ok(())
}

type ByToken<'a> = Vec<Vec<Want<'a>>>;

/// The expected output of one statement: its tokens, where each input token
/// stands in it, where each edit starts, and where each output statement
/// ends.
struct Places<'p, 'a> {
    expected: &'p [Expected<'a>],
    pos: &'p [Option<usize>],
    starts: &'p BTreeMap<usize, usize>,
    ends: &'p [usize],
}

/// Where the comments of a statement's tokens must be, by index into the
/// expected output. A token that stays, or that an edit keeps, keeps its
/// comments. Of a removed token, the leading comments lead the next token
/// that stays (kept by its edit, or the token after the range) and the
/// trailing ones trail the previous one (kept, or the token before the
/// range); but those that lead the first token of a range lead the edit's
/// first item, and those that trail the last token trail its last item.
/// The comments that led the removed statements in front of the statement
/// (`carried`) lead its first token, in front of its own. In a split, an
/// output statement after the first that begins with new tokens has the
/// leading comments of its first kept token on its first token.
fn expected_comments<'a>(
    cx: &Cx<'a>,
    range: &Range<usize>,
    edits: &[&Edit],
    places: &Places,
    carried: &[Want<'a>],
) -> Result<(ByToken<'a>, ByToken<'a>), Violation> {
    let before = cx.before;
    let Places {
        expected,
        pos,
        starts,
        ends,
    } = *places;
    let n = expected.len();
    let (mut leading, mut trailing): (ByToken, ByToken) =
        (vec![Vec::new(); n], vec![Vec::new(); n]);
    leading[0].extend_from_slice(carried);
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
        if cx.named.is_empty() {
            // Without comment edits, the comments of the input as they are.
            let input = |c| Want {
                trivia: Some(c),
                text: None,
                key: None,
            };
            for c in before.comments(token, TriviaPosition::Leading) {
                leading[lead_to.ok_or_else(lost)?].push(input(c));
            }
            for c in before.comments(token, TriviaPosition::Trailing) {
                trailing[trail_to.ok_or_else(lost)?].push(input(c));
            }
            continue;
        }
        for c in wanted(before, token, TriviaPosition::Leading, cx.named) {
            leading[lead_to.ok_or_else(lost)?].push(c);
        }
        for c in wanted(before, token, TriviaPosition::Trailing, cx.named) {
            trailing[trail_to.ok_or_else(lost)?].push(c);
        }
    }
    let new = |j: usize| matches!(expected[j], Expected::New(..));
    for (k, &p) in ends[..ends.len() - 1].iter().enumerate() {
        let first = p + 1;
        if first >= n || !new(first) {
            continue;
        }
        let kept = (first + 1..ends[k + 1])
            .find(|&j| !new(j))
            .filter(|&j| matches!(expected[j], Expected::Input(_, _, true)));
        if let Some(j) = kept {
            let moved = std::mem::take(&mut leading[j]);
            leading[first].extend(moved);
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
/// placement; a changed comment with its new text and its placement, an
/// added one with its text, on a line of its own.
fn same<'b>(
    before: &Step,
    expected: &[Want],
    after: &'b Step,
    found: impl Iterator<Item = &'b Trivia>,
) -> bool {
    let found: Vec<&Trivia> = found.collect();
    let placement = |t: &Trivia| match t.kind {
        TriviaKind::Comment { placement, .. } => Some(placement),
        _ => None,
    };
    expected.len() == found.len()
        && expected.iter().zip(&found).all(|(w, b)| {
            let text = b.text(&after.text);
            match (w.trivia, w.text) {
                (Some(a), None) => a.kind == b.kind && a.text(&before.text) == text,
                (Some(a), Some(t)) => placement(a) == placement(b) && t == text,
                (None, Some(t)) => placement(b) == Some(Placement::OwnLine) && t == text,
                (None, None) => false,
            }
        })
}
