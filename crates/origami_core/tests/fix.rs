//! The fix invariants F.1 to F.10 of docs/REWRITES.md, with test-only rules:
//! one correct rule per kind of change (replace, move, remove) and faulty
//! rules that the checker must reject. A rejected statement keeps its input
//! (W005), so its output is what `format` makes of the input.

use origami_abap::kinds::{COLON, COMMA, OPAQUE, WORD};
use origami_core::{
    Code, FixRule, Fixed, Language, LanguageHint, Options, Status, explain, fix, fix_explained,
    format,
};
use origami_fix::{Change, Edit, Step, Transition, Violation, rewrite};
use origami_syntax::{SourceText, TokenIndex, TriviaPosition, equivalent};
use std::path::Path;

// ---- test-only rules --------------------------------------------------------

fn is_word(step: &Step, i: usize, w: &str) -> bool {
    let t = &step.tokens()[i];
    t.kind == WORD && t.text(&step.text).eq_ignore_ascii_case(w)
}

fn has_trailing(step: &Step, i: usize) -> bool {
    step.comments(TokenIndex(i as u32), TriviaPosition::Trailing)
        .next()
        .is_some()
}

/// `EQ` between two unglued tokens of an `IF` statement.
fn eq_places(step: &Step) -> Vec<usize> {
    let t = step.tokens();
    step.statements
        .iter()
        .filter(|s| is_word(step, s.start, "IF"))
        .flat_map(|s| s.start + 1..s.end - 1)
        .filter(|&i| is_word(step, i, "EQ") && !t[i].glued && !t[i + 1].glued)
        .collect()
}

fn replace(rule: &'static str, i: usize, text: &str, names: Vec<usize>) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(i as u32),
        change: Change::Replace(text.into()),
        names: names.into_iter().map(|k| TokenIndex(k as u32)).collect(),
    }
}

/// Correct replace: `EQ` becomes `=`.
fn eq_edits(step: &Step) -> Vec<Edit> {
    eq_places(step)
        .into_iter()
        .map(|i| replace("TEST-EQ", i, "=", vec![i]))
        .collect()
}

fn fail(m: &str) -> Violation {
    Violation::new("F.3", m)
}

/// Replace check: the anchor is `EQ` and only it is named, and it is `=`
/// afterwards with kind and glue unchanged.
fn replace_check(t: &Transition, e: &Edit, from: &str, to: &str) -> Result<(), Violation> {
    let a = e.anchor;
    let b = t.after_index(a).ok_or_else(|| fail("anchor gone"))?;
    let (x, y) = (t.before.token(a), t.after.token(b));
    if e.names != [a]
        || !t.before.token_text(a).eq_ignore_ascii_case(from)
        || t.after.token_text(b) != to
        || x.kind != y.kind
        || x.glued != y.glued
    {
        return Err(fail("not the pattern"));
    }
    Ok(())
}

fn eq_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    replace_check(t, e, "EQ", "=")
}

/// Correct move: `IF NOT x IS INITIAL.` becomes `IF x IS NOT INITIAL.`
fn not_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| {
            s.len() == 6
                && is_word(step, s.start, "IF")
                && is_word(step, s.start + 1, "NOT")
                && is_word(step, s.start + 3, "IS")
                && is_word(step, s.start + 4, "INITIAL")
                && !(has_trailing(step, s.start + 1) && has_trailing(step, s.start))
        })
        .map(|s| {
            let n = TokenIndex(s.start as u32 + 1);
            Edit {
                rule: "TEST-MOVE",
                anchor: n,
                change: Change::MoveAfter(TokenIndex(n.0 + 2)),
                names: vec![n, TokenIndex(n.0 + 2), TokenIndex(n.0 + 3)],
            }
        })
        .collect()
}

fn not_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let n = e.anchor;
    let (is, p) = (TokenIndex(n.0 + 2), TokenIndex(n.0 + 3));
    let at = |i| t.after_index(i).map(|k: TokenIndex| k.0);
    let (Some(a), Some(b), Some(c)) = (at(is), at(n), at(p)) else {
        return Err(fail("token gone"));
    };
    if e.names != [n, is, p] || b != a + 1 || c != b + 1 {
        return Err(fail("not IS NOT P"));
    }
    Ok(())
}

/// A chain of one: `DATA: x …` with its only colon second and no comma.
fn colon_places(step: &Step, respect_comments: bool) -> Vec<usize> {
    let t = step.tokens();
    step.statements
        .iter()
        .filter(|s| {
            let c = s.start + 1;
            let one = t[s.start..s.end]
                .iter()
                .filter(|x| x.kind == COLON || x.kind == COMMA)
                .count()
                == 1;
            one && s.len() > 3
                && t[c].kind == COLON
                && !(respect_comments && has_trailing(step, c) && has_trailing(step, s.start))
        })
        .map(|s| s.start + 1)
        .collect()
}

fn remove(rule: &'static str, c: usize) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(c as u32),
        change: Change::Remove,
        names: vec![TokenIndex(c as u32), TokenIndex(c as u32 + 1)],
    }
}

/// Correct remove: the colon goes, the token after it is unglued.
fn colon_edits(step: &Step) -> Vec<Edit> {
    colon_places(step, true)
        .into_iter()
        .map(|c| remove("TEST-REMOVE", c))
        .collect()
}

fn colon_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let c = e.anchor;
    let a = TokenIndex(c.0 + 1);
    let b = t.after_index(a).ok_or_else(|| fail("token gone"))?;
    if e.names != [c, a]
        || t.before.token(c).kind != COLON
        || t.after_index(c).is_some()
        || t.after.token(b).glued
    {
        return Err(fail("not a removed colon"));
    }
    Ok(())
}

const EQ: FixRule = FixRule {
    id: "TEST-EQ",
    edits: eq_edits,
    check: Some(eq_check),
};
const MOVE: FixRule = FixRule {
    id: "TEST-MOVE",
    edits: not_edits,
    check: Some(not_check),
};
const REMOVE: FixRule = FixRule {
    id: "TEST-REMOVE",
    edits: colon_edits,
    check: Some(colon_check),
};

/// Runs after TEST-EQ and only finds what it wrote: `=` becomes `<>`.
const NE_AFTER_EQ: FixRule = FixRule {
    id: "TEST-NE",
    edits: |step| {
        let t = step.tokens();
        (0..t.len())
            .filter(|&i| is_word(step, i, "=") && !t[i].glued)
            .map(|i| replace("TEST-NE", i, "<>", vec![i]))
            .collect()
    },
    check: Some(|t, e| replace_check(t, e, "=", "<>")),
};

// Faulty rules.

/// Changes `EQ` without naming it when the right operand is `zbad`.
const UNNAMED: FixRule = FixRule {
    id: "TEST-UNNAMED",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| {
                let bad = step.token_text(TokenIndex(i as u32 + 1)) == "zbad";
                replace("TEST-UNNAMED", i, "=", if bad { vec![] } else { vec![i] })
            })
            .collect()
    },
    check: Some(eq_check),
};

/// Removes a colon even when it and the token before it both carry an
/// end-of-line comment, which merges the two comments into one.
const DROPS_COMMENT: FixRule = FixRule {
    id: "TEST-DROP",
    edits: |step| {
        colon_places(step, false)
            .into_iter()
            .map(|c| remove("TEST-DROP", c))
            .collect()
    },
    check: Some(colon_check),
};

/// Rewrites a macro body.
const VERBATIM: FixRule = FixRule {
    id: "TEST-VERBATIM",
    edits: |step| {
        let t = step.tokens();
        (0..t.len())
            .filter(|&i| t[i].kind == OPAQUE)
            .map(|i| replace("TEST-VERBATIM", i, "\n  x = y.\n", vec![i]))
            .collect()
    },
    check: Some(|_, _| Ok(())),
};

/// Names the period of `IF` statements that contain `zbad`.
const PERIOD_NAMED: FixRule = FixRule {
    id: "TEST-PERIOD",
    edits: |step| {
        step.statements
            .iter()
            .filter(|s| (s.start..s.end).any(|i| step.token_text(TokenIndex(i as u32)) == "zbad"))
            .map(|s| replace("TEST-PERIOD", s.end - 1, ".", vec![s.end - 1]))
            .collect()
    },
    check: Some(|_, _| Ok(())),
};

/// Moves `NOT` into the next statement.
const ACROSS: FixRule = FixRule {
    id: "TEST-ACROSS",
    edits: |step| {
        not_edits(step)
            .into_iter()
            .map(|e| Edit {
                rule: "TEST-ACROSS",
                change: Change::MoveAfter(TokenIndex(e.anchor.0 + 5)),
                ..e
            })
            .collect()
    },
    check: Some(|_, _| Ok(())),
};

/// A correct rule whose check is not registered.
const NO_CHECK: FixRule = FixRule { check: None, ..EQ };

/// Writes `==`, which its check rejects.
const WRONG_AFTER: FixRule = FixRule {
    id: "TEST-WRONG",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| replace("TEST-WRONG", i, "==", vec![i]))
            .collect()
    },
    check: Some(eq_check),
};

/// Writes an unterminated literal: the rewritten file does not lex, which
/// no statement explains.
const BREAKS_FILE: FixRule = FixRule {
    id: "TEST-FILE",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| replace("TEST-FILE", i, "'", vec![i]))
            .collect()
    },
    check: Some(eq_check),
};

const PANICS: FixRule = FixRule {
    id: "TEST-PANIC",
    edits: |_| panic!("rule bug"),
    check: None,
};

// ---- helpers ---------------------------------------------------------------

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

fn run(src: &str, rules: &[FixRule]) -> Fixed {
    fix(src.as_bytes(), &abap(), &Options::default(), rules)
}

fn output(f: &Fixed) -> String {
    String::from_utf8(f.result.output.clone().expect("output")).unwrap()
}

/// What `format` makes of `src`.
fn formatted(src: &str) -> String {
    let r = format(src.as_bytes(), &abap(), &Options::default());
    String::from_utf8(r.output.expect("output")).unwrap()
}

fn w005(f: &Fixed) -> Vec<&str> {
    f.result
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::W005)
        .map(|d| d.message.as_str())
        .collect()
}

/// The rewritten source, before formatting.
fn rewritten(src: &str, rules: &[FixRule]) -> String {
    rewrite(src, rules).text.expect("rewritten")
}

/// W005 once, naming `rule` and `invariant`, and the output is what
/// `format` makes of `expected`.
fn assert_discarded(f: &Fixed, rule: &str, invariant: &str, expected: &str) {
    let w = w005(f);
    assert_eq!(w.len(), 1, "{:?}", f.result.diagnostics);
    assert!(w[0].contains(rule) && w[0].contains(invariant), "{}", w[0]);
    assert_eq!(output(f), formatted(expected));
}

// ---- the empty rule list and other languages ---------------------------------

fn rule_inputs() -> Vec<(String, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rules");
    let mut inputs = Vec::new();
    for rule in std::fs::read_dir(dir).unwrap() {
        for f in std::fs::read_dir(rule.unwrap().path()).unwrap() {
            let path = f.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("input.") {
                inputs.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    assert!(inputs.len() > 50);
    inputs
}

#[test]
fn fix_without_rules_is_format() {
    let opts = Options::default();
    for (name, input) in rule_inputs() {
        let hint = LanguageHint::Path(name.clone());
        let f = fix(&input, &hint, &opts, &[]);
        assert_eq!(f.result, format(&input, &hint, &opts), "{name}");
        assert!(f.rewrites.is_empty());
    }
}

#[test]
fn fix_of_other_languages_is_format() {
    let opts = Options::default();
    for (name, input) in rule_inputs() {
        let hint = LanguageHint::Path(name.clone());
        if format(&input, &hint, &opts).language == Some(Language::Abap) {
            continue;
        }
        let f = fix(&input, &hint, &opts, &[EQ, MOVE, REMOVE, BREAKS_FILE]);
        assert_eq!(f.result, format(&input, &hint, &opts), "{name}");
    }
}

#[test]
fn fix_without_edits_is_format() {
    let src = "IF a = b.\nENDIF.\n";
    let f = run(src, &[EQ, MOVE, REMOVE]);
    assert_eq!(
        f.result,
        format(src.as_bytes(), &abap(), &Options::default())
    );
}

// ---- F.1 ---------------------------------------------------------------------

#[test]
fn f1_each_rewrite_names_its_rule_and_place_in_the_output() {
    // TEST-EQ runs before TEST-REMOVE, whose removed colon moves the `=`
    // one token to the front; its place follows. Places are in the output,
    // where `format` puts a blank line after the declaration.
    let src = "DATA: lv TYPE i.\nIF lv EQ 1.\nENDIF.\n";
    let f = run(src, &[REMOVE, EQ]);
    let out = output(&f);
    assert_eq!(out, formatted("DATA lv TYPE i.\nIF lv = 1.\nENDIF.\n"));
    let found: Vec<(&str, u32, u32)> = f
        .rewrites
        .iter()
        .map(|r| (r.rule, r.at.line, r.at.column))
        .collect();
    assert_eq!(found, [("TEST-REMOVE", 1, 6), ("TEST-EQ", 3, 7)]);
    assert!(out[f.rewrites[1].at.offset as usize..].starts_with("= 1"));
    assert!(out[f.rewrites[0].at.offset as usize..].starts_with("lv"));
}

// ---- F.2 ---------------------------------------------------------------------

#[test]
fn f2_a_change_to_a_token_no_edit_names_is_discarded() {
    let src = "IF a EQ b.\nENDIF.\nIF c EQ zbad.\nENDIF.\n";
    let f = run(src, &[UNNAMED]);
    assert_discarded(
        &f,
        "TEST-UNNAMED",
        "F.2",
        "IF a = b.\nENDIF.\nIF c EQ zbad.\nENDIF.\n",
    );
    let d = f
        .result
        .diagnostics
        .iter()
        .find(|d| d.code == Code::W005)
        .unwrap();
    assert_eq!((d.range.start.line, d.range.end.line), (3, 3));
}

#[test]
fn f2_an_unnamed_token_after_a_removed_one_keeps_its_glue() {
    // Names only the colon: the token after it loses its glue unnamed.
    const COLON_ONLY: FixRule = FixRule {
        id: "TEST-COLON-ONLY",
        edits: |step| {
            colon_places(step, true)
                .into_iter()
                .map(|c| Edit {
                    names: vec![TokenIndex(c as u32)],
                    ..remove("TEST-COLON-ONLY", c)
                })
                .collect()
        },
        check: Some(|_, _| Ok(())),
    };
    let src = "WRITE:/10 lv_text.\n";
    assert_discarded(&run(src, &[COLON_ONLY]), "TEST-COLON-ONLY", "F.2", src);
}

#[test]
fn w005_once_per_statement() {
    let src = "IF a EQ zbad AND c EQ zbad.\nENDIF.\n";
    assert_discarded(&run(src, &[UNNAMED]), "TEST-UNNAMED", "F.2", src);
}

// ---- F.3 ---------------------------------------------------------------------

#[test]
fn f3_a_rule_without_a_registered_check_changes_nothing() {
    let src = "IF a EQ b.\nENDIF.\n";
    assert_discarded(&run(src, &[NO_CHECK]), "TEST-EQ", "F.3", src);
}

#[test]
fn f3_the_rules_check_rejects_a_wrong_after() {
    let src = "IF a EQ b.\nENDIF.\n";
    assert_discarded(&run(src, &[WRONG_AFTER]), "TEST-WRONG", "F.3", src);
}

#[test]
fn registry_holds_the_first_three_rules() {
    let ids: Vec<&str> = origami_fix::rule_ids().collect();
    assert_eq!(ids, ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]);
    assert!(origami_fix::rule("ABAP-FIX-001").is_some());
    assert!(origami_fix::rule("ABAP-FIX-004").is_none());
}

// ---- F.4 ---------------------------------------------------------------------

#[test]
fn f4_comments_of_a_moved_token_go_to_its_neighbours() {
    let cases = [
        // Trailing: now trails the token before (REWRITES.md example).
        (
            "IF NOT \" still needed?\n           a IS INITIAL.\nENDIF.\n",
            "IF \" still needed?\n           a IS NOT INITIAL.\nENDIF.\n",
        ),
        // Leading: now leads the first token of the operand.
        (
            "IF\n  \" why\n  NOT a IS INITIAL.\nENDIF.\n",
            "IF\n  \" why\n  a IS NOT INITIAL.\nENDIF.\n",
        ),
        // Behind the comment that trails IS, in front of the one leading P.
        (
            "IF NOT a IS \" t\n  INITIAL.\nENDIF.\n",
            "IF a IS \" t\nNOT INITIAL.\nENDIF.\n",
        ),
        (
            "IF NOT a IS\n  \" lead\n  INITIAL.\nENDIF.\n",
            "IF a IS NOT\n  \" lead\n  INITIAL.\nENDIF.\n",
        ),
    ];
    for (src, expected) in cases {
        assert_eq!(rewritten(src, &[MOVE]), expected);
        let f = run(src, &[MOVE]);
        assert!(w005(&f).is_empty(), "{:?}", f.result.diagnostics);
        assert_eq!(output(&f), formatted(expected));
    }
}

#[test]
fn f4_comments_of_a_removed_token_go_to_its_neighbours() {
    let cases = [
        (
            "DATA: \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
            "DATA \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
        ),
        (
            "DATA\n  \" lead\n  : lv TYPE i.\n",
            "DATA\n  \" lead\n  lv TYPE i.\n",
        ),
        // A comment that already trailed the keyword is not touched.
        ("DATA \" c\n  : lv TYPE i.\n", "DATA \" c\n  lv TYPE i.\n"),
        ("WRITE:/10 lv_text.\n", "WRITE /10 lv_text.\n"),
        ("DATA:\n  lv TYPE i.\n", "DATA\n  lv TYPE i.\n"),
    ];
    for (src, expected) in cases {
        assert_eq!(rewritten(src, &[REMOVE]), expected);
        let f = run(src, &[REMOVE]);
        assert!(w005(&f).is_empty(), "{:?}", f.result.diagnostics);
        assert_eq!(output(&f), formatted(expected));
    }
}

#[test]
fn f4_a_dropped_comment_is_discarded() {
    // Two end-of-line comments cannot trail one token; written anyway, they
    // become one comment.
    let src = "DATA \" c1\n  : \" c2\n  lv TYPE i.\nDATA: lw TYPE i.\n";
    assert_discarded(
        &run(src, &[DROPS_COMMENT]),
        "TEST-DROP",
        "F.4",
        "DATA \" c1\n  : \" c2\n  lv TYPE i.\nDATA lw TYPE i.\n",
    );
}

#[test]
fn f4_a_named_pragma_is_discarded() {
    const PRAGMA_NAMED: FixRule = FixRule {
        id: "TEST-PRAGMA",
        edits: |step| {
            eq_places(step)
                .into_iter()
                .map(|i| replace("TEST-PRAGMA", i, "=", vec![i, i + 1]))
                .collect()
        },
        check: Some(|_, _| Ok(())),
    };
    let src = "IF a EQ ##NEEDED b.\nENDIF.\n";
    assert_discarded(&run(src, &[PRAGMA_NAMED]), "TEST-PRAGMA", "F.4", src);
}

// ---- F.5 ---------------------------------------------------------------------

#[test]
fn f5_a_verbatim_region_is_never_edited() {
    let src = "DEFINE m.\n  x EQ y.\nEND-OF-DEFINITION.\n";
    assert_discarded(&run(src, &[VERBATIM]), "TEST-VERBATIM", "F.5", src);
}

// ---- F.6 ---------------------------------------------------------------------

#[test]
fn f6_an_edit_that_names_a_period_is_discarded() {
    let src = "IF a EQ zbad.\nENDIF.\nIF a EQ b.\nENDIF.\n";
    let f = run(src, &[EQ, PERIOD_NAMED]);
    // All edits of the statement go, those of the earlier step too.
    assert_discarded(
        &f,
        "TEST-PERIOD",
        "F.6",
        "IF a EQ zbad.\nENDIF.\nIF a = b.\nENDIF.\n",
    );
}

#[test]
fn f6_an_edit_across_statements_is_discarded() {
    let src = "IF NOT a IS INITIAL.\nENDIF.\n";
    assert_discarded(&run(src, &[ACROSS]), "TEST-ACROSS", "F.6", src);
}

#[test]
fn a_difference_outside_statements_discards_the_file() {
    let src = "DATA: lv TYPE i.\nIF a EQ b.\nENDIF.\n";
    let f = run(src, &[REMOVE, BREAKS_FILE]);
    assert_discarded(&f, "TEST-FILE", "F.2", src);
    assert!(w005(&f)[0].contains("this file"));
    assert!(f.rewrites.is_empty());
}

// ---- F.7 ---------------------------------------------------------------------

#[test]
fn f7_rules_run_in_id_order_each_on_the_output_before() {
    // TEST-NE only finds the `=` that TEST-EQ wrote, and its check only
    // passes against its own step's input, where the token is `=`.
    let src = "IF a EQ b.\nENDIF.\n";
    let f = run(src, &[NE_AFTER_EQ, EQ, EQ]);
    assert!(w005(&f).is_empty(), "{:?}", f.result.diagnostics);
    assert_eq!(output(&f), formatted("IF a <> b.\nENDIF.\n"));
    let rules: Vec<&str> = f.rewrites.iter().map(|r| r.rule).collect();
    assert_eq!(rules, ["TEST-EQ", "TEST-NE"]);
}

// ---- F.8 ---------------------------------------------------------------------

#[test]
fn f8_fix_is_idempotent() {
    let rules = [EQ, MOVE, REMOVE, NE_AFTER_EQ];
    let src = "IF NOT x IS INITIAL.\n  DATA: lv TYPE i.\nENDIF.\nIF a EQ b.\nENDIF.\n";
    let once = output(&run(src, &rules));
    let normalized = SourceText::decode(once.as_bytes()).unwrap();
    assert!(rewrite(normalized.text(), &rules).applied.is_empty());
    let twice = run(&once, &rules);
    assert_eq!(output(&twice), once);
    assert!(twice.rewrites.is_empty());
}

// ---- F.9 ---------------------------------------------------------------------

#[test]
fn f9_a_structural_error_is_neither_rewritten_nor_formatted() {
    let src = "DATA: lv TYPE i.\nIF a EQ b.\n";
    let f = run(src, &[EQ, REMOVE]);
    assert_eq!(f.result.status, Status::Error);
    assert_eq!(f.result.output, None);
    assert!(f.result.has(Code::E004));
    assert!(w005(&f).is_empty());
    assert_eq!(
        f.result,
        format(src.as_bytes(), &abap(), &Options::default())
    );
}

// ---- F.10 --------------------------------------------------------------------

#[test]
fn f10_the_self_check_compares_with_the_rewritten_tokens() {
    let src = "IF NOT a IS INITIAL.\nENDIF.\nDATA:lv TYPE i.\n";
    let rules = [EQ, MOVE, REMOVE];
    let f = run(src, &rules);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    assert_eq!(f.result.status, Status::Formatted);
    let lex = |s: &str| origami_abap::lex(&SourceText::from_normalized(s)).unwrap();
    let (out, mid) = (output(&f), rewritten(src, &rules));
    assert!(equivalent(&lex(&mid), &mid, &lex(&out), &out).is_ok());
    assert!(equivalent(&lex(src), src, &lex(&out), &out).is_err());
}

// ---- robustness --------------------------------------------------------------

#[test]
fn a_panicking_rule_is_x002() {
    let f = run("IF a EQ b.\nENDIF.\n", &[PANICS]);
    assert_eq!(f.result.status, Status::Error);
    assert!(f.result.has(Code::X002));
}

#[test]
fn fix_explained_reports_w005_and_explains_what_was_rewritten() {
    let long = "IF lv_aaaaaaaaaaaaaaaaaaaa EQ lv_bbbbbbbbbbbbbbbbbbbbbbbb AND lv_c EQ lv_dddddddddddddddddddd OR lv_e EQ lv_f.\nENDIF.\n";
    // The second statement fails F.2 and keeps its input; both are broken.
    let src = format!("{long}{}", long.replace("lv_f", "zbad"));
    let (f, notes) = fix_explained(src.as_bytes(), &abap(), &Options::default(), &[UNNAMED]);
    assert_eq!(f, run(&src, &[UNNAMED]));
    assert_eq!(w005(&f).len(), 1);
    assert_eq!(f.rewrites.len(), 3);
    let kept = f.result.diagnostics.iter().find(|d| d.code == Code::W005);
    assert_eq!(kept.map(|d| d.range.start.line), Some(3));
    let text = rewritten(&src, &[UNNAMED]);
    let e = explain(text.as_bytes(), &abap(), &Options::default(), &[]);
    assert_eq!(notes, e.notes);
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["ABAP-COND-001: condition split before AND, OR"; 2]);
    // The notes are lines of the output, one construct each: the second
    // starts at the second `IF`.
    let out = output(&f);
    let lines: Vec<&str> = out.lines().collect();
    let second_if = lines.iter().rposition(|l| l.starts_with("IF")).unwrap();
    assert_eq!(*notes[1].lines.start() as usize, second_if + 1);
    assert!(notes[0].lines.end() < notes[1].lines.start());
}

#[test]
fn fix_explained_of_a_panicking_rule_is_x002_without_notes() {
    let (f, notes) = fix_explained(
        b"IF a EQ b.\nENDIF.\n",
        &abap(),
        &Options::default(),
        &[PANICS],
    );
    assert_eq!(f.result.status, Status::Error);
    assert!(f.result.has(Code::X002));
    assert!(f.rewrites.is_empty() && notes.is_empty());
}

#[test]
fn crlf_bom_and_final_newline_are_kept() {
    let src = "\u{feff}IF a EQ b.\r\nENDIF.";
    let f = run(src, &[EQ]);
    let expected = format(
        "\u{feff}IF a = b.\r\nENDIF.".as_bytes(),
        &abap(),
        &Options::default(),
    );
    assert_eq!(f.result.output, expected.output);
    assert!(f.result.changed);
}

#[test]
fn rewritten_but_already_formatted_input_is_changed() {
    let f = run("IF a EQ b.\nENDIF.\n", &[EQ]);
    assert!(f.result.changed);
    assert_eq!(f.result.status, Status::Formatted);
    assert!(
        f.result
            .diagnostics
            .iter()
            .all(|d| d.code != Code::W001 && d.code != Code::X001)
    );
}
