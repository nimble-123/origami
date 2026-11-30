//! Applies edits that passed `check::report` to the source text.
//!
//! Only the text between tokens around an edit changes; everything else is
//! copied byte for byte, so the rewritten source keeps its lines where no
//! comment has to move. The result is lexed again and checked by
//! `check::compare`, which does not trust this code: an edit that cannot
//! be written (two end-of-line comments on one token, a glued token after a
//! comment, a new text that is not one token) shows up there as a
//! difference.

use crate::{Edit, Item, Step};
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
    let input = |k: usize, glued: bool| Piece {
        input: Some(k),
        text: tokens[k].text(text),
        glued,
        line_of: tokens[k].start,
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
        first_of.resize(pieces.len(), None);
        first_of.push(Some(i));
        for x in &e.with {
            match x {
                Item::Kept { token, glued } => {
                    let k = token.0 as usize;
                    piece_of[k] = Some(pieces.len());
                    pieces.push(input(k, *glued));
                }
                Item::New { text: t, glued } => pieces.push(Piece {
                    input: None,
                    text: t,
                    glued: *glued,
                    line_of: tokens[i].start,
                }),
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
                if lead && a == r.start && len > 0 {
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
                        let in_order = p.input.and_then(|r| {
                            let before = (0..r).rev().find(|&k| piece_of[k].is_some());
                            let (from, q) = match before {
                                Some(k) => (tokens[k].end, piece_of[k]?),
                                None => (0, 0),
                            };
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
                            _ => (0, p.line_of),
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
                            s.push_str(&"\n".repeat(breaks(last, lines, 0)));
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
    // The last token is a period or a verbatim region, which no edit names.
    out.push_str(&text[tokens[n - 1].end as usize..]);
    out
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
