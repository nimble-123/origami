//! The F.3 check of ABAP-FIX-038 against docs/REWRITES.md, through the real
//! pipeline (see `checks.rs`): it must accept every rewrite of the
//! specification and reject every excluded word, wrong report and wrong
//! spelling (W005, nothing rewritten). The rule does not exist yet; the
//! edits are given here word by word, apart from the check.

mod common;

use common::{accepted, edit, find, ix, kept, new, rejected, rejected_by, rejected_for, run};
use origami_fix::{CommentChange, CommentEdit, Edit, Rewritten, Step};
use origami_syntax::TriviaPosition;

const R38: &str = "ABAP-FIX-038";

/// The `nth` token `old` replaced by one new token `to` with its glue.
fn word(step: &Step, old: &str, nth: usize, to: &str) -> Edit {
    let i = find(step, old, nth);
    edit(R38, i, i..i + 1, vec![new(to, step.tokens()[i].glued)])
}

/// Each token `old` (its first occurrence) replaced by `to`.
fn words(pairs: &[(&str, &str)]) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(o, n)| (o.to_string(), n.to_string()))
        .collect();
    move |step| pairs.iter().map(|(o, n)| word(step, o, 0, n)).collect()
}

fn go(src: &str, pairs: &[(&str, &str)]) -> Rewritten {
    run(R38, src, words(pairs))
}

/// A source, the words an edit changes in it, and the expected text.
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

fn ok(src: &str, pairs: &[(&str, &str)], expected: &str) {
    accepted(&go(src, pairs), expected);
}

fn no(src: &str, pairs: &[(&str, &str)], why: &str) {
    rejected_for(&go(src, pairs), R38, why);
}

// ---- accepted ----------------------------------------------------------------

#[test]
fn the_examples_of_the_section_pass() {
    let cases: &[Case] = &[
        (
            "DATA lv_name TYPE i_countrytext-countryname.\n",
            &[("i_countrytext-countryname", "I_CountryText-CountryName")],
            "DATA lv_name TYPE I_CountryText-CountryName.\n",
        ),
        (
            "SELECT FROM i_countrytext FIELDS country, countryname INTO TABLE @lt_c.\n",
            &[("i_countrytext", "I_CountryText")],
            "SELECT FROM I_CountryText FIELDS country, countryname INTO TABLE @lt_c.\n",
        ),
        (
            "IF booking-currencycode IS INITIAL.\nENDIF.\n",
            &[("booking-currencycode", "booking-CurrencyCode")],
            "IF booking-CurrencyCode IS INITIAL.\nENDIF.\n",
        ),
        (
            "READ ENTITIES OF /dmo/i_agencytp IN LOCAL MODE\n  ENTITY agency ALL FIELDS WITH CORRESPONDING #( keys ) RESULT DATA(lt_a).\n",
            &[("/dmo/i_agencytp", "/DMO/I_AgencyTP")],
            "READ ENTITIES OF /DMO/I_AgencyTP IN LOCAL MODE\n  ENTITY agency ALL FIELDS WITH CORRESPONDING #( keys ) RESULT DATA(lt_a).\n",
        ),
        (
            "lv_x = |{ agency-emailaddress }|.\n",
            &[("agency-emailaddress", "agency-EmailAddress")],
            "lv_x = |{ agency-EmailAddress }|.\n",
        ),
        (
            "LV_NAME = LS_STRUC-COUNTRYNAME.\n",
            &[("LS_STRUC-COUNTRYNAME", "ls_struc-CountryName")],
            "LV_NAME = ls_struc-CountryName.\n",
        ),
    ];
    for (src, pairs, expected) in cases {
        ok(src, pairs, expected);
    }
}

#[test]
fn other_places_of_a_word_pass() {
    // The first token in name position (an assignment), a field symbol's
    // component, several components, a word glued to `@` or to `]`, an
    // upper-case word whose head is a view, a mixed-case part left.
    ok(
        "ls_x-countryname = 1.\n",
        &[("ls_x-countryname", "ls_x-CountryName")],
        "ls_x-CountryName = 1.\n",
    );
    ok(
        "lv_x = <ls_x>-countryname.\n",
        &[("<ls_x>-countryname", "<ls_x>-CountryName")],
        "lv_x = <ls_x>-CountryName.\n",
    );
    ok(
        "lv_x = ls_x-countryname-currencycode.\n",
        &[(
            "ls_x-countryname-currencycode",
            "ls_x-CountryName-CurrencyCode",
        )],
        "lv_x = ls_x-CountryName-CurrencyCode.\n",
    );
    ok(
        "SELECT SINGLE * FROM t WHERE c = @ls_x-countryname INTO @DATA(ls_y).\n",
        &[("ls_x-countryname", "ls_x-CountryName")],
        "SELECT SINGLE * FROM t WHERE c = @ls_x-CountryName INTO @DATA(ls_y).\n",
    );
    ok(
        "lv_x = lt_t[ 1 ]-countryname.\n",
        &[("-countryname", "-CountryName")],
        "lv_x = lt_t[ 1 ]-CountryName.\n",
    );
    ok(
        "DATA lv_x TYPE I_COUNTRYTEXT-COUNTRY.\n",
        &[("I_COUNTRYTEXT-COUNTRY", "I_CountryText-country")],
        "DATA lv_x TYPE I_CountryText-country.\n",
    );
    ok(
        "lv_x = Ls_X-countryname.\n",
        &[("Ls_X-countryname", "Ls_X-CountryName")],
        "lv_x = Ls_X-CountryName.\n",
    );
    ok(
        "lv_x = LS_X-countryname.\n",
        &[("LS_X-countryname", "LS_X-CountryName")],
        "lv_x = LS_X-CountryName.\n",
    );
}

#[test]
fn the_word_keeps_its_comments_and_two_edits_of_one_statement_pass() {
    ok(
        "lv_x = ls_x-countryname \" the name\n  .\n",
        &[("ls_x-countryname", "ls_x-CountryName")],
        "lv_x = ls_x-CountryName \" the name\n  .\n",
    );
    ok(
        "lv_x = ls_a-countryname && ls_b-currencycode.\n",
        &[
            ("ls_a-countryname", "ls_a-CountryName"),
            ("ls_b-currencycode", "ls_b-CurrencyCode"),
        ],
        "lv_x = ls_a-CountryName && ls_b-CurrencyCode.\n",
    );
}

// ---- rejected: what the edit writes -------------------------------------------

#[test]
fn a_change_of_more_than_letter_case_is_rejected() {
    for to in [
        "ls_x-CountryNames",
        "ls_x_CountryName",
        "ls_x-CountryNam",
        "ls_y-CountryName",
        "ls_x-Country_Name",
    ] {
        no(
            "lv_x = ls_x-countryname.\n",
            &[("ls_x-countryname", to)],
            "differs in more than letter case",
        );
    }
}

#[test]
fn a_spelling_other_than_the_tables_is_rejected() {
    let src = "lv_x = ls_x-countryname.\n";
    for to in [
        "ls_x-Countryname",
        "ls_x-COUNTRYNAME",
        "ls_x-countryName",
        "ls_x-CountrYName",
        "LS_X-CountryName",
        "Ls_x-CountryName",
    ] {
        no(src, &[("ls_x-countryname", to)], "After");
    }
    // A taken head and a taken component: both, not one.
    let src = "DATA lv_name TYPE i_countrytext-countryname.\n";
    for to in [
        "I_CountryText-countryname",
        "i_countrytext-CountryName",
        "I_COUNTRYTEXT-CountryName",
    ] {
        no(src, &[("i_countrytext-countryname", to)], "After");
    }
    // A word without a lower-case letter: the parts not taken in lower case,
    // not left in upper case; with one, they stay as they are.
    no(
        "LV_NAME = LS_STRUC-COUNTRYNAME.\n",
        &[("LS_STRUC-COUNTRYNAME", "LS_STRUC-CountryName")],
        "After",
    );
    no(
        "lv_x = LS_X-countryname.\n",
        &[("LS_X-countryname", "ls_x-CountryName")],
        "After",
    );
    // The word unchanged.
    no(
        "lv_x = ls_x-countryname.\n",
        &[("ls_x-countryname", "ls_x-countryname")],
        "After",
    );
}

#[test]
fn a_wrong_report_is_rejected() {
    let src = "lv_x = ls_x-countryname.\n";
    // Two new tokens for the word: the generic checks already see that the
    // output holds another number of tokens.
    let r = run(R38, src, |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(
            R38,
            i,
            i..i + 1,
            vec![new("ls_x", false), new("-CountryName", true)],
        )]
    });
    rejected_by(&r, R38, "F.2");
    // The word and the token after it in the range.
    let r = run(R38, "lv_x = ls_x-countryname && y.\n", |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(
            R38,
            i,
            i..i + 2,
            vec![new("ls_x-CountryName", false), kept(i + 1, false)],
        )]
    });
    rejected_for(&r, R38, "the anchor alone");
    // The word with the token before it.
    let r = run(R38, src, |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(
            R38,
            i,
            i - 1..i + 1,
            vec![kept(i - 1, false), new("ls_x-CountryName", false)],
        )]
    });
    rejected_for(&r, R38, "the anchor alone");
    // Glued although the word is not: where that merges it with the `=`,
    // the generic checks see it; behind a `(`, the check.
    let r = run(R38, src, |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(R38, i, i..i + 1, vec![new("ls_x-CountryName", true)])]
    });
    rejected_by(&r, R38, "F.2");
    let r = run(R38, "lv_x = m( ls_x-countryname ).\n", |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(R38, i, i..i + 1, vec![new("ls_x-CountryName", true)])]
    });
    rejected_for(&r, R38, "with its glue");
    // Kept instead of new.
    let r = run(R38, src, |s: &Step| {
        let i = find(s, "ls_x-countryname", 0);
        vec![edit(R38, i, i..i + 1, vec![kept(i, false)])]
    });
    rejected(&r, R38);
}

#[test]
fn a_wrong_edit_rejects_the_statement_with_a_right_one() {
    let src = "lv_x = ls_a-countryname && ls_b-price.\n";
    no(
        src,
        &[
            ("ls_a-countryname", "ls_a-CountryName"),
            ("ls_b-price", "ls_b-Price"),
        ],
        "Pattern 4",
    );
    let src = "lv_x = ls_a-countryname && ls_b-currencycode.\n";
    no(
        src,
        &[
            ("ls_a-countryname", "ls_a-CountryName"),
            ("ls_b-currencycode", "ls_b-Currencycode"),
        ],
        "After",
    );
}

// ---- rejected: names the tables do not take ------------------------------------

#[test]
fn names_the_conditions_leave_are_rejected() {
    let cases: &[(&str, &str, &str)] = &[
        // Not in the tables.
        (
            "lv_x = ls_x-zzunknowncomponent.\n",
            "ls_x-zzunknowncomponent",
            "ls_x-ZzUnknownComponent",
        ),
        (
            "lv_x = zi_unknownviewname.\n",
            "zi_unknownviewname",
            "ZI_UnknownViewName",
        ),
        // A field name shorter than 11 characters, or as the head.
        (
            "lv_x = ls_struc-price.\n",
            "ls_struc-price",
            "ls_struc-Price",
        ),
        (
            "lv_x = ls_struc-agencyid.\n",
            "ls_struc-agencyid",
            "ls_struc-AgencyID",
        ),
        ("lv_x = countryname.\n", "countryname", "CountryName"),
        (
            "SELECT FROM i_countrytext FIELDS countryname INTO TABLE @lt_c.\n",
            "countryname",
            "CountryName",
        ),
        // A view name without a sure spelling, or as a component.
        (
            "SELECT FROM /dmo/i_carrier FIELDS * INTO TABLE @lt_c.\n",
            "/dmo/i_carrier",
            "/DMO/I_Carrier",
        ),
        (
            "METHODS m IMPORTING i_country TYPE i.\n",
            "i_country",
            "I_Country",
        ),
        (
            "lv_x = ls_x-i_countrytext.\n",
            "ls_x-i_countrytext",
            "ls_x-I_CountryText",
        ),
        // A part in mixed case (ABAP Cleaner's `deviation`).
        (
            "lv_name = ls_struc-CountryNAME.\n",
            "ls_struc-CountryNAME",
            "ls_struc-CountryName",
        ),
        (
            "lv_name = ls_struc-Countryname.\n",
            "ls_struc-Countryname",
            "ls_struc-CountryName",
        ),
        // No name part: an offset, a length bracket's word.
        (
            "lv_x = ls_x-countryname+2(3).\n",
            "ls_x-countryname+2",
            "ls_x-CountryName+2",
        ),
        ("lv_x = TEXT-a01.\n", "TEXT-a01", "text-A01"),
    ];
    for (src, old, to) in cases {
        no(src, &[(old, to)], "Pattern 4");
    }
}

#[test]
fn words_behind_a_selector_are_rejected() {
    for (src, old, to) in [
        (
            "lv_x = lo_obj->countryname.\n",
            "countryname",
            "CountryName",
        ),
        (
            "lv_x = lo_obj->ls_x-countryname.\n",
            "ls_x-countryname",
            "ls_x-CountryName",
        ),
        (
            "lv_x = zcl_x=>i_countrytext.\n",
            "i_countrytext",
            "I_CountryText",
        ),
        (
            "lv_x = if_x~ls_x-countryname.\n",
            "ls_x-countryname",
            "ls_x-CountryName",
        ),
        (
            "SELECT a~countryname FROM t AS a INTO TABLE @lt_c.\n",
            "countryname",
            "CountryName",
        ),
    ] {
        no(src, &[(old, to)], "glued to the selector");
    }
    // The stricter reading: also behind a selector it is not glued to; the
    // lexer reads such a selector as the end of the `WORD` in front.
    for (src, old) in [
        ("lv_x = lo_obj-> ls_x-countryname.\n", "lo_obj->"),
        ("lv_x = zcl_x=> i_countrytext.\n", "zcl_x=>"),
        ("lv_x = if_x~ ls_x-countryname.\n", "if_x~"),
    ] {
        let r = run(R38, src, move |s: &Step| {
            let i = find(s, old, 0) + 1;
            let w = s.token_text(ix(i)).to_string();
            assert!(!s.tokens()[i].glued, "{src}");
            let to = if w == "i_countrytext" {
                "I_CountryText"
            } else {
                "ls_x-CountryName"
            };
            vec![word(s, &w, 0, to)]
        });
        rejected_for(&r, R38, "stands behind it");
    }
}

#[test]
fn the_first_token_in_keyword_position_is_rejected() {
    // A view name as the first word of a statement in keyword position.
    no(
        "i_countrytext-countryname lv_x.\n",
        &[("i_countrytext-countryname", "I_CountryText-CountryName")],
        "keyword position",
    );
    no(
        "/dmo/i_agencytp.\n",
        &[("/dmo/i_agencytp", "/DMO/I_AgencyTP")],
        "keyword position",
    );
    // The stricter reading: the first token that is no pragma, too.
    no(
        "##NEEDED i_countrytext-countryname lv_x.\n",
        &[("i_countrytext-countryname", "I_CountryText-CountryName")],
        "keyword position",
    );
}

// ---- rejected: tokens that are no `WORD` ----------------------------------------

#[test]
fn literals_templates_and_pragmas_are_rejected() {
    for (src, old, to) in [
        ("lv_x = 'countryname'.\n", "'countryname'", "'CountryName'"),
        (
            "lv_x = `ls_x-countryname`.\n",
            "`ls_x-countryname`",
            "`ls_x-CountryName`",
        ),
        (
            "lv_x = |ls_x-countryname|.\n",
            "|ls_x-countryname|",
            "|ls_x-CountryName|",
        ),
        (
            "lv_x = |i_countrytext { lv_y }|.\n",
            "|i_countrytext {",
            "|I_CountryText {",
        ),
    ] {
        rejected(&go(src, &[(old, to)]), R38);
    }
    // A pragma: an edit that does not keep it fails F.4 before the check.
    let r = go(
        "DATA lv_x TYPE i ##countryname.\n",
        &[("##countryname", "##CountryName")],
    );
    rejected_by(&r, R38, "F.4");
}

#[test]
fn comments_are_rejected() {
    // A comment edit: ABAP-FIX-038 makes none.
    let src = "* lv_name = ls_struc-countryname.\nlv_x = 1.\n";
    let r = run(R38, src, |s: &Step| {
        vec![Edit::comment(
            R38,
            CommentEdit {
                token: ix(find(s, "lv_x", 0)),
                position: TriviaPosition::Leading,
                index: 0,
                change: CommentChange::Text("* lv_name = ls_struc-CountryName.".into()),
            },
        )]
    });
    rejected(&r, R38);
}

#[test]
fn verbatim_regions_are_rejected() {
    let src = "EXEC SQL.\n  SELECT countryname FROM i_countrytext\nENDEXEC.\n";
    let r = run(R38, src, |s: &Step| {
        let i = (0..s.tokens().len())
            .find(|&i| s.tokens()[i].kind == origami_abap::kinds::OPAQUE)
            .expect("a verbatim region");
        let to = s
            .token_text(ix(i))
            .replace("i_countrytext", "I_CountryText");
        vec![edit(R38, i, i..i + 1, vec![new(&to, s.tokens()[i].glued)])]
    });
    rejected_by(&r, R38, "F.5");
}
