//! origami core: the single `format` entry point used by the CLI, the fuzzer
//! and the benchmarks, and `fix`, which rewrites before it formats. The core
//! performs no file, network or environment access and starts no threads.

mod check;
pub mod detect;
mod explain;
pub mod options;
pub mod result;
mod settle;

pub use detect::LanguageHint;
pub use explain::{Explained, RULE_PHRASES};
#[cfg(feature = "fault-injection")]
pub use options::Fault;
pub use options::Options;
pub use origami_fix::cds::CdsRule as CdsFixRule;
pub use origami_fix::{Release as AbapRelease, Rule as FixRule, WarningRule as FixWarningRule};
pub use origami_syntax::{
    BreakCause, Case, Code, Edition, Language, Note, Position, RuleId, Scope, Severity, Stats,
    Style,
};
pub use result::{Finding, Fixed, FormatResult, Reported, ReportedRange, Rewrite, Status};

use origami_fix::Confirmed;
use origami_syntax::{Diagnostic, LineIndex, SourceText, TriviaPosition};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The layout revision: increases by one with every change that makes the
/// formatter print some existing input differently (a `style` commit,
/// docs/STYLE.md, "Stability"). Two builds with the same revision format
/// every input alike, at the same options; `layout_revision` in
/// `origami.toml` pins it. 0.8.2 had revision 10 (0.1.0 counts as 1, and
/// each later release with a "Formatting output" section added one).
/// The `layout-revision` check of the PR title workflow fails a `style`
/// pull request that does not change this line.
pub const LAYOUT_REVISION: u32 = 12;

/// Largest input that is formatted, in bytes: 8 MiB, 25 times the largest
/// file of the corpus. A larger file is left as written (W004), which bounds
/// the time and memory one file can take.
pub const MAX_INPUT_LEN: usize = 8 << 20;

/// Languages whose printer still runs in identity mode (output equals input).
/// None since all six languages format (the CDS family structurally).
pub fn identity_mode(_lang: Language) -> bool {
    false
}

/// Formats one source. Never panics: a panic inside becomes X002.
pub fn format(input: &[u8], hint: &LanguageHint, opts: &Options) -> FormatResult {
    format_lines(input, hint, opts, &[])
}

/// Formats only the changes that touch the given input lines (1-based,
/// inclusive ranges; empty = the whole source). The source is formatted as a
/// whole; of the resulting changes, only those that touch a range are kept,
/// and the result passes the same self-check. If it cannot, the source stays
/// as written and W001 is reported.
pub fn format_lines(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    lines: &[(u32, u32)],
) -> FormatResult {
    guarded(|| format_inner(input, hint, opts, lines, false).result)
        .unwrap_or_else(|d| error_result(None, &d, ""))
}

/// Rewrites one source with `rules` (docs/REWRITES.md) at `release`, the
/// configured `abap_release`, and formats the result with [`format`]. A
/// rule whose minimum release `release` does not reach does not run. Only
/// ABAP is rewritten; for every other language, and for input `format` does
/// not get to format (an error, more than [`MAX_INPUT_LEN`] bytes), the
/// result is `format`'s, and so it is when no rule changes anything, in
/// particular with no rules. Never panics: a panic inside becomes X002.
pub fn fix(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: &[FixRule],
    release: Option<AbapRelease>,
) -> Fixed {
    fix_with(input, hint, opts, rules, &[], release)
}

/// Like [`fix`], with the CDS rules `cds` as well (engine stage E4): a file
/// of the CDS family is rewritten with those of `cds` that are specified
/// for its kind, an ABAP file with `rules`; `release` concerns only ABAP.
pub fn fix_with(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: &[FixRule],
    cds: &[CdsFixRule],
    release: Option<AbapRelease>,
) -> Fixed {
    let set = FixSet {
        rules,
        cds,
        warnings: &[],
        release,
    };
    fix_set(input, hint, opts, &set)
}

/// The rules of one `origami fix` run: the ABAP rewrite rules, the CDS
/// rules (engine stage E4), the warning rules (docs/REWRITES.md, "Warnings
/// without a change") and the configured `abap_release`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixSet<'a> {
    pub rules: &'a [FixRule],
    pub cds: &'a [CdsFixRule],
    /// Run on ABAP files only, once after the rewrites; they change
    /// nothing and report W006 or W007.
    pub warnings: &'a [FixWarningRule],
    pub release: Option<AbapRelease>,
}

impl FixSet<'_> {
    fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.cds.is_empty() && self.warnings.is_empty()
    }
}

/// Like [`fix_with`], with the warning rules of `set` as well: they run on
/// an ABAP file after its rewrites, on the rewritten source, and their
/// confirmed findings are diagnostics of the result (W006, W007) and
/// [`Fixed::findings`]; a finding their check withdraws is W005.
pub fn fix_set(input: &[u8], hint: &LanguageHint, opts: &Options, set: &FixSet) -> Fixed {
    guarded(|| fix_inner(input, hint, opts, set, false).0).unwrap_or_else(fix_failed)
}

/// Like [`fix_set`], with the notes of [`fix_explained`].
pub fn fix_set_explained(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    set: &FixSet,
) -> (Fixed, Vec<Note>) {
    guarded(|| fix_inner(input, hint, opts, set, true))
        .unwrap_or_else(|d| (fix_failed(d), Vec::new()))
}

/// Like [`fix`], and explains the line breaks the formatter introduced, as
/// [`explain`] does for `format`: one [`Note`] per broken construct and
/// cause. The formatter works on the rewritten source, so a break is
/// introduced when that source did not have it; the lines of the notes are
/// lines of the output, as are the places of the rewrites. Where the
/// source is not rewritten (no rule, no edit, not ABAP) the notes are those
/// of [`explain`]. None on error, and none when the formatter changes
/// nothing in the rewritten source.
pub fn fix_explained(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: &[FixRule],
    release: Option<AbapRelease>,
) -> (Fixed, Vec<Note>) {
    fix_explained_with(input, hint, opts, rules, &[], release)
}

/// Like [`fix_explained`], with the CDS rules `cds` as well (see
/// [`fix_with`]).
pub fn fix_explained_with(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    rules: &[FixRule],
    cds: &[CdsFixRule],
    release: Option<AbapRelease>,
) -> (Fixed, Vec<Note>) {
    let set = FixSet {
        rules,
        cds,
        warnings: &[],
        release,
    };
    fix_set_explained(input, hint, opts, &set)
}

fn fix_failed(d: Diagnostic) -> Fixed {
    Fixed {
        result: error_result(None, &d, ""),
        rewrites: Vec::new(),
        findings: Vec::new(),
    }
}

/// `format` of `input` and, with `explain`, the notes of [`explain`].
fn format_noted(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    explain: bool,
) -> (FormatResult, Vec<Note>) {
    if explain {
        let e = self::explain(input, hint, opts, &[]);
        (e.result, e.notes)
    } else {
        (format(input, hint, opts), Vec::new())
    }
}

fn fix_inner(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    set: &FixSet,
    explain: bool,
) -> (Fixed, Vec<Note>) {
    let formatted = |(result, notes)| {
        let fixed = Fixed {
            result,
            rewrites: Vec::new(),
            findings: Vec::new(),
        };
        (fixed, notes)
    };
    let FixSet {
        rules,
        cds,
        warnings,
        release,
    } = *set;
    if set.is_empty() || input.len() > MAX_INPUT_LEN || opts.validate().is_err() {
        return formatted(format_noted(input, hint, opts, explain));
    }
    // ABAP rules and warning rules run on ABAP files, CDS rules on the
    // kinds they are specified for (E4); any other file is only formatted.
    let abap = !rules.is_empty() || !warnings.is_empty();
    let (src, lang) = match SourceText::decode(input) {
        Ok(src) => match detect::detect(&src, hint) {
            Ok(Language::Abap) if abap => (src, Language::Abap),
            Ok(lang) if lang != Language::Abap && cds.iter().any(|r| r.kinds.contains(&lang)) => {
                (src, lang)
            }
            _ => return formatted(format_noted(input, hint, opts, explain)),
        },
        Err(_) => return formatted(format_noted(input, hint, opts, explain)),
    };
    // The rules see each period and comma where `format` puts it (F.8).
    let settled = (lang == Language::Abap)
        .then(|| settle::settle(input, &src, opts))
        .flatten();
    let seen = settled.as_ref().map_or(src.text(), |s| s.text.as_str());
    let in_source = |d: &Diagnostic| settled.as_ref().map_or(d.clone(), |s| s.in_source(d));
    let rewritten = if lang == Language::Abap {
        origami_fix::rewrite_and_warn(seen, rules, warnings, release)
    } else {
        origami_fix::cds::rewrite(seen, lang, cds)
    };
    let index = LineIndex::new(src.text());
    let discarded = rewritten
        .diagnostics
        .iter()
        .map(|d| Reported::from(&in_source(d), &index));
    // The findings' ranges refer to the rewritten source.
    let found: Vec<Reported> = match &rewritten.text {
        _ if rewritten.findings.is_empty() => Vec::new(),
        Some(text) => {
            let index = LineIndex::new(text);
            let report = |f: &Confirmed| Reported::from(&f.diagnostic(), &index);
            rewritten.findings.iter().map(report).collect()
        }
        None => {
            let report = |f: &Confirmed| Reported::from(&in_source(&f.diagnostic()), &index);
            rewritten.findings.iter().map(report).collect()
        }
    };
    let (mut result, notes) = match &rewritten.text {
        None => format_noted(input, hint, opts, explain),
        // F.10: the formatter and its self-check see the rewritten source.
        Some(text) => format_noted(
            &src.encode(text),
            &LanguageHint::Explicit(lang),
            opts,
            explain,
        ),
    };
    result.diagnostics.splice(0..0, discarded.chain(found));
    if rewritten.text.is_none() && rewritten.findings.is_empty() {
        return formatted((result, notes));
    }
    let Some(output) = &result.output else {
        return formatted((result, notes));
    };
    if rewritten.text.is_some() {
        result.changed = output.as_slice() != input;
        result.status = if result.changed {
            Status::Formatted
        } else {
            Status::Unchanged
        };
    }
    // The self-check makes output token k the rewritten source's token k.
    let located = SourceText::decode(output).ok().and_then(|out| {
        let stream = check::relex(lang, out.text()).ok()?;
        let tokens = &stream.tokens;
        let index = LineIndex::new(out.text());
        let at = |a: &origami_fix::Applied| {
            // A removed statement after which no token stays stands at
            // the end, on the line of the last token.
            let k = a.token.0 as usize;
            let start = match tokens.get(k) {
                Some(t) => t.start,
                None if k == tokens.len() => tokens.last().map_or(0, |t| t.start),
                None => return None,
            };
            // A changed or added comment stands on its own line.
            let start = a
                .comment
                .and_then(|(lead, n)| {
                    stream
                        .trivia
                        .iter()
                        .filter(|c| c.is_comment() && c.anchor == a.token)
                        .filter(|c| (c.position == TriviaPosition::Leading) == lead)
                        .nth(n)
                })
                .map_or(start, |c| c.start);
            Some(Rewrite {
                rule: a.rule,
                at: index.position(start),
            })
        };
        let rewrites = rewritten
            .applied
            .iter()
            .map(at)
            .collect::<Option<Vec<_>>>()?;
        let findings = rewritten
            .findings
            .iter()
            .map(|f| {
                Some(Finding {
                    rule: f.rule,
                    code: f.code,
                    at: index.position(tokens.get(f.token.0 as usize)?.start),
                    note: f.message.replace('`', ""),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some((rewrites, findings))
    });
    let (mut rewrites, mut findings) = located.unwrap_or_default();
    rewrites.sort_by_key(|r| (r.at.offset, r.rule));
    findings.sort_by_key(|f| (f.at.offset, f.rule));
    let fixed = Fixed {
        result,
        rewrites,
        findings,
    };
    (fixed, notes)
}

/// Runs `f`; a panic inside becomes an X002 diagnostic.
fn guarded<T>(f: impl FnOnce() -> T) -> Result<T, Diagnostic> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        let msg = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        Diagnostic::new(Code::X002, format!("Internal error: {msg}"), 0..0)
    })
}

/// A formatting result and, when explanations were requested and the
/// source formatted without error, what the explain pass needs.
pub(crate) struct Inner {
    pub result: FormatResult,
    pub parts: Option<explain::Parts>,
}

fn format_inner(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    lines: &[(u32, u32)],
    explain: bool,
) -> Inner {
    let plain = |result| Inner {
        result,
        parts: None,
    };
    if let Err(d) = opts.validate() {
        return plain(error_result(None, &d, ""));
    }
    let src = match SourceText::decode(input) {
        Ok(s) => s,
        Err(d) => return plain(error_result(None, &d, "")),
    };
    // The size limit comes before detecting the language from the content,
    // which lexes the whole input.
    let named = match detect::by_hint(hint) {
        Ok(l) => l,
        Err(d) => return plain(error_result(None, &d, src.text())),
    };
    if input.len() > MAX_INPUT_LEN {
        let d = Reported::at_start(
            Code::W004,
            format!(
                "File larger than {} MiB; left as written",
                MAX_INPUT_LEN >> 20
            ),
        );
        return plain(FormatResult {
            output: Some(input.to_vec()),
            changed: false,
            language: named,
            status: Status::Unchanged,
            diagnostics: vec![d],
            stats: Stats::default(),
        });
    }
    let lang = match named.map_or_else(|| detect::detect(&src, hint), Ok) {
        Ok(l) => l,
        Err(d) => return plain(error_result(None, &d, src.text())),
    };
    let identity = identity_mode(lang);
    let checked = check::run(&src, lang, opts, identity, explain);
    // The final pass before line selection, for the explain pass.
    let full = explain.then(|| checked.result.clone());
    let check::Checked {
        result: mut r,
        quarantine,
        opaque,
        whole_file_fallback,
    } = checked;
    let failed_early = r
        .diagnostics
        .iter()
        .any(|d| d.severity() >= Severity::Error);
    let mut map = None;
    if !lines.is_empty() && !failed_early {
        match check::select_lines(&src, lang, &r, lines) {
            Some((mixed, m)) => {
                r.output = mixed;
                map = Some(m);
            }
            None => {
                r.output = src.text().to_string();
                r.diagnostics.push(Diagnostic::new(
                    Code::W001,
                    "The changes in the requested lines cannot be applied on their own; left as written",
                    0..0,
                ));
            }
        }
    }
    let index = LineIndex::new(src.text());
    let diagnostics: Vec<Reported> = r
        .diagnostics
        .iter()
        .map(|d| Reported::from(d, &index))
        .collect();
    let failed = r
        .diagnostics
        .iter()
        .any(|d| d.severity() >= Severity::Error);
    if failed {
        return plain(FormatResult {
            output: None,
            changed: false,
            language: Some(lang),
            status: Status::Error,
            diagnostics,
            stats: r.stats,
        });
    }
    let bytes = src.encode(&r.output);
    let changed = bytes != input;
    let result = FormatResult {
        output: Some(bytes),
        changed,
        language: Some(lang),
        status: if changed {
            Status::Formatted
        } else {
            Status::Unchanged
        },
        diagnostics,
        stats: r.stats,
    };
    let parts = full.map(|full| explain::Parts {
        lang,
        identity,
        checked: check::Checked {
            result: full,
            quarantine,
            opaque,
            whole_file_fallback,
        },
        selection: (!lines.is_empty()).then_some(map),
        output_text: r.output,
        src,
    });
    Inner { result, parts }
}

/// Formats like [`format_lines`] and explains the line breaks origami
/// introduced (one [`Note`] per broken construct and cause). `result` is the
/// same as `format_lines` returns. Never panics: a panic inside becomes X002
/// with no notes.
pub fn explain(
    input: &[u8],
    hint: &LanguageHint,
    opts: &Options,
    lines: &[(u32, u32)],
) -> Explained {
    guarded(|| {
        let inner = format_inner(input, hint, opts, lines, true);
        explain::explain(inner, opts)
    })
    .unwrap_or_else(|d| Explained {
        result: error_result(None, &d, ""),
        notes: Vec::new(),
        input_text: String::new(),
        output_text: String::new(),
    })
}

fn error_result(lang: Option<Language>, d: &Diagnostic, text: &str) -> FormatResult {
    FormatResult {
        output: None,
        changed: false,
        language: lang,
        status: Status::Error,
        diagnostics: vec![Reported::from(d, &LineIndex::new(text))],
        stats: Stats::default(),
    }
}
