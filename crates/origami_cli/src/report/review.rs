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
//! comparison operator replaced`.
//!
//! Without colors, changed characters are marked `[-…-]` (removed) and
//! `{+…+}` (added). Control characters from the source are escaped.

use super::escape_controls;
use origami_core::{Explained, Rewrite};
use similar::{ChangeTag, DiffTag, TextDiff};
use std::collections::BTreeMap;

/// Lines of context around each change.
const CONTEXT: usize = 2;

/// What each rewrite rule says in a note; a rule that is not here is shown by
/// its ID alone.
const REWRITE_NOTES: &[(&str, &str)] = &[
    ("ABAP-FIX-001", "comparison operator replaced"),
    ("ABAP-FIX-002", "NOT moved behind IS"),
    ("ABAP-FIX-003", "colon of a chain of one removed"),
    ("ABAP-FIX-004", "MOVE ... TO replaced by an assignment"),
    (
        "ABAP-FIX-005",
        "ADD, SUBTRACT, MULTIPLY or DIVIDE replaced by an assignment",
    ),
    (
        "ABAP-FIX-006",
        "a = a + b replaced by a calculation assignment",
    ),
    (
        "ABAP-FIX-007",
        "brackets around the whole condition removed",
    ),
    (
        "ABAP-FIX-008",
        "EXPORTING omitted in a call that only passes inputs",
    ),
    (
        "ABAP-FIX-009",
        "! removed before a parameter name that is no ABAP word",
    ),
    ("ABAP-FIX-010", "CREATE OBJECT replaced by NEW"),
    ("ABAP-FIX-011", "RAISE ... TYPE replaced by RAISE ... NEW"),
    ("ABAP-FIX-012", "CALL METHOD removed from a method call"),
    (
        "ABAP-FIX-013",
        "RECEIVING replaced by an assignment of the call",
    ),
    (
        "ABAP-FIX-014",
        "DESCRIBE TABLE ... LINES replaced by lines( )",
    ),
    (
        "ABAP-FIX-015",
        "implicit type, length or decimals written out",
    ),
    (
        "ABAP-FIX-016",
        "additions of CLASS ... DEFINITION put in the documented order",
    ),
    (
        "ABAP-FIX-017",
        "expectation put in front of the actual value in a cl_abap_unit_assert call",
    ),
    (
        "ABAP-FIX-020",
        "concatenation with && replaced by a string template",
    ),
    (
        "ABAP-FIX-021",
        "component values common to all rows of VALUE moved in front of the rows",
    ),
    ("ABAP-FIX-022", "empty statement removed"),
    ("ABAP-FIX-023", "empty visibility section removed"),
    ("ABAP-FIX-024", "needless CLEAR of a local variable removed"),
    (
        "ABAP-FIX-025",
        "chained declaration split into one statement per declaration",
    ),
    (
        "ABAP-FIX-026",
        "multiple assignment split into one assignment per statement",
    ),
    (
        "ABAP-FIX-027",
        "CHECK in a loop replaced by IF ... CONTINUE",
    ),
    (
        "ABAP-FIX-028",
        "CHECK in a procedure replaced by IF ... RETURN",
    ),
    ("ABAP-FIX-029", "EXIT outside loops replaced by RETURN"),
    (
        "ABAP-FIX-030",
        "long IF block at the end of a loop replaced by IF ... CONTINUE",
    ),
    (
        "CDS-FIX-001",
        "annotations from the third level on written as one structured annotation",
    ),
    (
        "ABAP-FIX-031",
        "long IF block at the end of a procedure replaced by IF ... RETURN",
    ),
    ("ABAP-FIX-032", "comment lines of text changed from * to \""),
    (
        "ABAP-FIX-033",
        "end-of comment that repeats its opener removed",
    ),
    ("ABAP-FIX-034", "pseudo comment replaced by a pragma"),
];

/// The note of one rewrite.
fn rewrite_note(rule: &str) -> String {
    match REWRITE_NOTES.iter().find(|(id, _)| *id == rule) {
        Some((id, text)) => format!("{id}: {text}"),
        None => rule.to_string(),
    }
}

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
/// are those of `origami fix`; their positions are lines of the output.
pub fn render(
    path: &str,
    input: &[u8],
    e: &Explained,
    rewrites: &[Rewrite],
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
    let rewrite_notes = rewrites.iter().zip(&rewrite_texts).map(|(r, text)| {
        let line = r.at.line as usize;
        (line, line, text.as_str())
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
        plural(e.notes.len() + rewrites.len(), "note", "notes"),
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
    fn a_rewrite_note_has_the_text_of_its_rule_or_the_bare_id() {
        assert_eq!(
            rewrite_note("ABAP-FIX-001"),
            "ABAP-FIX-001: comparison operator replaced"
        );
        assert_eq!(rewrite_note("ABAP-FIX-999"), "ABAP-FIX-999");
    }

    #[test]
    fn every_registered_rule_has_a_note_text() {
        for id in origami_fix::rule_ids() {
            assert!(rewrite_note(id).len() > id.len(), "{id}");
        }
    }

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
        let view = render("z.prog.abap", before.as_bytes(), &e, &rewrites, false);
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
}
