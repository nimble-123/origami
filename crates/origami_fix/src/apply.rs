//! Applies edits that passed `check::report` to the source text.
//!
//! Only the text between the tokens around an edit changes; everything
//! else is copied byte for byte, so the rewritten source keeps its lines
//! where no comment has to move. The result is lexed again and checked by
//! `check::compare`, which does not trust this code: an edit that cannot
//! be written (two end-of-line comments on one token) shows up there as a
//! difference.

use crate::{Change, Edit, Step};
use origami_syntax::{Trivia, TriviaKind, TriviaPosition};
use std::collections::BTreeMap;

pub(crate) fn apply(step: &Step, edits: &[Edit]) -> String {
    let text = step.text.as_str();
    let tokens = step.tokens();
    let n = tokens.len();
    let mut taken = vec![false; n];
    let mut unglued = vec![false; n];
    let mut replaced = BTreeMap::new();
    let mut moved_to = BTreeMap::new();
    for e in edits {
        let a = e.anchor.0 as usize;
        match &e.change {
            Change::Replace(t) => {
                replaced.insert(a, t.as_str());
            }
            Change::MoveAfter(t) => {
                taken[a] = true;
                moved_to.insert(t.0 as usize, a);
            }
            Change::Remove => {
                taken[a] = true;
                unglued[a + 1] = true;
            }
        }
    }
    let mut order = Vec::with_capacity(n);
    for (i, &gone) in taken.iter().enumerate() {
        if !gone {
            order.push(i);
        }
        if let Some(&m) = moved_to.get(&i) {
            order.push(m);
        }
    }

    // The comments of a removed or moved token go to the nearest tokens
    // that stay: leading ones to the next, trailing ones to the previous.
    // Source order puts them in front of the next token's own leading
    // comments and after the previous token's own trailing comment.
    let mut leading: Vec<Vec<&Trivia>> = vec![Vec::new(); n];
    let mut trailing: Vec<Vec<&Trivia>> = vec![Vec::new(); n];
    for c in step.stream.trivia.iter().filter(|t| t.is_comment()) {
        let a = c.anchor.0 as usize;
        if a >= n {
            continue; // end of file: copied with the text after the last token
        }
        match c.position {
            TriviaPosition::Leading => {
                if let Some(k) = (a..n).find(|&k| !taken[k]) {
                    leading[k].push(c);
                }
            }
            TriviaPosition::Trailing => {
                if let Some(k) = (0..=a).rev().find(|&k| !taken[k]) {
                    trailing[k].push(c);
                }
            }
        }
    }

    let span = |a: u32, b: u32| &text[a as usize..b as usize];
    let token_text = |i: usize| {
        replaced
            .get(&i)
            .copied()
            .unwrap_or_else(|| tokens[i].text(text))
    };
    // A token that starts a line is never written in column 1 if it starts
    // with `*`, which would make it a comment.
    let indent_for = |r: usize| {
        let i = indent(text, tokens[r].start);
        if i.is_empty() && token_text(r).starts_with('*') {
            " "
        } else {
            i
        }
    };
    let trivia = &step.stream.trivia;
    let gap = |l: Option<usize>, r: usize| -> String {
        match l {
            Some(l) if l + 1 == r && !taken[l] && !taken[r] => {
                return span(tokens[l].end, tokens[r].start).to_string();
            }
            None if r == 0 => return span(0, tokens[0].start).to_string(),
            _ => {}
        }
        let trail = l.map_or(&[][..], |l| trailing[l].as_slice());
        let lead = leading[r].as_slice();
        if trail.is_empty() && lead.is_empty() {
            if tokens[r].glued && !unglued[r] {
                return String::new();
            }
            // Keep the line breaks that stood between the token before `r`
            // in the input and `r`, so lines stay where they were. A token
            // moved behind that token's trailing comment took the first.
            let before = (0..r).rev().find(|&k| !taken[k]);
            let from = before.map_or(0, |k| tokens[k].end);
            let breaks = if taken[r] {
                0
            } else {
                trivia[trivia.partition_point(|t| t.start < from)..]
                    .iter()
                    .take_while(|t| t.end <= tokens[r].start)
                    .filter(|t| t.kind == TriviaKind::Newline)
                    .count()
            };
            let moved_behind_comment =
                l.is_some_and(|l| taken[l]) && before.is_some_and(|k| !trailing[k].is_empty());
            let breaks = breaks.saturating_sub(usize::from(moved_behind_comment));
            return if breaks == 0 {
                " ".to_string()
            } else {
                "\n".repeat(breaks) + indent_for(r)
            };
        }
        let mut s = String::new();
        for c in trail {
            s.push(' ');
            s.push_str(c.text(text));
        }
        for c in lead {
            if l.is_some() || !s.is_empty() {
                s.push('\n');
            }
            s.push_str(indent(text, c.start));
            s.push_str(c.text(text));
        }
        s.push('\n');
        s.push_str(indent_for(r));
        s
    };

    let mut out = String::with_capacity(text.len());
    let mut prev = None;
    for &i in &order {
        out.push_str(&gap(prev, i));
        out.push_str(token_text(i));
        prev = Some(i);
    }
    // The last token is a period or a verbatim region, which no edit names.
    out.push_str(&text[tokens[n - 1].end as usize..]);
    out
}

/// The blanks at the start of the line that holds `offset`.
fn indent(text: &str, offset: u32) -> &str {
    let start = text[..offset as usize].rfind('\n').map_or(0, |p| p + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}
