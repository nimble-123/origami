//! Edits that replace a token sequence (docs/REWRITES.md, "Edits"), with
//! test-only rules in miniature of the shapes the next rules need: insert
//! tokens, remove several, move an operand with its brackets, comments and
//! pragmas, and combinations; faulty edits that the generic checker must
//! reject (W005, the statement kept); and `abap_release`.

use origami_core::{
    AbapRelease, Code, FixRule, Fixed, Language, LanguageHint, Options, fix, format,
};
use origami_fix::{Edit, Item, Rewritten, Step, Transition, Violation, rewrite};
use origami_syntax::TokenIndex;
use std::cell::RefCell;
use std::ops::Range;

// ---- helpers ------------------------------------------------------------------

fn text(step: &Step, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn is(step: &Step, i: usize, w: &str) -> bool {
    text(step, i).eq_ignore_ascii_case(w)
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

fn glued(text: &str) -> Item {
    Item::New {
        text: text.into(),
        glued: true,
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

/// The statements whose first token is the word `w`, without their period.
fn statements<'a>(step: &'a Step, w: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    step.statements
        .iter()
        .filter(move |s| is(step, s.start, w))
        .map(|s| s.start..s.end - 1)
}

/// A run of input tokens kept in order, its first one unglued.
fn run(step: &Step, r: Range<usize>) -> Vec<Item> {
    r.clone()
        .map(|k| {
            if k == r.start {
                unglued(k)
            } else {
                keep(step, k)
            }
        })
        .collect()
}

// ---- correct rules ------------------------------------------------------------

/// `MOVE a TO b.` becomes `b = a.`: both operands kept, in the other order,
/// whatever they hold; `MOVE` and `TO` removed, `=` new. `TO` is the first
/// word `TO` outside brackets.
fn move_to(step: &Step, s: Range<usize>, rule: &'static str) -> Option<Edit> {
    let mut depth = 0i32;
    let to = s.clone().skip(1).find(|&k| {
        match text(step, k) {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            _ => {}
        }
        depth == 0 && is(step, k, "TO")
    })?;
    let mut with = run(step, to + 1..s.end);
    with.push(new("="));
    with.extend(run(step, s.start + 1..to));
    Some(edit(rule, s, with))
}

fn move_edits(step: &Step) -> Vec<Edit> {
    statements(step, "MOVE")
        .filter_map(|s| move_to(step, s, "TEST-MOVE-TO"))
        .collect()
}

/// The check of a test-only rule: the edit is the one the rule's function
/// derives for its anchor's statement.
fn same_as(t: &Transition, e: &Edit, derive: fn(&Step) -> Vec<Edit>) -> Result<(), Violation> {
    if derive(t.before).contains(e) {
        Ok(())
    } else {
        Err(Violation::new("F.3", "not the pattern"))
    }
}

const MOVE_TO: FixRule = FixRule {
    id: "TEST-MOVE-TO",
    edits: move_edits,
    check: Some(|t, e| same_as(t, e, move_edits)),
    min_release: None,
};

/// `DATA x.` becomes `DATA x TYPE c LENGTH 1.`: four new tokens.
fn insert_edits(step: &Step) -> Vec<Edit> {
    statements(step, "DATA")
        .filter(|s| s.len() == 2)
        .map(|s| {
            let x = s.start + 1;
            let with = vec![
                keep(step, x),
                new("TYPE"),
                new("c"),
                new("LENGTH"),
                new("1"),
            ];
            edit("TEST-INSERT", x..x + 1, with)
        })
        .collect()
}

const INSERT: FixRule = FixRule {
    id: "TEST-INSERT",
    edits: insert_edits,
    check: Some(|t, e| same_as(t, e, insert_edits)),
    min_release: None,
};

/// `IF ( a = b ).` becomes `IF a = b.`: the brackets removed.
fn parens_edits(step: &Step) -> Vec<Edit> {
    statements(step, "IF")
        .filter(|s| text(step, s.start + 1) == "(" && text(step, s.end - 1) == ")")
        .map(|s| {
            let r = s.start + 1..s.end;
            edit("TEST-PARENS", r.clone(), run(step, r.start + 1..r.end - 1))
        })
        .collect()
}

const PARENS: FixRule = FixRule {
    id: "TEST-PARENS",
    edits: parens_edits,
    check: Some(|t, e| same_as(t, e, parens_edits)),
    min_release: None,
};

/// `CALL METHOD o->m EXPORTING a = 1.` becomes `o->m( a = 1 ).`: three
/// words removed, a bracket pair new, the method name and the parameters
/// kept.
fn call_edits(step: &Step) -> Vec<Edit> {
    statements(step, "CALL")
        .filter(|s| is(step, s.start + 1, "METHOD"))
        .filter_map(|s| {
            let e = (s.start + 2..s.end).find(|&k| is(step, k, "EXPORTING"))?;
            let mut with = run(step, s.start + 2..e);
            with.push(glued("("));
            with.extend(run(step, e + 1..s.end));
            with.push(new(")"));
            Some(edit("TEST-CALL", s, with))
        })
        .collect()
}

const CALL: FixRule = FixRule {
    id: "TEST-CALL",
    edits: call_edits,
    check: Some(|t, e| same_as(t, e, call_edits)),
    min_release: None,
};

/// `ADD n TO x.` becomes `x += n.` from release 7.54 and `x = x + n.`
/// below it or without a release: the rule reads the release.
fn add_edits(step: &Step) -> Vec<Edit> {
    statements(step, "ADD")
        .filter(|s| s.len() == 4 && is(step, s.start + 2, "TO"))
        .map(|s| {
            let (n, x) = (s.start + 1, s.start + 3);
            let with = if step.release >= Some(AbapRelease::new(7, 54)) {
                vec![unglued(x), new("+="), keep(step, n)]
            } else {
                vec![
                    unglued(x),
                    new("="),
                    new(text(step, x)),
                    new("+"),
                    keep(step, n),
                ]
            };
            edit("TEST-ADD", s, with)
        })
        .collect()
}

const ADD: FixRule = FixRule {
    id: "TEST-ADD",
    edits: add_edits,
    check: Some(|t, e| same_as(t, e, add_edits)),
    min_release: None,
};

/// `ADD n TO x.` becomes `x += n.`, a rule that needs 7.54.
const ADD_754: FixRule = FixRule {
    id: "TEST-ADD-754",
    edits: |step| {
        statements(step, "ADD")
            .filter(|s| s.len() == 4 && is(step, s.start + 2, "TO"))
            .map(|s| {
                let (n, x) = (s.start + 1, s.start + 3);
                edit(
                    "TEST-ADD-754",
                    s,
                    vec![unglued(x), new("+="), keep(step, n)],
                )
            })
            .collect()
    },
    check: Some(|_, _| Ok(())),
    min_release: Some(AbapRelease::new(7, 54)),
};

fn abap() -> LanguageHint {
    LanguageHint::Explicit(Language::Abap)
}

fn fixed(src: &str, rules: &[FixRule], release: Option<AbapRelease>) -> Fixed {
    fix(src.as_bytes(), &abap(), &Options::default(), rules, release)
}

fn formatted(src: &str) -> String {
    let r = format(src.as_bytes(), &abap(), &Options::default());
    String::from_utf8(r.output.expect("output")).unwrap()
}

/// `rule` rewrites `src` to `expected` (before formatting) without a W005;
/// `fix` gives the formatted `expected` and is idempotent.
#[track_caller]
fn rewrites(rule: FixRule, src: &str, expected: &str) {
    let r = rewrite(src, &[rule], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected), "{src:?}");
    let f = fixed(src, &[rule], None);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert_eq!(out, formatted(expected));
    assert!(rewrite(&out, &[rule], None).applied.is_empty(), "F.8");
}

#[test]
fn move_to_swaps_the_operands() {
    rewrites(MOVE_TO, "MOVE a TO b.\n", "b = a.\n");
    rewrites(MOVE_TO, "x = 1.\n  MOVE a TO b.\n", "x = 1.\n  b = a.\n");
    // Operands with selectors and offsets, kept byte for byte.
    rewrites(
        MOVE_TO,
        "MOVE ls_a-f+2(3) TO <ls_b>-g.\n",
        "<ls_b>-g = ls_a-f+2(3).\n",
    );
}

#[test]
fn an_operand_moves_with_its_brackets_comments_and_pragmas() {
    rewrites(
        MOVE_TO,
        "MOVE lo->get(\n    \" the key\n    1 ) ##NO_TEXT TO ls_x-b.\n",
        "ls_x-b = lo->get(\n    \" the key\n    1 ) ##NO_TEXT.\n",
    );
    // A `TO` inside the brackets of an operand is not the one.
    rewrites(MOVE_TO, "MOVE m( to ) TO b.\n", "b = m( to ).\n");
}

#[test]
fn comments_of_removed_tokens_go_to_the_tokens_that_stay() {
    // In front of the statement: they lead the edit's first token.
    rewrites(
        MOVE_TO,
        "\" move it\nMOVE a TO b.\n",
        "\" move it\nb = a.\n",
    );
    // Behind `TO`: they trail the kept token before it in the input.
    rewrites(MOVE_TO, "MOVE a TO \" c\n  b\n  .\n", "b = a \" c\n  .\n");
    // In front of `TO`: they lead the kept token after it. The statement's
    // first line keeps the indentation of the statement.
    rewrites(MOVE_TO, "MOVE a\n  \" c\n  TO b.\n", "  \" c\nb = a.\n");
    // A period glued to the last token cannot follow a comment: the rule
    // must leave such a statement, or the checker rejects the edit.
    let r = rewrite("MOVE a TO \" c\n  b.\n", &[MOVE_TO], None);
    assert!(
        r.diagnostics[0].message.contains("F.2"),
        "{:?}",
        r.diagnostics
    );
}

#[test]
fn tokens_are_inserted() {
    rewrites(INSERT, "DATA x.\n", "DATA x TYPE c LENGTH 1.\n");
    rewrites(
        INSERT,
        "DATA x. \" flag\n",
        "DATA x TYPE c LENGTH 1. \" flag\n",
    );
}

#[test]
fn several_tokens_are_removed() {
    rewrites(PARENS, "IF ( a = b ).\nENDIF.\n", "IF a = b.\nENDIF.\n");
    rewrites(
        PARENS,
        "IF ( \" c\n  a = b ).\nENDIF.\n",
        "IF \" c\n  a = b.\nENDIF.\n",
    );
}

#[test]
fn tokens_are_removed_and_inserted_in_one_edit() {
    rewrites(
        CALL,
        "CALL METHOD lo->run EXPORTING iv_a = 1.\n",
        "lo->run( iv_a = 1 ).\n",
    );
}

#[test]
fn the_position_of_an_edit_is_its_first_new_token() {
    let f = fixed("MOVE a TO b.\n", &[MOVE_TO], None);
    let at: Vec<(u32, u32)> = f
        .rewrites
        .iter()
        .map(|r| (r.at.line, r.at.column))
        .collect();
    assert_eq!(at, [(1, 3)]);
    let f = fixed("IF ( a = b ).\nENDIF.\n", &[PARENS], None);
    let at: Vec<(u32, u32)> = f
        .rewrites
        .iter()
        .map(|r| (r.at.line, r.at.column))
        .collect();
    assert_eq!(at, [(1, 4)]);
}

// ---- abap_release ---------------------------------------------------------------

#[test]
fn a_rule_reads_the_release() {
    let src = "ADD 1 TO lv_x.\n";
    let at = |release| rewrite(src, &[ADD], release).text;
    let old = Some("lv_x = lv_x + 1.\n".to_string());
    let new = Some("lv_x += 1.\n".to_string());
    assert_eq!(at(None), old);
    assert_eq!(at(Some(AbapRelease::new(7, 50))), old);
    assert_eq!(at(Some(AbapRelease::new(7, 54))), new);
    assert_eq!(at(Some(AbapRelease::new(8, 16))), new);
}

#[test]
fn a_rule_runs_only_from_its_minimum_release() {
    let src = "ADD 1 TO lv_x.\n";
    for (release, runs) in [
        (None, false),
        (AbapRelease::parse("7.53"), false),
        (AbapRelease::parse("7.54"), true),
        (AbapRelease::parse("758"), true),
    ] {
        assert_eq!(ADD_754.runs_at(release), runs, "{release:?}");
        let f = fixed(src, &[ADD_754], release);
        assert_eq!(f.rewrites.len(), usize::from(runs), "{release:?}");
        assert!(
            f.result.diagnostics.is_empty(),
            "{:?}",
            f.result.diagnostics
        );
        let out = String::from_utf8(f.result.output.unwrap()).unwrap();
        let expected = if runs { "lv_x += 1.\n" } else { src };
        assert_eq!(out, formatted(expected));
    }
    assert!(MOVE_TO.runs_at(None));
}

// ---- faulty edits -----------------------------------------------------------------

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

/// W005 for one statement by `invariant`; the other statements keep their
/// edits, so the text is `kept`.
#[track_caller]
fn rejected(r: &Rewritten, invariant: &str, kept: Option<&str>) {
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(
        d.message.contains("this statement") && d.message.contains(&format!("check {invariant} ")),
        "{}",
        d.message
    );
    assert_eq!(r.text.as_deref(), kept);
}

/// The `MOVE` edit of the first statement, changed by `f`.
fn move_with(f: impl Fn(&Step, &mut Edit) + 'static) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let s = statements(step, "MOVE").next().expect("a MOVE");
        let mut e = move_to(step, s, "TEST-PLAN").expect("a TO");
        f(step, &mut e);
        vec![e]
    }
}

/// `MOVE a TO b.` and a second statement the plan rewrites correctly.
const TWO: &str = "MOVE a TO b.\nMOVE c TO d.\n";
const SECOND: &str = "MOVE a TO b.\nd = c.\n";

fn both(f: impl Fn(&Step, &mut Edit) + 'static) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let mut all: Vec<Edit> = statements(step, "MOVE")
            .filter_map(|s| move_to(step, s, "TEST-PLAN"))
            .collect();
        f(step, &mut all[0]);
        all
    }
}

#[test]
fn a_kept_token_that_changes_in_the_output_is_rejected() {
    // `a` glued to `=`: written so, the two are one word.
    let r = planned_run(
        TWO,
        both(|_, e| {
            let k = e.with.len() - 1;
            e.with[k] = Item::Kept {
                token: TokenIndex(1),
                glued: true,
            };
        }),
    );
    rejected(&r, "F.2", Some(SECOND));
}

#[test]
fn a_kept_token_twice_or_from_elsewhere_is_rejected() {
    let r = planned_run(TWO, both(|step, e| e.with.push(keep(step, 1))));
    rejected(&r, "F.2", Some(SECOND));
    // A token of the other statement.
    let r = planned_run(TWO, both(|step, e| e.with.push(keep(step, 6))));
    rejected(&r, "F.2", Some(SECOND));
}

#[test]
fn a_dropped_token_is_a_removed_one_and_left_to_the_rules_check() {
    // The generic checks accept the removal; the rule's check rejects it.
    let drop_a = move_with(|_, e| {
        e.with.pop();
    });
    let r = planned_run("MOVE a TO b.\n", drop_a);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("b =.\n"));
    let rule = FixRule {
        edits: |step| {
            let mut e = move_edits(step);
            e[0].with.pop();
            e
        },
        ..MOVE_TO
    };
    let r = rewrite("MOVE a TO b.\n", &[rule], None);
    rejected(&r, "F.3", None);
}

#[test]
fn a_new_token_must_be_one_token_of_its_own() {
    let new_text = |t: &'static str, g: bool| {
        both(move |_, e| {
            let k = e.with.iter().position(|x| x.kept().is_none()).unwrap();
            e.with[k] = Item::New {
                text: t.into(),
                glued: g,
            };
        })
    };
    // Two tokens.
    rejected(
        &planned_run(TWO, new_text("= =", false)),
        "F.2",
        Some(SECOND),
    );
    // Merged with the token before it.
    rejected(&planned_run(TWO, new_text("=", true)), "F.2", Some(SECOND));
    // A comment that swallows the rest of the line.
    rejected(
        &planned_run(TWO, new_text("\"=", false)),
        "F.6",
        Some(SECOND),
    );
    // A period splits the statement (E2): the generic checks accept it when
    // each of the two statements holds a token, and reject it when the
    // second would be empty.
    let r = planned_run(TWO, new_text(".", false));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("b . a.\nd = c.\n"));
    rejected(
        &planned_run(TWO, both(|_, e| e.with.push(Item::period(false)))),
        "F.6",
        Some(SECOND),
    );
    // A comma, a colon.
    rejected(&planned_run(TWO, new_text(",", false)), "F.6", Some(SECOND));
    rejected(&planned_run(TWO, new_text(":", false)), "F.6", Some(SECOND));
    // An unterminated literal: the file does not lex.
    rejected(&planned_run(TWO, new_text("'", false)), "F.2", Some(SECOND));
}

#[test]
fn brackets_must_stay_balanced() {
    let src = "CALL METHOD lo->run EXPORTING iv_a = 1.\nMOVE c TO d.\n";
    let r = planned_run(src, |step| {
        let mut e = call_edits(step);
        e[0].rule = "TEST-PLAN";
        e[0].with.pop(); // no `)`
        let mut m = statements(step, "MOVE").filter_map(|s| move_to(step, s, "TEST-PLAN"));
        e.extend(m.next());
        e
    });
    rejected(
        &r,
        "F.2",
        Some("CALL METHOD lo->run EXPORTING iv_a = 1.\nd = c.\n"),
    );
}

#[test]
fn a_range_across_statements_or_over_a_verbatim_token_is_rejected() {
    let r = planned_run(TWO, both(|_, e| e.range.end += 2));
    assert_eq!(r.diagnostics.len(), 1);
    assert!(
        r.diagnostics[0].message.contains("F.6"),
        "{:?}",
        r.diagnostics
    );
    let src = "DEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\n";
    let r = planned_run(src, |step| {
        let v = (0..step.tokens().len())
            .find(|&k| step.tokens()[k].kind == origami_abap::kinds::OPAQUE)
            .unwrap();
        vec![edit("TEST-PLAN", v..v + 1, vec![new("y")])]
    });
    rejected(&r, "F.5", None);
}

#[test]
fn a_comment_that_would_leave_its_statement_is_rejected() {
    // Lost: no token stands before the first statement.
    let r = planned_run("MOVE \" c\n  a TO b.\n", move_with(|_, _| {}));
    rejected(&r, "F.4", None);
    // Moved to another statement: the period before it.
    let src = "MOVE a TO b.\nMOVE \" c\n  c TO d.\n";
    let r = planned_run(src, both(|_, _| {}));
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert!(r.diagnostics[0].message.contains("F.4"));
    assert_eq!(r.text.as_deref(), Some("b = a.\nMOVE \" c\n  c TO d.\n"));
}

#[test]
fn two_end_of_line_comments_on_one_token_are_rejected() {
    // The comment behind `TO` would trail `a`, which has one.
    let src = "MOVE a \" one\n  TO \" two\n  b.\nMOVE c TO d.\n";
    rejected(
        &planned_run(src, both(|_, _| {})),
        "F.4",
        Some("MOVE a \" one\n  TO \" two\n  b.\nd = c.\n"),
    );
}

#[test]
fn a_pragma_is_never_created_removed_or_moved_away() {
    let src = "MOVE a ##NO_TEXT TO b.\nMOVE c TO d.\n";
    let second = "MOVE a ##NO_TEXT TO b.\nd = c.\n";
    // Kept next to the token before it: accepted.
    let r = planned_run(src, both(|_, _| {}));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("b = a ##NO_TEXT.\nd = c.\n"));
    // Removed.
    let r = planned_run(src, both(|_, e| e.with.retain(|x| x.kept() != Some(2))));
    rejected(&r, "F.4", Some(second));
    // Moved away from `a` and `TO`.
    let r = planned_run(
        src,
        both(|step, e| {
            e.with.retain(|x| x.kept() != Some(2));
            e.with.insert(0, keep(step, 2));
        }),
    );
    rejected(&r, "F.4", Some(second));
    // Created.
    let r = planned_run(TWO, both(|_, e| e.with.push(new("##NEEDED"))));
    rejected(&r, "F.4", Some(SECOND));
}

#[test]
fn new_template_pieces_are_brackets_like_others() {
    // `x = a && 'c'.` becomes `x = |{ a }c|.`
    let template = |tail: bool| {
        move |_: &Step| {
            let mut with = vec![new("|{"), unglued(2)];
            if tail {
                with.push(new("}c|"));
            }
            vec![edit("TEST-PLAN", 2..5, with)]
        }
    };
    let r = planned_run("x = a && 'c'.\n", template(true));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = |{ a }c|.\n"));
    // Without its tail the template swallows the rest of the file.
    rejected(
        &planned_run("x = a && 'c'.\n", template(false)),
        "F.2",
        None,
    );
}

#[test]
fn operands_swap_with_their_comments() {
    // `act` before `exp`: two runs of kept tokens change places, and the
    // end-of-line comment of `1` goes with it.
    let src = "m( exp = 1 \" expected\n   act = x ).\n";
    let r = planned_run(src, |step| {
        let (exp, act) = (2, 5);
        let mut with = run(step, act..act + 3);
        with.extend(run(step, exp..exp + 3));
        vec![edit("TEST-PLAN", exp..act + 3, with)]
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("m( act = x exp = 1 \" expected\n   ).\n")
    );
}

// ---- layout around comments ---------------------------------------------------------

#[test]
fn blank_lines_around_comment_lines_in_front_of_an_edit_stay() {
    // One comment line, a blank line in front of it.
    rewrites(
        MOVE_TO,
        "x = 1.\n\n  \" c\n  MOVE a TO b.\n",
        "x = 1.\n\n  \" c\n  b = a.\n",
    );
    // Several, with blank lines in front of and between them, and one
    // between the last and the statement.
    rewrites(
        MOVE_TO,
        "x = 1.\n\n\n  \" c\n\n* d\n\n  \" e\n\n  MOVE a TO b.\n",
        "x = 1.\n\n\n  \" c\n\n* d\n\n  \" e\n\n  b = a.\n",
    );
    // The edit's first item is new.
    let r = planned_run("x = 1.\n\n  \" c\n\n  MOVE a TO b.\n", |step| {
        let s = statements(step, "MOVE").next().unwrap();
        vec![edit(
            "TEST-PLAN",
            s.clone(),
            vec![new("CLEAR"), unglued(s.end - 1)],
        )]
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.\n\n  \" c\n\n  CLEAR b.\n"));
    // The first rewritten line takes the indentation of the statement, not
    // that of the line its first item stood on.
    rewrites(
        MOVE_TO,
        "x = 1.\n  \" c\n  MOVE a TO\n      b.\n",
        "x = 1.\n  \" c\n  b = a.\n",
    );
}

#[test]
fn blank_lines_around_comment_lines_at_the_start_of_the_file_stay() {
    rewrites(MOVE_TO, "\" c\n\nMOVE a TO b.\n", "\" c\n\nb = a.\n");
    rewrites(
        MOVE_TO,
        "\n\" c\n\n\" d\nMOVE a TO b.\n",
        "\n\" c\n\n\" d\nb = a.\n",
    );
}

#[test]
fn blank_lines_around_comment_lines_inside_a_statement_stay() {
    // The range starts at a token in the middle of the statement.
    let r = planned_run("IF a\n\n  \" c\n\n  \" d\n  EQ b.\nENDIF.\n", |_| {
        vec![edit("TEST-PLAN", 2..3, vec![new("=")])]
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("IF a\n\n  \" c\n\n  \" d\n  = b.\nENDIF.\n")
    );
    // Behind the range: comment lines in front of the token after it.
    rewrites(
        MOVE_TO,
        "MOVE a TO b\n\n  \" c\n\n  .\n",
        "b = a\n\n  \" c\n\n  .\n",
    );
    // The blanks in front of an end-of-line comment that stays.
    rewrites(
        MOVE_TO,
        "x = 1.    \" one\n\n  MOVE a TO b.\n",
        "x = 1.    \" one\n\n  b = a.\n",
    );
}

#[test]
fn redirected_comment_lines_keep_their_own_blank_lines() {
    // In front of the statement now, the comment takes the line breaks in
    // front of the statement: a blank line between two statements is not
    // made, the one between `a` and the comment goes.
    rewrites(
        MOVE_TO,
        "x = 1.\n  MOVE a\n\n  \" c\n  TO b.\n",
        "x = 1.\n  \" c\n  b = a.\n",
    );
    // Behind another comment, it keeps the blank lines in front of it; the
    // last comment keeps those behind it.
    rewrites(
        MOVE_TO,
        "x = 1.\n\n  \" c\n  MOVE a\n\n  \" d\n\n  TO b.\n",
        "x = 1.\n\n  \" c\n\n  \" d\n\n  b = a.\n",
    );
    // An end-of-line comment that trails another token now keeps the blank
    // line behind it.
    rewrites(
        PARENS,
        "IF ( \" c\n\n  a = b ).\nENDIF.\n",
        "IF \" c\n\n  a = b.\nENDIF.\n",
    );
}

#[test]
fn blank_lines_in_front_of_comment_lines_stay_with_crlf_line_ends() {
    let src = "x = 1.\r\n\r\n\" c\r\nMOVE a TO b.\r\n";
    let f = fixed(src, &[MOVE_TO], None);
    assert!(
        f.result.diagnostics.is_empty(),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.unwrap()).unwrap();
    assert_eq!(out, formatted("x = 1.\r\n\r\n\" c\r\nb = a.\r\n"));
    assert!(out.contains("\r\n\r\n\" c\r\n"), "{out:?}");
}
