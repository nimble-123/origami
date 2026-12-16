# origami – ABAP & CDS formatter

**ABAP and CDS layout on save or on demand. Rewrites only after a preview you apply.**

<p align="center">
  <img src="https://raw.githubusercontent.com/nimble-123/origami/main/editors/vscode/media/review-demo.gif" alt="Terminal recording of origami --review on an ABAP class at line width 80: the method signature, a method call and a SELECT are broken onto several lines, and each change carries a note such as ABAP-CALL-001: one parameter per line, because the call would end at column 93 (limit 80)." width="860">
</p>

*The command line: `origami --review` explains every line break it would add. The
extension has no `--review` view; "Preview Changes" shows the same changes as a
diff, without the notes.*

Formatter for ABAP and the CDS family: classes, interfaces,
programs, CDS views (DDLS), metadata extensions (DDLX), access controls (DCL),
behavior definitions (BDEF) and service definitions (SRVD). It works on abapGit
files on disk and on the documents of SAP's ADT for VS Code.

Formatting changes layout only. After every run the extension checks that only
whitespace, line breaks and letter case changed, and it never touches a
document with a structural error.

The extension also previews and applies `origami fix` (experimental), the
second command of origami: it rewrites code with the rules you list in
`origami.toml` (42 rules, all off until listed) and then formats the result.
Every rewrite is checked against its rule before the diff opens, and none
runs on save; see "Preview Fix" below.

## Setup

Set origami as the default formatter, for example in your user settings:

```json
"[abap]": { "editor.defaultFormatter": "nimble-123.abap-origami" },
"[acds]": { "editor.defaultFormatter": "nimble-123.abap-origami" },
"editor.formatOnSave": true
```

ADT for VS Code registers its own formatter for `abap` and `acds`, so the
`editor.defaultFormatter` setting is needed.

For code that lives in an SAP system, consider
`"editor.formatOnSaveMode": "modifications"`, so saving one method does not
reformat the whole class.

## Preview Changes

"origami: Preview Changes" (command palette) shows what formatting would
change, in VS Code's diff view: the document as it is now on the left, the
formatted text on the right. Nothing is changed yet.

"origami: Apply Preview" (the check mark in the diff view's title bar)
applies the result; the document stays unsaved. If you edited the document
after opening the preview, Apply formats the current text instead, so your
later edits are kept.

If the document has a structural error, no diff opens and the problem is
shown in the Problems panel.

## Preview Fix

"origami: Preview Fix" (command palette) runs `origami fix` on the document and
shows the result in the same diff view as Preview Changes: the document as it
is on the left, the rewritten and formatted text on the right. Nothing is
changed until you press "origami: Apply Preview". Apply writes exactly the
text you saw; if you edited the document after the preview opened, it applies
nothing and asks you to run Preview Fix again.

<p align="center">
  <img src="https://raw.githubusercontent.com/nimble-123/origami/main/editors/vscode/media/preview-fix.png" alt="VS Code diff editor titled 'origami fix preview': an ABAP report on the left and its fixed text on the right. In a FORM, DATA: with one element becomes DATA, DESCRIBE TABLE becomes lines( ), MOVE a TO b becomes b = a, ADD 10 TO x becomes x += 10, NOT … IS INITIAL becomes IS NOT INITIAL, GE and EQ become >= and =, CALL METHOD becomes a method call, and the doubled period is removed." width="860">
</p>

*Preview Fix on a report with the rules `ABAP-FIX-001` to `005`, `008`, `012`, `014`
and `022` enabled and `abap_release = "7.58"`. The extension brings no ABAP
syntax highlighting; the colours here are the diff's.*

`origami fix` rewrites code with rules (for example `IF a EQ b.` becomes
`IF a = b.`), and every rule is off until it is listed in `origami.toml`:

```toml
[fix]
rules = ["ABAP-FIX-001", "ABAP-FIX-002"]
abap_release = "7.54"   # only for the rules that need it
```

The rules come from `origami.toml` only, the same file the command line and CI
read; the extension has no setting for them. The rules and their limits are
in [docs/REWRITES.md](https://github.com/nimble-123/origami/blob/main/docs/REWRITES.md).
Preview Fix works on ABAP and on the CDS kinds; a CDS kind without a rule in
your list is only formatted.

If no rule is listed, or none applies to the file, there is nothing to
preview: the extension says that `origami fix` runs only the rules listed in
`[fix] rules` and offers the documentation. A rule that cannot run without
`abap_release` (W102), a rewrite that was discarded because it failed its
check (W005) and the warnings of rules that change nothing (W006, W007)
appear in the Problems panel, like the other diagnostics. Preview
Fix needs origami 0.6.0 or later; with an older binary (`origami.path`) it
says so.

`origami fix` is never part of formatting: not Format Document, not Format
Selection, not format-on-save. There is no "fix on save".

## Binary

The extension uses, in this order:

1. the machine setting `origami.path`;
2. an `origami` on `PATH` that satisfies `required_version` of the project's
   `origami.toml`;
3. the bundled binary;
4. an `origami` on `PATH`, if the extension ships no binary for your platform.

Without an `origami.toml` there is no `required_version` to check, so step 2
does not apply. In untrusted workspaces only the bundled binary is used.

## Settings

* `origami.path`: path to an origami binary (machine scope).
* `origami.trace`: also log every command line and its stderr to the output
  channel `origami`. Errors are always logged there.

Problems from origami (structural errors, quarantined statements) appear in
the Problems panel.
