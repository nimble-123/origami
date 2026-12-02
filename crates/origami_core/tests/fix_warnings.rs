//! Warning rules (docs/REWRITES.md, "Warnings without a change") through
//! `fix`, with a test-only rule and check: a confirmed finding is a W006 or
//! W007 at its token in the rewritten source and changes nothing; a finding
//! the check rejects is W005; a file with a structural error and a rule that
//! is not switched on report nothing.

use origami_core::{
    Code, FixRule, FixSet, FixWarningRule, Fixed, Language, LanguageHint, Options, Status, fix_set,
    fix_set_explained, format,
};
use origami_fix::{Edit, Finding, Item, Step, Violation};
use origami_syntax::TokenIndex;

/// The name of each `DATA` statement whose name is a word.
fn data_names(step: &Step) -> Vec<Finding> {
    step.statements
        .iter()
        .filter(|s| s.len() > 2)
        .filter(|s| {
            step.token_text(TokenIndex(s.start as u32))
                .eq_ignore_ascii_case("DATA")
        })
        .map(|s| {
            let token = TokenIndex(s.start as u32 + 1);
            let name = step.token_text(token).to_ascii_uppercase();
            Finding {
                rule: "TEST-UNUSED",
                token,
                message: format!("TEST-UNUSED: variable `{name}` is never used"),
                name,
            }
        })
        .collect()
}

/// Confirms a finding at the name of a `DATA` statement that starts with
/// `lv_unused` and that no other token of the file mentions.
fn unused_check(step: &Step, f: &Finding) -> Result<(), Violation> {
    let i = f.token.0 as usize;
    let s = step
        .statement_of(f.token)
        .map(|s| step.statements[s].clone())
        .ok_or_else(|| Violation::new("TEST.1", "no statement"))?;
    if s.start + 1 != i {
        return Err(Violation::new("TEST.1", "not the name of a DATA statement"));
    }
    let name = step.token_text(f.token);
    if !name.to_ascii_lowercase().starts_with("lv_unused") {
        return Err(Violation::new("TEST.2", "not an lv_unused name"));
    }
    let mentioned = (0..step.tokens().len()).filter(|&k| k != i).any(|k| {
        step.token_text(TokenIndex(k as u32))
            .eq_ignore_ascii_case(name)
    });
    if mentioned {
        return Err(Violation::new("TEST.3", "another token mentions the name"));
    }
    Ok(())
}

const UNUSED: FixWarningRule = FixWarningRule {
    id: "TEST-UNUSED",
    code: Code::W007,
    findings: data_names,
    check: Some(unused_check),
};

/// Test-only rewrite: `CLEAR lv_unused_a.` is removed, so that the warning
/// rule sees that the name is no longer mentioned (as ABAP-FIX-024 can
/// remove the last use of a name).
fn clear_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| {
            s.len() == 3
                && step
                    .token_text(TokenIndex(s.start as u32))
                    .eq_ignore_ascii_case("CLEAR")
        })
        .map(|s| Edit {
            rule: "TEST-CLEAR",
            anchor: TokenIndex(s.start as u32),
            range: s.clone(),
            with: Vec::new(),
        })
        .collect()
}

const CLEAR: FixRule = FixRule {
    id: "TEST-CLEAR",
    edits: clear_edits,
    check: Some(|_, _| Ok(())),
    min_release: None,
};

/// Test-only rewrite: `EQ` becomes `=`.
fn eq_edits(step: &Step) -> Vec<Edit> {
    (0..step.tokens().len())
        .filter(|&i| {
            step.token_text(TokenIndex(i as u32))
                .eq_ignore_ascii_case("EQ")
        })
        .map(|i| Edit {
            rule: "TEST-EQ",
            anchor: TokenIndex(i as u32),
            range: i..i + 1,
            with: vec![Item::New {
                text: "=".into(),
                glued: false,
            }],
        })
        .collect()
}

const EQ: FixRule = FixRule {
    id: "TEST-EQ",
    edits: eq_edits,
    check: Some(|_, _| Ok(())),
    min_release: None,
};

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

fn run(src: &str, rules: &[FixRule], warnings: &[FixWarningRule]) -> Fixed {
    let set = FixSet {
        rules,
        warnings,
        ..FixSet::default()
    };
    fix_set(src.as_bytes(), &abap(), &Options::default(), &set)
}

fn codes(f: &Fixed) -> Vec<Code> {
    f.result.diagnostics.iter().map(|d| d.code).collect()
}

fn output(f: &Fixed) -> String {
    String::from_utf8(f.result.output.clone().unwrap()).unwrap()
}

#[test]
fn a_confirmed_finding_is_a_warning_and_changes_nothing() {
    let src = "DATA lv_unused TYPE i.\nWRITE 1.\n";
    let f = run(src, &[], &[UNUSED]);
    let plain = format(src.as_bytes(), &abap(), &Options::default());
    assert_eq!(f.result.output, plain.output);
    assert_eq!(f.result.changed, plain.changed);
    assert_eq!(f.result.status, plain.status);
    assert!(f.rewrites.is_empty());
    assert_eq!(codes(&f), [Code::W007]);
    let d = &f.result.diagnostics[0];
    assert_eq!(d.message, "TEST-UNUSED: variable `LV_UNUSED` is never used");
    assert_eq!((d.range.start.line, d.range.start.column), (1, 6));
    assert_eq!((d.range.end.line, d.range.end.column), (1, 15));
    assert_eq!(f.findings.len(), 1);
    assert_eq!(f.findings[0].code, Code::W007);
    assert_eq!(f.findings[0].rule, "TEST-UNUSED");
    assert_eq!(
        f.findings[0].note,
        "TEST-UNUSED: variable LV_UNUSED is never used"
    );
}

#[test]
fn a_finding_the_check_rejects_is_withdrawn_as_w005() {
    let src = "DATA lv_unused TYPE i.\nDATA lv_used TYPE i.\nWRITE lv_used.\n";
    let f = run(src, &[], &[UNUSED]);
    assert_eq!(codes(&f), [Code::W005, Code::W007]);
    let w005 = &f.result.diagnostics[0];
    assert_eq!(
        w005.message,
        "Warning of TEST-UNUSED withdrawn: failed check TEST.2 (not an lv_unused name)"
    );
    // The statement that holds the finding's token, in the input.
    assert_eq!((w005.range.start.line, w005.range.start.column), (2, 1));
    assert_eq!((w005.range.end.line, w005.range.end.column), (2, 21));
    assert_eq!(f.findings.len(), 1);
    let plain = format(src.as_bytes(), &abap(), &Options::default());
    assert_eq!(f.result.output, plain.output);
}

#[test]
fn a_rule_without_a_check_reports_only_w005() {
    let rule = FixWarningRule {
        check: None,
        ..UNUSED
    };
    let f = run("DATA lv_unused TYPE i.\n", &[], &[rule]);
    assert_eq!(codes(&f), [Code::W005]);
    assert!(f.findings.is_empty());
}

#[test]
fn a_file_with_a_structural_error_gets_no_finding() {
    for src in [
        "DATA lv_unused TYPE i\n",
        "IF a = b.\nDATA lv_unused TYPE i.\n",
        "DATA lv_unused TYPE i.\nWRITE 'open.\n",
    ] {
        let f = run(src, &[], &[UNUSED]);
        assert_eq!(f.result.status, Status::Error, "{src:?}");
        assert!(
            codes(&f)
                .iter()
                .all(|c| !matches!(c, Code::W005 | Code::W006 | Code::W007)),
            "{src:?}: {:?}",
            codes(&f)
        );
        assert!(f.findings.is_empty());
    }
}

#[test]
fn a_rule_that_is_not_switched_on_reports_nothing() {
    let src = "DATA lv_unused TYPE i.\n";
    let f = run(src, &[EQ], &[]);
    let plain = format(src.as_bytes(), &abap(), &Options::default());
    assert_eq!(f.result, plain);
    assert!(f.findings.is_empty());
}

#[test]
fn warning_rules_run_on_abap_files_only() {
    let src = "define view entity ZI_A as select from a { key a.b as lv_unused }\n";
    let hint = LanguageHint::Path("zi_a.ddls.asddls".into());
    let set = FixSet {
        warnings: &[UNUSED],
        ..FixSet::default()
    };
    let f = fix_set(src.as_bytes(), &hint, &Options::default(), &set);
    assert_eq!(f.result, format(src.as_bytes(), &hint, &Options::default()));
}

#[test]
fn a_warning_rule_sees_the_source_after_the_rewrites() {
    // Before the rewrite, `CLEAR` mentions the name; after it, nothing does.
    let src = "DATA lv_unused_a TYPE i.\nCLEAR lv_unused_a.\nWRITE 1.\n";
    let f = run(src, &[CLEAR], &[UNUSED]);
    assert_eq!(codes(&f), [Code::W007]);
    assert_eq!(output(&f), "DATA lv_unused_a TYPE i.\n\nWRITE 1.\n");
    assert_eq!(f.rewrites.len(), 1);
    // Without the rewrite the check rejects the finding.
    let f = run(src, &[], &[UNUSED]);
    assert_eq!(codes(&f), [Code::W005]);
    assert!(
        f.result.diagnostics[0].message.contains("TEST.3"),
        "{:?}",
        f.result.diagnostics
    );
}

#[test]
fn the_range_is_in_the_rewritten_source_and_the_note_in_the_output() {
    // TEST-EQ rewrites line 2; the formatter indents the declaration.
    let src = "IF 1 EQ 1.\nDATA lv_unused TYPE i.\nENDIF.\n";
    let f = run(src, &[EQ], &[UNUSED]);
    let out = output(&f);
    assert_eq!(out, "IF 1 = 1.\n  DATA lv_unused TYPE i.\nENDIF.\n");
    let d = f
        .result
        .diagnostics
        .iter()
        .find(|d| d.code == Code::W007)
        .unwrap();
    // The rewritten source: `IF 1 = 1.` / `DATA lv_unused TYPE i.`.
    assert_eq!((d.range.start.line, d.range.start.column), (2, 6));
    assert_eq!(d.range.start.offset, 15);
    // The output: indented by two.
    assert_eq!(f.findings.len(), 1);
    let at = f.findings[0].at;
    assert_eq!((at.line, at.column), (2, 8));
    assert_eq!(f.rewrites.len(), 1);
}

#[test]
fn a_run_on_the_output_gives_the_same_findings() {
    let src = "IF 1 EQ 1.\nDATA lv_unused TYPE i.\nENDIF.\n";
    let first = run(src, &[EQ], &[UNUSED]);
    let again = run(&output(&first), &[EQ], &[UNUSED]);
    assert!(again.rewrites.is_empty());
    assert!(!again.result.changed);
    let messages = |f: &Fixed| -> Vec<(Code, String)> {
        f.result
            .diagnostics
            .iter()
            .map(|d| (d.code, d.message.clone()))
            .collect()
    };
    assert_eq!(messages(&first), messages(&again));
    assert_eq!(first.findings, again.findings);
}

/// Under the ID of ABAP-FIX-044 with its registered check: the name of each
/// `DATA` statement as a variable that is never used.
fn local_data(step: &Step) -> Vec<Finding> {
    data_names(step)
        .into_iter()
        .map(|f| Finding {
            rule: "ABAP-FIX-044",
            message: format!("ABAP-FIX-044: variable `{}` is never used", f.name),
            ..f
        })
        .collect()
}

#[test]
fn the_registered_check_of_abap_fix_044_confirms_and_withdraws() {
    let check = origami_fix::checks::WARNING_CHECKS
        .iter()
        .find(|c| c.0 == "ABAP-FIX-044")
        .map(|c| c.1);
    assert!(check.is_some());
    let rule = FixWarningRule {
        id: "ABAP-FIX-044",
        code: Code::W007,
        findings: local_data,
        check,
    };
    let src = "FORM f.\nDATA lv_unused TYPE i.\nDATA lv_used TYPE i.\nWRITE lv_used.\nENDFORM.\n";
    let f = run(src, &[], &[rule]);
    assert_eq!(codes(&f), [Code::W005, Code::W007]);
    assert_eq!(
        f.result.diagnostics[0].message,
        "Warning of ABAP-FIX-044 withdrawn: failed check 044.5 (`lv_used` at token 14 mentions `lv_used`)"
    );
    assert_eq!(
        f.result.diagnostics[1].message,
        "ABAP-FIX-044: variable `LV_UNUSED` is never used"
    );
    let plain = format(src.as_bytes(), &abap(), &Options::default());
    assert_eq!(f.result.output, plain.output);
}

#[test]
fn explained_fix_reports_the_same_findings() {
    let src = "IF 1 EQ 1.\nDATA lv_unused TYPE i.\nENDIF.\n";
    let set = FixSet {
        rules: &[EQ],
        warnings: &[UNUSED],
        ..FixSet::default()
    };
    let (f, _) = fix_set_explained(src.as_bytes(), &abap(), &Options::default(), &set);
    assert_eq!(f, run(src, &[EQ], &[UNUSED]));
}
