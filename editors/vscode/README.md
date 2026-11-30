# origami – ABAP & CDS formatter

Layout-only formatter for ABAP and the CDS family: classes, interfaces,
programs, CDS views (DDLS), metadata extensions (DDLX), access controls (DCL),
behavior definitions (BDEF) and service definitions (SRVD).

It works on abapGit files on disk and on the documents of SAP's ADT for VS Code.
The extension only formats, and formatting changes layout only. After every run
it checks that only whitespace, line breaks and letter case changed, and it
never touches a document with a structural error. The opt-in command that
rewrites code, `origami fix`, belongs to the command-line tool and is not part
of this extension.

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
