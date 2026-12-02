//! SARIF 2.1.0 output, one rule per diagnostic code.

use super::Run;
use origami_core::{Code, Severity};
use serde_json::{Value, json};
use std::io::Write;

/// `path` as a URI reference (RFC 3986): forward slashes, everything but
/// unreserved characters and `/` percent-encoded, a Windows drive as a
/// `file:` URI. `None` for a pseudo-path such as `<stdin>`.
fn uri(path: &str) -> Option<String> {
    if path.starts_with('<') && path.ends_with('>') {
        return None;
    }
    let path = path.replace('\\', "/");
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let mut out = String::from(if drive { "file:///" } else { "" });
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/')
            || (drive && i == 1)
        {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    Some(out)
}

pub fn write(run: &Run, out: &mut dyn Write) -> std::io::Result<()> {
    let (files, _) = run.capped();
    let rules: Vec<Value> = Code::all()
        .iter()
        .map(|c| json!({ "id": c.as_str() }))
        .collect();
    let mut results = Vec::new();
    for (f, diags) in files {
        for d in diags {
            let level = match d.severity {
                Severity::Info => "note",
                Severity::Warning => "warning",
                Severity::Error | Severity::Internal => "error",
            };
            let mut result = json!({
                "ruleId": d.code.as_str(),
                "level": level,
                "message": { "text": d.message },
            });
            // A pseudo-path (`<args>`, `<stdin>`, `<internal>`) names no file.
            if let Some(uri) = uri(&f.path) {
                result["locations"] = json!([{
                    "physicalLocation": {
                        "artifactLocation": { "uri": uri },
                        "region": {
                            "startLine": d.range.start.line,
                            "startColumn": d.range.start.column,
                            "endLine": d.range.end.line,
                            "endColumn": d.range.end.column
                        }
                    }
                }]);
            }
            results.push(result);
        }
    }
    let doc = json!({
        "version": "2.1.0",
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "runs": [{
            "tool": { "driver": {
                "name": "origami",
                "version": env!("CARGO_PKG_VERSION"),
                "rules": rules
            }},
            "results": results
        }]
    });
    serde_json::to_writer(&mut *out, &doc)?;
    writeln!(out)
}

#[cfg(test)]
mod tests {
    use super::{Run, Value, uri, write};

    #[test]
    fn uri_encodes_per_rfc_3986() {
        assert_eq!(
            uri("src/zcl_a.clas.abap").as_deref(),
            Some("src/zcl_a.clas.abap")
        );
        assert_eq!(
            uri("my dir/ä#1.abap").as_deref(),
            Some("my%20dir/%C3%A4%231.abap")
        );
        assert_eq!(uri("src\\a.abap").as_deref(), Some("src/a.abap"));
        assert_eq!(
            uri("C:\\p\\a b.abap").as_deref(),
            Some("file:///C:/p/a%20b.abap")
        );
        assert_eq!(uri("/tmp/a:b"), Some("/tmp/a%3Ab".into()));
        for pseudo in ["<args>", "<stdin>", "<internal>"] {
            assert_eq!(uri(pseudo), None);
        }
    }

    #[test]
    fn w005_is_a_warning_at_its_region() {
        let files = [super::super::file_with_w005()];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: true,
            fix: true,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        let driver = &doc["runs"][0]["tool"]["driver"];
        assert!(
            driver["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == "W005")
        );
        let r = &doc["runs"][0]["results"][0];
        assert_eq!(r["ruleId"], "W005");
        assert_eq!(r["level"], "warning");
        assert_eq!(
            r["message"]["text"],
            "ABAP-FIX-001 failed F.3; kept as written"
        );
        let loc = &r["locations"][0]["physicalLocation"];
        assert_eq!(loc["artifactLocation"]["uri"], "src/z.prog.abap");
        assert_eq!(loc["region"]["startLine"], 3);
        assert_eq!(loc["region"]["endColumn"], 20);
    }

    #[test]
    fn w006_and_w007_are_rules_and_warnings_at_their_token() {
        let files = [super::super::file_with_findings()];
        let run = Run {
            files: &files,
            max_diagnostics: 200,
            check: false,
            fix: true,
        };
        let mut out = Vec::new();
        write(&run, &mut out).unwrap();
        let doc: Value = serde_json::from_slice(&out).unwrap();
        let rules = doc["runs"][0]["tool"]["driver"]["rules"]
            .as_array()
            .unwrap();
        for code in ["W006", "W007"] {
            assert!(rules.iter().any(|r| r["id"] == code), "{code}");
        }
        let results = doc["runs"][0]["results"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["ruleId"], "W006");
        assert_eq!(results[1]["ruleId"], "W007");
        for r in results {
            assert_eq!(r["level"], "warning");
        }
        let region = &results[0]["locations"][0]["physicalLocation"]["region"];
        assert_eq!(region["startLine"], 4);
        assert_eq!(region["startColumn"], 21);
        assert_eq!(region["endColumn"], 26);
        assert_eq!(
            results[1]["message"]["text"],
            "ABAP-FIX-044: variable `LV_COUNT` is never used"
        );
    }
}
