//! The F.3 checks of ABAP-FIX-001 to 003 against docs/REWRITES.md, through
//! the real pipeline. A test-only rule reports hand-chosen edits on
//! hand-written ABAP under the rule's ID, so the registered check judges
//! them: it must accept every rewrite of the specification and reject every
//! excluded form, wrong report and wrong result (W005, statement unchanged).

use origami_abap::kinds::{COLON, WORD};
use origami_fix::{Edit, Item, Rewritten, Rule, Step, rewrite};
use origami_syntax::{Code, TokenIndex};
use std::cell::RefCell;
use std::ops::Range;

// ---- the test-only rule -------------------------------------------------------

type Plan = Box<dyn Fn(&Step) -> Vec<Edit>>;

thread_local! {
    /// The edits the test-only rule reports, set per test, with the source
    /// they are planned for.
    static PLAN: RefCell<Option<(String, Plan)>> = RefCell::new(None);
}

fn planned(step: &Step) -> Vec<Edit> {
    // The plan is made for the input; in a later pass over the rewritten
    // text (F.7) the test-only rule has nothing more to report.
    PLAN.with(|p| match p.borrow().as_ref().expect("a plan") {
        (src, plan) if *src == step.text => plan(step),
        _ => Vec::new(),
    })
}

/// Runs the pipeline with a rule `id` that reports `plan`, judged by the
/// check registered for `id`.
fn run(id: &'static str, src: &str, plan: impl Fn(&Step) -> Vec<Edit> + 'static) -> Rewritten {
    PLAN.with(|p| *p.borrow_mut() = Some((src.to_string(), Box::new(plan))));
    let check = origami_fix::checks::CHECKS
        .iter()
        .find(|c| c.0 == id)
        .map(|c| c.1);
    assert!(check.is_some(), "no check registered for {id}");
    rewrite(
        src,
        &[Rule {
            id,
            edits: planned,
            check,
            min_release: None,
        }],
        None,
    )
}

fn accepted(r: &Rewritten, expected: &str) {
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text.as_deref(), Some(expected));
}

/// W005 for the statement by `invariant`, and nothing rewritten.
fn rejected_by(r: &Rewritten, id: &str, invariant: &str) {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    assert!(
        d.message.contains(id) && d.message.contains(invariant) && d.message.contains("statement"),
        "{}",
        d.message
    );
}

fn rejected(r: &Rewritten, id: &str) {
    rejected_by(r, id, "F.3");
}

/// The `nth` token (from 0) whose text is `text`, letter case included.
fn find(step: &Step, text: &str, nth: usize) -> usize {
    (0..step.tokens().len())
        .filter(|&i| step.token_text(TokenIndex(i as u32)) == text)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}. `{text}`"))
}

fn ix(i: usize) -> TokenIndex {
    TokenIndex(i as u32)
}

fn edit(rule: &'static str, anchor: usize, range: Range<usize>, with: Vec<Item>) -> Edit {
    Edit {
        rule,
        anchor: ix(anchor),
        range,
        with,
    }
}

/// Token `i` kept, with `glued` set.
fn kept(i: usize, glued: bool) -> Item {
    Item::Kept {
        token: ix(i),
        glued,
    }
}

fn new(text: &str, glued: bool) -> Item {
    Item::New {
        text: text.into(),
        glued,
    }
}

/// Token `i` replaced by `to`, with its `glued` flag.
fn replaced(rule: &'static str, step: &Step, i: usize, to: &str) -> Edit {
    edit(rule, i, i..i + 1, vec![new(to, step.tokens()[i].glued)])
}

/// The `NOT` at `n` written anew behind the token `is`: `NOT X IS` becomes
/// `X IS NOT`.
fn not_behind(step: &Step, n: usize, is: usize) -> Edit {
    let mut with: Vec<Item> = (n + 1..=is).map(|j| Item::keep(step, j)).collect();
    with.push(new(step.token_text(ix(n)), false));
    edit(R2, n, n..is + 1, with)
}

/// The colon at `c` removed, the token after it unglued.
fn colon_removed(c: usize) -> Edit {
    edit(R3, c, c..c + 2, vec![kept(c + 1, false)])
}

// ---- ABAP-FIX-001 -------------------------------------------------------------

const R1: &str = "ABAP-FIX-001";

fn symbol(word: &str) -> Option<&'static str> {
    Some(match word.to_ascii_uppercase().as_str() {
        "EQ" => "=",
        "NE" | "><" => "<>",
        "LT" => "<",
        "GT" => ">",
        "LE" | "=<" => "<=",
        "GE" | "=>" => ">=",
        _ => return None,
    })
}

fn replace(step: &Step, i: usize) -> Edit {
    let to = symbol(step.token_text(ix(i))).expect("an operator word");
    replaced(R1, step, i, to)
}

/// Every unglued operator word.
fn operators(step: &Step) -> Vec<Edit> {
    (0..step.tokens().len())
        .filter(|&i| {
            let t = &step.tokens()[i];
            t.kind == WORD && !t.glued && symbol(step.token_text(ix(i))).is_some()
        })
        .map(|i| replace(step, i))
        .collect()
}

/// The `nth` word `text`, replaced from the table.
fn replace_at(text: &'static str, nth: usize) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| vec![replace(step, find(step, text, nth))]
}

#[test]
fn fix_001_examples_pass() {
    let cases = [
        (
            "IF a EQ b OR c ne d.\nENDIF.\n",
            "IF a = b OR c <> d.\nENDIF.\n",
        ),
        (
            "LOOP AT lt_items INTO ls_item WHERE amount GE lv_min.\nENDLOOP.\n",
            "LOOP AT lt_items INTO ls_item WHERE amount >= lv_min.\nENDLOOP.\n",
        ),
        (
            "SELECT * FROM t AS a INNER JOIN u AS b ON a~k EQ b~k\n  WHERE a~f NE @lv_f INTO TABLE @DATA(lt_rows).\n",
            "SELECT * FROM t AS a INNER JOIN u AS b ON a~k = b~k\n  WHERE a~f <> @lv_f INTO TABLE @DATA(lt_rows).\n",
        ),
        (
            "CHECK: sy-subrc EQ 0, lv_count LT 10.\n",
            "CHECK: sy-subrc = 0, lv_count < 10.\n",
        ),
        (
            "rv_ok = xsdbool( lines( lt_items ) GT 0 ).\n",
            "rv_ok = xsdbool( lines( lt_items ) > 0 ).\n",
        ),
        (
            "lv_x = COND #( WHEN lo->eq EQ 1 THEN 2 ).\n",
            "lv_x = COND #( WHEN lo->eq = 1 THEN 2 ).\n",
        ),
        (
            "IF a >< b AND b => c OR c =< d.\nENDIF.\n",
            "IF a <> b AND b >= c OR c <= d.\nENDIF.\n",
        ),
        // Comments and pragmas around the operator stay.
        (
            "IF a EQ \" note\n  b.\nENDIF.\n",
            "IF a = \" note\n  b.\nENDIF.\n",
        ),
        (
            "IF a EQ ##PRAGMA b.\nENDIF.\n",
            "IF a = ##PRAGMA b.\nENDIF.\n",
        ),
        // The other openers of the table "Logical regions".
        ("WHILE a LE b.\nENDWHILE.\n", "WHILE a <= b.\nENDWHILE.\n"),
        (
            "ASSERT ID zgrp CONDITION a EQ b.\n",
            "ASSERT ID zgrp CONDITION a = b.\n",
        ),
        (
            "WAIT UNTIL a EQ b UP TO 5 SECONDS.\n",
            "WAIT UNTIL a = b UP TO 5 SECONDS.\n",
        ),
        (
            "SELECT a FROM t GROUP BY a HAVING a GT 1 INTO TABLE @lt_a.\n",
            "SELECT a FROM t GROUP BY a HAVING a > 1 INTO TABLE @lt_a.\n",
        ),
        (
            "lt_a = VALUE #( FOR x IN t WHERE ( a EQ 1 ) ( x ) ).\n",
            "lt_a = VALUE #( FOR x IN t WHERE ( a = 1 ) ( x ) ).\n",
        ),
        (
            "lv = boolc( a NE |{ b }| ).\n",
            "lv = boolc( a <> |{ b }| ).\n",
        ),
        (
            "SELECT * FROM t WHERE a IN ( SELECT b FROM u WHERE c EQ 1 ) INTO TABLE @lt_a.\n",
            "SELECT * FROM t WHERE a IN ( SELECT b FROM u WHERE c = 1 ) INTO TABLE @lt_a.\n",
        ),
    ];
    for (src, expected) in cases {
        accepted(&run(R1, src, operators), expected);
    }
}

#[test]
fn fix_001_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten".
        ("IF eq EQ 1.\nENDIF.\n", "EQ", 0),
        ("DATA ne TYPE i.\n", "ne", 0),
        (
            "SELECT-OPTIONS s_date FOR sy-datum DEFAULT sy-datum OPTION eq SIGN i.\n",
            "eq",
            0,
        ),
        (
            "SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.\n",
            "EQ",
            0,
        ),
        (
            "READ TABLE lt_items INTO ls_item WITH KEY id EQ 1.\n",
            "EQ",
            0,
        ),
        ("lo_obj->check( a EQ b ).\n", "EQ", 0),
        (
            "SELECT * FROM t INTO TABLE @lt_rows UP TO lt ROWS.\n",
            "lt",
            0,
        ),
        // The excluded forms.
        ("IF a EQ ne.\nENDIF.\n", "EQ", 0),
        ("IF group EQ 1.\nENDIF.\n", "EQ", 0),
        ("IF a EQ case.\nENDIF.\n", "EQ", 0),
        ("IF lt LT gt.\nENDIF.\n", "LT", 0),
        ("IF a EQ'x'.\nENDIF.\n", "EQ", 0),
        ("IF 'x'EQ a.\nENDIF.\n", "EQ", 0),
        ("IF a EQ - 1.\nENDIF.\n", "EQ", 0),
        ("zmacro a EQ b.\n", "EQ", 0),
        ("CASE x.\n  WHEN a EQ b.\nENDCASE.\n", "EQ", 0),
        // Inside a nested bracket of the region: a method call argument.
        ("IF m( a EQ b ) = c.\nENDIF.\n", "EQ", 0),
        // `cl=>xsdbool( … )` is a method call, not the built-in function.
        ("rv = cl=>xsdbool( a EQ b ).\n", "EQ", 0),
        // `ASSERT ID … FIELDS`: the region starts after `CONDITION` only.
        ("ASSERT ID zgrp FIELDS a EQ b CONDITION c EQ d.\n", "EQ", 0),
        ("ASSERT ID zgrp SUBKEY a FIELDS b EQ c.\n", "EQ", 0),
        // A region ends at an ender: `UP TO n ROWS` after a `WHERE`.
        (
            "SELECT * FROM t WHERE a EQ 1 INTO TABLE @lt UP TO lt ROWS.\n",
            "lt",
            1,
        ),
        // Not an operator word.
        ("IF a = b.\nENDIF.\n", "=", 0),
    ];
    for (src, text, nth) in cases {
        let r = run(R1, src, move |step| {
            let i = find(step, text, nth);
            let to = symbol(text).unwrap_or("<>");
            vec![replaced(R1, step, i, to)]
        });
        rejected(&r, R1);
    }
}

#[test]
fn fix_001_assert_id_rewrites_after_condition_only() {
    let src = "ASSERT ID zgrp FIELDS a EQ b CONDITION c EQ d.\n";
    accepted(
        &run(R1, src, replace_at("EQ", 1)),
        "ASSERT ID zgrp FIELDS a EQ b CONDITION c = d.\n",
    );
}

#[test]
fn fix_001_rejects_wrong_reports_and_results() {
    let src = "IF a EQ b.\nENDIF.\n";
    let eq = |step: &Step| find(step, "EQ", 0);
    // Wrong replacement text.
    rejected(
        &run(R1, src, move |s| vec![replaced(R1, s, eq(s), "<>")]),
        R1,
    );
    rejected(
        &run(R1, "IF a NE b.\nENDIF.\n", |s| {
            vec![replaced(R1, s, find(s, "NE", 0), "=")]
        }),
        R1,
    );
    // A range of too many tokens, the second kept.
    rejected(
        &run(R1, src, move |s| {
            let i = eq(s);
            vec![edit(
                R1,
                i,
                i..i + 2,
                vec![new("=", false), Item::keep(s, i + 1)],
            )]
        }),
        R1,
    );
    // The wrong kind of change: the operator removed.
    rejected(
        &run(R1, src, move |s| {
            let i = eq(s);
            vec![edit(R1, i, i..i + 2, vec![kept(i + 1, false)])]
        }),
        R1,
    );
    // The wrong glue: `=` glued to the token before.
    rejected_by(
        &run(R1, "IF a EQ b.\nENDIF.\n", move |s| {
            let i = eq(s);
            vec![edit(R1, i, i..i + 1, vec![new("=", true)])]
        }),
        R1,
        "F.2",
    );
}

// ---- ABAP-FIX-002 -------------------------------------------------------------

const R2: &str = "ABAP-FIX-002";

/// Moves the `nth` `NOT` (any case) behind the next `IS`: the tokens from
/// `NOT` to `IS` become the operand, `IS` and a new `NOT`.
fn not_is(nth: usize) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let text = |i: usize| step.token_text(ix(i)).to_ascii_uppercase();
        let n = (0..step.tokens().len())
            .filter(|&i| text(i) == "NOT")
            .nth(nth)
            .expect("a NOT");
        let is = (n + 1..step.tokens().len())
            .find(|&i| text(i) == "IS")
            .expect("an IS");
        vec![not_behind(step, n, is)]
    }
}

#[test]
fn fix_002_examples_pass() {
    let cases = [
        (
            "IF NOT lo_object IS BOUND.\nENDIF.\n",
            "IF lo_object IS NOT BOUND.\nENDIF.\n",
        ),
        (
            "IF lv_a = 1 AND NOT lt_items[ 1 ]-id IS INITIAL OR lv_b = 2.\nENDIF.\n",
            "IF lv_a = 1 AND lt_items[ 1 ]-id IS NOT INITIAL OR lv_b = 2.\nENDIF.\n",
        ),
        (
            "ASSERT NOT <ls_data> IS ASSIGNED.\n",
            "ASSERT <ls_data> IS NOT ASSIGNED.\n",
        ),
        (
            "LOOP AT lt_results ASSIGNING <ls_result> WHERE NOT obj_type IS INITIAL.\nENDLOOP.\n",
            "LOOP AT lt_results ASSIGNING <ls_result> WHERE obj_type IS NOT INITIAL.\nENDLOOP.\n",
        ),
        (
            "rv_bool = boolc( NOT lo_x IS INSTANCE OF cl_any ).\n",
            "rv_bool = boolc( lo_x IS NOT INSTANCE OF cl_any ).\n",
        ),
        (
            "SELECT * FROM t WHERE NOT f IS NULL INTO TABLE @lt_rows.\n",
            "SELECT * FROM t WHERE f IS NOT NULL INTO TABLE @lt_rows.\n",
        ),
        (
            "IF NOT \" still needed?\n           a IS INITIAL.\nENDIF.\n",
            "IF \" still needed?\n           a IS NOT INITIAL.\nENDIF.\n",
        ),
        // `not` keeps its letter case.
        (
            "IF not a is initial.\nENDIF.\n",
            "IF a is not initial.\nENDIF.\n",
        ),
        // After `(`, `OR`, `EQUIV`; operands with calls, offsets and
        // arithmetic.
        (
            "IF ( NOT a IS SUPPLIED ).\nENDIF.\n",
            "IF ( a IS NOT SUPPLIED ).\nENDIF.\n",
        ),
        (
            "IF a = b OR NOT lo->get( x )->y IS BOUND.\nENDIF.\n",
            "IF a = b OR lo->get( x )->y IS NOT BOUND.\nENDIF.\n",
        ),
        (
            "IF a = b EQUIV NOT lv+30(*) IS INITIAL.\nENDIF.\n",
            "IF a = b EQUIV lv+30(*) IS NOT INITIAL.\nENDIF.\n",
        ),
        (
            "IF NOT a + b IS INITIAL.\nENDIF.\n",
            "IF a + b IS NOT INITIAL.\nENDIF.\n",
        ),
        (
            "lv = COND #( WHEN NOT a IS REQUESTED THEN 1 ).\n",
            "lv = COND #( WHEN a IS NOT REQUESTED THEN 1 ).\n",
        ),
        // After a colon that is the first token of the region.
        ("CHECK: NOT a IS INITIAL.\n", "CHECK: a IS NOT INITIAL.\n"),
        (
            "ASSERT: NOT <fs> IS ASSIGNED.\n",
            "ASSERT: <fs> IS NOT ASSIGNED.\n",
        ),
        (
            "IF: NOT a IS BOUND.\nENDIF.\n",
            "IF: a IS NOT BOUND.\nENDIF.\n",
        ),
    ];
    for (src, expected) in cases {
        accepted(&run(R2, src, not_is(0)), expected);
    }
    // Only the inner `NOT` of `NOT NOT`.
    accepted(
        &run(R2, "IF NOT NOT a IS INITIAL.\nENDIF.\n", not_is(1)),
        "IF NOT a IS NOT INITIAL.\nENDIF.\n",
    );
}

#[test]
fn fix_002_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms, each
        // with a rule that takes the next `IS` (or the word after `a`) for
        // the predicate's `IS`.
        "IF NOT ( a IS INITIAL ).\nENDIF.\n",
        "IF NOT a IS NOT INITIAL.\nENDIF.\n",
        "IF NOT a = b AND c IS INITIAL.\nENDIF.\n",
        "IF NOT and IS INITIAL.\nENDIF.\n",
        "IF NOT a ##NEEDED IS INITIAL.\nENDIF.\n",
        "lo->m( NOT a IS INITIAL ).\n",
        "IF NOT NOT a IS INITIAL.\nENDIF.\n",
        // NOT after an operand, after IS.
        "IF a NOT b IS INITIAL.\nENDIF.\n",
        // A glued operand, a glued `IS` (a glued `NOT`: see the unit tests).
        "IF NOT'a' IS INITIAL.\nENDIF.\n",
        "IF NOT 'a'IS INITIAL.\nENDIF.\n",
        // No predicate of the rule after `IS`.
        "IF NOT a IS INITIAL2.\nENDIF.\n",
        "IF NOT a IS INSTANCE cl.\nENDIF.\n",
        // The `IS` lies beyond the region (`THEN` ends it) or the bracket.
        "lv = COND #( WHEN NOT a THEN b IS INITIAL ).\n",
        "IF ( NOT a ) IS INITIAL AND ( b IS INITIAL ).\nENDIF.\n",
        // No region: an assignment without an opener, a statement out of
        // scope.
        "DATA(x) = NOT a IS INITIAL.\n",
        "CASE x.\n  WHEN NOT a IS INITIAL.\nENDCASE.\n",
        // After a comma of a chain, or after a colon that is not the
        // region's first token.
        "CHECK: a IS INITIAL, NOT b IS INITIAL.\n",
        "CHECK a AND: NOT b IS INITIAL.\n",
    ];
    for src in cases {
        rejected(&run(R2, src, not_is(0)), R2);
    }
    // No `IS` at all: the rule takes the comparison for the predicate.
    let as_is = |text: &'static str| {
        move |step: &Step| {
            let n = find(step, "NOT", 0);
            let is = find(step, text, 0);
            vec![not_behind(step, n, is)]
        }
    };
    for (src, text) in [
        ("IF NOT a IN lt_range.\nENDIF.\n", "IN"),
        ("IF NOT a = b.\nENDIF.\n", "="),
        ("IF NOT a EQ b.\nENDIF.\n", "EQ"),
        ("IF NOT a BETWEEN b AND c.\nENDIF.\n", "BETWEEN"),
        ("IF a NOT IN lt_range.\nENDIF.\n", "IN"),
    ] {
        rejected(&run(R2, src, as_is(text)), R2);
    }
}

#[test]
fn fix_002_rejects_wrong_reports_and_results() {
    let src = "IF NOT a IS INITIAL.\nENDIF.\n";
    let at = |s: &Step| {
        let n = find(s, "NOT", 0);
        (n, n + 2, n + 3)
    };
    let cases: [Plan; 5] = [
        // `NOT` put somewhere else.
        Box::new(move |s| {
            let (n, _, p) = at(s);
            vec![not_behind(s, n, p)]
        }),
        Box::new(move |s| {
            let (n, _, _) = at(s);
            vec![not_behind(s, n, n + 1)]
        }),
        // `NOT` kept, so that its comments would go with it, instead of
        // written anew; the output text is the same.
        Box::new(move |s| {
            let (n, is, _) = at(s);
            let with = vec![Item::keep(s, n + 1), Item::keep(s, is), kept(n, false)];
            vec![edit(R2, n, n..is + 1, with)]
        }),
        // A range of too many tokens: P in it as well.
        Box::new(move |s| {
            let (n, is, p) = at(s);
            let mut e = not_behind(s, n, is);
            e.range.end = p + 1;
            e.with.push(Item::keep(s, p));
            vec![e]
        }),
        // The wrong kind of change.
        Box::new(move |s| {
            let (n, _, _) = at(s);
            vec![edit(R2, n, n..n + 1, vec![new("NOT", false)])]
        }),
    ];
    for plan in cases {
        rejected(&run(R2, src, plan), R2);
    }
}

// ---- ABAP-FIX-003 -------------------------------------------------------------

const R3: &str = "ABAP-FIX-003";

/// Removes the first colon and unglues the token after it.
fn colon(step: &Step) -> Vec<Edit> {
    let c = (0..step.tokens().len())
        .find(|&i| step.tokens()[i].kind == COLON)
        .expect("a colon");
    vec![colon_removed(c)]
}

#[test]
fn fix_003_examples_pass() {
    let cases = [
        ("DATA: lv_count TYPE i.\n", "DATA lv_count TYPE i.\n"),
        (
            "CLASS-METHODS: get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
            "CLASS-METHODS get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
        ),
        ("TYPES: BEGIN OF ty_s.\n", "TYPES BEGIN OF ty_s.\n"),
        ("WRITE:/10 lv_text.\n", "WRITE /10 lv_text.\n"),
        ("lv_result := 1.\n", "lv_result = 1.\n"),
        (
            "CONSTANTS: lc_max TYPE i VALUE 10 ##NO_TEXT.\n",
            "CONSTANTS lc_max TYPE i VALUE 10 ##NO_TEXT.\n",
        ),
        (
            "DATA: \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
            "DATA \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
        ),
        // A colon away from the keyword, glued on both sides, before a
        // glued literal or template.
        (
            "CALL METHOD o->m: EXPORTING x = 1.\n",
            "CALL METHOD o->m EXPORTING x = 1.\n",
        ),
        ("x = : 1.\n", "x = 1.\n"),
        ("DATA:j TYPE i.\n", "DATA j TYPE i.\n"),
        ("WRITE:'a'.\n", "WRITE 'a'.\n"),
        ("WRITE:|{ a }|.\n", "WRITE |{ a }|.\n"),
    ];
    for (src, expected) in cases {
        accepted(&run(R3, src, colon), expected);
    }
}

#[test]
fn fix_003_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        "DATA: lv_a TYPE i, lv_b TYPE i.\n",
        "DATA: lv_a TYPE i, .\n",
        "DATA ##NEEDED: lv_a TYPE i.\n",
        "lo_obj->meth:( 1 ).\n",
        "SELECT: a, b FROM t INTO TABLE @lt.\n",
        // Commas inside brackets count too.
        "SELECT: a FROM t WHERE b IN ( 1, 2 ) INTO TABLE @lt.\n",
        // Another colon in the statement.
        "WRITE: lv_a: lv_b.\n",
        // The colon as the statement's first token.
        ": lv TYPE i.\n",
        // Glued to something other than a word, a literal or a template.
        "WRITE:@lv.\n",
    ];
    for src in cases {
        rejected(&run(R3, src, colon), R3);
    }
    // A pragma after the colon is in the edit's range. The edit keeps it
    // next to the token after it, which the generic check allows (F.4), so
    // condition 3 rejects it.
    rejected(&run(R3, "DATA: ##NEEDED lv_a TYPE i.\n", colon), R3);
}

#[test]
fn fix_003_rejects_wrong_reports_and_results() {
    let src = "DATA: lv TYPE i.\n";
    let c = |s: &Step| find(s, ":", 0);
    let cases: [Plan; 3] = [
        // A range of the colon alone: the token after the colon was not
        // glued, so the output is right, but not the edit.
        Box::new(move |s| vec![edit(R3, c(s), c(s)..c(s) + 1, Vec::new())]),
        // A range of too many tokens.
        Box::new(move |s| {
            let c = c(s);
            vec![edit(
                R3,
                c,
                c..c + 3,
                vec![kept(c + 1, false), Item::keep(s, c + 2)],
            )]
        }),
        // Moves the colon instead of removing it.
        Box::new(move |s| {
            let c = c(s);
            vec![edit(
                R3,
                c,
                c..c + 2,
                vec![kept(c + 1, false), kept(c, false)],
            )]
        }),
    ];
    for plan in cases {
        rejected(&run(R3, src, plan), R3);
    }
}

// ---- ABAP-FIX-003, condition 6: the structure level ---------------------------

/// Removes the colons at `nths` (counted from 0), each with the token after
/// it in the range.
fn colons(nths: &[usize]) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    let nths = nths.to_vec();
    move |step| {
        let all: Vec<usize> = (0..step.tokens().len())
            .filter(|&i| step.tokens()[i].kind == COLON)
            .collect();
        nths.iter().map(|&n| colon_removed(all[n])).collect()
    }
}

fn rejected_by_6(r: &Rewritten) {
    rejected_by(r, R3, "F.3 (Pattern 6");
}

#[test]
fn fix_003_structure_examples_pass() {
    let cases: [(&str, &[usize], &str); 7] = [
        // The specification's examples.
        (
            "TYPES: BEGIN OF ty_s.\nTYPES: comp TYPE i.\nTYPES: END OF ty_s.\nTYPES: ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
            &[0, 3],
            "TYPES BEGIN OF ty_s.\nTYPES: comp TYPE i.\nTYPES: END OF ty_s.\nTYPES ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
        ),
        (
            "DATA: BEGIN OF status_ztab.  \"state vector\n  INCLUDE STRUCTURE vimstatus.\nDATA: END OF status_ztab.\n",
            &[0],
            "DATA BEGIN OF status_ztab.  \"state vector\n  INCLUDE STRUCTURE vimstatus.\nDATA: END OF status_ztab.\n",
        ),
        // Before and after a complete structure, a chained one included.
        (
            "DATA: a TYPE i.\nTYPES BEGIN OF t.\nTYPES c TYPE i.\nTYPES END OF t.\nDATA: BEGIN OF s, x TYPE i, END OF s.\nDATA: b TYPE t.\n",
            &[0, 2],
            "DATA a TYPE i.\nTYPES BEGIN OF t.\nTYPES c TYPE i.\nTYPES END OF t.\nDATA: BEGIN OF s, x TYPE i, END OF s.\nDATA b TYPE t.\n",
        ),
        // A pragma in front of `TYPES`: no exception for `INCLUDE`.
        (
            "##NEEDED TYPES: BEGIN OF t.\n  INCLUDE TYPE x.\nTYPES END OF t.\n",
            &[0],
            "##NEEDED TYPES BEGIN OF t.\n  INCLUDE TYPE x.\nTYPES END OF t.\n",
        ),
        // An `END OF` without a `BEGIN OF`, balanced by a later declaration:
        // a running sum, not a pairing.
        (
            "TYPES END OF t.\nTYPES BEGIN OF u.\nDATA: a TYPE i.\n",
            &[0],
            "TYPES END OF t.\nTYPES BEGIN OF u.\nDATA a TYPE i.\n",
        ),
        // The statement's own balance does not count: `TYPES: END OF` at
        // level 0, after a statement that is no `INCLUDE`.
        (
            "DATA a TYPE i.\nTYPES: END OF t.\n",
            &[0],
            "DATA a TYPE i.\nTYPES END OF t.\n",
        ),
        // `TYPES: BEGIN OF` in front of a statement that is no `INCLUDE`.
        (
            "TYPES: BEGIN OF t.\nTYPES c TYPE i.\nTYPES END OF t.\n",
            &[0],
            "TYPES BEGIN OF t.\nTYPES c TYPE i.\nTYPES END OF t.\n",
        ),
    ];
    for (src, nths, expected) in cases {
        accepted(&run(R3, src, colons(nths)), expected);
    }
}

#[test]
fn fix_003_statements_that_do_not_change_the_level() {
    let cases = [
        // Not declarations, whatever their words.
        "SELECTION-SCREEN BEGIN OF BLOCK b1.\nDATA: a TYPE i.\n",
        "LOOP AT t INTO s.\n  AT END OF f.\n    DATA: a TYPE i.\n  ENDAT.\nENDLOOP.\n",
        "begin = of.\nDATA: a TYPE i.\n",
        // `BEGIN OF` inside brackets.
        "DATA x TYPE c LENGTH ( begin of ).\nDATA: a TYPE i.\n",
        "DATA x TYPE string VALUE |{ begin OF }|.\nDATA: a TYPE i.\n",
        // A macro body: its verbatim token is not read.
        "DEFINE m.\n  DATA: BEGIN OF &1.\nEND-OF-DEFINITION.\nDATA: a TYPE i.\n",
    ];
    // Removes the last colon (a colon in a macro body is no `COLON` token).
    let last = |step: &Step| {
        let c = (0..step.tokens().len())
            .rfind(|&i| step.tokens()[i].kind == COLON)
            .expect("a colon");
        vec![colon_removed(c)]
    };
    for src in cases {
        let expected = src.replacen("DATA: a", "DATA a", 1);
        accepted(&run(R3, src, last), &expected);
    }
}

#[test]
fn fix_003_rejects_statements_at_another_structure_level() {
    let cases = [
        // The specification's "Not rewritten": a component and the
        // `END OF` at level 1.
        (
            "TYPES BEGIN OF t.\nTYPES: comp TYPE i.\nTYPES END OF t.\n",
            0,
        ),
        (
            "TYPES BEGIN OF t.\nTYPES comp TYPE i.\nTYPES: END OF t.\n",
            0,
        ),
        ("DATA BEGIN OF s.\nDATA comp TYPE i.\nDATA: END OF s.\n", 0),
        // `TYPES: END OF` after an `INCLUDE`, at level 1 as well.
        (
            "TYPES BEGIN OF t.\n  INCLUDE TYPE x.\nTYPES: END OF t.\n",
            0,
        ),
        // Every statement after a `BEGIN OF` that is never closed.
        (
            "TYPES BEGIN OF t.\nDATA: a TYPE i.\nWRITE: b.\nx = : 1.\n",
            0,
        ),
        (
            "TYPES BEGIN OF t.\nDATA: a TYPE i.\nWRITE: b.\nx = : 1.\n",
            1,
        ),
        (
            "TYPES BEGIN OF t.\nDATA: a TYPE i.\nWRITE: b.\nx = : 1.\n",
            2,
        ),
        // After an `END OF` without a `BEGIN OF` (level -1), which
        // `ENDFORM` does not reset.
        ("TYPES END OF t.\nDATA: a TYPE i.\n", 0),
        ("FORM f.\n  TYPES END OF t.\nENDFORM.\nDATA: a TYPE i.\n", 0),
        // Nesting: level 2.
        (
            "TYPES BEGIN OF a.\nTYPES BEGIN OF b.\nTYPES: c TYPE i.\nTYPES END OF b.\nTYPES END OF a.\n",
            0,
        ),
        // `BEGIN OF ENUM`.
        (
            "TYPES BEGIN OF ENUM e.\nTYPES: a.\nTYPES END OF ENUM e.\n",
            0,
        ),
        // A chain that leaves a structure open, glued and in lower case.
        (
            "types:begin of t, a type i.\nTYPES: b TYPE i.\nTYPES END OF t.\n",
            1,
        ),
        // A pragma between `BEGIN` and `OF`, and in front of the lead word.
        ("TYPES BEGIN ##P OF t.\nTYPES: a TYPE i.\n", 0),
        ("##NEEDED TYPES BEGIN OF t.\nTYPES: a TYPE i.\n", 0),
        // The other declarations open structures too.
        ("CONSTANTS BEGIN OF c.\nCONSTANTS: a TYPE i VALUE 1.\n", 0),
        ("STATICS BEGIN OF s.\nSTATICS: a TYPE i.\n", 0),
        ("CLASS-DATA BEGIN OF s.\nCLASS-DATA: a TYPE i.\n", 0),
    ];
    for (src, nth) in cases {
        rejected_by_6(&run(R3, src, colons(&[nth])));
    }
}

#[test]
fn fix_003_rejects_types_begin_and_end_next_to_an_include() {
    let cases = [
        "TYPES: BEGIN OF t.\n  INCLUDE TYPE x.\nTYPES END OF t.\n",
        "TYPES: BEGIN OF t.\n  INCLUDE STRUCTURE x.\nTYPES END OF t.\n",
        "TYPES: BEGIN OF t.\nINCLUDE zprogram.\n",
        // At level 0, rejected by the exception alone.
        "INCLUDE zprogram.\nTYPES: END OF t.\n",
        "TYPES BEGIN OF t.\nTYPES END OF t.\nINCLUDE TYPE x.\ntypes:end of u.\n",
    ];
    for src in cases {
        rejected_by_6(&run(R3, src, colons(&[0])));
    }
}
