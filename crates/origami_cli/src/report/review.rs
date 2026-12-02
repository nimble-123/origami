//! The review view of `--review` (stdout): for each file that would change,
//! the changes with old and new line numbers, the changed characters
//! highlighted, and a note below each construct whose line breaks origami
//! introduced.
//!
//! ```text
//! zcl_travel.clas.abap  (1 change, 1 note)
//!  41 41 │   METHOD validate.
//!  42    │-    ls_res = zcl_check=>run( iv_id = ls_travel-id iv_date = sy-datum ).
//!     42 │+    ls_res = zcl_check=>run( iv_id   = ls_travel-id
//!     43 │+                             iv_date = sy-datum ).
//!        │   ↳ ABAP-CALL-001: one parameter per line, because …
//!  43 44 │   ENDMETHOD.
//! ```
//!
//! `origami fix` adds a note below the line of each rewrite, `ABAP-FIX-001:
//! comparison operator replaced`, and, placed alike, one for each finding
//! of a warning rule (W006, W007), `ABAP-FIX-043: parameter IV_ID is never
//! used in method GET`. A file that does not change has no view; its
//! findings are on stderr only.
//!
//! Without colors, changed characters are marked `[-…-]` (removed) and
//! `{+…+}` (added). Control characters from the source are escaped.

use super::escape_controls;
use origami_core::{Explained, Finding, Rewrite};
use origami_fix::rewrite_note;
use similar::{ChangeTag, DiffTag, TextDiff};
use std::collections::BTreeMap;

/// Lines of context around each change.
const CONTEXT: usize = 2;

struct Paint {
    on: bool,
}

impl Paint {
    fn sgr(&self, code: &str, s: &str) -> String {
        if self.on {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The view for one file, or an empty string if nothing changes. `rewrites`
/// and `findings` are those of `origami fix`; their positions are lines of
/// the output.
pub fn render(
    path: &str,
    input: &[u8],
    e: &Explained,
    rewrites: &[Rewrite],
    findings: &[Finding],
    color: bool,
) -> String {
    if !e.result.changed || e.output_text == e.input_text {
        return String::new();
    }
    let p = Paint { on: color };
    let diff = TextDiff::from_lines(e.input_text.as_str(), e.output_text.as_str());
    let groups = diff.grouped_ops(CONTEXT);

    // Each note goes below the last added line inside its construct (else
    // the first added line after its start).
    let added: Vec<usize> = groups
        .iter()
        .flatten()
        .filter(|op| matches!(op.tag(), DiffTag::Insert | DiffTag::Replace))
        .flat_map(|op| op.new_range())
        .map(|n| n + 1)
        .collect();
    let mut anchored: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    let mut loose = Vec::new();
    let rewrite_texts: Vec<String> = rewrites.iter().map(|r| rewrite_note(r.rule)).collect();
    let notes = e.notes.iter().map(|n| {
        (
            *n.lines.start() as usize,
            *n.lines.end() as usize,
            n.text.as_str(),
        )
    });
    let rewrite_notes = rewrites
        .iter()
        .map(|r| r.at)
        .zip(rewrite_texts.iter().map(String::as_str))
        .chain(findings.iter().map(|f| (f.at, f.note.as_str())))
        .map(|(at, text)| {
            let line = at.line as usize;
            (line, line, text)
        });
    for (start, end, text) in notes.chain(rewrite_notes) {
        // `added` is ascending: binary search, not a scan per note.
        let anchor = added[..added.partition_point(|&l| l <= end)]
            .last()
            .filter(|&&l| l >= start)
            .or_else(|| added.get(added.partition_point(|&l| l < start)));
        match anchor {
            Some(&l) => anchored.entry(l).or_default().push(text),
            None => loose.push(text),
        }
    }

    let width = e
        .input_text
        .lines()
        .count()
        .max(e.output_text.lines().count())
        .to_string()
        .len();
    let blank = " ".repeat(width);
    let bar = p.sgr("2", "│");
    let note_line = |text: &str| {
        format!(
            "{blank} {blank} {bar}   {}\n",
            p.sgr("36", &format!("↳ {}", escape_controls(text)))
        )
    };

    let mut flags = Vec::new();
    if input.starts_with(&[0xef, 0xbb, 0xbf]) {
        flags.push("BOM".to_string());
    }
    if input.windows(2).any(|w| w == b"\r\n") {
        flags.push("CRLF".to_string());
    }
    let mut header = vec![
        plural(groups.len(), "change", "changes"),
        plural(
            e.notes.len() + rewrites.len() + findings.len(),
            "note",
            "notes",
        ),
    ];
    header.extend(flags);
    let mut out = format!(
        "{}  {}\n",
        p.sgr("1", &escape_controls(path)),
        p.sgr("2", &format!("({})", header.join(", ")))
    );

    for (g, group) in groups.iter().enumerate() {
        if g > 0 {
            out.push_str(&format!("{blank} {blank} {}\n", p.sgr("2", "⋮")));
        }
        for op in group {
            for change in diff.iter_inline_changes(op) {
                let old = change
                    .old_index()
                    .map_or(blank.clone(), |i| format!("{:>width$}", i + 1));
                let new = change
                    .new_index()
                    .map_or(blank.clone(), |i| format!("{:>width$}", i + 1));
                let (sign, line_code, open, close) = match change.tag() {
                    ChangeTag::Equal => (" ", "", "", ""),
                    ChangeTag::Delete => ("-", "31", "[-", "-]"),
                    ChangeTag::Insert => ("+", "32", "{+", "+}"),
                };
                let mut text = String::new();
                for (emphasized, value) in change.iter_strings_lossy() {
                    let value = value.trim_end_matches(['\n', '\r']);
                    if value.is_empty() {
                        continue;
                    }
                    let value = escape_controls(value);
                    if change.tag() == ChangeTag::Equal {
                        text.push_str(&value);
                    } else if emphasized {
                        text.push_str(&if color {
                            p.sgr(&format!("{line_code};7"), &value)
                        } else {
                            format!("{open}{value}{close}")
                        });
                    } else {
                        text.push_str(&p.sgr(line_code, &value));
                    }
                }
                let sign = if line_code.is_empty() {
                    sign.to_string()
                } else {
                    p.sgr(line_code, sign)
                };
                out.push_str(&format!(
                    "{} {} {bar}{sign}{text}\n",
                    p.sgr("2", &old),
                    p.sgr("2", &new)
                ));
                if change.tag() == ChangeTag::Insert
                    && let Some(i) = change.new_index()
                    && let Some(texts) = anchored.remove(&(i + 1))
                {
                    for t in texts {
                        out.push_str(&note_line(t));
                    }
                }
            }
        }
    }
    for t in loose.into_iter().chain(anchored.into_values().flatten()) {
        out.push_str(&note_line(t));
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use origami_core::{FormatResult, Position, Stats, Status};

    #[test]
    fn rewrites_get_a_note_below_their_output_line() {
        let (before, after) = ("IF a EQ b.\n", "IF a = b.\n");
        let e = Explained {
            result: FormatResult {
                output: Some(after.as_bytes().to_vec()),
                changed: true,
                language: None,
                status: Status::Formatted,
                diagnostics: Vec::new(),
                stats: Stats::default(),
            },
            notes: Vec::new(),
            input_text: before.into(),
            output_text: after.into(),
        };
        let at = Position {
            line: 1,
            column: 6,
            offset: 5,
        };
        let rewrites = [
            Rewrite {
                rule: "ABAP-FIX-001",
                at,
            },
            Rewrite {
                rule: "ABAP-FIX-999",
                at,
            },
        ];
        let view = render("z.prog.abap", before.as_bytes(), &e, &rewrites, &[], false);
        assert!(
            view.starts_with("z.prog.abap  (1 change, 2 notes)\n"),
            "{view}"
        );
        let notes: Vec<&str> = view.lines().filter(|l| l.contains('↳')).collect();
        assert_eq!(notes.len(), 2, "{view}");
        assert!(notes[0].ends_with("↳ ABAP-FIX-001: comparison operator replaced"));
        assert!(notes[1].ends_with("↳ ABAP-FIX-999"));
        let added = view.lines().position(|l| l.contains("│+")).unwrap();
        let first = view.lines().position(|l| l.contains('↳')).unwrap();
        assert_eq!(first, added + 1, "{view}");
    }

    fn explained(before: &str, after: &str) -> Explained {
        Explained {
            result: FormatResult {
                output: Some(after.as_bytes().to_vec()),
                changed: before != after,
                language: None,
                status: Status::Formatted,
                diagnostics: Vec::new(),
                stats: Stats::default(),
            },
            notes: Vec::new(),
            input_text: before.into(),
            output_text: after.into(),
        }
    }

    fn finding(line: u32) -> Finding {
        Finding {
            rule: "ABAP-FIX-043",
            code: origami_core::Code::W006,
            at: Position {
                line,
                column: 1,
                offset: 0,
            },
            note: "ABAP-FIX-043: parameter IV_ID is never used in method GET".into(),
        }
    }

    /// A finding is placed like a rewrite: below the added line it stands
    /// on, or the next added line after it, and counted among the notes.
    #[test]
    fn findings_get_a_note_placed_like_a_rewrite() {
        let before = "METHOD get.\nIF a EQ b.\nENDIF.\nENDMETHOD.\n";
        let after = "METHOD get.\n  IF a = b.\n  ENDIF.\nENDMETHOD.\n";
        let e = explained(before, after);
        let view = render(
            "z.clas.abap",
            before.as_bytes(),
            &e,
            &[],
            &[finding(2)],
            false,
        );
        assert!(
            view.starts_with("z.clas.abap  (1 change, 1 note)\n"),
            "{view}"
        );
        let lines: Vec<&str> = view.lines().collect();
        let note = lines.iter().position(|l| l.contains('↳')).unwrap();
        assert!(
            lines[note].ends_with("↳ ABAP-FIX-043: parameter IV_ID is never used in method GET"),
            "{view}"
        );
        assert!(lines[note - 1].contains("IF a {+=+} b."), "{view}");
        // On an unchanged line: below the next added line.
        let view = render(
            "z.clas.abap",
            before.as_bytes(),
            &e,
            &[],
            &[finding(1)],
            false,
        );
        let lines: Vec<&str> = view.lines().collect();
        let note = lines.iter().position(|l| l.contains('↳')).unwrap();
        assert!(lines[note - 1].contains("IF a {+=+} b."), "{view}");
    }

    /// A file that does not change has no view, findings or not.
    #[test]
    fn findings_in_an_unchanged_file_show_no_view() {
        let text = "METHOD get.\nENDMETHOD.\n";
        let e = explained(text, text);
        assert_eq!(
            render(
                "z.clas.abap",
                text.as_bytes(),
                &e,
                &[],
                &[finding(1)],
                false
            ),
            ""
        );
    }
}
