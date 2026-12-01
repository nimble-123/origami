//! Edits that add statements and re-close a block (docs/REWRITES.md,
//! "Edits", engine stage E2b), with test-only rules in miniature of the
//! shapes ABAP-FIX-027 to 031 need: a `CHECK` that becomes `IF NOT ( c ).`
//! with added statements, statements added behind any statement, and `IF`
//! blocks at the end of a loop or procedure re-closed with an added `ENDIF`
//! while their `ENDIF` is removed; faulty edits the generic checker must
//! reject; the edit unit as one in the fallback, in W005 and in `--review`;
//! and what a rule's check sees of it.

use origami_abap::block_pairs::Role;
use origami_core::{Code, FixRule, Fixed, Language, LanguageHint, Options, fix, format};
use origami_fix::{Edit, Item, Rewritten, Step, Transition, Violation, rewrite};
use origami_syntax::TokenIndex;
use std::cell::RefCell;
use std::ops::Range;

// ---- helpers ------------------------------------------------------------------

fn text(step: &Step, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn first_word(step: &Step, s: usize) -> String {
    text(step, step.statements[s].start).to_ascii_uppercase()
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

/// The first statement whose first word is `w`, from statement `from` on.
fn statement(step: &Step, w: &str, from: usize) -> usize {
    (from..step.statements.len())
        .find(|&s| first_word(step, s).eq_ignore_ascii_case(w))
        .unwrap_or_else(|| panic!("no statement `{w}`"))
}

/// The added statements `word.` (and `ENDIF.` when `close`), each period
/// glued.
fn added(word: &str, close: bool) -> Vec<Item> {
    let mut with = vec![new(word), Item::period(true)];
    if close {
        with.extend([new("ENDIF"), Item::period(true)]);
    }
    with
}

/// Statement `s`, `K c.`, as `<first> NOT ( c ).` followed by `then`: the
/// first token kept or replaced by `IF`, the condition kept, the period
/// kept.
fn negated(step: &Step, s: usize, rule: &'static str, keep_first: bool, then: Vec<Item>) -> Edit {
    let r = step.statements[s].clone();
    let p = r.end - 1;
    let mut with = vec![if keep_first {
        keep(step, r.start)
    } else {
        new("IF")
    }];
    with.extend([new("NOT"), new("(")]);
    with.push(unglued(r.start + 1));
    with.extend((r.start + 2..p).map(|i| keep(step, i)));
    with.push(new(")"));
    with.push(keep(step, p));
    with.extend(then);
    edit(rule, r, with)
}

/// What a rule's check can read of these edits: the group of the opener
/// holds its added statements, a removed closer has none, and both halves of
/// an edit unit name each other (`Transition::reclosed`).
fn unit_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let fail = |m: &str| Err(Violation::new("F.3", m.to_string()));
    let g = t
        .group(e)
        .ok_or_else(|| Violation::new("F.3", "no group"))?;
    let s = t.before.statement_of(e.anchor).unwrap();
    let periods = e.with.iter().filter(|x| x.is_period()).count();
    match t.before.block_role(s) {
        Some(Role::Closer) => {
            if !g.is_empty() || t.reclosed(e) != t.before.block_pair(s) {
                return fail("not the closer of a unit");
            }
        }
        Some(Role::Opener(_)) => {
            let c = t.before.block_pair(s);
            if t.reclosed(e) != c || g.len() != 1 + periods {
                return fail("not the opener of a unit");
            }
            // The output pairs the opener with the closer added behind it.
            if t.after.block_pair(g.start) != Some(g.end - 1) {
                return fail("not re-closed");
            }
        }
        _ => {
            if t.reclosed(e).is_some() || g.len() != 1 + periods {
                return fail("a group of added statements");
            }
        }
    }
    Ok(())
}

fn same_as(t: &Transition, e: &Edit, derive: fn(&Step) -> Vec<Edit>) -> Result<(), Violation> {
    if !derive(t.before).contains(e) {
        return Err(Violation::new("F.3", "not the pattern"));
    }
    unit_check(t, e)
}

// ---- correct rules --------------------------------------------------------------

/// Each `CHECK c.` without a colon becomes `IF NOT ( c ). CONTINUE. ENDIF.`
fn continue_edits(step: &Step) -> Vec<Edit> {
    check_edits(step, "TEST-CONTINUE", "CONTINUE")
}

/// Each `CHECK c.` without a colon becomes `IF NOT ( c ). RETURN. ENDIF.`
fn return_edits(step: &Step) -> Vec<Edit> {
    check_edits(step, "TEST-RETURN", "RETURN")
}

fn check_edits(step: &Step, rule: &'static str, word: &str) -> Vec<Edit> {
    (0..step.statements.len())
        .filter(|&s| first_word(step, s) == "CHECK" && step.statements[s].len() > 2)
        .filter(|&s| step.statements[s].clone().all(|i| text(step, i) != ":"))
        .map(|s| negated(step, s, rule, false, added(word, true)))
        .collect()
}

const CONTINUE: FixRule = FixRule {
    id: "TEST-CONTINUE",
    edits: continue_edits,
    check: Some(|t, e| same_as(t, e, continue_edits)),
    min_release: None,
};

const RETURN: FixRule = FixRule {
    id: "TEST-RETURN",
    edits: return_edits,
    check: Some(|t, e| same_as(t, e, return_edits)),
    min_release: None,
};

/// `CLEAR x.` gets the added statement `RETURN.`, unless a `RETURN` follows
/// it already: no block.
fn append_edits(step: &Step) -> Vec<Edit> {
    let n = step.statements.len();
    (0..n)
        .filter(|&s| first_word(step, s) == "CLEAR")
        .filter(|&s| s + 1 == n || first_word(step, s + 1) != "RETURN")
        .map(|s| {
            let r = step.statements[s].clone();
            let mut with: Vec<Item> = r.clone().map(|i| keep(step, i)).collect();
            with.extend(added("RETURN", false));
            edit("TEST-APPEND", r, with)
        })
        .collect()
}

const APPEND: FixRule = FixRule {
    id: "TEST-APPEND",
    edits: append_edits,
    check: Some(|t, e| same_as(t, e, append_edits)),
    min_release: None,
};

/// The `IF` blocks at the end of a loop or procedure, as ABAP-FIX-030 and
/// 031 take them but without their conditions: the block whose `ENDIF`
/// stands directly in front of the closer, the one whose `ENDIF` stands in
/// front of that, and so on, each with a statement in its body. Each
/// becomes `IF NOT ( c ). CONTINUE. ENDIF.` (`RETURN` in a procedure), its
/// `ENDIF` removed.
fn reclose_edits(step: &Step) -> Vec<Edit> {
    let mut all = Vec::new();
    for e in 0..step.statements.len() {
        let word = match first_word(step, e).as_str() {
            "ENDLOOP" | "ENDDO" | "ENDWHILE" => "CONTINUE",
            "ENDMETHOD" | "ENDFORM" => "RETURN",
            _ => continue,
        };
        let mut k = e;
        while k > 0 && step.block_role(k - 1) == Some(Role::Closer) {
            let d = k - 1;
            let Some(f) = step.block_pair(d).filter(|&f| first_word(step, f) == "IF") else {
                break;
            };
            if f + 1 == d {
                break;
            }
            all.push(negated(step, f, "TEST-RECLOSE", true, added(word, true)));
            all.push(edit("TEST-RECLOSE", step.statements[d].clone(), Vec::new()));
            k = d;
        }
    }
    all.sort_by_key(|e| e.range.start);
    all
}

const RECLOSE: FixRule = FixRule {
    id: "TEST-RECLOSE",
    edits: reclose_edits,
    check: Some(|t, e| same_as(t, e, reclose_edits)),
    min_release: None,
};

/// A later rule that makes a wrong edit (a token kept twice) on each word
/// `zbad`.
fn zbad_edits(step: &Step) -> Vec<Edit> {
    (0..step.tokens().len())
        .filter(|&k| text(step, k).eq_ignore_ascii_case("zbad"))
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

/// `rules` rewrite `src` to `expected` (before formatting) without a W005;
/// `fix` gives the formatted `expected` and is idempotent (F.8).
#[track_caller]
fn rewrites(rules: &[FixRule], src: &str, expected: &str) {
    let r = rewrite(src, rules, None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected), "{src:?}");
    let f = fixed(src, rules);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert_eq!(out, formatted(expected));
    assert!(rewrite(&out, rules, None).applied.is_empty(), "F.8");
    let again = fixed(&out, rules);
    assert_eq!(again.result.output.as_deref(), Some(out.as_bytes()), "F.8");
}

/// One W005 by `rule` and `invariant`, at the statement that starts with
/// `at`; the text is `kept`.
#[track_caller]
fn rejected(r: &Rewritten, rule: &str, invariant: &str, at: &str, src: &str, kept: Option<&str>) {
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
    assert_eq!(d.start as usize, src.find(at).unwrap(), "{}", d.message);
    assert_eq!(r.text.as_deref(), kept);
}

// ---- planned edits ------------------------------------------------------------------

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

const PLANNED: FixRule = FixRule {
    id: "TEST-PLAN",
    edits: planned,
    check: Some(|_, _| Ok(())),
    min_release: None,
};

/// The pipeline with a rule `TEST-PLAN` that reports `plan` on `src`, and a
/// check that accepts every edit: only the generic checks judge it.
fn planned_run(src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    rewrite(src, &[PLANNED], None)
}

/// The opener `w` (the first from statement `from`) re-closed with the
/// added statements `then`, and its closer removed.
fn reclosed(w: &'static str, from: usize, then: Vec<Item>) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let o = statement(step, w, from);
        let c = step.block_pair(o).expect("a block");
        let mut with: Vec<Item> = step.statements[o].clone().map(|i| keep(step, i)).collect();
        with.extend(then.iter().cloned());
        vec![
            edit("TEST-PLAN", step.statements[o].clone(), with),
            edit("TEST-PLAN", step.statements[c].clone(), Vec::new()),
        ]
    }
}

// ---- added statements -------------------------------------------------------------

#[test]
fn statements_are_added_behind_a_statement() {
    rewrites(&[APPEND], "CLEAR x.\n", "CLEAR x. RETURN.\n");
    rewrites(
        &[APPEND],
        "METHOD m.\n  CLEAR x.\n  y = 1.\nENDMETHOD.\n",
        "METHOD m.\n  CLEAR x. RETURN.\n  y = 1.\nENDMETHOD.\n",
    );
}

#[test]
fn a_check_becomes_if_not_with_added_statements() {
    rewrites(
        &[CONTINUE],
        "LOOP AT t INTO l.\n  CHECK l-a = 1.\n  x = 1.\nENDLOOP.\n",
        "LOOP AT t INTO l.\n  IF NOT ( l-a = 1 ). CONTINUE. ENDIF.\n  x = 1.\nENDLOOP.\n",
    );
    rewrites(
        &[RETURN],
        "METHOD m.\n  x = 1.\n  CHECK a IS BOUND.\nENDMETHOD.\n",
        "METHOD m.\n  x = 1.\n  IF NOT ( a IS BOUND ). RETURN. ENDIF.\nENDMETHOD.\n",
    );
}

#[test]
fn comments_stay_and_added_statements_carry_none() {
    // A comment line in front of `CHECK` leads `IF`; the end-of-line
    // comment behind the period stays behind `IF … .`.
    rewrites(
        &[RETURN],
        "FORM f.\n  \" guard\n  CHECK a = 1. \" why\n  x = 1.\nENDFORM.\n",
        "FORM f.\n  \" guard\n  IF NOT ( a = 1 ). \" why\n  RETURN. ENDIF.\n  x = 1.\nENDFORM.\n",
    );
    // The last statement of the file, with an end-of-line comment.
    rewrites(
        &[RETURN],
        "CHECK a = 1. \" why\n",
        "IF NOT ( a = 1 ). \" why\nRETURN. ENDIF.\n",
    );
}

#[test]
fn added_statements_are_made_of_new_tokens_behind_the_kept_period() {
    let src = "CLEAR x.\ny = 1.\n";
    // A kept token behind the period.
    let r = planned_run(src, |step| {
        vec![edit(
            "TEST-PLAN",
            0..3,
            vec![keep(step, 0), keep(step, 2), unglued(1), Item::period(true)],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
    // No period at the end.
    let r = planned_run(src, |step| {
        vec![edit(
            "TEST-PLAN",
            0..3,
            vec![keep(step, 0), keep(step, 1), keep(step, 2), new("RETURN")],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
    // A period in front of the kept one.
    let r = planned_run(src, |step| {
        vec![edit(
            "TEST-PLAN",
            0..3,
            vec![
                keep(step, 0),
                keep(step, 1),
                Item::period(true),
                new("RETURN"),
                keep(step, 2),
                new("RETURN"),
                Item::period(true),
            ],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
    // The period kept last, with nothing added: the range names a period.
    let r = planned_run(src, |step| {
        vec![edit(
            "TEST-PLAN",
            0..3,
            vec![keep(step, 0), keep(step, 1), keep(step, 2)],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
    // An empty added statement.
    let r = planned_run(src, |step| {
        vec![edit(
            "TEST-PLAN",
            0..3,
            vec![
                keep(step, 0),
                keep(step, 1),
                keep(step, 2),
                Item::period(true),
            ],
        )]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
}

#[test]
fn every_block_a_group_opens_is_closed_in_it() {
    let src = "CLEAR x.\ny = 1.\n";
    let plan = |then: Vec<&'static str>| {
        move |step: &Step| {
            let mut with: Vec<Item> = (0..3).map(|i| keep(step, i)).collect();
            for w in &then {
                with.push(if *w == "." {
                    Item::period(true)
                } else {
                    new(w)
                });
            }
            vec![edit("TEST-PLAN", 0..3, with)]
        }
    };
    // A block opened and closed by added statements.
    let r = planned_run(src, plan(vec!["IF", "a", ".", "RETURN", ".", "ENDIF", "."]));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("CLEAR x. IF a. RETURN. ENDIF.\ny = 1.\n")
    );
    // An added opener without its closer: the structural pass fails.
    let r = planned_run(src, plan(vec!["IF", "a", ".", "RETURN", "."]));
    rejected(&r, "TEST-PLAN", "F.2", "CLEAR", src, None);
    // A closer of the wrong kind.
    let r = planned_run(src, plan(vec!["IF", "a", ".", "RETURN", ".", "ENDDO", "."]));
    rejected(&r, "TEST-PLAN", "F.2", "CLEAR", src, None);
    // An added closer of a block opened outside the group.
    let src = "IF a = 1.\n  CLEAR x.\n  ENDIF.\n";
    let r = planned_run(src, |step| {
        let s = statement(step, "CLEAR", 0);
        let r = step.statements[s].clone();
        let mut with: Vec<Item> = r.clone().map(|i| keep(step, i)).collect();
        with.extend([
            new("ENDIF"),
            Item::period(true),
            new("IF"),
            new("b"),
            Item::period(true),
        ]);
        vec![edit("TEST-PLAN", r, with)]
    });
    rejected(&r, "TEST-PLAN", "F.6", "CLEAR", src, None);
}

// ---- re-closing -------------------------------------------------------------------

#[test]
fn an_if_block_at_the_end_of_a_loop_is_re_closed() {
    rewrites(
        &[RECLOSE],
        "LOOP AT t INTO l.\n  n = n + 1.\n  IF l-a = 1.\n    x = 1.\n    y = 2.\n  ENDIF.\nENDLOOP.\n",
        "LOOP AT t INTO l.\n  n = n + 1.\n  IF NOT ( l-a = 1 ). CONTINUE. ENDIF.\n    x = 1.\n    y = 2.\nENDLOOP.\n",
    );
    rewrites(
        &[RECLOSE],
        "METHOD m.\n  IF a = 1.\n    x = 1.\n  ENDIF.\nENDMETHOD.\n",
        "METHOD m.\n  IF NOT ( a = 1 ). RETURN. ENDIF.\n    x = 1.\nENDMETHOD.\n",
    );
}

#[test]
fn nested_blocks_between_the_opener_and_its_closer_stay() {
    rewrites(
        &[RECLOSE],
        "DO 3 TIMES.\n  IF a = 1.\n    LOOP AT t INTO l.\n      x = 1.\n    ENDLOOP.\n    IF b = 2.\n      y = 1.\n    ELSE.\n      y = 2.\n    ENDIF.\n    z = 1.\n  ENDIF.\nENDDO.\n",
        "DO 3 TIMES.\n  IF NOT ( a = 1 ). CONTINUE. ENDIF.\n    LOOP AT t INTO l.\n      x = 1.\n    ENDLOOP.\n    IF b = 2.\n      y = 1.\n    ELSE.\n      y = 2.\n    ENDIF.\n    z = 1.\nENDDO.\n",
    );
}

#[test]
fn edit_units_nest_and_their_removed_closers_follow_each_other() {
    rewrites(
        &[RECLOSE],
        "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n    IF b = 2.\n      y = 1.\n    ENDIF.\n  ENDIF.\nENDLOOP.\n",
        "LOOP AT t INTO l.\n  IF NOT ( a = 1 ). CONTINUE. ENDIF.\n    x = 1.\n    IF NOT ( b = 2 ). CONTINUE. ENDIF.\n      y = 1.\nENDLOOP.\n",
    );
}

#[test]
fn comment_lines_in_front_of_the_removed_closer_lead_the_token_after_it() {
    rewrites(
        &[RECLOSE],
        "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n    \" done\n  ENDIF.\nENDLOOP.\n",
        "LOOP AT t INTO l.\n  IF NOT ( a = 1 ). CONTINUE. ENDIF.\n    x = 1.\n    \" done\nENDLOOP.\n",
    );
}

#[test]
fn an_end_of_line_comment_on_the_removed_closer_fails_the_unit() {
    let src = "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n  ENDIF. \" a\nENDLOOP.\n";
    let r = rewrite(src, &[RECLOSE], None);
    rejected(&r, "TEST-RECLOSE", "F.4", "IF a", src, None);
}

#[test]
fn a_pragma_on_the_removed_closer_fails_the_unit() {
    let src = "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n  ENDIF ##NEEDED.\nENDLOOP.\n";
    let r = rewrite(src, &[RECLOSE], None);
    rejected(&r, "TEST-RECLOSE", "F.4", "IF a", src, None);
}

#[test]
fn no_statement_of_the_block_stands_between_opener_and_closer() {
    for src in [
        "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n  ELSE.\n    x = 2.\n  ENDIF.\nENDLOOP.\n",
        "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n  ELSEIF a = 2.\n    x = 2.\n  ENDIF.\nENDLOOP.\n",
    ] {
        let r = rewrite(src, &[RECLOSE], None);
        rejected(&r, "TEST-RECLOSE", "F.6", "IF a", src, None);
    }
}

#[test]
fn the_added_closer_must_be_of_the_openers_kind() {
    let src = "IF a = 1.\n  x = 1.\nENDIF.\ny = 2.\n";
    let r = planned_run(
        src,
        reclosed("IF", 0, vec![new("ENDDO"), Item::period(true)]),
    );
    rejected(&r, "TEST-PLAN", "F.6", "IF a", src, None);
    // The closer must be the last added statement, alone.
    let then = vec![
        new("ENDIF"),
        Item::period(true),
        new("RETURN"),
        Item::period(true),
    ];
    let r = planned_run(src, reclosed("IF", 0, then));
    rejected(&r, "TEST-PLAN", "F.6", "IF a", src, None);
    // Correct: the opener re-closed with `RETURN. ENDIF.`.
    let r = planned_run(src, reclosed("IF", 0, added("RETURN", true)));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("IF a = 1. RETURN. ENDIF.\n  x = 1.\ny = 2.\n")
    );
}

#[test]
fn opener_and_closer_belong_to_one_rule_and_step() {
    // The opener re-closed without removing its closer, and the closer
    // removed alone: each is refused.
    let src = "IF a = 1.\n  x = 1.\nENDIF.\ny = 2.\n";
    let r = planned_run(src, |step| {
        let mut all = reclosed("IF", 0, added("RETURN", true))(step);
        all.pop();
        all
    });
    rejected(&r, "TEST-PLAN", "F.6", "IF a", src, None);
    let r = planned_run(src, |step| {
        let mut all = reclosed("IF", 0, added("RETURN", true))(step);
        all.remove(0);
        all
    });
    rejected(&r, "TEST-PLAN", "F.6", "ENDIF", src, None);
    // The closer removed by another rule: in a step of its own, it is
    // refused, and so is the opener in the step of its rule.
    let remove_endif: FixRule = FixRule {
        id: "TEST-REMOVE-ENDIF",
        edits: |step| {
            (0..step.statements.len())
                .filter(|&s| first_word(step, s) == "ENDIF")
                .map(|s| edit("TEST-REMOVE-ENDIF", step.statements[s].clone(), Vec::new()))
                .collect()
        },
        check: Some(|_, _| Ok(())),
        min_release: None,
    };
    PLAN.with(|p| {
        let plan: Plan = Box::new(|step: &Step| {
            let mut all = reclosed("IF", 0, added("RETURN", true))(step);
            all.pop();
            all
        });
        *p.borrow_mut() = Some((src.to_string(), plan));
    });
    let r = rewrite(src, &[PLANNED, remove_endif], None);
    assert_eq!(r.diagnostics.len(), 2, "{:?}", r.diagnostics);
    assert!(r.diagnostics.iter().all(|d| d.message.contains("F.6")));
    assert_eq!(r.text, None);
}

#[test]
fn procedure_loop_class_and_try_openers_and_closers_are_never_touched() {
    let src = "CLASS c IMPLEMENTATION.\n  METHOD m.\n    LOOP AT t INTO l.\n      TRY.\n          x = 1.\n        CATCH cx_root.\n      ENDTRY.\n    ENDLOOP.\n  ENDMETHOD.\nENDCLASS.\n";
    for w in ["ENDLOOP", "ENDMETHOD", "ENDTRY", "ENDCLASS"] {
        let r = planned_run(src, move |step| {
            let s = statement(step, w, 0);
            vec![edit("TEST-PLAN", step.statements[s].clone(), Vec::new())]
        });
        rejected(&r, "TEST-PLAN", "F.6", w, src, None);
    }
    // Re-closing a loop or a `TRY` block, as an `IF` would be.
    let then = |w: &'static str| vec![new("EXIT"), Item::period(true), new(w), Item::period(true)];
    for (w, end) in [
        ("LOOP", "ENDLOOP"),
        ("TRY", "ENDTRY"),
        ("METHOD", "ENDMETHOD"),
    ] {
        let r = planned_run(src, reclosed(w, 0, then(end)));
        assert!(!r.diagnostics.is_empty(), "{w}");
        assert_eq!(r.text, None, "{w}");
        assert!(
            r.diagnostics.iter().all(|d| d.message.contains("F.6")),
            "{:?}",
            r.diagnostics
        );
    }
}

// ---- the edit unit in the fallback and in --review -----------------------------------

#[test]
fn w005_discards_the_unit_while_another_statement_keeps_its_edit() {
    // The first loop's `ENDIF` has an end-of-line comment: its unit goes,
    // with one W005 at its `IF`; the second loop is rewritten.
    let src = "DO 2 TIMES.\n  IF a = 1.\n    x = 1.\n  ENDIF. \" one\nENDDO.\nDO 2 TIMES.\n  IF b = 1.\n    x = 1.\n  ENDIF.\nENDDO.\n";
    let r = rewrite(src, &[RECLOSE], None);
    rejected(
        &r,
        "TEST-RECLOSE",
        "F.4",
        "IF a",
        src,
        Some(
            "DO 2 TIMES.\n  IF a = 1.\n    x = 1.\n  ENDIF. \" one\nENDDO.\nDO 2 TIMES.\n  IF NOT ( b = 1 ). CONTINUE. ENDIF.\n    x = 1.\nENDDO.\n",
        ),
    );
}

#[test]
fn a_later_step_that_fails_in_the_opener_discards_the_whole_unit() {
    // TEST-ZBAD fails in the group of the re-closed `IF`: the `IF` and its
    // `ENDIF` come back together, with one W005 at the `IF`.
    let src = "DO 2 TIMES.\n  IF zbad = 1.\n    x = 1.\n  ENDIF.\nENDDO.\nDO 2 TIMES.\n  IF b = 1.\n    x = 1.\n  ENDIF.\nENDDO.\n";
    let r = rewrite(src, &[RECLOSE, ZBAD], None);
    rejected(
        &r,
        "TEST-ZBAD",
        "F.2",
        "IF zbad",
        src,
        Some(
            "DO 2 TIMES.\n  IF zbad = 1.\n    x = 1.\n  ENDIF.\nENDDO.\nDO 2 TIMES.\n  IF NOT ( b = 1 ). CONTINUE. ENDIF.\n    x = 1.\nENDDO.\n",
        ),
    );
}

#[test]
fn an_edit_unit_gets_one_note_at_its_opener() {
    let f = fixed(
        "LOOP AT t INTO l.\n  IF a = 1.\n    x = 1.\n  ENDIF.\nENDLOOP.\n",
        &[RECLOSE],
    );
    let notes: Vec<(&str, u32)> = f.rewrites.iter().map(|r| (r.rule, r.at.line)).collect();
    assert_eq!(notes, [("TEST-RECLOSE", 2)]);
}

#[test]
fn check_and_reclose_together_are_idempotent() {
    let src =
        "LOOP AT t INTO l.\n  CHECK l-b = 2.\n  IF l-a = 1.\n    x = 1.\n  ENDIF.\nENDLOOP.\n";
    rewrites(
        &[CONTINUE, RECLOSE],
        src,
        "LOOP AT t INTO l.\n  IF NOT ( l-b = 2 ). CONTINUE. ENDIF.\n  IF NOT ( l-a = 1 ). CONTINUE. ENDIF.\n    x = 1.\nENDLOOP.\n",
    );
}
