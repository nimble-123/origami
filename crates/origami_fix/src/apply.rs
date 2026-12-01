//! Applies edits that passed `check::report` to the source text.
//!
//! Only the text between tokens around an edit changes; everything else is
//! copied byte for byte, so the rewritten source keeps its lines where no
//! comment has to move. The result is lexed again and checked by
//! `check::compare`, which does not trust this code: an edit that cannot
//! be written (two end-of-line comments on one token, a glued token after a
//! comment, a new text that is not one token) shows up there as a
//! difference.
//!
//! A removed statement (E2) writes nothing, and the trivia in front of it
//! goes with it: the token after it keeps only the trivia in front of
//! itself. A period of a split is written as a token of its own, a
//! converted comma in the place of the comma.

use crate::{Edit, Item, Step};
use origami_abap::kinds::PERIOD;
use origami_syntax::{TokenIndex, Trivia, TriviaKind, TriviaPosition};
use std::collections::{BTreeMap, BTreeSet};

/// One token of the output.
struct Piece<'a> {
    /// The input token, unless the piece is new.
    input: Option<usize>,
    text: &'a str,
    glued: bool,
    /// Where the line starts whose indentation the piece takes when it
    /// starts a line: its own, or for a new token that of its edit's first
    /// token.
    line_of: u32,
    /// For a new token that starts an output statement of a split, the
    /// first kept token of that statement, whose line breaks it takes.
    split_start: Option<usize>,
}

pub(crate) fn apply(step: &Step, edits: &[Edit]) -> String {
    let text = step.text.as_str();
    let tokens = step.tokens();
    let n = tokens.len();
    let by_start: BTreeMap<usize, &Edit> = edits.iter().map(|e| (e.range.start, e)).collect();
    let mut pieces: Vec<Piece> = Vec::with_capacity(n);
    // The piece of each input token that is written, the first piece of
    // each edit, and the edit whose range holds a token.
    let mut piece_of: Vec<Option<usize>> = vec![None; n];
    let mut first = BTreeMap::new();
    let mut owner: Vec<Option<&Edit>> = vec![None; n];
    // For the first piece of each edit, the start of its range; the token
    // after each range.
    let mut first_of: Vec<Option<usize>> = Vec::with_capacity(n);
    let range_ends: BTreeSet<usize> = edits.iter().map(|e| e.range.end).collect();
    // The ends of the removed statements' ranges, ascending, and for each
    // removed statement, by its first token, the piece after it.
    let mut removed_ends: Vec<usize> = Vec::new();
    let mut after_removed: BTreeMap<usize, usize> = BTreeMap::new();
    // The tokens after the statements with added statements (E2b).
    let mut extended_ends: BTreeSet<usize> = BTreeSet::new();
    let input = |k: usize, glued: bool| Piece {
        input: Some(k),
        text: tokens[k].text(text),
        glued,
        line_of: tokens[k].start,
        split_start: None,
    };
    let mut i = 0;
    while i < n {
        let Some(&e) = by_start.get(&i) else {
            piece_of[i] = Some(pieces.len());
            pieces.push(input(i, tokens[i].glued));
            i += 1;
            continue;
        };
        first.insert(i, pieces.len());
        if e.with.is_empty() && tokens[e.range.end - 1].kind == PERIOD {
            after_removed.insert(i, pieces.len());
            removed_ends.push(e.range.end);
        } else {
            if tokens[e.range.end - 1].kind == PERIOD {
                extended_ends.insert(e.range.end);
            }
            first_of.resize(pieces.len(), None);
            first_of.push(Some(i));
        }
        for (t, x) in e.with.iter().enumerate() {
            match x {
                Item::Kept { token, glued } => {
                    let k = token.0 as usize;
                    piece_of[k] = Some(pieces.len());
                    pieces.push(input(k, *glued));
                }
                Item::Converted { token, glued } => {
                    let k = token.0 as usize;
                    piece_of[k] = Some(pieces.len());
                    pieces.push(Piece {
                        text: ".",
                        ..input(k, *glued)
                    });
                }
                Item::New { text: new, glued } => {
                    let split_start = (t > 0 && e.with[t - 1].is_period())
                        .then(|| first_kept(&e.with[t..]))
                        .flatten();
                    pieces.push(Piece {
                        input: None,
                        text: new,
                        glued: *glued,
                        line_of: tokens[i].start,
                        split_start,
                    })
                }
            }
        }
        for k in e.range.clone() {
            owner[k] = Some(e);
        }
        i = e.range.end;
    }
    first_of.resize(pieces.len(), None);

    // A written token keeps its comments. Those of a removed token go to
    // the nearest written token, leading ones forward and trailing ones
    // backward; at the edges of a range, to the edit's first or last item.
    // Source order puts them in front of the target's own leading comments
    // and after its own trailing comment.
    let mut leading: Vec<Vec<&Trivia>> = vec![Vec::new(); pieces.len()];
    let mut trailing: Vec<Vec<&Trivia>> = vec![Vec::new(); pieces.len()];
    for c in step.stream.trivia.iter().filter(|t| t.is_comment()) {
        let a = c.anchor.0 as usize;
        if a >= n {
            continue; // end of file: copied with the text after the last token
        }
        let lead = c.position == TriviaPosition::Leading;
        let target = match (piece_of[a], owner[a]) {
            (Some(p), _) => Some(p),
            (None, Some(e)) => {
                let (r, f, len) = (&e.range, first[&e.range.start], e.with.len());
                if let Some(&next) = after_removed.get(&r.start) {
                    // Those in front of a removed statement lead the first
                    // token after it; no other comment has a place.
                    (lead && a == r.start && next < pieces.len()).then_some(next)
                } else if lead && a == r.start && len > 0 {
                    Some(f)
                } else if lead {
                    (a + 1..=r.end).find_map(|k| piece_of[k])
                } else if a + 1 == r.end && len > 0 {
                    Some(f + len - 1)
                } else {
                    // Not into the statement before (the checker rejects it).
                    let s = step
                        .statement_of(TokenIndex(a as u32))
                        .map_or(0, |s| step.statements[s].start);
                    (r.start.saturating_sub(1).max(s)..a)
                        .rev()
                        .find_map(|k| piece_of[k])
                }
            }
            (None, None) => None,
        };
        match (target, lead) {
            (Some(p), true) => leading[p].push(c),
            (Some(p), false) => trailing[p].push(c),
            (None, _) => {} // lost: the checker rejects the edit
        }
    }
    // A split: an output statement that begins with new tokens takes the
    // comments that lead its first kept token on its first token.
    for e in edits {
        let f = first[&e.range.start];
        for (t, x) in e.with.iter().enumerate() {
            if x.is_period() && matches!(e.with.get(t + 1), Some(Item::New { .. })) {
                let at = e.with[t + 1..]
                    .iter()
                    .position(|y| y.is_period() || !matches!(y, Item::New { .. }))
                    .map(|d| t + 1 + d)
                    .filter(|&u| matches!(e.with[u], Item::Kept { .. }));
                if let Some(u) = at {
                    let moved = std::mem::take(&mut leading[f + u]);
                    leading[f + t + 1].extend(moved);
                }
            }
        }
    }

    let span = |a: u32, b: u32| &text[a as usize..b as usize];
    // A token that starts a line is never written in column 1 if it starts
    // with `*`, which would make it a comment.
    let indent_for = |line: u32, p: &Piece| {
        let i = indent(text, line);
        if i.is_empty() && p.text.starts_with('*') {
            " "
        } else {
            i
        }
    };
    let trivia = &step.stream.trivia;
    let newlines = |from: u32, to: u32| {
        trivia[trivia.partition_point(|t| t.start < from)..]
            .iter()
            .take_while(|t| t.end <= to)
            .filter(|t| t.kind == TriviaKind::Newline)
            .count()
    };
    // Where the blanks and line breaks directly in front of `at` start, and
    // where those directly behind it end.
    let blank_from = |at: u32| {
        let mut from = at;
        for t in trivia[..trivia.partition_point(|t| t.start < at)]
            .iter()
            .rev()
        {
            if t.end != from || t.is_comment() {
                break;
            }
            from = t.start;
        }
        from
    };
    let blank_to = |at: u32| {
        let mut to = at;
        for t in &trivia[trivia.partition_point(|t| t.start < at)..] {
            if t.start != to || t.is_comment() {
                break;
            }
            to = t.end;
        }
        to
    };
    let mut out = String::with_capacity(text.len());
    // Where the output stood after each piece.
    let mut ends: Vec<usize> = Vec::with_capacity(pieces.len());
    for (j, p) in pieces.iter().enumerate() {
        let prev = j.checked_sub(1);
        let gap = match (prev.and_then(|q| pieces[q].input), p.input) {
            // Two input tokens that stay next to each other.
            (Some(l), Some(r)) if l + 1 == r && p.glued == tokens[r].glued => {
                span(tokens[l].end, tokens[r].start).to_string()
            }
            (None, Some(0)) if j == 0 => span(0, tokens[0].start).to_string(),
            _ => {
                let trail = prev.map_or(&[][..], |q| trailing[q].as_slice());
                let lead = leading[j].as_slice();
                if trail.is_empty() && lead.is_empty() {
                    if p.glued {
                        String::new()
                    } else {
                        // An input token in order (only new tokens between
                        // it and the input token before it that is written)
                        // keeps the line breaks that stood between the two,
                        // less those the output has since then (behind a
                        // comment). An edit's first token out of order
                        // takes those in front of the range, the token
                        // after a range those after its last token.
                        // The trivia of a removed statement in between is
                        // not kept, only the trivia behind it. The token
                        // after added statements (E2b) keeps the line breaks
                        // behind the kept period and its comment.
                        let in_order = p.input.and_then(|r| {
                            if extended_ends.contains(&r) {
                                let k = TokenIndex((r - 1) as u32);
                                let trail = step.comments(k, TriviaPosition::Trailing).last();
                                let from = trail.map_or(tokens[r - 1].end, |c| c.end);
                                return Some(newlines(from, tokens[r].start));
                            }
                            let before = (0..r).rev().find(|&k| piece_of[k].is_some());
                            let (from, q) = match before {
                                Some(k) => (tokens[k].end, piece_of[k]?),
                                None => (0, 0),
                            };
                            let from = removed_ends[..removed_ends.partition_point(|&x| x <= r)]
                                .last()
                                .filter(|&&x| before.is_none_or(|k| x > k + 1))
                                .map_or(from, |&x| tokens[x - 1].end);
                            let between = if before.is_some() { q + 1 } else { 0 };
                            (between <= j && pieces[between..j].iter().all(|x| x.input.is_none()))
                                .then(|| {
                                    let since = if before.is_some() { ends[q] } else { 0 };
                                    let written = out[since..].matches('\n').count();
                                    newlines(from, tokens[r].start).saturating_sub(written)
                                })
                        });
                        let (breaks, line) = match (in_order, first_of[j], p.input) {
                            (Some(b), ..) => (b, p.line_of),
                            (None, Some(s), _) => {
                                let from = s.checked_sub(1).map_or(0, |k| tokens[k].end);
                                (newlines(from, tokens[s].start), tokens[s].start)
                            }
                            (None, None, Some(r)) if range_ends.contains(&r) => {
                                (newlines(tokens[r - 1].end, tokens[r].start), p.line_of)
                            }
                            // The first new token of an output statement
                            // of a split takes the line breaks in front of
                            // its first kept token, which then follows on
                            // the same line.
                            _ => match p.split_start {
                                Some(k) => (
                                    newlines(tokens[k - 1].end, tokens[k].start),
                                    tokens[k].start,
                                ),
                                None => (0, p.line_of),
                            },
                        };
                        if breaks == 0 && j > 0 {
                            " ".to_string()
                        } else {
                            "\n".repeat(breaks) + indent_for(line, p)
                        }
                    }
                } else {
                    // Each comment, and the piece after them, is written
                    // with the blanks and line breaks that stood in front
                    // of it in the input, byte for byte, when the output
                    // puts it behind the same element as the input did (a
                    // comment that stays in front of the same position).
                    // The piece stands in the place of its own input token,
                    // an edit's first piece in that of the range's first
                    // token. Otherwise (the comment was redirected, or the
                    // piece follows a redirected comment) an element that
                    // starts a line gets the most line breaks of: those
                    // behind the comment written last; before the first
                    // comment line of the gap, those in front of the
                    // piece's place; for a comment behind another comment,
                    // those in front of it. A redirected comment so keeps
                    // its own blank lines, but never adds one between the
                    // statement and the one before it, and its indentation
                    // is that of its own line.
                    let mut s = String::new();
                    let place = first_of[j].or(p.input);
                    // Where the source text written last ends: `Some(0)`
                    // at the start of the file, `None` behind a new token.
                    let mut at = match prev {
                        Some(q) => pieces[q].input.map(|k| tokens[k].end),
                        None => Some(0),
                    };
                    let front = place.map_or(1, |k| {
                        let from = k.checked_sub(1).map_or(0, |b| tokens[b].end);
                        let mut own = step.comments(TokenIndex(k as u32), TriviaPosition::Leading);
                        newlines(from, own.next().map_or(tokens[k].start, |c| c.start))
                    });
                    let behind = |c: &Trivia| newlines(c.end, blank_to(c.end));
                    let (mut last, mut lines) = (None::<&Trivia>, false);
                    for &c in trail {
                        let from = blank_from(c.start);
                        if at == Some(from) {
                            s.push_str(span(from, c.start));
                        } else {
                            s.push(' ');
                        }
                        s.push_str(c.text(text));
                        (at, last) = (Some(c.end), Some(c));
                    }
                    let breaks = |last: Option<&Trivia>, lines: bool, own: usize| {
                        let b = last.map_or(0, behind).max(if lines { own } else { front });
                        if prev.is_none() && last.is_none() {
                            b
                        } else {
                            b.max(1)
                        }
                    };
                    for &c in lead {
                        let from = blank_from(c.start);
                        if at == Some(from) {
                            s.push_str(span(from, c.start));
                        } else {
                            s.push_str(&"\n".repeat(breaks(last, lines, newlines(from, c.start))));
                            s.push_str(indent(text, c.start));
                        }
                        s.push_str(c.text(text));
                        (at, last, lines) = (Some(c.end), Some(c), true);
                    }
                    let from = place.map(|k| blank_from(tokens[k].start));
                    match (place, from) {
                        (Some(k), Some(from)) if at == Some(from) => {
                            s.push_str(span(from, tokens[k].start));
                        }
                        _ => {
                            // The first line of an edit that starts a line
                            // takes the indentation of the statement there.
                            let line = match first_of[j] {
                                Some(k) if starts_line(text, tokens[k].start) => tokens[k].start,
                                _ => p.line_of,
                            };
                            // Behind a removed statement, the line breaks
                            // in front of the token count too.
                            let behind_removed =
                                place.is_some_and(|k| removed_ends.binary_search(&k).is_ok());
                            let own = if behind_removed { front } else { 0 };
                            s.push_str(&"\n".repeat(breaks(last, lines, own)));
                            s.push_str(indent_for(line, p));
                        }
                    }
                    if s.ends_with('\n') && p.text.starts_with('*') {
                        s.push(' ');
                    }
                    s
                }
            }
        };
        out.push_str(&gap);
        out.push_str(p.text);
        ends.push(out.len());
    }
    // The text after the last token. When another piece is written last (the
    // last statement is removed, or added statements follow it), the comments
    // that trail that piece come first, and those of the last token are
    // already written.
    let end = tokens[n - 1].end as usize;
    match pieces.last() {
        Some(p) if p.input == Some(n - 1) => out.push_str(&text[end..]),
        last => {
            if let Some(p) = last {
                let mut at = p.input.map(|k| tokens[k].end);
                for &c in &trailing[pieces.len() - 1] {
                    let from = blank_from(c.start);
                    if at == Some(from) {
                        out.push_str(span(from, c.start));
                    } else {
                        out.push(' ');
                    }
                    out.push_str(c.text(text));
                    at = Some(c.end);
                }
            }
            let own = step.comments(TokenIndex((n - 1) as u32), TriviaPosition::Trailing);
            let from = own.last().map_or(end, |c| c.end as usize);
            out.push_str(&text[from..]);
        }
    }
    out
}

/// The first kept token of the output statement that `items` start: the
/// first item that is not new, unless it is a period.
fn first_kept(items: &[Item]) -> Option<usize> {
    let first = items
        .iter()
        .find(|y| y.is_period() || !matches!(y, Item::New { .. }))?;
    match first {
        Item::Kept { token, .. } => Some(token.0 as usize),
        _ => None,
    }
}

/// Whether only blanks stand in front of `offset` on its line.
fn starts_line(text: &str, offset: u32) -> bool {
    let before = text[..offset as usize].trim_end_matches([' ', '\t']);
    before.is_empty() || before.ends_with('\n')
}

/// The blanks at the start of the line that holds `offset`.
fn indent(text: &str, offset: u32) -> &str {
    let start = text[..offset as usize].rfind('\n').map_or(0, |p| p + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}
