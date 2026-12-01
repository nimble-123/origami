//! Comment and pragma edits (docs/REWRITES.md, "Comment and pragma edits
//! (E3)"), with test-only rules in miniature of the shapes ABAP-FIX-032 to
//! 034 need: `*` comment lines as `"` lines and back, end-of-line comments
//! changed and removed, comment lines removed and added, a pragma created
//! for a pseudo comment, and a pragma moved in front of the period; faulty
//! edits the generic checker must reject; the unit of a comment edit in the
//! fallback, in W005 and in `--review`; what a rule's check sees; and that
//! `format` keeps what the rules wrote (F.8).

use origami_core::{Code, FixRule, Fixed, Language, LanguageHint, Options, fix, format};
use origami_fix::{
    CommentChange, CommentEdit, Edit, Item, Rewritten, Step, Transition, Violation, rewrite,
};
use origami_syntax::{Placement, TokenIndex, Trivia, TriviaKind, TriviaPosition};
use std::cell::RefCell;

// ---- helpers ------------------------------------------------------------------

const LEAD: TriviaPosition = TriviaPosition::Leading;
const TRAIL: TriviaPosition = TriviaPosition::Trailing;

fn text(step: &Step, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn own_line(c: &Trivia) -> bool {
    matches!(
        c.kind,
        TriviaKind::Comment {
            placement: Placement::OwnLine,
            ..
        }
    )
}

/// Every comment of `step` with its token, side and index.
fn comments(step: &Step) -> Vec<(TokenIndex, TriviaPosition, usize, &Trivia)> {
    let mut out = Vec::new();
    for t in 0..=step.tokens().len() {
        let t = TokenIndex(t as u32);
        for side in [LEAD, TRAIL] {
            for (k, c) in step.comments(t, side).enumerate() {
                out.push((t, side, k, c));
            }
        }
    }
    out
}

fn change(
    rule: &'static str,
    t: TokenIndex,
    side: TriviaPosition,
    index: usize,
    c: CommentChange,
) -> Edit {
    Edit::comment(
        rule,
        CommentEdit {
            token: t,
            position: side,
            index,
            change: c,
        },
    )
}

/// What a rule's check can read of a comment edit (`Transition::comment`)
/// and of a created pragma (`Transition::created_pragma`).
fn view_check(t: &Transition, e: &Edit) -> Result<(), Violation> {
    let fail = |m: &str| Err(Violation::new("F.3", m.to_string()));
    match e.comment_edit() {
        Some(c) => {
            let Some((before, after)) = t.comment(e) else {
                return fail("no comment view");
            };
            let ok = match &c.change {
                CommentChange::Remove => before.is_some() && after.is_none(),
                CommentChange::Text(new) => {
                    before.is_some() && after.is_some_and(|a| a.text(&t.after.text) == new)
                }
                CommentChange::Add(new) => {
                    before.is_none() && after.is_some_and(|a| a.text(&t.after.text) == new)
                }
            };
            if !ok {
                return fail("the comment view does not match the edit");
            }
        }
        None => {
            if let Some((pragma, pseudo)) = t.created_pragma(e) {
                let made = t.after.token_text(pragma);
                if !made.starts_with("##") || !pseudo.text(&t.before.text).starts_with("\"#EC") {
                    return fail("the pragma view does not match the edit");
                }
            }
        }
    }
    Ok(())
}

fn same_as(t: &Transition, e: &Edit, derive: fn(&Step) -> Vec<Edit>) -> Result<(), Violation> {
    if !derive(t.before).contains(e) {
        return Err(Violation::new("F.3", "not the pattern"));
    }
    view_check(t, e)
}

// ---- correct rules --------------------------------------------------------------

/// Each `*` comment line becomes `" ` and its text without the leading
/// `*`s, as ABAP-FIX-032 does, without its conditions.
fn star_edits(step: &Step) -> Vec<Edit> {
    comments(step)
        .into_iter()
        .filter(|(.., c)| c.text(&step.text).starts_with('*'))
        .map(|(t, side, k, c)| {
            let rest = c.text(&step.text).trim_start_matches('*').trim();
            let new = if rest.is_empty() {
                "\"".to_string()
            } else {
                format!("\" {rest}")
            };
            change("TEST-STAR", t, side, k, CommentChange::Text(new))
        })
        .collect()
}

const STAR: FixRule = FixRule {
    id: "TEST-STAR",
    edits: star_edits,
    check: Some(|t, e| same_as(t, e, star_edits)),
    min_release: None,
};

/// Each `"` comment line of the form `" =x` becomes the `*` line `*x`.
fn quote_edits(step: &Step) -> Vec<Edit> {
    comments(step)
        .into_iter()
        .filter(|(.., c)| own_line(c) && c.text(&step.text).starts_with("\" ="))
        .map(|(t, side, k, c)| {
            let new = format!("*{}", &c.text(&step.text)[3..]);
            change("TEST-QUOTE", t, side, k, CommentChange::Text(new))
        })
        .collect()
}

const QUOTE: FixRule = FixRule {
    id: "TEST-QUOTE",
    edits: quote_edits,
    check: Some(|t, e| same_as(t, e, quote_edits)),
    min_release: None,
};

/// The end-of-line comment behind the period of each closer (`END…`) is
/// removed, as ABAP-FIX-033 does, without its conditions.
fn end_edits(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|s| text(step, s.start).to_ascii_uppercase().starts_with("END"))
        .filter_map(|s| {
            let p = TokenIndex((s.end - 1) as u32);
            step.comments(p, TRAIL)
                .next()
                .map(|_| change("TEST-END", p, TRAIL, 0, CommentChange::Remove))
        })
        .collect()
}

const END: FixRule = FixRule {
    id: "TEST-END",
    edits: end_edits,
    check: Some(|t, e| same_as(t, e, end_edits)),
    min_release: None,
};

/// Each `"#EC NEEDED` behind a period or comma becomes `##NEEDED` in front
/// of it, as ABAP-FIX-034 does for one pair; text behind the ID stays as a
/// comment.
fn pragma_edits(step: &Step) -> Vec<Edit> {
    let mut all = Vec::new();
    for (p, tok) in step.tokens().iter().enumerate() {
        if !matches!(text(step, p), "." | ",") {
            continue;
        }
        let at = TokenIndex(p as u32);
        let Some(c) = step.comments(at, TRAIL).next() else {
            continue;
        };
        let Some(rest) = c.text(&step.text).strip_prefix("\"#EC NEEDED") else {
            continue;
        };
        let _ = tok;
        all.push(Edit {
            rule: "TEST-PRAGMA",
            anchor: at,
            range: p..p + 1,
            with: vec![
                Item::New {
                    text: "##NEEDED".into(),
                    glued: false,
                },
                Item::Kept {
                    token: at,
                    glued: true,
                },
            ],
        });
        let rest = rest.trim();
        let c = if rest.is_empty() {
            CommentChange::Remove
        } else {
            CommentChange::Text(format!("\" {rest}"))
        };
        all.push(change("TEST-PRAGMA", at, TRAIL, 0, c));
    }
    all
}

const PRAGMA: FixRule = FixRule {
    id: "TEST-PRAGMA",
    edits: pragma_edits,
    check: Some(|t, e| same_as(t, e, pragma_edits)),
    min_release: None,
};

/// `EQ` becomes `=`: a token edit for the interplay.
fn eq_edits(step: &Step) -> Vec<Edit> {
    (0..step.tokens().len())
        .filter(|&i| text(step, i) == "EQ")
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
    check: Some(|t, e| same_as(t, e, eq_edits)),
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
/// `fix` gives the formatted `expected`, and a second `fix` over its output
/// changes nothing (F.8).
#[track_caller]
fn rewrites(rules: &[FixRule], src: &str, expected: &str) {
    let r = rewrite(src, rules, None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected), "{src:?}");
    let f = fixed(src, rules);
    // `format` may note a statement it formats generically (W003).
    assert!(
        f.result.diagnostics.iter().all(|d| d.code == Code::W003),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert_eq!(out, formatted(expected));
    assert!(rewrite(&out, rules, None).applied.is_empty(), "F.8");
    let again = fixed(&out, rules);
    assert_eq!(again.result.output.as_deref(), Some(out.as_bytes()), "F.8");
}

/// One W005 by `rule` and `invariant`; the text is `kept`.
#[track_caller]
fn rejected(r: &Rewritten, rule: &str, invariant: &str, kept: Option<&str>) {
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(
        d.message.contains(rule) && d.message.contains(&format!("check {invariant} ")),
        "{}",
        d.message
    );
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
    check: Some(view_check),
    min_release: None,
};

/// The pipeline with a rule `TEST-PLAN` that reports `plan` on `src`; its
/// check reads only what the generic checks leave.
fn planned_run(src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    rewrite(src, &[PLANNED], None)
}

/// The comment edit `c` of the `nth` comment of the file.
fn nth(nth: usize, c: CommentChange) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let (t, side, k, _) = comments(step)[nth];
        vec![change("TEST-PLAN", t, side, k, c.clone())]
    }
}

// ---- change ---------------------------------------------------------------------------

#[test]
fn a_star_line_becomes_a_quote_line() {
    rewrites(
        &[STAR],
        "* compute the total\nlv_total = lv_net + lv_tax.\n",
        "\" compute the total\nlv_total = lv_net + lv_tax.\n",
    );
    // Inside a method; `format` indents the `"` line like its statement.
    rewrites(
        &[STAR],
        "METHOD m.\n**** heading\n  x = 1.\nENDMETHOD.\n",
        "METHOD m.\n\" heading\n  x = 1.\nENDMETHOD.\n",
    );
    // A file of comments alone.
    let r = rewrite("* only\n* comments\n", &[STAR], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("\" only\n\" comments\n"));
}

#[test]
fn a_quote_line_becomes_a_star_line_in_column_1() {
    rewrites(
        &[QUOTE],
        "METHOD m.\n  \" =note\n  x = 1.\nENDMETHOD.\n",
        "METHOD m.\n*note\n  x = 1.\nENDMETHOD.\n",
    );
}

#[test]
fn an_end_of_line_comment_is_changed() {
    let src = "x = 1. \" old\ny = 2.\n";
    let r = planned_run(src, nth(0, CommentChange::Text("\" new".into())));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1. \" new\ny = 2.\n"));
    // It stays an end-of-line comment: no `*`.
    let r = planned_run(src, nth(0, CommentChange::Text("* new".into())));
    rejected(&r, "TEST-PLAN", "F.4", None);
}

#[test]
fn no_rule_makes_a_comment_that_tools_read() {
    let src = "\" text\nx = 1.\n";
    for made in [
        "\"! doc",
        "\"#EC NEEDED",
        "\"#ec needed",
        "\"#AU Risk_Level Harmless",
        "*\" sig",
        "*& frame",
    ] {
        let r = planned_run(src, nth(0, CommentChange::Text(made.into())));
        rejected(&r, "TEST-PLAN", "F.4", None);
    }
    // One already of that kind may keep it.
    let src = "x = 1. \"#EC NEEDED\n";
    let r = planned_run(src, nth(0, CommentChange::Text("\"#EC NOTEXT".into())));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1. \"#EC NOTEXT\n"));
}

#[test]
fn a_new_text_is_one_line_of_a_comment() {
    let src = "\" a\n\" b\nx = 1.\n";
    // A line break would make a second comment, or a token.
    let r = planned_run(src, nth(0, CommentChange::Text("\" a\nx".into())));
    rejected(&r, "TEST-PLAN", "F.4", None);
    // Not a comment at all.
    let r = planned_run(src, nth(0, CommentChange::Text("a".into())));
    rejected(&r, "TEST-PLAN", "F.4", None);
}

// ---- remove and add -------------------------------------------------------------------

#[test]
fn end_of_line_comments_of_closers_are_removed() {
    rewrites(
        &[END],
        "IF a = 1.\n  x = 1.\nENDIF. \" IF a = 1\ny = 2.\n",
        "IF a = 1.\n  x = 1.\nENDIF.\ny = 2.\n",
    );
    // The last statement of the file.
    rewrites(
        &[END],
        "CLASS c IMPLEMENTATION.\nENDCLASS.                    \"c\n",
        "CLASS c IMPLEMENTATION.\nENDCLASS.\n",
    );
}

#[test]
fn a_comment_line_leaves_with_its_line() {
    let src = "x = 1.\n\" gone\n\" stays\ny = 2.\n";
    let r = planned_run(src, nth(0, CommentChange::Remove));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.\n\" stays\ny = 2.\n"));
    // The last comment of the file, after the last token.
    let src = "x = 1.\n\" one\n\" two\n";
    let r = planned_run(src, nth(1, CommentChange::Remove));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.\n\" one\n"));
    let r = planned_run(src, nth(0, CommentChange::Text("* uno".into())));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1.\n* uno\n\" two\n"));
}

#[test]
fn a_comment_line_is_added_in_front_of_a_token() {
    let src = "x = 1.\n  \" b\n  y = 2.\n";
    let add = |index: usize, t: &'static str| {
        move |step: &Step| {
            vec![change(
                "TEST-PLAN",
                TokenIndex(4),
                LEAD,
                index,
                CommentChange::Add(t.into()),
            )]
            .into_iter()
            .inspect(|_| assert_eq!(text(step, 4), "y"))
            .collect()
        }
    };
    let r = planned_run(src, add(0, "\" a"));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("x = 1.\n  \" a\n  \" b\n  y = 2.\n")
    );
    let r = planned_run(src, add(1, "\" c"));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some("x = 1.\n  \" b\n  \" c\n  y = 2.\n")
    );
    // Not at an index past the comments, not a `*`, `"!` or `"#` line.
    rejected(&planned_run(src, add(2, "\" d")), "TEST-PLAN", "F.4", None);
    for t in ["* d", "\"! d", "\"#EC NEEDED"] {
        rejected(&planned_run(src, add(0, t)), "TEST-PLAN", "F.4", None);
    }
}

#[test]
fn a_comment_edit_names_a_comment_that_exists_once() {
    let src = "x = 1. \" c\n";
    let r = planned_run(src, |_| {
        vec![change(
            "TEST-PLAN",
            TokenIndex(3),
            TRAIL,
            1,
            CommentChange::Remove,
        )]
    });
    rejected(&r, "TEST-PLAN", "F.4", None);
    let r = planned_run(src, |step| {
        let mut e = nth(0, CommentChange::Remove)(step);
        e.extend(nth(0, CommentChange::Text("\" d".into()))(step));
        e
    });
    rejected(&r, "TEST-PLAN", "F.2", None);
}

#[test]
fn an_unnamed_comment_is_never_changed() {
    // A new token that holds a comment would change the comments (here
    // it also hides the period behind it).
    let src = "x = 1.\ny = 2.\n";
    let r = planned_run(src, |_| {
        vec![Edit {
            rule: "TEST-PLAN",
            anchor: TokenIndex(2),
            range: 2..3,
            with: vec![Item::New {
                text: "1 \" c".into(),
                glued: false,
            }],
        }]
    });
    rejected(&r, "TEST-PLAN", "F.6", None);
    // A token edit next to a comment line, whose new text is a comment.
    let src = "x = 1.\n\" c\ny = 2.\n";
    let r = planned_run(src, |_| {
        vec![Edit {
            rule: "TEST-PLAN",
            anchor: TokenIndex(4),
            range: 4..5,
            with: vec![Item::New {
                text: "\" d".into(),
                glued: false,
            }],
        }]
    });
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.text, None);
}

// ---- pragmas ----------------------------------------------------------------------

#[test]
fn a_pragma_is_created_for_a_pseudo_comment() {
    rewrites(
        &[PRAGMA],
        "lv_x = 'abc'. \"#EC NEEDED some text\n",
        "lv_x = 'abc' ##NEEDED. \" some text\n",
    );
    // In front of the comma of a chain.
    rewrites(
        &[PRAGMA],
        "DATA: a TYPE string, \"#EC NEEDED\n      b TYPE string.\n",
        "DATA: a TYPE string ##NEEDED,\n      b TYPE string.\n",
    );
}

#[test]
fn a_created_pragma_needs_its_unit() {
    let src = "x = 1. \"#EC NEEDED\ny = 2.\n";
    let pragma = |step: &Step| -> Edit {
        let p = 3;
        assert_eq!(text(step, p), ".");
        Edit {
            rule: "TEST-PLAN",
            anchor: TokenIndex(p as u32),
            range: p..p + 1,
            with: vec![
                Item::New {
                    text: "##NEEDED".into(),
                    glued: false,
                },
                Item::Kept {
                    token: TokenIndex(p as u32),
                    glued: true,
                },
            ],
        }
    };
    // Without the comment edit.
    let r = planned_run(src, move |step| vec![pragma(step)]);
    rejected(&r, "TEST-PLAN", "F.4", None);
    // With a change that keeps a pseudo comment.
    let r = planned_run(src, move |step| {
        let mut e = vec![pragma(step)];
        e.extend(nth(0, CommentChange::Text("\"#EC NOTEXT".into()))(step));
        e
    });
    rejected(&r, "TEST-PLAN", "F.4", None);
    // Behind a comment that is no pseudo comment.
    let src2 = "x = 1. \" NEEDED\ny = 2.\n";
    let r = planned_run(src2, move |step| {
        let mut e = vec![pragma(step)];
        e.extend(nth(0, CommentChange::Remove)(step));
        e
    });
    rejected(&r, "TEST-PLAN", "F.4", None);
    // With the removal: accepted, and one note, at the pragma.
    let r = planned_run(src, move |step| {
        let mut e = vec![pragma(step)];
        e.extend(nth(0, CommentChange::Remove)(step));
        e
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = 1 ##NEEDED.\ny = 2.\n"));
    assert_eq!(r.applied.len(), 1);
    // A new pragma anywhere else is refused.
    let r = planned_run(src, |_| {
        vec![Edit {
            rule: "TEST-PLAN",
            anchor: TokenIndex(2),
            range: 2..3,
            with: vec![
                Item::Kept {
                    token: TokenIndex(2),
                    glued: false,
                },
                Item::New {
                    text: "##NEEDED".into(),
                    glued: false,
                },
            ],
        }]
    });
    rejected(&r, "TEST-PLAN", "F.4", None);
}

#[test]
fn a_pragma_is_moved_in_front_of_the_period_but_not_across_a_comma() {
    let moved = |src: &'static str| {
        planned_run(src, |step| {
            let p = (0..step.tokens().len())
                .find(|&i| text(step, i).starts_with("##"))
                .unwrap();
            let end = (p..step.tokens().len())
                .find(|&i| text(step, i) == ".")
                .unwrap();
            let mut with: Vec<Item> = (p + 1..end).map(|i| Item::keep(step, i)).collect();
            with.push(Item::Kept {
                token: TokenIndex(p as u32),
                glued: false,
            });
            with.push(Item::Kept {
                token: TokenIndex(end as u32),
                glued: true,
            });
            vec![Edit {
                rule: "TEST-PLAN",
                anchor: TokenIndex(p as u32),
                range: p..end + 1,
                with,
            }]
        })
    };
    let r = moved("x = a ##NEEDED + b.\n");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("x = a + b ##NEEDED.\n"));
    // Across a comma: no moved pragma, and so a range that names a period.
    rejected(
        &moved("DATA: a ##NEEDED TYPE i, b TYPE i.\n"),
        "TEST-PLAN",
        "F.6",
        None,
    );
    // A pragma that carries a comment.
    rejected(
        &moved("x = a ##NEEDED \" c\n  + b.\n"),
        "TEST-PLAN",
        "F.4",
        None,
    );
}

// ---- interplay, fallback, review ---------------------------------------------------------

#[test]
fn comment_and_token_edits_of_one_statement() {
    // In one step.
    let src = "IF a EQ b. \" old\nENDIF.\n";
    let r = planned_run(src, |step| {
        let mut e = eq_edits(step);
        e[0].rule = "TEST-PLAN";
        e.extend(nth(0, CommentChange::Text("\" new".into()))(step));
        e
    });
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("IF a = b. \" new\nENDIF.\n"));
    // In later steps: a comment line in front of a token edit, the token
    // edit after the comment edit.
    rewrites(
        &[EQ, STAR],
        "* check\nIF a EQ b.\nENDIF.\n",
        "\" check\nIF a = b.\nENDIF.\n",
    );
    // A changed comment that a token edit moves: it leads the edit's first
    // item.
    let src = "* first\nMOVE EQ TO b.\n";
    let r = rewrite(src, &[EQ, STAR], None);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some("\" first\nMOVE = TO b.\n"));
}

#[test]
fn w005_restores_a_comment_while_another_statement_keeps_its_edit() {
    let src = "x = 1. \" a\ny = 2. \" b\n";
    let r = planned_run(src, |step| {
        let mut e = nth(0, CommentChange::Text("\"! doc".into()))(step);
        e.extend(nth(1, CommentChange::Remove)(step));
        e
    });
    rejected(&r, "TEST-PLAN", "F.4", Some("x = 1. \" a\ny = 2.\n"));
    assert_eq!(r.diagnostics[0].start, 0);
    // The comments after the last token are a unit of their own.
    let src = "x = 1. \" a\n\" end\n";
    let r = planned_run(src, |step| {
        let mut e = nth(0, CommentChange::Remove)(step);
        e.extend(nth(1, CommentChange::Text("*& frame".into()))(step));
        e
    });
    rejected(&r, "TEST-PLAN", "F.4", Some("x = 1.\n\" end\n"));
    assert!(r.diagnostics[0].message.contains("this comment"));
}

#[test]
fn the_position_of_a_comment_edit_is_its_line() {
    let f = fixed("x = 1.\n\n* note\ny = 2.\n", &[STAR]);
    let at: Vec<u32> = f.rewrites.iter().map(|r| r.at.line).collect();
    assert_eq!(at, [3]);
    // A removed comment: the line of its token.
    let f = fixed("IF a = 1.\nENDIF. \" x\n", &[END]);
    let at: Vec<u32> = f.rewrites.iter().map(|r| r.at.line).collect();
    assert_eq!(at, [2]);
    // A created pragma and its comment: one note.
    let f = fixed("x = 1. \"#EC NEEDED\n", &[PRAGMA]);
    assert_eq!(f.rewrites.len(), 1);
}
