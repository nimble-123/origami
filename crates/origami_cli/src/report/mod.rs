//! Output: diagnostics in every format go to stderr; stdout carries only
//! formatted text (stdin mode), the diff (`--diff`) or the review view
//! (`--review`).

pub mod agent;
pub mod diff;
pub mod human;
pub mod json;
pub mod review;
pub mod sarif;

use origami_core::{Language, Position, Reported, Status};

/// The outcome for one file (or `<stdin>`, or a config file).
#[derive(Debug, Clone)]
pub struct FileReport {
    pub path: String,
    pub language: Option<Language>,
    pub changed: bool,
    pub status: Status,
    pub diagnostics: Vec<Reported>,
    /// The source text, kept for files with errors (code frames).
    pub source: Option<String>,
}

pub struct Run<'a> {
    pub files: &'a [FileReport],
    pub max_diagnostics: usize,
    pub check: bool,
    /// The run is `origami fix`: hints name that command.
    pub fix: bool,
}

impl Run<'_> {
    /// Diagnostics per file after the per-run cap, and whether it cut any.
    pub fn capped(&self) -> (Vec<(&FileReport, &[Reported])>, bool) {
        let mut left = self.max_diagnostics;
        let mut truncated = false;
        let out = self
            .files
            .iter()
            .map(|f| {
                let n = f.diagnostics.len().min(left);
                left -= n;
                truncated |= n < f.diagnostics.len();
                (f, &f.diagnostics[..n])
            })
            .collect();
        (out, truncated)
    }
}

/// The position of byte `at` in `text` as reported to users: 1-based line,
/// 1-based column in UTF-16 code units, and the byte offset after
/// CRLF-to-LF conversion.
pub fn position(text: &str, at: usize) -> Position {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let before = &text[..at];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    Position {
        line: count(before.matches('\n').count() + 1),
        column: count(before[line_start..].encode_utf16().count() + 1),
        offset: count(at - before.matches("\r\n").count()),
    }
}

/// The stream a report is written to (for color detection).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stream {
    Stdout,
    Stderr,
}

/// Colors when the stream is a terminal; `NO_COLOR` turns them off,
/// `CLICOLOR_FORCE=1` turns them on.
pub(crate) fn color_enabled(stream: Stream) -> bool {
    use std::io::IsTerminal;
    if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
        return false;
    }
    if std::env::var_os("CLICOLOR_FORCE").is_some_and(|v| v != "0") {
        return true;
    }
    match stream {
        Stream::Stdout => std::io::stdout().is_terminal(),
        Stream::Stderr => std::io::stderr().is_terminal(),
    }
}

fn needs_escape(c: char) -> bool {
    let u = c as u32;
    (u < 0x20 && c != '\t')
        || u == 0x7f
        || (0x80..=0x9f).contains(&u)
        || (0x202a..=0x202e).contains(&u)
        || (0x2066..=0x2069).contains(&u)
}

/// Source text for a terminal: control characters (C0 except tab, DEL, C1)
/// and bidi controls are shown escaped, so a file cannot send terminal escape
/// sequences or reorder the displayed text.
pub(crate) fn escape_controls(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.chars().any(needs_escape) {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if needs_escape(c) {
            let u = c as u32;
            if u < 0x100 {
                out.push_str(&format!("\\x{u:02x}"));
            } else {
                out.push_str(&format!("\\u{{{u:x}}}"));
            }
        } else {
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// `s` as one shell word in a suggested command: unchanged when it has only
/// safe characters, else quoted (single quotes; double quotes on Windows).
pub(crate) fn shell_quote(s: &str) -> std::borrow::Cow<'_, str> {
    let safe = |c: char| {
        c.is_ascii_alphanumeric()
            || matches!(c, '_' | '-' | '.' | '/' | ',' | '+' | '=' | '@' | '%' | ':')
            || (cfg!(windows) && c == '\\')
    };
    if !s.is_empty() && s.chars().all(safe) {
        return std::borrow::Cow::Borrowed(s);
    }
    if cfg!(windows) {
        std::borrow::Cow::Owned(format!("\"{s}\""))
    } else {
        std::borrow::Cow::Owned(format!("'{}'", s.replace('\'', "'\\''")))
    }
}

/// A changed file with the W005 of a discarded rewrite, at 3:1 to 3:20. No
/// rule that ships can fail its check, so the tests of the report formats
/// build the diagnostic.
#[cfg(test)]
pub(crate) fn file_with_w005() -> FileReport {
    let at = |column| Position {
        line: 3,
        column,
        offset: column - 1,
    };
    FileReport {
        path: "src/z.prog.abap".into(),
        language: Some(Language::Abap),
        changed: true,
        status: Status::Formatted,
        diagnostics: vec![Reported {
            code: origami_core::Code::W005,
            severity: origami_core::Severity::Warning,
            message: "ABAP-FIX-001 failed F.3; kept as written".into(),
            range: origami_core::ReportedRange {
                start: at(1),
                end: at(20),
            },
        }],
        source: None,
    }
}

/// An unchanged file with a W006 at 4:21 to 4:26 and a W007 at 9:10 to
/// 9:18, as the warning rules ABAP-FIX-043 and 044 report them. No warning
/// rule is registered yet, so the tests of the report formats build the
/// diagnostics.
#[cfg(test)]
pub(crate) fn file_with_findings() -> FileReport {
    let at = |line, column| Position {
        line,
        column,
        offset: 0,
    };
    let finding = |code: origami_core::Code, message: &str, line, (start, end)| Reported {
        code,
        severity: origami_core::Severity::Warning,
        message: message.into(),
        range: origami_core::ReportedRange {
            start: at(line, start),
            end: at(line, end),
        },
    };
    FileReport {
        path: "src/zcl_a.clas.abap".into(),
        language: Some(Language::Abap),
        changed: false,
        status: Status::Unchanged,
        diagnostics: vec![
            finding(
                origami_core::Code::W006,
                "ABAP-FIX-043: parameter `IV_ID` is never used in method `GET`",
                4,
                (21, 26),
            ),
            finding(
                origami_core::Code::W007,
                "ABAP-FIX-044: variable `LV_COUNT` is never used",
                9,
                (10, 18),
            ),
        ],
        source: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{position, shell_quote};

    #[test]
    fn shell_quote_quotes_only_what_needs_it() {
        assert_eq!(shell_quote("src/a-b_c.abap"), "src/a-b_c.abap");
        if !cfg!(windows) {
            assert_eq!(shell_quote("my dir/a.abap"), "'my dir/a.abap'");
            assert_eq!(shell_quote("it's"), "'it'\\''s'");
            assert_eq!(shell_quote(""), "''");
            assert_eq!(shell_quote("$(x)"), "'$(x)'");
        }
    }

    #[test]
    fn position_counts_lines_utf16_columns_and_lf_offsets() {
        let p = position("ab\r\nä😀x", 10);
        assert_eq!((p.line, p.column, p.offset), (2, 4, 9));
        let p = position("abc", 99);
        assert_eq!((p.line, p.column, p.offset), (1, 4, 3));
        // Inside a character: its start.
        let p = position("ä", 1);
        assert_eq!((p.line, p.column, p.offset), (1, 1, 0));
    }
}
