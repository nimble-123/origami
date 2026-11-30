//! JSON diagnostics, schema version 1 (`schemas/diagnostics.v1.json`).

use super::Run;
use origami_core::{Edition, Reported};
use serde::Serialize;
use std::io::Write;

#[derive(Serialize)]
struct Doc<'a> {
    schema: u32,
    version: &'static str,
    style_edition: &'static str,
    truncated: bool,
    files: Vec<File<'a>>,
}

#[derive(Serialize)]
struct File<'a> {
    path: &'a str,
    language: Option<&'static str>,
    changed: bool,
    status: origami_core::Status,
    diagnostics: &'a [Reported],
}

pub fn write(run: &Run, out: &mut dyn Write) -> std::io::Result<()> {
    let (files, truncated) = run.capped();
    let doc = Doc {
        schema: 1,
        version: env!("CARGO_PKG_VERSION"),
        style_edition: Edition::E2026.as_str(),
        truncated,
        files: files
            .into_iter()
            .map(|(f, diagnostics)| File {
                path: &f.path,
                language: f.language.map(|l| l.as_str()),
                changed: f.changed,
                status: f.status,
                diagnostics,
            })
            .collect(),
    };
    serde_json::to_writer(&mut *out, &doc)?;
    writeln!(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w005_is_a_warning_with_its_range() {
        let files = [super::super::file_with_w005()];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: true,
            fix: true,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let d = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d["code"], "W005");
        assert_eq!(d["severity"], "warning");
        assert_eq!(d["message"], "ABAP-FIX-001 failed F.3; kept as written");
        assert_eq!(d["range"]["start"]["line"], 3);
        assert_eq!(d["range"]["end"]["column"], 20);
        assert_eq!(doc["files"][0]["status"], "formatted");
    }
}
