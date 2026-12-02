//! ABAP-FIX-043: warning for parameters a method never uses
//! (docs/REWRITES.md). A warning rule: it reports findings and changes
//! nothing.

use super::blocks::Blocks;
use super::e5::{Locals, MethodDeclaration, Param};
use super::terms::Terms;
use super::unused::Warnings;
use crate::{Finding, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::collections::HashMap;

const ID: &str = "ABAP-FIX-043";

/// The section words, in the order E5 numbers them.
const SECTIONS: [&str; 4] = ["IMPORTING", "EXPORTING", "CHANGING", "RETURNING"];

/// A candidate of condition 3: a word in front of `TYPE` or `LIKE`, or the
/// word inside `VALUE( )` or `REFERENCE( )` in front of it.
struct Candidate {
    token: usize,
    /// The index of the section ([`SECTIONS`]).
    section: usize,
}

pub fn findings(step: &Step) -> Vec<Finding> {
    let terms = Terms::new(step);
    let blocks = Blocks::new(step, &terms);
    let methods: Vec<usize> = (0..step.statements.len())
        .filter(|&k| blocks.lead(k) == Some("METHOD"))
        .collect();
    if methods.is_empty() {
        return Vec::new();
    }
    let locals = Locals::new(step, &terms, &blocks);
    let warnings = Warnings::new(step, &terms, &blocks);
    let implemented = implementations(step, &terms, &blocks, &methods);
    let mut out = Vec::new();
    for k in methods {
        let stmt = &step.statements[k];
        // 1. `METHOD m.` in `CLASS c IMPLEMENTATION.`, found by c and m
        if blocks.closer(k).is_none()
            || stmt.len() != 3
            || terms.kind(stmt.start) != WORD
            || terms.kind(stmt.start + 1) != WORD
            || terms.kind(stmt.start + 2) != PERIOD
        {
            continue;
        }
        let Some(key) = key_of(step, &terms, &blocks, k) else {
            continue;
        };
        if implemented.get(&key) != Some(&1) {
            continue;
        }
        // 2. its declaration, as E5 finds it; no event handler
        let Some(decl) = locals.method_declaration(k) else {
            continue;
        };
        let e = &decl.element;
        if e.clone().any(|i| {
            terms.free_is(i, "FOR")
                && i + 1 < e.end
                && terms.text(i + 1).eq_ignore_ascii_case("EVENT")
        }) {
            continue;
        }
        // 3, 4. the parameters in scope
        let candidates = parameters(step, &terms, &decl);
        if candidates.is_empty() {
            continue;
        }
        // 5. not marked as needed
        let Some((stmt_d, first)) = declaration_statement(step, &warnings, e) else {
            continue;
        };
        if warnings.marked_needed(&[stmt_d.start..first, e.start..e.end + 1]) {
            continue;
        }
        // 6, 7. analysable, not empty
        let body = warnings.body(k);
        if !body.analysable || body.empty {
            continue;
        }
        // 8. no mention
        let method = terms.text(stmt.start + 1).to_ascii_uppercase();
        for c in candidates {
            let name = terms.text(c.token);
            let name = name.strip_prefix('!').unwrap_or(name);
            if body.mentions(name, None) {
                continue;
            }
            let name = name.to_ascii_uppercase();
            let what = match c.section {
                0 => "never used",
                2 => "never used or changed",
                _ => "never assigned or cleared",
            };
            out.push(Finding {
                rule: ID,
                token: TokenIndex(c.token as u32),
                message: format!("{ID}: parameter `{name}` is {what} in method `{method}`"),
                name,
            });
        }
    }
    out
}

/// The statement of the declaration element `e`, and the first token of its
/// first element.
fn declaration_statement(
    step: &Step,
    warnings: &Warnings,
    e: &std::ops::Range<usize>,
) -> Option<(std::ops::Range<usize>, usize)> {
    let k = step.statement_of(TokenIndex(e.start as u32))?;
    let first = warnings.first_element(k)?;
    (e.end < step.statements[k].end).then(|| (step.statements[k].clone(), first))
}

/// The class and method of the implementation `k`, lower case: its name
/// and the name of the `CLASS c IMPLEMENTATION` it lies in, whose
/// pragmas are not looked at here.
fn key_of(step: &Step, terms: &Terms, blocks: &Blocks, k: usize) -> Option<(String, String)> {
    let class = blocks.parent(k)?;
    let c: Vec<usize> = step.statements[class]
        .clone()
        .filter(|&i| terms.kind(i) != PRAGMA)
        .collect();
    if blocks.lead(class) != Some("CLASS")
        || c.len() < 3
        || terms.kind(c[1]) != WORD
        || !terms.text(c[2]).eq_ignore_ascii_case("IMPLEMENTATION")
    {
        return None;
    }
    let name: String = step.statements[k]
        .clone()
        .filter(|&i| terms.kind(i) != PRAGMA && terms.kind(i) != PERIOD)
        .skip(1)
        .map(|i| terms.text(i).to_ascii_lowercase())
        .collect();
    Some((terms.text(c[1]).to_ascii_lowercase(), name))
}

/// How many implementations of each method the blocks of each `CLASS c
/// IMPLEMENTATION` hold, by class and method.
fn implementations(
    step: &Step,
    terms: &Terms,
    blocks: &Blocks,
    methods: &[usize],
) -> HashMap<(String, String), usize> {
    let mut found = HashMap::new();
    for &k in methods {
        if let Some(key) = key_of(step, terms, blocks, k) {
            *found.entry(key).or_insert(0) += 1;
        }
    }
    found
}

/// The parameters of condition 3 that condition 4 leaves, which E5 reads
/// in the same section and the same way. Empty when the signature is
/// ambiguous.
fn parameters(step: &Step, terms: &Terms, decl: &MethodDeclaration) -> Vec<Candidate> {
    let _ = step;
    let e = &decl.element;
    let end = (e.start..e.end)
        .find(|&i| terms.free_is(i, "RAISING") || terms.free_is(i, "EXCEPTIONS"))
        .unwrap_or(e.end);
    let type_or_like = |i: usize| {
        terms.kind(i) == WORD
            && (terms.text(i).eq_ignore_ascii_case("TYPE")
                || terms.text(i).eq_ignore_ascii_case("LIKE"))
    };
    // no two words TYPE or LIKE in a row, pragmas apart
    for i in (e.start..end).filter(|&i| type_or_like(i)) {
        if let Some(next) = (i + 1..end).find(|&j| terms.kind(j) != PRAGMA)
            && type_or_like(next)
        {
            return Vec::new();
        }
    }
    let mut candidates: HashMap<usize, Option<usize>> = HashMap::new();
    for j in e.start + 1..end {
        if !(terms.free_is(j, "TYPE") || terms.free_is(j, "LIKE")) {
            continue;
        }
        let before = j - 1;
        if terms.kind(before) == WORD && before > e.start {
            candidates.insert(before, None);
        } else if terms.kind(before) == RPAREN
            && before >= e.start + 4
            && terms.kind(before - 1) == WORD
            && terms.kind(before - 2) == LPAREN
            && terms.glued(before - 2)
            && terms.kind(before - 3) == WORD
            && (terms.text(before - 3).eq_ignore_ascii_case("VALUE")
                || terms.text(before - 3).eq_ignore_ascii_case("REFERENCE"))
        {
            candidates.insert(before - 1, Some(before - 3));
        }
    }
    let read: HashMap<usize, &Param> = decl.params.iter().map(|p| (p.token, p)).collect();
    let mut section = None;
    let mut out = Vec::new();
    for i in e.start..end {
        if let Some(s) = SECTIONS.iter().position(|w| terms.free_is(i, w))
            && !candidates.contains_key(&i)
        {
            section = Some(s);
        }
        let Some(&wrapper) = candidates.get(&i) else {
            continue;
        };
        let token = i;
        let Some(section) = section else { continue };
        // 4. in scope
        let value = wrapper.is_some_and(|w| terms.text(w).eq_ignore_ascii_case("VALUE"));
        if !(section == 0 || section == 2 || (section == 1 && !value)) {
            continue;
        }
        // E5 reads the same
        if !read
            .get(&token)
            .is_some_and(|p| p.section == section && p.wrapper.is_some() == wrapper.is_some())
        {
            continue;
        }
        out.push(Candidate { token, section });
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::rules::testing::{warns, warns_not};

    const ID: &str = "ABAP-FIX-043";

    const DEF: &str = "METHODS get IMPORTING iv_id TYPE i iv_mode TYPE c OPTIONAL EXPORTING es_data TYPE ty_data CHANGING ct_log TYPE ty_log.";

    /// The method `get`, declared by `def`, with `body`, in a class that the
    /// file defines.
    fn class_of(def: &str, body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn message(name: &str, what: &str) -> String {
        format!("ABAP-FIX-043: parameter `{name}` is {what} in method `GET`")
    }

    fn found(body: &str, expected: &[&str]) {
        warns(ID, &class_of(DEF, body), expected);
    }

    fn silent(body: &str) {
        warns_not(ID, &class_of(DEF, body));
    }

    fn silent_with(def: &str, body: &str) {
        warns_not(ID, &class_of(def, body));
    }

    fn found_with(def: &str, body: &str, expected: &[&str]) {
        warns(ID, &class_of(def, body), expected);
    }

    #[test]
    fn the_example_of_the_specification() {
        found(
            "    es_data = read( iv_id ).\n",
            &[
                &message("IV_MODE", "never used"),
                &message("CT_LOG", "never used or changed"),
            ],
        );
    }

    #[test]
    fn the_three_sections_have_their_own_texts() {
        found(
            "    lv_x = 1.\n",
            &[
                &message("IV_ID", "never used"),
                &message("IV_MODE", "never used"),
                &message("ES_DATA", "never assigned or cleared"),
                &message("CT_LOG", "never used or changed"),
            ],
        );
    }

    #[test]
    fn the_names_are_in_upper_case_without_the_bang() {
        found_with(
            "METHODS get IMPORTING !iv_Id TYPE i.",
            "    lv_x = 1.\n",
            &[&message("IV_ID", "never used")],
        );
        warns(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS Do_It IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD do_it.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
            &["ABAP-FIX-043: parameter `IV_A` is never used in method `DO_IT`"],
        );
    }

    #[test]
    fn a_mention_is_a_use() {
        silent(
            "    IF iv_mode IS SUPPLIED.\n    ENDIF.\n    es_data = read( iv_id ).\n    ct_log = es_data.\n",
        );
        found(
            "    IF iv_mode IS SUPPLIED.\n    ENDIF.\n    es_data = read( iv_id ).\n",
            &[&message("CT_LOG", "never used or changed")],
        );
    }

    #[test]
    fn what_mentions_a_name() {
        for body in [
            "    lv_x = iv_id.\n",
            "    lv_x = !iv_id.\n",
            "    lv_x = iv_id-comp.\n",
            "    lv_x = lv_y+iv_id.\n",
            "    lv_x = 'IV_ID'.\n",
            "    lv_x = 'ä IV_ID ä'.\n",
            "    lv_x = |id: { iv_id }|.\n",
            "    lv_x = |id: IV_ID|.\n",
            "    lv_x = ls_s-iv_id.\n",
            "    lv_x = m( iv_id = 1 ).\n",
            "    WRITE '@KERNEL iv_id.set(1);'.\n",
        ] {
            let def = "METHODS get IMPORTING iv_id TYPE i.";
            silent_with(def, body);
        }
        // not a mention: another name that holds the text
        let def = "METHODS get IMPORTING iv_id TYPE i.";
        for body in [
            "    lv_x = iv_id2.\n",
            "    lv_x = xiv_id.\n",
            "    lv_x = iv_id_.\n",
        ] {
            found_with(def, body, &[&message("IV_ID", "never used")]);
        }
        // in a comment: not a mention
        found_with(
            def,
            "    lv_x = 1. \" iv_id\n    \" iv_id\n",
            &[&message("IV_ID", "never used")],
        );
    }

    #[test]
    fn value_and_reference_parameters() {
        let def = "METHODS get IMPORTING VALUE(iv_a) TYPE i REFERENCE(iv_b) TYPE i EXPORTING VALUE(ev_c) TYPE i REFERENCE(ev_d) TYPE i.";
        // an EXPORTING VALUE( ) parameter is out of scope, REFERENCE( ) not
        found_with(
            def,
            "    lv_x = 1.\n",
            &[
                &message("IV_A", "never used"),
                &message("IV_B", "never used"),
                &message("EV_D", "never assigned or cleared"),
            ],
        );
    }

    #[test]
    fn optional_parameters_are_in_scope() {
        found_with(
            "METHODS get IMPORTING iv_a TYPE i OPTIONAL iv_b TYPE i DEFAULT 1 iv_c LIKE iv_a PREFERRED PARAMETER iv_c.",
            "    lv_x = 1.\n",
            &[
                &message("IV_A", "never used"),
                &message("IV_B", "never used"),
                &message("IV_C", "never used"),
            ],
        );
    }

    #[test]
    fn returning_parameters_are_out_of_scope() {
        silent_with(
            "METHODS get RETURNING VALUE(rv_a) TYPE i.",
            "    lv_x = 1.\n",
        );
    }

    #[test]
    fn a_chain_of_declarations() {
        warns(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS: get IMPORTING iv_a TYPE i,\n      other IMPORTING iv_b TYPE i.\n    CLASS-METHODS stat IMPORTING iv_c TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\n  METHOD other.\n    lv_x = iv_b.\n  ENDMETHOD.\n  METHOD stat.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
            &[
                "ABAP-FIX-043: parameter `IV_A` is never used in method `GET`",
                "ABAP-FIX-043: parameter `IV_C` is never used in method `STAT`",
            ],
        );
    }

    #[test]
    fn the_body_of_the_method_only() {
        // a name in another method, in the definition or in a comment is no use
        warns(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\n    METHODS other IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\n  METHOD other.\n    lv_x = iv_a.\n  ENDMETHOD.\nENDCLASS.\n",
            &["ABAP-FIX-043: parameter `IV_A` is never used in method `GET`"],
        );
    }

    #[test]
    fn interface_methods_redefinitions_and_event_handlers_are_left() {
        let imp = |def: &str, name: &str| {
            format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD {name}.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        // an interface method
        warns_not(
            ID,
            "INTERFACE lif.\n  METHODS m IMPORTING iv_a TYPE i.\nENDINTERFACE.\nCLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES lif.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD lif~m.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        // an alias
        warns_not(ID, &imp("INTERFACES lif.\n    ALIASES m FOR lif~m.", "m"));
        // a redefinition
        warns_not(ID, &imp("METHODS get REDEFINITION.", "get"));
        // an event handler
        warns_not(
            ID,
            &imp("METHODS on_x FOR EVENT x OF lcl IMPORTING iv_a.", "on_x"),
        );
        warns_not(
            ID,
            &imp(
                "METHODS on_y FOR EVENT y OF lcl IMPORTING iv_a sender.",
                "on_y",
            ),
        );
        // a method without a declaration in the file
        warns_not(ID, &imp("METHODS other IMPORTING iv_a TYPE i.", "get"));
        // a handler of RAP, whose signature E5 does not know
        warns_not(
            ID,
            &imp(
                "METHODS validate FOR VALIDATE ON SAVE IMPORTING keys FOR travel~validate.",
                "validate",
            ),
        );
    }

    #[test]
    fn a_method_found_once_by_class_and_name() {
        // two implementations of the same name
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\n  METHOD get.\n    lv_x = 2.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        // two declarations of the same name
        silent_with(
            "METHODS get IMPORTING iv_a TYPE i.\n    METHODS get IMPORTING iv_b TYPE i.",
            "    lv_x = 1.\n",
        );
        // two definitions of the class
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl DEFINITION.\n  PUBLIC SECTION.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        // a deferred definition and the real one
        warns(
            ID,
            "CLASS lcl DEFINITION DEFERRED.\nCLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
            &[&message("IV_A", "never used")],
        );
        // an implementation in another class
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcx IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
    }

    #[test]
    fn a_pragma_in_an_opener_leaves_the_method() {
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get ##NEEDED.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION ##X.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
    }

    #[test]
    fn a_parameter_named_type_or_like_leaves_the_declaration() {
        silent_with(
            "METHODS get IMPORTING type TYPE string iv_a TYPE i.",
            "    lv_x = 1.\n",
        );
        silent_with(
            "METHODS get IMPORTING like TYPE string iv_a TYPE i.",
            "    lv_x = 1.\n",
        );
        // pragmas between the two words do not hide them
        silent_with(
            "METHODS get IMPORTING iv_a TYPE ##X like.",
            "    lv_x = 1.\n",
        );
    }

    #[test]
    fn what_follows_raising_and_exceptions_is_no_parameter() {
        found_with(
            "METHODS get IMPORTING iv_a TYPE i RAISING cx_x EXCEPTIONS foo TYPE i.",
            "    lv_x = 1.\n",
            &[&message("IV_A", "never used")],
        );
    }

    #[test]
    fn a_declaration_marked_as_needed_is_left() {
        silent_with(
            "METHODS get IMPORTING iv_a TYPE i ##NEEDED.",
            "    lv_x = 1.\n",
        );
        silent_with(
            "METHODS get ##NEEDED IMPORTING iv_a TYPE i iv_b TYPE i.",
            "    lv_x = 1.\n",
        );
        silent_with(
            "METHODS get IMPORTING iv_a TYPE i. \"#EC NEEDED",
            "    lv_x = 1.\n",
        );
        silent_with(
            "METHODS get IMPORTING iv_a TYPE i \"#ec needed\n      iv_b TYPE i.",
            "    lv_x = 1.\n",
        );
        // any other comment is none
        found_with(
            "METHODS get IMPORTING iv_a TYPE i. \"#EC NOTEXT",
            "    lv_x = 1.\n",
            &[&message("IV_A", "never used")],
        );
        // in a chain, the element and the tokens in front of the elements
        warns(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS: get IMPORTING iv_a TYPE i ##NEEDED,\n      other IMPORTING iv_b TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\n  METHOD other.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
            &["ABAP-FIX-043: parameter `IV_B` is never used in method `OTHER`"],
        );
        // the pragma in front of the colon counts for every element
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS ##NEEDED: get IMPORTING iv_a TYPE i,\n      other IMPORTING iv_b TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n  ENDMETHOD.\n  METHOD other.\n    lv_x = 1.\n  ENDMETHOD.\nENDCLASS.\n",
        );
    }

    /// A file with the macro `my_macro` and the method `get` with `body`.
    fn with_macro(body: &str) -> String {
        format!(
            "DEFINE my_macro.\n  WRITE &1.\nEND-OF-DEFINITION.\n{}",
            class_of(DEF, body)
        )
    }

    #[test]
    fn what_makes_a_method_not_analysable() {
        for body in [
            // a macro call
            "    my_macro lv_x.\n",
            // an include
            "    INCLUDE zinc.\n",
            // a test seam
            "    TEST-SEAM s.\n      lv_x = 1.\n    END-TEST-SEAM.\n",
            // an enhancement
            "    ENHANCEMENT-POINT ep SPOTS sp.\n",
            // a dynamic specification
            "    ASSIGN ('ES_DATA') TO FIELD-SYMBOL(<ls>).\n",
            "    ASSIGN (lv_name) TO FIELD-SYMBOL(<ls>).\n",
            "    CALL METHOD (lv_class)=>(lv_meth).\n",
            "    lv_x = lo->(lv_attr).\n",
            "    SELECT * FROM t INTO TABLE lt WHERE a IN ('A','B').\n",
            "    ASSIGN lv_a INCREMENT 1 TO <fs> CASTING.\n",
            // a statement origami does not recognize
            "    FOO BAR BAZ.\n",
        ] {
            warns_not(ID, &with_macro(body));
        }
        // the same file with a plain statement reports
        warns(
            ID,
            &with_macro("    lv_x = 1.\n"),
            &[
                &message("IV_ID", "never used"),
                &message("IV_MODE", "never used"),
                &message("ES_DATA", "never assigned or cleared"),
                &message("CT_LOG", "never used or changed"),
            ],
        );
    }

    #[test]
    fn calls_and_brackets_with_blanks_are_no_dynamic_specification() {
        found(
            "    lv_x = m( 1 ).\n    IF ( lv_y = 1 ).\n    ENDIF.\n    SELECT * FROM t INTO TABLE lt WHERE a IN ( 'A', 'B' ).\n    lv_z = lv_y+2(3).\n    lv_w = 'Total'(001).\n    DATA(lv_v) = 1.\n",
            &[
                &message("IV_ID", "never used"),
                &message("IV_MODE", "never used"),
                &message("ES_DATA", "never assigned or cleared"),
                &message("CT_LOG", "never used or changed"),
            ],
        );
    }

    #[test]
    fn an_empty_method_is_left() {
        silent("");
        silent("    \" TODO: parameter IV_ID is never used (ABAP cleaner)\n");
        silent("    ...\n");
        silent(
            "    DATA lv_a TYPE i.\n    TYPES ty TYPE i.\n    CONSTANTS lc TYPE i VALUE 1.\n    STATICS ls TYPE i.\n    FIELD-SYMBOLS <fs> TYPE i.\n",
        );
        silent("    ASSERT 1 = 1.\n    BREAK-POINT.\n    LOG-POINT ID z.\n");
        // an assignment, a call or an inline declaration make it not empty
        found_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    lv_x = 1.\n",
            &[&message("IV_A", "never used")],
        );
        found_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    m( ).\n",
            &[&message("IV_A", "never used")],
        );
        found_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    DATA(lv_x) = 1.\n",
            &[&message("IV_A", "never used")],
        );
        found_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    RETURN.\n",
            &[&message("IV_A", "never used")],
        );
    }

    #[test]
    fn the_stale_comment_of_abap_cleaner_changes_nothing() {
        found_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    \" TODO: parameter IV_A is never used (ABAP cleaner)\n    lv_x = 1.\n",
            &[&message("IV_A", "never used")],
        );
        silent_with(
            "METHODS get IMPORTING iv_a TYPE i.",
            "    \" TODO: parameter IV_A is never used (ABAP cleaner)\n    lv_x = iv_a.\n",
        );
    }

    #[test]
    fn function_and_form_parameters_are_not_reported() {
        warns_not(ID, "FORM f USING p TYPE i.\n  lv_x = 1.\nENDFORM.\n");
        warns_not(ID, "FUNCTION z.\n  lv_x = 1.\nENDFUNCTION.\n");
    }

    #[test]
    fn a_file_without_a_declaration_or_with_a_structural_error_reports_nothing() {
        warns_not(ID, "WRITE 1.\n");
        let broken = "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS get IMPORTING iv_a TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n    lv_x = 1.\n";
        let rule = crate::warning_rule(ID).unwrap();
        let r = crate::rewrite_and_warn(broken, &[], &[rule], None);
        assert_eq!(r, crate::Rewritten::default());
    }

    /// One method with thousands of parameters and statements: the rule
    /// reads the declaration, the body and its mentions once, so the time
    /// grows with the length of the method.
    #[test]
    fn a_large_method_takes_linear_time() {
        use crate::Step;
        fn source(n: usize) -> String {
            let mut def = String::from("    METHODS get IMPORTING\n");
            for i in 0..n {
                def.push_str(&format!("      iv_{i} TYPE i\n"));
            }
            def.push_str("      .\n");
            let mut src = format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n{def}ENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD get.\n"
            );
            for i in 0..n {
                if i % 2 == 0 {
                    src.push_str(&format!("    lv_x = iv_{i} + lv_x.\n"));
                } else {
                    src.push_str(&format!("    lv_x = lv_{i} + lv_x.\n"));
                }
            }
            src.push_str("  ENDMETHOD.\nENDCLASS.\n");
            src
        }
        fn time(n: usize) -> (std::time::Duration, usize) {
            let step = Step::new(source(n)).unwrap();
            let start = std::time::Instant::now();
            let found = super::findings(&step).len();
            (start.elapsed(), found)
        }
        let (small, _) = time(1_000);
        let (large, found) = time(4_000);
        assert_eq!(found, 2_000);
        eprintln!("1,000 parameters {small:?}, 4,000 parameters {large:?}");
        // four times the length: well below sixteen times the time
        assert!(
            large < small * 10 + std::time::Duration::from_millis(100),
            "{small:?} for 1,000 and {large:?} for 4,000 parameters"
        );
    }
}
