//! ABAP-FIX-003: chain of one without the colon (docs/REWRITES.md).

use super::structure_level::StructureLevels;
use super::terms::Terms;
use crate::{Change, Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-003";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let levels = StructureLevels::new(step);
    let at = |i: usize| TokenIndex(i as u32);
    step.statements
        .iter()
        .enumerate()
        .filter_map(|(k, stmt)| {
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
            // 6
            if !levels.allows_rewrite(k) {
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

    #[test]
    fn a_structure_over_several_statements() {
        // the statement that opens it and the ones after it are rewritten
        // or not by their level: 0, 1, 1, 0
        case(
            "TYPES: BEGIN OF ty_s.\nTYPES: comp TYPE i.\nTYPES: END OF ty_s.\nTYPES: ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
            "TYPES BEGIN OF ty_s.\nTYPES: comp TYPE i.\nTYPES: END OF ty_s.\nTYPES ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.\n",
            &["remove(:) [: BEGIN]", "remove(:) [: ty_t]"],
        );
        // every kind of statement inside has the level
        none("TYPES BEGIN OF t.\nCLEAR: a.\nDATA: b TYPE i.\nTYPES END OF t.\n");
        case(
            "TYPES BEGIN OF t.\nTYPES END OF t.\nCLEAR: a.\n",
            "TYPES BEGIN OF t.\nTYPES END OF t.\nCLEAR a.\n",
            &["remove(:) [: a]"],
        );
        // the opening statement has the level of the ones in front of it
        none("TYPES BEGIN OF a.\nTYPES: BEGIN OF b.\nTYPES END OF b.\nTYPES END OF a.\n");
    }

    #[test]
    fn a_structure_with_an_include() {
        // TYPES: BEGIN OF in front of an INCLUDE, and the statements inside
        none(
            "TYPES: BEGIN OF ty_s.\n  INCLUDE TYPE ty_base.\nTYPES: comp TYPE i.\nTYPES: END OF ty_s.\n",
        );
        none("TYPES: BEGIN OF ty_s.\n  INCLUDE zprogram.\nTYPES END OF ty_s.\n");
        none(
            "TYPES: BEGIN OF ty_s.\n\" a comment is no statement\n  INCLUDE STRUCTURE vimstatus.\nTYPES END OF ty_s.\n",
        );
        // DATA: BEGIN OF in front of INCLUDE STRUCTURE is rewritten, its END OF is not
        case(
            "DATA: BEGIN OF status_ztab.  \"state vector\n  INCLUDE STRUCTURE vimstatus.\nDATA: END OF status_ztab.\n",
            "DATA BEGIN OF status_ztab.  \"state vector\n  INCLUDE STRUCTURE vimstatus.\nDATA: END OF status_ztab.\n",
            &["remove(:) [: BEGIN]"],
        );
        // an INCLUDE is a statement with the lead word INCLUDE
        case(
            "TYPES: BEGIN OF t.\ninclude = 1.\n",
            "TYPES BEGIN OF t.\ninclude = 1.\n",
            &["remove(:) [: BEGIN]"],
        );
        case(
            "TYPES: BEGIN OF t.\nTYPES x TYPE i.\nINCLUDE TYPE y.\n",
            "TYPES BEGIN OF t.\nTYPES x TYPE i.\nINCLUDE TYPE y.\n",
            &["remove(:) [: BEGIN]"],
        );
        // no next statement
        case(
            "TYPES: BEGIN OF t.\n",
            "TYPES BEGIN OF t.\n",
            &["remove(:) [: BEGIN]"],
        );
        // an END OF behind an INCLUDE at level 0 (the BEGIN OF is missing)
        case(
            "TYPES END OF z.\nTYPES BEGIN OF t.\nINCLUDE TYPE x.\nTYPES: END OF t.\nDATA: a TYPE i.\n",
            "TYPES END OF z.\nTYPES BEGIN OF t.\nINCLUDE TYPE x.\nTYPES: END OF t.\nDATA: a TYPE i.\n",
            &[],
        );
        // a pragma in front of TYPES is not the first token
        case(
            "##NEEDED TYPES: BEGIN OF t.\nINCLUDE TYPE x.\nTYPES END OF t.\n",
            "##NEEDED TYPES BEGIN OF t.\nINCLUDE TYPE x.\nTYPES END OF t.\n",
            &["remove(:) [: BEGIN]"],
        );
        // only TYPES has the exception: other statements of the first token
        case(
            "TYPES: a TYPE i.\nINCLUDE TYPE x.\n",
            "TYPES a TYPE i.\nINCLUDE TYPE x.\n",
            &["remove(:) [: a]"],
        );
    }

    #[test]
    fn the_definitions_of_the_structure_level() {
        // the lead word skips a pragma, and so does BEGIN ... OF
        none("##NEEDED TYPES BEGIN OF t.\nTYPES: a TYPE i.\nTYPES END OF t.\n");
        none("TYPES BEGIN ##NEEDED OF t.\nTYPES: a TYPE i.\nTYPES END OF t.\n");
        // glue and letter case do not matter
        case(
            "types:begin of t.\ntypes:x type i.\ntypes:end of t.\ntypes:y type i.\n",
            "types begin of t.\ntypes:x type i.\ntypes:end of t.\ntypes y type i.\n",
            &["remove(:) [: begin]", "remove(:) [: y]"],
        );
        // what follows OF does not matter
        for opener in [
            "BEGIN OF ENUM e BASE TYPE i",
            "BEGIN OF MESH m",
            "BEGIN OF COMMON PART c",
            "BEGIN OF s OCCURS 10",
        ] {
            let before = format!("DATA {opener}.\nDATA: a TYPE i.\n");
            none(&before);
        }
        none(
            "TYPES BEGIN OF ENUM e BASE TYPE i.\nTYPES: a VALUE IS INITIAL.\nTYPES END OF ENUM e.\n",
        );
        // nesting adds up
        case(
            "TYPES BEGIN OF a.\nTYPES BEGIN OF b.\nTYPES: x TYPE i.\nTYPES END OF b.\nTYPES: y TYPE i.\nTYPES END OF a.\nTYPES: z TYPE i.\n",
            "TYPES BEGIN OF a.\nTYPES BEGIN OF b.\nTYPES: x TYPE i.\nTYPES END OF b.\nTYPES: y TYPE i.\nTYPES END OF a.\nTYPES z TYPE i.\n",
            &["remove(:) [: z]"],
        );
        // a BEGIN OF that is never closed: the rest of the file stays above 0
        none("TYPES BEGIN OF t.\nCLASS c DEFINITION.\nENDCLASS.\nDATA: a TYPE i.\nCLEAR: b.\n");
        // an END OF without BEGIN OF: the rest stays below 0 ...
        none("DATA END OF s.\nDATA: a TYPE i.\nCLEAR: b.\n");
        // nothing resets the level, neither ENDCLASS nor ENDMETHOD
        none(
            "CLASS c DEFINITION.\n  TYPES END OF t.\nENDCLASS.\nCLASS d DEFINITION.\n  DATA: a TYPE i.\nENDCLASS.\n",
        );
        none("FORM f.\n  DATA END OF s.\nENDFORM.\nFORM g.\n  DATA: a TYPE i.\nENDFORM.\n");
        // ... unless a later declaration balances it
        case(
            "DATA END OF s.\nDATA BEGIN OF t.\nDATA: a TYPE i.\n",
            "DATA END OF s.\nDATA BEGIN OF t.\nDATA a TYPE i.\n",
            &["remove(:) [: a]"],
        );
        // the balance counts chained and unchained, and the statement's own
        // balance does not count
        case(
            "DATA: BEGIN OF s, a TYPE i, END OF s.\nDATA: b TYPE i.\n",
            "DATA: BEGIN OF s, a TYPE i, END OF s.\nDATA b TYPE i.\n",
            &["remove(:) [: b]"],
        );
        none("TYPES: a TYPE i, END OF t.\nDATA: b TYPE i.\n");
        none("DATA: BEGIN OF s, a TYPE i.\nDATA: b TYPE i.\n");
        // a statement of every declaration kind
        for lead in [
            "TYPES",
            "DATA",
            "CONSTANTS",
            "STATICS",
            "CLASS-DATA",
            "FIELD-SYMBOLS",
            "RANGES",
        ] {
            none(&format!("{lead} BEGIN OF t.\nCLEAR: a.\n"));
        }
    }

    #[test]
    fn statements_that_are_no_declarations_have_no_balance() {
        for other in [
            "SELECTION-SCREEN BEGIN OF BLOCK b1 WITH FRAME.",
            "SELECTION-SCREEN END OF BLOCK b1.",
            "AT END OF fld.\nENDAT.",
            "INCLUDE STRUCTURE BEGIN OF t.",
            "INCLUDE TYPE BEGIN OF t.",
            "begin_of_block BEGIN OF t.",
            "lv_x = begin_of( ).",
            "my_macro BEGIN OF t.",
            "TYPES = begin of.",
            "MOVE begin TO of.",
        ] {
            case(
                &format!("{other}\nDATA: a TYPE i.\n"),
                &format!("{other}\nDATA a TYPE i.\n"),
                &["remove(:) [: a]"],
            );
        }
    }

    #[test]
    fn begin_of_in_brackets_does_not_count() {
        for before in [
            "DATA a TYPE t VALUE VALUE #( begin of ).\nDATA: b TYPE i.\n",
            "DATA a TYPE t VALUE tab[ begin of ].\nDATA: b TYPE i.\n",
            "DATA a TYPE string VALUE |{ begin of }|.\nDATA: b TYPE i.\n",
            "DATA a TYPE string VALUE |{ x }{ begin of }|.\nDATA: b TYPE i.\n",
            "DATA a TYPE t VALUE ( begin of ).\nDATA: b TYPE i.\n",
        ] {
            let after = before.replace("DATA: b", "DATA b");
            case(before, &after, &["remove(:) [: b]"]);
        }
        // an END OF in brackets does not balance a BEGIN OF
        none("DATA BEGIN OF s.\nDATA a TYPE t VALUE ( end of ).\nDATA: b TYPE i.\n");
        // a bracket that is closed is left again
        none("DATA: a TYPE t VALUE ( x ), BEGIN OF s.\nDATA: b TYPE i.\n");
    }

    #[test]
    fn a_macro_body_has_no_balance() {
        // its BEGIN OF is not read, so the colon after the macro is rewritten ...
        case(
            "DEFINE m.\n  DATA: BEGIN OF &1.\nEND-OF-DEFINITION.\nDATA: a TYPE i.\n",
            "DEFINE m.\n  DATA: BEGIN OF &1.\nEND-OF-DEFINITION.\nDATA a TYPE i.\n",
            &["remove(:) [: a]"],
        );
        // ... and its END OF does not close the structure in front of it
        none(
            "TYPES BEGIN OF t.\nDEFINE m.\n  TYPES END OF t.\nEND-OF-DEFINITION.\nTYPES: a TYPE i.\n",
        );
    }
}
