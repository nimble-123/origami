//! Periods and commas behind a comment, for `fix` (docs/REWRITES.md, "The
//! source the rules see").
//!
//! `format` puts a period or comma that stands behind comments in front of
//! them (ABAP-SPACE-001). The rules of `fix` run before `format`, so they
//! would meet such a comment on one token in the first run and on another
//! in the second, and decide differently (F.8). This pass makes the same
//! moves in the source before the rules see it. Which moves `format` makes
//! depends on the statement (its grammar, the self-check), so they are read
//! off its output instead of decided here. A blank stays in front of the
//! moved token: an edit may put a comment in front of a period only when it
//! is not glued, and gluing it is left to `format`.

use crate::{LanguageHint, Options, check, format_inner};
use origami_abap::kinds::{COMMA, PERIOD};
use origami_syntax::{Diagnostic, Language, SourceText, TriviaPosition};

/// A source with the moves made, and where its bytes come from.
pub(crate) struct Settled {
    pub text: String,
    /// For each byte of `text`, its offset in the source.
    origin: Vec<u32>,
}

impl Settled {
    /// `d`, a diagnostic for `text`, with its range in the source.
    pub fn in_source(&self, d: &Diagnostic) -> Diagnostic {
        let at = |i: u32| self.origin.get(i as usize).copied();
        let mut d = d.clone();
        if d.start < d.end
            && let (Some(start), Some(last)) = (at(d.start), at(d.end - 1))
        {
            (d.start, d.end) = (start, last + 1);
        }
        d
    }
}

/// The ABAP source `src`, which is `input` decoded, with the periods and
/// commas that `format` with `opts` puts in front of comments there; `None`
/// when there are none, or when `format` reports an error.
pub(crate) fn settle(input: &[u8], src: &SourceText, opts: &Options) -> Option<Settled> {
    let text = src.text();
    // Behind a comment, a period or comma is the first token of its line.
    if !text
        .lines()
        .any(|l| l.trim_start_matches([' ', '\t']).starts_with(['.', ',']))
    {
        return None;
    }
    let hint = LanguageHint::Explicit(Language::Abap);
    let formatted = format_inner(input, &hint, opts, &[], false).result.output?;
    let formatted = SourceText::decode(&formatted).ok()?;
    let after = check::relex(Language::Abap, formatted.text()).ok()?.tokens;
    let before = check::relex(Language::Abap, text).ok()?;
    let tokens = &before.tokens;
    if after.len() != tokens.len() {
        return None;
    }

    let mut out = Settled {
        text: String::with_capacity(text.len()),
        origin: Vec::with_capacity(text.len()),
    };
    let mut done = 0;
    let copy = |out: &mut Settled, from: usize, to: usize| {
        out.text.push_str(&text[from..to]);
        out.origin.extend(from as u32..to as u32);
    };
    let mut comments = before.trivia.iter().filter(|t| t.is_comment()).peekable();
    for k in 1..tokens.len() {
        // The last comment between token k - 1 and token k.
        let mut last = None;
        while let Some(c) = comments.next_if(|c| {
            let a = c.anchor.0 as usize;
            a < k || (a == k && c.position == TriviaPosition::Leading)
        }) {
            // not a comment in front of the first token of the file
            if c.start >= tokens[k - 1].end {
                last = Some(c.end as usize);
            }
        }
        let Some(last) = last else { continue };
        let t = &tokens[k];
        if !matches!(t.kind, PERIOD | COMMA) || t.glued || !after[k].glued {
            continue;
        }
        let prev = tokens[k - 1].end as usize;
        copy(&mut out, done, prev);
        out.text.push(' ');
        out.origin.push(t.start);
        copy(&mut out, t.start as usize, t.end as usize);
        // The comments with their line break. The rest of the line the token
        // stood on follows, or the next line when nothing else is on it.
        let line = last + text[last..].find('\n').map_or(0, |n| n + 1);
        copy(&mut out, prev, line);
        let end = t.end as usize;
        let rest = text[end..].trim_start_matches([' ', '\t']);
        done = match rest.strip_prefix('\n') {
            Some(next) => text.len() - next.len(),
            None => end,
        };
    }
    if done == 0 {
        return None;
    }
    copy(&mut out, done, text.len());
    Some(out)
}
