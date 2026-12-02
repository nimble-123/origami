//! Output for AI agents on stderr (`--diagnostics agent`): few tokens, one
//! finding per line with a fixed prefix and a fix hint, and a final `NEXT:`
//! line that says what to do. No colors, no decoration, sorted by path.
//!
//! ```text
//! origami: 3 files, 1 would change, 1 with errors, 0 warnings
//! ERROR src/zcl_b.clas.abap:42:7 E003 Statement is not terminated by a period. Fix: end the statement with a period. The file was not changed.
//! CHANGE src/zcl_a.clas.abap
//! NOTE 4 statements without grammar keep their own line breaks (W003); no action needed.
//! NEXT: fix the errors above (those files were not changed), then run origami again.
//! ```

use super::{FileReport, Run};
use origami_core::{Code, Reported, Severity, Status};
use std::io::Write;

/// What an agent can do about a diagnostic.
fn hint(code: Code) -> &'static str {
    match code {
        Code::E001 => "Fix: close the literal, string template or block comment.",
        Code::E002 => "Fix: balance the brackets.",
        Code::E003 => "Fix: end the statement with a period.",
        Code::E004 => "Fix: match the block statements (e.g. IF … ENDIF).",
        Code::E005 => "Fix: save the file as UTF-8.",
        Code::E010 => "Fix: pass --language or use an abapGit file name.",
        Code::E011 => "Not a supported file type; skip it.",
        Code::E020 => "Fix the configuration (origami.toml).",
        Code::E021 => "Fix the command line (see origami --help).",
        Code::E030 => "Check that the file exists and is readable.",
        Code::E031 => "Check that the file is writable.",
        Code::W001 => "The unit was kept as written; no action needed.",
        Code::W002 => "Kept as written (255-character limit); no action needed.",
        Code::W004 => "Kept as written (nesting-depth or size limit); no action needed.",
        Code::W005 => {
            "A rewrite or warning failed its check and was dropped, so the statement was kept as written; nothing to do except report it."
        }
        Code::W006 | Code::W007 => {
            "Nothing was changed; check whether the name is needed, and mark the declaration ##NEEDED if it is unused on purpose."
        }
        Code::W101 => "Remove or fix the key in origami.toml.",
        Code::W102 => {
            "Set fix.abap_release in origami.toml to the release the code runs on, or remove the rule from fix.rules."
        }
        Code::X001 | Code::X002 => {
            "Internal error; the file was not changed. Report it with the file."
        }
        _ => "",
    }
}

fn line(prefix: &str, f: &FileReport, d: &Reported) -> String {
    let mut s = format!(
        "{prefix} {}:{}:{} {} {}",
        super::escape_controls(&f.path),
        d.range.start.line,
        d.range.start.column,
        d.code.as_str(),
        d.message.trim_end_matches('.')
    );
    s.push('.');
    let h = match d.code {
        // The value came from a flag, not from origami.toml.
        Code::E020 if f.path == "<args>" => "Fix the flag value on the command line.",
        code => hint(code),
    };
    if !h.is_empty() {
        s.push(' ');
        s.push_str(h);
    }
    if f.status == Status::Error && d.severity >= Severity::Error && !h.contains("not changed") {
        s.push_str(" The file was not changed.");
    }
    s
}

pub fn write(run: &Run, out: &mut dyn Write) -> std::io::Result<()> {
    let mut files: Vec<&FileReport> = run.files.iter().collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let sources: Vec<&&FileReport> = files
        .iter()
        .filter(|f| f.status != Status::Skipped)
        .collect();
    let changed: Vec<&str> = sources
        .iter()
        .filter(|f| f.changed)
        .map(|f| f.path.as_str())
        .collect();
    let errors = sources.iter().filter(|f| f.status == Status::Error).count();
    let all: Vec<&Reported> = files.iter().flat_map(|f| &f.diagnostics).collect();
    let w003 = all.iter().filter(|d| d.code == Code::W003).count();
    let warnings = all
        .iter()
        .filter(|d| d.severity == Severity::Warning && d.code != Code::W003)
        .count();
    // A single source formatted without findings (an editor or agent piping
    // through stdin): nothing to say, as in the human format.
    if sources.len() <= 1 && !run.check && all.is_empty() {
        return Ok(());
    }
    let verb = if run.check {
        "would change"
    } else {
        "formatted"
    };
    let n = sources.len();
    writeln!(
        out,
        "origami: {n} {}, {} {verb}, {errors} with errors, {warnings} warnings",
        if n == 1 { "file" } else { "files" },
        changed.len()
    )?;
    let mut left = run.max_diagnostics;
    for f in &files {
        for d in f.diagnostics.iter().filter(|d| d.code != Code::W003) {
            if left == 0 {
                break;
            }
            left -= 1;
            let prefix = if d.severity >= Severity::Error {
                "ERROR"
            } else {
                "WARN"
            };
            writeln!(out, "{}", line(prefix, f, d))?;
        }
        if f.changed && f.status != Status::Error {
            writeln!(
                out,
                "{} {}",
                if run.check { "CHANGE" } else { "FORMATTED" },
                super::escape_controls(&f.path)
            )?;
        }
    }
    if w003 > 0 {
        writeln!(
            out,
            "NOTE {w003} statements without grammar keep their own line breaks (W003); no action needed."
        )?;
    }
    let next = if errors > 0 {
        format!(
            "NEXT: fix the errors above (those files were not changed), then run {} again.",
            if run.fix { "`origami fix`" } else { "origami" }
        )
    } else if run.check && !changed.is_empty() {
        let shown: Vec<String> = changed
            .iter()
            .take(10)
            .map(|p| super::shell_quote(p).into_owned())
            .collect();
        let more = if changed.len() > 10 { " …" } else { "" };
        // A name with control characters is shown escaped, not runnable.
        format!(
            "NEXT: run `origami {}{}{more}` to apply the {}.",
            if run.fix { "fix " } else { "" },
            super::escape_controls(&shown.join(" ")),
            if run.fix {
                "rewrites and the formatting"
            } else {
                "formatting"
            }
        )
    } else {
        "NEXT: nothing to do.".to_string()
    };
    writeln!(out, "{next}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(fix: bool, diagnostics: Vec<Reported>) -> String {
        let files = [FileReport {
            path: "z.prog.abap".into(),
            language: None,
            changed: true,
            status: Status::Formatted,
            diagnostics,
            source: None,
        }];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: true,
            fix,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn w005_has_a_hint_and_the_next_step_names_the_command() {
        let w005 = Reported::at_start(Code::W005, "ABAP-FIX-001 failed F.3; kept as written");
        let text = render(true, vec![w005]);
        assert!(
            text.contains(
                "WARN z.prog.abap:1:1 W005 ABAP-FIX-001 failed F.3; kept as written. \
                 A rewrite or warning failed its check and was dropped, so the statement \
                 was kept as written; nothing to do except report it.\n"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "NEXT: run `origami fix z.prog.abap` to apply the rewrites and the formatting."
            ),
            "{text}"
        );
        let text = render(false, Vec::new());
        assert!(
            text.contains("NEXT: run `origami z.prog.abap` to apply the formatting."),
            "{text}"
        );
    }

    #[test]
    fn w005_is_a_warning_line_at_its_start() {
        let files = [super::super::file_with_w005()];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: true,
            fix: true,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.starts_with(
                "origami: 1 file, 1 would change, 0 with errors, 1 warnings\n\
                 WARN src/z.prog.abap:3:1 W005 ABAP-FIX-001 failed F.3; kept as written. A rewrite or warning failed"
            ),
            "{text}"
        );
        assert!(text.contains("\nCHANGE src/z.prog.abap\n"), "{text}");
    }

    /// A finding of a warning rule is a warning line with its hint; the file
    /// does not change, so there is nothing to apply.
    #[test]
    fn w006_and_w007_are_warning_lines_with_a_hint() {
        let files = [super::super::file_with_findings()];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: true,
            fix: true,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let hint = "Nothing was changed; check whether the name is needed, and mark the \
                    declaration ##NEEDED if it is unused on purpose.";
        assert_eq!(
            text,
            format!(
                "origami: 1 file, 0 would change, 0 with errors, 2 warnings\n\
                 WARN src/zcl_a.clas.abap:4:21 W006 ABAP-FIX-043: parameter `IV_ID` is never used in method `GET`. {hint}\n\
                 WARN src/zcl_a.clas.abap:9:10 W007 ABAP-FIX-044: variable `LV_COUNT` is never used. {hint}\n\
                 NEXT: nothing to do.\n"
            )
        );
    }

    #[test]
    fn the_next_step_after_errors_names_the_command() {
        let error = Reported::at_start(Code::E003, "Statement is not terminated by a period");
        let files = [FileReport {
            status: Status::Error,
            changed: false,
            diagnostics: vec![error],
            ..super::super::file_with_w005()
        }];
        for (fix, command) in [(true, "`origami fix`"), (false, "origami")] {
            let run = Run {
                files: &files,
                max_diagnostics: 200,
                check: false,
                fix,
            };
            let mut out = Vec::new();
            write(&run, &mut out).unwrap();
            let text = String::from_utf8(out).unwrap();
            let next = format!(
                "NEXT: fix the errors above (those files were not changed), then run {command} again.\n"
            );
            assert!(text.ends_with(&next), "{text}");
        }
    }
}
