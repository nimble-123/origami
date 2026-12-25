//! Lossless ABAP lexer: the lexer of the shared crate `abap-syntax`, converted
//! to origami's token stream.
//!
//! Every byte of the input ends up in exactly one token or one trivia piece.
//! ABAP requires whitespace around arithmetic and comparison operators, so the
//! lexer splits only at whitespace, at the characters `. , : ( ) [ ] { } ' ` | "`,
//! at the selectors `->`, `=>` and `~` when they stand between two non-blank
//! characters, and after a leading `@`. Everything else is one word, including
//! `/NS/NAME`, `%cid`, `<fs>`, `!name`, `ls_struc-comp` and `#`. The bodies of
//! AMDP methods, `EXEC SQL` blocks and macro definitions are one opaque token
//! each.
//!
//! The component selector `-` is not split: `ls_struc-comp` is one word, and
//! the statement parsers split it. Keywords such as `END-OF-DEFINITION`
//! therefore stay one word as well.
//!
//! `abap-syntax` never fails and reports problems next to the tokens; origami
//! refuses such a source with the first problem: E001 for an unterminated
//! literal or string template, E004 for an opener without its closing
//! statement.

use crate::kinds::*;
use abap_syntax::abap::{self, TokenKind};
use abap_syntax::{LexError, LexErrorKind};
use origami_syntax::lexed::token_stream;
use origami_syntax::{Code, Diagnostic, SourceText, TokenStream};

pub fn lex(src: &SourceText) -> Result<TokenStream, Diagnostic> {
    let shared = abap_syntax::SourceText::from_normalized(src.text());
    let lexed = abap::lex(&shared);
    if let Some(e) = lexed.errors.first() {
        return Err(diagnostic(e));
    }
    Ok(token_stream(&lexed, kind))
}

fn diagnostic(e: &LexError) -> Diagnostic {
    let at = e.span.start;
    let (code, message) = match e.kind {
        LexErrorKind::UnterminatedLiteral => (Code::E001, "Unterminated literal".to_string()),
        LexErrorKind::UnterminatedTemplate => {
            (Code::E001, "Unterminated string template".to_string())
        }
        LexErrorKind::UnterminatedComment => (Code::E001, "Unterminated comment".to_string()),
        LexErrorKind::MissingBlockEnd { closer } => {
            (Code::E004, format!("Missing {closer} for this block"))
        }
    };
    Diagnostic::new(code, message, at..at + 1)
}

fn kind(k: TokenKind) -> u16 {
    match k {
        TokenKind::Word => WORD,
        TokenKind::CharLiteral => CHAR_LITERAL,
        TokenKind::StringLiteral => STRING_LITERAL,
        TokenKind::TemplateFull => TEMPLATE_FULL,
        TokenKind::TemplateHead => TEMPLATE_HEAD,
        TokenKind::TemplateMiddle => TEMPLATE_MIDDLE,
        TokenKind::TemplateTail => TEMPLATE_TAIL,
        TokenKind::Period => PERIOD,
        TokenKind::Comma => COMMA,
        TokenKind::Colon => COLON,
        TokenKind::LParen => LPAREN,
        TokenKind::RParen => RPAREN,
        TokenKind::LBracket => LBRACKET,
        TokenKind::RBracket => RBRACKET,
        TokenKind::LBrace => LBRACE,
        TokenKind::RBrace => RBRACE,
        TokenKind::At => AT,
        TokenKind::Selector => SELECTOR,
        TokenKind::Pragma => PRAGMA,
        TokenKind::Opaque => OPAQUE,
        // Trivia never reaches `kind` (see `token_stream`).
        TokenKind::Whitespace
        | TokenKind::Newline
        | TokenKind::StarComment
        | TokenKind::QuoteComment
        | TokenKind::DocComment
        | TokenKind::PseudoComment => WORD,
    }
}
