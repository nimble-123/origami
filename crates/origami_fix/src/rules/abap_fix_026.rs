//! ABAP-FIX-026: one assignment per statement (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-026";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(step, &terms, stmt))
        .collect()
}

fn edit(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    let period = stmt.end - 1;
    // 1
    if terms.kind(stmt.start) != WORD
        || terms.keyword(stmt).is_some()
        || stmt
            .clone()
            .any(|i| matches!(terms.kind(i), COLON | COMMA | PRAGMA | OPAQUE))
    {
        return None;
    }
    // 2
    let equals: Vec<usize> = terms
        .at_depth_0(stmt.start..period)
        .into_iter()
        .filter(|&i| terms.free_is(i, "="))
        .collect();
    if equals.len() < 2 {
        return None;
    }
    let mut ds: Vec<Range<usize>> = Vec::new();
    let mut from = stmt.start;
    for &e in &equals {
        if from >= e || terms.data_object(from) != Some(e) || !terms.is_name(from) {
            return None;
        }
        ds.push(from..e);
        from = e + 1;
    }
    let r = from..period;
    if r.is_empty() {
        return None;
    }
    // 3
    let comments = |i: usize| {
        (i != stmt.start && terms.has_leading_comment(i))
            || (i != period && terms.has_trailing_comment(i))
    };
    if stmt.clone().any(comments) {
        return None;
    }

    let n = ds.len();
    let at = |i: usize| TokenIndex(i as u32);
    let kept = |range: &Range<usize>, first_glued: bool| -> Vec<Item> {
        let first = Item::Kept {
            token: at(range.start),
            glued: first_glued,
        };
        let others = (range.start + 1..range.end).map(|i| Item::keep(step, i));
        std::iter::once(first).chain(others).collect()
    };
    let copy = |range: &Range<usize>| -> Vec<Item> {
        range
            .clone()
            .map(|i| Item::New {
                text: terms.text(i).to_string(),
                glued: i != range.start && terms.glued(i),
            })
            .collect()
    };
    let mut with = Vec::new();
    // 1: Dn = R.
    with.extend(kept(&ds[n - 1], terms.glued(stmt.start)));
    with.push(Item::keep(step, equals[n - 1]));
    with.extend((r.start..r.end).map(|i| Item::keep(step, i)));
    with.push(Item::period(true));
    // 2: Di = Di+1.
    for i in (1..n - 1).rev() {
        with.extend(kept(&ds[i], false));
        with.push(Item::keep(step, equals[i]));
        with.extend(copy(&ds[i + 1]));
        with.push(Item::period(true));
    }
    // 3: D1 = D2
    with.extend(copy(&ds[0]));
    with.push(Item::keep(step, equals[0]));
    with.extend(copy(&ds[1]));
    Some(Edit {
        rule: ID,
        anchor: at(equals[0]),
        range: stmt.start..period,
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
            "a = b = c.\n",
            "b = c. a = b.\n",
            &["a = b = c → b = c +. +a = +b"],
        );
        case(
            "a = b = c = 1.\n",
            "c = 1. b = c. a = b.\n",
            &["a = b = c = 1 → c = 1 +. b = +c +. +a = +b"],
        );
        case(
            "<lf_list>-key = <lf_list>-text = <lf_archtab>-variant.\n",
            "<lf_list>-text = <lf_archtab>-variant. <lf_list>-key = <lf_list>-text.\n",
            &[
                "<lf_list>-key = <lf_list>-text = <lf_archtab>-variant → <lf_list>-text = <lf_archtab>-variant +. +<lf_list>-key = +<lf_list>-text",
            ],
        );
        case(
            "\" both rights alike\nupdate_granted = delete_granted = is_create_granted( ).\n",
            "\" both rights alike\ndelete_granted = is_create_granted( ). update_granted = delete_granted.\n",
            &[
                "update_granted = delete_granted = is_create_granted ( ) → delete_granted = is_create_granted ( ) +. +update_granted = +delete_granted",
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("lt_tab[ 1 ]-a = lv_b = 1.\n");
        none("lv_a = lv_b \" the second\n  = 1.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // one assignment, a calculation assignment, a comparison inside a bracket
        none("a = b.\n");
        none("a += b = c.\n");
        none("a = xsdbool( b = c ).\n");
        none("a = ( b = c ).\n");
        // destinations that are no data object, inline declarations, literals
        none("get( ) = b = c.\n");
        none("a = lo->get( ) = c.\n");
        none("DATA(a) = b = c.\n");
        none("a = FINAL(b) = c.\n");
        none("a = 1 = c.\n");
        none("a = 'x' = c.\n");
        none("a = -1 = c.\n");
        none("a = b + 1 = c.\n");
        // chains, pragmas
        none("a = b = : 1, 2.\n");
        none("a = b = c ##NEEDED.\n");
        none("##NEEDED a = b = c.\n");
        none("a = b = c, d = e.\n");
        // no value, an empty destination
        none("a = b = .\n");
        none("a = = c.\n");
        // keyword position: the first word is a keyword
        none("CLEAR a = b = c.\n");
        none("DEFINE m.\n  a = b = c.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn destinations() {
        case(
            "ls-a = lo->b = lr->*.\n",
            "lo->b = lr->*. ls-a = lo->b.\n",
            &["ls-a = lo -> b = lr -> * → lo -> b = lr -> * +. +ls-a = +lo +-> +b"],
        );
        case(
            "lv_x+2(3) = lv_y = 1.\n",
            "lv_y = 1. lv_x+2(3) = lv_y.\n",
            &["lv_x+2 ( 3 ) = lv_y = 1 → lv_y = 1 +. +lv_x+2 +( +3 +) = +lv_y"],
        );
        case(
            "zcl_c=>a = zcl_c=>b = 1.\n",
            "zcl_c=>b = 1. zcl_c=>a = zcl_c=>b.\n",
            &["zcl_c => a = zcl_c => b = 1 → zcl_c => b = 1 +. +zcl_c +=> +a = +zcl_c +=> +b"],
        );
        // the right side of any kind
        case(
            "a = b = c + d * 2.\n",
            "b = c + d * 2. a = b.\n",
            &["a = b = c + d * 2 → b = c + d * 2 +. +a = +b"],
        );
        case(
            "a = b = VALUE #( ( x = 1 ) ).\n",
            "b = VALUE #( ( x = 1 ) ). a = b.\n",
            &["a = b = VALUE # ( ( x = 1 ) ) → b = VALUE # ( ( x = 1 ) ) +. +a = +b"],
        );
    }

    #[test]
    fn layout_and_comments() {
        case(
            "x = 1.a = b = c.\n",
            "x = 1.b = c. a = b.\n",
            &["a = b = c → b = c +. +a = +b"],
        );
        // a comment behind the period stays
        case(
            "a = b = c. \" end\n",
            "b = c. a = b. \" end\n",
            &["a = b = c → b = c +. +a = +b"],
        );
        // comments inside
        none("a = \" one\n  b = c.\n");
        none("a = b = c \" one\n  .\n");
        none("a = b = \" one\n  c.\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // the first statement can be a calculation assignment in the next pass
        testing::together(
            &["ABAP-FIX-006", "ABAP-FIX-026"],
            Some(crate::Release::new(7, 54)),
            "lv_x = lv_y = lv_y + 1.\n",
            "lv_y += 1. lv_x = lv_y.\n",
        );
        // ABAP-FIX-003 first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-026"],
            None,
            "a = b = c.\n",
            "b = c. a = b.\n",
        );
    }
}
