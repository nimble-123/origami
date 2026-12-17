//! The fix invariants F.1 to F.10 of docs/REWRITES.md, with test-only rules:
//! one correct rule for each of the three shapes of the first rules
//! (replace a token, move one, remove one) and faulty rules that the
//! checker must reject. A rejected statement keeps its input (W005), so its
//! output is what `format` makes of the input. Edits that insert, remove
//! and move longer token sequences: `fix_sequences.rs`.

use origami_abap::kinds::{COLON, COMMA, OPAQUE, WORD};
use origami_core::{
    Code, FixRule, Fixed, Language, LanguageHint, Options, Status, explain, fix, fix_explained,
    format,
};
use origami_fix::{Edit, Item, Step, Transition, Violation, rewrite};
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

/// Token `i` replaced by a new token `text`, glued as `i` was.
fn replace(rule: &'static str, step: &Step, i: usize, text: &str) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(i as u32),
        range: i..i + 1,
        with: vec![Item::New {
            text: text.into(),
            glued: step.tokens()[i].glued,
        }],
    }
}

/// Correct replace: `EQ` becomes `=`.
fn eq_edits(step: &Step) -> Vec<Edit> {
    eq_places(step)
        .into_iter()
        .map(|i| replace("TEST-EQ", step, i, "="))
        .collect()
}

fn fail(m: &str) -> Violation {
    Violation::new("F.3", m)
}

/// Replace check: the anchor is `from`, and the edit replaces it alone by a
/// new `to` glued as before, which is a token of the same kind in the
/// output.
fn replace_check(t: &Transition, e: &Edit, from: &str, to: &str) -> Result<(), Violation> {
    let (a, x) = (e.anchor.0 as usize, t.before.token(e.anchor));
    let after = [Item::New {
        text: to.into(),
        glued: x.glued,
    }];
    let out = t.output(e).ok_or_else(|| fail("edit gone"))?;
    if e.range != (a..a + 1)
        || !t.before.token_text(e.anchor).eq_ignore_ascii_case(from)
        || e.with != after
        || t.after.tokens()[out.start].kind != x.kind
    {
        return Err(fail("not the pattern"));
    }
    Ok(())
}

fn eq_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    replace_check(t, e, "EQ", "=")
}

/// Correct move: `IF NOT x IS INITIAL.` becomes `IF x IS NOT INITIAL.`, the
/// `NOT` written anew, so that its comments stay where they were.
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
        .map(|s| not_edit("TEST-MOVE", step, s.start + 1))
        .collect()
}

fn not_edit(rule: &'static str, step: &Step, n: usize) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(n as u32),
        range: n..n + 3,
        with: vec![
            Item::keep(step, n + 1),
            Item::keep(step, n + 2),
            Item::New {
                text: step.token_text(TokenIndex(n as u32)).into(),
                glued: false,
            },
        ],
    }
}

fn not_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let n = e.anchor.0 as usize;
    if *e != not_edit(e.rule, t.before, n) {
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

/// The colon at `c` removed, the token after it unglued.
fn remove(rule: &'static str, c: usize) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(c as u32),
        range: c..c + 2,
        with: vec![Item::Kept {
            token: TokenIndex(c as u32 + 1),
            glued: false,
        }],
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
    let c = e.anchor.0 as usize;
    if *e != remove(e.rule, c) || t.before.tokens()[c].kind != COLON {
        return Err(fail("not a removed colon"));
    }
    Ok(())
}

const EQ: FixRule = FixRule {
    id: "TEST-EQ",
    edits: eq_edits,
    check: Some(eq_check),
    min_release: None,
};
const MOVE: FixRule = FixRule {
    id: "TEST-MOVE",
    edits: not_edits,
    check: Some(not_check),
    min_release: None,
};
const REMOVE: FixRule = FixRule {
    id: "TEST-REMOVE",
    edits: colon_edits,
    check: Some(colon_check),
    min_release: None,
};

/// Runs after TEST-EQ and only finds what it wrote: `=` becomes `<>`.
const NE_AFTER_EQ: FixRule = FixRule {
    id: "TEST-NE",
    edits: |step| {
        let t = step.tokens();
        (0..t.len())
            .filter(|&i| is_word(step, i, "=") && !t[i].glued)
            .map(|i| replace("TEST-NE", step, i, "<>"))
            .collect()
    },
    check: Some(|t, e| replace_check(t, e, "=", "<>")),
    min_release: None,
};

// Faulty rules.

/// Glues the `=` to the token before it when the right operand is `zbad`:
/// written so, it merges with the left operand, a token no edit names.
const UNNAMED: FixRule = FixRule {
    id: "TEST-UNNAMED",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| {
                let mut e = replace("TEST-UNNAMED", step, i, "=");
                if step.token_text(TokenIndex(i as u32 + 1)) == "zbad" {
                    e.with = vec![Item::New {
                        text: "=".into(),
                        glued: true,
                    }];
                }
                e
            })
            .collect()
    },
    check: Some(eq_check),
    min_release: None,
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
    min_release: None,
};

/// Rewrites a macro body.
const VERBATIM: FixRule = FixRule {
    id: "TEST-VERBATIM",
    edits: |step| {
        let t = step.tokens();
        (0..t.len())
            .filter(|&i| t[i].kind == OPAQUE)
            .map(|i| replace("TEST-VERBATIM", step, i, "\n  x = y.\n"))
            .collect()
    },
    check: Some(|_, _| Ok(())),
    min_release: None,
};

/// Names the period of `IF` statements that contain `zbad`.
const PERIOD_NAMED: FixRule = FixRule {
    id: "TEST-PERIOD",
    edits: |step| {
        step.statements
            .iter()
            .filter(|s| (s.start..s.end).any(|i| step.token_text(TokenIndex(i as u32)) == "zbad"))
            .map(|s| replace("TEST-PERIOD", step, s.end - 1, "."))
            .collect()
    },
    check: Some(|_, _| Ok(())),
    min_release: None,
};

/// Moves `NOT` into the next statement: behind its `ENDIF`.
const ACROSS: FixRule = FixRule {
    id: "TEST-ACROSS",
    edits: |step| {
        not_edits(step)
            .into_iter()
            .map(|e| {
                let n = e.anchor.0 as usize;
                let mut with: Vec<Item> = (n + 1..n + 6).map(|k| Item::keep(step, k)).collect();
                with.push(Item::New {
                    text: "NOT".into(),
                    glued: false,
                });
                Edit {
                    rule: "TEST-ACROSS",
                    range: n..n + 6,
                    with,
                    ..e
                }
            })
            .collect()
    },
    check: Some(|_, _| Ok(())),
    min_release: None,
};

/// A correct rule whose check is not registered.
const NO_CHECK: FixRule = FixRule { check: None, ..EQ };

/// Writes `==`, which its check rejects.
const WRONG_AFTER: FixRule = FixRule {
    id: "TEST-WRONG",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| replace("TEST-WRONG", step, i, "=="))
            .collect()
    },
    check: Some(eq_check),
    min_release: None,
};

/// Writes an unterminated literal: the rewritten file does not lex. Its
/// statement does not lex on its own either, so it is the one to blame.
const BREAKS_FILE: FixRule = FixRule {
    id: "TEST-FILE",
    edits: |step| {
        eq_places(step)
            .into_iter()
            .map(|i| replace("TEST-FILE", step, i, "'"))
            .collect()
    },
    check: Some(eq_check),
    min_release: None,
};

/// Reports an edit whose anchor lies beyond the last token, which no
/// statement explains.
const OUTSIDE: FixRule = FixRule {
    id: "TEST-OUTSIDE",
    edits: |step| {
        let n = step.tokens().len();
        eq_places(step)
            .into_iter()
            .map(|_| Edit {
                rule: "TEST-OUTSIDE",
                anchor: TokenIndex(n as u32 + 1),
                range: n + 1..n + 2,
                with: Vec::new(),
            })
            .collect()
    },
    check: Some(|_, _| Ok(())),
    min_release: None,
};

const PANICS: FixRule = FixRule {
    id: "TEST-PANIC",
    edits: |_| panic!("rule bug"),
    check: None,
    min_release: None,
};

// ---- helpers ---------------------------------------------------------------

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

fn run(src: &str, rules: &[FixRule]) -> Fixed {
    fix(src.as_bytes(), &abap(), &Options::default(), rules, None)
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
    rewrite(src, rules, None).text.expect("rewritten")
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
        let f = fix(&input, &hint, &opts, &[], None);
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
        let f = fix(&input, &hint, &opts, &[EQ, MOVE, REMOVE, BREAKS_FILE], None);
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
    // A range of the colon only: the token after it is outside the range
    // and keeps its glue, so it merges with the token before the colon.
    const COLON_ONLY: FixRule = FixRule {
        id: "TEST-COLON-ONLY",
        edits: |step| {
            colon_places(step, true)
                .into_iter()
                .map(|c| Edit {
                    range: c..c + 1,
                    with: Vec::new(),
                    ..remove("TEST-COLON-ONLY", c)
                })
                .collect()
        },
        check: Some(|_, _| Ok(())),
        min_release: None,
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
fn the_cds_registry_holds_cds_fix_001_for_ddls_and_ddlx_with_its_check() {
    let ids: Vec<&str> = origami_fix::cds::rule_ids().collect();
    assert_eq!(ids, ["CDS-FIX-001"]);
    let r = origami_fix::cds::rule("CDS-FIX-001").unwrap();
    assert!(r.check.is_some());
    assert_eq!(
        r.kinds,
        [origami_core::Language::Ddls, origami_core::Language::Ddlx]
    );
    assert!(origami_fix::cds::rule("CDS-FIX-002").is_none());
    // The ABAP registry does not hold it.
    assert!(origami_fix::rule("CDS-FIX-001").is_none());
}

#[test]
fn registry_holds_the_specified_rules() {
    let ids: Vec<&str> = origami_fix::rule_ids().collect();
    assert_eq!(
        ids,
        [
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
            "ABAP-FIX-045"
        ]
    );
    assert!(origami_fix::rule("ABAP-FIX-001").is_some());
    // not planned, not specified as rules
    assert!(origami_fix::rule("ABAP-FIX-035").is_none());
    assert!(origami_fix::rule("ABAP-FIX-036").is_none());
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
                .map(|i| Edit {
                    range: i..i + 2,
                    ..replace("TEST-PRAGMA", step, i, "=")
                })
                .collect()
        },
        check: Some(|_, _| Ok(())),
        min_release: None,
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
    let f = run(src, &[REMOVE, OUTSIDE]);
    assert_discarded(&f, "TEST-OUTSIDE", "F.1", src);
    assert!(w005(&f)[0].contains("this file"));
    assert!(f.rewrites.is_empty());
}

#[test]
fn a_file_that_does_not_lex_is_blamed_on_the_statement_that_breaks_it() {
    let src = "DATA: lv TYPE i.\nIF a EQ b.\nENDIF.\n";
    let f = run(src, &[REMOVE, BREAKS_FILE]);
    assert_discarded(
        &f,
        "TEST-FILE",
        "F.2",
        "DATA lv TYPE i.\nIF a EQ b.\nENDIF.\n",
    );
    assert!(w005(&f)[0].contains("this statement"));
    assert_eq!(f.rewrites.len(), 1);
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
    assert!(rewrite(normalized.text(), &rules, None).applied.is_empty());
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
    let (f, notes) = fix_explained(
        src.as_bytes(),
        &abap(),
        &Options::default(),
        &[UNNAMED],
        None,
    );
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
        None,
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

// ---- idempotence on the cases stress seed 575 found -----------------------------

/// `fix` with the registered rules `ids` at the options of a stress run,
/// then again over its output: no W005, X001 or X002, and the second run
/// changes nothing (F.8).
#[track_caller]
fn stable(src: &str, ids: &[&str], width: u16, indent: u8, case: origami_core::Case) {
    let mut opts = Options::default();
    opts.lang.line_width = width;
    opts.lang.indent_width = indent;
    opts.lang.abap_keyword_case = case;
    stable_with(src, ids, &opts);
}

/// `stable` at the options `opts`.
#[track_caller]
fn stable_with(src: &str, ids: &[&str], opts: &Options) {
    let opts = opts.clone();
    let rules: Vec<FixRule> = ids
        .iter()
        .map(|id| origami_fix::rule(id).unwrap())
        .collect();
    let hint = LanguageHint::Explicit(Language::Abap);
    let release = origami_core::AbapRelease::parse("7.58");
    let f = fix(src.as_bytes(), &hint, &opts, &rules, release);
    assert!(
        f.result
            .diagnostics
            .iter()
            .all(|d| !matches!(d.code, Code::W005 | Code::X001 | Code::X002)),
        "{:?}",
        f.result.diagnostics
    );
    let out = f.result.output.expect("output");
    let again = fix(&out, &hint, &opts, &rules, release);
    assert!(again.rewrites.is_empty(), "F.8: {:?}", again.rewrites);
    assert_eq!(again.result.output.as_deref(), Some(&out[..]), "F.8");
}

#[test]
fn f8_abap_fix_015_decides_alike_in_any_letter_case() {
    // A second `TYPE` in the element: the row's `TYPE` counts as a word it
    // would add, also once `format` wrote it in lower case.
    let src = "DATA lv_b(2) TYPE c VALUE 'y' !lv_c TYPE string.\n";
    for case in [origami_core::Case::Lower, origami_core::Case::Upper] {
        stable(src, &["ABAP-FIX-015"], 55, 8, case);
    }
}

#[test]
fn f8_abap_fix_022_keeps_an_empty_statement_whose_comment_has_nowhere_to_go() {
    // Only empty statements follow the commented one: they are removed in
    // the same step, so it stays, and ABAP-FIX-032 converts its comment in
    // the first run.
    let src = "INCLUDE zx.\n* note\n....\n";
    let ids = ["ABAP-FIX-022", "ABAP-FIX-032"];
    stable(src, &ids, 160, 8, origami_core::Case::Upper);
    let r = rewrite(src, &[origami_fix::rule("ABAP-FIX-022").unwrap()], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("INCLUDE zx.\n* note\n.\n"));
}

// ---- idempotence on the cases a sweep of stress seeds found -----------------

#[test]
fn f8_abap_fix_032_converts_lines_in_front_of_a_period_in_the_first_run() {
    // `format` puts the period in front of the comment line, which then
    // leads `ENDCLASS`: ABAP-FIX-032 converts it in the first run already.
    // Seeds 595, 599, 605, 609, 617, 623 and 629.
    let src = "CLASS ltc DEFINITION FOR TESTING DURATION SHORT\n* note\n.\nENDCLASS.\n";
    let mut opts = Options::default();
    opts.lang.line_width = 160;
    opts.lang.indent_width = 1;
    opts.lang.abap_keyword_case = origami_core::Case::Upper;
    opts.lang.style = origami_core::Style::Compact;
    stable_with(src, &["ABAP-FIX-032"], &opts);
    let r = rewrite(src, &[origami_fix::rule("ABAP-FIX-032").unwrap()], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("CLASS ltc DEFINITION FOR TESTING DURATION SHORT\n\" note\n.\nENDCLASS.\n")
    );
}

// ---- periods and commas behind a comment (ABAP-SPACE-001) -------------------

/// `src` fixed with the rules `ids`, and stable at the default options.
#[track_caller]
fn fixed_once(src: &str, ids: &[&str]) -> String {
    stable_with(src, ids, &Options::default());
    let rules: Vec<FixRule> = ids
        .iter()
        .map(|id| origami_fix::rule(id).unwrap())
        .collect();
    let release = origami_core::AbapRelease::parse("7.58");
    output(&fix(
        src.as_bytes(),
        &abap(),
        &Options::default(),
        &rules,
        release,
    ))
}

#[test]
fn f8_the_rules_see_a_period_behind_a_comment_where_format_puts_it() {
    // Issue 251: the period on the line after the pseudo comment.
    assert_eq!(
        fixed_once(
            "super->constructor( )             \"#EC NOTEXT\n  .\n",
            &["ABAP-FIX-034"]
        ),
        "super->constructor( ) ##NO_TEXT.\n"
    );
    // a comma, with the next element on its line and on the next one
    for comma in ["  , b TYPE string.\n", "  ,\n  b TYPE string.\n"] {
        assert_eq!(
            fixed_once(
                &format!("DATA: a TYPE string \"#EC NEEDED\n{comma}"),
                &["ABAP-FIX-034"]
            ),
            "DATA: a TYPE string ##NEEDED,\n      b TYPE string.\n"
        );
    }
    // a comment in front of the first token moves nothing
    assert_eq!(
        fixed_once("* note\nCOMMIT\n  .\n", &["ABAP-FIX-034"]),
        "* note\nCOMMIT.\n"
    );
    // a comment line between the pseudo comment and the period: the period
    // stays behind it (ABAP-SPACE-001), and the pseudo comment, which a
    // pragma could not replace in its place, stays too
    assert_eq!(
        fixed_once(
            "x = 'a' \"#EC NOTEXT\n* foo\n\n  .\ny = 1.\n",
            &["ABAP-FIX-034"]
        ),
        "x = 'a' \"#EC NOTEXT\n* foo\n  .\ny = 1.\n"
    );
    // other rules that read or exclude comments
    assert_eq!(
        fixed_once("FORM run.\n  x = 1.\nENDFORM \"run\n.\n", &["ABAP-FIX-033"]),
        "FORM run.\n  x = 1.\nENDFORM.\n"
    );
    assert_eq!(
        fixed_once("CALL METHOD lo_x->run \" go\n  .\n", &["ABAP-FIX-012"]),
        "lo_x->run( ). \" go\n"
    );
}

#[test]
fn f8_a_period_format_leaves_behind_a_comment_stays_for_the_rules() {
    for src in [
        // glued to the next token: W001
        "x = 1 \"#EC NEEDED\n.y = 2.\n",
        // a statement without grammar: W003
        "foo bar baz \"#EC NEEDED\n  .\n",
        // an end-of-line comment of its own
        "x = 1 \"#EC NEEDED\n  . \" note\n",
    ] {
        assert_eq!(fixed_once(src, &["ABAP-FIX-034"]), formatted(src), "{src}");
    }
}

#[test]
fn w005_names_the_place_in_the_input_behind_a_moved_period() {
    let src = "x = 1 \" note\n\n  .\nIF a EQ b \" note\n  .\nENDIF.\n";
    let f = run(src, &[WRONG_AFTER]);
    let d = f
        .result
        .diagnostics
        .iter()
        .find(|d| d.code == Code::W005)
        .expect("W005");
    let (from, to) = (d.range.start.offset, d.range.end.offset);
    assert_eq!(&src[from as usize..to as usize], "IF a EQ b \" note\n  .");
    assert_eq!(output(&f), formatted(src));
}
