//! The checks of the warning rules ABAP-FIX-043 and 044 against
//! docs/REWRITES.md, through the real pipeline (`rewrite_and_warn`): a
//! test-only warning rule reports hand-built findings under the rule's ID,
//! and the registered check must confirm every finding of the
//! specification and withdraw every other (W005, with the number of the
//! failed condition). The rules do not exist yet.

mod common;

use common::{find, ix, warn};
use origami_fix::{Finding, Rewritten, Step};
use origami_syntax::Code;

const R43: &str = "ABAP-FIX-043";
const R44: &str = "ABAP-FIX-044";

/// A finding of `rule` at the `nth` token whose text is `at`.
fn finding(
    step: &Step,
    rule: &'static str,
    at: &str,
    nth: usize,
    name: &str,
    message: &str,
) -> Finding {
    Finding {
        rule,
        token: ix(find(step, at, nth)),
        name: name.into(),
        message: message.into(),
    }
}

/// Every finding confirmed, by name in source order; nothing withdrawn.
fn reported(r: &Rewritten, names: &[&str]) {
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert_eq!(r.text, None, "a warning rule changes nothing");
    let got: Vec<&str> = r.findings.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(got, names);
}

/// The one finding withdrawn as W005 by check `condition` (`"043.6"`),
/// with `what` in the reason.
fn withdrawn(r: &Rewritten, rule: &str, condition: &str, what: &str) {
    assert!(r.findings.is_empty(), "confirmed: {:?}", r.findings);
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    let head = format!("Warning of {rule} withdrawn: failed check {condition} (");
    assert!(d.message.starts_with(&head), "{}", d.message);
    assert!(d.message.contains(what), "not for {what:?}: {}", d.message);
}

// ---- ABAP-FIX-043 -------------------------------------------------------------

/// The signature of the specification's examples.
const GET: &str = "    METHODS get IMPORTING iv_id TYPE i iv_mode TYPE c OPTIONAL \
                   EXPORTING es_data TYPE ty_data CHANGING ct_log TYPE ty_log.\n";

/// A local class `lcl` whose public section holds `definition` and whose
/// implementation holds `METHOD get.` with `body`.
fn class(definition: &str, body: &str) -> String {
    format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{definition}ENDCLASS.\n\
         CLASS lcl IMPLEMENTATION.\n  METHOD get.\n{body}  ENDMETHOD.\nENDCLASS.\n"
    )
}

fn message43(name: &str, verb: &str) -> String {
    format!("ABAP-FIX-043: parameter `{name}` {verb} in method `GET`")
}

/// One finding of 043 for the parameter written `param` (its first
/// token), with the message for `verb`.
fn one43(src: &str, param: &'static str, verb: &'static str) -> Rewritten {
    let name = param.trim_start_matches('!').to_ascii_uppercase();
    warn(R43, src, move |step| {
        vec![finding(step, R43, param, 0, &name, &message43(&name, verb))]
    })
}

const NEVER: &str = "is never used";
const CHANGED: &str = "is never used or changed";
const ASSIGNED: &str = "is never assigned or cleared";

#[test]
fn w006_the_examples_of_the_specification() {
    let src = class(GET, "    es_data = read( iv_id ).\n");
    let r = warn(R43, &src, |step| {
        vec![
            finding(
                step,
                R43,
                "iv_mode",
                0,
                "IV_MODE",
                &message43("IV_MODE", NEVER),
            ),
            finding(
                step,
                R43,
                "ct_log",
                0,
                "CT_LOG",
                &message43("CT_LOG", CHANGED),
            ),
        ]
    });
    reported(&r, &["IV_MODE", "CT_LOG"]);
    assert!(r.findings.iter().all(|f| f.code == Code::W006));
    assert_eq!(
        r.findings[0].message,
        "ABAP-FIX-043: parameter `IV_MODE` is never used in method `GET`"
    );
    // The token of the name in the declaration.
    let at = src.find("iv_mode").unwrap() as u32;
    assert_eq!(r.findings[0].range, at..at + 7);
}

#[test]
fn w006_for_an_exporting_parameter_not_passed_by_value() {
    let src = class(GET, "    ct_log = iv_id + iv_mode.\n");
    reported(&one43(&src, "es_data", ASSIGNED), &["ES_DATA"]);
    let def = "    METHODS get EXPORTING REFERENCE(es_ref) TYPE i.\n";
    reported(
        &one43(&class(def, "    WRITE 1.\n"), "es_ref", ASSIGNED),
        &["ES_REF"],
    );
}

#[test]
fn w006_in_every_form_of_declaration_the_pattern_takes() {
    // A chain of `CLASS-METHODS`, `!`, `VALUE( )` in `IMPORTING`, `DEFAULT`,
    // `OPTIONAL`, `PREFERRED PARAMETER`, `RAISING`.
    let def = "    CLASS-METHODS: other IMPORTING ix TYPE i,\n      \
               get IMPORTING VALUE(iv_a) TYPE i DEFAULT 1 !iv_b TYPE string OPTIONAL \
               PREFERRED PARAMETER iv_a CHANGING ct_c LIKE sy-tabix RAISING cx_static_check.\n";
    let src = class(def, "    WRITE 1.\n");
    let r = warn(R43, &src, |step| {
        vec![
            finding(step, R43, "iv_a", 0, "IV_A", &message43("IV_A", NEVER)),
            finding(step, R43, "!iv_b", 0, "IV_B", &message43("IV_B", NEVER)),
            finding(step, R43, "ct_c", 0, "CT_C", &message43("CT_C", CHANGED)),
        ]
    });
    reported(&r, &["IV_A", "IV_B", "CT_C"]);
}

#[test]
fn w006_where_only_comments_or_other_names_hold_the_name() {
    // Comments never mention a name, ABAP Cleaner's TODO comment included;
    // `iv_mode2` and `xiv_mode` are other names.
    let body = "    \" TODO: parameter IV_MODE is never used (ABAP cleaner)\n    \
                es_data = read( iv_id ). \" iv_mode\n* iv_mode\n    \
                ct_log = iv_mode2 + xiv_mode.\n";
    reported(&one43(&class(GET, body), "iv_mode", NEVER), &["IV_MODE"]);
}

#[test]
fn w006_where_the_body_holds_declarations_and_an_executable_statement() {
    let body = "    DATA lv TYPE i.\n    ASSERT 1 = 1.\n    CLEAR lv.\n";
    reported(&one43(&class(GET, body), "iv_mode", NEVER), &["IV_MODE"]);
}

#[test]
fn w006_next_to_brackets_that_are_no_dynamic_specification() {
    // `m( a )`, an offset and length, a text symbol, an inline declaration
    // and `VALUE( )` in a declaration.
    let body = "    DATA(lv_x) = lv_y+2(3).\n    WRITE 'Total'(001).\n    \
                lo->m( lv_x ).\n    lv_z = lv_y(2).\n";
    reported(&one43(&class(GET, body), "iv_mode", NEVER), &["IV_MODE"]);
}

#[test]
fn w006_withdrawn_without_its_implementation_043_1() {
    // No `METHOD other` in the implementation.
    let def = format!("{GET}    METHODS other IMPORTING ix TYPE i.\n");
    let src = class(&def, "    WRITE 1.\n");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "ix",
            0,
            "IX",
            "ABAP-FIX-043: parameter `IX` is never used in method `OTHER`",
        )]
    });
    withdrawn(&r, R43, "043.1", "0 implementations");
    // The implementation stands in another class.
    let src = format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{GET}ENDCLASS.\n\
         CLASS lcl2 DEFINITION.\nENDCLASS.\n\
         CLASS lcl2 IMPLEMENTATION.\n  METHOD get.\n    WRITE 1.\n  ENDMETHOD.\nENDCLASS.\n"
    );
    withdrawn(
        &one43(&src, "iv_mode", NEVER),
        R43,
        "043.1",
        "0 implementations",
    );
    // Two implementations.
    let src = format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{GET}ENDCLASS.\n\
         CLASS lcl IMPLEMENTATION.\n  METHOD get.\n    WRITE 1.\n  ENDMETHOD.\n\
         METHOD get.\n    WRITE 1.\n  ENDMETHOD.\nENDCLASS.\n"
    );
    withdrawn(
        &one43(&src, "iv_mode", NEVER),
        R43,
        "043.1",
        "2 implementations",
    );
    // A pragma in `CLASS lcl IMPLEMENTATION`: not the statement E5 reads.
    let src =
        class(GET, "    WRITE 1.\n").replace("lcl IMPLEMENTATION.", "lcl IMPLEMENTATION ##X.");
    withdrawn(
        &one43(&src, "iv_mode", NEVER),
        R43,
        "043.1",
        "lies in no block",
    );
}

#[test]
fn w006_withdrawn_without_a_declaration_in_a_class_043_2() {
    // The token of a `DATA` statement.
    let src = class(GET, "    DATA lv_unused TYPE i.\n    WRITE 1.\n");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "lv_unused",
            0,
            "LV_UNUSED",
            &message43("LV_UNUSED", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.2", "no `METHODS`");
    // The lead word of the declaration.
    let r = warn(R43, &class(GET, "    WRITE 1.\n"), |step| {
        vec![finding(
            step,
            R43,
            "METHODS",
            0,
            "METHODS",
            &message43("METHODS", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.2", "no element");
    // An interface method: the declaration stands in an interface.
    let src = "INTERFACE lif.\n  METHODS get IMPORTING iv_mode TYPE i.\nENDINTERFACE.\n\
               CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES lif.\nENDCLASS.\n\
               CLASS lcl IMPLEMENTATION.\n  METHOD lif~get.\n    WRITE 1.\n  ENDMETHOD.\nENDCLASS.\n";
    withdrawn(
        &one43(src, "iv_mode", NEVER),
        R43,
        "043.2",
        "CLASS c DEFINITION",
    );
    // The method declared twice.
    let src = class(&format!("{GET}{GET}"), "    WRITE 1.\n");
    withdrawn(&one43(&src, "iv_mode", NEVER), R43, "043.2", "2 times");
    // A redefinition.
    let src = class("    METHODS get REDEFINITION.\n", "    WRITE 1.\n").replace(
        "lcl DEFINITION.",
        "lcl DEFINITION INHERITING FROM lcl_super.",
    );
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "get",
            0,
            "GET",
            &message43("GET", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.2", "REDEFINITION");
    // An event handler.
    let def = "    METHODS get FOR EVENT changed OF lcl_model IMPORTING sender iv_mode.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "iv_mode", NEVER),
        R43,
        "043.2",
        "FOR EVENT",
    );
}

#[test]
fn w006_withdrawn_for_a_token_that_is_no_parameter_043_3() {
    // A parameter named `type`.
    let def = "    METHODS get IMPORTING type TYPE string iv_mode TYPE i.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "iv_mode", NEVER),
        R43,
        "043.3",
        "named `type` or `like`",
    );
    let def = "    METHODS get IMPORTING iv_mode TYPE i like LIKE sy-tabix.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "iv_mode", NEVER),
        R43,
        "043.3",
        "named `type` or `like`",
    );
    // The method's name and a type.
    let src = class(GET, "    WRITE 1.\n");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "get",
            0,
            "GET",
            &message43("GET", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.3", "outside the parameters");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "ty_data",
            0,
            "TY_DATA",
            &message43("TY_DATA", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.3", "no parameter name");
    // A RAP handler: E5 knows no signature.
    let def = "    METHODS get FOR VALIDATE ON SAVE IMPORTING iv_mode TYPE i.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "iv_mode", NEVER),
        R43,
        "043.3",
        "E5 knows no signature",
    );
    // Behind `EXCEPTIONS` no parameter stands.
    let def = "    METHODS get IMPORTING iv_id TYPE i EXCEPTIONS iv_mode TYPE i.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "iv_mode", NEVER),
        R43,
        "043.3",
        "outside the parameters",
    );
}

#[test]
fn w006_withdrawn_for_returning_and_exporting_by_value_043_4() {
    let def = "    METHODS get RETURNING VALUE(rv_x) TYPE i.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "rv_x", ASSIGNED),
        R43,
        "043.4",
        "Returning",
    );
    let def = "    METHODS get EXPORTING VALUE(ev_x) TYPE i.\n";
    withdrawn(
        &one43(&class(def, "    WRITE 1.\n"), "ev_x", ASSIGNED),
        R43,
        "043.4",
        "by value",
    );
}

#[test]
fn w006_withdrawn_where_the_declaration_is_marked_as_needed_043_5() {
    let body = "    WRITE 1.\n";
    let def = "    METHODS get IMPORTING iv_id TYPE i\n      iv_mode TYPE c ##NEEDED.\n";
    withdrawn(
        &one43(&class(def, body), "iv_mode", NEVER),
        R43,
        "043.5",
        "##NEEDED",
    );
    let def = "    METHODS get IMPORTING iv_mode TYPE c ##needed.\n";
    withdrawn(
        &one43(&class(def, body), "iv_mode", NEVER),
        R43,
        "043.5",
        "##needed",
    );
    let def = "    METHODS get IMPORTING iv_mode TYPE c. \"#ec needed\n";
    withdrawn(
        &one43(&class(def, body), "iv_mode", NEVER),
        R43,
        "043.5",
        "#EC NEEDED",
    );
    // The pragmas in front of the chain's colon count for each element.
    let def =
        "    ##NEEDED METHODS: other IMPORTING ix TYPE i,\n      get IMPORTING iv_mode TYPE c.\n";
    withdrawn(
        &one43(&class(def, body), "iv_mode", NEVER),
        R43,
        "043.5",
        "##NEEDED",
    );
    // A comment attached to the colon.
    let def = "    METHODS: \"#EC NEEDED\n      get IMPORTING iv_mode TYPE c.\n";
    withdrawn(
        &one43(&class(def, body), "iv_mode", NEVER),
        R43,
        "043.5",
        "#EC NEEDED",
    );
    // A marking of another element does not count.
    let def =
        "    METHODS: other IMPORTING ix TYPE i ##NEEDED,\n      get IMPORTING iv_mode TYPE c.\n";
    reported(&one43(&class(def, body), "iv_mode", NEVER), &["IV_MODE"]);
}

/// 043.6 for `body` in `METHOD get`, with `what` in the reason.
fn not_analysable(prefix: &str, body: &str, what: &str) {
    let src = format!("{prefix}{}", class(GET, body));
    withdrawn(&one43(&src, "iv_mode", NEVER), R43, "043.6", what);
}

#[test]
fn w006_withdrawn_where_the_method_is_not_analysable_043_6() {
    // 2: a statement origami does not recognize; a macro call.
    not_analysable("", "    frobnicate the widget.\n", "condition 2");
    not_analysable(
        "DEFINE mac.\n  WRITE &1.\nEND-OF-DEFINITION.\n",
        "    mac 1.\n",
        "condition 2",
    );
    // `EXEC SQL` is not recognized (condition 2) and holds a verbatim region.
    not_analysable(
        "",
        "    EXEC SQL.\n      SELECT 1 FROM dual\n    ENDEXEC.\n",
        "condition 2",
    );
    // 3: a statement that starts with a macro's name, though the grammar
    // recognizes it. A macro body in the body is a verbatim region, but its
    // `DEFINE` is not recognized first (condition 2).
    not_analysable(
        "DEFINE clear.\n  WRITE &1.\nEND-OF-DEFINITION.\n",
        "    clear lv_x.\n",
        "condition 3",
    );
    not_analysable(
        "",
        "    DEFINE local.\n      WRITE &1.\n    END-OF-DEFINITION.\n    WRITE 1.\n",
        "condition 2",
    );
    // 4: an include, a test seam, an enhancement, `ASSIGN … INCREMENT`.
    not_analysable("", "    INCLUDE zinclude.\n", "condition 4");
    not_analysable(
        "",
        "    TEST-SEAM s1.\n      WRITE 1.\n    END-TEST-SEAM.\n",
        "condition 4",
    );
    not_analysable("", "    ENHANCEMENT-POINT ep SPOTS es.\n", "condition 4");
    not_analysable(
        "",
        "    ASSIGN lv_x INCREMENT 1 TO <fs> RANGE lv_y.\n",
        "condition 4",
    );
    // 5: dynamic specifications.
    for dynamic in [
        "    ASSIGN (lv_name) TO <fs>.\n",
        "    ASSIGN ('ES_DATA') TO FIELD-SYMBOL(<ls>).\n",
        "    lv_x = lo->(lv_attr).\n",
        "    CALL METHOD (lv_class)=>(lv_meth).\n",
        "    SELECT * FROM t WHERE (lv_cond) INTO TABLE @lt.\n",
    ] {
        not_analysable("", dynamic, "condition 5");
    }
}

#[test]
fn w006_withdrawn_for_an_empty_method_043_7() {
    let body = "    \" TODO: parameter IV_ID is never used (ABAP cleaner)\n";
    withdrawn(
        &one43(&class(GET, body), "iv_mode", NEVER),
        R43,
        "043.7",
        "no executable",
    );
    let body = "    DATA lv TYPE i.\n    CONSTANTS lc TYPE i VALUE 1.\n    ASSERT 1 = 1.\n    \
                BREAK-POINT.\n    FIELD-SYMBOLS <fs> TYPE any.\n";
    withdrawn(
        &one43(&class(GET, body), "iv_mode", NEVER),
        R43,
        "043.7",
        "no executable",
    );
}

#[test]
fn w006_withdrawn_where_the_body_mentions_the_name_043_8() {
    for body in [
        "    IF iv_mode IS SUPPLIED.\n    ENDIF.\n",
        "    WRITE '@KERNEL iv_mode.set(1);'.\n",
        "    WRITE |id: { iv_mode }|.\n",
        "    WRITE `IV_MODE`.\n",
        "    WRITE ls_s-iv_mode.\n",
        "    m( iv_mode = 1 ).\n",
        "    SELECT * FROM t WHERE a = @iv_mode INTO TABLE @lt.\n",
        "    WRITE lv_x+iv_mode.\n",
        "    WRITE |{ IV_MODE }|.\n",
    ] {
        let r = one43(&class(GET, body), "iv_mode", NEVER);
        withdrawn(&r, R43, "043.8", "mentions `iv_mode`");
    }
}

#[test]
fn w006_withdrawn_for_a_wrong_name_or_message() {
    let src = class(GET, "    es_data = read( iv_id ).\n");
    // `CHANGING` has its own message.
    withdrawn(
        &one43(&src, "ct_log", NEVER),
        R43,
        "043.finding",
        "is never used or changed",
    );
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "iv_mode",
            0,
            "iv_mode",
            &message43("IV_MODE", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.finding", "must name `IV_MODE`");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "iv_mode",
            0,
            "IV_MODE",
            "ABAP-FIX-043: parameter `IV_MODE` is never used in method `get`",
        )]
    });
    withdrawn(&r, R43, "043.finding", "in method `GET`");
}

// ---- ABAP-FIX-044 -------------------------------------------------------------

fn form(body: &str) -> String {
    format!("FORM f.\n{body}ENDFORM.\n")
}

fn message44(what: &str, name: &str) -> String {
    format!("ABAP-FIX-044: {what} `{name}` is never used")
}

/// One finding of 044 for the `nth` token `at`, a `what`.
fn one44(src: &str, at: &'static str, nth: usize, what: &'static str) -> Rewritten {
    let name = at.to_ascii_uppercase();
    warn(R44, src, move |step| {
        vec![finding(step, R44, at, nth, &name, &message44(what, &name))]
    })
}

#[test]
fn w007_the_examples_of_the_specification() {
    let body = "    DATA lv_count TYPE i.\n    CONSTANTS lc_max TYPE i VALUE 10.\n    \
                FIELD-SYMBOLS <ls_line> TYPE ty_line.\n    DATA: BEGIN OF ls_pair,\n            \
                a TYPE i,\n          END OF ls_pair.\n    STATICS sv_calls TYPE i.\n    WRITE 1.\n";
    let src = class("    METHODS get.\n", body);
    let r = warn(R44, &src, |step| {
        vec![
            finding(
                step,
                R44,
                "lv_count",
                0,
                "LV_COUNT",
                &message44("variable", "LV_COUNT"),
            ),
            finding(
                step,
                R44,
                "lc_max",
                0,
                "LC_MAX",
                &message44("constant", "LC_MAX"),
            ),
            finding(
                step,
                R44,
                "<ls_line>",
                0,
                "<LS_LINE>",
                &message44("field symbol", "<LS_LINE>"),
            ),
            finding(
                step,
                R44,
                "ls_pair",
                0,
                "LS_PAIR",
                &message44("variable", "LS_PAIR"),
            ),
            finding(
                step,
                R44,
                "sv_calls",
                0,
                "SV_CALLS",
                &message44("static variable", "SV_CALLS"),
            ),
        ]
    });
    reported(
        &r,
        &["LV_COUNT", "LC_MAX", "<LS_LINE>", "LS_PAIR", "SV_CALLS"],
    );
    assert!(r.findings.iter().all(|f| f.code == Code::W007));
    assert_eq!(
        r.findings[0].message,
        "ABAP-FIX-044: variable `LV_COUNT` is never used"
    );
}

#[test]
fn w007_in_forms_function_modules_and_blocks() {
    reported(
        &one44(
            &form("DATA lv_x TYPE i.\nWRITE 1.\n"),
            "lv_x",
            0,
            "variable",
        ),
        &["LV_X"],
    );
    let src = "FUNCTION z_f.\n  DATA lv_x TYPE i.\nENDFUNCTION.\n";
    reported(&one44(src, "lv_x", 0, "variable"), &["LV_X"]);
    // In a block of the body; the method of an interface; a method without
    // a declaration in the file.
    let src = form("IF 1 = 1.\n  DATA lv_x TYPE i.\nENDIF.\n");
    reported(&one44(&src, "lv_x", 0, "variable"), &["LV_X"]);
    let src = "CLASS lcl IMPLEMENTATION.\n  METHOD lif~get.\n    DATA lv_x TYPE i.\n  ENDMETHOD.\nENDCLASS.\n";
    reported(&one44(src, "lv_x", 0, "variable"), &["LV_X"]);
}

#[test]
fn w007_for_chains_groups_and_comments() {
    // Another element of the chain is used, or marked as needed.
    let src =
        form("DATA: lv_a TYPE i,\n      lv_b TYPE i,\n      lv_c TYPE i ##NEEDED.\nWRITE lv_a.\n");
    reported(&one44(&src, "lv_b", 0, "variable"), &["LV_B"]);
    // A group over three statements: its `END OF` is no mention.
    let src = form("DATA BEGIN OF ls_g.\nDATA a TYPE i.\nDATA END OF ls_g.\nWRITE 1.\n");
    reported(&one44(&src, "ls_g", 0, "variable"), &["LS_G"]);
    // Nested groups.
    let src = form(
        "DATA: BEGIN OF ls_g,\n        BEGIN OF inner,\n          a TYPE i,\n        END OF inner,\n      END OF ls_g.\n",
    );
    reported(&one44(&src, "ls_g", 0, "variable"), &["LS_G"]);
    // Comments never mention a name.
    let src = form(
        "DATA lv_x TYPE i. \" lv_x\n* lv_x = 1.\n\" TODO: variable is never used (ABAP cleaner)\nWRITE 1.\n",
    );
    reported(&one44(&src, "lv_x", 0, "variable"), &["LV_X"]);
}

#[test]
fn w007_withdrawn_outside_an_analysable_procedure_044_1() {
    // Global data, an event block, an attribute.
    let src = "REPORT z.\nDATA gv_x TYPE i.\nSTART-OF-SELECTION.\n  DATA gv_y TYPE i.\n";
    withdrawn(
        &one44(src, "gv_x", 0, "variable"),
        R44,
        "044.1",
        "no `METHOD`",
    );
    withdrawn(
        &one44(src, "gv_y", 0, "variable"),
        R44,
        "044.1",
        "no `METHOD`",
    );
    let src = class(
        "    DATA mv_x TYPE i.\n    METHODS get.\n",
        "    WRITE 1.\n",
    );
    withdrawn(
        &one44(&src, "mv_x", 0, "variable"),
        R44,
        "044.1",
        "no `METHOD`",
    );
    // A FORM's parameter stands in its opener, not in its body.
    let src = "FORM f USING pv_x TYPE i.\n  WRITE 1.\nENDFORM.\n";
    withdrawn(
        &one44(src, "pv_x", 0, "variable"),
        R44,
        "044.1",
        "no `METHOD`",
    );
    // Not analysable: the opener is not plain; a dynamic specification.
    let src = "CLASS lcl IMPLEMENTATION.\n  METHOD get ##X.\n    DATA lv_x TYPE i.\n  ENDMETHOD.\nENDCLASS.\n";
    withdrawn(
        &one44(src, "lv_x", 0, "variable"),
        R44,
        "044.1",
        "condition 1",
    );
    let src = "FUNCTION z_f ##X.\n  DATA lv_x TYPE i.\nENDFUNCTION.\n";
    withdrawn(
        &one44(src, "lv_x", 0, "variable"),
        R44,
        "044.1",
        "condition 1",
    );
    let src = form("DATA lv_x TYPE i.\nASSIGN (lv_name) TO <fs>.\n");
    withdrawn(
        &one44(&src, "lv_x", 0, "variable"),
        R44,
        "044.1",
        "condition 5",
    );
}

#[test]
fn w007_withdrawn_for_a_token_that_is_no_local_declaration_044_2() {
    let src = form(
        "TYPES ty_x TYPE i.\nRANGES lr_x FOR sy-tabix.\nDATA(lv_inline) = 1.\n\
         DATA: BEGIN OF ls_p,\n        comp TYPE i,\n      END OF ls_p.\n\
         DATA BEGIN OF COMMON PART c1.\nDATA lv_c TYPE i.\nDATA END OF COMMON PART c1.\n\
         DATA lv_t TYPE i.\n",
    );
    for (at, nth, what) in [
        ("ty_x", 0, "Types"),
        ("lr_x", 0, "Ranges"),
        ("lv_inline", 0, "InlineData"),
        ("comp", 0, "no local declaration"),
        ("ls_p", 1, "no local declaration"),
        ("COMMON", 0, "COMMON PART"),
        ("i", 2, "no local declaration"),
    ] {
        let r = one44(&src, at, nth, "variable");
        withdrawn(&r, R44, "044.2", what);
    }
}

#[test]
fn w007_withdrawn_for_a_name_declared_twice_044_3() {
    let src = form("IF 1 = 1.\n  DATA lv_x TYPE i.\nELSE.\n  DATA lv_x TYPE string.\nENDIF.\n");
    withdrawn(
        &one44(&src, "lv_x", 0, "variable"),
        R44,
        "044.3",
        "declares the name as well",
    );
    let src = "FORM f USING lv_x TYPE i.\n  DATA lv_x TYPE i.\nENDFORM.\n";
    withdrawn(
        &one44(src, "lv_x", 1, "variable"),
        R44,
        "044.3",
        "Parameter",
    );
}

#[test]
fn w007_withdrawn_where_the_declaration_is_marked_as_needed_044_4() {
    for (src, what) in [
        (form("DATA lv_x TYPE abap_bool ##NEEDED.\n"), "##NEEDED"),
        (form("DATA lv_x TYPE i. \"#EC NEEDED\n"), "#EC NEEDED"),
        // A comment attached to the chain's colon counts for each element.
        (
            form("DATA: \"#EC NEEDED\n      lv_y TYPE i,\n      lv_x TYPE i.\n"),
            "#EC NEEDED",
        ),
        // A marking of any element of a group's extent counts.
        (
            form("DATA BEGIN OF lv_x.\nDATA a TYPE i ##NEEDED.\nDATA END OF lv_x.\n"),
            "##NEEDED",
        ),
        (
            form("DATA: BEGIN OF lv_x,\n        a TYPE i, \"#EC NEEDED\n      END OF lv_x.\n"),
            "#EC NEEDED",
        ),
        (
            form("DATA BEGIN OF lv_x.\nDATA a TYPE i.\nDATA END OF lv_x. \"#EC NEEDED\n"),
            "#EC NEEDED",
        ),
    ] {
        withdrawn(&one44(&src, "lv_x", 0, "variable"), R44, "044.4", what);
    }
}

#[test]
fn w007_withdrawn_where_another_token_mentions_the_name_044_5() {
    for body in [
        "DATA lv_x TYPE i.\nlv_x = 1.\n",
        "DATA lv_x TYPE i.\nCLEAR lv_x.\n",
        "DATA lv_x TYPE string.\nWRITE '@KERNEL lv_x.set(\"x\");'.\n",
        "DATA lv_x TYPE i.\nWRITE |{ lv_x }|.\n",
        "DATA lv_x TYPE i.\nDATA lv_y LIKE lv_x.\n",
        "DATA: lv_x TYPE i,\n      lv_y LIKE lv_x.\n",
        "DATA: BEGIN OF lv_x,\n        a TYPE i,\n      END OF lv_x.\nWRITE lv_x-a.\n",
        "DATA lv_x TYPE i.\nm( lv_x = 1 ).\n",
    ] {
        let r = one44(&form(body), "lv_x", 0, "variable");
        withdrawn(&r, R44, "044.5", "mentions `lv_x`");
    }
    let src = form("FIELD-SYMBOLS <ls_x> TYPE any.\nASSIGN lv_y TO <ls_x>.\n");
    withdrawn(
        &one44(&src, "<ls_x>", 0, "field symbol"),
        R44,
        "044.5",
        "mentions `<ls_x>`",
    );
}

#[test]
fn w007_withdrawn_for_a_wrong_name_or_message() {
    let src = form("CONSTANTS lc_x TYPE i VALUE 1.\nWRITE 1.\n");
    withdrawn(
        &one44(&src, "lc_x", 0, "variable"),
        R44,
        "044.finding",
        "constant `LC_X`",
    );
    let r = warn(R44, &src, |step| {
        vec![finding(
            step,
            R44,
            "lc_x",
            0,
            "lc_x",
            &message44("constant", "LC_X"),
        )]
    });
    withdrawn(&r, R44, "044.finding", "must name `LC_X`");
    reported(&one44(&src, "lc_x", 0, "constant"), &["LC_X"]);
}

#[test]
fn a_finding_of_one_rule_is_not_confirmed_by_the_other_check() {
    // A local variable is no parameter, a parameter no local declaration.
    let src = class(GET, "    DATA lv_x TYPE i.\n    WRITE 1.\n");
    let r = warn(R43, &src, |step| {
        vec![finding(
            step,
            R43,
            "lv_x",
            0,
            "LV_X",
            &message43("LV_X", NEVER),
        )]
    });
    withdrawn(&r, R43, "043.2", "");
    withdrawn(&one44(&src, "iv_mode", 0, "variable"), R44, "044.1", "");
}
