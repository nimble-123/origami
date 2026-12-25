//! Builds origami's [`TokenStream`] from the output of the lexers in the
//! shared crate `abap-syntax` (also used by the linter kirigami).
//!
//! `abap-syntax` returns one lossless list in which whitespace, line breaks
//! and comments are tokens too. origami keeps them apart: tokens go to
//! [`TokenStream::tokens`] with `glued` set, everything else to
//! [`TokenStream::trivia`], anchored by [`attach`]. The language crates map
//! the token kinds and turn lexer errors into diagnostics.

use crate::token::{Token, TokenStream};
use crate::trivia::{CommentSyntax, Placement, Trivia, TriviaKind, attach};
use abap_syntax::token::{self as shared, Lexed, TokenKind};

/// Converts the tokens of `lexed`; `kind` maps a token kind that is not
/// trivia to origami's `u16` kind of that language.
pub fn token_stream<K: TokenKind>(lexed: &Lexed<K>, kind: impl Fn(K) -> u16) -> TokenStream {
    let mut tokens = Vec::with_capacity(lexed.tokens.len());
    let mut trivia = Vec::new();
    // A token was seen on the current line (for the placement of comments).
    let mut token_on_line = false;
    for (i, t) in lexed.tokens.iter().enumerate() {
        let span = t.span.start as usize..t.span.end as usize;
        if t.kind.is_newline() {
            trivia.push(Trivia::new(TriviaKind::Newline, span));
            token_on_line = false;
        } else if let Some(syntax) = t.kind.comment() {
            let placement = if token_on_line {
                Placement::EndOfLine
            } else {
                Placement::OwnLine
            };
            let syntax = comment_syntax(syntax);
            trivia.push(Trivia::new(TriviaKind::Comment { syntax, placement }, span));
        } else if t.kind.is_trivia() {
            trivia.push(Trivia::new(TriviaKind::Whitespace, span));
        } else {
            tokens.push(Token {
                kind: kind(t.kind),
                start: t.span.start,
                end: t.span.end,
                glued: !tokens.is_empty() && lexed.is_glued(i),
                keyword: false,
                ident: false,
                may_glue: false,
            });
            token_on_line = true;
        }
    }
    attach(&tokens, &mut trivia);
    TokenStream { tokens, trivia }
}

fn comment_syntax(syntax: shared::CommentSyntax) -> CommentSyntax {
    match syntax {
        shared::CommentSyntax::AbapStar => CommentSyntax::AbapStar,
        shared::CommentSyntax::AbapQuote => CommentSyntax::AbapQuote,
        shared::CommentSyntax::AbapDoc => CommentSyntax::AbapDoc,
        shared::CommentSyntax::AbapPseudo => CommentSyntax::AbapPseudo,
        shared::CommentSyntax::CdsLine => CommentSyntax::CdsLine,
        shared::CommentSyntax::CdsBlock => CommentSyntax::CdsBlock,
    }
}
