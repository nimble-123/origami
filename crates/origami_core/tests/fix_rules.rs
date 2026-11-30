//! Fixtures of the rewrite rules (docs/REWRITES.md): `fix_rules/<dir>/` holds
//! an `input.prog.abap` and the `expected.prog.abap` that `origami_core::fix`
//! makes of it with the rules of the directory: the one rule `ABAP-FIX-NNN`
//! for a directory of that name, all three for `all`.
//!
//! Each directory is checked for the expected output, for no warning (a W005
//! would mean that the rule and its check disagree), for idempotence (F.8:
//! the expected output rewrites to itself, with no rewrite) and for a
//! rewrite by every rule of the directory. `ORIGAMI_BLESS=1` writes the
//! expected files.

use origami_core::{Code, FixRule, Fixed, LanguageHint, Options, Status, fix, format};
use std::path::{Path, PathBuf};

const IDS: [&str; 3] = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"];

fn rule(id: &str) -> FixRule {
    let r = origami_fix::rule(id).unwrap_or_else(|| panic!("{id} is not registered"));
    assert!(r.check.is_some(), "{id} has no check");
    r
}

fn rules_of(dir: &str) -> Vec<FixRule> {
    match dir {
        "all" => IDS.iter().map(|id| rule(id)).collect(),
        id => vec![rule(id)],
    }
}

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fix_rules")
}

fn run(input: &[u8], hint: &LanguageHint, rules: &[FixRule]) -> Fixed {
    fix(input, hint, &Options::default(), rules)
}

fn output(f: &Fixed) -> String {
    let out = f.result.output.clone().expect("output");
    String::from_utf8(out).unwrap()
}

fn assert_clean(dir: &str, label: &str, f: &Fixed) {
    let codes: Vec<Code> = f.result.diagnostics.iter().map(|d| d.code).collect();
    assert!(
        !codes.contains(&Code::W005)
            && !codes.contains(&Code::W001)
            && !codes.contains(&Code::X001),
        "{dir}: {label}: {:?}",
        f.result.diagnostics
    );
}

#[test]
fn fix_rules() {
    let mut dirs: Vec<String> = std::fs::read_dir(base())
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    dirs.sort();
    for id in IDS.iter().chain(&["all"]) {
        assert!(dirs.iter().any(|d| d == id), "no fixture directory {id}");
    }
    let bless = std::env::var_os("ORIGAMI_BLESS").is_some();
    for dir in &dirs {
        assert!(
            dir == "all" || IDS.contains(&dir.as_str()),
            "{dir} is no rule"
        );
        let path = base().join(dir);
        let input_path = path.join("input.prog.abap");
        let expected_path = path.join("expected.prog.abap");
        let hint = LanguageHint::Path(input_path.to_string_lossy().into_owned());
        let rules = rules_of(dir);
        let input = std::fs::read(&input_path).unwrap();

        let fixed = run(&input, &hint, &rules);
        assert_clean(dir, "input", &fixed);
        if bless {
            std::fs::write(&expected_path, output(&fixed)).unwrap();
        }
        let expected = std::fs::read_to_string(&expected_path).unwrap();
        assert_eq!(
            output(&fixed),
            expected,
            "{dir}: input does not fix to expected"
        );

        // every rule of the directory rewrites something
        for r in &rules {
            assert!(
                fixed.rewrites.iter().any(|w| w.rule == r.id),
                "{dir}: {} makes no rewrite",
                r.id
            );
        }
        // only the enabled rules rewrite
        assert!(
            fixed
                .rewrites
                .iter()
                .all(|w| rules.iter().any(|r| r.id == w.rule))
        );
        assert_eq!(fixed.result.status, Status::Formatted, "{dir}");

        // F.8: nothing is left to rewrite, and the output is formatted
        let again = run(expected.as_bytes(), &hint, &rules);
        assert_clean(dir, "expected", &again);
        assert_eq!(output(&again), expected, "{dir}: not idempotent");
        assert!(again.rewrites.is_empty(), "{dir}: {:?}", again.rewrites);
        assert_eq!(again.result.status, Status::Unchanged, "{dir}");
        let formatted = format(expected.as_bytes(), &hint, &Options::default());
        assert_eq!(
            formatted.output.as_deref(),
            Some(expected.as_bytes()),
            "{dir}"
        );
    }
}

/// With a rule off, its places are only formatted: each directory's input
/// fixed by the other two rules differs from the output with all three.
#[test]
fn a_rule_that_is_not_listed_does_not_rewrite() {
    let path = base().join("all");
    let input_path = path.join("input.prog.abap");
    let hint = LanguageHint::Path(input_path.to_string_lossy().into_owned());
    let input = std::fs::read(&input_path).unwrap();
    let all = output(&run(&input, &hint, &rules_of("all")));
    let none = output(&run(&input, &hint, &[]));
    assert_ne!(all, none);
    for off in IDS {
        let rules: Vec<FixRule> = IDS
            .iter()
            .filter(|id| **id != off)
            .map(|id| rule(id))
            .collect();
        let f = run(&input, &hint, &rules);
        assert!(f.rewrites.iter().all(|w| w.rule != off), "{off}");
        assert_ne!(output(&f), all, "{off} changes nothing in `all`");
    }
}
