# ADR 0002: The lexers come from `abap-syntax`

Status: accepted, 2026-12-25.

## Context

origami and the linter [kirigami](https://github.com/nimble-123/kirigami) read
the same languages, ABAP and the CDS family. kirigami's crate
[`abap-syntax`](https://crates.io/crates/abap-syntax) started from origami's
lexers and has been kept separately since. Both produced the same tokens and
comments on the public corpus (2,295 files, 521,000 lines), so every lexer fix
had to land twice. kirigami's
[ADR-0001](https://github.com/nimble-123/kirigami/blob/main/docs/adr/0001-gemeinsame-syntax-basis-mit-origami.md)
makes `abap-syntax` the shared syntax foundation of both tools, published on
crates.io with a version line of its own.

## Decision

- `origami_abap::lex` and `origami_cds::lex` call `abap_syntax::abap::lex` and
  `abap_syntax::cds::lex`. origami no longer has lexer code of its own.
- origami keeps its token model: `Token` with `glued` and the parser flags,
  the separate trivia list with anchors, and its diagnostic codes.
  `origami_syntax::lexed::token_stream` converts the lossless token list of
  `abap-syntax` into a `TokenStream`; the language crates map the token kinds.
- `abap-syntax` never fails. origami still refuses a source with the first
  problem the lexer reports: E001 for an unterminated literal, string template
  or block comment, E004 for an AMDP method, `EXEC SQL` block or macro
  definition without its closer. The position is the start of the construct
  (the `|` of the template, the first word of the opening statement).
- The dependency is a caret requirement on a minor version of `abap-syntax`.
  A lexer change in `abap-syntax` reaches origami through a dependency update,
  checked like any other change by the self-check, the corpus run and the
  abaplint lexer oracle.

## Consequences

- A lexer fix lands once, in the kirigami repository, and needs a release of
  `abap-syntax` before origami can use it.
- `abap-syntax` treats different token boundaries for the same input as a
  breaking change, because the self-check (INVARIANTS 1.1) compares tokens.
- `origami_abap::verbatim` is gone; the opaque regions are found by
  `abap-syntax`.
