# Changelog

## Unreleased

- "origami: Preview Fix" shows what `origami fix` would rewrite in the same
  diff view; "origami: Apply Preview" applies exactly that text. The rules come
  from `[fix]` in `origami.toml`; formatting and format-on-save never run
  `origami fix`. Needs origami 0.6.0 or later.
- "origami: Preview Changes" shows the formatting in VS Code's diff view
  before anything changes; "origami: Apply Preview" applies it, and keeps
  edits made after the preview opened.
- Format Selection and format-on-save with `formatOnSaveMode:
  modifications` format only the given lines.

## 0.1.0

- First version: document formatter for ABAP and the CDS family, binary
  resolution with required_version, minimal edits, Problems panel.
