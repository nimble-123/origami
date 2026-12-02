//! The F.3 checks of ABAP-FIX-040, 041 and 042 against docs/REWRITES.md,
//! through the real pipeline (see `checks.rs`): each must accept every
//! rewrite of the specification and reject every excluded form, wrong
//! report and wrong result (W005, statement unchanged). The rules do not
//! exist yet; the edits are built by hand from the specification.

mod common;

use common::{Plan, accepted, edit, find, ix, kept, new, rejected, rejected_for, run, run_at};
use origami_abap::kinds::PRAGMA;
use origami_fix::{Edit, Step};

/// The release the rules of 040 and 041 run at in these tests.
const REL: Option<&str> = Some("7.58");

fn text(step: &Step, i: usize) -> String {
    step.token_text(ix(i)).to_string()
}

fn glued(step: &Step, i: usize) -> bool {
    step.tokens()[i].glued
}

/// The first token of the pragmas in front of the period at `period`.
fn tail(step: &Step, period: usize) -> usize {
    (0..period)
        .rev()
        .take_while(|&k| step.tokens()[k].kind == PRAGMA)
        .last()
        .unwrap_or(period)
}

/// The period of the statement of token `k`.
fn period(step: &Step, k: usize) -> usize {
    let s = step.statement_of(ix(k)).expect("a statement");
    step.statements[s].end - 1
}

fn form(body: &str) -> String {
    format!("FORM f.\n{body}ENDFORM.\n")
}

/// `body` in method `m` of a local class `lcl` whose public section holds
/// `definition`.
fn class(definition: &str, body: &str) -> String {
    format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{definition}ENDCLASS.\n\
         CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
    )
}

/// Every statement whose first token that is no pragma is `word` (letter
/// case ignored), by that token.
fn starting(step: &Step, word: &str) -> Vec<usize> {
    step.statements
        .iter()
        .filter_map(|r| r.clone().find(|&k| step.tokens()[k].kind != PRAGMA))
        .filter(|&k| text(step, k).eq_ignore_ascii_case(word))
        .collect()
}

/// The operand after the keyword at `k`, a colon skipped.
fn operand(step: &Step, k: usize) -> usize {
    if text(step, k + 1) == ":" {
        k + 2
    } else {
        k + 1
    }
}

// ---- ABAP-FIX-040 -------------------------------------------------------------

const R40: &str = "ABAP-FIX-040";

/// `CONDENSE V [NO-GAPS]` at `k` as the specification's "After".
fn condense_edit(step: &Step, k: usize) -> Edit {
    let z = tail(step, period(step, k));
    let v = operand(step, k);
    let vt = text(step, v);
    let mut with = vec![
        kept(v, glued(step, k)),
        new("=", false),
        new("condense", false),
        new("(", true),
    ];
    if z > v + 1 {
        with.extend([
            new("val", false),
            new("=", false),
            new(&vt, false),
            new("from", false),
            new("=", false),
            new("` `", false),
            new("to", false),
            new("=", false),
            new("``", false),
        ]);
    } else {
        with.push(new(&vt, false));
    }
    with.push(new(")", false));
    edit(R40, k, k..z, with)
}

fn condense(step: &Step) -> Vec<Edit> {
    starting(step, "CONDENSE")
        .into_iter()
        .map(|k| condense_edit(step, k))
        .collect()
}

#[test]
fn fix_040_examples_pass() {
    let cases = [
        // The specification's examples.
        (
            "DATA lv_text TYPE string.\nCONDENSE lv_text.\n",
            "DATA lv_text TYPE string.\nlv_text = condense( lv_text ).\n",
        ),
        (
            "DATA lv_c TYPE c LENGTH 10.\nCONDENSE lv_c NO-GAPS.\n",
            "DATA lv_c TYPE c LENGTH 10.\nlv_c = condense( val = lv_c from = ` ` to = `` ).\n",
        ),
        (
            "DATA(lv_s) = |{ lv_a } { lv_b }|.\nCONDENSE lv_s.\n",
            "DATA(lv_s) = |{ lv_a } { lv_b }|.\nlv_s = condense( lv_s ).\n",
        ),
        // Other declarations of type `string` or `c`.
        (
            "DATA lv(10).\nCONDENSE lv.\n",
            "DATA lv(10).\nlv = condense( lv ).\n",
        ),
        (
            "STATICS lv TYPE string.\nCONDENSE lv NO-GAPS.\n",
            "STATICS lv TYPE string.\nlv = condense( val = lv from = ` ` to = `` ).\n",
        ),
        (
            "DATA: lv_a TYPE string,\n      lv_b TYPE c LENGTH 5.\nDATA lv LIKE lv_b.\nCONDENSE lv.\n",
            "DATA: lv_a TYPE string,\n      lv_b TYPE c LENGTH 5.\nDATA lv LIKE lv_b.\nlv = condense( lv ).\n",
        ),
        (
            "DATA(lv) = 'abc'.\nCONDENSE lv.\n",
            "DATA(lv) = 'abc'.\nlv = condense( lv ).\n",
        ),
        (
            "DATA(lv) = lv_a && lv_b.\nCONDENSE lv.\n",
            "DATA(lv) = lv_a && lv_b.\nlv = condense( lv ).\n",
        ),
        // A comment line in front, lower case, `!`, a tail.
        (
            "DATA lv TYPE string.\n\" squeeze\ncondense lv ##NO_TEXT.\n",
            "DATA lv TYPE string.\n\" squeeze\nlv = condense( lv ) ##NO_TEXT.\n",
        ),
        (
            "DATA !lv TYPE string.\nCONDENSE !lv. \" done\n",
            "DATA !lv TYPE string.\n!lv = condense( !lv ). \" done\n",
        ),
    ];
    for (body, expected) in cases {
        // In a `FORM`, and in a method of a class the file defines.
        accepted(&run_at(R40, &form(body), REL, condense), &form(expected));
        let definition = "    METHODS m.\n";
        accepted(
            &run_at(R40, &class(definition, body), REL, condense),
            &class(definition, expected),
        );
    }
    // Parameters of type `string`, `c` and `csequence`.
    let definition = "    METHODS m CHANGING cv_c TYPE c cv_s TYPE string cv_q TYPE csequence.\n";
    let body = "    CONDENSE cv_s.\n    CONDENSE cv_q NO-GAPS.\n    CONDENSE cv_c.\n";
    accepted(
        &run_at(R40, &class(definition, body), REL, condense),
        &class(
            definition,
            "    cv_s = condense( cv_s ).\n    cv_q = condense( val = cv_q from = ` ` to = `` ).\n    cv_c = condense( cv_c ).\n",
        ),
    );
    let src = "FORM f USING p_s TYPE string CHANGING VALUE(p_c) TYPE c p_q TYPE csequence.\n\
               CONDENSE p_s.\nCONDENSE p_c.\nCONDENSE p_q.\nENDFORM.\n";
    accepted(
        &run_at(R40, src, REL, condense),
        &src.replace("CONDENSE p_s.", "p_s = condense( p_s ).")
            .replace("CONDENSE p_c.", "p_c = condense( p_c ).")
            .replace("CONDENSE p_q.", "p_q = condense( p_q )."),
    );
    // The new words in any letter case; another class with a `condense`.
    let src = form("DATA lv TYPE string.\nCONDENSE lv.\n");
    let plan = |s: &Step| {
        let mut e = condense_edit(s, find(s, "CONDENSE", 0));
        e.with[1] = new("=", false);
        e.with[2] = new("CONDENSE", false);
        e.with[4] = new("LV", false);
        vec![e]
    };
    accepted(
        &run_at(R40, &src, REL, plan),
        &src.replace("CONDENSE lv.", "lv = CONDENSE( LV )."),
    );
    let src = format!(
        "CLASS lcl_other DEFINITION.\n  PUBLIC SECTION.\n    METHODS condense.\nENDCLASS.\n{}",
        class("    METHODS m.\n", "DATA lv TYPE string.\nCONDENSE lv.\n")
    );
    accepted(
        &run_at(R40, &src, REL, condense),
        &src.replace("CONDENSE lv.", "lv = condense( lv )."),
    );
}

#[test]
fn fix_040_respects_the_minimum_release() {
    let src = form("DATA lv TYPE string.\nCONDENSE lv.\n");
    let expected = src.replace("CONDENSE lv.", "lv = condense( lv ).");
    accepted(&run_at(R40, &src, Some("7.02"), condense), &expected);
    rejected_for(
        &run_at(R40, &src, Some("7.01"), condense),
        R40,
        "minimum release",
    );
    rejected_for(&run(R40, &src, condense), R40, "minimum release");
}

#[test]
fn fix_040_rejects_what_the_specification_does_not_rewrite() {
    let d = "DATA lv TYPE string.\n";
    let method = |definition: &str, body: &str| class(definition, body);
    let cases = [
        // The specification's "Not rewritten".
        (
            form("DATA lv_n TYPE n LENGTH 5.\nCONDENSE lv_n.\n"),
            "Pattern 4",
        ),
        (
            form("DATA ls_s TYPE ty_struc.\nCONDENSE ls_s.\n"),
            "Pattern 4",
        ),
        (
            method(
                "    METHODS m.\n    DATA mv_text TYPE string.\n",
                "CONDENSE mv_text.\n",
            ),
            "Pattern 4",
        ),
        (
            form("FIELD-SYMBOLS <lv_text> TYPE string.\nCONDENSE <lv_text>.\n"),
            "Pattern 2",
        ),
        // Condition 1: chains, another statement.
        (form(&format!("{d}CONDENSE: lv.\n")), "Pattern 1"),
        (form(&format!("{d}CONDENSE: lv, lv.\n")), "Pattern 1"),
        (form(&format!("{d}##P CONDENSE lv.\n")), "Pattern 1"),
        // Condition 2: components, offsets, references, other operands and
        // additions.
        (form("DATA ls TYPE ty.\nCONDENSE ls-text.\n"), "Pattern 2"),
        (form(&format!("{d}CONDENSE lv+5(7).\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE lv(7).\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE lo->mv.\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE lt[ 1 ].\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE 'a b'.\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE 1.\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE lv NO-GAPS lv.\n")), "Pattern 2"),
        (form(&format!("{d}CONDENSE lv lv.\n")), "Pattern 2"),
        // Condition 3: comments inside.
        (form(&format!("{d}CONDENSE\n  \" c\n  lv.\n")), "Pattern 3"),
        (
            form(&format!("{d}CONDENSE lv \" c\n  NO-GAPS.\n")),
            "Pattern 3",
        ),
        // Condition 4: types the tokens do not state, other kinds, order,
        // two entries, outside procedures.
        (form("DATA lv TYPE char10.\nCONDENSE lv.\n"), "Pattern 4"),
        (
            form("DATA lv TYPE c LENGTH 5 DECIMALS 0.\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (
            form("DATA lv TYPE string ##NEEDED.\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (form("DATA lv LIKE mv_attr.\nCONDENSE lv.\n"), "Pattern 4"),
        (
            form("DATA: lv_a TYPE string, lv LIKE lv_a.\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (
            form("CONSTANTS lv TYPE string VALUE `a`.\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (form("CONDENSE lv.\nDATA lv TYPE string.\n"), "Pattern 4"),
        (
            form("DATA lv TYPE string.\nLOOP AT lt INTO DATA(lv).\nENDLOOP.\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (
            form("DATA lv TYPE string.\nlt = VALUE #( FOR lv IN lt2 ( lv ) ).\nCONDENSE lv.\n"),
            "Pattern 4",
        ),
        (form("DATA(lv) = get( ).\nCONDENSE lv.\n"), "Pattern 4"),
        (form("TYPES lv TYPE string.\nCONDENSE lv.\n"), "Pattern 4"),
        (
            "FORM f USING p TYPE any.\nCONDENSE p.\nENDFORM.\n".to_string(),
            "Pattern 4",
        ),
        (
            "FORM f USING p TYPE STANDARD TABLE.\nDATA(lv) = `a`.\nCONDENSE p.\nENDFORM.\n"
                .to_string(),
            "Pattern 4",
        ),
        (
            "FORM f USING p STRUCTURE ty.\nCONDENSE p.\nENDFORM.\n".to_string(),
            "Pattern 4",
        ),
        (
            method(
                "    METHODS m IMPORTING iv TYPE char10.\n",
                "CONDENSE iv.\n",
            ),
            "Pattern 4",
        ),
        (format!("{d}CONDENSE lv.\n"), "Pattern 4"),
        (
            format!("START-OF-SELECTION.\n{d}CONDENSE lv.\n"),
            "Pattern 4",
        ),
        // Reading: an inline declaration has its type only where `DATA(x)`
        // cannot be an offset and length access of a data object `data`.
        (
            "FUNCTION z.\nDATA(lv) = `a b`.\nCONDENSE lv.\nENDFUNCTION.\n".to_string(),
            "Pattern 4",
        ),
        (
            format!(
                "DATA data TYPE string.\n{}",
                form("DATA(lv) = `a b`.\nCONDENSE lv.\n")
            ),
            "Pattern 4",
        ),
        (
            method(
                "    METHODS m REDEFINITION.\n",
                "DATA(lv) = `a b`.\nCONDENSE lv.\n",
            ),
            "Pattern 4",
        ),
        // Condition 5: a class defined elsewhere, inheriting, with a
        // component `condense`.
        (
            format!(
                "CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{d}CONDENSE lv.\n  ENDMETHOD.\nENDCLASS.\n"
            ),
            "Pattern 5",
        ),
        (
            format!(
                "CLASS lcl DEFINITION DEFERRED.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{d}CONDENSE lv.\n  ENDMETHOD.\nENDCLASS.\n"
            ),
            "Pattern 5",
        ),
        (
            method("    METHODS m.\n", &format!("{d}CONDENSE lv.\n")).replace(
                "lcl DEFINITION.",
                "lcl DEFINITION INHERITING FROM lcl_base.",
            ),
            "Pattern 5",
        ),
        (
            method(
                "    METHODS m.\n    METHODS condense.\n",
                &format!("{d}CONDENSE lv.\n"),
            ),
            "Pattern 5",
        ),
        (
            method(
                "    METHODS m.\n    ALIASES Condense FOR zif_x~condense.\n",
                &format!("{d}CONDENSE lv.\n"),
            ),
            "Pattern 5",
        ),
    ];
    for (src, pattern) in &cases {
        rejected_for(&run_at(R40, src, REL, condense), R40, pattern);
    }
}

#[test]
fn fix_040_rejects_wrong_reports_and_results() {
    let src = form("DATA lv TYPE c LENGTH 9.\nCONDENSE lv NO-GAPS ##P.\n");
    let k = |s: &Step| find(s, "CONDENSE", 0);
    let cases: Vec<Plan> = vec![
        // `NO-GAPS` dropped from the result.
        Box::new(move |s| {
            let k = k(s);
            let with = vec![
                kept(k + 1, false),
                new("=", false),
                new("condense", false),
                new("(", true),
                new("lv", false),
                new(")", false),
            ];
            vec![edit(R40, k, k..k + 3, with)]
        }),
        // A text field literal ' ' (an empty string to `condense`).
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[9] = new("' '", false);
            vec![e]
        }),
        // `from` and `to` swapped.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with.swap(9, 12);
            vec![e]
        }),
        // `del` instead of `from`.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[7] = new("del", false);
            vec![e]
        }),
        // V written new instead of kept.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[0] = new("lv", false);
            vec![e]
        }),
        // V glued.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[0] = kept(k(s) + 1, true);
            vec![e]
        }),
        // `(` not glued.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[3] = new("(", false);
            vec![e]
        }),
        // Another function.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[2] = new("shift_left", false);
            vec![e]
        }),
        // The tail in the range.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.range.end += 1;
            e.with.push(kept(e.range.end - 1, false));
            vec![e]
        }),
        // The anchor at V.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.anchor = ix(k(s) + 1);
            vec![e]
        }),
        // The other operand in the place of V's text.
        Box::new(move |s| {
            let mut e = condense_edit(s, k(s));
            e.with[6] = new("lv2", false);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run_at(R40, &src, REL, plan), R40);
    }
}

// ---- ABAP-FIX-041 -------------------------------------------------------------

const R41: &str = "ABAP-FIX-041";

/// The string literal of `s`, backquotes doubled.
fn literal(s: &str) -> String {
    format!("`{}`", s.replace('`', "``"))
}

/// `TRANSLATE V TO UPPER|LOWER CASE` or `TRANSLATE V USING M` at `k` as
/// the specification's "After"; the pairs of the mask taken as they come.
fn translate_edit(step: &Step, k: usize) -> Edit {
    let z = tail(step, period(step, k));
    let v = operand(step, k);
    let vt = text(step, v);
    let mut with = vec![kept(v, glued(step, k)), new("=", false)];
    if text(step, v + 1).eq_ignore_ascii_case("TO") {
        let f = if text(step, v + 2).eq_ignore_ascii_case("UPPER") {
            "to_upper"
        } else {
            "to_lower"
        };
        with.extend([new(f, false), new("(", true), new(&vt, false)]);
    } else {
        let m = text(step, v + 2);
        let q = &m[..1];
        let chars: Vec<char> = m[1..m.len() - 1].replace(&q.repeat(2), q).chars().collect();
        let pairs = chars.as_chunks::<2>().0;
        let from: String = pairs.iter().map(|p| p[0]).collect();
        let to: String = pairs.iter().map(|p| p[1]).collect();
        with.extend([
            new("translate", false),
            new("(", true),
            new("val", false),
            new("=", false),
            new(&vt, false),
            new("from", false),
            new("=", false),
            new(&literal(&from), false),
            new("to", false),
            new("=", false),
            new(&literal(&to), false),
        ]);
    }
    with.push(new(")", false));
    edit(R41, k, k..z, with)
}

fn translate(step: &Step) -> Vec<Edit> {
    starting(step, "TRANSLATE")
        .into_iter()
        .map(|k| translate_edit(step, k))
        .collect()
}

#[test]
fn fix_041_examples_pass() {
    let cases = [
        // The specification's examples.
        (
            "DATA lv_ext TYPE string.\nTRANSLATE lv_ext TO UPPER CASE.\n",
            "DATA lv_ext TYPE string.\nlv_ext = to_upper( lv_ext ).\n",
        ),
        (
            "DATA lv_name TYPE c LENGTH 30.\nTRANSLATE lv_name USING '/_-_'.\n",
            "DATA lv_name TYPE c LENGTH 30.\nlv_name = translate( val = lv_name from = `/-` to = `__` ).\n",
        ),
        (
            "DATA lv TYPE string.\nTRANSLATE lv TO LOWER CASE.\n",
            "DATA lv TYPE string.\nlv = to_lower( lv ).\n",
        ),
        (
            "DATA lv TYPE string.\nTRANSLATE lv USING 'a1b2c'.\n",
            "DATA lv TYPE string.\nlv = translate( val = lv from = `ab` to = `12` ).\n",
        ),
        // A blank to replace in a `string`; trailing blanks of the mask.
        (
            "DATA lv TYPE string.\nTRANSLATE lv USING ' X'.\n",
            "DATA lv TYPE string.\nlv = translate( val = lv from = ` ` to = `X` ).\n",
        ),
        (
            "DATA lv TYPE c LENGTH 3.\nTRANSLATE lv USING 'a '.\n",
            "DATA lv TYPE c LENGTH 3.\nlv = translate( val = lv from = `a` to = ` ` ).\n",
        ),
        // Delimiters inside the mask, a string literal mask.
        (
            "DATA lv TYPE c LENGTH 3.\nTRANSLATE lv USING '''x'.\n",
            "DATA lv TYPE c LENGTH 3.\nlv = translate( val = lv from = `'` to = `x` ).\n",
        ),
        (
            "DATA lv TYPE string.\nTRANSLATE lv USING `a``b'`.\n",
            "DATA lv TYPE string.\nlv = translate( val = lv from = `ab` to = ```'` ).\n",
        ),
        // Lower case, a tail, an inline declaration.
        (
            "DATA(lv) = `x`.\ntranslate lv to upper case ##NO_TEXT.\n",
            "DATA(lv) = `x`.\nlv = to_upper( lv ) ##NO_TEXT.\n",
        ),
    ];
    for (body, expected) in cases {
        accepted(&run_at(R41, &form(body), REL, translate), &form(expected));
        let definition = "    METHODS m.\n";
        accepted(
            &run_at(R41, &class(definition, body), REL, translate),
            &class(definition, expected),
        );
    }
    // Parameters; condition 5 names only the function written.
    let definition = "    METHODS m CHANGING cv TYPE csequence.\n    METHODS to_lower.\n";
    accepted(
        &run_at(
            R41,
            &class(
                definition,
                "TRANSLATE cv TO UPPER CASE.\nTRANSLATE cv USING 'ab'.\n",
            ),
            REL,
            translate,
        ),
        &class(
            definition,
            "cv = to_upper( cv ).\ncv = translate( val = cv from = `a` to = `b` ).\n",
        ),
    );
    // The release.
    let src = form("DATA lv TYPE string.\nTRANSLATE lv TO UPPER CASE.\n");
    accepted(
        &run_at(R41, &src, Some("7.02"), translate),
        &src.replace("TRANSLATE lv TO UPPER CASE.", "lv = to_upper( lv )."),
    );
    rejected_for(&run(R41, &src, translate), R41, "minimum release");
    rejected_for(
        &run_at(R41, &src, Some("7.01"), translate),
        R41,
        "minimum release",
    );
}

#[test]
fn fix_041_rejects_what_the_specification_does_not_rewrite() {
    let s = "DATA lv_s TYPE string.\n";
    let c = "DATA lv_c TYPE c LENGTH 10.\n";
    let cases = [
        // The specification's "Not rewritten".
        (
            form(&format!("{c}TRANSLATE lv_c USING ' X'.\n")),
            "Pattern 6",
        ),
        (
            form(&format!("{s}TRANSLATE lv_s USING 'abac'.\n")),
            "Pattern 6",
        ),
        (
            form(&format!(
                "{s}CONSTANTS lc_mask TYPE c LENGTH 2 VALUE 'ab'.\nTRANSLATE lv_s USING lc_mask.\n"
            )),
            "Pattern 2",
        ),
        (
            form(&format!(
                "{s}TRANSLATE: lv_s TO UPPER CASE, lv_s TO LOWER CASE.\n"
            )),
            "Pattern 1",
        ),
        // Condition 2: other forms and masks.
        (
            form(&format!("{s}TRANSLATE lv_s USING 'ab' & 'cd'.\n")),
            "Pattern 2",
        ),
        (
            form(&format!("{s}TRANSLATE lv_s USING 'ab'(001).\n")),
            "Pattern 2",
        ),
        (
            form(&format!("{s}TRANSLATE lv_s USING |ab|.\n")),
            "Pattern 2",
        ),
        (form(&format!("{s}TRANSLATE lv_s TO UPPER.\n")), "Pattern 2"),
        (
            form(&format!("{s}TRANSLATE lv_s TO MIXED CASE.\n")),
            "Pattern 2",
        ),
        (
            form(&format!(
                "{s}TRANSLATE lv_s FROM CODE PAGE '1100' TO CODE PAGE '4110'.\n"
            )),
            "Pattern 2",
        ),
        (form(&format!("{s}TRANSLATE lv_s.\n")), "Pattern 2"),
        (
            form(&format!("{s}TRANSLATE <fs> TO UPPER CASE.\n")),
            "Pattern 2",
        ),
        (
            form(&format!("{s}TRANSLATE ls-c TO UPPER CASE.\n")),
            "Pattern 2",
        ),
        // Condition 3.
        (
            form(&format!("{s}TRANSLATE lv_s TO \" c\n  UPPER CASE.\n")),
            "Pattern 3",
        ),
        // Condition 4.
        (
            form("DATA lv TYPE n LENGTH 4.\nTRANSLATE lv TO UPPER CASE.\n"),
            "Pattern 4",
        ),
        (form("TRANSLATE lv TO UPPER CASE.\n"), "Pattern 4"),
        // Condition 5, with the function written.
        (
            class(
                "    METHODS m.\n    METHODS to_upper.\n",
                &format!("{s}TRANSLATE lv_s TO UPPER CASE.\n"),
            ),
            "Pattern 5",
        ),
        (
            class(
                "    METHODS m.\n    METHODS Translate.\n",
                &format!("{s}TRANSLATE lv_s USING 'ab'.\n"),
            ),
            "Pattern 5",
        ),
        // Condition 6: too short, a first character twice, a blank first on
        // a text field or a `csequence` parameter.
        (
            form(&format!("{s}TRANSLATE lv_s USING 'a'.\n")),
            "Pattern 6",
        ),
        (form(&format!("{s}TRANSLATE lv_s USING ``.\n")), "Pattern 6"),
        (
            form(&format!("{s}TRANSLATE lv_s USING 'aBcDaE'.\n")),
            "Pattern 6",
        ),
        (
            form(&format!("{c}TRANSLATE lv_c USING 'ab X'.\n")),
            "Pattern 6",
        ),
        (
            "FORM f CHANGING p TYPE csequence.\nTRANSLATE p USING ' _'.\nENDFORM.\n".to_string(),
            "Pattern 6",
        ),
        // Reading: a character outside the BMP.
        (
            form(&format!("{s}TRANSLATE lv_s USING `ü😀`.\n")),
            "Pattern 6",
        ),
    ];
    for (src, pattern) in &cases {
        rejected_for(&run_at(R41, src, REL, translate), R41, pattern);
    }
}

#[test]
fn fix_041_rejects_wrong_reports_and_results() {
    let upper = form("DATA lv TYPE string.\nTRANSLATE lv TO UPPER CASE.\n");
    let mask = form("DATA lv TYPE string.\nTRANSLATE lv USING 'a`b'.\n");
    let k = |s: &Step| find(s, "TRANSLATE", 0);
    let cases: Vec<(String, Plan)> = vec![
        // `to_lower` for `UPPER`.
        (
            upper.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[2] = new("to_lower", false);
                vec![e]
            }),
        ),
        // The argument named: `to_upper( val = lv )` is not what it writes.
        (
            upper.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with.insert(4, new("val", false));
                e.with.insert(5, new("=", false));
                vec![e]
            }),
        ),
        // `from` and `to` swapped.
        (
            mask.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with.swap(9, 12);
                vec![e]
            }),
        ),
        // Two backquotes in the place of one.
        (
            mask.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[12] = new("``````", false);
                vec![e]
            }),
        ),
        // Text field literals.
        (
            mask.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[9] = new("'a'", false);
                vec![e]
            }),
        ),
        // The odd last character included.
        (
            form("DATA lv TYPE string.\nTRANSLATE lv USING 'abc'.\n"),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[9] = new("`ac`", false);
                e.with[12] = new("`b `", false);
                vec![e]
            }),
        ),
        // The mask kept in the place of the literals.
        (
            mask.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[9] = kept(k(s) + 3, false);
                vec![e]
            }),
        ),
        // `(` not glued, `)` glued.
        (
            upper.clone(),
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                e.with[3] = new("(", false);
                vec![e]
            }),
        ),
        (
            upper,
            Box::new(move |s| {
                let mut e = translate_edit(s, k(s));
                let last = e.with.len() - 1;
                e.with[last] = new(")", true);
                vec![e]
            }),
        ),
    ];
    for (src, plan) in cases {
        rejected(&run_at(R41, &src, REL, plan), R41);
    }
    // The new words in any letter case.
    let src = form("DATA lv TYPE string.\nTRANSLATE lv USING 'ab'.\n");
    let plan = move |s: &Step| {
        let mut e = translate_edit(s, k(s));
        e.with[2] = new("TRANSLATE", false);
        e.with[4] = new("VAL", false);
        vec![e]
    };
    accepted(
        &run_at(R41, &src, REL, plan),
        &src.replace(
            "TRANSLATE lv USING 'ab'.",
            "lv = TRANSLATE( VAL = lv from = `a` to = `b` ).",
        ),
    );
}

// ---- ABAP-FIX-042 -------------------------------------------------------------

const R42: &str = "ABAP-FIX-042";

/// The edit of the `me->` at `m`: `N` kept with `me`'s glue.
fn me_edit(step: &Step, m: usize) -> Edit {
    edit(R42, m, m..m + 3, vec![kept(m + 2, glued(step, m))])
}

/// Every `me` followed by `->` in the file.
fn me(step: &Step) -> Vec<Edit> {
    (0..step.tokens().len().saturating_sub(1))
        .filter(|&i| text(step, i).eq_ignore_ascii_case("me") && text(step, i + 1) == "->")
        .map(|i| me_edit(step, i))
        .collect()
}

/// The class of the specification's examples: `METHOD set_text.` with
/// `METHODS set_text IMPORTING iv_text TYPE string.`.
fn set_text(body: &str) -> String {
    format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS set_text IMPORTING iv_text TYPE string.\n\
         METHODS log.\n    METHODS get RETURNING VALUE(ro) TYPE REF TO lcl.\n\
         DATA: mv_text TYPE string, mv_max TYPE i, mv_count TYPE i, mv_y TYPE i, ms TYPE ty.\nENDCLASS.\n\
         CLASS lcl IMPLEMENTATION.\n  METHOD set_text.\n{body}  ENDMETHOD.\nENDCLASS.\n"
    )
}

#[test]
fn fix_042_examples_pass() {
    let cases = [
        // The specification's examples.
        ("me->mv_text = iv_text.\n", "mv_text = iv_text.\n"),
        (
            "DATA lv_count TYPE i.\nIF lv_count > me->mv_max.\nENDIF.\n",
            "DATA lv_count TYPE i.\nIF lv_count > mv_max.\nENDIF.\n",
        ),
        ("me->log( ).\n", "log( ).\n"),
        (
            "me->mv_count = me->mv_count + 1.\n",
            "mv_count = mv_count + 1.\n",
        ),
        ("lv_x = me->get( )->mv_y.\n", "lv_x = get( )->mv_y.\n"),
        // Components, other operators, case, a comment line, pragmas first.
        ("me->ms-comp = 1.\n", "ms-comp = 1.\n"),
        ("lo ?= me->get( ).\n", "lo ?= get( ).\n"),
        (
            "IF lv EQ ME->mv_max.\nENDIF.\n",
            "IF lv EQ mv_max.\nENDIF.\n",
        ),
        ("me->mv_count += 1.\n", "mv_count += 1.\n"),
        ("\" set\nme->mv_text = `a`.\n", "\" set\nmv_text = `a`.\n"),
        ("##NEEDED me->mv_count = 1.\n", "##NEEDED mv_count = 1.\n"),
        ("lv = me->mv_text+1(2).\n", "lv = mv_text+1(2).\n"),
        // A local named like another member, an expression name of
        // another statement, a member of an interface.
        (
            "DATA mv_max TYPE i.\nme->mv_text = `a`.\n",
            "DATA mv_max TYPE i.\nmv_text = `a`.\n",
        ),
        ("me->zif_x~run( ).\n", "zif_x~run( ).\n"),
    ];
    for (body, expected) in cases {
        accepted(&run(R42, &set_text(body), me), &set_text(expected));
    }
    // An interface method whose interface the file defines, an event
    // handler, a test method, a method declared by `CLASS-METHODS` (the
    // check does not ask whether `me` compiles there).
    let src = "INTERFACE zif_x.\n  METHODS run IMPORTING iv TYPE i.\nENDINTERFACE.\n\
               CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES zif_x.\n\
               METHODS on_x FOR EVENT changed OF zcl_y IMPORTING sender.\n\
               METHODS t FOR TESTING.\n    CLASS-METHODS s.\n    DATA mv TYPE i.\nENDCLASS.\n\
               CLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n    me->mv = iv.\n  ENDMETHOD.\n\
               METHOD on_x.\n    me->mv = 1.\n  ENDMETHOD.\n  METHOD t.\n    me->mv = 2.\n  ENDMETHOD.\n\
               METHOD s.\n    me->mv = 3.\n  ENDMETHOD.\nENDCLASS.\n";
    accepted(&run(R42, src, me), &src.replace("me->mv", "mv"));
}

#[test]
fn fix_042_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten".
        (
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS constructor IMPORTING name TYPE string.\n\
             DATA name TYPE string.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD constructor.\n\
             me->name = name.\n  ENDMETHOD.\nENDCLASS.\n"
                .to_string(),
            "Pattern 3",
        ),
        (
            set_text("DATA mv_text TYPE string.\nmv_text = me->mv_text.\n"),
            "Pattern 3",
        ),
        (
            set_text("IF me->mv_flag = abap_true.\nENDIF.\n"),
            "Pattern 4",
        ),
        (
            set_text("LOOP AT mt_rows INTO DATA(ls_row) WHERE id = me->mv_id.\nENDLOOP.\n"),
            "Pattern 5",
        ),
        (
            "CLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n    me->mv_text = `a`.\n  ENDMETHOD.\nENDCLASS.\n"
                .to_string(),
            "Pattern 2",
        ),
        // Condition 1: `me` glued to a selector, dynamic, no `me`.
        (set_text("lv = lo->me->mv_text.\n"), "Pattern 1"),
        // Condition 2: unknown signatures, a `FORM`, not closed.
        (
            set_text("me->mv_text = `a`.\n")
                .replace("METHODS set_text IMPORTING iv_text TYPE string.", "METHODS set_text REDEFINITION."),
            "Pattern 2",
        ),
        (
            set_text("me->mv_text = `a`.\n").replace(
                "METHODS set_text IMPORTING iv_text TYPE string.",
                "METHODS set_text FOR MODIFY IMPORTING keys FOR ACTION z~set.",
            ),
            "Pattern 2",
        ),
        (
            set_text("me->mv_text = `a`.\n").replace(
                "METHODS log.",
                "METHODS set_text.",
            ),
            "Pattern 2",
        ),
        (
            "CLASS lcl IMPLEMENTATION.\n  METHOD set_text.\n    me->mv_text = `a`.\n  ENDMETHOD.\nENDCLASS.\n"
                .to_string(),
            "Pattern 2",
        ),
        (form("me->mv = 1.\n"), "Pattern 2"),
        (
            "FUNCTION z.\n  me->mv = 1.\nENDFUNCTION.\n".to_string(),
            "Pattern 2",
        ),
        ("me->mv = 1.\n".to_string(), "Pattern 2"),
        (
            format!("DEFINE mac.\n  WRITE 1.\nEND-OF-DEFINITION.\n{}", set_text("me->mv_text = `a`.\n")),
            "Pattern 2",
        ),
        (
            format!("INCLUDE zinc.\n{}", set_text("me->mv_text = `a`.\n")),
            "Pattern 2",
        ),
        (
            set_text("TEST-SEAM s.\nEND-TEST-SEAM.\nme->mv_text = `a`.\n"),
            "Pattern 2",
        ),
        (
            set_text("ENHANCEMENT-POINT ep SPOTS es.\nme->mv_text = `a`.\n"),
            "Pattern 2",
        ),
        (
            set_text("DATA data TYPE i.\nme->mv_text = `a`.\n"),
            "Pattern 2",
        ),
        (
            set_text("me->mv_text = `a`.\n").replace("METHODS log.", "METHODS log IMPORTING final TYPE i."),
            "Pattern 2",
        ),
        // Condition 3: every kind of entry, wherever it is declared.
        (set_text("me->mv_text = `a`.\nDATA mv_text TYPE i.\n"), "Pattern 3"),
        (set_text("me->iv_text = `a`.\n"), "Pattern 3"),
        (set_text("TYPES mv_text TYPE string.\nme->mv_text = `a`.\n"), "Pattern 3"),
        (set_text("STATICS mv_text TYPE i.\nme->mv_text = `a`.\n"), "Pattern 3"),
        (set_text("CONSTANTS mv_text TYPE i VALUE 1.\nme->mv_text = `a`.\n"), "Pattern 3"),
        (set_text("FIELD-SYMBOLS <x> TYPE any.\nDATA: BEGIN OF mv_text, a TYPE i, END OF mv_text.\nme->mv_text-a = 1.\n"), "Pattern 3"),
        (
            set_text("me->mv_text = VALUE #( FOR mv_text IN lt ( mv_text ) ).\n"),
            "Pattern 3",
        ),
        (
            set_text("me->mv_text = REDUCE #( INIT mv_text = `` FOR x IN lt NEXT mv_text = x ).\n"),
            "Pattern 3",
        ),
        (
            set_text("me->mv_count = 1.\nLOOP AT lt INTO DATA(mv_count).\nENDLOOP.\n"),
            "Pattern 3",
        ),
        (set_text("me->mv_count = lines( VALUE #( LET mv_count = 1 IN ( mv_count ) ) ).\n"), "Pattern 3"),
        // Reading: N's name cut at `+` too.
        (
            set_text("DATA mv_text TYPE string.\nlv = me->mv_text+1(2).\n"),
            "Pattern 3",
        ),
        // Condition 4: other positions.
        (set_text("WRITE me->mv_text.\n"), "Pattern 4"),
        (set_text("lv = to_upper( me->mv_text ).\n"), "Pattern 4"),
        (set_text("lv = |{ me->mv_text }|.\n"), "Pattern 4"),
        (set_text("MOVE me->mv_text TO lv.\n"), "Pattern 4"),
        (set_text("lv = 1 + me->mv_count.\n"), "Pattern 4"),
        (set_text("CHECK me->mv_count > 0.\n"), "Pattern 4"),
        (set_text("lt = VALUE #( ( me->mv_count ) ).\n"), "Pattern 4"),
        // Condition 5: ABAP SQL, `WHERE`, `ON`, `HAVING`, table statements.
        (set_text("SELECT SINGLE * FROM t WHERE a = me->mv_text INTO @DATA(ls).\n"), "Pattern 5"),
        (set_text("lt = FILTER #( lt2 WHERE a = me->mv_text ).\n"), "Pattern 5"),
        (set_text("READ TABLE lt INTO ls WITH KEY a = me->mv_text.\n"), "Pattern 5"),
        (set_text("DELETE lt WHERE a = me->mv_text.\n"), "Pattern 5"),
        (set_text("MODIFY lt FROM ls TRANSPORTING a WHERE a = me->mv_text.\n"), "Pattern 5"),
        (set_text("INSERT VALUE #( a = me->mv_text ) INTO TABLE lt.\n"), "Pattern 5"),
        (set_text("UPDATE t SET a = me->mv_text.\n"), "Pattern 5"),
        (set_text("WITH +x AS ( SELECT a FROM t ) SELECT a = me->mv_text FROM +x INTO TABLE @lt.\n"), "Pattern 5"),
        (set_text("me->mv_text = lv ON lv.\n"), "Pattern 5"),
        (set_text("me->mv_text = lv HAVING lv.\n"), "Pattern 5"),
        (
            set_text("SELECT a FROM t INNER JOIN u ON u~b = me->mv_text INTO TABLE @lt.\n"),
            "Pattern 5",
        ),
        (set_text("##P SELECT a = me->mv_text FROM t INTO TABLE @lt.\n"), "Pattern 5"),
    ];
    for (src, pattern) in &cases {
        rejected_for(&run(R42, src, me), R42, pattern);
    }
}

#[test]
fn fix_042_rejects_wrong_reports_and_results() {
    let src = set_text("me->mv_text = iv_text.\n");
    let m = |s: &Step| find(s, "me", 0);
    let cases: Vec<Plan> = vec![
        // N glued.
        Box::new(move |s| {
            let m = m(s);
            vec![edit(R42, m, m..m + 3, vec![kept(m + 2, true)])]
        }),
        // N written new.
        Box::new(move |s| {
            let m = m(s);
            vec![edit(R42, m, m..m + 3, vec![new("mv_text", false)])]
        }),
        // A wider range: the `=` kept.
        Box::new(move |s| {
            let m = m(s);
            vec![edit(
                R42,
                m,
                m..m + 4,
                vec![kept(m + 2, false), kept(m + 3, false)],
            )]
        }),
        // The anchor at N.
        Box::new(move |s| {
            let m = m(s);
            let mut e = me_edit(s, m);
            e.anchor = ix(m + 2);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R42, &src, plan), R42);
    }
}
