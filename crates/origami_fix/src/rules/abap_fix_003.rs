//! ABAP-FIX-003: chain of one without the colon (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Change, Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-003";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let at = |i: usize| TokenIndex(i as u32);
    step.statements
        .iter()
        .filter_map(|stmt| {
            let kinds = || stmt.clone().map(|i| terms.kind(i));
            // 1; a verbatim token never belongs to a rewritten statement
            let mut colons = stmt.clone().filter(|&i| terms.kind(i) == COLON);
            let c = colons.next()?;
            if colons.next().is_some() || kinds().any(|k| matches!(k, COMMA | OPAQUE)) {
                return None;
            }
            // 2
            if c == stmt.start || c + 2 >= stmt.end {
                return None;
            }
            // 3
            let a = c + 1;
            if terms.kind(c - 1) == PRAGMA || terms.kind(a) == PRAGMA {
                return None;
            }
            // 4
            if terms.glued(a)
                && !matches!(
                    terms.kind(a),
                    WORD | CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD
                )
            {
                return None;
            }
            // 5
            if terms.has_trailing_comment(c) && terms.has_trailing_comment(c - 1) {
                return None;
            }
            Some(Edit {
                rule: ID,
                anchor: at(c),
                change: Change::Remove,
                names: vec![at(c), at(a)],
            })
        })
        .collect()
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
            "DATA: lv_count TYPE i.\n",
            "DATA lv_count TYPE i.\n",
            &["remove(:) [: lv_count]"],
        );
        case(
            "CLASS-METHODS: get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
            "CLASS-METHODS get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
            &["remove(:) [: get_instance]"],
        );
        case(
            "TYPES: BEGIN OF ty_s.\nTYPES END OF ty_s.\n",
            "TYPES BEGIN OF ty_s.\nTYPES END OF ty_s.\n",
            &["remove(:) [: BEGIN]"],
        );
        case(
            "WRITE:/10 lv_text.\n",
            "WRITE /10 lv_text.\n",
            &["remove(:) [: /10]"],
        );
        case(
            "lv_result := 1.\n",
            "lv_result = 1.\n",
            &["remove(:) [: =]"],
        );
        case(
            "CONSTANTS: lc_max TYPE i VALUE 10 ##NO_TEXT.\n",
            "CONSTANTS lc_max TYPE i VALUE 10 ##NO_TEXT.\n",
            &["remove(:) [: lc_max]"],
        );
        case(
            "DATA: \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
            "DATA \" comment on declaration\n          lo_item TYPE REF TO cl_item.\n",
            &["remove(:) [: lo_item]"],
        );
    }

    #[test]
    fn the_examples_through_the_registered_rule_and_its_check() {
        for (before, after) in [
            ("DATA: lv_count TYPE i.\n", "DATA lv_count TYPE i.\n"),
            (
                "CLASS-METHODS: get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
                "CLASS-METHODS get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.\n",
            ),
            (
                "TYPES: BEGIN OF ty_s.\nTYPES END OF ty_s.\n",
                "TYPES BEGIN OF ty_s.\nTYPES END OF ty_s.\n",
            ),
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
            (
                "DATA: lv_a TYPE i, lv_b TYPE i.\n",
                "DATA: lv_a TYPE i, lv_b TYPE i.\n",
            ),
            (
                "DATA ##NEEDED: lv_a TYPE i.\n",
                "DATA ##NEEDED: lv_a TYPE i.\n",
            ),
        ] {
            testing::registered(ID, before, after);
        }
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("DATA: lv_a TYPE i, lv_b TYPE i.\n");
        none("DATA: lv_a TYPE i, .\n");
        none("DATA ##NEEDED: lv_a TYPE i.\n");
        none("lo_obj->meth:( 1 ).\n");
        none("SELECT: a, b FROM t INTO TABLE @lt.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // an empty chain
        none("CLEAR a:.\n");
        none("CLEAR a: .\n");
        // a pragma behind the colon, a pragma at the end is fine
        none("DATA: ##NEEDED a TYPE i.\n");
        case(
            "DATA: a TYPE i ##NEEDED.\n",
            "DATA a TYPE i ##NEEDED.\n",
            &["remove(:) [: a]"],
        );
        // two colons, a comma anywhere (also inside a bracket)
        none("DATA: a TYPE i VALUE 1: b.\n");
        none("CALL METHOD o->m: EXPORTING a = 1, b = 2.\n");
        none("lv_x := lo->m( a, b ).\n");
        // a colon first in the statement
        none(": DATA a TYPE i.\n");
        // a bracket or another token glued to the colon
        none("lo_obj->meth:( 1 ).\n");
        none("lo_obj->meth:[ 1 ].\n");
        none("lv_x = :@lv_y.\n");
    }

    #[test]
    fn a_colon_away_from_the_keyword() {
        case(
            "CALL METHOD o->m: EXPORTING a = 1.\n",
            "CALL METHOD o->m EXPORTING a = 1.\n",
            &["remove(:) [: EXPORTING]"],
        );
        case("x = : 1.\n", "x = 1.\n", &["remove(:) [: 1]"]);
        case("DATA:j TYPE i.\n", "DATA j TYPE i.\n", &["remove(:) [: j]"]);
        case("DATA: 'lit'.\n", "DATA 'lit'.\n", &["remove(:) [: 'lit']"]);
        case(
            "WRITE:|a{ b }|.\n",
            "WRITE |a{ b }|.\n",
            &["remove(:) [: |a{]"],
        );
        case(
            "WRITE: |text|.\n",
            "WRITE |text|.\n",
            &["remove(:) [: |text|]"],
        );
    }

    #[test]
    fn several_statements() {
        case(
            "DATA: a TYPE i.\nDATA: b TYPE i, c TYPE i.\nDATA: d TYPE i.\n",
            "DATA a TYPE i.\nDATA: b TYPE i, c TYPE i.\nDATA d TYPE i.\n",
            &["remove(:) [: a]", "remove(:) [: d]"],
        );
    }

    #[test]
    fn comments() {
        // the comment that trailed the keyword is not touched
        case(
            "DATA \" c\n  : a TYPE i.\n",
            "DATA \" c\n  a TYPE i.\n",
            &["remove(:) [: a]"],
        );
        case(
            "DATA: \" on the colon\n  a TYPE i.\n",
            "DATA \" on the colon\n  a TYPE i.\n",
            &["remove(:) [: a]"],
        );
        // condition 5: two end-of-line comments cannot meet
        none("DATA \" one\n  : \" two\n  a TYPE i.\n");
        // a leading comment of the colon leads the next token
        case(
            "DATA\n  \" lead\n  : a TYPE i.\n",
            "DATA\n  \" lead\n  a TYPE i.\n",
            &["remove(:) [: a]"],
        );
    }

    #[test]
    fn a_macro_body_is_never_read() {
        none("DEFINE m.\n  DATA: a TYPE i.\nEND-OF-DEFINITION.\n");
    }
}
