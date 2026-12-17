//! ABAP-SPACE-001: no space before a statement's period or a comma outside
//! brackets.
//!
//! The layout cannot remove a gap the input has (the builder keeps every
//! gap), so this pass prepares the token stream that the layout and the
//! printer see: each period or comma it glues is marked `glued`, and an
//! end-of-line comment of the previous token is anchored behind it. A period
//! or comma behind comment lines is not glued: it stays behind them. The
//! input stream only gets `may_glue`, for the self-check.

use crate::kinds::*;
use crate::structure::Statement;
use origami_syntax::{TokenIndex, TokenStream, TriviaPosition};

/// A period or comma that can be glued to the previous token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glue {
    /// Index of the period or comma.
    pub at: usize,
    /// Index of its statement.
    pub statement: usize,
    /// The previous token has an end-of-line comment, which moves behind it.
    pub moves: bool,
}

/// The periods and commas of `statements` that ABAP-SPACE-001 glues.
pub fn candidates(text: &str, stream: &TokenStream, statements: &[Statement]) -> Vec<Glue> {
    let toks = &stream.tokens;
    let mut leading = vec![false; toks.len() + 1];
    let mut trailing = vec![false; toks.len() + 1];
    for t in stream.trivia.iter().filter(|t| t.is_comment()) {
        match t.position {
            TriviaPosition::Leading => leading[t.anchor.0 as usize] = true,
            TriviaPosition::Trailing => trailing[t.anchor.0 as usize] = true,
        }
    }
    let mut out = Vec::new();
    for (id, st) in statements.iter().enumerate() {
        let r = st.tokens.clone();
        // The period of a FUNCTION statement stays behind the comment lines
        // in front of it (the generated signature comment, as ABAP Cleaner).
        let function = toks[r.start].kind == WORD
            && toks[r.start].text(text).eq_ignore_ascii_case("FUNCTION")
            && toks
                .get(r.start + 1)
                .is_some_and(|t| t.kind == WORD && t.text(text) != "=");
        let mut depth = 0i32;
        for k in r.clone() {
            let kind = toks[k].kind;
            match kind {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => depth += 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => depth -= 1,
                _ => {}
            }
            let comma = kind == COMMA && depth == 0;
            let period = kind == PERIOD && k + 1 == r.end;
            if !(comma || period) || k == r.start || toks[k].glued {
                continue;
            }
            let prev = &toks[k - 1];
            // `WRITE / .` keeps its space, as in ABAP Cleaner; an opaque body
            // is never touched.
            if prev.kind == OPAQUE || prev.text(text) == "/" {
                continue;
            }
            // A period or comma behind comment lines stays behind them:
            // moved in front of them, the comment lines would follow the
            // statement and read as part of the next one (issue #267). Only
            // an end-of-line comment of the previous token moves, and it
            // stays on its line, behind the glued period or comma.
            if leading[k] {
                continue;
            }
            let moves = trailing[k - 1];
            // A period or comma with its own end-of-line comment cannot move
            // in front of other comments: it would end up with two.
            if moves && (trailing[k] || (period && function)) {
                continue;
            }
            out.push(Glue {
                at: k,
                statement: id,
                moves,
            });
        }
    }
    out
}

/// Marks each glued token and anchors the end-of-line comment of the token
/// in front of it behind it. Comment lines never stand in front of a glued
/// token ([`candidates`] leaves such a period or comma alone).
pub fn apply(stream: &mut TokenStream, glue: &[Glue]) {
    let n = stream.tokens.len();
    let mut moved = vec![false; n + 1];
    for g in glue {
        stream.tokens[g.at].glued = true;
        moved[g.at] |= g.moves;
    }
    for t in stream.trivia.iter_mut() {
        let a = t.anchor.0 as usize;
        if t.position == TriviaPosition::Trailing && a < n && moved[a + 1] {
            t.anchor = TokenIndex(a as u32 + 1);
        }
    }
}
