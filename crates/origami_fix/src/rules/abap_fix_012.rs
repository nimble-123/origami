//! ABAP-FIX-012: method call without `CALL METHOD` (docs/REWRITES.md).

use super::shared::tail_start;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-012";

/// The additions a parameter list may start with.
const ADDITIONS: &[&str] = &[
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(step, &terms, stmt))
        .collect()
}

fn edit(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("CALL")
        || stmt.len() < 4
        || !terms.free_is(stmt.start + 1, "METHOD")
    {
        return None;
    }
    let c = stmt.start;
    let at = |i: usize| TokenIndex(i as u32);
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let h = c + 2;
    if terms.kind(h) != WORD || terms.free_is(h, "OF") {
        return None;
    }
    let mut d_end = h + 1;
    while terms.kind(d_end) == SELECTOR
        && terms.glued(d_end)
        && terms.kind(d_end + 1) == WORD
        && terms.glued(d_end + 1)
    {
        d_end += 2;
    }
    if (h..d_end).any(|i| {
        terms.kind(i) == WORD && (terms.text(i).ends_with("->") || terms.text(i).ends_with("=>"))
    }) || (d_end == h + 1 && !terms.text(h).contains('_'))
    {
        return None;
    }
    // 5, the part of C and METHOD
    if terms.has_trailing_comment(c) || terms.has_trailing_comment(c + 1) {
        return None;
    }
    // 4, form A
    let period = stmt.end - 1;
    if terms.kind(d_end) == LPAREN {
        let call_bracket = d_end < period
            && terms.glued(d_end)
            && terms.kind(d_end - 1) == WORD
            && !terms.glued(d_end + 1)
            && terms.matching_close(d_end) == Some(tail_start(terms, stmt) - 1);
        if !call_bracket || terms.has_trailing_comment(d_end - 1) {
            return None;
        }
        return Some(Edit {
            rule: ID,
            anchor: at(c),
            range: c..c + 2,
            with: Vec::new(),
        });
    }
    // 4, form B
    if terms.kind(d_end) != PERIOD && terms.glued(d_end) {
        return None;
    }
    let tail = tail_start(terms, stmt);
    if d_end > tail || (d_end < tail && !ADDITIONS.iter().any(|w| terms.free_is(d_end, w))) {
        return None;
    }
    // 5, the part of D
    if terms.has_trailing_comment(d_end - 1) {
        return None;
    }

    let mut with = vec![Item::Kept {
        token: at(h),
        glued: terms.glued(c),
    }];
    with.extend((h + 1..d_end).map(|i| Item::keep(step, i)));
    with.push(Item::New {
        text: "(".to_string(),
        glued: true,
    });
    if d_end < tail {
        with.push(Item::Kept {
            token: at(d_end),
            glued: false,
        });
        with.extend((d_end + 1..tail).map(|i| Item::keep(step, i)));
    }
    with.push(Item::New {
        text: ")".to_string(),
        glued: false,
    });
    Some(Edit {
        rule: ID,
        anchor: at(c),
        range: c..tail,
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
            "CALL METHOD lo_obj->refresh.\n",
            "lo_obj->refresh( ).\n",
            &["CALL METHOD lo_obj -> refresh → lo_obj -> refresh +( +)"],
        );
        case(
            "CALL METHOD zcl_util=>log EXPORTING iv_text = lv_text.\n",
            "zcl_util=>log( EXPORTING iv_text = lv_text ).\n",
            &[
                "CALL METHOD zcl_util => log EXPORTING iv_text = lv_text → zcl_util => log +( EXPORTING iv_text = lv_text +)",
            ],
        );
        case(
            "CALL METHOD lo_obj->read EXPORTING iv_key = lv_key IMPORTING es_data = ls_data\n  EXCEPTIONS not_found = 1 OTHERS = 2.\n",
            "lo_obj->read( EXPORTING iv_key = lv_key IMPORTING es_data = ls_data\n  EXCEPTIONS not_found = 1 OTHERS = 2 ).\n",
            &[
                "CALL METHOD lo_obj -> read EXPORTING iv_key = lv_key IMPORTING es_data = ls_data EXCEPTIONS not_found = 1 OTHERS = 2 → lo_obj -> read +( EXPORTING iv_key = lv_key IMPORTING es_data = ls_data EXCEPTIONS not_found = 1 OTHERS = 2 +)",
            ],
        );
        case(
            "CALL METHOD super->constructor EXPORTING previous = previous.\n",
            "super->constructor( EXPORTING previous = previous ).\n",
            &[
                "CALL METHOD super -> constructor EXPORTING previous = previous → super -> constructor +( EXPORTING previous = previous +)",
            ],
        );
        case(
            "CALL METHOD lo_obj->get_next( ).\n",
            "lo_obj->get_next( ).\n",
            &["CALL METHOD → "],
        );
        case(
            "CALL METHOD lo_obj->m EXPORTING iv_a = 1 ##NO_TEXT.\n",
            "lo_obj->m( EXPORTING iv_a = 1 ) ##NO_TEXT.\n",
            &["CALL METHOD lo_obj -> m EXPORTING iv_a = 1 → lo_obj -> m +( EXPORTING iv_a = 1 +)"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("CALL METHOD lo_obj->(lv_method) EXPORTING iv_a = 1.\n");
        none("CALL METHOD (lv_class)=>run.\n");
        none("CALL METHOD lo_obj->m PARAMETER-TABLE lt_par.\n");
        none("CALL METHOD: lo_a->m, lo_b->m.\n");
        none("CALL METHOD init.\n");
        none("CALL METHOD lo_obj->m \" comment\n  EXPORTING iv_a = 1.\n");
    }

    #[test]
    fn the_excluded_forms() {
        none("CALL METHOD zcl_c=>(lv_method).\n");
        none("CALL METHOD lo->m EXCEPTION-TABLE lt.\n");
        none("CALL METHOD OF lo 'Open'.\n");
        none("CALL METHOD of lo 'Open'.\n");
        none("CALL METHOD lo_obj->m EXPORTING a =: 1, 2.\n");
        none("CALL METHOD lt_tab[ 1 ]->m.\n");
        none("CALL METHOD lo->get( )->m.\n");
        none("CALL METHOD lo->m ##P EXPORTING a = 1.\n");
        none("CALL METHOD lo->m STUFF.\n");
        none("CALL FUNCTION 'F'.\n");
        none("CALL METHOD.\n");
        none("DEFINE m.\n  CALL METHOD &1->m.\nEND-OF-DEFINITION.\n");
        none("my_macro CALL METHOD lo->m.\n");
        none("CALL METHOD lo->m(a).\n");
        none("CALL METHOD lo ->m.\n");
    }

    #[test]
    fn the_forms_of_the_method_name() {
        // an underscore, or a selector
        case(
            "CALL METHOD do_it.\n",
            "do_it( ).\n",
            &["CALL METHOD do_it → do_it +( +)"],
        );
        case(
            "CALL METHOD me->init.\n",
            "me->init( ).\n",
            &["CALL METHOD me -> init → me -> init +( +)"],
        );
        case(
            "CALL METHOD lo->if_x~m.\n",
            "lo->if_x~m( ).\n",
            &["CALL METHOD lo -> if_x ~ m → lo -> if_x ~ m +( +)"],
        );
        case(
            "CALL METHOD zcl_c=>m RECEIVING r = x.\n",
            "zcl_c=>m( RECEIVING r = x ).\n",
            &["CALL METHOD zcl_c => m RECEIVING r = x → zcl_c => m +( RECEIVING r = x +)"],
        );
        case(
            "CALL METHOD lo->m IMPORTING e = x CHANGING c = y.\n",
            "lo->m( IMPORTING e = x CHANGING c = y ).\n",
            &[
                "CALL METHOD lo -> m IMPORTING e = x CHANGING c = y → lo -> m +( IMPORTING e = x CHANGING c = y +)",
            ],
        );
        case(
            "CALL METHOD lo->m EXCEPTIONS OTHERS = 1.\n",
            "lo->m( EXCEPTIONS OTHERS = 1 ).\n",
            &["CALL METHOD lo -> m EXCEPTIONS OTHERS = 1 → lo -> m +( EXCEPTIONS OTHERS = 1 +)"],
        );
        // form A with a method name without underscore: condition 3
        none("CALL METHOD init( ).\n");
        case(
            "CALL METHOD do_it( ).\n",
            "do_it( ).\n",
            &["CALL METHOD → "],
        );
        case(
            "call method lo->m( ).\n",
            "lo->m( ).\n",
            &["call method → "],
        );
    }

    #[test]
    fn comments() {
        // a comment line in front leads the method name
        case(
            "\" call\nCALL METHOD lo->m.\n",
            "\" call\nlo->m( ).\n",
            &["CALL METHOD lo -> m → lo -> m +( +)"],
        );
        // comments after METHOD or after the method name: condition 5
        none("CALL METHOD \" c\n  lo->m.\n");
        none("CALL \" c\n  METHOD lo->m.\n");
        // a comment behind the bracket of form A is not in the way
        case(
            "CALL METHOD lo->m( ) \" c\n  .\n",
            "lo->m( ) \" c\n  .\n",
            &["CALL METHOD → "],
        );
        // a comment after a parameter stays
        case(
            "CALL METHOD lo->m EXPORTING a = 1 \" first\n  b = 2.\n",
            "lo->m( EXPORTING a = 1 \" first\n  b = 2 ).\n",
            &["CALL METHOD lo -> m EXPORTING a = 1 b = 2 → lo -> m +( EXPORTING a = 1 b = 2 +)"],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        use crate::Release;
        let r = Some(Release::new(7, 58));
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-012"],
            r,
            "CALL METHOD: lo->m.\n",
            "lo->m( ).\n",
        );
        // ABAP-FIX-008 takes EXPORTING in the next pass
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-012"],
            r,
            "CALL METHOD lo->m EXPORTING a = 1.\n",
            "lo->m( a = 1 ).\n",
        );
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-012"],
            r,
            "CALL METHOD lo->m EXPORTING a = 1 IMPORTING b = c.\n",
            "lo->m( EXPORTING a = 1 IMPORTING b = c ).\n",
        );
        // ABAP-FIX-013 takes RECEIVING in the same pass, then ABAP-FIX-008
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-012", "ABAP-FIX-013"],
            r,
            "METHOD m.\n  DATA x TYPE i.\n  CALL METHOD lo->m EXPORTING a = 1 RECEIVING r = x.\nENDMETHOD.\n",
            "METHOD m.\n  DATA x TYPE i.\n  x = lo->m( a = 1 ).\nENDMETHOD.\n",
        );
    }
}
