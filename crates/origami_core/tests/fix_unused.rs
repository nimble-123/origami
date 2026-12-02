//! The warning rules ABAP-FIX-043 and ABAP-FIX-044 (docs/REWRITES.md,
//! "Warnings without a change") through `fix`, with their registered checks:
//! the findings are W006 and W007 at the token of the name, the output is
//! what `format` writes, the rewrite rules run first and the warning rules
//! read their output, and no finding is withdrawn (W005).

use origami_core::{
    Code, FixRule, FixSet, FixWarningRule, Fixed, Language, LanguageHint, Options, fix_set,
    fix_set_explained, format,
};

const SRC: &str = "CLASS lcl DEFINITION.
  PUBLIC SECTION.
    METHODS get IMPORTING iv_id TYPE i iv_mode TYPE c OPTIONAL
                EXPORTING es_data TYPE i.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD get.
    DATA lv_count TYPE i.
    DATA lv_x TYPE i.
    CLEAR lv_x.
    es_data = iv_id.
  ENDMETHOD.
ENDCLASS.
";

fn warnings() -> Vec<FixWarningRule> {
    ["ABAP-FIX-043", "ABAP-FIX-044"]
        .iter()
        .map(|id| origami_fix::warning_rule(id).expect("registered"))
        .collect()
}

fn run(src: &str, rules: &[FixRule], warnings: &[FixWarningRule]) -> Fixed {
    let set = FixSet {
        rules,
        warnings,
        ..FixSet::default()
    };
    fix_set(
        src.as_bytes(),
        &LanguageHint::Explicit(Language::Abap),
        &Options::default(),
        &set,
    )
}

/// The code, line, column and message of each W005, W006 and W007.
fn found(f: &Fixed) -> Vec<(Code, u32, u32, String)> {
    f.result
        .diagnostics
        .iter()
        .filter(|d| matches!(d.code, Code::W005 | Code::W006 | Code::W007))
        .map(|d| {
            (
                d.code,
                d.range.start.line,
                d.range.start.column,
                d.message.clone(),
            )
        })
        .collect()
}

#[test]
fn the_findings_are_warnings_at_the_name_and_change_nothing() {
    let f = run(SRC, &[], &warnings());
    assert_eq!(
        found(&f),
        [
            (
                Code::W006,
                3,
                40,
                "ABAP-FIX-043: parameter `IV_MODE` is never used in method `GET`".to_string()
            ),
            (
                Code::W007,
                8,
                10,
                "ABAP-FIX-044: variable `LV_COUNT` is never used".to_string()
            ),
        ]
    );
    // the output is what `format` writes
    let plain = format(
        SRC.as_bytes(),
        &LanguageHint::Explicit(Language::Abap),
        &Options::default(),
    );
    assert_eq!(f.result.output, plain.output);
    assert!(f.rewrites.is_empty());
    // the findings are located for `--review`, without the backticks
    let notes: Vec<&str> = f.findings.iter().map(|x| x.note.as_str()).collect();
    assert_eq!(
        notes,
        [
            "ABAP-FIX-043: parameter IV_MODE is never used in method GET",
            "ABAP-FIX-044: variable LV_COUNT is never used",
        ]
    );
}

#[test]
fn a_rule_that_is_not_switched_on_reports_nothing() {
    assert_eq!(found(&run(SRC, &[], &[])), []);
    let only_043 = [origami_fix::warning_rule("ABAP-FIX-043").unwrap()];
    let f = run(SRC, &[], &only_043);
    assert_eq!(found(&f).len(), 1);
    assert_eq!(found(&f)[0].0, Code::W006);
}

#[test]
fn the_warning_rules_read_what_the_rewrite_rules_leave() {
    // ABAP-FIX-024 removes the only use of `lv_x`: it is reported in the
    // same run, at its place in the rewritten source
    let rules = [origami_fix::rule("ABAP-FIX-024").unwrap()];
    let f = run(SRC, &rules, &warnings());
    let names: Vec<String> = f
        .result
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::W007)
        .map(|d| d.message.clone())
        .collect();
    assert_eq!(
        names,
        [
            "ABAP-FIX-044: variable `LV_COUNT` is never used",
            "ABAP-FIX-044: variable `LV_X` is never used",
        ]
    );
    assert!(!found(&f).iter().any(|d| d.0 == Code::W005));
    // a second run over the output reports the same, and rewrites nothing
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert!(!out.contains("CLEAR"));
    let again = run(&out, &rules, &warnings());
    assert!(again.rewrites.is_empty());
    assert_eq!(
        found(&again).into_iter().map(|d| d.3).collect::<Vec<_>>(),
        found(&f).into_iter().map(|d| d.3).collect::<Vec<_>>()
    );
}

#[test]
fn all_rules_together_report_no_withdrawn_finding() {
    let rules: Vec<FixRule> = origami_fix::rule_ids()
        .filter_map(origami_fix::rule)
        .collect();
    let f = run(SRC, &rules, &warnings());
    assert!(!found(&f).iter().any(|d| d.0 == Code::W005));
    assert!(found(&f).iter().any(|d| d.0 == Code::W006));
}

#[test]
fn the_notes_of_review_place_a_finding_below_its_line() {
    let set = FixSet {
        warnings: &warnings(),
        ..FixSet::default()
    };
    let (f, _notes) = fix_set_explained(
        SRC.as_bytes(),
        &LanguageHint::Explicit(Language::Abap),
        &Options::default(),
        &set,
    );
    let lines: Vec<u32> = f.findings.iter().map(|x| x.at.line).collect();
    assert_eq!(lines, [5, 12]);
}

#[test]
fn a_file_with_a_structural_error_gets_no_finding() {
    let f = run("METHOD m.\n  DATA lv_a TYPE i.\n", &[], &warnings());
    assert_eq!(found(&f), []);
}
