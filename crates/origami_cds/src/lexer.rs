//! Lossless lexer for the CDS family: the lexer of the shared crate
//! `abap-syntax`, converted to origami's token stream.
//!
//! Comments: `//` and `/* */` in all five languages; `--` only in DDLS, DDLX
//! and DCL. Identifiers are `[A-Za-z_][A-Za-z0-9_]*` with optional namespace
//! prefixes (`/DMO/I_Travel`). `$name` and `#NAME` are single tokens. `.` is a
//! separate token between path steps.
//!
//! `abap-syntax` never fails and reports problems next to the tokens; origami
//! refuses such a source with the first one as E001.

use crate::kinds::*;
use abap_syntax::LexErrorKind;
use abap_syntax::cds::{self, Dialect, TokenKind};
use origami_syntax::lexed::token_stream;
use origami_syntax::{Code, Diagnostic, Language, SourceText, TokenStream};

/// Whether `--` starts a line comment in this language.
pub fn dash_comments(lang: Language) -> bool {
    matches!(lang, Language::Ddls | Language::Ddlx | Language::Dcl)
}

pub fn lex(src: &SourceText, lang: Language) -> Result<TokenStream, Diagnostic> {
    let shared = abap_syntax::SourceText::from_normalized(src.text());
    let lexed = cds::lex(&shared, dialect(lang));
    if let Some(e) = lexed.errors.first() {
        let message = match e.kind {
            LexErrorKind::UnterminatedComment => "Unterminated block comment",
            _ => "Unterminated string",
        };
        let at = e.span.start;
        return Err(Diagnostic::new(Code::E001, message, at..at + 1));
    }
    Ok(token_stream(&lexed, kind))
}

fn dialect(lang: Language) -> Dialect {
    match lang {
        Language::Ddls => Dialect::Ddls,
        Language::Ddlx => Dialect::Ddlx,
        Language::Dcl => Dialect::Dcl,
        Language::Srvd => Dialect::Srvd,
        // ABAP never reaches the CDS lexer; BDEF has no `--` comments either.
        Language::Bdef | Language::Abap => Dialect::Bdef,
    }
}

fn kind(k: TokenKind) -> u16 {
    match k {
        TokenKind::Ident => IDENT,
        TokenKind::DollarIdent => DOLLAR_IDENT,
        TokenKind::EnumValue => ENUM_VALUE,
        TokenKind::String => STRING,
        TokenKind::Number => NUMBER,
        TokenKind::At => AT,
        TokenKind::AtLt => AT_LT,
        TokenKind::LBrace => LBRACE,
        TokenKind::RBrace => RBRACE,
        TokenKind::LParen => LPAREN,
        TokenKind::RParen => RPAREN,
        TokenKind::LBracket => LBRACKET,
        TokenKind::RBracket => RBRACKET,
        TokenKind::Semicolon => SEMICOLON,
        TokenKind::Comma => COMMA,
        TokenKind::Dot => DOT,
        TokenKind::Colon => COLON,
        TokenKind::Punct => PUNCT,
        // Trivia never reaches `kind` (see `token_stream`).
        TokenKind::Whitespace
        | TokenKind::Newline
        | TokenKind::LineComment
        | TokenKind::BlockComment => PUNCT,
    }
}
