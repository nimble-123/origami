//! CLI integration tests. M0: the printer runs in identity mode, so "would
//! change" is exercised through files that need no change and through errors.

use assert_cmd::Command;
use std::fs;
use std::path::Path;

const CLASS: &str = "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\nENDCLASS.\n";

fn origami() -> Command {
    let mut c = Command::cargo_bin("origami").unwrap();
    // The default diagnostics format depends on the environment.
    c.env_remove("CLAUDECODE")
        .env_remove("ORIGAMI_DIAGNOSTICS")
        .env_remove("CLICOLOR_FORCE");
    c
}

fn dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir(d.path().join(".git")).unwrap();
    d
}

fn write(d: &Path, name: &str, text: &str) {
    if let Some(parent) = Path::new(name).parent() {
        fs::create_dir_all(d.join(parent)).unwrap();
    }
    fs::write(d.join(name), text).unwrap();
}

fn json_of(stderr: &[u8]) -> serde_json::Value {
    serde_json::from_slice(stderr).expect("stderr is one JSON document")
}

fn validate(doc: &serde_json::Value) {
    let schema_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/diagnostics.v1.json");
    let schema: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(schema_path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator.iter_errors(doc).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "schema errors: {errors:?}");
}

#[test]
fn unchanged_files_exit_0_and_are_not_rewritten() {
    let d = dir();
    write(d.path(), "src/zcl_a.clas.abap", CLASS);
    let file = d.path().join("src/zcl_a.clas.abap");
    let before = fs::metadata(&file).unwrap().modified().unwrap();
    origami().current_dir(d.path()).assert().code(0);
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
}

#[test]
fn structural_error_exits_2_and_leaves_file() {
    let d = dir();
    write(d.path(), "z.prog.abap", "IF x = 1.\n");
    origami()
        .current_dir(d.path())
        .arg("z.prog.abap")
        .assert()
        .code(2);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        "IF x = 1.\n"
    );
}

#[test]
fn unsupported_explicit_file_is_e011_exit_3() {
    let d = dir();
    write(d.path(), "zcl_a.clas.xml", "<xml/>");
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json", "zcl_a.clas.xml"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E011"
    );
}

#[test]
fn unsupported_files_in_directories_are_skipped() {
    let d = dir();
    write(d.path(), "src/zcl_a.clas.xml", "<xml/>");
    write(d.path(), "src/zcl_a.clas.abap", CLASS);
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(json_of(&out.stderr)["files"].as_array().unwrap().len(), 1);
}

#[test]
fn exit_code_aggregation_prefers_higher_rank() {
    let d = dir();
    write(d.path(), "ok.clas.abap", CLASS);
    write(d.path(), "bad.prog.abap", "ENDIF.\n");
    write(d.path(), "x.clas.xml", "");
    // E004 (2) and E011 (3): 3 wins.
    origami()
        .current_dir(d.path())
        .args(["ok.clas.abap", "bad.prog.abap", "x.clas.xml"])
        .assert()
        .code(3);
}

#[test]
fn json_output_matches_schema() {
    let d = dir();
    write(d.path(), "ok.clas.abap", CLASS);
    write(d.path(), "bad.prog.abap", "x = 'abc\n.");
    write(
        d.path(),
        "z.ddls.asddls",
        "define view entity Z as select from t { a }\n",
    );
    let out = origami()
        .current_dir(d.path())
        .args(["--check", "--diagnostics", "json"])
        .output()
        .unwrap();
    let doc = json_of(&out.stderr);
    validate(&doc);
    assert_eq!(doc["files"].as_array().unwrap().len(), 3);
    assert!(out.stdout.is_empty());
}

#[test]
fn max_diagnostics_sets_truncated() {
    let d = dir();
    write(d.path(), "a.prog.abap", "ENDIF.\n");
    write(d.path(), "b.prog.abap", "ENDIF.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json", "--max-diagnostics", "1"])
        .output()
        .unwrap();
    let doc = json_of(&out.stderr);
    validate(&doc);
    assert_eq!(doc["truncated"], true);
}

#[test]
fn stdin_success_writes_stdout() {
    origami()
        .args(["--stdin", "--language", "abap"])
        .write_stdin(CLASS)
        .assert()
        .code(0)
        .stdout(CLASS);
}

#[test]
fn stdin_error_leaves_stdout_empty() {
    origami()
        .args(["--stdin", "--language", "abap"])
        .write_stdin("IF x = 1.\n")
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn stdin_check_writes_nothing_to_stdout() {
    origami()
        .args(["--stdin", "--check", "--language", "abap"])
        .write_stdin(CLASS)
        .assert()
        .code(0)
        .stdout("");
}

#[test]
fn stdin_filepath_implies_stdin_and_sniffs_unknown_names() {
    origami()
        .args(["--stdin-filepath", "document.acds"])
        .write_stdin("annotate entity X with { a; }")
        .assert()
        .code(0)
        .stdout("annotate entity X with { a; }");
    origami()
        .args(["--stdin-filepath", "whatever.txt"])
        .write_stdin("define service Z { expose X; }")
        .assert()
        .code(0);
}

#[test]
fn stdin_undetectable_is_e010() {
    let out = origami()
        .args(["--stdin", "--diagnostics", "json"])
        .write_stdin("hello")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E010"
    );
}

#[test]
fn crlf_bom_and_permissions_are_preserved() {
    let d = dir();
    let content = "\u{feff}CLASS lcl DEFINITION.\r\nENDCLASS.\r\n";
    write(d.path(), "a.clas.abap", content);
    origami().current_dir(d.path()).assert().code(0);
    assert_eq!(
        fs::read_to_string(d.path().join("a.clas.abap")).unwrap(),
        content
    );
}

#[test]
fn config_discovery_and_flag_precedence() {
    let d = dir();
    write(d.path(), "origami.toml", "line_width = 300\n");
    write(d.path(), "src/a.clas.abap", CLASS);
    // Invalid config value aborts with E020 / exit 3.
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E020"
    );
    // A flag overrides the file.
    origami()
        .current_dir(d.path())
        .args(["--line-width", "100"])
        .assert()
        .code(0);
    // --no-config ignores it.
    origami()
        .current_dir(d.path())
        .arg("--no-config")
        .assert()
        .code(0);
}

#[test]
fn discovery_walks_above_a_relative_working_directory() {
    let d = dir();
    write(d.path(), "origami.toml", "line_width = 300\n");
    write(d.path(), "src/a.clas.abap", CLASS);
    // From the project root and from below it, the same file is found.
    for (cwd, file) in [(".", "src/a.clas.abap"), ("src", "a.clas.abap")] {
        origami()
            .current_dir(d.path().join(cwd))
            .arg(file)
            .assert()
            .code(3);
    }
    // Also through `..`.
    write(d.path(), "other/b.clas.abap", CLASS);
    origami()
        .current_dir(d.path().join("src"))
        .arg("../other/b.clas.abap")
        .assert()
        .code(3);
}

#[test]
fn discovery_stops_at_git_root() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "origami.toml", "line_width = 300\n");
    let inner = outer.path().join("repo");
    fs::create_dir_all(inner.join(".git")).unwrap();
    write(&inner, "a.clas.abap", CLASS);
    origami().current_dir(&inner).assert().code(0);
}

#[test]
fn explicit_config_file() {
    let d = dir();
    write(d.path(), "other.toml", "indent_width = 0\n");
    write(d.path(), "a.clas.abap", CLASS);
    origami()
        .current_dir(d.path())
        .args(["--config", "other.toml"])
        .assert()
        .code(3);
}

#[test]
fn required_version_mismatch_is_e020() {
    let d = dir();
    write(d.path(), "origami.toml", "required_version = \">=99\"\n");
    write(d.path(), "a.clas.abap", CLASS);
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E020"
    );
}

#[test]
fn unknown_key_is_w101_and_strict_exits_5() {
    let d = dir();
    write(
        d.path(),
        "origami.toml",
        "colour = \"blue\"\n[abap]\nkeyword_case = \"lower\"\n",
    );
    write(d.path(), "a.clas.abap", CLASS);
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let doc = json_of(&out.stderr);
    validate(&doc);
    assert_eq!(doc["files"][0]["diagnostics"][0]["code"], "W101");
    origami()
        .current_dir(d.path())
        .arg("--strict")
        .assert()
        .code(5);
}

#[test]
fn style_is_read_from_config_and_flag() {
    let d = dir();
    write(d.path(), "origami.toml", "style = \"compact\"\n");
    write(d.path(), "a.clas.abap", CLASS);
    origami().current_dir(d.path()).assert().code(0);
    origami()
        .current_dir(d.path())
        .args(["--style", "aligned"])
        .assert()
        .code(0);
    write(d.path(), "origami.toml", "style = \"cleaner\"\n");
    origami().current_dir(d.path()).assert().code(0);
    origami()
        .current_dir(d.path())
        .args(["--style", "cleaner", "--check"])
        .assert()
        .code(0);
    write(d.path(), "origami.toml", "style = \"wide\"\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E020"
    );
}

#[test]
fn origamiignore_is_honored() {
    let d = dir();
    write(d.path(), ".origamiignore", "generated/\n");
    write(d.path(), "generated/bad.prog.abap", "ENDIF.\n");
    write(d.path(), "src/a.clas.abap", CLASS);
    origami().current_dir(d.path()).assert().code(0);
}

#[test]
fn output_is_independent_of_thread_count() {
    let d = dir();
    for k in 0..20 {
        write(d.path(), &format!("src/z{k}.clas.abap"), CLASS);
        write(d.path(), &format!("src/e{k}.prog.abap"), "ENDIF.\n");
    }
    let run = |j: &str| {
        origami()
            .current_dir(d.path())
            .args(["--check", "--diagnostics", "json", "-j", j])
            .output()
            .unwrap()
    };
    assert_eq!(run("1").stderr, run("8").stderr);
}

#[test]
fn version_json() {
    let out = origami().args(["--version", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["json_schema"], 1);
    assert_eq!(v["satisfies_required_version"], serde_json::Value::Null);
    assert_eq!(v["layout_revision"], origami_core::LAYOUT_REVISION);
    assert_eq!(v["satisfies_layout_revision"], serde_json::Value::Null);

    let d = dir();
    write(
        d.path(),
        "origami.toml",
        "required_version = \">=0.1, <2\"\n",
    );
    let out = origami()
        .current_dir(d.path())
        .args(["--version", "--json", "--config", "origami.toml"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["satisfies_required_version"], true);
}

#[test]
fn layout_revision_pins_the_output() {
    let d = dir();
    let here = origami_core::LAYOUT_REVISION;
    write(d.path(), "a.prog.abap", "REPORT zdemo.\n");
    for (revision, satisfied) in [(here, true), (here + 1, false), (here - 1, false)] {
        write(
            d.path(),
            "origami.toml",
            &format!("layout_revision = {revision}\n"),
        );
        let out = origami()
            .current_dir(d.path())
            .args(["--version", "--json", "--config", "origami.toml"])
            .output()
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(v["required_layout_revision"], revision);
        assert_eq!(v["satisfies_layout_revision"], satisfied);
        let run = origami()
            .current_dir(d.path())
            .args(["--check", "."])
            .output()
            .unwrap();
        if satisfied {
            assert_eq!(run.status.code(), Some(0));
        } else {
            assert_eq!(run.status.code(), Some(3));
            let err = String::from_utf8_lossy(&run.stderr);
            assert!(err.contains("E020"), "{err}");
            assert!(
                err.contains(&format!("requires layout revision {revision}")),
                "{err}"
            );
        }
    }
    write(d.path(), "origami.toml", "layout_revision = \"11\"\n");
    origami()
        .current_dir(d.path())
        .args(["--check", "."])
        .assert()
        .code(3);
}

#[test]
fn usage_errors_exit_3() {
    origami().arg("--bogus").assert().code(3);
    origami()
        .args(["--language", "cobol", "."])
        .assert()
        .code(3);
    origami()
        .args(["--stdin", "somefile.abap"])
        .write_stdin("")
        .assert()
        .code(3);
}

#[test]
fn sarif_output_is_json() {
    let d = dir();
    write(d.path(), "bad.prog.abap", "ENDIF.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "sarif"])
        .output()
        .unwrap();
    let doc = json_of(&out.stderr);
    assert_eq!(doc["version"], "2.1.0");
    assert_eq!(doc["runs"][0]["results"][0]["ruleId"], "E004");
}

#[cfg(unix)]
#[test]
fn writing_through_a_symlink_keeps_the_link_and_formats_the_target() {
    let d = dir();
    write(d.path(), "real/a.prog.abap", "lv_a   =   1.\n");
    let link = d.path().join("link.prog.abap");
    std::os::unix::fs::symlink("real/a.prog.abap", &link).unwrap();
    origami()
        .current_dir(d.path())
        .arg("link.prog.abap")
        .assert()
        .code(0);
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_to_string(d.path().join("real/a.prog.abap")).unwrap(),
        "lv_a = 1.\n"
    );
}

#[cfg(unix)]
#[test]
fn a_read_only_file_is_not_replaced_and_reports_e031() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir();
    write(d.path(), "a.prog.abap", "lv_a   =   1.\n");
    let file = d.path().join("a.prog.abap");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    // Root can write a 0444 file, so there is nothing to test as root.
    if fs::OpenOptions::new().write(true).open(&file).is_ok() {
        return;
    }
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "json", "a.prog.abap"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E031"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "lv_a   =   1.\n");
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o444
    );
}

/// Runs origami with stdout closed before it writes (like `| head -c1`) and
/// returns its exit code and stderr.
#[cfg(unix)]
fn run_with_closed_stdout(args: &[&str], stdin: &str) -> (Option<i32>, String) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_origami"))
        .args(args)
        .env_remove("CLAUDECODE")
        .env_remove("ORIGAMI_DIAGNOSTICS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let mut input = child.stdin.take().unwrap();
    let _ = input.write_all(stdin.as_bytes());
    drop(input);
    let out = child.wait_with_output().unwrap();
    (out.status.code(), String::from_utf8(out.stderr).unwrap())
}

#[cfg(unix)]
#[test]
fn a_closed_stdout_is_not_an_internal_error() {
    let (code, err) = run_with_closed_stdout(&["--version"], "");
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let (code, err) = run_with_closed_stdout(&["--version", "--json"], "");
    assert_eq!((code, err.as_str()), (Some(0), ""));
    // The diff of a changed source goes to stdout, the verdict is exit 1.
    let (code, err) = run_with_closed_stdout(
        &["--check", "--diff", "--stdin", "--language", "abap"],
        "lv_a   =   1.\n",
    );
    assert_eq!(code, Some(1), "{err}");
    assert!(!err.contains("X002"), "{err}");
    let (code, err) = run_with_closed_stdout(
        &["--review", "--stdin", "--language", "abap"],
        "lv_a   =   1.\n",
    );
    assert_eq!(code, Some(1), "{err}");
    assert!(!err.contains("X002"), "{err}");
}

#[test]
fn sarif_uris_are_percent_encoded_and_pseudo_paths_have_no_location() {
    let d = dir();
    write(d.path(), "my dir/bad#1.prog.abap", "ENDIF.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "sarif"])
        .output()
        .unwrap();
    let doc = json_of(&out.stderr);
    let loc = &doc["runs"][0]["results"][0]["locations"][0]["physicalLocation"];
    assert_eq!(loc["artifactLocation"]["uri"], "my%20dir/bad%231.prog.abap");
    // A usage error belongs to no file.
    let out = origami()
        .current_dir(d.path())
        .args(["--diagnostics", "sarif", "--lines", "x", "my dir"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let result = &json_of(&out.stderr)["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "E021");
    assert!(result.get("locations").is_none(), "{result}");
}

// Unix quoting; on Windows the paths have backslashes and double quotes.
#[cfg(unix)]
#[test]
fn agent_next_command_quotes_paths() {
    let d = dir();
    write(d.path(), "my dir/a.prog.abap", "lv_a   =   1.\n");
    write(d.path(), "b.prog.abap", "lv_b   =   2.\n");
    write(d.path(), "it's.prog.abap", "lv_c   =   3.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--check", "--diagnostics", "agent"])
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    let next = err.lines().last().unwrap();
    // Sorted by path, so the order is fixed.
    assert_eq!(
        next,
        "NEXT: run `origami b.prog.abap 'it'\\''s.prog.abap' 'my dir/a.prog.abap'` to apply the formatting."
    );
}

#[cfg(unix)]
#[test]
fn file_names_with_control_characters_are_escaped_in_text_output() {
    let d = dir();
    write(d.path(), "a\x1b[31m.prog.abap", "lv_a   =   1.\n");
    for format in ["human", "agent"] {
        let out = origami()
            .current_dir(d.path())
            .args(["--check", "--diagnostics", format])
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(!err.contains('\x1b'), "{format}: {err:?}");
        assert!(err.contains("a\\x1b[31m.prog.abap"), "{format}: {err:?}");
    }
}

#[test]
fn check_diff_prints_a_unified_diff_to_stdout() {
    let d = dir();
    write(d.path(), "z.prog.abap", "lv_a   =   1.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--check", "--diff"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let diff = String::from_utf8(out.stdout).unwrap();
    assert!(diff.contains("--- a/z.prog.abap"), "{diff}");
    assert!(diff.contains("-lv_a   =   1."), "{diff}");
    assert!(diff.contains("+lv_a = 1."), "{diff}");
    // Nothing was written.
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn write_mode_rewrites_changed_files() {
    let d = dir();
    write(d.path(), "z.prog.abap", "lv_a   =   1.\n");
    origami().current_dir(d.path()).assert().code(0);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        "lv_a = 1.\n"
    );
}

#[test]
fn lines_formats_only_touched_statements() {
    let input = "lv_a   =   1.\nlv_b   =   2.\nlv_c   =   3.\n";
    let out = origami()
        .args([
            "--no-config",
            "--stdin-filepath",
            "z.prog.abap",
            "--lines",
            "2:2",
        ])
        .write_stdin(input)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "lv_a   =   1.\nlv_b = 2.\nlv_c   =   3.\n"
    );
}

#[test]
fn lines_rejects_bad_ranges_and_directories() {
    origami()
        .args([
            "--no-config",
            "--stdin-filepath",
            "z.prog.abap",
            "--lines",
            "3:1",
        ])
        .write_stdin("x = 1.\n")
        .assert()
        .code(3);
    let d = dir();
    origami()
        .current_dir(d.path())
        .args(["--lines", "1:1", "."])
        .assert()
        .code(3);
}

#[test]
fn changed_formats_changed_lines_and_untracked_files() {
    let d = dir();
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
            .args(args)
            .current_dir(d.path())
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q"]);
    write(d.path(), "z.prog.abap", "lv_a   =   1.\nlv_b   =   2.\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "init"]);
    write(d.path(), "z.prog.abap", "lv_a   =   1.\nlv_b   =   3.\n");
    write(d.path(), "y.prog.abap", "lv_c   =   4.\n");
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--changed"])
        .assert()
        .code(0);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        "lv_a   =   1.\nlv_b = 3.\n"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("y.prog.abap")).unwrap(),
        "lv_c = 4.\n"
    );
}

#[test]
fn changed_outside_git_is_a_usage_error() {
    let d = dir();
    origami()
        .current_dir(d.path())
        .env("GIT_CEILING_DIRECTORIES", d.path())
        .args(["--no-config", "--changed"])
        .assert()
        .code(3);
}

#[test]
fn mcp_server_formats_source() {
    let session = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"format","arguments":{"source":"x   =   1.\n","filename":"z.prog.abap"}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"format","arguments":{"source":"x = 1\n","filename":"z.prog.abap"}}}"#,
    ]
    .join("\n");
    let out = origami()
        .arg("--mcp")
        .write_stdin(session)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let replies: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    // The notification gets no reply.
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 4);
    assert_eq!(replies[2]["result"]["content"][0]["text"], "x = 1.\n");
    assert_eq!(replies[2]["result"]["isError"], false);
    assert_eq!(replies[3]["result"]["isError"], true);
    assert_eq!(
        replies[3]["result"]["structuredContent"]["diagnostics"][0]["code"],
        "E003"
    );
}

#[test]
fn mcp_instructions_say_that_only_the_fix_tools_change_code() {
    let d = dir();
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}"#;
    let replies = mcp_session(d.path(), &[], &[init.to_string()]);
    let text = replies[0]["result"]["instructions"].as_str().unwrap();
    assert!(text.starts_with("Formatter for ABAP and the CDS family: layout only by default"));
    assert!(
        text.contains(
            "The experimental tools `fix` and `fix_files` additionally apply opt-in rewrite rules \
             that change code, not only layout; `format` and `format_files` never change anything \
             but layout."
        ),
        "{text}"
    );
}

fn project() -> tempfile::TempDir {
    let d = dir();
    write(
        d.path(),
        "src/zcl_ok.clas.abap",
        "CLASS zcl_ok DEFINITION.\nENDCLASS.\n",
    );
    write(d.path(), "src/zcl_a.clas.abap", "lv_a   =   1.\n");
    write(d.path(), "src/zcl_b.prog.abap", "lv_x = ( 1 .\n");
    d
}

#[test]
fn human_output_lists_files_with_a_code_frame_and_a_summary() {
    let d = project();
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--check", "src"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    // Paths use the platform separator; compare with `/`.
    let err = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    assert!(
        !err.contains('\x1b'),
        "no colors when stderr is not a terminal"
    );
    assert!(err.contains("✎ src/zcl_a.clas.abap  would change"), "{err}");
    assert!(
        err.contains("✗ src/zcl_b.prog.abap  not formatted, left unchanged"),
        "{err}"
    );
    assert!(err.contains("1 │ lv_x = ( 1 ."), "{err}");
    assert!(
        err.contains("✓ 1 unchanged · ✎ 1 would change · ✗ 1 error  (3 files)"),
        "{err}"
    );
}

#[test]
fn colors_can_be_forced_and_disabled() {
    let d = project();
    let run = |env: (&str, &str)| {
        let out = origami()
            .current_dir(d.path())
            .env(env.0, env.1)
            .args(["--no-config", "--check", "src"])
            .output()
            .unwrap();
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(run(("CLICOLOR_FORCE", "1")).contains("\x1b[31m"));
    assert!(!run(("NO_COLOR", "1")).contains('\x1b'));
}

#[test]
fn agent_output_is_compact_with_hints_and_next_step() {
    let d = project();
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--check", "--diagnostics", "agent", "src"])
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines[0],
        "origami: 3 files, 1 would change, 1 with errors, 0 warnings"
    );
    assert!(lines.contains(&"CHANGE src/zcl_a.clas.abap"), "{err}");
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("ERROR src/zcl_b.prog.abap:1:")
                && l.contains("Fix: balance the brackets.")
                && l.ends_with("The file was not changed.")),
        "{err}"
    );
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("NEXT: fix the errors above"),
        "{err}"
    );
}

#[test]
fn agent_output_is_the_default_for_claude_code_and_can_be_overridden() {
    let d = project();
    let run = |envs: &[(&str, &str)], args: &[&str]| {
        let mut c = origami();
        c.current_dir(d.path());
        for (k, v) in envs {
            c.env(k, v);
        }
        let out = c
            .args(["--no-config", "--check"])
            .args(args)
            .arg("src")
            .output()
            .unwrap();
        String::from_utf8(out.stderr).unwrap().replace('\\', "/")
    };
    assert!(run(&[("CLAUDECODE", "1")], &[]).starts_with("origami: 3 files"));
    assert!(run(&[("ORIGAMI_DIAGNOSTICS", "agent")], &[]).starts_with("origami: 3 files"));
    assert!(run(&[("CLAUDECODE", "1")], &["--diagnostics", "human"]).contains("✎ src/zcl_a"));
}

#[test]
fn code_frame_escapes_control_characters() {
    let out = origami()
        .args([
            "--no-config",
            "--stdin-filepath",
            "z.prog.abap",
            "--diagnostics",
            "human",
        ])
        .write_stdin("lv_x = ( '\x1b[31mred' .\n")
        .output()
        .unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(!err.contains('\x1b'), "{err}");
    assert!(err.contains("\\x1b[31mred"), "{err}");
}

#[test]
fn changed_takes_the_next_argument_as_revision() {
    let d = dir();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
                .args(args)
                .current_dir(d.path())
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    git(&["init", "-q"]);
    write(d.path(), "src/z.prog.abap", "lv_a   =   1.\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "init"]);
    git(&["branch", "base"]);
    write(d.path(), "src/z.prog.abap", "lv_a   =   2.\n");
    // `base` is the revision, `src` the path.
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--changed", "base", "src"])
        .assert()
        .code(0);
    assert_eq!(
        fs::read_to_string(d.path().join("src/z.prog.abap")).unwrap(),
        "lv_a = 2.\n"
    );
}

#[test]
fn review_shows_changes_with_line_numbers_and_notes() {
    let d = dir();
    let src = "lv_a = 1. lv_b   =   2.\n";
    write(d.path(), "z.prog.abap", src);
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--review", "z.prog.abap"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let view = String::from_utf8(out.stdout).unwrap();
    assert!(
        view.starts_with("z.prog.abap  (1 change, 1 note)\n"),
        "{view}"
    );
    assert!(
        view.contains("1   │-lv_a = 1.[- -]lv_b[-   -]=[-   -]2.\n"),
        "{view}"
    );
    assert!(view.contains("  2 │+lv_b{+ +}={+ +}2.\n"), "{view}");
    assert!(
        view.contains("↳ ABAP-STMT-001: each statement on its own line"),
        "{view}"
    );
    assert!(
        !view.contains('\x1b'),
        "escape sequences without a terminal"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        src
    );
}

#[test]
fn review_of_a_formatted_file_prints_nothing() {
    let d = dir();
    write(d.path(), "z.prog.abap", "lv_a = 1.\n");
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--review", "z.prog.abap"])
        .assert()
        .code(0)
        .stdout("");
}

#[test]
fn review_with_a_structural_error_exits_2_without_a_view() {
    let d = dir();
    write(d.path(), "z.prog.abap", "lv_a   =   1\n");
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--review", "z.prog.abap"])
        .assert()
        .code(2)
        .stdout("");
}

#[test]
fn review_conflicts_with_diff_and_write() {
    for extra in ["--diff", "--write"] {
        origami()
            .args(["--review", extra, "x.prog.abap"])
            .assert()
            .code(3);
    }
}

#[test]
fn review_in_stdin_mode_prints_the_view_not_the_text() {
    let out = origami()
        .args(["--no-config", "--review", "--stdin-filepath", "z.prog.abap"])
        .write_stdin("lv_a   =   1.\n")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let view = String::from_utf8(out.stdout).unwrap();
    assert!(
        view.starts_with("z.prog.abap  (1 change, 0 notes)\n"),
        "{view}"
    );
    assert!(!view.contains("\nlv_a = 1.\n"), "{view}");
}

#[test]
fn review_escapes_control_characters() {
    let d = dir();
    write(d.path(), "z.prog.abap", "lv_x  =  `\x1b[31m\u{202e}`.\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--review", "z.prog.abap"])
        .output()
        .unwrap();
    let view = String::from_utf8(out.stdout).unwrap();
    assert!(view.contains(r"`\x1b[31m\u{202e}`"), "{view}");
    assert!(
        !view.contains('\x1b') && !view.contains('\u{202e}'),
        "{view}"
    );
}

#[test]
fn review_with_changed_shows_only_changed_lines() {
    let d = dir();
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
            .args(args)
            .current_dir(d.path())
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["init", "-q"]);
    write(
        d.path(),
        "z.prog.abap",
        "lv_a   =   1.\nlv_x = 0.\nlv_y = 0.\nlv_z = 0.\nlv_b   =   2.\n",
    );
    git(&["add", "."]);
    git(&["commit", "-qm", "init"]);
    write(
        d.path(),
        "z.prog.abap",
        "lv_a   =   1.\nlv_x = 0.\nlv_y = 0.\nlv_z = 0.\nlv_b = 3. lv_c   =   4.\n",
    );
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--review", "--changed=HEAD"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let view = String::from_utf8(out.stdout).unwrap();
    assert!(!view.contains("lv_a"), "{view}");
    assert!(view.contains("│+lv_c{+ +}={+ +}4.\n"), "{view}");
    assert!(view.contains("↳ ABAP-STMT-001"), "{view}");
}

#[test]
fn mcp_format_files_stays_below_the_working_directory() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "outside.prog.abap", "lv_a   =   1.\n");
    let d = outer.path().join("project");
    fs::create_dir_all(d.join(".git")).unwrap();
    write(&d, "src/z.prog.abap", "lv_b   =   2.\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        outer.path().join("outside.prog.abap"),
        d.join("src/link.prog.abap"),
    )
    .unwrap();
    let call = |id: u32, args: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"format_files","arguments":{args}}}}}"#
        )
    };
    let session = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}"#.to_string(),
        call(2, r#"{"paths":["../outside.prog.abap"],"write":true}"#),
        call(
            3,
            &serde_json::json!({
                "paths": [outer.path().join("outside.prog.abap")],
                "write": true
            })
            .to_string(),
        ),
        call(4, r#"{"paths":["src/../../outside.prog.abap"],"write":true}"#),
        call(5, r#"{"paths":["src/link.prog.abap"],"write":true}"#),
        call(6, r#"{"paths":["src"],"write":true}"#),
    ]
    .join("\n");
    let out = origami()
        .current_dir(&d)
        .arg("--mcp")
        .write_stdin(session)
        .output()
        .unwrap();
    let replies: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    for r in &replies[1..4] {
        assert_eq!(r["result"]["isError"], true, "{r}");
    }
    // A symbolic link to a file outside is refused when named; a directory
    // walk does not follow it.
    #[cfg(unix)]
    assert_eq!(replies[4]["result"]["isError"], true, "{}", replies[4]);
    assert_eq!(replies[5]["result"]["isError"], false, "{}", replies[5]);
    assert_eq!(
        replies[5]["result"]["structuredContent"]["changed"], 1,
        "{}",
        replies[5]
    );
    assert_eq!(
        fs::read_to_string(outer.path().join("outside.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
    assert_eq!(
        fs::read_to_string(d.join("src/z.prog.abap")).unwrap(),
        "lv_b = 2.\n"
    );
}

#[test]
fn usage_errors_follow_the_diagnostics_format() {
    let out = origami()
        .args(["--diagnostics", "json", "--bogus"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let doc = json_of(&out.stderr);
    validate(&doc);
    assert_eq!(doc["files"][0]["path"], "<args>");
    assert_eq!(doc["files"][0]["diagnostics"][0]["code"], "E021");
    let msg = doc["files"][0]["diagnostics"][0]["message"]
        .as_str()
        .unwrap();
    assert!(msg.contains("--bogus"), "{msg}");
    // From the environment.
    let out = origami()
        .env("ORIGAMI_DIAGNOSTICS", "json")
        .args(["--line-width", "abc"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        json_of(&out.stderr)["files"][0]["diagnostics"][0]["code"],
        "E021"
    );
    // Human output stays clap's own.
    let out = origami().arg("--bogus").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("Usage:"));
}

#[test]
fn bad_option_flags_name_the_flag() {
    let d = dir();
    write(d.path(), "origami.toml", "line_width = 100\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--stdin", "--language", "abap", "--line-width", "10"])
        .args(["--diagnostics", "agent"])
        .write_stdin("REPORT z.\n")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("ERROR <args>:1:1 E020 --line-width 10"),
        "{err}"
    );
    assert!(
        err.contains("Fix the flag value on the command line."),
        "{err}"
    );
    assert!(!err.contains("origami.toml"), "{err}");
}

#[test]
fn toml_errors_are_reported_where_they_are() {
    let d = dir();
    write(d.path(), "origami.toml", "line_width = 100\n\nfoo = [\n");
    let out = origami()
        .current_dir(d.path())
        .args(["--stdin", "--language", "abap", "--diagnostics", "json"])
        .write_stdin("REPORT z.\n")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let doc = json_of(&out.stderr);
    validate(&doc);
    let d0 = &doc["files"][0]["diagnostics"][0];
    assert_eq!(d0["code"], "E020");
    assert_eq!(d0["range"]["start"]["line"], 3);
    assert_eq!(d0["range"]["start"]["column"], 8);
}

#[test]
fn invalid_utf8_is_reported_at_the_first_bad_byte() {
    let out = origami()
        .args(["--stdin", "--language", "abap", "--diagnostics", "json"])
        .write_stdin(&b"\xEF\xBB\xBFREPORT z.\r\nWRITE '\xC3\xA4\xFF'.\n"[..])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let doc = json_of(&out.stderr);
    validate(&doc);
    let d0 = &doc["files"][0]["diagnostics"][0];
    assert_eq!(d0["code"], "E005");
    // Line 2, after `WRITE 'ä`; the offset counts LF line breaks, no BOM.
    assert_eq!(d0["range"]["start"]["line"], 2);
    assert_eq!(d0["range"]["start"]["column"], 9);
    assert_eq!(d0["range"]["start"]["offset"], 19);
}

/// Runs `origami --mcp` on the messages and returns the replies.
fn mcp_session(cwd: &Path, env: &[(&str, &str)], messages: &[String]) -> Vec<serde_json::Value> {
    let mut cmd = origami();
    cmd.current_dir(cwd).arg("--mcp");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .write_stdin(messages.join("\n"))
        .timeout(std::time::Duration::from_secs(60))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn tool_call(id: u32, name: &str, arguments: serde_json::Value) -> String {
    serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}})
    .to_string()
}

#[test]
fn mcp_rejects_bad_line_ranges() {
    let d = dir();
    let call = |id, lines| {
        tool_call(
            id,
            "format",
            serde_json::json!({"source": "x   =   1.\n", "language": "abap", "lines": lines}),
        )
    };
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            call(
                1,
                serde_json::json!([[4_294_967_297_u64, 4_294_967_298_u64]]),
            ),
            call(2, serde_json::json!([[0, 1]])),
            call(3, serde_json::json!([[2, 1]])),
            call(4, serde_json::json!([[1, 1]])),
        ],
    );
    for r in &replies[..3] {
        assert_eq!(r["error"]["code"], -32602, "{r}");
    }
    assert_eq!(replies[3]["result"]["content"][0]["text"], "x = 1.\n");
}

#[test]
fn mcp_rejects_wrongly_typed_arguments() {
    let d = dir();
    write(d.path(), "a.prog.abap", "lv_a   =   1.\n");
    let bad = [
        (
            "format_files",
            serde_json::json!({"paths": "a.prog.abap", "write": true}),
        ),
        (
            "format_files",
            serde_json::json!({"paths": [1], "write": true}),
        ),
        (
            "format_files",
            serde_json::json!({"changed": 5, "write": true}),
        ),
        ("format_files", serde_json::json!({"write": "true"})),
        ("format_files", serde_json::json!({"write": 1})),
        ("format_files", serde_json::json!("write")),
        ("format", serde_json::json!({"source": 5})),
        (
            "format",
            serde_json::json!({"source": "x = 1.", "filename": 3}),
        ),
        (
            "format",
            serde_json::json!({"source": "x = 1.", "language": ["abap"]}),
        ),
        (
            "format",
            serde_json::json!({"source": "x = 1.", "lines": "1:2"}),
        ),
    ];
    let messages: Vec<String> = bad
        .iter()
        .enumerate()
        .map(|(i, (tool, args))| tool_call(i as u32 + 1, tool, args.clone()))
        .collect();
    let replies = mcp_session(d.path(), &[], &messages);
    for ((tool, args), r) in bad.iter().zip(&replies) {
        assert_eq!(r["error"]["code"], -32602, "{tool} {args}: {r}");
    }
    assert_eq!(
        fs::read_to_string(d.path().join("a.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn mcp_lists_the_fix_tools_with_their_annotations() {
    let d = dir();
    let replies = mcp_session(
        d.path(),
        &[],
        &[r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.to_string()],
    );
    let tools = replies[0]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["format", "format_files", "fix", "fix_files"]);
    let tool = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap();
    // The annotations match those of the format tools.
    for (fix, format) in [("fix", "format"), ("fix_files", "format_files")] {
        assert_eq!(tool(fix)["annotations"], tool(format)["annotations"]);
        assert_eq!(tool(fix)["inputSchema"]["type"], "object");
        let rules = &tool(fix)["inputSchema"]["properties"]["rules"];
        assert_eq!(rules["type"], "array");
        assert_eq!(rules["items"]["type"], "string");
    }
    assert_eq!(tool("fix")["annotations"]["readOnlyHint"], true);
    assert_eq!(tool("fix_files")["annotations"]["readOnlyHint"], false);
    assert_eq!(tool("fix_files")["annotations"]["destructiveHint"], true);
    assert_eq!(tool("fix")["inputSchema"]["required"][0], "source");
    for name in ["fix", "fix_files"] {
        let text = tool(name)["description"].as_str().unwrap();
        for phrase in [
            "Experimental",
            "changes code, not only layout",
            "verified against the rule's specification",
            "Rules are opt-in",
        ] {
            assert!(text.contains(phrase), "{name}: {phrase}");
        }
    }
    // The format tools take no rules.
    for name in ["format", "format_files"] {
        assert!(
            tool(name)["inputSchema"]["properties"]
                .get("rules")
                .is_none()
        );
    }
}

#[test]
fn mcp_fix_without_rules_formats_like_format() {
    let d = dir();
    let source = "lv_a   =   1.\nIF a  = b.\n  lv_c = 2.\nENDIF.\n";
    let args = |s: &str| serde_json::json!({"source": s, "filename": "z.prog.abap"});
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "format", args(source)),
            tool_call(2, "fix", args(source)),
            tool_call(
                3,
                "fix",
                serde_json::json!({"source": source, "filename": "z.prog.abap", "rules": []}),
            ),
            tool_call(4, "fix", args("x = 1\n")),
            tool_call(5, "format", args("x = 1\n")),
        ],
    );
    let format = &replies[0]["result"]["structuredContent"];
    for r in &replies[1..3] {
        let s = &r["result"]["structuredContent"];
        assert_eq!(r["result"]["isError"], false, "{r}");
        for key in ["source", "changed", "status", "diagnostics"] {
            assert_eq!(s[key], format[key], "{key}: {r}");
        }
        // The text is the source, then the summary.
        assert_eq!(r["result"]["content"][0]["text"], format["source"]);
        assert_eq!(s["rules"], serde_json::json!([]));
        assert_eq!(s["rewrites"], serde_json::json!([]));
        let summary = s["summary"].as_str().unwrap();
        assert!(summary.starts_with("No rule was enabled"), "{summary}");
        assert_eq!(r["result"]["content"][1]["text"], summary);
    }
    // The format tool has no fix fields.
    for key in ["rules", "rewrites", "summary"] {
        assert!(format.get(key).is_none(), "{key}");
    }
    assert_eq!(replies[0]["result"]["content"].as_array().unwrap().len(), 1);
    // A structural error is the error of `format`.
    let (fix, format) = (&replies[3]["result"], &replies[4]["result"]);
    assert_eq!(fix["isError"], true);
    assert_eq!(fix["structuredContent"], format["structuredContent"]);
    assert_eq!(
        fix["content"][0]["text"],
        format["content"][0]["text"]
            .as_str()
            .unwrap()
            .replace("format", "fix")
    );
}

#[test]
fn mcp_fix_rejects_unknown_rules_and_wrongly_typed_arguments() {
    let d = dir();
    write(d.path(), "a.prog.abap", "lv_a   =   1.\n");
    let bad = [
        (
            "fix",
            serde_json::json!({"source": "x = 1.", "rules": ["ABAP-FIX-999"]}),
        ),
        (
            "fix_files",
            serde_json::json!({"rules": ["ABAP-FIX-999"], "write": true}),
        ),
        (
            "fix",
            serde_json::json!({"source": "x = 1.", "rules": "ABAP-FIX-001"}),
        ),
        ("fix", serde_json::json!({"source": "x = 1.", "rules": [1]})),
        ("fix", serde_json::json!({"source": "x = 1.", "rules": {}})),
        (
            "fix_files",
            serde_json::json!({"rules": "ABAP-FIX-001", "write": true}),
        ),
        (
            "fix_files",
            serde_json::json!({"rules": [null], "write": true}),
        ),
        ("fix", serde_json::json!({"source": 5})),
        (
            "fix",
            serde_json::json!({"source": "x = 1.", "filename": 3}),
        ),
        (
            "fix",
            serde_json::json!({"source": "x = 1.", "language": ["abap"]}),
        ),
        (
            "fix_files",
            serde_json::json!({"paths": "a.prog.abap", "write": true}),
        ),
        (
            "fix_files",
            serde_json::json!({"paths": [1], "write": true}),
        ),
        ("fix_files", serde_json::json!({"write": "true"})),
        ("fix_files", serde_json::json!("write")),
        // `origami fix` has no --lines and no --changed either.
        (
            "fix",
            serde_json::json!({"source": "x = 1.", "lines": [[1, 1]]}),
        ),
        (
            "fix_files",
            serde_json::json!({"changed": "HEAD", "write": true}),
        ),
    ];
    let messages: Vec<String> = bad
        .iter()
        .enumerate()
        .map(|(i, (tool, args))| tool_call(i as u32 + 1, tool, args.clone()))
        .collect();
    let replies = mcp_session(d.path(), &[], &messages);
    for ((tool, args), r) in bad.iter().zip(&replies) {
        assert_eq!(r["error"]["code"], -32602, "{tool} {args}: {r}");
    }
    // The message names the argument and the ID, and the known IDs.
    let message = replies[0]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("Unknown rule `ABAP-FIX-999` in `rules`"),
        "{message}"
    );
    assert!(
        message.contains("known rules: ABAP-FIX-") || message.contains("this version has no rules"),
        "{message}"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("a.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn mcp_fix_reads_the_fix_section_of_the_config_and_format_does_not() {
    let d = dir();
    write(
        d.path(),
        "origami.toml",
        "[fix]\nrules = [\"ABAP-FIX-999\"]\n",
    );
    write(d.path(), "a.prog.abap", "lv_a   =   1.\n");
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(
                1,
                "format",
                serde_json::json!({"source": "x   =   1.\n", "language": "abap"}),
            ),
            tool_call(
                2,
                "fix",
                serde_json::json!({"source": "x   =   1.\n", "language": "abap"}),
            ),
            tool_call(3, "format_files", serde_json::json!({})),
            tool_call(4, "fix_files", serde_json::json!({"write": true})),
        ],
    );
    assert_eq!(replies[0]["result"]["isError"], false);
    assert_eq!(replies[2]["result"]["isError"], false);
    // A configuration error, as on the command line: nothing is done.
    for r in [&replies[1], &replies[3]] {
        assert_eq!(r["result"]["isError"], true, "{r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("Unknown rule `ABAP-FIX-999` in `fix.rules`"),
            "{text}"
        );
    }
    assert_eq!(
        fs::read_to_string(d.path().join("a.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn mcp_fix_files_formats_without_rules_and_honours_the_paths() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "outside.prog.abap", "lv_a   =   1.\n");
    let d = outer.path().join("project");
    fs::create_dir_all(d.join(".git")).unwrap();
    write(&d, "src/z.prog.abap", "lv_b   =   2.\n");
    write(&d, "src/y.prog.abap", "lv_c   =   3.\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        outer.path().join("outside.prog.abap"),
        d.join("src/link.prog.abap"),
    )
    .unwrap();
    let replies = mcp_session(
        &d,
        &[],
        &[
            tool_call(
                1,
                "fix_files",
                serde_json::json!({"paths": ["../outside.prog.abap"], "write": true}),
            ),
            tool_call(
                2,
                "fix_files",
                serde_json::json!({"paths": [outer.path().join("outside.prog.abap")], "write": true}),
            ),
            tool_call(
                3,
                "fix_files",
                serde_json::json!({"paths": ["src/../../outside.prog.abap"], "write": true}),
            ),
            tool_call(
                4,
                "fix_files",
                serde_json::json!({"paths": ["src/link.prog.abap"], "write": true}),
            ),
            tool_call(
                5,
                "fix_files",
                serde_json::json!({"paths": ["src/y.prog.abap", "src/z.prog.abap"]}),
            ),
            tool_call(
                6,
                "format_files",
                serde_json::json!({"paths": ["src/y.prog.abap", "src/z.prog.abap"]}),
            ),
            tool_call(
                7,
                "fix_files",
                serde_json::json!({"paths": ["src/z.prog.abap"], "write": true}),
            ),
        ],
    );
    for r in &replies[..3] {
        assert_eq!(r["result"]["isError"], true, "{r}");
        assert!(
            r["result"]["structuredContent"]["outside"].is_array(),
            "{r}"
        );
    }
    #[cfg(unix)]
    assert_eq!(replies[3]["result"]["isError"], true, "{}", replies[3]);
    // Without write: the files, diffs and counts of `format_files`, plus the
    // fix fields.
    let (fix, format) = (&replies[4]["result"], &replies[5]["result"]);
    assert_eq!(fix["isError"], false, "{fix}");
    let (fs_, ff) = (&fix["structuredContent"], &format["structuredContent"]);
    assert_eq!(fs_["changed"], 2);
    assert_eq!(fs_["written"], false);
    assert_eq!(fs_["rules"], serde_json::json!([]));
    assert_eq!(fs_["rewrites"], 0);
    assert!(
        fs_["summary"]
            .as_str()
            .unwrap()
            .starts_with("No rule was enabled")
    );
    let (fix_files, format_files) = (fs_["files"].as_array().unwrap(), ff["files"].as_array());
    assert_eq!(fix_files.len(), 2);
    for (a, b) in fix_files.iter().zip(format_files.unwrap()) {
        assert_eq!(a["rewrites"], serde_json::json!([]));
        let mut a = a.clone();
        a.as_object_mut().unwrap().remove("rewrites");
        assert_eq!(&a, b);
    }
    let text = fix["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("2 file(s) processed, 2 would change, 0 with errors\nNo rule was enabled"),
        "{text}"
    );
    // The rest of the text (the diffs) is that of `format_files`.
    let rest = |t: &str| t.split_once('\n').unwrap().1.to_string();
    assert_eq!(
        rest(&rest(text)),
        rest(format["content"][0]["text"].as_str().unwrap())
    );
    // With write: only the named file.
    assert_eq!(replies[6]["result"]["structuredContent"]["written"], true);
    assert_eq!(
        fs::read_to_string(d.join("src/z.prog.abap")).unwrap(),
        "lv_b = 2.\n"
    );
    assert_eq!(
        fs::read_to_string(d.join("src/y.prog.abap")).unwrap(),
        "lv_c   =   3.\n"
    );
    assert_eq!(
        fs::read_to_string(outer.path().join("outside.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn mcp_fix_files_caps_the_result_like_format_files() {
    let d = dir();
    let source: String = (0..100).map(|i| format!("lv_{i}   =   {i}.\n")).collect();
    for i in 0..40 {
        write(d.path(), &format!("src/z{i:02}.prog.abap"), &source);
    }
    let replies = mcp_session(
        d.path(),
        &[],
        &[tool_call(
            1,
            "fix_files",
            serde_json::json!({"paths": ["src"]}),
        )],
    );
    let r = &replies[0]["result"];
    let s = &r["structuredContent"];
    assert_eq!(s["changed"], 40);
    assert_eq!(s["truncated"], true);
    let files = s["files"].as_array().unwrap();
    assert_eq!(files.len() + s["omitted"].as_u64().unwrap() as usize, 40);
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("call fix_files again with `paths`"), "{text}");
    assert!(replies[0].to_string().len() < 160 * 1024);
}

/// A `fix_files` call that writes is held like a `format_files` one, and its
/// timeout names `fix_files`.
#[cfg(unix)]
#[test]
fn mcp_does_not_overlap_fix_files_writes_with_a_call_that_is_still_running() {
    let d = dir();
    blocking_fifo(d.path());
    write(d.path(), "b.prog.abap", "lv_a   =   1.\n");
    let call = |id, path: &str| {
        tool_call(
            id,
            "fix_files",
            serde_json::json!({"paths": [path], "write": true}),
        )
    };
    let replies = mcp_session(
        d.path(),
        &[("ORIGAMI_MCP_TIMEOUT", "0.3")],
        &[call(1, "z.prog.abap"), call(2, "b.prog.abap")],
    );
    assert_eq!(replies[0]["error"]["code"], -32001, "{}", replies[0]);
    let message = replies[0]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("call fix_files without write"),
        "{message}"
    );
    assert_eq!(replies[1]["error"]["code"], -32002, "{}", replies[1]);
    assert_eq!(
        fs::read_to_string(d.path().join("b.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

#[test]
fn mcp_rejects_too_long_messages_and_keeps_serving() {
    let d = dir();
    let big = tool_call(
        7,
        "format",
        serde_json::json!({"source": "x".repeat(17 * 1024 * 1024)}),
    );
    let ping = r#"{"jsonrpc":"2.0","id":8,"method":"ping"}"#.to_string();
    let replies = mcp_session(d.path(), &[], &[big, ping]);
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["id"], 7);
    assert_eq!(replies[0]["error"]["code"], -32600);
    assert!(
        replies[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("16 MiB")
    );
    assert_eq!(replies[1]["id"], 8);
}

#[test]
fn mcp_tool_calls_time_out() {
    let d = dir();
    let replies = mcp_session(
        d.path(),
        &[("ORIGAMI_MCP_TIMEOUT", "0")],
        &[tool_call(
            1,
            "format",
            serde_json::json!({"source": "x = 1.\n"}),
        )],
    );
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["error"]["code"], -32001, "{}", replies[0]);
}

/// A call that blocks on a named pipe: cancelled, or timed out, while the
/// server keeps answering.
#[cfg(unix)]
#[test]
fn mcp_blocked_calls_can_be_cancelled_and_time_out() {
    let d = dir();
    let fifo = d.path().join("z.prog.abap");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let blocked = |id| {
        tool_call(
            id,
            "format_files",
            serde_json::json!({"paths": ["z.prog.abap"]}),
        )
    };
    let ping = |id: u32| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"ping"}}"#);
    let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#;
    // Cancelled: no reply for it.
    let replies = mcp_session(d.path(), &[], &[blocked(1), cancel.to_string(), ping(2)]);
    assert_eq!(replies.len(), 1, "{replies:?}");
    assert_eq!(replies[0]["id"], 2);
    // Timed out: an error, after the ping that came in meanwhile.
    let replies = mcp_session(
        d.path(),
        &[("ORIGAMI_MCP_TIMEOUT", "0.3")],
        &[blocked(1), ping(2)],
    );
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert_eq!(replies[0]["id"], 2);
    assert_eq!(replies[1]["id"], 1);
    assert_eq!(replies[1]["error"]["code"], -32001);
}

/// A named pipe `z.prog.abap` that blocks whoever reads it.
#[cfg(unix)]
fn blocking_fifo(d: &Path) {
    assert!(
        std::process::Command::new("mkfifo")
            .arg(d.join("z.prog.abap"))
            .status()
            .unwrap()
            .success()
    );
}

/// A call that missed its deadline may still be running. No second call
/// that writes starts before it has stopped: it is refused instead.
#[cfg(unix)]
#[test]
fn mcp_does_not_overlap_writes_with_a_call_that_is_still_running() {
    let d = dir();
    blocking_fifo(d.path());
    write(d.path(), "b.prog.abap", "lv_a   =   1.\n");
    let call = |id, path: &str| {
        tool_call(
            id,
            "format_files",
            serde_json::json!({"paths": [path], "write": true}),
        )
    };
    let replies = mcp_session(
        d.path(),
        &[("ORIGAMI_MCP_TIMEOUT", "0.3")],
        &[call(1, "z.prog.abap"), call(2, "b.prog.abap")],
    );
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["error"]["code"], -32001, "{}", replies[0]);
    assert_eq!(replies[1]["id"], 2);
    assert_eq!(replies[1]["error"]["code"], -32002, "{}", replies[1]);
    assert_eq!(
        fs::read_to_string(d.path().join("b.prog.abap")).unwrap(),
        "lv_a   =   1.\n"
    );
}

/// A read-only call is not held up by a read-only call that is still stuck.
#[cfg(unix)]
#[test]
fn mcp_serves_reads_while_a_stuck_read_lingers() {
    let d = dir();
    blocking_fifo(d.path());
    let replies = mcp_session(
        d.path(),
        &[("ORIGAMI_MCP_TIMEOUT", "0.3")],
        &[
            tool_call(
                1,
                "format_files",
                serde_json::json!({"paths": ["z.prog.abap"]}),
            ),
            tool_call(
                2,
                "format",
                serde_json::json!({"source": "x   =   1.\n", "language": "abap"}),
            ),
        ],
    );
    assert_eq!(replies[0]["error"]["code"], -32001, "{}", replies[0]);
    assert_eq!(replies[1]["result"]["content"][0]["text"], "x = 1.\n");
}

#[cfg(unix)]
#[test]
fn mcp_bounds_the_queue_of_waiting_calls() {
    let d = dir();
    blocking_fifo(d.path());
    let mut messages = vec![tool_call(
        1,
        "format_files",
        serde_json::json!({"paths": ["z.prog.abap"]}),
    )];
    for id in 2..=30 {
        messages.push(tool_call(
            id,
            "format",
            serde_json::json!({"source": "x = 1.\n", "language": "abap"}),
        ));
    }
    let replies = mcp_session(d.path(), &[("ORIGAMI_MCP_TIMEOUT", "1")], &messages);
    assert_eq!(replies.len(), 30);
    let refused = replies
        .iter()
        .filter(|r| r["error"]["code"] == -32002)
        .count();
    assert!((1..29).contains(&refused), "{refused} refused");
    // The refusal comes at once, before the first call's deadline.
    assert_eq!(replies[0]["error"]["code"], -32002, "{}", replies[0]);
    assert!(
        replies
            .iter()
            .any(|r| r["id"] == 1 && r["error"]["code"] == -32001)
    );
}

#[test]
fn mcp_format_files_caps_the_result() {
    let d = dir();
    // 40 files with a diff of about 4 KB each: more than the budget.
    let source: String = (0..100).map(|i| format!("lv_{i}   =   {i}.\n")).collect();
    for i in 0..40 {
        write(d.path(), &format!("src/z{i:02}.prog.abap"), &source);
    }
    let replies = mcp_session(
        d.path(),
        &[],
        &[tool_call(
            1,
            "format_files",
            serde_json::json!({"paths": ["src"]}),
        )],
    );
    let r = &replies[0]["result"];
    let s = &r["structuredContent"];
    assert_eq!(s["changed"], 40);
    assert_eq!(s["truncated"], true);
    let files = s["files"].as_array().unwrap();
    assert_eq!(files.len() + s["omitted"].as_u64().unwrap() as usize, 40);
    assert!(files[0].get("diff").is_some());
    assert_eq!(files.last().unwrap()["diff_omitted"], true);
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("40 file(s) processed, 40 would change"),
        "{text}"
    );
    assert!(
        text.contains("call format_files again with `paths`"),
        "{text}"
    );
    assert!(replies[0].to_string().len() < 160 * 1024);
}

/// A temporary git work tree with one commit of `files`.
fn git_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q"]);
    for (name, text) in files {
        write(d.path(), name, text);
    }
    git(d.path(), &["add", "."]);
    git(d.path(), &["commit", "-qm", "init", "--allow-empty"]);
    d
}

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

#[test]
fn changed_rejects_a_revision_that_looks_like_an_option() {
    let d = git_repo(&[("z.prog.abap", "lv_a = 1.\n")]);
    let outside = tempfile::tempdir().unwrap();
    let victim = outside.path().join("victim.txt");
    origami()
        .current_dir(d.path())
        .args([
            "--no-config",
            &format!("--changed=--output={}", victim.display()),
        ])
        .assert()
        .code(3);
    assert!(!victim.exists(), "git wrote {}", victim.display());
    // An unknown revision is a usage error too, with a short message.
    let out = origami()
        .current_dir(d.path())
        .args(["--no-config", "--changed=nonexistent"])
        .assert()
        .code(3);
    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("nonexistent"), "{err}");
    assert!(err.lines().count() < 10, "{err}");
}

/// Names git quotes, writes with a trailing tab, or leaves alone.
#[cfg(unix)]
const AWKWARD_NAMES: &[&str] = &[
    "plain.prog.abap",
    "with space.prog.abap",
    "quo\"te.prog.abap",
    "back\\slash.prog.abap",
    "tab\tname.prog.abap",
    "umlaut_ä.prog.abap",
    "sub dir/inner.prog.abap",
];

/// `--changed` finds every changed and untracked file whatever git's diff
/// settings and the file names are.
#[cfg(unix)]
fn changed_formats_awkward_files(config: &[&str]) {
    let files: Vec<(&str, &str)> = AWKWARD_NAMES.iter().map(|n| (*n, "lv_a = 1.\n")).collect();
    let d = git_repo(&files);
    for kv in config.chunks(2) {
        git(d.path(), &["config", kv[0], kv[1]]);
    }
    for n in AWKWARD_NAMES {
        write(d.path(), n, "lv_a   =   2.\n");
    }
    write(d.path(), "new file \"x\".prog.abap", "lv_b   =   3.\n");
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--changed"])
        .assert()
        .code(0);
    for n in AWKWARD_NAMES {
        assert_eq!(
            fs::read_to_string(d.path().join(n)).unwrap(),
            "lv_a = 2.\n",
            "{n:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(d.path().join("new file \"x\".prog.abap")).unwrap(),
        "lv_b = 3.\n"
    );
}

#[cfg(unix)]
#[test]
fn changed_handles_awkward_file_names() {
    changed_formats_awkward_files(&[]);
}

#[cfg(unix)]
#[test]
fn changed_ignores_the_diff_prefix_settings() {
    changed_formats_awkward_files(&["diff.noprefix", "true"]);
    changed_formats_awkward_files(&["diff.mnemonicPrefix", "true"]);
}

#[test]
fn changed_honors_the_ignore_rules_of_a_directory_walk() {
    let d = git_repo(&[
        (".origamiignore", "generated/\n"),
        ("generated/a.prog.abap", "lv_a = 1.\n"),
        ("src/b.prog.abap", "lv_b = 1.\n"),
        ("src/skip.prog.abap", "lv_c = 1.\n"),
    ]);
    write(d.path(), "src/.origamiignore", "skip.prog.abap\n");
    for f in [
        "generated/a.prog.abap",
        "src/b.prog.abap",
        "src/skip.prog.abap",
    ] {
        write(d.path(), f, "lv_a   =   2.\n");
    }
    write(d.path(), "generated/new.prog.abap", "lv_a   =   3.\n");
    origami()
        .current_dir(d.path())
        .args(["--no-config", "--changed"])
        .assert()
        .code(0);
    let read = |f: &str| fs::read_to_string(d.path().join(f)).unwrap();
    assert_eq!(read("src/b.prog.abap"), "lv_a = 2.\n");
    assert_eq!(read("generated/a.prog.abap"), "lv_a   =   2.\n");
    assert_eq!(read("generated/new.prog.abap"), "lv_a   =   3.\n");
    assert_eq!(read("src/skip.prog.abap"), "lv_a   =   2.\n");
}

#[test]
fn changed_outside_git_says_so_in_one_line() {
    let d = tempfile::tempdir().unwrap();
    let out = origami()
        .current_dir(d.path())
        .env("GIT_CEILING_DIRECTORIES", d.path().parent().unwrap())
        .args(["--no-config", "--changed"])
        .assert()
        .code(3);
    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("not inside a git work tree"), "{err}");
    assert!(err.lines().count() < 10, "{err}");
}

#[test]
fn mcp_changed_rejects_a_revision_that_looks_like_an_option() {
    let d = git_repo(&[("z.prog.abap", "lv_a = 1.\n")]);
    let outside = tempfile::tempdir().unwrap();
    let victim = outside.path().join("victim.txt");
    let replies = mcp_session(
        d.path(),
        &[],
        &[tool_call(
            1,
            "format_files",
            serde_json::json!({"changed": format!("--output={}", victim.display())}),
        )],
    );
    assert_eq!(replies[0]["result"]["isError"], true, "{}", replies[0]);
    assert!(!victim.exists(), "git wrote {}", victim.display());
}

// ---- origami fix ------------------------------------------------------------

const UNFORMATTED: &str = "lv_a = 1. lv_b   =   2.\n";

/// Runs `origami [fix] --stdin-filepath z.prog.abap …` and returns exit code,
/// stdout and stderr.
fn stdin_run(fix: bool, extra: &[&str], stdin: &str) -> (Option<i32>, String, String) {
    let mut c = origami();
    if fix {
        c.arg("fix");
    }
    let out = c
        .args(["--stdin-filepath", "z.prog.abap"])
        .args(extra)
        .write_stdin(stdin)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// `origami fix --diagnostics json` on a formatted file with this config:
/// the exit code and the document.
fn fix_diagnostics(d: &Path, config: &str, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    write(d, "origami.toml", config);
    write(d, "z.prog.abap", "lv_a = 1.\n");
    let out = origami()
        .current_dir(d)
        .arg("fix")
        .args(["--diagnostics", "json"])
        .args(args)
        .output()
        .unwrap();
    let doc = json_of(&out.stderr);
    validate(&doc);
    (out.status.code(), doc)
}

#[test]
fn fix_is_the_subcommand_only_as_the_first_argument() {
    let d = dir();
    // `origami fix --lines` is rejected; in `origami --lines 1:1 fix`, `fix`
    // is a path, which is no file.
    let out = origami()
        .current_dir(d.path())
        .args(["fix", "--lines", "1:1", "--no-config", "--stdin"])
        .write_stdin("x.\n")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("does not support --lines"), "{err}");
    let out = origami()
        .current_dir(d.path())
        .args(["--lines", "1:1", "fix"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("exactly one file"), "{err}");
}

#[test]
fn a_directory_named_fix_is_written_with_a_dot_slash() {
    let d = dir();
    write(d.path(), "fix/z.prog.abap", UNFORMATTED);
    // As a path, `fix` is a directory, as it always was: after the options
    // or after `--`, and written `./fix` anywhere.
    for args in [
        &["--check", "./fix"][..],
        &["./fix", "--check"],
        &["--check", "fix"],
        &["--check", "--", "fix"],
    ] {
        let out = origami()
            .current_dir(d.path())
            .args(["--no-config", "--diagnostics", "json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let doc = json_of(&out.stderr);
        let path = doc["files"][0]["path"].as_str().unwrap().replace('\\', "/");
        assert_eq!(path, "fix/z.prog.abap", "{args:?}");
    }
    // As the first argument it is the subcommand, which walks the working
    // directory when it has no path.
    let out = origami()
        .current_dir(d.path())
        .args(["fix", "--no-config", "--check", "--diagnostics", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let doc = json_of(&out.stderr);
    let path = doc["files"][0]["path"].as_str().unwrap().replace('\\', "/");
    assert_eq!(path, "fix/z.prog.abap");
    let out = origami()
        .current_dir(d.path())
        .args(["fix", "./fix", "--no-config", "--check"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn fix_is_listed_in_the_help_as_a_command() {
    for flag in ["--help", "-h"] {
        let out = origami().arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let help = String::from_utf8_lossy(&out.stdout);
        // The first line stays the plain command's.
        assert!(help.starts_with("Formatter for ABAP"), "{help}");
        assert!(
            help.contains("\nCommands:\n  origami fix [OPTIONS] [PATHS]..."),
            "{help}"
        );
        assert!(help.contains("docs/REWRITES.md"), "{help}");
        assert!(help.contains("--lines"), "{help}");
    }
}

#[test]
fn fix_help_says_that_it_is_the_fix_command() {
    for flag in ["--help", "-h"] {
        let out = origami().args(["fix", flag]).output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        let help = String::from_utf8_lossy(&out.stdout);
        assert!(
            help.starts_with("origami fix: rewrite ABAP and CDS code"),
            "{help}"
        );
        assert!(
            help.contains("Usage: origami fix [OPTIONS] [PATHS]..."),
            "{help}"
        );
        // The options `fix` rejects are not offered; the others are.
        assert!(
            !help.contains("--lines <") && !help.contains("--changed ["),
            "{help}"
        );
        assert!(
            help.contains("--review") && help.contains("--check"),
            "{help}"
        );
        assert!(!help.contains("Commands:"), "{help}");
    }
    let long = origami().args(["fix", "--help"]).output().unwrap();
    let long = String::from_utf8_lossy(&long.stdout);
    assert!(long.contains("rules = [\"ABAP-FIX-001\""), "{long}");
    assert!(long.contains("W005"), "{long}");
}

#[test]
fn fix_rejects_lines_and_changed() {
    let d = dir();
    write(d.path(), "z.prog.abap", UNFORMATTED);
    for flag in [&["--lines", "1:1"][..], &["--changed"][..]] {
        let out = origami()
            .current_dir(d.path())
            .arg("fix")
            .args(["--no-config", "--diagnostics", "json", "z.prog.abap"])
            .args(flag)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3), "{flag:?}");
        let doc = json_of(&out.stderr);
        validate(&doc);
        let d0 = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d0["code"], "E021", "{flag:?}");
        let msg = d0["message"].as_str().unwrap();
        assert!(msg.contains(flag[0]), "{flag:?}: {msg}");
    }
    // The same in stdin mode; the plain command still takes `--lines`.
    let (code, _, _) = stdin_run(true, &["--changed"], UNFORMATTED);
    assert_eq!(code, Some(3));
    let (code, _, _) = stdin_run(false, &["--lines", "1:1"], UNFORMATTED);
    assert_eq!(code, Some(0));
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        UNFORMATTED
    );
}

#[test]
fn fix_without_rules_formats_like_the_plain_command() {
    // No config, and a config with an empty list.
    for config in [None, Some("[fix]\nrules = []\n")] {
        let d = dir();
        if let Some(c) = config {
            write(d.path(), "origami.toml", c);
        }
        write(d.path(), "a/z.prog.abap", UNFORMATTED);
        let run = |fix: bool, args: &[&str], stdin: Option<&str>| {
            let mut c = origami();
            c.current_dir(d.path());
            if fix {
                c.arg("fix");
            }
            c.args(args);
            if let Some(s) = stdin {
                c.write_stdin(s);
            }
            let out = c.output().unwrap();
            // The only difference: a hint names the command to run.
            let err = String::from_utf8(out.stderr)
                .unwrap()
                .replace("`origami fix", "`origami");
            (out.status.code(), out.stdout, err)
        };
        for extra in [&[][..], &["--check"], &["--review"], &["--strict"]] {
            let args: Vec<&str> = ["--stdin-filepath", "z.prog.abap"]
                .into_iter()
                .chain(extra.iter().copied())
                .collect();
            let (fixed, plain) = (
                run(true, &args, Some(UNFORMATTED)),
                run(false, &args, Some(UNFORMATTED)),
            );
            assert_eq!(fixed, plain, "{config:?} {extra:?}");
        }
        // Path mode, `--check --diff` and `--review`.
        for extra in [&["--check", "--diff", "a"][..], &["--review", "a"]] {
            let (fixed, plain) = (run(true, extra, None), run(false, extra, None));
            assert_eq!(fixed.0, Some(1), "{config:?} {extra:?}");
            assert_eq!(fixed, plain, "{config:?} {extra:?}");
        }
        run(true, &["a"], None);
        assert_eq!(
            fs::read_to_string(d.path().join("a/z.prog.abap")).unwrap(),
            "lv_a = 1.\nlv_b = 2.\n"
        );
    }
}

#[test]
fn fix_with_an_unknown_rule_is_e020() {
    let d = dir();
    let (code, doc) = fix_diagnostics(
        d.path(),
        "[fix]\nrules = [\"ABAP-FIX-999\"]\n",
        &["z.prog.abap"],
    );
    assert_eq!(code, Some(3));
    let f = &doc["files"][0];
    assert!(f["path"].as_str().unwrap().ends_with("origami.toml"), "{f}");
    assert_eq!(f["diagnostics"][0]["code"], "E020");
    let msg = f["diagnostics"][0]["message"].as_str().unwrap();
    assert!(msg.contains("`ABAP-FIX-999`"), "{msg}");
    assert!(msg.contains("fix.rules"), "{msg}");
    // Also in stdin mode, where nothing is written.
    let out = origami()
        .current_dir(d.path())
        .args(["fix", "--stdin-filepath", "z.prog.abap"])
        .write_stdin("lv_a = 1.\n")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(out.stdout.is_empty());
}

#[test]
fn fix_rules_of_the_wrong_type_are_e020() {
    for (config, what) in [
        ("[fix]\nrules = \"ABAP-FIX-001\"\n", "fix.rules"),
        ("[fix]\nrules = [1]\n", "fix.rules"),
        ("[fix]\nrules = [\"ABAP-FIX-001\", 2]\n", "fix.rules"),
        ("fix = 3\n", "fix"),
    ] {
        let d = dir();
        let (code, doc) = fix_diagnostics(d.path(), config, &["z.prog.abap"]);
        assert_eq!(code, Some(3), "{config}");
        let d0 = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d0["code"], "E020", "{config}");
        let msg = d0["message"].as_str().unwrap();
        assert!(msg.contains(what), "{config}: {msg}");
        assert!(
            msg.contains("list of strings") || msg.contains("a table"),
            "{msg}"
        );
    }
}

#[test]
fn fix_abap_release_takes_two_spellings_and_anything_else_is_e020() {
    for release in ["7.54", "754", "7.02", "8.16"] {
        let d = dir();
        let config = format!("[fix]\nrules = [\"ABAP-FIX-001\"]\nabap_release = \"{release}\"\n");
        let (code, doc) = fix_diagnostics(d.path(), &config, &["--strict", "z.prog.abap"]);
        assert_eq!(code, Some(0), "{release}: {doc}");
    }
    for (value, what) in [
        (
            "\"7.5\"",
            "must be an ABAP release such as \"7.54\" or \"754\", got `7.5`",
        ),
        ("\"latest\"", "got `latest`"),
        ("7.54", "must be a string"),
    ] {
        let d = dir();
        let config = format!("[fix]\nabap_release = {value}\n");
        let (code, doc) = fix_diagnostics(d.path(), &config, &["z.prog.abap"]);
        assert_eq!(code, Some(3), "{value}");
        let d0 = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d0["code"], "E020", "{value}");
        let msg = d0["message"].as_str().unwrap();
        assert!(
            msg.contains("`fix.abap_release`") && msg.contains(what),
            "{msg}"
        );
        // The plain command does not read the section.
        origami()
            .current_dir(d.path())
            .args(["--strict", "z.prog.abap"])
            .assert()
            .code(0)
            .stderr("");
    }
}

#[test]
fn mcp_fix_takes_abap_release_next_to_rules() {
    let d = dir();
    write(d.path(), "a.prog.abap", "IF a EQ b.\nENDIF.\n");
    write(d.path(), "origami.toml", "[fix]\nabap_release = \"7.50\"\n");
    let args = |release: serde_json::Value| {
        serde_json::json!({"source": "IF a EQ b.\nENDIF.\n", "filename": "z.prog.abap",
            "rules": ["ABAP-FIX-001"], "abap_release": release})
    };
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "fix", args(serde_json::json!("7.54"))),
            tool_call(2, "fix", args(serde_json::json!("754"))),
            tool_call(
                3,
                "fix_files",
                serde_json::json!({"rules": ["ABAP-FIX-001"], "abap_release": "7.58"}),
            ),
            tool_call(4, "fix", args(serde_json::json!("7.5"))),
            tool_call(5, "fix", args(serde_json::json!(7.54))),
            tool_call(
                6,
                "fix_files",
                serde_json::json!({"abap_release": "x", "write": true}),
            ),
        ],
    );
    for r in &replies[..2] {
        let s = &r["result"]["structuredContent"];
        assert_eq!(s["source"], "IF a = b.\nENDIF.\n", "{r}");
        assert_eq!(s["summary"], "1 rewrite: ABAP-FIX-001 ×1", "{r}");
    }
    assert_eq!(replies[2]["result"]["structuredContent"]["rewrites"], 1);
    for r in &replies[3..] {
        assert_eq!(r["error"]["code"], -32602, "{r}");
    }
    let message = replies[3]["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("`abap_release` must be an ABAP release"),
        "{message}"
    );
    // Nothing was written.
    assert_eq!(
        fs::read_to_string(d.path().join("a.prog.abap")).unwrap(),
        "IF a EQ b.\nENDIF.\n"
    );
}

#[test]
fn an_unknown_key_in_the_fix_section_is_w101_for_fix_only() {
    let d = dir();
    let (code, doc) = fix_diagnostics(
        d.path(),
        "[fix]\nrules = []\ncolour = \"blue\"\n",
        &["z.prog.abap"],
    );
    assert_eq!(code, Some(0));
    let ds = &doc["files"][0]["diagnostics"];
    assert_eq!(ds[0]["code"], "W101");
    assert!(
        ds[0]["message"].as_str().unwrap().contains("`fix.colour`"),
        "{ds}"
    );
    origami()
        .current_dir(d.path())
        .args(["fix", "--strict", "z.prog.abap"])
        .assert()
        .code(5);
    // The plain command does not read the section.
    origami()
        .current_dir(d.path())
        .args(["--strict", "z.prog.abap"])
        .assert()
        .code(0)
        .stderr("");
}

#[test]
fn the_plain_command_ignores_the_fix_section() {
    for config in [
        "[fix]\nrules = []\n",
        "[fix]\nrules = [\"ABAP-FIX-001\", \"ABAP-FIX-001\"]\n",
        "[fix]\nrules = [\"NOT-A-RULE\"]\ncolour = 1\n",
        "fix = 3\n",
    ] {
        let d = dir();
        write(d.path(), "origami.toml", config);
        write(d.path(), "z.prog.abap", "lv_a = 1.\n");
        origami()
            .current_dir(d.path())
            .args(["--strict", "z.prog.abap"])
            .assert()
            .code(0)
            .stderr("");
        let out = origami()
            .current_dir(d.path())
            .args(["--strict", "--stdin-filepath", "z.prog.abap"])
            .write_stdin("lv_a = 1.\n")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{config}");
        assert!(out.stderr.is_empty(), "{config}");
    }
}

// ---- origami fix with the rewriting rules -----------------------------------

const ALL_RULES: &str = "[fix]\nrules = [\"ABAP-FIX-001\", \"ABAP-FIX-002\", \"ABAP-FIX-003\"]\n";

/// Formatted, so that only a rule changes it: ABAP-FIX-001 rewrites `EQ`.
const REWRITABLE: &str = "IF a EQ b.\nENDIF.\n";
const REWRITTEN: &str = "IF a = b.\nENDIF.\n";

/// One rewrite of each rule, and a blank line that `format` adds.
const THREE_RULES: &str = "DATA: lv_a TYPE i.\nIF NOT lv_a IS INITIAL AND lv_a EQ 1.\nENDIF.\n";
const THREE_RULES_FIXED: &str =
    "DATA lv_a TYPE i.\n\nIF lv_a IS NOT INITIAL AND lv_a = 1.\nENDIF.\n";

/// A condition that the formatter breaks, with a rewrite on every line.
const BROKEN: &str = "IF lv_aaaaaaaaaaaaaaaaaaaa EQ lv_bbbbbbbbbbbbbbbbbbbbbbbb AND lv_cccccccccccccccccccc EQ lv_dddddddddddddddddddddd AND lv_e EQ lv_f.\nENDIF.\n";

const REWRITE_001: &str = "ABAP-FIX-001: comparison operator replaced";

/// A project with this `origami.toml` and the file `z.prog.abap`.
fn fix_project(config: &str, src: &str) -> tempfile::TempDir {
    let d = dir();
    write(d.path(), "origami.toml", config);
    write(d.path(), "z.prog.abap", src);
    d
}

/// `origami fix args` in `d`, with this stdin: exit code, stdout and stderr.
fn fix_in(d: &Path, args: &[&str], stdin: Option<&str>) -> (Option<i32>, String, String) {
    let mut c = origami();
    c.current_dir(d).arg("fix").args(args);
    if let Some(s) = stdin {
        c.write_stdin(s);
    }
    let out = c.output().unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The notes of a review view, each with the line of the output it stands
/// below.
fn notes_below(view: &str) -> Vec<(u32, String)> {
    let mut line = 0;
    let mut notes = Vec::new();
    for l in view.lines() {
        match l.split_once('↳') {
            Some((_, note)) => notes.push((line, note.trim().to_string())),
            None => {
                let (numbers, _) = l.split_once('│').unwrap_or_default();
                line = numbers
                    .split_whitespace()
                    .last()
                    .map_or(line, |n| n.parse().unwrap_or(line));
            }
        }
    }
    notes
}

fn same_notes(view: &str, expected: &[(u32, &str)]) {
    let expected: Vec<(u32, String)> = expected.iter().map(|(l, n)| (*l, n.to_string())).collect();
    assert_eq!(notes_below(view), expected, "{view}");
}

/// A class whose method never uses its parameter `iv_mode` or its variable
/// `lv_count`, formatted, so that only the warning rules have something to
/// say.
const UNUSED: &str = "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get\n      IMPORTING iv_id   TYPE i\n                iv_mode TYPE i.\nENDCLASS.\n\n\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    DATA lv_count TYPE i.\n\n    WRITE iv_id.\n  ENDMETHOD.\nENDCLASS.\n";

const WARNING_RULES: &str = "[fix]\nrules = [\"ABAP-FIX-043\", \"ABAP-FIX-044\"]\n";

#[test]
fn fix_warning_rules_report_w006_and_w007_and_change_nothing() {
    let d = fix_project(WARNING_RULES, UNUSED);
    let (code, _, err) = fix_in(
        d.path(),
        &["--check", "--diagnostics", "json", "z.prog.abap"],
        None,
    );
    // a finding is no change: --check exits 0
    assert_eq!(code, Some(0), "{err}");
    let doc = json_of(err.as_bytes());
    validate(&doc);
    let diags = doc["files"][0]["diagnostics"].as_array().unwrap();
    let list: Vec<(&str, u64, &str)> = diags
        .iter()
        .map(|d| {
            (
                d["code"].as_str().unwrap(),
                d["range"]["start"]["line"].as_u64().unwrap(),
                d["message"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        list,
        [
            (
                "W006",
                5,
                "ABAP-FIX-043: parameter `IV_MODE` is never used in method `GET`"
            ),
            (
                "W007",
                11,
                "ABAP-FIX-044: variable `LV_COUNT` is never used"
            ),
        ]
    );
    // with --strict the warnings give exit 5
    let (code, _, _) = fix_in(d.path(), &["--check", "--strict", "z.prog.abap"], None);
    assert_eq!(code, Some(5));
    // the file is not written
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        UNUSED
    );
}

#[test]
fn fix_warning_rules_need_to_be_switched_on() {
    let d = fix_project("[fix]\nrules = [\"ABAP-FIX-001\"]\n", UNUSED);
    let (code, _, err) = fix_in(d.path(), &["--check", "z.prog.abap"], None);
    assert_eq!(code, Some(0));
    assert!(!err.contains("W006") && !err.contains("W007"), "{err}");
}

#[test]
fn fix_review_notes_a_rewrite_below_its_output_line() {
    let d = fix_project(ALL_RULES, REWRITABLE);
    let (code, view, _) = fix_in(d.path(), &["--review", "z.prog.abap"], None);
    assert_eq!(code, Some(1));
    assert!(
        view.starts_with("z.prog.abap  (1 change, 1 note)\n"),
        "{view}"
    );
    assert!(view.contains("1   │-IF a [-EQ-] b.\n"), "{view}");
    assert!(view.contains("  1 │+IF a {+=+} b.\n"), "{view}");
    same_notes(&view, &[(1, REWRITE_001)]);
    // Nothing is written.
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        REWRITABLE
    );
}

#[test]
fn fix_review_counts_and_places_several_rewrites() {
    let d = fix_project(ALL_RULES, &format!("{THREE_RULES}IF b NE c.\nENDIF.\n"));
    let (code, view, _) = fix_in(d.path(), &["--review", "z.prog.abap"], None);
    assert_eq!(code, Some(1));
    // Two rewrites in one line, and rewrites in several lines.
    assert!(
        view.starts_with("z.prog.abap  (1 change, 4 notes)\n"),
        "{view}"
    );
    same_notes(
        &view,
        &[
            (1, "ABAP-FIX-003: colon of a chain of one removed"),
            (3, "ABAP-FIX-002: NOT moved behind IS"),
            (3, REWRITE_001),
            (5, REWRITE_001),
        ],
    );
}

#[test]
fn fix_review_shows_the_break_notes_of_a_rewritten_file() {
    let d = fix_project(ALL_RULES, BROKEN);
    let (code, view, _) = fix_in(d.path(), &["--review", "z.prog.abap"], None);
    assert_eq!(code, Some(1));
    // Three rewrites and the break of the condition, which is explained for
    // the rewritten source and noted below its last line, where the rewrite
    // of that line has its note too.
    assert!(
        view.starts_with("z.prog.abap  (1 change, 4 notes)\n"),
        "{view}"
    );
    same_notes(
        &view,
        &[
            (1, REWRITE_001),
            (2, REWRITE_001),
            (3, "ABAP-COND-001: condition split before AND, OR"),
            (3, REWRITE_001),
        ],
    );
    // The plain command has the break note alone.
    let out = origami()
        .current_dir(d.path())
        .args(["--review", "z.prog.abap"])
        .output()
        .unwrap();
    let plain = String::from_utf8(out.stdout).unwrap();
    same_notes(
        &plain,
        &[(3, "ABAP-COND-001: condition split before AND, OR")],
    );
}

#[test]
fn fix_review_anchors_notes_the_same_in_a_file_with_bom_and_crlf() {
    let d = fix_project(ALL_RULES, "");
    let crlf = format!("\u{feff}DATA: lv_b TYPE i.\n{BROKEN}").replace('\n', "\r\n");
    fs::write(d.path().join("z.prog.abap"), crlf).unwrap();
    let (code, view, _) = fix_in(d.path(), &["--review", "z.prog.abap"], None);
    assert_eq!(code, Some(1));
    assert!(
        view.starts_with("z.prog.abap  (1 change, 5 notes, BOM, CRLF)\n"),
        "{view}"
    );
    same_notes(
        &view,
        &[
            (1, "ABAP-FIX-003: colon of a chain of one removed"),
            (3, REWRITE_001),
            (4, REWRITE_001),
            (5, "ABAP-COND-001: condition split before AND, OR"),
            (5, REWRITE_001),
        ],
    );
}

#[test]
fn fix_review_in_stdin_mode_prints_the_view() {
    let d = fix_project(ALL_RULES, "");
    let (code, view, _) = fix_in(
        d.path(),
        &["--review", "--stdin-filepath", "z.prog.abap"],
        Some(THREE_RULES),
    );
    assert_eq!(code, Some(1));
    assert!(
        view.starts_with("z.prog.abap  (1 change, 3 notes)\n"),
        "{view}"
    );
    assert_eq!(notes_below(&view).len(), 3, "{view}");
    // A file that is already fixed has no view.
    let (code, view, _) = fix_in(
        d.path(),
        &["--review", "--stdin-filepath", "z.prog.abap"],
        Some(THREE_RULES_FIXED),
    );
    assert_eq!((code, view.as_str()), (Some(0), ""));
}

#[test]
fn fix_check_sees_a_change_that_only_the_rules_make() {
    let d = fix_project(ALL_RULES, REWRITABLE);
    // The plain command does not read `[fix]`: nothing to do.
    origami()
        .current_dir(d.path())
        .args(["--check", "z.prog.abap"])
        .assert()
        .code(0);
    let (code, out, err) = fix_in(d.path(), &["--check", "z.prog.abap"], None);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("z.prog.abap  would change"), "{err}");
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        REWRITABLE
    );
}

#[test]
fn fix_check_diff_and_write_apply_the_rules() {
    let d = fix_project(ALL_RULES, REWRITABLE);
    let (code, diff, _) = fix_in(d.path(), &["--check", "--diff", "z.prog.abap"], None);
    assert_eq!(code, Some(1));
    assert_eq!(
        diff,
        "--- a/z.prog.abap\n+++ b/z.prog.abap\n@@ -1,2 +1,2 @@\n-IF a EQ b.\n+IF a = b.\n ENDIF.\n"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        REWRITABLE
    );
    let (code, out, err) = fix_in(d.path(), &["--write", "z.prog.abap"], None);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(0), "", ""));
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        REWRITTEN
    );
}

#[test]
fn fix_writes_every_rule_and_the_formatting() {
    let d = fix_project(ALL_RULES, THREE_RULES);
    write(d.path(), "y.prog.abap", "lv_a   =   1.\n");
    let (code, _, err) = fix_in(d.path(), &["--diagnostics", "json"], None);
    assert_eq!(code, Some(0));
    let doc: serde_json::Value = serde_json::from_str(&err).unwrap();
    validate(&doc);
    assert_eq!(doc["files"].as_array().unwrap().len(), 2);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        THREE_RULES_FIXED
    );
    // A file with no rewrite is only formatted.
    assert_eq!(
        fs::read_to_string(d.path().join("y.prog.abap")).unwrap(),
        "lv_a = 1.\n"
    );
}

#[test]
fn fix_in_stdin_mode_applies_the_rules() {
    let d = fix_project(ALL_RULES, "");
    let stdin = |args: &[&str]| {
        let args: Vec<&str> = ["--stdin-filepath", "z.prog.abap"]
            .into_iter()
            .chain(args.iter().copied())
            .collect();
        fix_in(d.path(), &args, Some(REWRITABLE))
    };
    assert_eq!(stdin(&[]), (Some(0), REWRITTEN.into(), String::new()));
    let (code, out, _) = stdin(&["--check"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    let (code, diff, _) = stdin(&["--check", "--diff"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        diff,
        "--- a/z.prog.abap\n+++ b/z.prog.abap\n@@ -1,2 +1,2 @@\n-IF a EQ b.\n+IF a = b.\n ENDIF.\n"
    );
    // The plain command echoes the source.
    let out = origami()
        .current_dir(d.path())
        .args(["--stdin-filepath", "z.prog.abap"])
        .write_stdin(REWRITABLE)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), REWRITABLE);
}

#[test]
fn fix_hints_name_the_command_that_applies_the_rewrites() {
    let d = fix_project(ALL_RULES, REWRITABLE);
    let hints = |fix: bool, format: &str| {
        let mut c = origami();
        c.current_dir(d.path());
        if fix {
            c.arg("fix");
        }
        let out = c
            .args(["--check", "--diagnostics", format, "z.prog.abap"])
            .output()
            .unwrap();
        String::from_utf8(out.stderr).unwrap()
    };
    let human = hints(true, "human");
    assert!(
        human.contains(
            "→ run `origami fix` to format, or `origami fix --review` to see the changes"
        ),
        "{human}"
    );
    let agent = hints(true, "agent");
    assert!(
        agent.contains(
            "NEXT: run `origami fix z.prog.abap` to apply the rewrites and the formatting.\n"
        ),
        "{agent}"
    );
    // The plain command names itself, for a file that it would change.
    write(d.path(), "z.prog.abap", "lv_a   =   1.\n");
    let human = hints(false, "human");
    assert!(
        human.contains("→ run `origami` to format, or `origami --review` to see the changes"),
        "{human}"
    );
    let agent = hints(false, "agent");
    assert!(
        agent.contains("NEXT: run `origami z.prog.abap` to apply the formatting.\n"),
        "{agent}"
    );
    // Also after errors.
    write(d.path(), "z.prog.abap", "IF a EQ b\nENDIF.\n");
    let human = hints(true, "human");
    assert!(human.contains("and run `origami fix` again"), "{human}");
    let agent = hints(true, "agent");
    assert!(agent.contains("then run `origami fix` again."), "{agent}");
    let human = hints(false, "human");
    assert!(human.contains("and run origami again"), "{human}");
}

#[test]
fn fix_rules_are_a_set_that_runs_in_id_order() {
    let run = |rules: &str| {
        let d = fix_project(&format!("[fix]\nrules = {rules}\n"), "");
        let (code, out, err) = fix_in(
            d.path(),
            &["--stdin-filepath", "z.prog.abap"],
            Some(THREE_RULES),
        );
        assert_eq!((code, err.as_str()), (Some(0), ""), "{rules}");
        out
    };
    let all = [
        r#"["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]"#,
        r#"["ABAP-FIX-003", "ABAP-FIX-002", "ABAP-FIX-001"]"#,
        r#"["ABAP-FIX-002", "ABAP-FIX-001", "ABAP-FIX-001", "ABAP-FIX-003", "ABAP-FIX-002"]"#,
    ];
    for rules in all {
        assert_eq!(run(rules), THREE_RULES_FIXED, "{rules}");
    }
    // A rule that is not listed does not run.
    assert_eq!(
        run(r#"["ABAP-FIX-001"]"#),
        "DATA: lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a = 1.\nENDIF.\n"
    );
    assert_eq!(
        run(r#"["ABAP-FIX-003", "ABAP-FIX-003"]"#),
        "DATA lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a EQ 1.\nENDIF.\n"
    );
    assert_eq!(
        run("[]"),
        "DATA: lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a EQ 1.\nENDIF.\n"
    );
}

/// The IDs of the implemented rules in docs/REWRITES.md: every
/// `### ID: title` heading that is not "not planned".
fn documented_rule_ids() -> Vec<String> {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/REWRITES.md"))
            .unwrap();
    let mut ids: Vec<String> = text
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .filter_map(|l| l.split_once(": "))
        .filter(|(id, title)| {
            (id.starts_with("ABAP-FIX-") || id.starts_with("CDS-FIX-"))
                && !title.ends_with("(not planned)")
                && *title != "ABAP Cleaner side"
        })
        .map(|(id, _)| id.to_string())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

#[test]
fn list_rules_names_every_documented_rule() {
    let out = origami()
        .args(["fix", "--list-rules", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["json_schema"], 1);
    let rules = v["rules"].as_array().unwrap();
    let ids: Vec<String> = rules
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ids, documented_rule_ids());
    for r in rules {
        assert_eq!(r["status"], "experimental", "{r}");
        assert!(!r["title"].as_str().unwrap().is_empty(), "{r}");
        assert!(
            matches!(r["kind"].as_str(), Some("rewrite" | "warning")),
            "{r}"
        );
        assert!(
            matches!(r["language"].as_str(), Some("abap" | "cds")),
            "{r}"
        );
    }
    let by_id = |id: &str| rules.iter().find(|r| r["id"] == id).unwrap();
    assert_eq!(by_id("ABAP-FIX-006")["min_abap_release"], "7.54");
    assert_eq!(
        by_id("ABAP-FIX-001")["min_abap_release"],
        serde_json::Value::Null
    );
    assert_eq!(by_id("ABAP-FIX-043")["kind"], "warning");
    assert_eq!(by_id("CDS-FIX-001")["language"], "cds");
    assert_eq!(v["presets"]["all"].as_array().unwrap().len(), ids.len());

    let text = origami().args(["fix", "--list-rules"]).output().unwrap();
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.starts_with(
            "ABAP-FIX-001  Comparison operators as symbols (abap, rewrite, experimental)\n"
        ),
        "{text}"
    );
    assert!(text.contains("Presets for `rules`"), "{text}");

    origami().arg("--list-rules").assert().code(3);
    origami().arg("--json").assert().code(3);
}

#[test]
fn fix_rules_take_presets_and_exclusions() {
    const SRC: &str = "IF 1 EQ 1.\n  MOVE 1 TO sy-index.\nENDIF.\n";
    let run = |rules: &str| {
        let d = fix_project(&format!("[fix]\nrules = {rules}\n"), SRC);
        let (code, _, err) = fix_in(d.path(), &[], None);
        assert_eq!(code, Some(0), "{rules}: {err}");
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap()
    };
    let all = run("\"all\"");
    assert_eq!(all, "IF 1 = 1.\n  sy-index = 1.\nENDIF.\n");
    assert_eq!(run("\"cleaner-default\""), all);
    assert_eq!(run("[\"all\"]"), all);
    assert_eq!(
        run("[\"all\", \"-ABAP-FIX-004\"]"),
        "IF 1 = 1.\n  MOVE 1 TO sy-index.\nENDIF.\n"
    );
    assert_eq!(
        run("[\"-ABAP-FIX-001\", \"ABAP-FIX-001\", \"ABAP-FIX-004\"]"),
        "IF 1 EQ 1.\n  sy-index = 1.\nENDIF.\n"
    );
    for (rules, what) in [
        (
            "\"safe\"",
            "must be a preset (all, cleaner-default) or a list of strings, got `safe`",
        ),
        (
            "[\"all\", \"-ABAP-FIX-999\"]",
            "Unknown rule `ABAP-FIX-999` in `fix.rules`",
        ),
        (
            "[\"everything\"]",
            "Unknown rule `everything` in `fix.rules`",
        ),
    ] {
        let d = dir();
        let (code, doc) = fix_diagnostics(
            d.path(),
            &format!("[fix]\nrules = {rules}\n"),
            &["z.prog.abap"],
        );
        assert_eq!(code, Some(3), "{rules}");
        let d0 = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d0["code"], "E020");
        assert!(
            d0["message"].as_str().unwrap().contains(what),
            "{rules}: {d0}"
        );
    }
}

#[test]
fn fix_with_an_unknown_rule_lists_the_known_ones() {
    for (config_id, shown) in [
        ("ABAP-FIX-099", "ABAP-FIX-099"),
        ("abap-fix-001", "abap-fix-001"),
    ] {
        let d = dir();
        let (code, doc) = fix_diagnostics(
            d.path(),
            &format!("[fix]\nrules = [\"ABAP-FIX-001\", \"{config_id}\"]\n"),
            &["z.prog.abap"],
        );
        assert_eq!(code, Some(3));
        let d0 = &doc["files"][0]["diagnostics"][0];
        assert_eq!(d0["code"], "E020");
        assert_eq!(
            d0["message"],
            format!(
                "Unknown rule `{shown}` in `fix.rules`; known rules: ABAP-FIX-001, ABAP-FIX-002, ABAP-FIX-003, ABAP-FIX-004, ABAP-FIX-005, ABAP-FIX-006, ABAP-FIX-007, ABAP-FIX-008, ABAP-FIX-009, ABAP-FIX-010, ABAP-FIX-011, ABAP-FIX-012, ABAP-FIX-013, ABAP-FIX-014, ABAP-FIX-015, ABAP-FIX-016, ABAP-FIX-017, ABAP-FIX-018, ABAP-FIX-019, ABAP-FIX-020, ABAP-FIX-021, ABAP-FIX-022, ABAP-FIX-023, ABAP-FIX-024, ABAP-FIX-025, ABAP-FIX-026, ABAP-FIX-027, ABAP-FIX-028, ABAP-FIX-029, ABAP-FIX-030, ABAP-FIX-031, ABAP-FIX-032, ABAP-FIX-033, ABAP-FIX-034, ABAP-FIX-038, ABAP-FIX-039, ABAP-FIX-040, ABAP-FIX-041, ABAP-FIX-042, ABAP-FIX-043, ABAP-FIX-044, ABAP-FIX-045, CDS-FIX-001; presets: all, cleaner-default"
            )
        );
    }
}

#[test]
fn fix_is_idempotent() {
    let d = fix_project(ALL_RULES, THREE_RULES);
    fix_in(d.path(), &[], None);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        THREE_RULES_FIXED
    );
    // The second run has nothing to do.
    let (code, out, err) = fix_in(d.path(), &["--check", "--review"], None);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (Some(0), "", "\n✓ 1 unchanged  (1 file)\n")
    );
    let (code, ..) = fix_in(d.path(), &["--check", "--strict"], None);
    assert_eq!(code, Some(0));
    fix_in(d.path(), &[], None);
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        THREE_RULES_FIXED
    );
}

#[test]
fn fix_only_formats_what_is_not_abap() {
    let d = fix_project(ALL_RULES, "");
    let cds = "define view entity Z as select from t {   a   }\n";
    write(d.path(), "z.ddls.asddls", cds);
    let (code, diff, _) = fix_in(d.path(), &["--check", "--diff", "z.ddls.asddls"], None);
    assert_eq!(code, Some(1));
    // The diff is that of the plain command.
    let plain = origami()
        .current_dir(d.path())
        .args(["--check", "--diff", "z.ddls.asddls"])
        .output()
        .unwrap();
    assert_eq!(diff, String::from_utf8(plain.stdout).unwrap());
    fix_in(d.path(), &["z.ddls.asddls"], None);
    assert_eq!(
        fs::read_to_string(d.path().join("z.ddls.asddls")).unwrap(),
        "define view entity Z\n  as select from t { a }\n"
    );
    // The same in stdin mode, where the source has to say what it is.
    let (code, out, _) = fix_in(d.path(), &["--stdin-filepath", "z.ddls.asddls"], Some(cds));
    assert_eq!(code, Some(0));
    assert_eq!(out, "define view entity Z\n  as select from t { a }\n");
}

#[test]
fn fix_rewrites_ddls_and_ddlx_with_a_cds_rule() {
    let d = fix_project("[fix]\nrules = [\"CDS-FIX-001\"]\n", "");
    let ddls = "@A.b.c: 1\n@A.b.d: 2\ndefine view entity Z as select from t { a }\n";
    let ddlx = "@Metadata.layer: #CORE\n@UI.headerInfo.typeName: 'x'\n@UI.headerInfo.typeNamePlural: 'xs'\nannotate view Z with { a }\n";
    let srvd = "@A.b.c: 1\n@A.b.d: 2\ndefine service S { expose Z; }\n";
    write(d.path(), "z.ddls.asddls", ddls);
    write(d.path(), "z.ddlx.asddlxs", ddlx);
    write(d.path(), "z.srvd.srvdsrv", srvd);
    let files = ["z.ddls.asddls", "z.ddlx.asddlxs", "z.srvd.srvdsrv"];
    let mut review = vec!["--check", "--review"];
    review.extend(files);
    let (code, out, err) = fix_in(d.path(), &review, None);
    assert_eq!(code, Some(1));
    let shown = format!("{out}{err}");
    assert!(
        shown.contains(
            "CDS-FIX-001: annotations of the third level on written as one structured annotation"
        ),
        "{shown}"
    );
    assert!(shown.contains("2 would change"), "{shown}");
    fix_in(d.path(), &files, None);
    let read = |f: &str| fs::read_to_string(d.path().join(f)).unwrap();
    assert_eq!(
        read("z.ddls.asddls"),
        "@A.b: { c: 1, d: 2 }\n\ndefine view entity Z\n  as select from t { a }\n"
    );
    assert_eq!(
        read("z.ddlx.asddlxs"),
        "@Metadata.layer: #CORE\n@UI.headerInfo: { typeName: 'x', typeNamePlural: 'xs' }\nannotate view Z with { a }\n"
    );
    // A SRVD file is not a kind of the rule.
    assert_eq!(read("z.srvd.srvdsrv"), srvd);
    // The second run has nothing to do, and stdin mode rewrites too.
    let mut check = vec!["--check"];
    check.extend(files);
    assert_eq!(fix_in(d.path(), &check, None).0, Some(0));
    let (code, out, _) = fix_in(d.path(), &["--stdin-filepath", "z.ddls.asddls"], Some(ddls));
    assert_eq!(code, Some(0));
    assert_eq!(out, read("z.ddls.asddls"));
}

#[test]
fn fix_neither_rewrites_nor_formats_a_file_with_a_structural_error() {
    let src = "IF a EQ b\nENDIF.\nDATA: lv_a   TYPE i.\n";
    let d = fix_project(ALL_RULES, src);
    let (code, out, err) = fix_in(d.path(), &["z.prog.abap"], None);
    assert_eq!((code, out.as_str()), (Some(2), ""));
    assert!(
        err.contains("E004 1:1  Missing ENDIF for this block"),
        "{err}"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        src
    );
    let (code, out, _) = fix_in(d.path(), &["--stdin-filepath", "z.prog.abap"], Some(src));
    assert_eq!((code, out.as_str()), (Some(2), ""));
    let (code, view, _) = fix_in(d.path(), &["--review", "z.prog.abap"], None);
    assert_eq!((code, view.as_str()), (Some(2), ""));
    // The other files of the run are fixed.
    write(d.path(), "y.prog.abap", REWRITABLE);
    let (code, ..) = fix_in(d.path(), &[], None);
    assert_eq!(code, Some(2));
    assert_eq!(
        fs::read_to_string(d.path().join("z.prog.abap")).unwrap(),
        src
    );
    assert_eq!(
        fs::read_to_string(d.path().join("y.prog.abap")).unwrap(),
        REWRITTEN
    );
}

// ---- the MCP tools `fix` and `fix_files` with the rewriting rules -----------

/// The structured result of the successful call `r`.
fn structured(r: &serde_json::Value) -> &serde_json::Value {
    assert_eq!(r["result"]["isError"], false, "{r}");
    &r["result"]["structuredContent"]
}

fn rewrites_of(s: &serde_json::Value) -> Vec<(String, u64)> {
    s["rewrites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["rule"].as_str().unwrap().to_string(),
                r["line"].as_u64().unwrap(),
            )
        })
        .collect()
}

fn fix_args(source: &str, rules: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"source": source, "filename": "z.prog.abap", "rules": rules})
}

#[test]
fn mcp_fix_rewrites_and_formats_with_the_rules_of_the_call() {
    let d = dir();
    let all = serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]);
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "fix", fix_args(THREE_RULES, all.clone())),
            // Duplicates, and another order.
            tool_call(
                2,
                "fix",
                fix_args(
                    THREE_RULES,
                    serde_json::json!([
                        "ABAP-FIX-003",
                        "ABAP-FIX-001",
                        "ABAP-FIX-002",
                        "ABAP-FIX-001"
                    ]),
                ),
            ),
            tool_call(
                3,
                "fix",
                fix_args(REWRITABLE, serde_json::json!(["ABAP-FIX-001"])),
            ),
            // Idempotent: the result, sent again, has no rewrite.
            tool_call(4, "fix", fix_args(THREE_RULES_FIXED, all)),
        ],
    );
    let s = structured(&replies[0]);
    assert_eq!(s["source"], THREE_RULES_FIXED);
    assert_eq!(s["changed"], true);
    assert_eq!(s["status"], "formatted");
    assert_eq!(s["diagnostics"], serde_json::json!([]));
    assert_eq!(
        s["rules"],
        serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"])
    );
    // Lines of the result, in output order.
    assert_eq!(
        rewrites_of(s),
        [
            ("ABAP-FIX-003".to_string(), 1),
            ("ABAP-FIX-002".to_string(), 3),
            ("ABAP-FIX-001".to_string(), 3)
        ]
    );
    let summary = "3 rewrites: ABAP-FIX-001 ×1, ABAP-FIX-002 ×1, ABAP-FIX-003 ×1";
    assert_eq!(s["summary"], summary);
    let content = replies[0]["result"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 2);
    assert_eq!(content[0]["text"], THREE_RULES_FIXED);
    assert_eq!(content[1]["text"], summary);
    // Duplicates and the order of the list do not matter.
    assert_eq!(structured(&replies[1]), s);
    // One rewrite is singular.
    let s = structured(&replies[2]);
    assert_eq!(s["source"], REWRITTEN);
    assert_eq!(s["summary"], "1 rewrite: ABAP-FIX-001 ×1");
    assert_eq!(rewrites_of(s), [("ABAP-FIX-001".to_string(), 1)]);
    // The second run.
    let s = structured(&replies[3]);
    assert_eq!(s["source"], THREE_RULES_FIXED);
    assert_eq!(s["changed"], false);
    assert_eq!(s["status"], "unchanged");
    assert_eq!(s["rewrites"], serde_json::json!([]));
    assert_eq!(s["summary"], "No rewrites");
}

#[test]
fn mcp_fix_counts_two_rewrites_in_a_line_and_more_than_one_rule() {
    let d = dir();
    let src = "IF a EQ b AND c NE d.\nENDIF.\n";
    let replies = mcp_session(
        d.path(),
        &[],
        &[tool_call(
            1,
            "fix",
            fix_args(src, serde_json::json!(["ABAP-FIX-001"])),
        )],
    );
    let s = structured(&replies[0]);
    assert_eq!(s["source"], "IF a = b AND c <> d.\nENDIF.\n");
    assert_eq!(
        rewrites_of(s),
        [
            ("ABAP-FIX-001".to_string(), 1),
            ("ABAP-FIX-001".to_string(), 1)
        ]
    );
    assert_eq!(s["summary"], "2 rewrites: ABAP-FIX-001 ×2");
}

#[test]
fn mcp_fix_uses_the_rules_of_the_config_and_the_rules_argument_replaces_them() {
    let d = dir();
    write(
        d.path(),
        "origami.toml",
        "[fix]\nrules = [\"ABAP-FIX-001\", \"ABAP-FIX-003\"]\n",
    );
    write(
        d.path(),
        "sub/origami.toml",
        "[fix]\nrules = [\"ABAP-FIX-002\"]\n",
    );
    let src = THREE_RULES;
    let call = |id, args: serde_json::Value| tool_call(id, "fix", args);
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            // The working directory, and the directory of the filename.
            call(1, serde_json::json!({"source": src, "language": "abap"})),
            call(
                2,
                serde_json::json!({"source": src, "filename": "z.prog.abap"}),
            ),
            call(
                3,
                serde_json::json!({"source": src, "filename": "sub/z.prog.abap"}),
            ),
            // `rules` replaces the configured rules, also with `[]`.
            call(4, fix_args(src, serde_json::json!(["ABAP-FIX-002"]))),
            call(5, fix_args(src, serde_json::json!([]))),
            call(
                6,
                serde_json::json!({"source": src, "filename": "sub/z.prog.abap", "rules": ["ABAP-FIX-001"]}),
            ),
        ],
    );
    let both = "DATA lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a = 1.\nENDIF.\n";
    let not_only = "DATA: lv_a TYPE i.\n\nIF lv_a IS NOT INITIAL AND lv_a EQ 1.\nENDIF.\n";
    let none = "DATA: lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a EQ 1.\nENDIF.\n";
    let eq_only = "DATA: lv_a TYPE i.\n\nIF NOT lv_a IS INITIAL AND lv_a = 1.\nENDIF.\n";
    let results: Vec<(&str, serde_json::Value)> = replies
        .iter()
        .map(|r| {
            (
                structured(r)["source"].as_str().unwrap(),
                structured(r)["rules"].clone(),
            )
        })
        .collect();
    let expected = [
        (both, serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-003"])),
        (both, serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-003"])),
        (not_only, serde_json::json!(["ABAP-FIX-002"])),
        (not_only, serde_json::json!(["ABAP-FIX-002"])),
        (none, serde_json::json!([])),
        (eq_only, serde_json::json!(["ABAP-FIX-001"])),
    ];
    assert_eq!(results, expected);
    assert!(
        structured(&replies[4])["summary"]
            .as_str()
            .unwrap()
            .starts_with("No rule was enabled")
    );
}

#[test]
fn mcp_fix_has_a_structural_error_and_other_languages_as_format_has() {
    let d = dir();
    let all = serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]);
    let cds = "define view entity Z as select from t {   a   }\n";
    let bad = "IF a EQ b\nENDIF.\n";
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "fix", fix_args(bad, all.clone())),
            tool_call(
                2,
                "format",
                serde_json::json!({"source": bad, "filename": "z.prog.abap"}),
            ),
            tool_call(
                3,
                "fix",
                serde_json::json!({"source": cds, "language": "ddls", "rules": all}),
            ),
            tool_call(
                4,
                "format",
                serde_json::json!({"source": cds, "language": "ddls"}),
            ),
        ],
    );
    let (fix, format) = (&replies[0]["result"], &replies[1]["result"]);
    assert_eq!(fix["isError"], true, "{fix}");
    assert_eq!(fix["structuredContent"], format["structuredContent"]);
    assert_eq!(fix["structuredContent"]["diagnostics"][0]["code"], "E004");
    assert!(fix["structuredContent"].get("rewrites").is_none());
    // Only formatted, with the rules enabled and no rewrite.
    let (fix, format) = (structured(&replies[2]), structured(&replies[3]));
    for key in ["source", "changed", "status", "diagnostics"] {
        assert_eq!(fix[key], format[key], "{key}");
    }
    assert_eq!(fix["rewrites"], serde_json::json!([]));
    assert_eq!(fix["summary"], "No rewrites");
}

#[test]
fn mcp_fix_rewrites_a_cds_source_with_a_cds_rule() {
    let d = dir();
    let src = "@A.b.c: 1\n@A.b.d: 2\ndefine view entity Z as select from t { a }\n";
    let args = |rules: serde_json::Value, language: &str| serde_json::json!({"source": src, "language": language, "rules": rules});
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "fix", args(serde_json::json!(["CDS-FIX-001"]), "ddls")),
            // An ABAP rule does not take a CDS file, and a CDS rule not a DCL one.
            tool_call(2, "fix", args(serde_json::json!(["ABAP-FIX-001"]), "ddls")),
            tool_call(3, "fix", args(serde_json::json!(["CDS-FIX-001"]), "dcl")),
        ],
    );
    let s = structured(&replies[0]);
    assert_eq!(
        s["source"],
        "@A.b: { c: 1, d: 2 }\n\ndefine view entity Z\n  as select from t { a }\n"
    );
    assert_eq!(s["rules"], serde_json::json!(["CDS-FIX-001"]));
    assert_eq!(rewrites_of(s), [("CDS-FIX-001".to_string(), 1)]);
    assert_eq!(s["summary"], "1 rewrite: CDS-FIX-001 ×1");
    for r in &replies[1..] {
        assert_eq!(structured(r)["rewrites"], serde_json::json!([]));
    }
}

/// A project with two directories that have their own `[fix]` section, and
/// a file in each.
fn fix_files_project() -> tempfile::TempDir {
    let d = dir();
    write(
        d.path(),
        "eq/origami.toml",
        "[fix]\nrules = [\"ABAP-FIX-001\"]\n",
    );
    write(
        d.path(),
        "colon/origami.toml",
        "[fix]\nrules = [\"ABAP-FIX-003\", \"ABAP-FIX-001\"]\n",
    );
    write(
        d.path(),
        "eq/a.prog.abap",
        "IF a EQ b AND c NE d.\nENDIF.\nDATA: x TYPE i.\n",
    );
    write(
        d.path(),
        "colon/b.prog.abap",
        "DATA: y TYPE i.\nIF a EQ b.\nENDIF.\n",
    );
    write(d.path(), "none/c.prog.abap", "IF a EQ b.\nENDIF.\n");
    d
}

#[test]
fn mcp_fix_files_rewrites_each_file_with_the_rules_of_its_config() {
    let d = fix_files_project();
    let replies = mcp_session(
        d.path(),
        &[],
        &[tool_call(1, "fix_files", serde_json::json!({}))],
    );
    let s = structured(&replies[0]);
    assert_eq!(
        (s["changed"].as_u64(), s["errors"].as_u64()),
        (Some(2), Some(0))
    );
    assert_eq!(s["written"], false);
    assert_eq!(
        s["rules"],
        serde_json::json!(["ABAP-FIX-001", "ABAP-FIX-003"])
    );
    assert_eq!(s["rewrites"], 4);
    assert_eq!(s["summary"], "4 rewrites: ABAP-FIX-001 ×3, ABAP-FIX-003 ×1");
    let files = s["files"].as_array().unwrap();
    let by_path = |p: &str| {
        files
            .iter()
            .find(|f| f["path"].as_str().unwrap().replace('\\', "/") == p)
            .unwrap_or_else(|| panic!("{p}: {files:?}"))
    };
    // Per file: the rewrites of its own rules, and a diff that shows them.
    let a = by_path("eq/a.prog.abap");
    assert_eq!(a["changed"], true);
    assert_eq!(
        rewrites_of(a),
        [
            ("ABAP-FIX-001".to_string(), 1),
            ("ABAP-FIX-001".to_string(), 1)
        ]
    );
    let diff = a["diff"].as_str().unwrap();
    assert!(
        diff.contains("-IF a EQ b AND c NE d.\n+IF a = b AND c <> d.\n"),
        "{diff}"
    );
    // Not the colon: that directory has no ABAP-FIX-003.
    assert!(!diff.contains("+DATA x"), "{diff}");
    let b = by_path("colon/b.prog.abap");
    assert_eq!(
        rewrites_of(b),
        [
            ("ABAP-FIX-003".to_string(), 1),
            ("ABAP-FIX-001".to_string(), 3)
        ]
    );
    // No config: no rules, so the file is formatted and no rewrite is made.
    let c = by_path("none/c.prog.abap");
    assert_eq!(
        (c["changed"].clone(), c["rewrites"].clone()),
        (false.into(), serde_json::json!([]))
    );
    let text = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with(
            "3 file(s) processed, 2 would change, 0 with errors\n4 rewrites: ABAP-FIX-001 ×3, ABAP-FIX-003 ×1\n"
        ),
        "{text}"
    );
    // Nothing was written.
    assert_eq!(
        fs::read_to_string(d.path().join("eq/a.prog.abap")).unwrap(),
        "IF a EQ b AND c NE d.\nENDIF.\nDATA: x TYPE i.\n"
    );
    // With write: the files are rewritten, and a second run has nothing to do.
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(1, "fix_files", serde_json::json!({"write": true})),
            tool_call(2, "fix_files", serde_json::json!({})),
        ],
    );
    let s = structured(&replies[0]);
    assert_eq!(s["written"], true);
    assert_eq!(s["changed"], 2);
    assert_eq!(s["rewrites"], 4);
    assert!(s["files"][0].get("diff").is_none());
    assert_eq!(
        fs::read_to_string(d.path().join("eq/a.prog.abap")).unwrap(),
        "IF a = b AND c <> d.\nENDIF.\nDATA: x TYPE i.\n"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("colon/b.prog.abap")).unwrap(),
        "DATA y TYPE i.\n\nIF a = b.\nENDIF.\n"
    );
    assert_eq!(
        fs::read_to_string(d.path().join("none/c.prog.abap")).unwrap(),
        "IF a EQ b.\nENDIF.\n"
    );
    let s = structured(&replies[1]);
    assert_eq!(
        (s["changed"].as_u64(), s["rewrites"].as_u64()),
        (Some(0), Some(0))
    );
    assert_eq!(s["summary"], "No rewrites");
}

#[test]
fn mcp_fix_files_rules_replace_the_configs_and_the_counts_cover_every_file() {
    let d = fix_files_project();
    write(d.path(), "bad/d.prog.abap", "IF a EQ b\nENDIF.\n");
    let replies = mcp_session(
        d.path(),
        &[],
        &[
            tool_call(
                1,
                "fix_files",
                serde_json::json!({"rules": ["ABAP-FIX-002"]}),
            ),
            tool_call(2, "fix_files", serde_json::json!({"rules": []})),
            tool_call(
                3,
                "fix_files",
                serde_json::json!({"rules": ["ABAP-FIX-001"]}),
            ),
        ],
    );
    // A rule that no file needs.
    let s = structured(&replies[0]);
    assert_eq!(s["rules"], serde_json::json!(["ABAP-FIX-002"]));
    assert_eq!(s["rewrites"], 0);
    assert_eq!(s["summary"], "No rewrites");
    assert_eq!(s["errors"], 1);
    // `[]` turns the configured rules off.
    let s = structured(&replies[1]);
    assert_eq!(s["rules"], serde_json::json!([]));
    assert!(
        s["summary"]
            .as_str()
            .unwrap()
            .starts_with("No rule was enabled")
    );
    // A mixed result: rewritten files, one that stays as it is, one error.
    let s = structured(&replies[2]);
    assert_eq!(
        (s["changed"].as_u64(), s["errors"].as_u64()),
        (Some(3), Some(1))
    );
    assert_eq!(s["rewrites"], 4);
    assert_eq!(s["summary"], "4 rewrites: ABAP-FIX-001 ×4");
    let text = replies[2]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with(
            "4 file(s) processed, 3 would change, 1 with errors\n4 rewrites: ABAP-FIX-001 ×4\n"
        ),
        "{text}"
    );
    assert!(text.contains("d.prog.abap: not formatted\n"), "{text}");
}
