//! Edits that remove or split statements (docs/REWRITES.md, "Edits", engine
//! stage E2), with test-only rules in miniature of the shapes ABAP-FIX-022
//! to 026 need: removed statements, chains unchained with converted commas,
//! a statement split with new periods; the comments and line breaks around
//! them; faulty edits that the generic checker must reject (F.2, F.4, F.6,
//! W005 with the statement restored); the fallback per statement group;
//! the position for `--review`; and what a rule's check sees of the groups.

use origami_abap::kinds::{COLON, COMMA, PERIOD};
use origami_core::{Code, FixRule, Fixed, Language, LanguageHint, Options, fix, format};
use origami_fix::{Edit, Item, Rewritten, Step, Transition, Violation, rewrite};
use origami_syntax::TokenIndex;
use std::cell::RefCell;
use std::ops::Range;

// ---- helpers ------------------------------------------------------------------

fn text(step: &Step, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn kind(step: &Step, i: usize) -> u16 {
    step.tokens()[i].kind
}

fn keep(step: &Step, i: usize) -> Item {
    Item::keep(step, i)
}

fn unglued(i: usize) -> Item {
    Item::Kept {
        token: TokenIndex(i as u32),
        glued: false,
    }
}

fn new(text: &str) -> Item {
    Item::New {
        text: text.into(),
        glued: false,
    }
}

fn edit(rule: &'static str, range: Range<usize>, with: Vec<Item>) -> Edit {
    Edit {
        rule,
        anchor: TokenIndex(range.start as u32),
        range,
        with,
    }
}

/// The index of the first token with text `t`, from token `from` on.
fn find(step: &Step, t: &str, from: usize) -> usize {
    (from..step.tokens().len())
        .find(|&k| text(step, k).eq_ignore_ascii_case(t))
        .unwrap_or_else(|| panic!("no `{t}`"))
}

/// The statement whose first token is `w`, the first of them.
fn statement(step: &Step, w: &str) -> Range<usize> {
    step.statements
        .iter()
        .find(|s| text(step, s.start).eq_ignore_ascii_case(w))
        .unwrap_or_else(|| panic!("no statement `{w}`"))
        .clone()
}

/// What a rule's check can read of the groups (`Transition::group`): one
/// output statement per period of the sequence and one more, none for a
/// removed statement; each output statement of a split ends where the
/// sequence puts a period.
fn group_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let g = t
        .group(e)
        .ok_or_else(|| Violation::new("F.3", "no group"))?;
    let removed = e.with.is_empty() && kind(t.before, e.range.end - 1) == PERIOD;
    let periods = e.with.iter().filter(|x| x.is_period()).count();
    let want = if removed { 0 } else { 1 + periods };
    if g.len() != want {
        return Err(Violation::new("F.3", format!("group {g:?}, {want} wanted")));
    }
    let out = t
        .output(e)
        .ok_or_else(|| Violation::new("F.3", "no output"))?;
    for (k, x) in e.with.iter().enumerate() {
        if x.is_period() {
            let at = out.start + k;
            if !g.clone().any(|s| t.after.statements[s].end == at + 1) {
                return Err(Violation::new("F.3", "a period ends no statement"));
            }
        }
    }
    Ok(())
}

/// The check of a test-only rule: the edit is the one the rule derives, and
/// the groups are as `group_check` reads them.
fn same_as(t: &Transition, e: &Edit, derive: fn(&Step) -> Vec<Edit>) -> Result<(), Violation> {
    if !derive(t.before).contains(e) {
        return Err(Violation::new("F.3", "not the pattern"));
    }
    group_check(t, e)
}

// ---- correct rules --------------------------------------------------------------

/// Removes each statement of nothing but periods, colons and commas, as
/// ABAP-FIX-022 does, but without its comment condition: the generic
/// checker judges the comments.
fn remove_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| (s.start..s.end).all(|k| matches!(kind(step, k), PERIOD | COLON | COMMA)))
        .map(|s| edit("TEST-REMOVE", s.clone(), Vec::new()))
        .collect()
}

const REMOVE: FixRule = FixRule {
    id: "TEST-REMOVE",
    edits: remove_edits,
    check: Some(|t, e| same_as(t, e, remove_edits)),
    min_release: None,
};

/// `K: e1, e2.` with `K` the first word becomes `K e1. K e2.`, as
/// ABAP-FIX-025 does: `K` kept for the first element and new for the
/// others, the colon removed, each comma kept as a period.
fn unchain(step: &Step, s: &Range<usize>, rule: &'static str) -> Option<Edit> {
    let (k, c) = (s.start, s.start + 1);
    if kind(step, c) != COLON || s.len() < 4 {
        return None;
    }
    let commas: Vec<usize> = (c + 1..s.end - 1)
        .filter(|&i| kind(step, i) == COMMA)
        .collect();
    if commas.is_empty() || (c + 1..s.end - 1).any(|i| kind(step, i) == COLON) {
        return None;
    }
    let mut with = vec![keep(step, k)];
    let mut from = c + 1;
    for (n, &end) in commas.iter().chain([&(s.end - 1)]).enumerate() {
        if n > 0 {
            with.push(new(text(step, k)));
        }
        with.push(unglued(from));
        with.extend((from + 1..end).map(|i| keep(step, i)));
        if end != s.end - 1 {
            with.push(Item::converted(step, end));
        }
        from = end + 1;
    }
    Some(edit(rule, k..s.end - 1, with))
}

fn unchain_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| text(step, s.start).eq_ignore_ascii_case("DATA"))
        .filter_map(|s| unchain(step, s, "TEST-UNCHAIN"))
        .collect()
}

const UNCHAIN: FixRule = FixRule {
    id: "TEST-UNCHAIN",
    edits: unchain_edits,
    check: Some(|t, e| same_as(t, e, unchain_edits)),
    min_release: None,
};

/// `a = b = c.` becomes `b = c. a = b.`, as ABAP-FIX-026 does: a new period,
/// glued, and new tokens that copy `a` and `b`.
fn assign_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| {
            s.len() == 6 && text(step, s.start + 1) == "=" && text(step, s.start + 3) == "="
        })
        .map(|s| {
            let a = s.start;
            let with = vec![
                unglued(a + 2),
                keep(step, a + 3),
                keep(step, a + 4),
                Item::period(true),
                new(text(step, a)),
                keep(step, a + 1),
                new(text(step, a + 2)),
            ];
            edit("TEST-ASSIGN", a..a + 5, with)
        })
        .collect()
}

const ASSIGN: FixRule = FixRule {
    id: "TEST-ASSIGN",
    edits: assign_edits,
    check: Some(|t, e| same_as(t, e, assign_edits)),
    min_release: None,
};

/// A later rule that makes a wrong edit (a token kept twice) in each
/// statement that holds the word `zbad`.
fn zbad_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter_map(|s| {
            s.clone()
                .find(|&k| text(step, k).eq_ignore_ascii_case("zbad"))
        })
        .map(|z| edit("TEST-ZBAD", z..z + 1, vec![keep(step, z), keep(step, z)]))
        .collect()
}

const ZBAD: FixRule = FixRule {
    id: "TEST-ZBAD",
    edits: zbad_edits,
    check: Some(|_, _| Ok(())),
    min_release: None,
};

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

fn fixed(src: &str, rules: &[FixRule]) -> Fixed {
    fix(src.as_bytes(), &abap(), &Options::default(), rules, None)
}

fn formatted(src: &str) -> String {
    let r = format(src.as_bytes(), &abap(), &Options::default());
    String::from_utf8(r.output.expect("output")).unwrap()
}

/// `rule` rewrites `src` to `expected` (before formatting) without a W005;
/// `fix` gives the formatted `expected` and is idempotent (F.8).
#[track_caller]
fn rewrites(rule: FixRule, src: &str, expected: &str) {
    let r = rewrite(src, &[rule], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected), "{src:?}");
    let f = fixed(src, &[rule]);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert_eq!(out, formatted(expected));
    assert!(rewrite(&out, &[rule], None).applied.is_empty(), "F.8");
    let again = fixed(&out, &[rule]);
    assert_eq!(again.result.output.as_deref(), Some(out.as_bytes()), "F.8");
}

/// W005 for one statement by `invariant` and `rule`; the text is `kept`.
#[track_caller]
fn rejected(r: &Rewritten, rule: &str, invariant: &str, kept: Option<&str>) {
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(
        d.message.contains("this statement")
            && d.message.contains(rule)
            && d.message.contains(&format!("check {invariant} ")),
        "{}",
        d.message
    );
    assert_eq!(r.text.as_deref(), kept);
}

// ---- faulty edits through a planned rule ------------------------------------------

type Plan = Box<dyn Fn(&Step) -> Vec<Edit>>;

thread_local! {
    static PLAN: RefCell<Option<(String, Plan)>> = RefCell::new(None);
}

fn planned(step: &Step) -> Vec<Edit> {
    PLAN.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

/// The pipeline with a rule `TEST-PLAN` that reports `plan` on `src`, and a
/// check that accepts every edit: only the generic checks judge it.
fn planned_run(src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    let rule = FixRule {
        id: "TEST-PLAN",
        edits: planned,
        check: Some(|_, _| Ok(())),
        min_release: None,
    };
    rewrite(src, &[rule], None)
}

/// The statement that starts with `w`, removed.
fn removed(w: &'static str) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| vec![edit("TEST-PLAN", statement(step, w), Vec::new())]
}

// ---- removed statements ------------------------------------------------------------

#[test]
fn an_empty_statement_is_removed() {
    rewrites(REMOVE, "lv_x = 1..\n", "lv_x = 1.\n");
    rewrites(REMOVE, "x = 1.\n:,.\ny = 2.\n", "x = 1.\ny = 2.\n");
}

#[test]
fn removed_statements_in_a_row() {
    // The three statements of `...`, each a removed statement that touches
    // the next.
    rewrites(
        REMOVE,
        "LOOP AT t INTO l.\n  ...\nENDLOOP.\n",
        "LOOP AT t INTO l.\nENDLOOP.\n",
    );
    rewrites(REMOVE, "x = 1.\n. .\n.\ny = 2.\n", "x = 1.\ny = 2.\n");
}

#[test]
fn the_trivia_in_front_of_the_token_that_stays_is_kept() {
    // Blank lines in front of the next statement stay; those in front of
    // the removed one go with it.
    rewrites(REMOVE, "x = 1.\n\n...\n\ny = 2.\n", "x = 1.\n\ny = 2.\n");
    rewrites(REMOVE, "x = 1.\n\n...\ny = 2.\n", "x = 1.\ny = 2.\n");
    rewrites(REMOVE, "x = 1. . y = 2.\n", "x = 1. y = 2.\n");
}

#[test]
fn the_first_and_the_last_statement_of_the_file_are_removed() {
    rewrites(REMOVE, ".\nx = 1.\n", "\nx = 1.\n");
    rewrites(REMOVE, "x = 1.\n.\n", "x = 1.\n");
    rewrites(REMOVE, "x = 1.\n...\n", "x = 1.\n");
    // Comments at the end of the file belong to no statement and stay.
    rewrites(REMOVE, "x = 1.\n.\n\" end\n", "x = 1.\n\" end\n");
    // The end-of-line comment of the statement before the removed last one
    // stays behind it.
    rewrites(REMOVE, "x = 1. \" c\n.\n", "x = 1. \" c\n");
}

#[test]
fn comments_in_front_of_a_removed_statement_lead_the_next_token() {
    rewrites(
        REMOVE,
        "x = 1.\n\" next step\n:,.\nlv_x = 2.\n",
        "x = 1.\n\" next step\nlv_x = 2.\n",
    );
    // In front of the next token's own comments, also across two removed
    // statements.
    rewrites(
        REMOVE,
        "x = 1.\n\" a\n.\n\" b\n.\n\" c\ny = 2.\n",
        "x = 1.\n\" a\n\" b\n\" c\ny = 2.\n",
    );
    // At the start of the file.
    rewrites(REMOVE, "\" a\n.\nx = 1.\n", "\" a\nx = 1.\n");
}

#[test]
fn the_last_statement_with_comments_in_front_is_not_removed() {
    let r = rewrite("x = 1.\n\" c\n.\n", &[REMOVE], None);
    rejected(&r, "TEST-REMOVE", "F.4", None);
    // Nor are the statements before it in a row, which it would follow.
    let r = rewrite("x = 1.\n\" c\n.\n.\n", &[REMOVE], None);
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.\n\" c\n.\n"));
}

#[test]
fn a_removed_statement_keeps_no_other_comment() {
    // An end-of-line comment.
    let src = "x = 1.\n... \" placeholder\ny = 2.\n";
    let r = rewrite(src, &[REMOVE], None);
    rejected(
        &r,
        "TEST-REMOVE",
        "F.4",
        Some("x = 1.. \" placeholder\ny = 2.\n"),
    );
    // A comment inside it.
    let src = "x = 1.\n:\n\" inside\n,.\ny = 2.\n";
    rejected(&rewrite(src, &[REMOVE], None), "TEST-REMOVE", "F.4", None);
}

#[test]
fn a_removed_statement_holds_no_pragma() {
    let r = planned_run("x = 1.\n##NEEDED.\ny = 2.\n", |step| {
        let s = step.statements[1].clone();
        vec![edit("TEST-PLAN", s, Vec::new())]
    });
    rejected(&r, "TEST-PLAN", "F.4", None);
}

#[test]
fn a_statement_that_opens_or_closes_a_block_is_not_removed() {
    let src = "IF a = b.\n  x = 1.\nENDIF.\n";
    rejected(&planned_run(src, removed("IF")), "TEST-PLAN", "F.6", None);
    rejected(
        &planned_run(src, removed("ENDIF")),
        "TEST-PLAN",
        "F.6",
        None,
    );
    let src = "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\nCLASS c IMPLEMENTATION.\n  METHOD m.\n  ENDMETHOD.\nENDCLASS.\n";
    for w in ["CLASS", "METHOD", "ENDMETHOD", "ENDCLASS"] {
        rejected(&planned_run(src, removed(w)), "TEST-PLAN", "F.6", None);
    }
    // A visibility section, like `ELSE` or `WHEN`, stands inside a block
    // and neither opens nor closes one.
    let r = planned_run(src, removed("PUBLIC"));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some(
            "CLASS c DEFINITION.\n    METHODS m.\nENDCLASS.\nCLASS c IMPLEMENTATION.\n  METHOD m.\n  ENDMETHOD.\nENDCLASS.\n"
        )
    );
}

#[test]
fn a_removal_names_the_whole_statement() {
    // A range with the period and a sequence is no removed statement.
    let r = planned_run("x = 1.\ny = 2.\n", |step| {
        let s = step.statements[1].clone();
        vec![edit("TEST-PLAN", s.start..s.end, vec![keep(step, s.start)])]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
}

#[test]
fn a_removed_statement_and_the_edits_around_it_may_touch() {
    // A split statement directly in front of a removed one, in one step.
    let src = "DATA: a TYPE i, b TYPE i..\nx = 1.\n";
    let r = planned_run(src, |step| {
        let s = step.statements[0].clone();
        let mut all = vec![unchain(step, &s, "TEST-PLAN").unwrap()];
        all.push(edit("TEST-PLAN", step.statements[1].clone(), Vec::new()));
        all
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("DATA a TYPE i. DATA b TYPE i.\nx = 1.\n")
    );
    // Two edits of one statement must not.
    let r = planned_run("x = a.\ny = 2.\n", |_| {
        vec![
            edit("TEST-PLAN", 0..1, vec![new("z")]),
            edit("TEST-PLAN", 1..2, vec![new("=")]),
        ]
    });
    rejected(&r, "TEST-PLAN", "F.2", None);
}

#[test]
fn a_glued_token_after_a_removed_statement_stays_glued() {
    let r = rewrite("x = 1..y = 2.\n", &[REMOVE], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.y = 2.\n"));
}

// ---- splits -------------------------------------------------------------------------

#[test]
fn a_chain_is_split_with_converted_commas() {
    rewrites(
        UNCHAIN,
        "DATA: a TYPE i, b TYPE string.\n",
        "DATA a TYPE i. DATA b TYPE string.\n",
    );
    rewrites(
        UNCHAIN,
        "DATA: a TYPE i,\n      b TYPE string,\n      c TYPE c.\n",
        "DATA a TYPE i.\n      DATA b TYPE string.\n      DATA c TYPE c.\n",
    );
}

#[test]
fn comments_behind_commas_and_between_elements_stay() {
    // The example of ABAP-FIX-025: the end-of-line comment behind the comma
    // stays behind the period that takes its place; the comment line in
    // front of the second element stays in front of its new `DATA`.
    rewrites(
        UNCHAIN,
        "DATA: lv_count TYPE i, \" counter\n      \" the result\n      lv_text TYPE string.\n",
        "DATA lv_count TYPE i. \" counter\n      \" the result\nDATA lv_text TYPE string.\n",
    );
    // A comment that trailed the colon trails the keyword; one in front of
    // the statement stays in front of it.
    rewrites(
        UNCHAIN,
        "\" declarations\nDATA: \" two\n  a TYPE i,\n  b TYPE i.\n",
        "\" declarations\nDATA \" two\n  a TYPE i.\n  DATA b TYPE i.\n",
    );
    // Comment lines in front of several elements.
    rewrites(
        UNCHAIN,
        "DATA: a TYPE i,\n  \" b\n  b TYPE i,\n  \" c\n\n  c TYPE i.\n",
        "DATA a TYPE i.\n  \" b\nDATA b TYPE i.\n  \" c\n\nDATA c TYPE i.\n",
    );
}

#[test]
fn a_statement_is_split_with_new_periods() {
    rewrites(ASSIGN, "a = b = c.\n", "b = c. a = b.\n");
    rewrites(ASSIGN, "\" both\na = b = c.\n", "\" both\nb = c. a = b.\n");
}

#[test]
fn an_output_statement_that_begins_with_a_kept_token_keeps_its_comments() {
    // `DATA: a TYPE i, " x \n " y \n b TYPE i.` split without repeating
    // `DATA`: the comment line stays in front of `b`.
    let src = "DATA: a TYPE i,\n  \" y\n  b TYPE i.\n";
    let r = planned_run(src, |step| {
        let c = find(step, ",", 0);
        let mut with = vec![keep(step, 0), unglued(2), keep(step, 3), keep(step, 4)];
        with.push(Item::converted(step, c));
        with.push(keep(step, c + 1));
        vec![edit("TEST-PLAN", 0..c + 2, with)]
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("DATA a TYPE i.\n  \" y\n  b TYPE i.\n")
    );
}

#[test]
fn an_output_statement_is_never_empty() {
    // The second statement would be the period alone.
    let src = "DATA: a TYPE i, .\nx = 1.\n";
    let r = planned_run(src, |step| {
        let c = find(step, ",", 0);
        let with = vec![
            keep(step, 0),
            unglued(2),
            keep(step, 3),
            keep(step, 4),
            Item::converted(step, c),
        ];
        vec![edit("TEST-PLAN", 0..c + 1, with)]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
    // A period at the start of the sequence ends an empty statement.
    let r = planned_run("x = 1.\ny = 2.\n", |_| {
        vec![edit(
            "TEST-PLAN",
            4..5,
            vec![Item::period(false), unglued(4)],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
    // A period behind a comma or colon: the statement holds no token but
    // those.
    let r = planned_run("WRITE: a.\ny = 2.\n", |step| {
        vec![edit(
            "TEST-PLAN",
            1..3,
            vec![keep(step, 1), Item::period(false), new("b")],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
    // A statement of a colon and a comma after the period (stricter than
    // "a token that is no period").
    let r = planned_run("WRITE: a, b.\ny = 2.\n", |step| {
        vec![edit(
            "TEST-PLAN",
            0..5,
            vec![
                keep(step, 0),
                unglued(2),
                unglued(4),
                Item::period(true),
                keep(step, 1),
                keep(step, 3),
            ],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
}

#[test]
fn a_statement_that_opens_or_closes_a_block_is_not_split() {
    for (src, w) in [
        ("IF a = b.\nENDIF.\n", "IF"),
        ("METHOD m.\nENDMETHOD.\n", "METHOD"),
        ("CLASS c DEFINITION FINAL.\nENDCLASS.\n", "CLASS"),
        ("IF a = b.\nENDIF zbad.\n", "ENDIF"),
    ] {
        let r = planned_run(src, move |step| {
            let s = statement(step, w);
            let k = s.start + 1;
            vec![edit(
                "TEST-PLAN",
                k..k + 1,
                vec![keep(step, k), Item::period(false), new("x")],
            )]
        });
        rejected(&r, "TEST-PLAN", "F.6", None);
    }
}

#[test]
fn only_a_comma_is_kept_as_a_period() {
    let r = planned_run("DATA: a TYPE i.\nx = 1.\n", |step| {
        vec![edit(
            "TEST-PLAN",
            0..4,
            vec![
                keep(step, 0),
                Item::converted(step, 1),
                unglued(2),
                keep(step, 3),
            ],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.2", None);
}

#[test]
fn a_period_that_ends_no_statement_is_found_when_the_edits_are_applied_alone() {
    // In a bracket, the period is a structural error; a text that holds a
    // period makes a statement the sequence does not name. The other
    // statement keeps its split.
    for bad in [".", "x."] {
        let src = "DATA: a TYPE i, b TYPE i.\nm( p ).\n";
        let r = planned_run(src, move |step| {
            let s = step.statements[0].clone();
            let mut all = vec![unchain(step, &s, "TEST-PLAN").unwrap()];
            let p = find(step, "p", 0);
            all.push(edit("TEST-PLAN", p..p + 1, vec![keep(step, p), new(bad)]));
            all
        });
        assert_eq!(r.diagnostics.len(), 1, "{bad}: {:?}", r.diagnostics);
        assert_eq!(
            r.text.as_deref(),
            Some("DATA a TYPE i. DATA b TYPE i.\nm( p ).\n"),
            "{bad}"
        );
    }
}

// ---- the fallback per statement group --------------------------------------------------

#[test]
fn w005_restores_a_split_statement_while_another_keeps_its_edits() {
    // TEST-UNCHAIN splits both chains; TEST-ZBAD, a later step, fails in an
    // output statement of the second. Its whole group is restored as the
    // one input statement; the first chain stays split.
    let src = "DATA: a TYPE i, b TYPE i.\nDATA: c TYPE i, zbad TYPE i.\nx = 1.\n";
    let r = rewrite(src, &[UNCHAIN, ZBAD], None);
    rejected(
        &r,
        "TEST-ZBAD",
        "F.2",
        Some("DATA a TYPE i. DATA b TYPE i.\nDATA: c TYPE i, zbad TYPE i.\nx = 1.\n"),
    );
    // The W005 names the statement of the input.
    let start = src.find("DATA: c").unwrap() as u32;
    assert_eq!(r.diagnostics[0].start, start);
}

#[test]
fn w005_brings_a_removed_statement_back() {
    // The removed statement holds an end-of-line comment; the other one is
    // removed.
    let src = "x = 1..\ny = 2.\n. \" keep\n";
    let r = rewrite(src, &[REMOVE], None);
    rejected(
        &r,
        "TEST-REMOVE",
        "F.4",
        Some("x = 1.\ny = 2.\n. \" keep\n"),
    );
}

#[test]
fn statements_after_a_split_are_still_found_by_later_rules() {
    // TEST-ZBAD runs on the output of the split: its statement indices
    // differ from the input's, and the W005 names the right one.
    let src = "DATA: a TYPE i, b TYPE i, c TYPE i.\nzbad = 1.\n";
    let r = rewrite(src, &[UNCHAIN, ZBAD], None);
    rejected(
        &r,
        "TEST-ZBAD",
        "F.2",
        Some("DATA a TYPE i. DATA b TYPE i. DATA c TYPE i.\nzbad = 1.\n"),
    );
    let start = src.find("zbad").unwrap() as u32;
    assert_eq!(r.diagnostics[0].start, start);
}

#[test]
fn split_and_removal_together_are_idempotent() {
    let src = "DATA: a TYPE i, b TYPE i..\n\" c\n...\nx = y = z.\n";
    let rules = [REMOVE, UNCHAIN, ASSIGN];
    let r = rewrite(src, &rules, None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("DATA a TYPE i. DATA b TYPE i.\n\" c\ny = z. x = y.\n")
    );
    // The groups of the input statements in the result.
    assert_eq!(r.groups, [2, 0, 0, 0, 0, 2]);
    let f = fixed(src, &rules);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    let out = f.result.output.unwrap();
    let again = fixed(std::str::from_utf8(&out).unwrap(), &rules);
    assert!(again.rewrites.is_empty(), "F.8");
    assert_eq!(again.result.output, Some(out), "F.8");
}

// ---- position for `--review` --------------------------------------------------------

fn lines(f: &Fixed) -> Vec<(&str, u32)> {
    f.rewrites.iter().map(|r| (r.rule, r.at.line)).collect()
}

#[test]
fn the_position_of_a_removed_statement_is_the_token_after_it() {
    let f = fixed("x = 1.\n...\ny = 2.\n", &[REMOVE]);
    assert_eq!(lines(&f), [("TEST-REMOVE", 2); 3]);
    // At the end of the file, the last token.
    let f = fixed("x = 1.\n\ny = 2.\n.\n", &[REMOVE]);
    assert_eq!(lines(&f), [("TEST-REMOVE", 3)]);
}

#[test]
fn the_position_of_a_split_is_its_first_period_or_new_token() {
    // The converted comma.
    let f = fixed("DATA: a TYPE i,\n      b TYPE i.\n", &[UNCHAIN]);
    assert_eq!(lines(&f), [("TEST-UNCHAIN", 1)]);
    let f = fixed("DATA: \" x\n  a TYPE i,\n  b TYPE i.\n", &[UNCHAIN]);
    assert_eq!(lines(&f), [("TEST-UNCHAIN", 2)]);
    // The new period.
    let f = fixed("a = b = c.\n", &[ASSIGN]);
    assert_eq!(lines(&f), [("TEST-ASSIGN", 1)]);
}
