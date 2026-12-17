//! Fixtures of the rewrite rules (docs/REWRITES.md): `fix_rules/<dir>/` holds
//! an `input.prog.abap` and the `expected.prog.abap` that `origami_core::fix`
//! makes of it with the rules of the directory: the one rule `ABAP-FIX-NNN`
//! for a directory named `ABAP-FIX-NNN` or `ABAP-FIX-NNN-<suffix>`, all of
//! them for `all`. An optional file `release` in the directory holds the
//! `abap_release` of the run (`7.54`); without it no release is set.
//!
//! Each directory is checked for the expected output, for no warning (a W005
//! would mean that the rule and its check disagree), for idempotence (F.8:
//! the expected output rewrites to itself, with no rewrite) and for a
//! rewrite by every rule of the directory. `ORIGAMI_BLESS=1` writes the
//! expected files.

use origami_core::{
    AbapRelease, Code, FixRule, Fixed, Language, LanguageHint, Options, Status, explain, fix,
    fix_explained, fix_with, format,
};
use std::path::{Path, PathBuf};

const IDS: [&str; 40] = [
    "ABAP-FIX-001",
    "ABAP-FIX-002",
    "ABAP-FIX-003",
    "ABAP-FIX-004",
    "ABAP-FIX-005",
    "ABAP-FIX-006",
    "ABAP-FIX-007",
    "ABAP-FIX-008",
    "ABAP-FIX-009",
    "ABAP-FIX-010",
    "ABAP-FIX-011",
    "ABAP-FIX-012",
    "ABAP-FIX-013",
    "ABAP-FIX-014",
    "ABAP-FIX-015",
    "ABAP-FIX-016",
    "ABAP-FIX-017",
    "ABAP-FIX-018",
    "ABAP-FIX-019",
    "ABAP-FIX-020",
    "ABAP-FIX-021",
    "ABAP-FIX-022",
    "ABAP-FIX-023",
    "ABAP-FIX-024",
    "ABAP-FIX-025",
    "ABAP-FIX-026",
    "ABAP-FIX-027",
    "ABAP-FIX-028",
    "ABAP-FIX-029",
    "ABAP-FIX-030",
    "ABAP-FIX-031",
    "ABAP-FIX-032",
    "ABAP-FIX-033",
    "ABAP-FIX-034",
    "ABAP-FIX-038",
    "ABAP-FIX-039",
    "ABAP-FIX-040",
    "ABAP-FIX-041",
    "ABAP-FIX-042",
    "ABAP-FIX-045",
];

fn rule(id: &str) -> FixRule {
    let r = origami_fix::rule(id).unwrap_or_else(|| panic!("{id} is not registered"));
    assert!(r.check.is_some(), "{id} has no check");
    r
}

/// The rule ID of a fixture directory: its first twelve characters.
fn id_of(dir: &str) -> &str {
    dir.get(..12).unwrap_or(dir)
}

fn rules_of(dir: &str) -> Vec<FixRule> {
    match dir {
        "all" => IDS.iter().map(|id| rule(id)).collect(),
        dir => vec![rule(id_of(dir))],
    }
}

/// The `abap_release` of a fixture directory: the file `release`, if any.
fn release_of(dir: &str) -> Option<AbapRelease> {
    let text = std::fs::read_to_string(base().join(dir).join("release")).ok()?;
    Some(AbapRelease::parse(text.trim()).expect("a valid release"))
}

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fix_rules")
}

fn run(
    input: &[u8],
    hint: &LanguageHint,
    rules: &[FixRule],
    release: Option<AbapRelease>,
) -> Fixed {
    fix(input, hint, &Options::default(), rules, release)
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

/// The fixture directories of the ABAP rules, sorted.
fn fixture_dirs() -> Vec<String> {
    let mut dirs: Vec<String> = std::fs::read_dir(base())
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|d| !d.starts_with("CDS-FIX-"))
        .collect();
    dirs.sort();
    dirs
}

/// The CDS rules, by ID: `CDS-FIX-NNN`.
const CDS_IDS: [&str; 1] = ["CDS-FIX-001"];

/// The fixture directories of the CDS rules (`CDS-FIX-NNN`): an
/// `input.<ext>` of the CDS family (`input.ddls.asddls`, `input.ddlx.asddlx`)
/// and the `expected.<ext>` that `fix_with` makes of it with the rule, which
/// then rewrites something, with no warning, and nothing more on a second run.
#[test]
fn fix_rules_of_the_cds_family() {
    let bless = std::env::var_os("ORIGAMI_BLESS").is_some();
    for id in CDS_IDS {
        let path = base().join(id);
        let input_path = std::fs::read_dir(&path)
            .unwrap_or_else(|_| panic!("no fixture directory {id}"))
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("input."))
            })
            .unwrap_or_else(|| panic!("{id}: no input file"));
        let ext = input_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .strip_prefix("input.")
            .unwrap()
            .to_string();
        let expected_path = path.join(format!("expected.{ext}"));
        let hint = LanguageHint::Path(input_path.to_string_lossy().into_owned());
        let rules = [origami_fix::cds::rule(id).unwrap_or_else(|| panic!("{id} is no rule"))];
        assert!(rules[0].check.is_some(), "{id} has no check");
        let input = std::fs::read(&input_path).unwrap();
        let run = |src: &[u8]| fix_with(src, &hint, &Options::default(), &[], &rules, None);

        let fixed = run(&input);
        assert_clean(id, "input", &fixed);
        if bless {
            std::fs::write(&expected_path, output(&fixed)).unwrap();
        }
        let expected = std::fs::read_to_string(&expected_path).unwrap();
        assert_eq!(
            output(&fixed),
            expected,
            "{id}: input does not fix to expected"
        );
        assert!(
            fixed.rewrites.iter().any(|w| w.rule == id),
            "{id} makes no rewrite"
        );
        assert_eq!(fixed.result.status, Status::Formatted, "{id}");

        // F.8: nothing is left to rewrite, and the output is formatted
        let again = run(expected.as_bytes());
        assert_clean(id, "expected", &again);
        assert_eq!(output(&again), expected, "{id}: not idempotent");
        assert!(again.rewrites.is_empty(), "{id}: {:?}", again.rewrites);
        let formatted = format(expected.as_bytes(), &hint, &Options::default());
        assert_eq!(
            formatted.output.as_deref(),
            Some(expected.as_bytes()),
            "{id}"
        );
    }
}

#[test]
fn fix_rules() {
    let dirs = fixture_dirs();
    for id in IDS.iter().chain(&["all"]) {
        assert!(dirs.iter().any(|d| d == id), "no fixture directory {id}");
    }
    let bless = std::env::var_os("ORIGAMI_BLESS").is_some();
    for dir in &dirs {
        assert!(
            dir == "all" || IDS.contains(&id_of(dir)),
            "{dir} is no rule"
        );
        let path = base().join(dir);
        let input_path = path.join("input.prog.abap");
        let expected_path = path.join("expected.prog.abap");
        let hint = LanguageHint::Path(input_path.to_string_lossy().into_owned());
        let rules = rules_of(dir);
        let release = release_of(dir);
        let input = std::fs::read(&input_path).unwrap();

        let fixed = run(&input, &hint, &rules, release);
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
        let again = run(expected.as_bytes(), &hint, &rules, release);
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
    let release = release_of("all");
    let all = output(&run(&input, &hint, &rules_of("all"), release));
    let none = output(&run(&input, &hint, &[], release));
    assert_ne!(all, none);
    for off in IDS {
        let rules: Vec<FixRule> = IDS
            .iter()
            .filter(|id| **id != off)
            .map(|id| rule(id))
            .collect();
        let f = run(&input, &hint, &rules, release);
        assert!(f.rewrites.iter().all(|w| w.rule != off), "{off}");
        assert_ne!(output(&f), all, "{off} changes nothing in `all`");
    }
}

// ---- fix_explained ----------------------------------------------------------

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

/// The notes of `fix_explained` are those of `explain` for the rewritten
/// source, the source `fix` hands to the formatter, and the result is that
/// of `fix`.
#[test]
fn fix_explained_explains_the_rewritten_source() {
    let opts = Options::default();
    let mut noted = 0;
    for dir in fixture_dirs() {
        let dir = dir.as_str();
        let input = std::fs::read(base().join(dir).join("input.prog.abap")).unwrap();
        let rules = rules_of(dir);
        let release = release_of(dir);
        let (f, notes) = fix_explained(&input, &abap(), &opts, &rules, release);
        assert_eq!(f, run(&input, &abap(), &rules, release), "{dir}");
        let text = origami_fix::rewrite(std::str::from_utf8(&input).unwrap(), &rules, release)
            .text
            .expect("rewritten");
        let e = explain(text.as_bytes(), &abap(), &opts, &[]);
        assert_eq!(notes, e.notes, "{dir}");
        noted += notes.len();
    }
    assert!(noted > 0, "no fixture has a break note");
}

/// A statement that is rewritten and broken has both: the line of each
/// rewrite is a line of the note of the break.
#[test]
fn a_rewritten_and_broken_statement_has_notes_on_the_same_lines() {
    let src = "IF lv_aaaaaaaaaaaaaaaaaaaa EQ lv_bbbbbbbbbbbbbbbbbbbbbbbb AND NOT lv_cccccccccccccccccccc IS INITIAL OR lv_e NE lv_f.\nENDIF.\n";
    let opts = Options::default();
    let (f, notes) = fix_explained(src.as_bytes(), &abap(), &opts, &rules_of("all"), None);
    let out = output(&f);
    assert_eq!(f.rewrites.len(), 3, "{:?}", f.rewrites);
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["ABAP-COND-001: condition split before AND, OR"]);
    // The lines are those of the output, which ends with `ENDIF.`.
    let lines = notes[0].lines.clone();
    assert_eq!(lines, 1..=out.lines().count() as u32 - 1, "{out}");
    for r in &f.rewrites {
        assert!(lines.contains(&r.at.line), "{r:?}\n{out}");
        let word = out[r.at.offset as usize..].split_whitespace().next();
        assert!(["=", "<>", "NOT"].contains(&word.unwrap()), "{r:?}\n{out}");
    }
    // The plain run explains the same break for the input.
    let plain = explain(src.as_bytes(), &abap(), &opts, &[]);
    assert_eq!(plain.notes.len(), 1);
    assert_eq!(plain.notes[0].text, notes[0].text);
}

/// Without a rewrite the notes are those of `explain` for the input.
#[test]
fn fix_explained_without_a_rewrite_explains_the_input() {
    let opts = Options::default();
    let long = "IF lv_aaaaaaaaaaaaaaaaaaaa = lv_bbbbbbbbbbbbbbbbbbbbbbbb AND lv_c = lv_dddddddddddddddddddd OR lv_e <> lv_f.\nENDIF.\n";
    let cds = "define view entity ZI_A as select from zt { key a, b }\n";
    let by_name = LanguageHint::Path("zi_a.ddls.asddls".into());
    for (src, hint) in [
        (long, abap()),
        (cds, by_name),
        ("lv_a = 1.  lv_b = 2.\n", abap()),
        ("lv_a = 1\n", abap()),
    ] {
        let (f, notes) = fix_explained(src.as_bytes(), &hint, &opts, &rules_of("all"), None);
        let e = explain(src.as_bytes(), &hint, &opts, &[]);
        assert_eq!(f.result, e.result, "{src}");
        assert!(f.rewrites.is_empty());
        assert_eq!(notes, e.notes, "{src}");
    }
    // No notes for a source with an error, and for one that does not change.
    let (f, notes) = fix_explained(b"lv_a = 1\n", &abap(), &opts, &rules_of("all"), None);
    assert_eq!(f.result.status, Status::Error);
    assert!(notes.is_empty());
    let (f, notes) = fix_explained(
        b"IF a = b.\nENDIF.\n",
        &abap(),
        &opts,
        &rules_of("all"),
        None,
    );
    assert_eq!(f.result.status, Status::Unchanged);
    assert!(notes.is_empty());
}
