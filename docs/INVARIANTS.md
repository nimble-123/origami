# origami invariants

These invariants describe the formatter. They hold unchanged for every
`origami` format run. `origami fix` runs its rewrite rules first, under the
invariants of [REWRITES.md](REWRITES.md) (F.1 to F.10), and then the formatter
under the invariants below, with the rewritten tokens in the place of the
input.

The formatter changes layout only. This document defines exactly what "layout only"
means and how it is enforced. Every rule names the test that covers it.

## 1. Equality checked on every run (self-check)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/pipeline-dark.svg">
  <img alt="Your file is lexed, parsed and laid out, and printed. The self-check compares the tokens with the input: same tokens, the file is written; different, the unit is kept as written and printed again; still different, the file stays unchanged with X001." src="assets/pipeline.svg" width="860">
</picture>

After formatting, origami lexes its own output again with the same lexer and
compares it with the input (`origami_syntax::compare::equivalent`). The two are
equal when all of these hold:

| # | Rule | Test |
|---|---|---|
| 1.1 | Same number of tokens, same kinds, same texts. Only tokens a parser marked as keywords or (ABAP) identifiers may differ in letter case. | `crates/origami_syntax/tests/compare.rs` |
| 1.2 | Same `glued` flag on every token: two tokens that touch in the input touch in the output, and two tokens separated by whitespace stay separated. One exception (ABAP-SPACE-001): an ABAP statement's closing period and a comma outside brackets, which the ABAP crate marks `may_glue`, may become glued to the token before them. | `compare.rs`, `crates/origami_abap/tests/lexer.rs::glued_flags` |
| 1.3 | Same comments: same text, same syntax (`*`, `"`, `"!`, `"#EC`, `//`/`--`, `/* */`), same placement (own line / end of line), attached to the same token in the same position. Three exceptions (section 3): the end-of-line comment of the token in front of a period or comma that 1.2 glues trails that period or comma, on the same line (ABAP-SPACE-001; comment lines never move), ABAP Doc tag lines may change two runs of blanks (ABAP-DOC-001), and a `"` comment may get one space after the `"` (ABAP-COMMENT-003). | `compare.rs`, `crates/origami_syntax/tests/trivia.rs` |
| 1.4 | Verbatim regions (AMDP, `EXEC SQL`, macro bodies) are single opaque tokens, so rule 1.1 compares them byte for byte. | `lexer.rs::verbatim_regions` |
| 1.5 | No ABAP output line exceeds 255 characters unless the same input line already did. | `crates/origami_core/tests/line_limit.rs` |

## 2. What happens on a violation

Before the check, the printer keeps own-line `"` comment lines within 255
characters itself: one that formatting would lengthen past 255, and whose
text alone fits, keeps its text and is indented only as far as it fits
(ABAP-COMMENT-003, W002 for the line). Its unit is formatted as usual. The
check below still verifies the output; it covers every other line.

1. The core finds the units (ABAP: one statement or chain; CDS family: see
   below) that contain the mismatching tokens or the new overlong lines (a
   line of comments only belongs to the unit of the token its comments are
   attached to).
2. It prints them again as written (quarantine), reports W001 (mismatch) or
   W002 (length), and checks again. A unit still over 255 characters is
   printed byte for byte. If a new line over 255 characters remains even
   then (the joins between units can lengthen a line), or if no unit owns
   it (a file of comments only), the whole file is left as written. A unit
   left as written keeps the indentation of its lines relative to each
   other, and a unit printed byte for byte that
   starts a line keeps its indentation too, so a second run sees the same
   unit and makes the same choice (idempotency).
3. If the check still fails, the result is X001: no output is written, exit 70.
   A mismatch in a file without units (comments only) has no unit to
   quarantine, so it ends here too.

Tests: `crates/origami_core/tests/safety.rs` (run with
`--features fault-injection`).

CDS-family units at M0 are the token runs between `;`, `,`, `{` and `}`. M2
refines them to annotations, list elements, statements and headers.

## 3. Comment placement and anchors

| Comment | Placement | Anchor |
|---|---|---|
| any comment with a token before it on the same line | end of line | trails the preceding token |
| any other comment | own line | leads the next token |
| own-line comment with no token after it | own line | virtual end-of-file anchor |

Printing rules (from M1): `*` comments stay in column 1 unchanged; other own-line
comments are printed at the indent of the token they lead, or less where an
ABAP line would pass 255 characters (section 2); only the first line
of a multi-line `/* */` comment is re-indented; an end-of-line comment forces a
line break after it.

The only exceptions to rule 1.3, each checked by `equivalent` and tested in
`crates/origami_syntax/tests/compare.rs`:

* **ABAP-SPACE-001.** When a period or comma marked `may_glue` is glued in the
  output, an end-of-line comment of the token before it now trails the
  period or comma, by exactly one token; it stays an end-of-line comment on
  the same line. Comment lines never move: a comment line that leads a
  period or comma leads it in the output too (the formatter does not glue a
  period or comma behind comment lines, issue #267). Any other move is a
  mismatch, and so is a move without the glue.
* **ABAP-DOC-001.** In an ABAP Doc comment (`"!`) of the form
  `"! @parameter name | text` (also `@raising` and `@exception`, in any letter
  case), only the blanks after the tag (at least one) and between the name
  and `|` (possibly none) may change. The text up to the end of the tag, the
  name, and everything from `|` on are compared byte for byte.
* **ABAP-COMMENT-003.** A `"` comment whose input text continues with a letter
  or digit directly after the `"` may have exactly one space inserted there;
  the rest is compared byte for byte.

Every other comment change is a mismatch.

## 4. Re-indentation of unknown and quarantined statements (from M1)

* shift = target indent − original indent of the statement's first line;
* the shift applies to every line except `*` comment lines, lines inside a
  block comment, and lines inside a multi-line literal or template;
* after the shift, a continuation line that is not a comment is indented by at
  least one indent step, so it can never start in column 1 (where a `*` would
  turn code into a comment);
* a tab in leading indentation counts as one indent step; shifted lines are
  written with spaces;
* verbatim regions are never shifted;
* a gap that contains a multi-line `/* */` comment is written unchanged;
* a token that starts with `*` is never printed in column 1, and the other
  lines of its unit are shifted by the same amount;
* a statement glued to the previous one without a separator (only possible
  in invalid code, such as `x.y` split at the period) keeps its bytes.

## 5. Structural errors

Only these, and the size limits of section 7, leave a file untouched.
Everything else is formatted, generically if the grammar does not know a
statement.

| Code | Trigger | Test |
|---|---|---|
| E001 | unterminated literal, string template or block comment | `lexer.rs::e001_cases` (ABAP and CDS) |
| E002 | unbalanced bracket | `lexer.rs::structure_errors`, CDS `e002_cases` |
| E003 | ABAP statement without terminating period (the CDS family has no E003) | `lexer.rs::structure_errors` |
| E004 | ABAP block-pair mismatch, or a verbatim region without its closer | `lexer.rs::structure_errors`, `missing_amdp_closer_is_e004` |
| E005 | input is not valid UTF-8 | `crates/origami_syntax/tests/source.rs` |

The block-pair table and the `SELECT`/`WITH` loop rule are in
`crates/origami_abap/src/block_pairs.rs`. An E004 on valid code is a bug there.

## 6. Encoding

Input must be UTF-8. A BOM, the line-break style of the first line break, and
the final-newline state are recorded and restored. Internally every line
break becomes LF; a line break is an LF together with all CRs directly before
it (so `\r\r\n` is one line break). The printer never writes a CR directly
before a line break. Both rules keep the line-break style stable from one run
to the next. Positions and offsets refer to that normalized text. Test:
`crates/origami_syntax/tests/source.rs`.

## 7. Resource limits (W004)

Every input is formatted in time and memory roughly linear in its size.
Three limits leave pathological input as written, so the output is still
token-equivalent and stable from one run to the next:

| Limit | Effect | Test |
|---|---|---|
| A unit nested deeper than 100 levels of blocks, brackets and CDS `case` expressions combined (`origami_syntax::MAX_NESTING`) | the unit is printed byte for byte; its indent is capped at 100 levels | `crates/origami_core/tests/limits.rs` |
| An input larger than 8 MiB (`origami_core::MAX_INPUT_LEN`) | the file is not formatted (status `unchanged`) | `limits.rs` |
| An output larger than 16 times the input plus 1 MiB (`origami_syntax::max_output_len`) | the printer stops, and the file stays as written | `limits.rs` |

W004 is reported once per file. The nesting limit also keeps the recursive
parsers from overflowing the stack.
