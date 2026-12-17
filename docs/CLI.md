# origami command-line contract

This contract is frozen from v1.0. Until then (0.x), flags, exit codes and
diagnostic codes can change in a release, and the changelog lists each
change. Pin the version with `required_version` to rely on it. Formatted
output follows the same rule: [STYLE.md](STYLE.md), "Stability".

## Usage

```text
origami [OPTIONS] [PATHS...]

  PATHS                 files or directories; directories are walked, honoring
                        .gitignore and .origamiignore; default: current directory
  --stdin               read one source from stdin, write the result to stdout
  --stdin-filepath P    name used for language detection and config lookup;
                        implies --stdin
  --language L          abap | ddls | ddlx | dcl | bdef | srvd |
                        cds (CDS family, detected from content)
  --write               rewrite files in place (default for PATHS)
  --check               write nothing; exit 1 if any file would change
  --diff                with --check: print a unified diff to stdout
  --review              show the changes with notes on introduced line breaks
                        (stdout); writes nothing, implies --check; not with
                        --diff or --write
  --strict              exit 5 if any warning was emitted
  --lines START:END     format only changes that touch these lines (1-based,
                        inclusive, repeatable); stdin mode or one file
  --changed [REF]       format only lines changed against a git revision
                        (default HEAD) and untracked files in full
  --preview             apply style rules that are still in preview
  --diagnostics F       human | agent | json | sarif; always on stderr.
                        Default: agent if CLAUDECODE is set, else human;
                        env ORIGAMI_DIAGNOSTICS sets it too
  --max-diagnostics N   cap diagnostics per run (default 200)
  --config FILE         use only this config file, no discovery
  --no-config           ignore all config files
  --line-width N        40..=255
  --indent-width N      1..=8
  --keyword-case C      upper | lower (ABAP keywords only)
  --style S             aligned (default) | compact | cleaner (STYLE.md, "Styles")
  -j, --jobs N          worker threads for directory mode (default: CPU count)
  --mcp                 run as an MCP server on stdin/stdout
  --version [--json] [--config FILE]

origami fix [OPTIONS] [PATHS...]
                        rewrite code with the rules enabled in [fix] of
                        origami.toml, then format; experimental, see
                        "origami fix" below
```

This document describes `origami`, the formatter, which changes layout only.
`origami fix` is a second command that also rewrites code; it is described in
its own section and is off unless you run it.

## Partial formatting

`--lines` and `--changed` format the whole source internally, then keep only
the changes that touch the requested lines (a statement that starts or ends
in the range is reformatted completely). The result passes the same
self-check as a full run; if the selected changes cannot stand on their own,
the file stays as written and W001 is reported. `--changed` runs
`git diff -U0 --relative REF` and `git ls-files --others --exclude-standard`
in the current directory; outside a git repository, or with a REF that is not
a commit, it is a usage error. `--changed` skips the files a directory walk
skips (`.gitignore`, `.origamiignore`, hidden files); a file named on the
command line is always taken.
`--changed` takes the next argument as the revision unless it starts with
`-`: `origami --changed main src/` compares against `main`, and
`origami --changed src/` would read `src/` as a revision. To pass paths,
write `--changed=REF path…` or put the paths first (`origami src/
--changed`).

## Diagnostics formats

* **human**: one block per file that changed or has findings (`✎` changed,
  `✗` error with a code frame, `!` warnings; at most three W003 lines per
  file), a summary line and the next step. Colors only when stderr is a
  terminal; `NO_COLOR` turns them off, `CLICOLOR_FORCE=1` on. The layout is
  for people and may change between releases. In the human and agent
  formats, control characters in file names are shown escaped (`\x1b`).
* **agent**: for AI agents. First line `origami: N files, …`; then one line
  per finding, prefixed `ERROR` / `WARN` with `path:line:column`, code,
  message and a fix hint, and `CHANGE` / `FORMATTED` per changed file; W003
  only as one `NOTE` count; last line `NEXT: …` says what to do. Paths in
  the suggested command are shell-quoted when needed. Stable within a major
  version.
* **json**: the schema in `schemas/diagnostics.v1.json` (frozen).
* **sarif**: SARIF 2.1.0. `artifactLocation.uri` is the path as a
  percent-encoded URI reference with forward slashes; a diagnostic that
  belongs to no file (`<args>`, `<stdin>`, `<internal>`) has no location.

## MCP server

`origami --mcp` runs a Model Context Protocol server on stdin/stdout
(JSON-RPC 2.0, one message per line; protocol versions 2025-06-18,
2025-03-26, 2024-11-05). Tools:

| Tool | Arguments | Result |
|---|---|---|
| `format` | `source`, optional `filename`, `language`, `lines` (`[[start, end]]`) | formatted text; `structuredContent`: `source`, `changed`, `status`, `diagnostics`. A structural error returns `isError: true` and the diagnostics. |
| `format_files` | optional `paths`, `write` (default false), `changed` (git revision) | summary and unified diffs; `structuredContent.files`: per file `path`, `status`, `changed`, `diagnostics`, `diff` (or `diff_omitted: true`); `truncated` and `omitted` when the result was shortened |
| `fix` (experimental) | `source`, optional `filename`, `language`, `rules` (rule IDs), `abap_release` | as `format`, plus the summary as a second text item; `structuredContent` adds `rules` (the IDs in effect), `rewrites` (`[{rule, line}]`, `line` in the result) and `summary` |
| `fix_files` (experimental) | optional `paths`, `write` (default false), `rules` (rule IDs), `abap_release` | as `format_files`, plus the summary after the first line of the text; `structuredContent` adds `rules`, `rewrites` (the number of rewrites in all files) and `summary`, and each entry of `files` has `rewrites` (`[{rule, line}]`) |

Configuration discovery, the self-check and the diagnostic codes are the same
as on the command line. Nothing is written unless `format_files` or
`fix_files` gets `"write": true`.

`fix` and `fix_files` are the tools of [`origami fix`](#origami-fix): they
rewrite code with the rules of [REWRITES.md](REWRITES.md) and then format,
`format` and `format_files` never rewrite. The rules come from the `[fix]`
section of the `origami.toml` found for the file; the `rules` argument
replaces that list for the call, and `"rules": []` enables none. Without any
rule, the tools only format, and the summary says that no rule was enabled
(`"No rule was enabled: the source was only formatted. …"`); otherwise it
reads like `"3 rewrites: ABAP-FIX-001 ×1, ABAP-FIX-002 ×1, ABAP-FIX-003 ×1"`,
with `"; N statement(s) kept as written (W005)"` appended when a rewrite
failed its check. The findings of warning rules (W006, W007) are among the
`diagnostics` of the file; they are no rewrite, and the summary does not
count them. The `abap_release` argument (`"7.54"` or `"754"`)
replaces `fix.abap_release` for the call in the same way; a listed rule
that does not run at the release adds `"; W102: …"` with the message of
W102 to the summary, once per call. An unknown rule ID in `rules` and an
invalid `abap_release` are the JSON-RPC error -32602
(a configuration error in `origami.toml` is a tool error). `lines` (for
`fix`) and `changed` (for `fix_files`) are not supported and give -32602, as
`--lines` and `--changed` are rejected by `origami fix`. The `fix` tool
declares itself read-only (it returns text, nothing is written); `fix_files`
declares itself destructive, like `format_files`. A file of the CDS family
is rewritten by the CDS rules in the list (DDLS and DDLX: `CDS-FIX-001`), and
only formatted otherwise.

Limits:

* A message may be at most 16 MiB long (one line); a longer one gets the
  JSON-RPC error -32600 and the server reads on.
* `lines` must be pairs `[start, end]` with 1 <= start <= end <= 2^32 - 1;
  anything else is the JSON-RPC error -32602 (invalid params).
* An argument of the wrong type (`"paths": "a.abap"`, `"write": "true"`,
  `"changed": 5`) is the same error; nothing is read or written.
* Tool calls run one at a time, each with a deadline of 30 s
  (`ORIGAMI_MCP_TIMEOUT` sets it in seconds). A call that misses it gets the
  JSON-RPC error -32001 and is cancelled; with `"write": true`, files
  already rewritten stay rewritten. Other requests (`ping`, `tools/list`)
  are answered while a call runs. `notifications/cancelled` cancels a call;
  it then gets no reply.
* A cancelled call may take a moment to stop. A call that writes waits for
  it, and so does any call after one that wrote; if it has not stopped within
  one deadline, the waiting call gets the JSON-RPC error -32002 and is not
  started. At most 16 calls wait; further ones get -32002 at once.
* A `format_files` result carries about 100 KB of file entries and diffs.
  Beyond that, the remaining changed files are listed with
  `diff_omitted: true`, then not at all (`omitted` counts them);
  `truncated` is true and the text says to call again with fewer `paths`.
  The counts (`changed`, `errors`) always cover every file.

`format_files` works only below the server's working directory. A path that
resolves outside it (absolute, through `..`, or through a symbolic link) makes
the whole call fail with `isError: true` and `structuredContent.outside`
listing those paths; nothing is read or written. Directory walks do not
follow symbolic links.

## Review view (`--review`)

`origami --review` shows what origami would change, for people: for each file
that would change, a header with the path and counts, then each change with
two lines of context, old and new line numbers, removed (`-`) and added (`+`)
lines, and within changed lines only the changed characters highlighted.
Below each construct whose line breaks origami introduced, a note says why
(see "Line-break notes" in [STYLE.md](STYLE.md)):

```text
zcl_travel.clas.abap  (1 change, 1 note)
 41 41 │   METHOD validate.
 42    │-    ls_res = zcl_check=>run( iv_id = ls_travel-id iv_date = sy-datum iv_mode = 'X' ).
    42 │+    ls_res = zcl_check=>run( iv_id   = ls_travel-id
    43 │+                             iv_date = sy-datum
    44 │+                             iv_mode = 'X' ).
       │   ↳ ABAP-CALL-001: one parameter per line, because the call would end at column 134 (limit 120)
 43 45 │   ENDMETHOD.
```

* Exit codes as for `--check`; files are never written. Works on paths, on
  stdin, with `--lines` and with `--changed` (only the kept changes and their
  notes are shown).
* Colors only when stdout is a terminal (`NO_COLOR` and `CLICOLOR_FORCE` as for
  the diagnostics). Without colors, changed characters are marked `[-…-]`
  (removed) and `{+…+}` (added).
* The view shows the text with LF line ends and without a byte-order mark;
  the header says `CRLF` or `BOM` when the file has them.
* Control characters from the source are shown escaped (`\x1b`, `\u{202e}`).
* The view and its notes are for reading: their layout and wording may change
  in any release. Scripts and `git apply` use `--check --diff`, whose output
  stays a plain unified diff. A colored diff of that output is also
  available through a diff viewer: `origami --check --diff | delta`.

## `origami fix`

`origami fix` rewrites ABAP and CDS code with rules that change tokens, not
only layout, and then formats the result. Plain `origami` never rewrites, and no
setting makes it do so. The rules are specified in
[REWRITES.md](REWRITES.md); the decision is recorded in
[ADR 0001](adr/0001-rewrite-mode.md).

* **Opt-in.** Every rule is off until its ID, or a preset that holds it, is
  listed in `origami.toml` (`rules = ["ABAP-FIX-001"]`, `rules = "all"`,
  `rules = ["all", "-ABAP-FIX-005"]`; REWRITES.md, "Configuration").
  Without a list, `origami fix` rewrites nothing and only formats.
* **Experimental.** The behaviour of a rule may change in a minor version,
  until it meets the criteria of REWRITES.md, "Stability of the rules".
* **Rules.** `origami fix --list-rules` lists the rules of the binary: ID,
  title, language, kind (rewrite or warning), minimum `abap_release` and
  status, then the presets. With `--json`:
  `{"json_schema":1,"version":"…","rules":[{"id":"ABAP-FIX-006","title":"…","language":"abap","kind":"rewrite","min_abap_release":"7.54","status":"experimental","abap_cleaner_rule":"CALCULATION_ASSIGNMENT"},…],"presets":{"all":["ABAP-FIX-001",…],"cleaner-default":[…]}}`.
  `--list-rules` without `fix` is E021.
* **Verified, but not against the compiler.** Every rewrite is checked when
  it runs, by code written independently of the rule, against the rule's
  specification. On the test corpus the rules' output is parsed by abaplint
  and compared with ABAP Cleaner's. Equivalence is shown against these two
  tools, not against the ABAP compiler: review a rewrite like any code
  change, for example with `--review`.

### Order of work

1. The configuration is read, `[fix]` included. An error in it ends the run
   before any file is touched (E020, exit 3).
2. A file with a structural error (E001 to E005) is neither rewritten nor
   formatted.
3. The enabled rules run on the tokens of the file in the order of their IDs,
   each on the output of the one before. The pass over the rules is repeated
   until a pass makes no edit, at most four times, because one rule can make
   room for another.
4. A checker verifies every edit against the rule's specification. If an edit
   of a statement fails, all rewrites of that statement are discarded and
   W005 is reported (see below).
5. The enabled warning rules run once, on the rewritten tokens (the input,
   if nothing was rewritten). They change nothing and report W006 or W007;
   each finding is confirmed by a check written apart from the rule first,
   and one that fails it is reported as W005 instead (see below).
6. The formatter runs on the rewritten tokens. Its self-check
   ([INVARIANTS.md](INVARIANTS.md)) compares its output with the rewritten
   tokens, not with the input.
7. As with the plain command, the file is written, or with `--check` and
   `--review` only reported.

Run on its own output, `origami fix` changes nothing. A file of the CDS
family is rewritten by the CDS rules in the list that are specified for its
kind (`CDS-FIX-001`: DDLS and DDLX); DCL, SRVD and BDEF files are only
formatted, and so is every CDS file for which no CDS rule is listed. A DDLX file is
recognized by `.asddlxs`, the extension abapGit repositories use, not
`.asddlx`.

### Configuration

```toml
[fix]
rules = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003", "ABAP-FIX-004", "ABAP-FIX-005", "ABAP-FIX-007", "ABAP-FIX-008", "ABAP-FIX-009"]
abap_release = "7.54"
```

| ID | Rule | Example |
|---|---|---|
| [ABAP-FIX-001](REWRITES.md#abap-fix-001-comparison-operators-as-symbols) | comparison operators as symbols (`EQ` `NE` `LT` `GT` `LE` `GE` and the obsolete `><` `=<` `=>`) | `IF a EQ b.` becomes `IF a = b.` |
| [ABAP-FIX-002](REWRITES.md#abap-fix-002-is-not-instead-of-not--is) | `IS NOT` instead of `NOT … IS` | `IF NOT a IS INITIAL.` becomes `IF a IS NOT INITIAL.` |
| [ABAP-FIX-003](REWRITES.md#abap-fix-003-chain-of-one-without-the-colon) | chain of one element without the colon | `DATA: a TYPE i.` becomes `DATA a TYPE i.` |
| [ABAP-FIX-004](REWRITES.md#abap-fix-004-assignment-instead-of-move--to) | assignment instead of `MOVE … TO` | `MOVE a TO b.` becomes `b = a.` (also `MOVE: a TO b, c TO d.`) |
| [ABAP-FIX-005](REWRITES.md#abap-fix-005-calculation-assignment-instead-of-add-subtract-multiply-divide) | calculation assignment instead of `ADD`, `SUBTRACT`, `MULTIPLY`, `DIVIDE`; from `abap_release` 7.54, below it or without it the long form | `ADD 1 TO x.` becomes `x += 1.` (long form `x = x + 1.`) |
| [ABAP-FIX-006](REWRITES.md#abap-fix-006-calculation-assignment-instead-of-a--a--b) | calculation assignment instead of `a = a + b`; from `abap_release` 7.54 | `a = a + 1.` becomes `a += 1.` |
| [ABAP-FIX-007](REWRITES.md#abap-fix-007-no-brackets-around-a-whole-logical-expression) | no brackets around a whole logical expression | `IF ( a = b ).` becomes `IF a = b.` |
| [ABAP-FIX-008](REWRITES.md#abap-fix-008-no-exporting-in-a-call-that-only-passes-inputs) | no `EXPORTING` in a call that only passes inputs | `m( EXPORTING a = 1 ).` becomes `m( a = 1 ).` |
| [ABAP-FIX-009](REWRITES.md#abap-fix-009-no--before-parameter-names-that-cannot-be-abap-words) | no `!` before parameter names with an underscore, which cannot be ABAP words | `METHODS m IMPORTING !iv_a TYPE i.` becomes `METHODS m IMPORTING iv_a TYPE i.` |
| [ABAP-FIX-010](REWRITES.md#abap-fix-010-new-instead-of-create-object) | `NEW` instead of `CREATE OBJECT`, for a local variable that nothing else reads; from `abap_release` 7.40 | `CREATE OBJECT lo.` becomes `lo = NEW #( ).` |
| [ABAP-FIX-011](REWRITES.md#abap-fix-011-raise--new-instead-of-raise--type) | `RAISE … NEW` instead of `RAISE … TYPE`; from `abap_release` 7.52 | `RAISE EXCEPTION TYPE zcx.` becomes `RAISE EXCEPTION NEW zcx( ).` |
| [ABAP-FIX-012](REWRITES.md#abap-fix-012-method-call-without-call-method) | method call without `CALL METHOD` | `CALL METHOD lo->m.` becomes `lo->m( ).` |
| [ABAP-FIX-013](REWRITES.md#abap-fix-013-assignment-instead-of-receiving) | assignment instead of `RECEIVING`, for a local variable or an inline declaration outside `TRY` | `lo->m( RECEIVING r = lv_x ).` becomes `lv_x = lo->m( ).` |
| [ABAP-FIX-014](REWRITES.md#abap-fix-014-lines--instead-of-describe-table--lines) | `lines( )` instead of `DESCRIBE TABLE … LINES` | `DESCRIBE TABLE lt LINES n.` becomes `n = lines( lt ).` |
| [ABAP-FIX-015](REWRITES.md#abap-fix-015-explicit-type-length-and-decimals-in-declarations) | explicit type, length and decimals in declarations | `DATA lv_text(30).` becomes `DATA lv_text TYPE c LENGTH 30.` |
| [ABAP-FIX-016](REWRITES.md#abap-fix-016-additions-of-class--definition-in-the-documented-order) | additions of `CLASS … DEFINITION` in the documented order | `CLASS c DEFINITION FOR TESTING FINAL.` becomes `CLASS c DEFINITION FINAL FOR TESTING.` |
| [ABAP-FIX-017](REWRITES.md#abap-fix-017-expectation-in-front-of-the-actual-value-in-cl_abap_unit_assert-calls) | expectation in front of the actual value in `cl_abap_unit_assert` calls, where the order of evaluation cannot matter | `…=>assert_equals( act = a exp = 1 ).` becomes `…=>assert_equals( exp = 1 act = a ).` |
| [ABAP-FIX-018](REWRITES.md#abap-fix-018-assert_true-and-assert_false-instead-of-assert_equals) | **proof basis: released SAP class** (`CL_ABAP_UNIT_ASSERT`, ADR 0001); `assert_true` and `assert_false` instead of `assert_equals` with `abap_true` or `abap_false`, for a named data object as `act` | `…=>assert_equals( exp = abap_true act = lv_flag ).` becomes `…=>assert_true( lv_flag ).` |
| [ABAP-FIX-019](REWRITES.md#abap-fix-019-assert_subrc-instead-of-assert_equals) | **proof basis: released SAP class** (`CL_ABAP_UNIT_ASSERT`, ADR 0001); `assert_subrc` instead of `assert_equals` on `sy-subrc`, for a number as `exp` | `…=>assert_equals( exp = 0 act = sy-subrc ).` becomes `…=>assert_subrc( ).` |
| [ABAP-FIX-020](REWRITES.md#abap-fix-020-string-template-instead-of-a-concatenation-with-) | string template instead of a concatenation with `&&` | `lv_x = 'Name: ' && lv_name.` becomes `lv_x = \|Name: { lv_name }\|.` |
| [ABAP-FIX-021](REWRITES.md#abap-fix-021-component-values-common-to-all-rows-of-value-in-front-of-the-rows) | component values common to all rows of `VALUE` in front of the rows | `VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) )` becomes `VALUE #( a = 1 ( b = 2 ) ( b = 3 ) )` |
| [ABAP-FIX-022](REWRITES.md#abap-fix-022-no-empty-statements) | no empty statements | `lv_x = 1..` becomes `lv_x = 1.` |
| [ABAP-FIX-023](REWRITES.md#abap-fix-023-no-empty-visibility-sections) | no empty visibility sections in a class that has other statements | `PROTECTED SECTION.` with nothing in it before `ENDCLASS.` is removed |
| [ABAP-FIX-024](REWRITES.md#abap-fix-024-no-clear-of-a-local-variable-at-the-start-of-a-procedure) | no `CLEAR` of a local variable at the start of a procedure | `DATA a TYPE i.` followed by `CLEAR a.` loses the `CLEAR` |
| [ABAP-FIX-025](REWRITES.md#abap-fix-025-one-declaration-per-statement) | one declaration per statement | `DATA: a TYPE i, b TYPE i.` becomes `DATA a TYPE i.` and `DATA b TYPE i.` |
| [ABAP-FIX-026](REWRITES.md#abap-fix-026-one-assignment-per-statement) | one assignment per statement | `a = b = c.` becomes `b = c.` and `a = b.` |
| [ABAP-FIX-027](REWRITES.md#abap-fix-027-if--continue-instead-of-check-in-a-loop) | `IF … CONTINUE` instead of `CHECK` in a loop | `CHECK a = 1.` becomes `IF a <> 1.`, `CONTINUE.`, `ENDIF.` |
| [ABAP-FIX-028](REWRITES.md#abap-fix-028-if--return-instead-of-check-in-a-procedure) | `IF … RETURN` instead of `CHECK` in a procedure, except at its start | `CHECK a = 1.` becomes `IF a <> 1.`, `RETURN.`, `ENDIF.` |
| [ABAP-FIX-029](REWRITES.md#abap-fix-029-return-instead-of-exit-outside-loops) | `RETURN` instead of `EXIT` outside loops in a procedure | `EXIT.` becomes `RETURN.` |
| [ABAP-FIX-030](REWRITES.md#abap-fix-030-if--continue-instead-of-a-long-if-block-at-the-end-of-a-loop) | `IF … CONTINUE` instead of a long `IF` block at the end of a loop | `IF a = 1. …8 statements… ENDIF.` becomes `IF a <> 1. CONTINUE. ENDIF. …8 statements…` |
| [ABAP-FIX-031](REWRITES.md#abap-fix-031-if--return-instead-of-a-long-if-block-at-the-end-of-a-procedure) | `IF … RETURN` instead of a long `IF` block at the end of a procedure | `IF a = 1. …8 statements… ENDIF.` becomes `IF a <> 1. RETURN. ENDIF. …8 statements…` |
| [ABAP-FIX-032](REWRITES.md#abap-fix-032-instead-of--for-comment-lines-of-text) | `"` instead of `*` for comment lines of text; runs with a line that looks like code or is generated by the Workbench are left | `* compute the total` becomes `" compute the total` |
| [ABAP-FIX-033](REWRITES.md#abap-fix-033-no-end-of-comments-that-repeat-the-opener) | no end-of comments that repeat the opener of the block | `ENDIF. " IF a IS ASSIGNED.` becomes `ENDIF.` |
| [ABAP-FIX-034](REWRITES.md#abap-fix-034-pragma-instead-of-pseudo-comment) | pragma instead of pseudo comment (`"#EC`); from `abap_release` 7.02 | `x = 'abc'. "#EC NOTEXT` becomes `x = 'abc' ##NO_TEXT.` |
| [ABAP-FIX-038](REWRITES.md#abap-fix-038-known-cds-names-in-camelcase) | known CDS names in CamelCase (letter case only): a view name that is the first part of a word and a component behind `-` of 11 or more characters, when the spelling of the name table taken from ABAP Cleaner has an inner capital; names behind `->`, `=>` and `~` and parts in mixed case are left; in the `origami` command only, not in the playground | `DATA n TYPE i_countrytext-countryname.` becomes `DATA n TYPE I_CountryText-CountryName.` |
| [ABAP-FIX-039](REWRITES.md#abap-fix-039-typos-in-comments) | frequent typos corrected in comments of text (`adress` becomes `address`), from the word list of ABAP Cleaner; comments that look like code, ABAP Doc, pseudo comments and the comment lines in front of `MESSAGE` are left | `" the adress is seperate` becomes `" the address is separate` |
| [ABAP-FIX-040](REWRITES.md#abap-fix-040-condense--instead-of-condense-for-a-text-of-known-type) | `condense( )` instead of `CONDENSE` for a variable or parameter of type `string` or `c` that the procedure declares; from `abap_release` 7.02 | `CONDENSE lv_text.` becomes `lv_text = condense( lv_text ).` |
| [ABAP-FIX-041](REWRITES.md#abap-fix-041-to_upper--to_lower--and-translate--instead-of-translate) | `to_upper( )`, `to_lower( )` and `translate( )` instead of `TRANSLATE`, for the same operands; from `abap_release` 7.02 | `TRANSLATE lv_text TO UPPER CASE.` becomes `lv_text = to_upper( lv_text ).` |
| [ABAP-FIX-042](REWRITES.md#abap-fix-042-no-me--where-no-local-name-hides-the-member) | no `me->` where no local name hides the member, in methods whose signature the file shows | `me->mv_count = me->mv_count + 1.` becomes `mv_count = mv_count + 1.` |
| [ABAP-FIX-043](REWRITES.md#abap-fix-043-warning-for-parameters-a-method-never-uses) | warning (W006) for a parameter of a method that its body never mentions, in methods whose signature the file shows; changes nothing | ``ABAP-FIX-043: parameter `IV_ID` is never used in method `GET` `` |
| [ABAP-FIX-044](REWRITES.md#abap-fix-044-warning-for-local-data-a-procedure-never-uses) | warning (W007) for local data (`DATA`, `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS`) that its procedure never mentions; changes nothing | ``ABAP-FIX-044: variable `LV_COUNT` is never used`` |
| [ABAP-FIX-045](REWRITES.md#abap-fix-045-assign-itab--instead-of-read-table--assigning) | `ASSIGN itab[ … ] TO <fs>` instead of `READ TABLE … ASSIGNING` with a free key or `INDEX`, in methods whose reads of `sy-subrc` compare it with 0; from `abap_release` 7.40 | `READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id.` becomes `ASSIGN lt_items[ id = lv_id ] TO <ls_item>.` |
| [CDS-FIX-001](REWRITES.md#cds-fix-001-structured-annotations-from-the-third-level-on) | structured annotations from the third level on, in DDLS and DDLX files; the order of the annotations is kept | `@A.b.c: 1 @A.b.d: 2` becomes `@A.b: { c: 1, d: 2 }` |

* `rules` is a list of rule IDs; the first version has no per-rule options.
  The order in the list does not matter, and an ID listed twice runs once.
* An ID that is not in the table is E020 and ends the run before any file is
  touched (exit 3):
  ``Unknown rule `ABAP-FIX-099` in `fix.rules`; known rules: ABAP-FIX-001,
  ABAP-FIX-002, ABAP-FIX-003, ABAP-FIX-004, ABAP-FIX-005, ABAP-FIX-006,
  ABAP-FIX-007, ABAP-FIX-008, ABAP-FIX-009, ABAP-FIX-010, ABAP-FIX-011,
  ABAP-FIX-012, ABAP-FIX-013, ABAP-FIX-014, ABAP-FIX-015, ABAP-FIX-016, ABAP-FIX-017, ABAP-FIX-018, ABAP-FIX-019, ABAP-FIX-020, ABAP-FIX-021, ABAP-FIX-022, ABAP-FIX-023, ABAP-FIX-024, ABAP-FIX-025, ABAP-FIX-026, ABAP-FIX-027, ABAP-FIX-028, ABAP-FIX-029, ABAP-FIX-030, ABAP-FIX-031, ABAP-FIX-032, ABAP-FIX-033, ABAP-FIX-034, ABAP-FIX-038, ABAP-FIX-039, ABAP-FIX-040, ABAP-FIX-041, ABAP-FIX-042, ABAP-FIX-043, ABAP-FIX-044, ABAP-FIX-045, CDS-FIX-001; presets: all, cleaner-default``. So is a `rules` value that is not a list of
  strings (`` `fix.rules` must be a list of strings ``) and a `fix` that is
  not a table.
* `abap_release` is the ABAP release the code must compile against:
  `"7.54"` or `"754"`, a major release 7, 8 or 9 and two digits of minor
  release, compared by number as ABAP Cleaner does (7.02 < 7.58 < 8.16).
  Any other value is E020 (`` `fix.abap_release` must be an ABAP release
  such as "7.54" or "754", got `7.5` ``), and so is a value that is not a
  string. A rule with a minimum release runs only when `abap_release` is
  set and at least that release; ABAP-FIX-006 (7.54), ABAP-FIX-010 and ABAP-FIX-045 (7.40),
  ABAP-FIX-011 (7.52) and ABAP-FIX-034, ABAP-FIX-040 and ABAP-FIX-041 (7.02)
  have one, the others of the table have none, so they run without it (ABAP-FIX-005 writes the long form then). A listed rule that does not run for this reason is
  **W102**, once per configuration file and rule (`` `ABAP-FIX-0NN` in
  `fix.rules` does not run: it needs `abap_release` 7.54 or later, and
  `abap_release` is not set ``): a warning, exit 0 (5 with `--strict`); the
  other rules run.
* An unknown key in `[fix]` is W101 (``Unknown config key `fix.foo` ``), as
  in every other section.
* The plain command does not read `[fix]` at all: the section is neither an
  error nor a W101 there, so one `origami.toml` serves both commands.
* The discovery of the file and the precedence of flags are the same as for
  the plain command (see "Configuration" below).

### Options

`origami fix` takes the options of the plain command, with the same meaning
(`--check`, `--diff`, `--review`, `--write`, `--stdin`, `--stdin-filepath`,
`--language`, `--strict`, `--diagnostics`, `--config`, `--line-width` and the
others), except:

* `--lines` and `--changed` are rejected with E021 and exit 3, before any
  file is read: `` `origami fix` does not support --lines `` (or `--changed`).
  Partial formatting ("Partial formatting" above) does not apply to rewrites.
* `--check` exits 1 also when only a rule would change the file.
* `--mcp` and `--version` ignore the word `fix`.

`origami fix --help` lists the options without those two. `origami --help`
shows the command in a "Commands" paragraph after the options.

`fix` is the command only as the **first** argument. Anywhere else, and after
`--`, it is a path as before: `origami --check fix` and `origami src fix`
check a file or directory named `fix`, and so does the second word in
`origami fix fix`. To give the plain command a directory named `fix` as its
first path, write `./fix`: `origami ./fix`.

### Review

`origami fix --review` shows the rewrites in the view of the plain
`--review`: the same diff of the file as it is and as it would be written,
and below the line where a rewrite ends one note for that rewrite, next to
the notes on line breaks the formatter introduced. The header counts all
notes.

```text
z_check.prog.abap  (1 change, 3 notes)
1   │-[-DATA:-] lv_count TYPE i.
2   │-IF [-NOT -]lo_item IS BOUND OR lv_count [-GE-] 10.
  1 │+{+DATA+} lv_count TYPE i.
    │   ↳ ABAP-FIX-003: colon of a chain of one removed
  2 │+
  3 │+IF lo_item IS {+NOT +}BOUND OR lv_count {+>=+} 10.
    │   ↳ ABAP-FIX-002: NOT moved behind IS
    │   ↳ ABAP-FIX-001: comparison operator replaced
3 4 │   lv_count = 0.
4 5 │ ENDIF.
```

The file had this `origami.toml` next to it, with the three rules it enables:
`[fix] rules = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]`. The blank
line added after the `DATA` statement is layout, not a rewrite. Everything
else about `--review` (colors, exit codes, stdin, escaping) is as in "Review
view" above; the wording of the notes may change in any release.

A finding of a warning rule (W006, W007) gets a note as well, placed like
that of a rewrite at the line of its token in the output: `↳ ABAP-FIX-043:
parameter IV_ID is never used in method GET`. The view shows only files
that change; a finding in a file that does not change is reported on
stderr only.

### Diagnostics and exit codes

The exit codes are those of the plain command, in the same order of
precedence:

* 0: nothing to report, or the rewrites were written.
* 1: with `--check` or `--review`, a rule or the formatter would change a
  file. A finding of a warning rule (W006, W007) is no change.
* 3: E020 (configuration, including an unknown rule ID) or E021 (`--lines`,
  `--changed`, other usage errors).
* 5: with `--strict`, any warning, W005, W006 and W007 included.

**W102** (see "Configuration" above), **W005**, **W006** and **W007**
belong to `origami fix`. W005 means that a
rewrite did not pass its check, so origami kept the statement (or, if the
difference could not be traced to a statement, the whole file) as it was
written, only formatted. The message names the rule and the check that
failed, for example ``Rewrites of this statement discarded: ABAP-FIX-001
failed check F.3 (…)``. The run goes on and the exit code is 0 (5 with
`--strict`). The statement still gets its layout; only the rewrite is
missing. W005 also reports a finding of a warning rule that its check
withdrew, once per finding, at the statement that holds the finding's
token: ``Warning of ABAP-FIX-043 withdrawn: failed check 043.6 (…)``; the
warning is then not reported. A rule that ships is not expected to trigger
W005: if it appears, it is a bug in that rule, and the statement that
caused it is worth an issue.

**W006** and **W007** are the findings of the warning rules (REWRITES.md,
"Warnings without a change"): W006 a parameter that a method never uses
(ABAP-FIX-043, ``ABAP-FIX-043: parameter `IV_ID` is never used in method
`GET` ``), W007 local data that a procedure never uses (ABAP-FIX-044,
``ABAP-FIX-044: variable `LV_COUNT` is never used``). A warning rule is
opt-in like every rule and changes nothing in the file. Its findings are
reported at the token of the name in the rewritten source, in every
diagnostics format, and count against `--max-diagnostics`; the run goes on
and the exit code is 0 (5 with `--strict`); `--check` does not exit 1
because of them. A file with a structural error gets none.

## Streams

* **stdout** carries only formatted text (stdin mode), the diff (`--diff`) or
  the review view (`--review`).
* **stderr** carries diagnostics in every format.

## stdin mode

* Success means file status `formatted` or `unchanged`, even when the exit
  code is 5. The formatted text then goes to stdout.
* With `--check`, stdout carries nothing but the diff (`--diff`), and the exit
  code is 1 if the input would change.
* With `--review`, stdout carries the review view instead of the formatted
  text.
* On any error, stdout stays empty. Never write empty stdout back to a source.
* Language: `--language`, else the `--stdin-filepath` name, else content
  sniffing. A name that matches no pattern falls back to sniffing.

## Exit codes

In a multi-file run every file is processed, and the highest code in this order
wins: **70 > 4 > 3 > 2 > 5 > 1 > 0**. Configuration and usage errors (E020,
E021) abort before any file is processed. A usage error found while parsing
the command line is reported in the requested diagnostics format
(`--diagnostics` or `ORIGAMI_DIAGNOSTICS`); with human output it is the
parser's own message. A panic outside a file's formatting (option handling,
reporting, the MCP server) ends the run with exit 70 and one X002 diagnostic
for the path `<internal>`.

| Code | Meaning |
|---|---|
| 0 | success; nothing to report |
| 1 | `--check`: at least one file would change |
| 2 | at least one file has a structural error and was left untouched |
| 3 | usage or configuration error, or an explicitly named unsupported file |
| 4 | I/O error |
| 5 | `--strict`: warnings were emitted (this includes W003, so `--strict` fails on every grammar gap until coverage is complete) |
| 70 | internal error |

## Diagnostic codes

| Code | Severity | Trigger | Exit | Scope | Run continues |
|---|---|---|---|---|---|
| E001 | error | unterminated literal, template or block comment | 2 | file | yes |
| E002 | error | unbalanced bracket | 2 | file | yes |
| E003 | error | ABAP statement without terminating period | 2 | file | yes |
| E004 | error | block-pair mismatch | 2 | file | yes |
| E005 | error | input is not valid UTF-8 | 2 | file | yes |
| E010 | error | language not detected | 2 | file | yes |
| E011 | error | file named explicitly but not a supported type | 3 | file | yes |
| E020 | error | invalid config file or value (for `origami fix` also an unknown rule ID in `[fix]`), or `required_version` or `layout_revision` mismatch | 3 | run | no |
| E021 | error | invalid command-line usage (for `origami fix` also `--lines` and `--changed`) | 3 | run | no |
| E030 | error | file cannot be read | 4 | file | yes |
| E031 | error | file cannot be written (a read-only file is not replaced) | 4 | file | yes |
| W001 | warning | unit quarantined by the self-check | 0 / 5 | file | yes |
| W002 | warning | unit, comment line or file left as written because of the 255-character limit (a comment line may be indented less) | 0 / 5 | file | yes |
| W003 | warning | unknown statement formatted generically | 0 / 5 | file | yes |
| W004 | warning | nesting-depth or size limit reached; the affected units, or the whole file, are left as written | 0 / 5 | file | yes |
| W005 | warning | `origami fix` only: a rewrite failed its check; the rewrites of the statement (of the whole file, if the failure cannot be traced to a statement) are discarded and it is only formatted; or a finding of a warning rule failed its check and is withdrawn ([`origami fix`](#origami-fix), [REWRITES.md](REWRITES.md)) | 0 / 5 | file | yes |
| W006 | warning | `origami fix` only: a parameter that a method never uses (ABAP-FIX-043); nothing is changed ([`origami fix`](#origami-fix), [REWRITES.md](REWRITES.md)) | 0 / 5 | file | yes |
| W007 | warning | `origami fix` only: local data that a procedure never uses (ABAP-FIX-044); nothing is changed ([`origami fix`](#origami-fix), [REWRITES.md](REWRITES.md)) | 0 / 5 | file | yes |
| W101 | warning | unknown config key | 0 / 5 | run | yes |
| W102 | warning | `origami fix` only: a rule in `fix.rules` does not run because `fix.abap_release` is not set or lower than the rule's minimum release ([`origami fix`](#origami-fix)) | 0 / 5 | run | yes |
| X001 | internal | self-check failed after quarantine | 70 | file | yes |
| X002 | internal | panic caught | 70 | file | yes |

W004 limits (reported once per file):

* **Nesting depth:** a unit (ABAP statement, CDS-family element) with a token
  nested deeper than 100 levels of blocks, brackets and CDS `case` expressions
  combined is printed
  byte for byte. Real code stays far below 100.
* **Input size:** a file larger than 8 MiB is not formatted: status
  `unchanged`, output equal to the input.
* **Output size:** a layout that would make the output more than 16 times the
  input plus 1 MiB leaves the whole file as written.

Codes are stable once released. `I`-codes are reserved.

## JSON diagnostics

`--diagnostics=json` writes one object per run to stderr, defined by
[`schemas/diagnostics.v1.json`](../schemas/diagnostics.v1.json).

* `line` is 1-based; `column` is 1-based in UTF-16 code units (as in VS Code);
  `offset` is the 0-based byte offset in the text after CRLF-to-LF conversion.
* `status` is `formatted`, `unchanged`, `error` or `skipped` (config files that
  carry W101).
* `truncated` is true when `--max-diagnostics` cut the list.

## `--version --json`

```json
{"version":"1.0.0","style_edition":"2026","json_schema":1,
 "required_version":">=1.0, <2","satisfies_required_version":true,
 "layout_revision":12,"required_layout_revision":12,"satisfies_layout_revision":true}
```

`required_version` and `satisfies_required_version` are `null` unless
`--config FILE` is given; then the binary evaluates that file's
`required_version` against its own version. The VS Code extension uses this, so
it needs no TOML or semver code.

`layout_revision` is the binary's layout revision: it increases with every
change that makes origami print some existing input differently (STYLE.md,
"Stability"). Two binaries with the same revision format every input alike.
`required_layout_revision` and `satisfies_layout_revision` are `null` unless
`--config FILE` sets `layout_revision`. The MCP server reports the revision in
the `initialize` result as `_meta["origami/layout_revision"]`, and the plain
`--version` prints it after the style edition.

## Configuration: `origami.toml`

```toml
style_edition    = "2026"       # which version of the style rules to apply
required_version = ">=1.0, <2"  # semver range (Rust syntax); mismatch is E020
layout_revision  = 12           # the layout revision to format with; any other is E020
line_width       = 120          # 40..=255
indent_width     = 2            # 1..=8
style            = "aligned"    # "aligned" (ABAP Cleaner layout) | "compact" (0.3 layout) | "cleaner" (ABAP Cleaner's line breaks)
preview          = false

[abap]
keyword_case = "upper"          # "upper" | "lower"

[fix]                           # read only by `origami fix`
rules = []                      # rule IDs, e.g. ["ABAP-FIX-001"], or a preset: "all", ["all", "-ABAP-FIX-005"]; none by default
abap_release = "7.54"           # release the code compiles against ("754" too, as ABAP Cleaner's --release 754); unset by default
```

* **Discovery:** from each file's directory upwards, including the directory
  that contains `.git`, then stop. In stdin mode without `--stdin-filepath`
  the search starts at the current working directory.
* **Precedence:** flags > file > defaults.
* **Unknown keys:** W101. `.editorconfig` and editor settings are ignored on
  purpose.
