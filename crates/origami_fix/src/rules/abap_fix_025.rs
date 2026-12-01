//! ABAP-FIX-025: one declaration per statement (docs/REWRITES.md).

use super::shared::{chain_elements, contains_ci};
use super::structure_level::{StructureLevels, is_pair};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::{TokenIndex, TriviaPosition};

const ID: &str = "ABAP-FIX-025";

/// The words K of condition 1.
const KEYWORDS: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "INTERFACES",
    "ALIASES",
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let candidates: Vec<usize> = (0..step.statements.len())
        .filter(|&k| {
            let stmt = &step.statements[k];
            terms
                .keyword(stmt)
                .is_some_and(|w| KEYWORDS.contains(&w.as_str()))
                && stmt.len() > 3
                && terms.kind(stmt.start + 1) == COLON
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let levels = StructureLevels::new(step);
    candidates
        .into_iter()
        .filter_map(|k| edit(step, &terms, &levels, k))
        .collect()
}

fn edit(step: &Step, terms: &Terms, levels: &StructureLevels, k: usize) -> Option<Edit> {
    let stmt = &step.statements[k];
    let first = stmt.start;
    let colon = first + 1;
    // 1, 2
    if stmt.clone().any(|i| terms.kind(i) == OPAQUE) {
        return None;
    }
    let elements = chain_elements(terms, stmt)?;
    // 3
    if levels.level(k) != 0
        || stmt
            .clone()
            .any(|i| is_pair(step, i, "BEGIN") || is_pair(step, i, "END"))
    {
        return None;
    }
    // 4
    if elements.iter().any(|e| terms.kind(e.start) == PRAGMA) {
        return None;
    }
    // 5
    if step
        .comments(TokenIndex(colon as u32), TriviaPosition::Trailing)
        .any(|c| contains_ci(c.text(&step.text), "CHAIN_DECL_USAG"))
    {
        return None;
    }
    // two end-of-line comments would meet on the keyword
    if terms.has_trailing_comment(first) && terms.has_trailing_comment(colon) {
        return None;
    }

    let mut with = Vec::new();
    for (n, e) in elements.iter().enumerate() {
        if n == 0 {
            with.push(Item::keep(step, first));
        } else {
            with.push(Item::New {
                text: terms.text(first).to_string(),
                glued: false,
            });
        }
        with.push(Item::Kept {
            token: TokenIndex(e.start as u32),
            glued: false,
        });
        with.extend((e.start + 1..e.end).map(|i| Item::keep(step, i)));
        if n + 1 < elements.len() {
            with.push(Item::converted(step, e.end));
        }
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(first as u32),
        range: first..elements.last()?.end,
        with,
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "DATA: a TYPE i, b TYPE string.\n",
            "DATA a TYPE i. DATA b TYPE string.\n",
            &["DATA : a TYPE i , b TYPE string → DATA a TYPE i +. +DATA b TYPE string"],
        );
        case(
            "DATA: lv_count TYPE i, \" counter\n      \" the result\n      lv_text TYPE string.\n",
            "DATA lv_count TYPE i. \" counter\n      \" the result\nDATA lv_text TYPE string.\n",
            &[
                "DATA : lv_count TYPE i , lv_text TYPE string → DATA lv_count TYPE i +. +DATA lv_text TYPE string",
            ],
        );
        case(
            "METHODS: read IMPORTING iv_id TYPE i, write.\n",
            "METHODS read IMPORTING iv_id TYPE i. METHODS write.\n",
            &[
                "METHODS : read IMPORTING iv_id TYPE i , write → METHODS read IMPORTING iv_id TYPE i +. +METHODS write",
            ],
        );
        case(
            "CONSTANTS: c_on TYPE abap_bool VALUE abap_true, c_off TYPE abap_bool VALUE abap_false.\n",
            "CONSTANTS c_on TYPE abap_bool VALUE abap_true. CONSTANTS c_off TYPE abap_bool VALUE abap_false.\n",
            &[
                "CONSTANTS : c_on TYPE abap_bool VALUE abap_true , c_off TYPE abap_bool VALUE abap_false → CONSTANTS c_on TYPE abap_bool VALUE abap_true +. +CONSTANTS c_off TYPE abap_bool VALUE abap_false",
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(
            "TYPES: BEGIN OF ty_s, a TYPE i, END OF ty_s, tt TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
        );
        none("DATA: a TYPE i, ##NEEDED b TYPE i.\n");
        none("CLEAR: lv_a, lv_b.\n");
        none("lv_x = : 1, 2.\n");
    }

    #[test]
    fn every_keyword() {
        for k in [
            "DATA",
            "TYPES",
            "CONSTANTS",
            "STATICS",
            "CLASS-DATA",
            "FIELD-SYMBOLS",
            "METHODS",
            "CLASS-METHODS",
            "EVENTS",
            "CLASS-EVENTS",
            "INTERFACES",
            "ALIASES",
        ] {
            case(
                &format!("{k}: a, b, c.\n"),
                &format!("{k} a. {k} b. {k} c.\n"),
                &[&format!("{k} : a , b , c → {k} a +. +{k} b +. +{k} c")],
            );
        }
        case(
            "data: a type i, b type i.\n",
            "data a type i. data b type i.\n",
            &["data : a type i , b type i → data a type i +. +data b type i"],
        );
        none("WRITE: a, b.\n");
        none("PARAMETERS: a TYPE i, b TYPE i.\n");
        none("SELECT-OPTIONS: a FOR b, c FOR d.\n");
        none("TABLES: a, b.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // a chain of one belongs to ABAP-FIX-003
        none("DATA: a TYPE i.\n");
        // no comma, an empty element, a comma inside a bracket
        none("DATA: a TYPE i.\n");
        none("DATA: a TYPE i, , b TYPE i.\n");
        none("DATA: a TYPE i, b TYPE i,.\n");
        none("DATA: a TYPE i VALUE f( 1, 2 ), b TYPE i.\n");
        // a second colon, the colon after more than the keyword
        none("DATA: a TYPE i, : b TYPE i.\n");
        none("DATA a: b TYPE i, c TYPE i.\n");
        none("DATA a TYPE i, b TYPE i.\n");
        // structures, at their level
        none("DATA: BEGIN OF s, a TYPE i, END OF s.\n");
        none("TYPES: a TYPE i, END OF s.\n");
        none("DATA BEGIN OF s.\nDATA: a TYPE i, b TYPE i.\nDATA END OF s.\n");
        // pragmas
        none("DATA: a TYPE i, ##NEEDED b TYPE i.\n");
        none("DATA: ##NEEDED a TYPE i, b TYPE i.\n");
        none("DATA ##NEEDED: a TYPE i, b TYPE i.\n");
        // the pseudo comment of ABAP Cleaner
        none("DATA: \"#EC CHAIN_DECL_USAG\n  a TYPE i, b TYPE i.\n");
        none("DATA: \" x chain_decl_usag y\n  a TYPE i, b TYPE i.\n");
        // other statements
        none("lv_x = : 1, 2.\n");
        none("CLEAR: a, b.\n");
        none("DEFINE m.\n  DATA: a, b.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn a_pragma_behind_the_elements_is_no_obstacle() {
        case(
            "DATA: a TYPE i ##NEEDED, b TYPE i.\n",
            "DATA a TYPE i ##NEEDED. DATA b TYPE i.\n",
            &["DATA : a TYPE i ##NEEDED , b TYPE i → DATA a TYPE i ##NEEDED +. +DATA b TYPE i"],
        );
    }

    #[test]
    fn layout_and_flags() {
        // the first token of each element is not glued
        case(
            "DATA:a TYPE i,b TYPE i.\n",
            "DATA a TYPE i. DATA b TYPE i.\n",
            &["DATA : a TYPE i , b TYPE i → DATA a TYPE i +. +DATA b TYPE i"],
        );
        // the period keeps its flag
        case(
            "DATA: a TYPE i , b TYPE i .\n",
            "DATA a TYPE i . DATA b TYPE i .\n",
            &["DATA : a TYPE i , b TYPE i → DATA a TYPE i +. +DATA b TYPE i"],
        );
        // the statement after another statement
        case(
            "x = 1.DATA: a, b.\n",
            "x = 1.DATA a. DATA b.\n",
            &["DATA : a , b → DATA a +. +DATA b"],
        );
        // brackets inside an element
        case(
            "DATA: a TYPE c LENGTH 10, b(3) TYPE c.\n",
            "DATA a TYPE c LENGTH 10. DATA b(3) TYPE c.\n",
            &[
                "DATA : a TYPE c LENGTH 10 , b ( 3 ) TYPE c → DATA a TYPE c LENGTH 10 +. +DATA b ( 3 ) TYPE c",
            ],
        );
    }

    #[test]
    fn comments() {
        // behind a comma, between elements, behind the period, in front of the statement
        case(
            "\" decl\nDATA: a TYPE i, \" one\n  \" two\n  b TYPE i, \" three\n  c TYPE i. \" end\n",
            "\" decl\nDATA a TYPE i. \" one\n  \" two\nDATA b TYPE i. \" three\nDATA c TYPE i. \" end\n",
            &[
                "DATA : a TYPE i , b TYPE i , c TYPE i → DATA a TYPE i +. +DATA b TYPE i +. +DATA c TYPE i",
            ],
        );
        // a comment that trailed the colon trails the keyword
        case(
            "DATA: \" first\n  a TYPE i, b TYPE i.\n",
            "DATA \" first\n  a TYPE i. DATA b TYPE i.\n",
            &["DATA : a TYPE i , b TYPE i → DATA a TYPE i +. +DATA b TYPE i"],
        );
        // two end-of-line comments would meet on the keyword
        none("DATA \" one\n  : \" two\n  a TYPE i, b TYPE i.\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 takes the chain of one, this rule the others
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-025"],
            None,
            "DATA: a TYPE i.\nDATA: b TYPE i, c TYPE i.\n",
            "DATA a TYPE i.\nDATA b TYPE i. DATA c TYPE i.\n",
        );
        // ABAP-FIX-015 completes the declarations the split made
        testing::together(
            &["ABAP-FIX-015", "ABAP-FIX-025"],
            None,
            "DATA: a TYPE c LENGTH 3, b TYPE i.\n",
            "DATA a TYPE c LENGTH 3. DATA b TYPE i.\n",
        );
        // the statements it makes are no chains
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-025"],
            None,
            "METHODS: a, b.\n",
            "METHODS a. METHODS b.\n",
        );
    }
}
