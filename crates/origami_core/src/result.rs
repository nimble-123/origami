//! Result types.

use origami_syntax::{Code, Diagnostic, Language, LineIndex, Position, Severity, Stats};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Formatted,
    Unchanged,
    Error,
    Skipped,
}

/// A diagnostic with line/column positions, as reported to users.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reported {
    pub code: Code,
    pub severity: Severity,
    pub message: String,
    pub range: ReportedRange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportedRange {
    pub start: Position,
    pub end: Position,
}

impl Reported {
    /// A diagnostic that is not tied to a position in a source (I/O, config).
    pub fn at_start(code: Code, message: impl Into<String>) -> Reported {
        let p = Position {
            line: 1,
            column: 1,
            offset: 0,
        };
        Reported {
            code,
            severity: code.severity(),
            message: message.into(),
            range: ReportedRange { start: p, end: p },
        }
    }

    pub fn from(d: &Diagnostic, index: &LineIndex) -> Reported {
        Reported {
            code: d.code,
            severity: d.severity(),
            message: d.message.clone(),
            range: ReportedRange {
                start: index.position(d.start),
                end: index.position(d.end),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatResult {
    /// Encoded output bytes. `None` on any error.
    pub output: Option<Vec<u8>>,
    pub changed: bool,
    pub language: Option<Language>,
    pub status: Status,
    pub diagnostics: Vec<Reported>,
    pub stats: Stats,
}

impl FormatResult {
    pub fn has(&self, code: Code) -> bool {
        self.diagnostics.iter().any(|d| d.code == code)
    }
}

/// The result of [`fix`](crate::fix).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fixed {
    /// What `format` returns for the rewritten source, plus W005 for
    /// discarded rewrites and withdrawn findings, and the findings of the
    /// warning rules (W006, W007). `changed` and `status` compare the output
    /// with the input. W005 ranges refer to the input; the ranges of the
    /// other diagnostics refer to the rewritten source, which has the
    /// input's lines unless a rewrite moved a comment to another line.
    pub result: FormatResult,
    /// The rewrites in the output, in output order. Empty when there is no
    /// output.
    pub rewrites: Vec<Rewrite>,
    /// The findings of the warning rules, located in the output for the
    /// notes of `--review`, in output order. Empty when there is no output;
    /// their diagnostics are in `result` regardless.
    pub findings: Vec<Finding>,
}

/// One finding of a warning rule (W006, W007), located in the output like
/// a [`Rewrite`]. A finding is no change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// `ABAP-FIX-043` etc.
    pub rule: &'static str,
    pub code: Code,
    /// Where the finding's token starts in the output.
    pub at: Position,
    /// The note of `--review`: the message without its backticks,
    /// `ABAP-FIX-043: parameter IV_ID is never used in method GET`.
    pub note: String,
}

/// One rewrite, located in the output like a [`Note`](crate::Note): the
/// line of `at` is a 1-based line of the formatted output, so a reviewer
/// note can go below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rewrite {
    /// `ABAP-FIX-001` etc.
    pub rule: &'static str,
    /// Where the rewritten token starts in the output (normalized like
    /// `Explained::output_text`): the anchor, or for a removed anchor the
    /// token that followed it.
    pub at: Position,
}
