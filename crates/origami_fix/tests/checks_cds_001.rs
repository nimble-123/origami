//! The F.3 check of CDS-FIX-001 against docs/REWRITES.md, through the real
//! CDS pipeline: a test-only rule under the ID `CDS-FIX-001` reports
//! hand-chosen edits, judged by the generic checks and then by the check
//! registered in `CDS_CHECKS`. The check must accept every rewrite of the
//! specification and reject every excluded scope, wrong report and wrong
//! result (W005, nothing rewritten). Where the generic checks reject an
//! edit first, the test only asserts the rejection.

use origami_cds::kinds::*;
use origami_fix::cds::{CdsRule, CdsStep, rewrite};
use origami_fix::checks::CDS_CHECKS;
use origami_fix::{Edit, Item, Rewritten};
use origami_syntax::{Code, Language, TokenIndex};
use std::cell::RefCell;
use std::ops::Range;

const ID: &str = "CDS-FIX-001";

const VIEW: &str = "define view entity Z as select from t { key k }\n";

// ---- the test-only rule ---------------------------------------------------------------

type Plan = Box<dyn Fn(&CdsStep) -> Vec<Edit>>;

thread_local! {
    static PLAN: RefCell<Option<(String, Plan)>> = RefCell::new(None);
}

fn planned(step: &CdsStep) -> Vec<Edit> {
    // The plan is made for the input; a later pass reports nothing (F.7).
    PLAN.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

/// The pipeline on `src` of kind `lang` with a rule `CDS-FIX-001` that
/// reports `plan`, for every file kind, judged by the registered check.
fn run(lang: Language, src: &str, plan: impl Fn(&CdsStep) -> Vec<Edit> + 'static) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    let check = CDS_CHECKS.iter().find(|c| c.0 == ID).map(|c| c.1);
    assert!(check.is_some(), "no check registered for {ID}");
    let rule = CdsRule {
        id: ID,
        edits: planned,
        check,
        kinds: &[
            Language::Ddls,
            Language::Ddlx,
            Language::Dcl,
            Language::Bdef,
            Language::Srvd,
        ],
    };
    rewrite(src, lang, &[rule])
}

/// The tokens of the first occurrence of `part` in the step's text.
fn tokens_of(step: &CdsStep, part: &str) -> Range<usize> {
    let from = step
        .text
        .find(part)
        .unwrap_or_else(|| panic!("no {part:?}")) as u32;
    let to = from + part.len() as u32;
    let inside: Vec<usize> = (0..step.tokens().len())
        .filter(|&i| step.tokens()[i].start >= from && step.tokens()[i].end <= to)
        .collect();
    inside[0]..inside[inside.len() - 1] + 1
}

/// Whether token `i` of `step` is a value token in the syntactic sense the
/// tests need: inside brackets or an unchecked expression, or not one of
/// the tokens an annotation's writing consists of (introducers, path
/// identifiers, `.`, `:`, `,`, `{`, `}`).
fn values(step: &CdsStep, r: Range<usize>) -> Vec<bool> {
    let mut depth = 0usize;
    let mut out = Vec::new();
    for i in r.clone() {
        let k = step.tokens()[i].kind;
        let prev = (i > r.start).then(|| step.tokens()[i - 1].kind);
        let value = depth > 0
            || match k {
                AT | AT_LT | DOT | COLON | COMMA | LBRACE | RBRACE => false,
                IDENT => !matches!(prev, None | Some(AT | AT_LT | DOT | LBRACE | COMMA)),
                _ => true,
            };
        match k {
            LBRACKET | LPAREN => depth += 1,
            RBRACKET | RPAREN => depth -= 1,
            _ => {}
        }
        out.push(value);
    }
    out
}

/// The edit that replaces the tokens of `part` by `with` (CDS text): the
/// value tokens of `with` are kept tokens of `part` in order where their
/// text matches, all others new; glue as in `with`, the first item's as in
/// the input.
fn edit_for(step: &CdsStep, part: &str, with: &str) -> Edit {
    let range = tokens_of(step, part);
    let out = CdsStep::new(with.to_string(), step.lang).expect("a valid replacement");
    let n = out.tokens().len();
    let old: Vec<usize> = range
        .clone()
        .zip(values(step, range.clone()))
        .filter(|&(_, v)| v)
        .map(|(i, _)| i)
        .collect();
    let mut next = 0;
    let mut items = Vec::new();
    for (k, v) in values(&out, 0..n).into_iter().enumerate() {
        let t = out.token_text(TokenIndex(k as u32));
        let glued = if k == 0 {
            step.tokens()[range.start].glued
        } else {
            out.tokens()[k].glued
        };
        let keep = v && old.get(next).is_some_and(|&i| step.token_text(ix(i)) == t);
        items.push(if keep {
            next += 1;
            Item::Kept {
                token: ix(old[next - 1]),
                glued,
            }
        } else {
            Item::New {
                text: t.to_string(),
                glued,
            }
        });
    }
    Edit {
        rule: ID,
        anchor: ix(range.start),
        range,
        with: items,
    }
}

fn ix(i: usize) -> TokenIndex {
    TokenIndex(i as u32)
}

/// The pipeline with one edit per pair (`part`, `with`).
fn edits(lang: Language, src: &str, pairs: &'static [(&'static str, &'static str)]) -> Rewritten {
    run(lang, src, move |step| {
        pairs.iter().map(|(p, w)| edit_for(step, p, w)).collect()
    })
}

fn ddls(src: &str, part: &'static str, with: &'static str) -> Rewritten {
    run(Language::Ddls, src, move |step| {
        vec![edit_for(step, part, with)]
    })
}

#[track_caller]
fn accepted(r: &Rewritten, expected: &str) {
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected));
}

/// One W005 by any check, nothing rewritten.
#[track_caller]
fn rejected(r: &Rewritten) -> String {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(d.message.contains(ID), "{}", d.message);
    d.message.clone()
}

/// Rejected by the rule's check (F.3) for the reason `what`.
#[track_caller]
fn rejected_for(r: &Rewritten, what: &str) {
    let m = rejected(r);
    assert!(m.contains("check F.3 "), "not F.3: {m}");
    assert!(m.contains(what), "not for {what}: {m}");
}

/// Rejected by the generic checker (F.6) for a scope it cannot read: an
/// unreadable annotation or a comment inside one. The rule's check rejects
/// the same scopes by Pattern 1; `cds_fix_001.rs` tests that apart.
#[track_caller]
fn unreadable(r: &Rewritten) {
    let m = rejected(r);
    assert!(m.contains("check F.6 "), "not F.6: {m}");
    assert!(
        m.contains("an annotation the checker cannot read or a comment inside an annotation"),
        "not for the scope: {m}"
    );
}

// ---- the examples ------------------------------------------------------------------------

#[test]
fn the_check_is_registered() {
    assert_eq!(
        CDS_CHECKS.iter().map(|c| c.0).collect::<Vec<_>>(),
        [ID],
        "one CDS check, by ID"
    );
}

#[test]
fn example_three_levels_are_nested() {
    let run = "@ObjectModel.usageType.serviceQuality: #X\n\
               @ObjectModel.usageType.sizeCategory: #S\n\
               @ObjectModel.usageType.dataClass: #MIXED";
    let with =
        "@ObjectModel.usageType: { serviceQuality: #X, sizeCategory: #S, dataClass: #MIXED }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn example_two_levels_are_written_dotted() {
    let run = "@UI: { lineItem:       [ { position: 20, label: '1st Operand' } ],\n\
               \x20              identification: [ { position: 20, label: '1st Operand' } ] }";
    let with = "@UI.lineItem: [ { position: 20, label: '1st Operand' } ]\n\
                @UI.identification: [ { position: 20, label: '1st Operand' } ]";
    let src = format!("define view entity Z as select from t {{\n  {run}\n  key k\n}}\n");
    // The engine writes the items of a sequence apart by one blank.
    let out = format!(
        "define view entity Z as select from t {{\n  {}\n  key k\n}}\n",
        with.replace('\n', " ")
    );
    accepted(&ddls(&src, run, with), &out);
}

#[test]
fn example_an_object_of_the_second_level_is_lifted() {
    let run = "@UI: { headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' } }";
    let with = "@UI.headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn not_rewritten_annotations_that_stand_apart() {
    let src = format!(
        "@ObjectModel.usageType.serviceQuality: #X\n\
         @EndUserText.label: 'Travel'\n\
         @ObjectModel.usageType.sizeCategory: #S\n{VIEW}"
    );
    let run = "@ObjectModel.usageType.serviceQuality: #X\n\
               @EndUserText.label: 'Travel'\n\
               @ObjectModel.usageType.sizeCategory: #S";
    // The same leaves in braces of one level: W(R) is the run itself.
    let r = ddls(
        &src,
        run,
        "@ObjectModel.usageType: { serviceQuality: #X } @EndUserText.label: 'Travel' \
         @ObjectModel.usageType: { sizeCategory: #S }",
    );
    rejected_for(&r, "Pattern 3");
    // Merged across the annotation between: the order changes.
    let r = ddls(
        &src,
        run,
        "@ObjectModel.usageType: { serviceQuality: #X, sizeCategory: #S } \
         @EndUserText.label: 'Travel'",
    );
    rejected(&r);
}

#[test]
fn not_rewritten_inside_an_array() {
    let run = "@Consumption.valueHelpDefinition: [ { entity.name: 'I_CurrencyStdVH',\n\
               \x20                                     entity.element: 'Currency' } ]";
    let src = format!("{run}\n{VIEW}");
    // Nested inside the element of the array.
    let r = ddls(
        &src,
        run,
        "@Consumption.valueHelpDefinition: [ { entity: { name: 'I_CurrencyStdVH', \
         element: 'Currency' } } ]",
    );
    rejected(&r);
    // The array as a whole: one leaf of two identifiers, written dotted
    // already; braces around it are no canonical writing.
    let r = ddls(
        &src,
        run,
        "@Consumption: { valueHelpDefinition: [ { entity.name: 'I_CurrencyStdVH', \
         entity.element: 'Currency' } ] }",
    );
    rejected_for(&r, "Pattern 3");
}

// ---- rewrites the check accepts ------------------------------------------------------------

#[test]
fn a_ddlx_annotate_block_is_rewritten_alike() {
    let src = "@Metadata.layer: #CORE\nannotate entity Z with\n{\n  \
               @UI.lineItem.position: 10\n  @UI.lineItem.label: 'Total'\n  amount;\n}\n";
    let r = run(Language::Ddlx, src, |step| {
        vec![edit_for(
            step,
            "@UI.lineItem.position: 10\n  @UI.lineItem.label: 'Total'",
            "@UI.lineItem: { position: 10, label: 'Total' }",
        )]
    });
    accepted(
        &r,
        "@Metadata.layer: #CORE\nannotate entity Z with\n{\n  \
         @UI.lineItem: { position: 10, label: 'Total' }\n  amount;\n}\n",
    );
}

#[test]
fn inside_braces_leaves_are_grouped_by_their_next_identifier() {
    let run = "@A.b.c.x: 1\n@A.b.c.y: 2\n@A.b.d: 3";
    let with = "@A.b: { c: { x: 1, y: 2 }, d: 3 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn the_prefix_is_the_longest_common_beginning() {
    let run = "@A.b.c.x: 1\n@A.b.c.y: 2";
    let with = "@A.b.c: { x: 1, y: 2 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
    let run = "@A.b.c.x.p: 1\n@A.b.c.x.q: 2\n@A.b.d.y: 3";
    let with = "@A.b: { c.x: { p: 1, q: 2 }, d.y: 3 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn the_whole_run_is_replaced_with_its_single_leaves() {
    let run = "@EndUserText.label: 'T'\n@A.b.c: 1\n@A.b.d: 2\n@X.y: 3";
    let with = "@EndUserText.label: 'T' @A.b: { c: 1, d: 2 } @X.y: 3";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn groups_differ_in_their_second_identifier() {
    let run = "@A.b.c: 1\n@A.b.d: 2\n@A.x.y: 3\n@A.x.z: 4";
    let with = "@A.b: { c: 1, d: 2 } @A.x: { y: 3, z: 4 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn a_run_of_post_annotations_keeps_its_introducer() {
    let src = "define view Z as select from t {\n  key k @<A.b.c: 1 @<A.b.d: 2,\n  f\n}\n";
    let r = ddls(src, "@<A.b.c: 1 @<A.b.d: 2", "@<A.b: { c: 1, d: 2 }");
    accepted(
        &r,
        "define view Z as select from t {\n  key k @<A.b: { c: 1, d: 2 },\n  f\n}\n",
    );
}

#[test]
fn leaves_without_value_and_nested_single_leaves() {
    let run = "@A: { b: { c: 1 } }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, "@A.b.c: 1"),
        &format!("@A.b.c: 1\n{VIEW}"),
    );
    let run = "@A: { b.c, b.d: 1 }";
    let with = "@A.b: { c, d: 1 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn values_are_kept_as_they_are() {
    let run = "@A.b.c: [ 1, 2 ]\n@A.b.d: #( 'x' )\n@A.b.e: -1.5E-3\n@A.b.f: TRUE\n@A.b.g: null";
    let with = "@A.b: { c: [ 1, 2 ], d: #( 'x' ), e: -1.5E-3, f: TRUE, g: null }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

#[test]
fn comments_in_front_of_and_behind_the_run_stay() {
    let src = format!("// head\n@A.b.c: 1\n@A.b.d: 2 // tail\n{VIEW}");
    let r = ddls(&src, "@A.b.c: 1\n@A.b.d: 2", "@A.b: { c: 1, d: 2 }");
    accepted(
        &r,
        &format!("// head\n@A.b: {{ c: 1, d: 2 }} // tail\n{VIEW}"),
    );
}

#[test]
fn example_a_comment_between_two_runs() {
    // Two edits in one step, which meet at the comment.
    let src = "@A.b.c: 1\n@A.b.d: 2\n\
               // a comment between two runs: two edits, which meet at the comment\n\
               @E.f.g: 'x'\n@E.f.h: 'y'\n\
               define view entity Z as select from t { key k }\n";
    let r = edits(
        Language::Ddls,
        src,
        &[
            ("@A.b.c: 1\n@A.b.d: 2", "@A.b: { c: 1, d: 2 }"),
            ("@E.f.g: 'x'\n@E.f.h: 'y'", "@E.f: { g: 'x', h: 'y' }"),
        ],
    );
    accepted(
        &r,
        &format!(
            "@A.b: {{ c: 1, d: 2 }}\n\
             // a comment between two runs: two edits, which meet at the comment\n\
             @E.f: {{ g: 'x', h: 'y' }}\n{VIEW}"
        ),
    );
}

#[test]
fn runs_of_two_scopes_are_rewritten_in_one_step() {
    let src = "@A.b.c: 1\n@A.b.d: 2\ndefine view entity Z as select from t {\n  \
               @X.y.z: 3\n  @X.y.w: 4\n  key k\n}\n";
    let r = edits(
        Language::Ddls,
        src,
        &[
            ("@A.b.c: 1\n@A.b.d: 2", "@A.b: { c: 1, d: 2 }"),
            ("@X.y.z: 3\n  @X.y.w: 4", "@X.y: { z: 3, w: 4 }"),
        ],
    );
    accepted(
        &r,
        "@A.b: { c: 1, d: 2 }\ndefine view entity Z as select from t {\n  \
         @X.y: { z: 3, w: 4 }\n  key k\n}\n",
    );
}

#[test]
fn near_misses_that_are_rewritten() {
    // A leaf dotted and one in braces under the same two identifiers.
    let run = "@A.b.c: 1\n@A.b: { d: 2 }";
    let with = "@A.b: { c: 1, d: 2 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
    // Leaves of one object that do not stand next to each other.
    let run = "@A: { b.c: 1, x: 2, b.d: 3 }";
    let with = "@A.b.c: 1 @A.x: 2 @A.b.d: 3";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
}

// ---- excluded scopes --------------------------------------------------------------------

const TWO: &str = "@A.b.c: 1\n@A.b.d: 2";
const NESTED: &str = "@A.b: { c: 1, d: 2 }";

#[test]
fn a_scope_with_an_unreadable_annotation_is_left() {
    for rest in [
        "@X: { }",
        "@X.y: [ ]",
        "@X: foo",
        "@X: { y: }",
        "@X: [ 1, ]",
    ] {
        // Behind the run, in its scope.
        let r = ddls(&format!("{TWO}\n{rest}\n{VIEW}"), TWO, NESTED);
        unreadable(&r);
        // In front of it: the annotation reaches as far as its brackets.
        let r = ddls(&format!("{rest}\n{TWO}\n{VIEW}"), TWO, NESTED);
        unreadable(&r);
    }
}

#[test]
fn a_value_that_a_glued_token_continues_is_unreadable() {
    // The value tokens as the generic checker reads them: `1E5` and `#X.Y`
    // end after their first token (the rest stays behind the run), `1E+5`
    // and `1e-5` are whole exponents to it. The specification's exponent is
    // a glued `E`, `-` and `NUMBER`; anything glued on is unreadable.
    for (v, n) in [("1E5", 1), ("#X.Y", 1), ("1E+5", 4), ("1e-5", 4)] {
        let src = format!("@A.b.c: 2\n@A.b.d: {v}\n{VIEW}");
        let r = run(Language::Ddls, &src, move |step| {
            let tokens = step.tokens();
            let at = (0..tokens.len())
                .filter(|&i| tokens[i].kind == AT)
                .nth(1)
                .expect("two annotations");
            let value = at + 7..at + 7 + n;
            let two = value.start - 8;
            let new = |t: &str, glued| Item::New {
                text: t.into(),
                glued,
            };
            let mut with = vec![
                new("@", false),
                new("A", true),
                new(".", true),
                new("b", true),
                new(":", true),
                new("{", false),
                new("c", false),
                new(":", true),
                Item::Kept {
                    token: ix(two),
                    glued: false,
                },
                new(",", true),
                new("d", false),
                new(":", true),
            ];
            for i in value.clone() {
                with.push(Item::Kept {
                    token: ix(i),
                    glued: i > value.start && tokens[i].glued,
                });
            }
            with.push(new("}", false));
            vec![Edit {
                rule: ID,
                anchor: ix(0),
                range: 0..value.end,
                with,
            }]
        });
        unreadable(&r);
    }
}

#[test]
fn a_scope_with_a_comment_inside_an_annotation_is_left() {
    let src = format!("{TWO}\n// split\n@X: {{ y: 1, // inside\n z: 2 }}\n{VIEW}");
    unreadable(&ddls(&src, TWO, NESTED));
    let src = format!("{TWO}\n// split\n@X: {{ y: 1, /* inside */ z: 2 }}\n{VIEW}");
    unreadable(&ddls(&src, TWO, NESTED));
}

#[test]
fn a_scope_with_a_repeated_name_is_left() {
    let r = ddls(
        &format!("{TWO}\n@A.b.c: 3\n{VIEW}"),
        "@A.b.c: 1\n@A.b.d: 2\n@A.b.c: 3",
        "@A.b: { c: 1, d: 2, c: 3 }",
    );
    rejected_for(&r, "Pattern 2");
    // Repeated in another run, letter case aside.
    let r = ddls(&format!("{TWO}\n// split\n@a.B.C: 3\n{VIEW}"), TWO, NESTED);
    rejected_for(&r, "Pattern 2");
    // A name alone and with subannotations.
    let r = ddls(&format!("{TWO}\n// split\n@A.b: 3\n{VIEW}"), TWO, NESTED);
    rejected_for(&r, "Pattern 2");
    let r = ddls(
        &format!("{TWO}\n// split\n@A.b.c.x: 3\n{VIEW}"),
        TWO,
        NESTED,
    );
    rejected_for(&r, "Pattern 2");
}

#[test]
fn a_name_repeated_under_the_other_introducer_leaves_the_scope() {
    let src = "define view Z as select from t {\n  key k @<A.b.c: 1 @<A.b.d: 2 @A.b.c: 3 f\n}\n";
    let r = ddls(src, "@<A.b.c: 1 @<A.b.d: 2", "@<A.b: { c: 1, d: 2 }");
    rejected_for(&r, "Pattern 2");
}

#[test]
fn other_file_kinds_are_left() {
    let dcl = "@EndUserText.label: 'x'\n@MappingRole.a.b: true\n@MappingRole.a.c: true\n\
               define role Z {\n  grant select on I_X;\n}\n";
    let r = run(Language::Dcl, dcl, |step| {
        vec![edit_for(
            step,
            "@EndUserText.label: 'x'\n@MappingRole.a.b: true\n@MappingRole.a.c: true",
            "@EndUserText.label: 'x' @MappingRole.a: { b: true, c: true }",
        )]
    });
    rejected_for(&r, "File kinds");
    let srvd = "@EndUserText.a.b: 'x'\n@EndUserText.a.c: 'y'\n\
                define service Z {\n  expose I_X;\n}\n";
    let r = run(Language::Srvd, srvd, |step| {
        vec![edit_for(
            step,
            "@EndUserText.a.b: 'x'\n@EndUserText.a.c: 'y'",
            "@EndUserText.a: { b: 'x', c: 'y' }",
        )]
    });
    rejected_for(&r, "File kinds");
    let bdef = "managed implementation in class zbp unique;\n@A.b.c: 1\n@A.b.d: 2\n\
                define behavior for Z\n{\n}\n";
    let r = run(Language::Bdef, bdef, |step| {
        vec![edit_for(step, TWO, NESTED)]
    });
    rejected_for(&r, "File kinds");
}

// ---- runs ----------------------------------------------------------------------------------

#[test]
fn no_merge_across_a_comment() {
    for sep in [" // x\n", "\n-- x\n", "\n/* x */ "] {
        let src = format!("@A.b.c: 1{sep}@A.b.d: 2\n{VIEW}");
        let both = format!("@A.b.c: 1{sep}@A.b.d: 2");
        let both: &'static str = Box::leak(both.into_boxed_str());
        rejected(&ddls(&src, both, NESTED));
        // Each side is a run of one, written canonically already.
        rejected_for(&ddls(&src, "@A.b.c: 1", "@A.b: { c: 1 }"), "Pattern 3");
    }
}

#[test]
fn no_merge_across_at_and_at_lt() {
    let src = "define view Z as select from t {\n  key k @<A.b.c: 1 @A.b.d: 2 f\n}\n";
    rejected(&ddls(src, "@<A.b.c: 1 @A.b.d: 2", "@<A.b: { c: 1, d: 2 }"));
    rejected(&ddls(src, "@<A.b.c: 1 @A.b.d: 2", "@A.b: { c: 1, d: 2 }"));
    rejected_for(&ddls(src, "@<A.b.c: 1", "@<A.b: { c: 1 }"), "Pattern 3");
}

#[test]
fn no_merge_across_two_scopes() {
    let src = "@A.b.c: 1\ndefine view entity Z as select from t {\n  @A.b.d: 2\n  key k\n}\n";
    let r = run(Language::Ddls, src, |step| {
        let mut e = edit_for(step, "@A.b.c: 1", "@A.b: { c: 1 }");
        e.range.end = tokens_of(step, "@A.b.d: 2").end;
        vec![e]
    });
    rejected(&r);
    rejected_for(&ddls(src, "@A.b.d: 2", "@A.b: { d: 2 }"), "Pattern 3");
}

#[test]
fn a_changed_letter_case_is_refused() {
    let src = format!("{TWO}\n{VIEW}");
    rejected(&ddls(&src, TWO, "@A.B: { c: 1, d: 2 }"));
    rejected(&ddls(&src, TWO, "@a.b: { c: 1, d: 2 }"));
    // Identifiers that differ in letter case are not grouped.
    let src = format!("@A.b.c: 1\n@A.B.d: 2\n{VIEW}");
    let run = "@A.b.c: 1\n@A.B.d: 2";
    rejected_for(&ddls(&src, run, "@A: { b.c: 1, B.d: 2 }"), "Pattern 3");
    rejected(&ddls(&src, run, NESTED));
}

#[test]
fn a_reordered_group_is_refused() {
    let src = format!("{TWO}\n{VIEW}");
    rejected(&ddls(&src, TWO, "@A.b: { d: 2, c: 1 }"));
}

#[test]
fn near_misses_that_are_not_rewritten() {
    // Two identifiers only.
    let src = format!("@A.b: 1\n@A.c: 2\n{VIEW}");
    rejected_for(
        &ddls(&src, "@A.b: 1\n@A.c: 2", "@A: { b: 1, c: 2 }"),
        "Pattern 3",
    );
    // The group interrupted by a leaf of two identifiers.
    let src = format!("@A.b.c: 1\n@A.x: 2\n@A.b.d: 3\n{VIEW}");
    let run = "@A.b.c: 1\n@A.x: 2\n@A.b.d: 3";
    rejected_for(
        &ddls(&src, run, "@A.b: { c: 1 } @A.x: 2 @A.b: { d: 3 }"),
        "Pattern 3",
    );
    // Written canonically already, in another layout.
    let src = format!("{NESTED}\n{VIEW}");
    rejected_for(&ddls(&src, NESTED, "@A.b:{c:1,d:2}"), "Pattern 3");
    rejected_for(&ddls(&src, NESTED, TWO), "Pattern 3");
}

// ---- wrong reports -------------------------------------------------------------------------

#[test]
fn nesting_one_level_too_little_or_too_much_is_refused() {
    let src = format!("@A.b.c.x: 1\n@A.b.c.y: 2\n{VIEW}");
    let run = "@A.b.c.x: 1\n@A.b.c.y: 2";
    rejected_for(&ddls(&src, run, "@A.b: { c.x: 1, c.y: 2 }"), "After");
    rejected_for(&ddls(&src, run, "@A.b: { c: { x: 1, y: 2 } }"), "After");
    let src = format!("{TWO}\n{VIEW}");
    rejected_for(&ddls(&src, TWO, "@A: { b: { c: 1, d: 2 } }"), "After");
    rejected_for(&ddls(&src, TWO, "@A: { b.c: 1, b.d: 2 }"), "After");
}

#[test]
fn a_wrong_grouping_inside_braces_is_refused() {
    let src = format!("@A.b.c.x: 1\n@A.b.c.y: 2\n@A.b.d: 3\n{VIEW}");
    let run = "@A.b.c.x: 1\n@A.b.c.y: 2\n@A.b.d: 3";
    rejected_for(&ddls(&src, run, "@A.b: { c.x: 1, c.y: 2, d: 3 }"), "After");
    rejected_for(
        &ddls(&src, run, "@A: { b: { c: { x: 1, y: 2 }, d: 3 } }"),
        "After",
    );
    rejected_for(
        &ddls(&src, run, "@A.b: { c: { x: 1 }, c: { y: 2 }, d: 3 }"),
        "After",
    );
    // Another common beginning inside the braces.
    let src = format!("@A.b.c.x.p: 1\n@A.b.c.x.q: 2\n{VIEW}");
    let run = "@A.b.c.x.p: 1\n@A.b.c.x.q: 2";
    rejected_for(&ddls(&src, run, "@A.b.c: { x: { p: 1, q: 2 } }"), "After");
    rejected_for(&ddls(&src, run, "@A.b.c: { x.p: 1, x.q: 2 }"), "After");
}

#[test]
fn a_group_split_in_two_is_refused() {
    let src = format!("@A.b.c: 1\n@A.b.d: 2\n@A.b.e: 3\n{VIEW}");
    let run = "@A.b.c: 1\n@A.b.d: 2\n@A.b.e: 3";
    rejected_for(&ddls(&src, run, "@A.b: { c: 1, d: 2 } @A.b.e: 3"), "After");
    rejected_for(
        &ddls(&src, run, "@A.b: { c: 1 } @A.b: { d: 2, e: 3 }"),
        "After",
    );
}

#[test]
fn a_single_leaf_with_braces_is_refused() {
    let src = format!("@A.b.c: 1\n@A.b.d: 2\n@X.y.z: 3\n{VIEW}");
    let run = "@A.b.c: 1\n@A.b.d: 2\n@X.y.z: 3";
    rejected_for(
        &ddls(&src, run, "@A.b: { c: 1, d: 2 } @X.y: { z: 3 }"),
        "After",
    );
    rejected_for(
        &ddls(&src, run, "@A.b: { c: 1, d: 2 } @X: { y.z: 3 }"),
        "After",
    );
}

#[test]
fn an_edit_of_part_of_the_run_is_refused() {
    let src = format!("@EndUserText.label: 'T'\n{TWO}\n{VIEW}");
    rejected_for(&ddls(&src, TWO, NESTED), "After");
    let src = format!("{TWO}\n@A.b.e: 3\n{VIEW}");
    rejected_for(&ddls(&src, TWO, NESTED), "After");
}

#[test]
fn an_edit_of_more_than_the_run_is_refused() {
    let src = format!("{TWO}\n// split\n@X.y.z: 3\n{VIEW}");
    rejected(&ddls(
        &src,
        "@A.b.c: 1\n@A.b.d: 2\n// split\n@X.y.z: 3",
        "@A.b: { c: 1, d: 2 } @X.y.z: 3",
    ));
    let src = format!("{TWO}\n{VIEW}");
    let r = run(Language::Ddls, &src, |step| {
        let mut e = edit_for(step, TWO, NESTED);
        e.range.end += 1;
        vec![e]
    });
    rejected(&r);
}

#[test]
fn an_anchor_other_than_the_first_token_is_refused() {
    let src = format!("{TWO}\n{VIEW}");
    let r = run(Language::Ddls, &src, |step| {
        let mut e = edit_for(step, TWO, NESTED);
        e.anchor = ix(e.range.start + 1);
        vec![e]
    });
    rejected_for(&r, "anchor");
}

#[test]
fn a_value_with_other_glue_is_refused() {
    let src = format!("@A.b.c: [ 1, 2 ]\n@A.b.d: 2\n{VIEW}");
    let run = "@A.b.c: [ 1, 2 ]\n@A.b.d: 2";
    rejected_for(&ddls(&src, run, "@A.b: { c: [1,2], d: 2 }"), "After");
    // The same with the glue of the input.
    accepted(
        &ddls(&src, run, "@A.b: { c: [ 1, 2 ], d: 2 }"),
        &format!("@A.b: {{ c: [ 1, 2 ], d: 2 }}\n{VIEW}"),
    );
}

#[test]
fn the_documentation_example_of_both_writings() {
    // ABENCDS_ANNOTATIONS_SYNTAX: the structured names become the
    // comma-separated list; the list is canonical already.
    let run = "@DemoAnno.vAnnot5.annot0\n@DemoAnno.vAnnot5.annot1:'abc'\n\
               @DemoAnno.vAnnot5.annot2:123";
    let with = "@DemoAnno.vAnnot5: { annot0, annot1: 'abc', annot2: 123 }";
    accepted(
        &ddls(&format!("{run}\n{VIEW}"), run, with),
        &format!("{with}\n{VIEW}"),
    );
    let run = "@DemoAnno.vAnnot4:{ annot0, annot1:'abc', annot2:123 }";
    let src = format!("{run}\n{VIEW}");
    rejected_for(
        &ddls(
            &src,
            run,
            "@DemoAnno.vAnnot4: { annot0, annot1: 'abc', annot2: 123 }",
        ),
        "Pattern 3",
    );
}

#[test]
fn not_rewritten_the_examples_of_the_readings() {
    // `[ ]` is unreadable, one scope with the run behind it.
    let r = ddls(&format!("@X: [ ] {TWO}\n{VIEW}"), TWO, NESTED);
    unreadable(&r);
    // `1E5` is unreadable and reaches over `E5`: one scope with `@A.b.d`.
    let src = format!("@A.b.c: 1E5 @A.b.d: 2 @A.b.e: 3\n{VIEW}");
    let r = ddls(&src, "@A.b.d: 2 @A.b.e: 3", "@A.b: { d: 2, e: 3 }");
    unreadable(&r);
    // A comment inside an annotation of the other run.
    let src = format!(
        "{TWO}\n// a comment between the runs\n@E.f.g: 'x' @E.f.h: /* inside */ 'y'\n{VIEW}"
    );
    unreadable(&ddls(&src, TWO, NESTED));
    // `a.b.c` twice in lower case.
    let src = format!("@A.b.c: 1 @A.b.d: 2 @a.B.C: 3\n{VIEW}");
    let r = ddls(
        &src,
        "@A.b.c: 1 @A.b.d: 2 @a.B.C: 3",
        "@A.b: { c: 1, d: 2 } @a.B.C: 3",
    );
    rejected_for(&r, "Pattern 2");
}

#[test]
fn an_unreadable_annotation_reaches_over_its_glued_tokens() {
    // Without a colon: `-y` is glued to `@X`, so `@X-y` reaches up to the
    // run, which stays in its scope.
    let r = ddls(&format!("@X-y {TWO}\n{VIEW}"), TWO, NESTED);
    unreadable(&r);
    // A blank ends it: `@X: foo` and the run are one scope, `@X: foo bar`
    // and the run are not.
    let r = ddls(&format!("@X: foo {TWO}\n{VIEW}"), TWO, NESTED);
    unreadable(&r);
    let r = ddls(&format!("@X: foo bar {TWO}\n{VIEW}"), TWO, NESTED);
    accepted(&r, &format!("@X: foo bar {NESTED}\n{VIEW}"));
}

#[test]
fn a_run_that_differs_from_its_writing_in_glue_only_is_left() {
    // Condition 3 compares kind and text: `@A.b:{c:1,d:2}` is canonical.
    let src = format!("@A.b:{{c:1,d:2}}\n{VIEW}");
    rejected_for(&ddls(&src, "@A.b:{c:1,d:2}", NESTED), "Pattern 3");
}

/// The canonical edit of `TWO` with the `glued` flag of item `k` flipped.
fn flipped(k: usize) -> Rewritten {
    run(Language::Ddls, &format!("{TWO}\n{VIEW}"), move |step| {
        let mut e = edit_for(step, TWO, NESTED);
        match &mut e.with[k] {
            Item::Kept { glued, .. } | Item::New { glued, .. } => *glued = !*glued,
            _ => unreachable!(),
        }
        vec![e]
    })
}

#[test]
fn the_glue_of_the_output_is_exactly_the_stated_one() {
    // `@A.b: { c: 1, d: 2 }`: @ A . b : { c : 1 , d : 2 }, items 0 to 13,
    // with the stated flags (the first as the run's first token).
    let src = format!("{TWO}\n{VIEW}");
    accepted(&ddls(&src, TWO, NESTED), &format!("{NESTED}\n{VIEW}"));
    // The opposite flag: the identifier after the introducer (1), the `:`
    // after a name (4, 7), `{` (5), the first identifier of an item (6,
    // 10), the first value token (8), `,` (9), `}` (13).
    for k in [1, 4, 5, 6, 7, 8, 9, 10, 13] {
        rejected_for(&flipped(k), "After");
    }
    // A `.` of the path or the identifier behind it apart, or the first
    // item's flag other than the run's: the generic checks refuse it first.
    for k in [0, 2, 3] {
        rejected(&flipped(k));
    }
}

#[test]
fn the_first_introducer_has_the_flag_of_the_run_and_later_ones_none() {
    // A run glued to the comma in front of it.
    let src = "define view entity Z as select from t {\n  key k,@A.b.c: 1 @A.b.d: 2\n  f\n}\n";
    let r = ddls(src, "@A.b.c: 1 @A.b.d: 2", NESTED);
    accepted(
        &r,
        "define view entity Z as select from t {\n  key k,@A.b: { c: 1, d: 2 }\n  f\n}\n",
    );
    // A later introducer glued to the value in front of it.
    let src = format!("@EndUserText.label: 'T'\n{TWO}\n{VIEW}");
    let part = "@EndUserText.label: 'T'\n@A.b.c: 1\n@A.b.d: 2";
    let with = "@EndUserText.label: 'T' @A.b: { c: 1, d: 2 }";
    accepted(&ddls(&src, part, with), &format!("{with}\n{VIEW}"));
    let r = ddls(&src, part, "@EndUserText.label: 'T'@A.b: { c: 1, d: 2 }");
    rejected_for(&r, "After");
}

#[test]
fn inner_items_and_values_take_the_stated_glue() {
    let src = format!("@A.b.c.x: 1\n@A.b.c.y: [ 1,2 ]\n@A.b.d: -1\n{VIEW}");
    let part = "@A.b.c.x: 1\n@A.b.c.y: [ 1,2 ]\n@A.b.d: -1";
    let with = "@A.b: { c: { x: 1, y: [ 1,2 ] }, d: -1 }";
    accepted(&ddls(&src, part, with), &format!("{with}\n{VIEW}"));
    for wrong in [
        "@A.b: {c: { x: 1, y: [ 1,2 ] }, d: -1 }",
        "@A.b: { c:{ x: 1, y: [ 1,2 ] }, d: -1 }",
        "@A.b: { c : { x: 1, y: [ 1,2 ] }, d: -1 }",
        "@A.b: { c: {x: 1, y: [ 1,2 ] }, d: -1 }",
        "@A.b: { c: { x: 1, y: [ 1,2 ]}, d: -1 }",
        "@A.b: { c: { x: 1 , y: [ 1,2 ] }, d: -1 }",
        "@A.b: { c: { x: 1, y:[ 1,2 ] }, d: -1 }",
        "@A.b: { c: { x: 1, y: [ 1, 2 ] }, d: -1 }",
        "@A.b: { c: { x: 1, y: [ 1,2 ] },d: -1 }",
        "@A.b: { c: { x: 1, y: [ 1,2 ] }, d:-1 }",
    ] {
        let wrong: &'static str = Box::leak(wrong.to_string().into_boxed_str());
        rejected_for(&ddls(&src, part, wrong), "After");
    }
}
