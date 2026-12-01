//! ABAP-FIX-011: `RAISE … NEW` instead of `RAISE … TYPE` (docs/REWRITES.md).

use super::shared::{exporting, tail_start};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-011";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(step, &terms, stmt))
        .collect()
}

fn edit(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("RAISE") || stmt.len() < 5 {
        return None;
    }
    let r = stmt.start;
    let t = if terms.free_is(r + 1, "EXCEPTION") || terms.free_is(r + 1, "SHORTDUMP") {
        r + 2
    } else if terms.free_is(r + 1, "RESUMABLE") && terms.free_is(r + 2, "EXCEPTION") {
        r + 3
    } else {
        return None;
    };
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    let tail = tail_start(terms, stmt);
    if t + 1 >= tail || !terms.free_is(t, "TYPE") {
        return None;
    }
    // 3
    let x = t + 1;
    if terms.kind(x) != WORD
        || terms.glued(x)
        || (terms.kind(x + 1) != PERIOD && terms.glued(x + 1))
    {
        return None;
    }
    // 4
    let parameters = exporting(terms, x + 1, tail)?;
    // 5
    if terms.has_trailing_comment(x)
        || parameters
            .as_ref()
            .is_some_and(|(e, _)| terms.has_trailing_comment(*e))
    {
        return None;
    }

    let at = |i: usize| TokenIndex(i as u32);
    let end = parameters.as_ref().map_or(x + 1, |(_, p)| p.end);
    let mut with = vec![
        Item::New {
            text: "NEW".to_string(),
            glued: terms.glued(t),
        },
        Item::Kept {
            token: at(x),
            glued: false,
        },
        Item::New {
            text: "(".to_string(),
            glued: true,
        },
    ];
    if let Some((_, p)) = &parameters {
        with.push(Item::Kept {
            token: at(p.start),
            glued: false,
        });
        with.extend((p.start + 1..p.end).map(|i| Item::keep(step, i)));
    }
    with.push(Item::New {
        text: ")".to_string(),
        glued: false,
    });
    Some(Edit {
        rule: ID,
        anchor: at(t),
        range: t..end,
        with,
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::Release;
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(
            ID,
            edits,
            Some(Release::new(7, 52)),
            before,
            after,
            expected,
        );
    }

    fn none(before: &str) {
        case(before, before, &[]);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "RAISE EXCEPTION TYPE zcx_error.\n",
            "RAISE EXCEPTION NEW zcx_error( ).\n",
            &["TYPE zcx_error → +NEW zcx_error +( +)"],
        );
        case(
            "RAISE EXCEPTION TYPE zcx_error EXPORTING textid = zcx_error=>not_found previous = lx_root.\n",
            "RAISE EXCEPTION NEW zcx_error( textid = zcx_error=>not_found previous = lx_root ).\n",
            &[
                "TYPE zcx_error EXPORTING textid = zcx_error => not_found previous = lx_root → +NEW zcx_error +( textid = zcx_error => not_found previous = lx_root +)",
            ],
        );
        case(
            "RAISE RESUMABLE EXCEPTION TYPE zcx_warning.\n",
            "RAISE RESUMABLE EXCEPTION NEW zcx_warning( ).\n",
            &["TYPE zcx_warning → +NEW zcx_warning +( +)"],
        );
        case(
            "RAISE SHORTDUMP TYPE cx_demo_t100 EXPORTING textid = cx_demo_t100=>demo.\n",
            "RAISE SHORTDUMP NEW cx_demo_t100( textid = cx_demo_t100=>demo ).\n",
            &[
                "TYPE cx_demo_t100 EXPORTING textid = cx_demo_t100 => demo → +NEW cx_demo_t100 +( textid = cx_demo_t100 => demo +)",
            ],
        );
        case(
            "RAISE EXCEPTION \" no handler expected\n  TYPE zcx_error.\n",
            "RAISE EXCEPTION \" no handler expected\n  NEW zcx_error( ).\n",
            &["TYPE zcx_error → +NEW zcx_error +( +)"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("RAISE EXCEPTION TYPE zcx_error MESSAGE e001(zz) WITH lv_a.\n");
        none("RAISE EXCEPTION TYPE zcx_error USING MESSAGE.\n");
        none("RAISE EXCEPTION TYPE zcx_error \" class\n  EXPORTING textid = zcx_error=>c.\n");
    }

    #[test]
    fn the_excluded_forms() {
        none("RAISE EXCEPTION lo_exc.\n");
        none("RAISE EXCEPTION NEW zcx_error( ).\n");
        none("RAISE not_found.\n");
        none("RAISE EVENT e EXPORTING a = 1.\n");
        none("RAISE EXCEPTION TYPE.\n");
        none("RAISE EXCEPTION TYPE zcx_error EXPORTING.\n");
        none("RAISE EXCEPTION TYPE zcx_error EXPORTING a.\n");
        none("RAISE EXCEPTION TYPE zcx_error EXPORTING a = 1 EXCEPTIONS b = 2.\n");
        none("RAISE EXCEPTION TYPE (lv_class).\n");
        none("RAISE EXCEPTION TYPE zcx_error=>x.\n");
        none("RAISE EXCEPTION TYPE zcx_error ##P EXPORTING a = 1.\n");
        none("RAISE EXCEPTION TYPE zcx_error EXPORTING ##P a = 1.\n");
        none("RAISE EXCEPTION ##P TYPE zcx_error.\n");
        none("RAISE EXCEPTION: TYPE zcx_error.\n");
        none("RAISE EXCEPTION TYPE: zcx_error.\n");
        none("RAISE EXCEPTION TYPE zcx_a, zcx_b.\n");
        none("RAISE EXCEPTION TYPE zcx_error \" c\n  .\n");
        none("DEFINE m.\n  RAISE EXCEPTION TYPE &1.\nEND-OF-DEFINITION.\n");
        none("my_macro RAISE EXCEPTION TYPE zcx_error.\n");
        none("raise = 1.\n");
    }

    #[test]
    fn letter_case_namespaces_pragmas_and_comments() {
        case(
            "raise exception type /ns/cx_a.\n",
            "raise exception NEW /ns/cx_a( ).\n",
            &["type /ns/cx_a → +NEW /ns/cx_a +( +)"],
        );
        case(
            "RAISE EXCEPTION TYPE zcx_error EXPORTING a = 1 ##NEEDED.\n",
            "RAISE EXCEPTION NEW zcx_error( a = 1 ) ##NEEDED.\n",
            &["TYPE zcx_error EXPORTING a = 1 → +NEW zcx_error +( a = 1 +)"],
        );
        case(
            "RAISE EXCEPTION TYPE zcx_error ##NEEDED.\n",
            "RAISE EXCEPTION NEW zcx_error( ) ##NEEDED.\n",
            &["TYPE zcx_error → +NEW zcx_error +( +)"],
        );
        // a comment that trailed TYPE trails EXCEPTION, one that led EXPORTING
        // leads the first parameter
        case(
            "RAISE EXCEPTION TYPE \" c\n  zcx_error.\n",
            "RAISE EXCEPTION \" c\nNEW zcx_error( ).\n",
            &["TYPE zcx_error → +NEW zcx_error +( +)"],
        );
        case(
            "RAISE EXCEPTION TYPE zcx_error\n  \" p\n  EXPORTING a = 1.\n",
            "RAISE EXCEPTION NEW zcx_error(\n  \" p\n  a = 1 ).\n",
            &["TYPE zcx_error EXPORTING a = 1 → +NEW zcx_error +( a = 1 +)"],
        );
        // ABAP-FIX-003 first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-011"],
            Some(Release::new(7, 52)),
            "RAISE EXCEPTION TYPE: zcx_error.\n",
            "RAISE EXCEPTION NEW zcx_error( ).\n",
        );
    }

    #[test]
    fn below_the_minimum_release_the_rule_does_not_run() {
        let before = "RAISE EXCEPTION TYPE zcx_error.\n";
        testing::registered_at(ID, Some(Release::new(7, 51)), before, before);
        testing::registered_at(ID, None, before, before);
        testing::registered_at(
            ID,
            Some(Release::new(7, 52)),
            before,
            "RAISE EXCEPTION NEW zcx_error( ).\n",
        );
    }

    #[test]
    fn interaction_with_abap_fix_008() {
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-011"],
            Some(Release::new(7, 52)),
            "RAISE EXCEPTION TYPE zcx_error EXPORTING a = 1.\n",
            "RAISE EXCEPTION NEW zcx_error( a = 1 ).\n",
        );
    }
}
