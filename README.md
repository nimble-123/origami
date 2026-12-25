<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-lockup-dark.svg">
    <img src="docs/assets/logo-lockup.svg" alt="origami" height="72">
  </picture>
</h1>

**A long line of ABAP, folded into shape.**<br>
A formatter for ABAP and CDS that changes nothing you didn't ask for: layout only by default, verified rewrites on request. It checks its own output token by token and tells you why it broke each line.

[![Release](https://img.shields.io/github/v/release/nimble-123/origami?color=34548A&include_prereleases)](https://github.com/nimble-123/origami/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/nimble-123/origami/ci.yml?branch=main&label=CI&logo=githubactions&logoColor=white)](https://github.com/nimble-123/origami/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-34548A)](#license)
[![Rust 2024](https://img.shields.io/badge/Rust-2024-1A1B26?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![ABAP and CDS](https://img.shields.io/badge/ABAP%20%2B%20CDS-up%20to%20SAP__BASIS%208.16-1A1B26)](#supported-files)
[![Homebrew](https://img.shields.io/badge/brew-nimble--123%2Ftap-34548A?logo=homebrew&logoColor=white)](#install)
[![crates.io](https://img.shields.io/crates/v/abap-origami?color=34548A&logo=rust&logoColor=white&label=crates.io)](https://crates.io/crates/abap-origami)
[![VS Code Marketplace](https://vsmarketplacebadges.dev/version-short/nimble-123.abap-origami.svg?label=VS%20Code&colorB=34548A)](https://marketplace.visualstudio.com/items?itemName=nimble-123.abap-origami)

[Website](https://nimble-123.github.io/origami/) · [Playground](https://nimble-123.github.io/origami/#playground) · [Why origami](#why-origami) · [Install](#install) · [Use](#use) · [How it works](#how-it-works) · [Documentation](#documentation) · [License](#license)

</div>

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/review-demo-dark.svg">
  <img alt="origami --review on an ABAP class at line width 80: the method signature, a method call and a SELECT are broken onto several lines, and each change carries a note such as ABAP-CALL-001: one parameter per line, because the call would end at column 93 (limit 80)." src="docs/assets/review-demo.svg" width="860">
</picture>

</div>

## Why origami

- **Layout only by default.** Whitespace, line breaks, indentation and letter case in ABAP: keywords in upper case, identifiers without a lower-case letter in lower case, and aligned assignments, test methods, aliases, ABAP Doc, `COND` branches and `SELECT` lists, as ABAP Cleaner does. The formatter never renames, reorders or rewrites a statement, so a formatted diff is easy to review. Rewriting code is a separate, opt-in command: [`origami fix`](#origami-fix-experimental).
- **Checked, every time.** After formatting, origami lexes its own output and compares every token and comment with your file. If anything but layout differs, that statement is left as written. A file with a structural error is never touched, and very deep nesting (over 100 levels) or a file over 8 MB is left as written too (W004), so time and memory stay bounded.
- **Explained.** `origami --review` shows the changes before anything is written, with a note on every line break origami adds: which rule, and at which column the line would have ended.
- **Fast.** A median file takes 0.08 ms in process and 2.2 ms as a new process, start-up included; 99 % of files take under 5 ms. The whole 2,100-file test corpus takes 0.2 s. Fast enough for format-on-save, pre-commit hooks and agents ([benchmark](docs/benchmark.md)). `origami fix` with all 33 rules takes 0.34 ms in process and 2.3 ms as a new process for a median file, and 0.85 s for the 1,920 ABAP files of the corpus with one thread per core ([benchmark of fix](docs/benchmark-fix.md)).
- **Fits how SAP teams work.** abapGit repositories, ADT for VS Code documents, `--changed` for brownfield code, a GitHub Action, and an MCP server for AI agents.

## Features

| | |
| --- | --- |
| **ABAP** | Classes, interfaces, RAP handlers, EML, ABAP SQL (CTEs, subqueries, database DML), constructor expressions, reports, selection screens, event blocks, `FORM` routines, function modules, dynpro flow logic. Up to SAP_BASIS 8.16. |
| **CDS family** | Data definitions (DDLS), metadata extensions (DDLX), access controls (DCL), behavior definitions (BDEF), service definitions (SRVD): annotations, headers, `case` expressions, grants. |
| **Review** | `--review` prints changes with old and new line numbers, the changed characters highlighted and a note per broken construct. `--check --diff` stays a plain unified diff for scripts. |
| **Partial formatting** | `--changed [REF]` formats only the lines you touched; `--lines 40:75` only those lines. In VS Code: *Format Selection* and format-on-save for modified lines. |
| **VS Code** | Formatter for files and ADT documents, problems in the Problems panel, *origami: Preview Changes* and *Preview Fix* in the diff view with *Apply*. |
| **CI** | GitHub Action with code-scanning annotations (SARIF), also for `origami fix` (experimental); templates for GitLab and Azure Pipelines, pre-commit hooks. |
| **Rewrites** | `origami fix` (experimental): 33 opt-in rules that change code, each rewrite checked, then the formatter. See [below](#origami-fix-experimental). |
| **AI agents** | `origami --mcp` (tools `format` and `format_files`, and the experimental `fix` and `fix_files`), and a compact agent output with a next step. |
| **Configuration** | `origami.toml`: line width, indentation, keyword case, required version. Nothing else to tune: the style is written down rule by rule in [STYLE.md](docs/STYLE.md). |

## Install

```sh
brew install nimble-123/tap/origami        # macOS and Linux
cargo install abap-origami                 # any platform with Rust
```

Release binaries for macOS, Linux and Windows, each with a `.sha256` file, and
the VS Code extension (`.vsix`) are on the
[releases page](https://github.com/nimble-123/origami/releases).

On macOS, a binary downloaded with a browser cannot start yet: the release
binaries are not notarized, and macOS stops a quarantined download without a
message (exit code 137). Use Homebrew, `gh release download` or `curl` (they
do not set the quarantine attribute), or clear it after a browser download:

```sh
xattr -d com.apple.quarantine origami-*-apple-darwin
```

Try it without installing: the [playground](https://nimble-123.github.io/origami/#playground)
runs origami in your browser (WebAssembly, nothing is uploaded).

## Use

```sh
origami                        # format all ABAP and CDS files below .
origami --review               # show what would change, and why lines break
origami --check                # CI: exit 1 if anything would change
origami --changed main         # only lines changed against main (+ new files)
origami --lines 40:75 zcl_foo.clas.abap
cat zcl_foo.clas.abap | origami --stdin-filepath zcl_foo.clas.abap
```

Configuration, found by walking up to the repository root:

```toml
# origami.toml
required_version = ">=0.1, <0.2"
line_width = 120
indent_width = 2
style = "aligned"   # or "compact": the layout of origami 0.3, or "cleaner": ABAP Cleaner's line breaks

[abap]
keyword_case = "upper"
```

Flags, exit codes, diagnostic codes and the JSON schema: [docs/CLI.md](docs/CLI.md).

## origami fix (experimental)

`origami fix` is a second command, separate from formatting. It rewrites code
with rules that you switch on by ID in `origami.toml`, and then formats the
result. Plain `origami` never rewrites, and without a `[fix]` list neither
does `origami fix`. The behaviour of a rule may change in a minor version.

| Rule | Rewrite |
| --- | --- |
| ABAP-FIX-001 | comparison operators as symbols: `EQ` becomes `=`, `NE` becomes `<>`, `GE` becomes `>=` |
| ABAP-FIX-002 | `NOT a IS INITIAL` becomes `a IS NOT INITIAL` |
| ABAP-FIX-003 | `DATA: a TYPE i.` becomes `DATA a TYPE i.` (a chain of one element) |
| ABAP-FIX-004 | `MOVE a TO b.` becomes `b = a.` (also a chain: `MOVE: a TO b, c TO d.` becomes `b = a.` and `d = c.`) |
| ABAP-FIX-005 | `ADD 1 TO x.` becomes `x += 1.` with `abap_release` 7.54 or later, `x = x + 1.` below it (also `SUBTRACT`, `MULTIPLY`, `DIVIDE`) |
| ABAP-FIX-006 | `a = a + b.` becomes `a += b.` with `abap_release` 7.54 or later (also `-`, `*`, `/`, where the result is the same) |
| ABAP-FIX-007 | `IF ( a = b ).` becomes `IF a = b.` (brackets around the whole condition) |
| ABAP-FIX-008 | `m( EXPORTING a = 1 ).` becomes `m( a = 1 ).` |
| ABAP-FIX-009 | `METHODS m IMPORTING !iv_a TYPE i.` becomes `METHODS m IMPORTING iv_a TYPE i.` (names with an underscore) |
| ABAP-FIX-010 | `CREATE OBJECT lo.` becomes `lo = NEW #( ).` with `abap_release` 7.40 or later, for a local variable that nothing else reads |
| ABAP-FIX-011 | `RAISE EXCEPTION TYPE zcx.` becomes `RAISE EXCEPTION NEW zcx( ).` with `abap_release` 7.52 or later |
| ABAP-FIX-012 | `CALL METHOD lo->m EXPORTING a = 1.` becomes `lo->m( EXPORTING a = 1 ).` |
| ABAP-FIX-013 | `lo->m( RECEIVING r = lv_x ).` becomes `lv_x = lo->m( ).` (a local variable or an inline declaration, outside `TRY`) |
| ABAP-FIX-014 | `DESCRIBE TABLE lt LINES n.` becomes `n = lines( lt ).` |
| ABAP-FIX-015 | `DATA lv_text(30).` becomes `DATA lv_text TYPE c LENGTH 30.` (implicit type, length and decimals written out) |
| ABAP-FIX-016 | `CLASS c DEFINITION FOR TESTING FINAL.` becomes `CLASS c DEFINITION FINAL FOR TESTING.` (the additions in the documented order) |
| ABAP-FIX-017 | `cl_abap_unit_assert=>assert_equals( act = a exp = b ).` becomes `… ( exp = b act = a ).` (the expectation first, where the order of evaluation cannot matter) |
| ABAP-FIX-018 | `cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag ).` becomes `…=>assert_true( lv_flag ).` (also `abap_false`; proof basis: released SAP class, see ADR 0001) |
| ABAP-FIX-019 | `cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).` becomes `…=>assert_subrc( ).` (a number other than 0 stays as `exp`; proof basis: released SAP class, see ADR 0001) |
| ABAP-FIX-020 | `lv_x = 'Name: ' && lv_name.` becomes `lv_x = \|Name: { lv_name }\|.` (a string template instead of a concatenation) |
| ABAP-FIX-021 | `VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) )` becomes `VALUE #( a = 1 ( b = 2 ) ( b = 3 ) )` (what every row has, in front of the rows) |
| ABAP-FIX-022 | `lv_x = 1..` becomes `lv_x = 1.` (empty statements removed) |
| ABAP-FIX-023 | an empty `PROTECTED SECTION.` or `PRIVATE SECTION.` in a class that has other statements is removed |
| ABAP-FIX-024 | `DATA a TYPE i.` followed by `CLEAR a.` at the start of a procedure loses the `CLEAR` |
| ABAP-FIX-025 | `DATA: a TYPE i, b TYPE i.` becomes `DATA a TYPE i.` and `DATA b TYPE i.` |
| ABAP-FIX-026 | `a = b = c.` becomes `b = c.` and `a = b.` |
| ABAP-FIX-027 | `CHECK a = 1.` in a loop becomes `IF a <> 1.`, `CONTINUE.`, `ENDIF.` |
| ABAP-FIX-028 | `CHECK a = 1.` in a procedure (not at its start) becomes `IF a <> 1.`, `RETURN.`, `ENDIF.` |
| ABAP-FIX-029 | `EXIT.` outside loops in a procedure becomes `RETURN.` |
| ABAP-FIX-030 | a long `IF` block at the end of a loop becomes `IF a <> 1. CONTINUE. ENDIF.` in front of its statements |
| ABAP-FIX-031 | a long `IF` block at the end of a procedure becomes `IF a <> 1. RETURN. ENDIF.` in front of its statements |
| ABAP-FIX-032 | `* compute the total` becomes `" compute the total` (runs of comment lines of text only, never code or generated lines) |
| ABAP-FIX-033 | `ENDIF. " IF a IS ASSIGNED.` becomes `ENDIF.` (an end-of comment that only repeats its opener) |
| ABAP-FIX-034 | `x = 'abc'. "#EC NOTEXT` becomes `x = 'abc' ##NO_TEXT.` with `abap_release` 7.02 or later |
| ABAP-FIX-038 | `i_countrytext-countryname` becomes `I_CountryText-CountryName` (letter case only, for the names of ABAP Cleaner's tables that are unlikely to be anything else; in the `origami` command, not in the playground) |
| ABAP-FIX-039 | `" the adress is seperate` becomes `" the address is separate` (frequent typos in comments of text; never code-like comments, ABAP Doc or pseudo comments) |
| ABAP-FIX-040 | `CONDENSE lv_text.` becomes `lv_text = condense( lv_text ).` for a variable or parameter of type `string` or `c` declared in the procedure, with `abap_release` 7.02 or later |
| ABAP-FIX-041 | `TRANSLATE lv_text TO UPPER CASE.` becomes `lv_text = to_upper( lv_text ).`, and `USING 'ab'` becomes `translate( )`, with `abap_release` 7.02 or later |
| ABAP-FIX-042 | `me->mv_count = me->mv_count + 1.` becomes `mv_count = mv_count + 1.` where no local name hides the member |
| ABAP-FIX-043 | warning, no change: ``parameter `IV_ID` is never used in method `GET` `` for a parameter that the body of a method never mentions (W006) |
| ABAP-FIX-044 | warning, no change: ``variable `LV_COUNT` is never used`` for local data that its procedure never mentions (W007) |
| ABAP-FIX-045 | `READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id.` becomes `ASSIGN lt_items[ id = lv_id ] TO <ls_item>.` (also `INDEX n`), in methods, with `abap_release` 7.40 or later |
| CDS-FIX-001 | `@A.b.c: 1 @A.b.d: 2` becomes `@A.b: { c: 1, d: 2 }` in DDLS and DDLX files (structured annotations from the third level on; the order is kept) |

```toml
# origami.toml
[fix]
rules = ["ABAP-FIX-001", "ABAP-FIX-002"]
```

```diff
-IF NOT lo_item IS BOUND AND lv_count GE 10.
+IF lo_item IS NOT BOUND AND lv_count >= 10.
```

Every rewrite is verified. At run time, code written independently of the
rule checks the edit against the rule's specification; a statement that fails
the check stays as written and is reported (W005). On the test corpus, the
rewritten statements are parsed by abaplint and the output of each rule is
compared with ABAP Cleaner's. The rewrites are not verified against the ABAP
compiler, so review them like any other change: `origami fix --review` shows
one note per rewrite.

Specification of the rules: [docs/REWRITES.md](docs/REWRITES.md). The
decision, and which ABAP Cleaner rules are planned and which are not:
[ADR 0001](docs/adr/0001-rewrite-mode.md). Options, configuration and exit
codes: [docs/CLI.md](docs/CLI.md#origami-fix). In GitHub Actions:
[docs/ci.md](docs/ci.md#rewrite-rules-in-ci).

<details>
<summary><strong>VS Code</strong></summary>

Install the `.vsix` from the release, then make origami the formatter:

```json
"[abap]": { "editor.defaultFormatter": "nimble-123.abap-origami" },
"[acds]": { "editor.defaultFormatter": "nimble-123.abap-origami" },
"editor.formatOnSave": true,
"editor.formatOnSaveMode": "modifications"
```

*origami: Preview Changes* shows the formatting of the open file in the diff
view; *Apply* writes it into the document (unsaved). *origami: Preview Fix*
does the same for `origami fix`, with the rules listed in your `origami.toml`;
formatting and format-on-save never rewrite. Details:
[editors/vscode/README.md](editors/vscode/README.md).

</details>

<!-- x-release-please-start-version -->
<details>
<summary><strong>CI and pre-commit</strong></summary>

```yaml
# .github/workflows/origami.yml
on: [pull_request]
permissions: { contents: read, security-events: write }
jobs:
  format:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with: { fetch-depth: 0 }
      - uses: nimble-123/origami@v0.9.1
        with:
          args: --check --changed origin/${{ github.base_ref }}
          sarif: "true"
```

```yaml
# .pre-commit-config.yaml
repos:
  - repo: https://github.com/nimble-123/origami
    rev: v0.9.1
    hooks:
      - id: origami        # check only
      # - id: origami-fix  # format files in place (origami --write); not `origami fix`
```

GitLab CI and Azure Pipelines: [docs/ci.md](docs/ci.md). Rolling origami out
in a team: [docs/adoption.md](docs/adoption.md).

</details>
<!-- x-release-please-end -->

<details>
<summary><strong>AI agents</strong></summary>

```sh
claude mcp add origami -- origami --mcp
```

The MCP server offers `format` (source text in, formatted text and
diagnostics out) and `format_files` (check or rewrite files below the working
directory, optionally only changed lines). The experimental `fix` and
`fix_files` do the same for [`origami fix`](#origami-fix-experimental) and
change code only with the rules you enable. Without MCP, pipe source through
stdin: on any error stdout stays empty, so an agent never writes an empty
object back. When `CLAUDECODE` is set, diagnostics come in a compact agent
format that ends with a `NEXT:` line.

</details>

## How it works

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/pipeline-dark.svg">
    <img alt="Your file is lexed into lossless tokens, parsed and laid out, and printed. The self-check compares the tokens with the input: if they are the same, the file is written; if not, the unit is kept as written and printed again; if it still differs, the file stays unchanged with error X001." src="docs/assets/pipeline.svg" width="860">
  </picture>
</div>

- **Lossless lexer.** Every byte of the input is a token or trivia (space, line break, comment), so the output can be compared with the input exactly. The lexers come from [abap-syntax](https://crates.io/crates/abap-syntax), shared with the linter [kirigami](https://github.com/nimble-123/kirigami) ([ADR 0002](docs/adr/0002-shared-lexer-abap-syntax.md)).
- **Grammar, then layout.** Each statement is parsed and turned into a layout tree: groups that print flat when they fit and break by fixed rules when they do not, hanging indentation, aligned `=` in parameter lists.
- **Self-check and quarantine.** A statement whose output tokens differ from its input tokens is printed as written (W001); a line over ABAP's 255-character limit is avoided the same way (W002).
- **Line-break notes.** The final layout is printed a second time without a width limit. A break that disappears there was caused by the width, one that stays by a rule or a comment; the rule that laid out the construct gives the note its ID.

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmark-dark.svg">
    <img alt="Time to format all 1,920 ABAP files of the test corpus: ABAP Cleaner 11.49 s with its default profile and 7.56 s with its layout profile; origami 0.94 s on one thread, 8 times faster than the layout profile, and 0.20 s on ten threads." src="docs/assets/benchmark.svg" width="860">
  </picture>
</div>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/granularity-dark.svg">
    <img alt="Median time per call, log scale. Warm, in a running program: one statement 3.8 µs with origami against 82 and 141 µs with ABAP Cleaner's layout and default profile; one method 20 µs against 249 and 378 µs; one file 113 µs against 1.3 and 2.0 ms. Cold, a new process per call: origami 1.6 to 1.9 ms, ABAP Cleaner 248 to 349 ms." src="docs/assets/granularity.svg" width="860">
  </picture>
</div>

Measured on 2026-11-23 on the 1,920 ABAP files of the test corpus. In a running program (an editor, a server) origami formats a statement, a method or a file 12 to 37 times faster than ABAP Cleaner; as a new process per call (a pre-commit hook, an agent) 140 to 180 times faster, because a JVM needs a quarter of a second to start. Cold and warm, per statement, method, file and project: [docs/benchmark-abap-cleaner.md](docs/benchmark-abap-cleaner.md).

ABAP Cleaner applies about 100 cleanup rules, several of which change code;
the origami formatter only changes layout. The numbers compare the time to process the same
files, not the same work. Per-file latencies (p50, p95, p99), cold and warm starts, MCP, WebAssembly and thread scaling: [docs/benchmark.md](docs/benchmark.md).
The layout itself, the same code formatted by ABAP Cleaner's layout rules and
by origami, and every ABAP Cleaner rule next to origami's:
[origami and ABAP Cleaner](https://nimble-123.github.io/origami/abap-cleaner.html).

## Supported files

| abapGit file | Language |
|---|---|
| `*.clas.abap` (incl. `locals_def`, `locals_imp`, `testclasses`, `macros`), `*.intf.abap` | ABAP |
| `*.prog.abap`, `*.fugr.*.abap`, `*.type.abap` | ABAP (reports, selection screens, event blocks, `FORM` routines, function modules) |
| `*.screen_<nr>.abap` | dynpro flow logic |
| `*.ddls.asddls`, `*.drty.acds` | CDS data definitions |
| `*.ddlx.asddlxs` | metadata extensions |
| `*.dcls.asdcls` | access controls |
| `*.bdef.asbdef` | behavior definitions |
| `*.srvd.srvdsrv` | service definitions |

## Documentation

- [Style](docs/STYLE.md): every output rule, with examples and line-break explanations
- [Invariants](docs/INVARIANTS.md): what "layout only" means for the formatter and how it is checked
- [Command line](docs/CLI.md): flags, exit codes, diagnostics, configuration, `origami fix`
- [Rewrite rules](docs/REWRITES.md) of `origami fix` and [ADR 0001](docs/adr/0001-rewrite-mode.md), the decision behind them
- [CI](docs/ci.md) and [adopting origami in a team](docs/adoption.md)
- [Releasing](docs/releasing.md): how a release is built, signed and published, and how to verify a download
- [Security policy](SECURITY.md) and [contributing](CONTRIBUTING.md)
- [Performance](docs/benchmark.md): per-file latencies, cold and warm starts, agents, threads, ABAP Cleaner
- [Performance of `origami fix`](docs/benchmark-fix.md): next to `format`, per file and for the whole corpus, cost per rule, passes, memory, ABAP Cleaner with the corresponding rules
- [origami and ABAP Cleaner](https://nimble-123.github.io/origami/abap-cleaner.html): the same code formatted by both, and every ABAP Cleaner rule next to origami's ([how it is built](scripts/abap-cleaner-compare/README.md))
- [Design](docs/designs/origami.md) and [line-break explanations](docs/designs/origami-explain-review.md)
- [Visual design](docs/brand.md)

## Development

```sh
cargo xtask corpus fetch                             # once: the real-world corpus
cargo xtask ci                                       # the whole pre-PR chain, stops at the first failure
cargo xtask ci --full                                # also: idempotency at 80 settings (minutes)
cargo +nightly fuzz run format_abap                  # fuzzing (also format_cds, format_lines, explain)
sh site/build.sh && python3 -m http.server -d site/dist   # website
```

`cargo xtask ci` runs fmt, clippy, the tests, the corpus, the line-break
notes, the abaplint cross-check and the mutation stress test; each step is
also its own command (see [CONTRIBUTING.md](CONTRIBUTING.md)).

Contributions start with an issue. A change to the output needs a rule in
[STYLE.md](docs/STYLE.md) first; see "How rules work" there.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT](LICENSE-MIT), at your option.

One exception: the crate `origami_fix` contains data files taken from ABAP
Cleaner that are under Apache-2.0 only, so that crate, and everything built
with it (the `origami` binary, the VS Code extension, the playground's Fix
mode), also carries Apache-2.0 for those files. See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
