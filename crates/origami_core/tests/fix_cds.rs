//! Rewrites of CDS sources (docs/REWRITES.md, "CDS sources (E4)"), with
//! test-only CDS rules in miniature of the shape CDS-FIX-001 needs: three-
//! level annotations nested into a structured one, and the reverse; faulty
//! edits that the generic checks and the model check must reject (W005,
//! the run kept); the file kinds a rule is stated for; the dispatch between
//! ABAP and CDS rules; and that `format` keeps what the rules wrote (F.8).

use origami_cds::kinds::*;
use origami_core::{
    CdsFixRule, Code, FixRule, Fixed, Language, LanguageHint, Options, fix_with, format,
};
use origami_fix::cds::{CdsStep, CdsTransition, rewrite};
use origami_fix::{Edit, Item, Rewritten, Violation};
use origami_syntax::{TokenIndex, TriviaPosition};
use std::cell::RefCell;
use std::ops::Range;

// ---- helpers ------------------------------------------------------------------

fn text(step: &CdsStep, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn kind(step: &CdsStep, i: usize) -> u16 {
    step.tokens()[i].kind
}

fn new(t: &str, glued: bool) -> Item {
    Item::New {
        text: t.into(),
        glued,
    }
}

fn kept(i: usize, glued: bool) -> Item {
    Item::Kept {
        token: TokenIndex(i as u32),
        glued,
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

fn commented(step: &CdsStep, i: usize, side: TriviaPosition) -> bool {
    step.comments(TokenIndex(i as u32), side).next().is_some()
}

/// A simple annotation `@A.b.c` or `@A.b.c: v`, v one token, at `i`: its
/// path and value token, and the token after it. The rules' own reader,
/// apart from the checker's.
fn simple(step: &CdsStep, i: usize) -> Option<([String; 3], Option<usize>, usize)> {
    let n = step.tokens().len();
    let k = |j: usize| (j < n).then(|| kind(step, j));
    let g = |j: usize| j < n && step.tokens()[j].glued;
    let shape = k(i) == Some(AT)
        && k(i + 1) == Some(IDENT)
        && [2, 4].iter().all(|&d| k(i + d) == Some(DOT) && g(i + d))
        && [3, 5].iter().all(|&d| k(i + d) == Some(IDENT) && g(i + d));
    if !shape {
        return None;
    }
    let path = [1, 3, 5].map(|d| text(step, i + d).to_string());
    if k(i + 6) == Some(COLON) {
        let v = i + 7;
        matches!(k(v), Some(STRING | NUMBER | ENUM_VALUE | IDENT)).then_some((path, Some(v), v + 1))
    } else {
        Some((path, None, i + 6))
    }
}

/// Runs of two or more simple annotations whose first two identifiers are
/// equal, with no comment between or inside them, become one structured
/// annotation `@A.b: { c: v, d: w }`.
fn nest_edits(step: &CdsStep) -> Vec<Edit> {
    let mut all = Vec::new();
    let mut i = 0;
    while i < step.tokens().len() {
        let mut run = Vec::new();
        let mut j = i;
        while let Some((path, v, end)) = simple(step, j) {
            let inner = (j..end).any(|t| {
                (t > i && commented(step, t, TriviaPosition::Leading))
                    || commented(step, t, TriviaPosition::Trailing) && t + 1 < end
            });
            if inner
                || run
                    .first()
                    .is_some_and(|(p, ..): &([String; 3], _, _)| p[..2] != path[..2])
            {
                break;
            }
            // A comment behind a leaf that is not the last ends the run.
            if !run.is_empty() && commented(step, j - 1, TriviaPosition::Trailing) {
                break;
            }
            run.push((path, v, end));
            j = end;
        }
        if run.len() < 2 {
            i += 1;
            continue;
        }
        let end = run.last().unwrap().2;
        let p = &run[0].0;
        let mut with = vec![
            new("@", step.tokens()[i].glued),
            new(&p[0], true),
            new(".", true),
            new(&p[1], true),
            new(":", true),
            new("{", false),
        ];
        for (k, (path, v, _)) in run.iter().enumerate() {
            if k > 0 {
                with.push(new(",", true));
            }
            with.push(new(&path[2], false));
            if let Some(v) = v {
                with.push(new(":", true));
                with.push(kept(*v, false));
            }
        }
        with.push(new("}", false));
        all.push(edit("CDS-TEST-NEST", i..end, with));
        i = end;
    }
    all
}

fn same_as(
    t: &CdsTransition,
    e: &Edit,
    derive: fn(&CdsStep) -> Vec<Edit>,
) -> Result<(), Violation> {
    let out = t
        .output(e)
        .ok_or_else(|| Violation::new("F.3", "no output"))?;
    if !derive(t.before).contains(e) || out.len() != e.with.len() {
        return Err(Violation::new("F.3", "not the pattern"));
    }
    Ok(())
}

const DDL: &[Language] = &[Language::Ddls, Language::Ddlx];

const NEST: CdsFixRule = CdsFixRule {
    id: "CDS-TEST-NEST",
    edits: nest_edits,
    check: Some(|t, e| same_as(t, e, nest_edits)),
    kinds: DDL,
};

/// `@A.b: { c: v, d: w }`, items of one identifier and one value token,
/// becomes `@A.b.c: v @A.b.d: w`.
fn unnest_edits(step: &CdsStep) -> Vec<Edit> {
    let n = step.tokens().len();
    let k = |j: usize| (j < n).then(|| kind(step, j));
    let mut all = Vec::new();
    for i in 0..n {
        let head = k(i) == Some(AT)
            && k(i + 1) == Some(IDENT)
            && k(i + 2) == Some(DOT)
            && k(i + 3) == Some(IDENT)
            && k(i + 4) == Some(COLON)
            && k(i + 5) == Some(LBRACE);
        if !head {
            continue;
        }
        let mut items = Vec::new();
        let mut j = i + 6;
        let end = loop {
            if k(j) != Some(IDENT) || k(j + 1) != Some(COLON) {
                break None;
            }
            items.push((j, j + 2));
            match k(j + 3) {
                Some(COMMA) => j += 4,
                Some(RBRACE) => break Some(j + 4),
                _ => break None,
            }
        };
        let Some(end) = end else { continue };
        if (i..end).any(|t| commented(step, t, TriviaPosition::Leading) && t > i)
            || (i..end - 1).any(|t| commented(step, t, TriviaPosition::Trailing))
        {
            continue;
        }
        let (a, b) = (text(step, i + 1), text(step, i + 3));
        let mut with = Vec::new();
        for (m, &(name, v)) in items.iter().enumerate() {
            with.push(new(
                "@",
                if m == 0 {
                    step.tokens()[i].glued
                } else {
                    false
                },
            ));
            with.extend([new(a, true), new(".", true), new(b, true), new(".", true)]);
            with.extend([new(text(step, name), true), new(":", true), kept(v, false)]);
        }
        all.push(edit("CDS-TEST-UNNEST", i..end, with));
    }
    all
}

const UNNEST: CdsFixRule = CdsFixRule {
    id: "CDS-TEST-UNNEST",
    edits: unnest_edits,
    check: Some(|t, e| same_as(t, e, unnest_edits)),
    kinds: DDL,
};

fn fixed(src: &str, lang: Language, cds: &[CdsFixRule]) -> Fixed {
    let hint = LanguageHint::Explicit(lang);
    fix_with(src.as_bytes(), &hint, &Options::default(), &[], cds, None)
}

fn formatted(src: &str, lang: Language) -> Option<String> {
    let r = format(
        src.as_bytes(),
        &LanguageHint::Explicit(lang),
        &Options::default(),
    );
    r.output.map(|o| String::from_utf8(o).unwrap())
}

/// `rule` rewrites `src` (DDLS) to `expected` (before formatting) without
/// a W005; `fix` gives the formatted `expected`, and a second `fix` over its
/// output changes nothing (F.8).
#[track_caller]
fn rewrites(rule: CdsFixRule, src: &str, expected: &str) {
    let r = rewrite(src, Language::Ddls, &[rule]);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected), "{src:?}");
    let f = fixed(src, Language::Ddls, &[rule]);
    assert!(
        f.result.diagnostics.iter().all(|d| d.code != Code::W005),
        "{:?}",
        f.result.diagnostics
    );
    let out = String::from_utf8(f.result.output.clone().unwrap()).unwrap();
    assert_eq!(Some(out.clone()), formatted(expected, Language::Ddls));
    assert!(
        rewrite(&out, Language::Ddls, &[rule]).applied.is_empty(),
        "F.8"
    );
    let again = fixed(&out, Language::Ddls, &[rule]);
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

type Plan = Box<dyn Fn(&CdsStep) -> Vec<Edit>>;

thread_local! {
    static PLAN: RefCell<Option<(String, Plan)>> = RefCell::new(None);
}

fn planned(step: &CdsStep) -> Vec<Edit> {
    PLAN.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

const PLANNED: CdsFixRule = CdsFixRule {
    id: "CDS-TEST-PLAN",
    edits: planned,
    check: Some(|_, _| Ok(())),
    kinds: &[
        Language::Ddls,
        Language::Ddlx,
        Language::Dcl,
        Language::Srvd,
        Language::Bdef,
    ],
};

/// The pipeline with a rule `CDS-TEST-PLAN` that reports `plan` on `src`;
/// only the generic checks judge it.
fn planned_run(
    src: &str,
    lang: Language,
    plan: impl Fn(&CdsStep) -> Vec<Edit> + 'static,
) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    rewrite(src, lang, &[PLANNED])
}

/// The nesting of the first run, changed by `f`, as a `CDS-TEST-PLAN` edit.
fn nest_with(f: impl Fn(&CdsStep, &mut Edit) + 'static) -> impl Fn(&CdsStep) -> Vec<Edit> {
    move |step| {
        let mut e = nest_edits(step).remove(0);
        e.rule = "CDS-TEST-PLAN";
        f(step, &mut e);
        vec![e]
    }
}

/// The index of the `nth` token with text `t`.
fn find(step: &CdsStep, t: &str, nth: usize) -> usize {
    (0..step.tokens().len())
        .filter(|&i| text(step, i) == t)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}. `{t}`"))
}

const VIEW: &str = "define view entity V as select from t { key k }\n";

// ---- legal edits ------------------------------------------------------------------------

#[test]
fn annotations_are_nested() {
    rewrites(
        NEST,
        &format!("@A.b.c: 1\n@A.b.d: 'x'\n@A.b.e\n{VIEW}"),
        &format!("@A.b: {{ c: 1, d: 'x', e }}\n{VIEW}"),
    );
}

#[test]
fn annotations_are_un_nested() {
    rewrites(
        UNNEST,
        &format!("@A.b: {{ c: 1, d: #X }}\n{VIEW}"),
        &format!("@A.b.c: 1 @A.b.d: #X\n{VIEW}"),
    );
}

#[test]
fn comments_in_front_of_and_behind_the_run_stay() {
    rewrites(
        NEST,
        &format!("// head\n@A.b.c: 1\n@A.b.d: 2 // tail\n{VIEW}"),
        &format!("// head\n@A.b: {{ c: 1, d: 2 }} // tail\n{VIEW}"),
    );
}

#[test]
fn element_annotations_are_their_own_scope() {
    rewrites(
        NEST,
        "define view entity V as select from t {\n  @A.b.c: 1\n  @A.b.d: 2\n  key k\n}\n",
        "define view entity V as select from t {\n  @A.b: { c: 1, d: 2 }\n  key k\n}\n",
    );
}

// ---- refused edits ----------------------------------------------------------------------

const TWO: &str = "@A.b.c: 1\n@A.b.d: 2\ndefine view entity V as select from t { key k }\n";

#[test]
fn a_changed_value_token_is_refused() {
    let r = planned_run(
        TWO,
        Language::Ddls,
        nest_with(|_, e| {
            let k = e.with.iter().position(|x| x.kept().is_some()).unwrap();
            e.with[k] = new("3", false);
        }),
    );
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
}

#[test]
fn a_reordered_or_dropped_leaf_is_refused() {
    // The items swapped: the values are kept, but not in order.
    let r = planned_run(TWO, Language::Ddls, |step| {
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        let with = vec![
            new("@", false),
            new("A", true),
            new(".", true),
            new("b", true),
            new(":", true),
            new("{", false),
            new("d", false),
            new(":", true),
            kept(two, false),
            new(",", true),
            new("c", false),
            new(":", true),
            kept(one, false),
            new("}", false),
        ];
        vec![edit("CDS-TEST-PLAN", 0..16, with)]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
    // The names swapped, the values in order: the model check finds it.
    let r = planned_run(TWO, Language::Ddls, |step| {
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        let with = vec![
            new("@", false),
            new("A", true),
            new(".", true),
            new("b", true),
            new(":", true),
            new("{", false),
            new("d", false),
            new(":", true),
            kept(one, false),
            new(",", true),
            new("c", false),
            new(":", true),
            kept(two, false),
            new("}", false),
        ];
        vec![edit("CDS-TEST-PLAN", 0..16, with)]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
    // A leaf without value dropped.
    let src = format!("@A.b.c: 1\n@A.b.e\n{VIEW}");
    let r = planned_run(
        &src,
        Language::Ddls,
        nest_with(|_, e| {
            let n = e.with.len();
            e.with.truncate(n - 3);
            e.with.push(new("}", false));
        }),
    );
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
}

#[test]
fn a_run_holds_no_comment_and_one_introducer() {
    // A comment between the annotations: the range is no run.
    let src = format!("@A.b.c: 1\n// mid\n@A.b.d: 2\n{VIEW}");
    let r = planned_run(&src, Language::Ddls, |step| {
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        let with = vec![
            new("@", false),
            new("A", true),
            new(".", true),
            new("b", true),
            new(":", true),
            new("{", false),
            new("c", false),
            new(":", true),
            kept(one, false),
            new(",", true),
            new("d", false),
            new(":", true),
            kept(two, false),
            new("}", false),
        ];
        vec![edit("CDS-TEST-PLAN", 0..16, with)]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.4", None);
    // `@` and `@<` in one range.
    let src = "define view entity V as select from t { key k @A.b.c: 1 @<A.b.d: 2 }\n";
    let r = planned_run(src, Language::Ddls, |step| {
        let at = find(step, "@", 0);
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        let with = vec![
            new("@", false),
            new("A", true),
            new(".", true),
            new("b", true),
            new(":", true),
            new("{", false),
            new("c", false),
            new(":", true),
            kept(one, false),
            new(",", true),
            new("d", false),
            new(":", true),
            kept(two, false),
            new("}", false),
        ];
        vec![edit("CDS-TEST-PLAN", at..at + 16, with)]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.6", None);
}

#[test]
fn a_run_lies_in_one_scope_and_starts_at_an_annotation() {
    // Two scopes: the entity's and an element's, with tokens between.
    let src = "@A.b.c: 1\ndefine view entity V as select from t { @A.b.d: 2 key k }\n";
    let r = planned_run(src, Language::Ddls, |step| {
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        let with = vec![kept(one, false), kept(two, false)];
        vec![edit("CDS-TEST-PLAN", 0..two + 1, with)]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.6", None);
    // Inside an array.
    let src = format!("@A.b: [ 'x', 'y' ]\n{VIEW}");
    let r = planned_run(&src, Language::Ddls, |step| {
        let x = find(step, "'x'", 0);
        vec![edit(
            "CDS-TEST-PLAN",
            x..x + 3,
            vec![kept(x, false), new(",", true), kept(x + 2, false)],
        )]
    });
    rejected(&r, "CDS-TEST-PLAN", "F.6", None);
}

#[test]
fn a_new_token_outside_the_allowed_set_is_refused() {
    let r = planned_run(
        TWO,
        Language::Ddls,
        nest_with(|_, e| {
            let n = e.with.len();
            e.with.insert(n - 1, new(";", true));
        }),
    );
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
    // An identifier that is no identifier of the run's paths.
    let r = planned_run(
        TWO,
        Language::Ddls,
        nest_with(|_, e| {
            e.with[1] = new("Z", true);
        }),
    );
    rejected(&r, "CDS-TEST-PLAN", "F.2", None);
}

#[test]
fn a_rule_runs_only_on_its_file_kinds() {
    // DCL, SRVD and BDEF: the rule stated for DDLS and DDLX does not run.
    for lang in [Language::Dcl, Language::Srvd, Language::Bdef] {
        let r = rewrite(TWO, lang, &[NEST]);
        assert_eq!(r, Rewritten::default(), "{lang:?}");
    }
    // DDLX: it does.
    let src = "@A.b.c: 1\n@A.b.d: 2\nannotate entity V with { k; }\n";
    let r = rewrite(src, Language::Ddlx, &[NEST]);
    assert_eq!(
        r.text.as_deref(),
        Some("@A.b: { c: 1, d: 2 }\nannotate entity V with { k; }\n")
    );
}

#[test]
fn abap_rules_never_run_on_cds_files_and_the_reverse() {
    const ANY: FixRule = FixRule {
        id: "ABAP-TEST-ANY",
        edits: |_| Vec::new(),
        check: None,
        min_release: None,
    };
    let opts = Options::default();
    let ddls = LanguageHint::Explicit(Language::Ddls);
    let f = fix_with(TWO.as_bytes(), &ddls, &opts, &[ANY], &[], None);
    assert!(f.rewrites.is_empty());
    assert_eq!(f.result.output, format(TWO.as_bytes(), &ddls, &opts).output);
    let abap = "* @A.b.c: 1\nx = 1.\n";
    let hint = LanguageHint::Explicit(Language::Abap);
    let f = fix_with(abap.as_bytes(), &hint, &opts, &[], &[NEST, PLANNED], None);
    assert!(f.rewrites.is_empty());
    assert_eq!(
        f.result.output,
        format(abap.as_bytes(), &hint, &opts).output
    );
}

// ---- fallback, review, structural errors ----------------------------------------------

#[test]
fn w005_for_one_run_while_another_keeps_its_edit() {
    let src = "@A.b.c: 1\n@A.b.d: 2\ndefine view entity V as select from t {\n  @E.f.g: 3\n  @E.f.h: 4\n  key k\n}\n";
    let r = planned_run(src, Language::Ddls, |step| {
        let mut all = nest_edits(step);
        for e in &mut all {
            e.rule = "CDS-TEST-PLAN";
        }
        // The second run gets a changed value.
        let k = all[1].with.iter().position(|x| x.kept().is_some()).unwrap();
        all[1].with[k] = new("9", false);
        all
    });
    rejected(
        &r,
        "CDS-TEST-PLAN",
        "F.2",
        Some(
            "@A.b: { c: 1, d: 2 }\ndefine view entity V as select from t {\n  @E.f.g: 3\n  @E.f.h: 4\n  key k\n}\n",
        ),
    );
    assert!(r.diagnostics[0].message.contains("this annotation"));
    assert_eq!(r.diagnostics[0].start as usize, src.find("@E").unwrap());
}

#[test]
fn the_position_of_an_edit_is_its_first_new_token() {
    let f = fixed(
        &format!("// c\n@A.b.c: 1\n@A.b.d: 2\n{VIEW}"),
        Language::Ddls,
        &[NEST],
    );
    let at: Vec<(&str, u32)> = f.rewrites.iter().map(|r| (r.rule, r.at.line)).collect();
    assert_eq!(at, [("CDS-TEST-NEST", 2)]);
}

#[test]
fn a_file_with_a_structural_error_is_neither_rewritten_nor_formatted() {
    for src in [
        "@A.b.c: 1\n@A.b.d: 2\ndefine view entity V as select from t { key k\n",
        "@A.b.c: 'x\n@A.b.d: 2\ndefine view entity V as select from t { key k }\n",
    ] {
        assert_eq!(rewrite(src, Language::Ddls, &[NEST]), Rewritten::default());
        let f = fixed(src, Language::Ddls, &[NEST]);
        assert!(f.result.output.is_none(), "{src:?}");
        assert!(f.rewrites.is_empty());
        assert!(
            f.result
                .diagnostics
                .iter()
                .any(|d| matches!(d.code, Code::E001 | Code::E002)),
            "{:?}",
            f.result.diagnostics
        );
    }
}

// ---- runs that meet, and the strict reading of annotations -------------------------------

#[test]
fn two_runs_of_one_scope_meet_at_a_comment_and_both_are_rewritten() {
    rewrites(
        NEST,
        &format!("@A.b.c: 1\n@A.b.d: 2 // x\n@A.b.e: 3\n@A.b.f: 4\n{VIEW}"),
        &format!("@A.b: {{ c: 1, d: 2 }} // x\n@A.b: {{ e: 3, f: 4 }}\n{VIEW}"),
    );
    // A comment line in front of the second run.
    rewrites(
        NEST,
        &format!("@A.b.c: 1\n@A.b.d: 2\n// x\n@A.b.e: 3\n@A.b.f: 4\n{VIEW}"),
        &format!("@A.b: {{ c: 1, d: 2 }}\n// x\n@A.b: {{ e: 3, f: 4 }}\n{VIEW}"),
    );
}

#[test]
fn w005_on_one_of_two_runs_that_meet_keeps_the_other() {
    let src = format!("@A.b.c: 1\n@A.b.d: 2 // x\n@A.b.e: 3\n@A.b.f: 4\n{VIEW}");
    let r = planned_run(&src, Language::Ddls, |step| {
        let mut all = nest_edits(step);
        for e in &mut all {
            e.rule = "CDS-TEST-PLAN";
        }
        let k = all[1].with.iter().position(|x| x.kept().is_some()).unwrap();
        all[1].with[k] = new("9", false);
        all
    });
    rejected(
        &r,
        "CDS-TEST-PLAN",
        "F.2",
        Some(&format!(
            "@A.b: {{ c: 1, d: 2 }} // x\n@A.b.e: 3\n@A.b.f: 4\n{VIEW}"
        )),
    );
    // Two ranges that touch within one run stay refused.
    let r = planned_run(TWO, Language::Ddls, |step| {
        let (one, two) = (find(step, "1", 0), find(step, "2", 0));
        // Each annotation written anew as it stands, its value kept.
        let same = |r: Range<usize>| {
            let value = r.end - 1;
            let with = r
                .clone()
                .map(|i| {
                    let glued = step.tokens()[i].glued;
                    if i == value {
                        kept(i, glued)
                    } else {
                        new(text(step, i), glued)
                    }
                })
                .collect();
            edit("CDS-TEST-PLAN", r, with)
        };
        vec![same(0..one + 1), same(one + 1..two + 1)]
    });
    assert!(
        r.diagnostics
            .iter()
            .any(|d| d.message.contains("overlap or touch")),
        "{:?}",
        r.diagnostics
    );
}

#[test]
fn a_value_continued_by_a_glued_token_is_unreadable() {
    // `1E5` is no value: the run would end at `1`, and `{ c: 2, d: 1 }E5`
    // would follow. The scope is left.
    let src = format!("@A.b.c: 2\n@A.b.d: 1E5\n{VIEW}");
    let r = rewrite(&src, Language::Ddls, &[NEST]);
    rejected(&r, "CDS-TEST-NEST", "F.6", None);
}

#[test]
fn an_exponent_is_exactly_e_minus_number() {
    for v in ["1E+5", "1e-5", "1E5"] {
        let src = format!("@A.b.c: 2\n@A.b.d: {v}\n{VIEW}");
        let r = rewrite(&src, Language::Ddls, &[NEST]);
        rejected(&r, "CDS-TEST-NEST", "F.6", None);
    }
}

#[test]
fn an_unreadable_annotation_leaves_its_whole_scope() {
    // In front of the run or behind it: empty, with a trailing comma, no
    // value.
    for bad in ["@X: [ ]", "@X: { }", "@X: { y: }", "@X: [ 1, ]", "@X: foo"] {
        for src in [
            format!("{bad}\n@A.b.c: 1\n@A.b.d: 2\n{VIEW}"),
            format!("@A.b.c: 1\n@A.b.d: 2\n{bad}\n{VIEW}"),
        ] {
            let r = rewrite(&src, Language::Ddls, &[NEST]);
            rejected(&r, "CDS-TEST-NEST", "F.6", None);
        }
    }
    // Another scope is rewritten.
    let src =
        "@X: [ ]\ndefine view entity V as select from t {\n  @A.b.c: 1\n  @A.b.d: 2\n  key k\n}\n";
    let r = rewrite(src, Language::Ddls, &[NEST]);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(
        r.text.as_deref(),
        Some(
            "@X: [ ]\ndefine view entity V as select from t {\n  @A.b: { c: 1, d: 2 }\n  key k\n}\n"
        )
    );
}

#[test]
fn a_comment_inside_an_annotation_leaves_its_whole_scope() {
    let src = format!("@X: {{ y: 1, // c\n  z: 2 }}\n@A.b.c: 1\n@A.b.d: 2\n{VIEW}");
    let r = rewrite(&src, Language::Ddls, &[NEST]);
    rejected(&r, "CDS-TEST-NEST", "F.6", None);
}
