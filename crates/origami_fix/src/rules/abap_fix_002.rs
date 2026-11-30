//! ABAP-FIX-002: `IS NOT` instead of `NOT … IS` (docs/REWRITES.md).

use super::terms::{Region, Terms};
use crate::{Edit, Item, Step};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, PRAGMA, RPAREN};
use origami_syntax::TokenIndex;
use std::collections::BTreeMap;

const ID: &str = "ABAP-FIX-002";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut found = BTreeMap::new();
    for stmt in &step.statements {
        if !stmt.clone().any(|i| terms.free_is(i, "NOT")) {
            continue;
        }
        for r in terms.owned(stmt) {
            for (k, &n) in r.level.iter().enumerate() {
                if let Some(edit) = r.own[k]
                    .then(|| anchor(&terms, &r.region, &r.level, k, n))
                    .flatten()
                {
                    found.insert(n, edit);
                }
            }
        }
    }
    // Ranges of one step must not overlap: a `NOT` whose operand holds
    // another rewritten `NOT` (in `xsdbool( … )`) is left to the next pass.
    let starts: Vec<usize> = found.keys().copied().collect();
    found
        .into_values()
        .filter(|e| !starts.iter().any(|&s| s > e.range.start && s < e.range.end))
        .collect()
}

/// The edit for the `NOT` at `level[k]` (token `n`), if all conditions hold.
fn anchor(terms: &Terms, region: &Region, level: &[usize], k: usize, n: usize) -> Option<Edit> {
    // 1
    if !terms.free_is(n, "NOT") || terms.glued(n) || terms.glued(n + 1) {
        return None;
    }
    // 2: n > 0 because a region never starts at the first token of the file
    let before = n - 1;
    let logical = n == region.start
        || ["AND", "OR", "EQUIV", "NOT"]
            .iter()
            .any(|w| terms.free_is(before, w))
        || (terms.kind(before) == LPAREN && !terms.nested_open(before))
        || (terms.kind(before) == COLON && before == region.start);
    if !logical {
        return None;
    }
    // 3 and 5: the first free IS at depth 0, with only operands before it
    let mut depth = 0u32;
    let mut is = None;
    for &j in &level[k + 1..] {
        match terms.kind(j) {
            LPAREN => depth += 1,
            RPAREN if depth == 0 => break,
            RPAREN => depth -= 1,
            _ if depth == 0 && terms.free_word(j) => {
                if terms.free_is(j, "IS") {
                    is = Some(j);
                    break;
                }
                if terms.reserved_not_arithmetic(j) {
                    break;
                }
            }
            _ => {}
        }
    }
    let is = is?;
    if terms.glued(is) || terms.glued(is + 1) {
        return None;
    }
    // 4 and the rest of 5
    let x = n + 1..is;
    if x.is_empty()
        || (terms.kind(x.start) == LPAREN && !terms.nested_open(x.start))
        || x.into_iter()
            .any(|j| matches!(terms.kind(j), PERIOD | COMMA | COLON | PRAGMA))
    {
        return None;
    }
    // 6
    let p = is + 1;
    let predicate = [
        "INITIAL",
        "BOUND",
        "ASSIGNED",
        "SUPPLIED",
        "REQUESTED",
        "NULL",
    ]
    .iter()
    .any(|w| terms.free_is(p, w))
        || (terms.free_is(p, "INSTANCE") && terms.free_is(p + 1, "OF"));
    if !predicate {
        return None;
    }
    // 7
    if terms.has_trailing_comment(n) && terms.has_trailing_comment(before) {
        return None;
    }
    // N goes without its comments, so it is removed and written anew.
    let mut with: Vec<Item> = (n + 1..=is)
        .map(|j| Item::Kept {
            token: TokenIndex(j as u32),
            glued: terms.glued(j),
        })
        .collect();
    with.push(Item::New {
        text: terms.text(n).to_string(),
        glued: false,
    });
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(n as u32),
        range: n..is + 1,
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
            "IF NOT lo_object IS BOUND.\nENDIF.\n",
            "IF lo_object IS NOT BOUND.\nENDIF.\n",
            &["NOT lo_object IS → lo_object IS +NOT"],
        );
        case(
            "IF lv_a = 1 AND NOT lt_items[ 1 ]-id IS INITIAL OR lv_b = 2.\nENDIF.\n",
            "IF lv_a = 1 AND lt_items[ 1 ]-id IS NOT INITIAL OR lv_b = 2.\nENDIF.\n",
            &["NOT lt_items [ 1 ] -id IS → lt_items [ 1 ] -id IS +NOT"],
        );
        case(
            "ASSERT NOT <ls_data> IS ASSIGNED.\n",
            "ASSERT <ls_data> IS NOT ASSIGNED.\n",
            &["NOT <ls_data> IS → <ls_data> IS +NOT"],
        );
        case(
            "LOOP AT lt_results ASSIGNING <ls_result> WHERE NOT obj_type IS INITIAL.\nENDLOOP.\n",
            "LOOP AT lt_results ASSIGNING <ls_result> WHERE obj_type IS NOT INITIAL.\nENDLOOP.\n",
            &["NOT obj_type IS → obj_type IS +NOT"],
        );
        case(
            "rv_bool = boolc( NOT lo_x IS INSTANCE OF cl_any ).\n",
            "rv_bool = boolc( lo_x IS NOT INSTANCE OF cl_any ).\n",
            &["NOT lo_x IS → lo_x IS +NOT"],
        );
        case(
            "SELECT * FROM t WHERE NOT f IS NULL INTO TABLE @lt_rows.\n",
            "SELECT * FROM t WHERE f IS NOT NULL INTO TABLE @lt_rows.\n",
            &["NOT f IS → f IS +NOT"],
        );
        case(
            "IF NOT \" still needed?\n   a IS INITIAL.\nENDIF.\n",
            "IF \" still needed?\n   a IS NOT INITIAL.\nENDIF.\n",
            &["NOT a IS → a IS +NOT"],
        );
    }

    #[test]
    fn the_examples_through_the_registered_rule_and_its_check() {
        for (before, after) in [
            (
                "IF NOT lo_object IS BOUND.\nENDIF.\n",
                "IF lo_object IS NOT BOUND.\nENDIF.\n",
            ),
            (
                "IF lv_a = 1 AND NOT lt_items[ 1 ]-id IS INITIAL OR lv_b = 2.\nENDIF.\n",
                "IF lv_a = 1 AND lt_items[ 1 ]-id IS NOT INITIAL OR lv_b = 2.\nENDIF.\n",
            ),
            (
                "ASSERT NOT <ls_data> IS ASSIGNED.\n",
                "ASSERT <ls_data> IS NOT ASSIGNED.\n",
            ),
            (
                "rv_bool = boolc( NOT lo_x IS INSTANCE OF cl_any ).\n",
                "rv_bool = boolc( lo_x IS NOT INSTANCE OF cl_any ).\n",
            ),
            (
                "SELECT * FROM t WHERE NOT f IS NULL INTO TABLE @lt_rows.\n",
                "SELECT * FROM t WHERE f IS NOT NULL INTO TABLE @lt_rows.\n",
            ),
            (
                "IF NOT \" still needed?\n   a IS INITIAL.\nENDIF.\n",
                "IF \" still needed?\n   a IS NOT INITIAL.\nENDIF.\n",
            ),
            (
                "IF NOT NOT a IS INITIAL.\nENDIF.\n",
                "IF NOT a IS NOT INITIAL.\nENDIF.\n",
            ),
            ("CHECK: NOT a IS INITIAL.\n", "CHECK: a IS NOT INITIAL.\n"),
            (
                "IF NOT ( a IS INITIAL ).\nENDIF.\n",
                "IF NOT ( a IS INITIAL ).\nENDIF.\n",
            ),
        ] {
            testing::registered(ID, before, after);
        }
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("IF NOT ( a IS INITIAL ).\nENDIF.\n");
        none("IF NOT a IS NOT INITIAL.\nENDIF.\n");
        none("IF NOT a IN lt_range.\nENDIF.\n");
        none("IF NOT a = b.\nENDIF.\n");
        none("IF a NOT IN lt_range.\nENDIF.\n");
    }

    #[test]
    fn the_inner_not_of_a_double_negation() {
        case(
            "IF NOT NOT a IS INITIAL.\nENDIF.\n",
            "IF NOT a IS NOT INITIAL.\nENDIF.\n",
            &["NOT a IS → a IS +NOT"],
        );
    }

    #[test]
    fn every_predicate_and_letter_case() {
        case(
            "if not a is initial and not b is bound or not c is assigned.\nendif.\n",
            "if a is not initial and b is not bound or c is not assigned.\nendif.\n",
            &[
                "not a is → a is +not",
                "not b is → b is +not",
                "not c is → c is +not",
            ],
        );
        case(
            "IF NOT p IS SUPPLIED AND NOT p IS REQUESTED.\nENDIF.\n",
            "IF p IS NOT SUPPLIED AND p IS NOT REQUESTED.\nENDIF.\n",
            &["NOT p IS → p IS +NOT", "NOT p IS → p IS +NOT"],
        );
        none("IF NOT a IS INITIAL_.\nENDIF.\n");
        none("IF NOT a IS INSTANCE.\nENDIF.\n");
        none("IF NOT a IS SOMETHING.\nENDIF.\n");
    }

    #[test]
    fn the_places_that_open_a_region() {
        case(
            "IF a = b.\nELSEIF NOT c IS INITIAL.\nENDIF.\n",
            "IF a = b.\nELSEIF c IS NOT INITIAL.\nENDIF.\n",
            &["NOT c IS → c IS +NOT"],
        );
        case(
            "WHILE NOT a IS INITIAL.\nENDWHILE.\n",
            "WHILE a IS NOT INITIAL.\nENDWHILE.\n",
            &["NOT a IS → a IS +NOT"],
        );
        case(
            "CHECK NOT a IS INITIAL.\n",
            "CHECK a IS NOT INITIAL.\n",
            &["NOT a IS → a IS +NOT"],
        );
        // the region of `CHECK:` starts at the colon; a `NOT` right behind
        // that colon is logical, one behind a comma or a later colon is not
        case(
            "CHECK: NOT a IS INITIAL.\n",
            "CHECK: a IS NOT INITIAL.\n",
            &["NOT a IS → a IS +NOT"],
        );
        none("CHECK: a = b, NOT c IS INITIAL.\n");
        none("CHECK a AND: NOT b IS INITIAL.\n");
        case(
            "CHECK: a = b AND NOT c IS INITIAL, d = e OR NOT f IS INITIAL.\n",
            "CHECK: a = b AND c IS NOT INITIAL, d = e OR f IS NOT INITIAL.\n",
            &["NOT c IS → c IS +NOT", "NOT f IS → f IS +NOT"],
        );
        case(
            "ASSERT ID z CONDITION NOT a IS INITIAL.\n",
            "ASSERT ID z CONDITION a IS NOT INITIAL.\n",
            &["NOT a IS → a IS +NOT"],
        );
        case(
            "WAIT UNTIL NOT a IS INITIAL UP TO 5 SECONDS.\n",
            "WAIT UNTIL a IS NOT INITIAL UP TO 5 SECONDS.\n",
            &["NOT a IS → a IS +NOT"],
        );
        case(
            "lv_x = COND #( WHEN NOT a IS INITIAL THEN 1 ELSE 2 ).\n",
            "lv_x = COND #( WHEN a IS NOT INITIAL THEN 1 ELSE 2 ).\n",
            &["NOT a IS → a IS +NOT"],
        );
        case(
            "rv = xsdbool( NOT a IS INITIAL OR NOT b IS INITIAL ).\n",
            "rv = xsdbool( a IS NOT INITIAL OR b IS NOT INITIAL ).\n",
            &["NOT a IS → a IS +NOT", "NOT b IS → b IS +NOT"],
        );
        case(
            "DELETE lt WHERE NOT a IS INITIAL.\n",
            "DELETE lt WHERE a IS NOT INITIAL.\n",
            &["NOT a IS → a IS +NOT"],
        );
        case(
            "IF a = 1 AND ( NOT b IS INITIAL OR c = 2 ).\nENDIF.\n",
            "IF a = 1 AND ( b IS NOT INITIAL OR c = 2 ).\nENDIF.\n",
            &["NOT b IS → b IS +NOT"],
        );
        case(
            "IF a = 1 EQUIV NOT b IS INITIAL.\nENDIF.\n",
            "IF a = 1 EQUIV b IS NOT INITIAL.\nENDIF.\n",
            &["NOT b IS → b IS +NOT"],
        );
    }

    #[test]
    fn operands_with_calls_selectors_offsets_and_arithmetic() {
        case(
            "IF NOT lo->get( 1 )-f IS INITIAL.\nENDIF.\n",
            "IF lo->get( 1 )-f IS NOT INITIAL.\nENDIF.\n",
            &["NOT lo -> get ( 1 ) -f IS → lo -> get ( 1 ) -f IS +NOT"],
        );
        case(
            "IF NOT ls_x-y+30(*) IS INITIAL.\nENDIF.\n",
            "IF ls_x-y+30(*) IS NOT INITIAL.\nENDIF.\n",
            &["NOT ls_x-y+30 ( * ) IS → ls_x-y+30 ( * ) IS +NOT"],
        );
        case(
            "IF NOT a + b IS INITIAL.\nENDIF.\n",
            "IF a + b IS NOT INITIAL.\nENDIF.\n",
            &["NOT a + b IS → a + b IS +NOT"],
        );
        case(
            "IF NOT a && b IS INITIAL.\nENDIF.\n",
            "IF a && b IS NOT INITIAL.\nENDIF.\n",
            &["NOT a && b IS → a && b IS +NOT"],
        );
        case(
            "IF NOT a * ( b + c ) IS INITIAL.\nENDIF.\n",
            "IF a * ( b + c ) IS NOT INITIAL.\nENDIF.\n",
            &["NOT a * ( b + c ) IS → a * ( b + c ) IS +NOT"],
        );
    }

    #[test]
    fn the_operand_must_be_a_single_operand() {
        // condition 4
        none("IF NOT ( a ) IS INITIAL.\nENDIF.\n");
        none("IF NOT IS INITIAL.\nENDIF.\n");
        // condition 5: operators, logical words, openers, enders
        none("IF NOT a = b IS INITIAL.\nENDIF.\n");
        none("IF NOT a EQ b IS INITIAL.\nENDIF.\n");
        none("IF NOT a AND b IS INITIAL.\nENDIF.\n");
        none("IF NOT and IS INITIAL.\nENDIF.\n");
        none("IF NOT a IN b IS INITIAL.\nENDIF.\n");
        none("IF NOT a BETWEEN b AND c IS INITIAL.\nENDIF.\n");
        // condition 5: a comma or a pragma, at any depth
        none("IF NOT lo->m( a, b ) IS INITIAL.\nENDIF.\n");
        none("IF NOT a ##PRAGMA IS INITIAL.\nENDIF.\n");
        none("IF NOT ##PRAGMA a IS INITIAL.\nENDIF.\n");
        // the IS lies behind the region
        none("lv_x = COND #( WHEN NOT a THEN b IS INITIAL ).\n");
        none("IF ( NOT a ) IS INITIAL.\nENDIF.\n");
    }

    #[test]
    fn a_not_that_is_not_logical() {
        none("IF a NOT BETWEEN b AND c.\nENDIF.\n");
        none("IF a IS NOT INITIAL.\nENDIF.\n");
        none("IF a = b NOT IS INITIAL.\nENDIF.\n");
        none("IF lv_a = ##PRAGMA NOT b IS INITIAL.\nENDIF.\n");
    }

    #[test]
    fn statements_and_brackets_without_a_region() {
        none("lo->m( NOT a IS INITIAL ).\n");
        none("lv_x = NOT a IS INITIAL.\n");
        none("DATA lv TYPE i VALUE NOT a IS INITIAL.\n");
        none("IF lo->m( NOT a IS INITIAL ) = abap_true.\nENDIF.\n");
        none("IF lt[ NOT a IS INITIAL ] = b.\nENDIF.\n");
        none("DEFINE m.\n  IF NOT a IS INITIAL.\n  ENDIF.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn glued_tokens() {
        none("IF NOT(a) IS INITIAL.\nENDIF.\n");
        none("IF NOT a IS(INITIAL).\nENDIF.\n");
        none("IF lo->not a IS INITIAL.\nENDIF.\n");
    }

    #[test]
    fn the_comments_of_the_moved_token() {
        // leading comments of NOT go to the first token of X, trailing ones
        // to the token before NOT
        case(
            "IF a = 1 AND \" lead\n   NOT b IS INITIAL.\nENDIF.\n",
            "IF a = 1 AND \" lead\n   b IS NOT INITIAL.\nENDIF.\n",
            &["NOT b IS → b IS +NOT"],
        );
        // the comments of IS and P stay with them
        case(
            "IF NOT a IS \" is\n   INITIAL.\nENDIF.\n",
            "IF a IS \" is\nNOT INITIAL.\nENDIF.\n",
            &["NOT a IS → a IS +NOT"],
        );
        // condition 7: two end-of-line comments cannot meet
        none("IF a = 1 AND \" one\n   NOT \" two\n   b IS INITIAL.\nENDIF.\n");
        none("IF \" one\n   NOT \" two\n   a IS INITIAL.\nENDIF.\n");
    }

    #[test]
    fn a_mixed_statement_yields_the_right_subset() {
        case(
            "IF NOT a IS INITIAL AND NOT b IS NOT INITIAL AND NOT ( c IS INITIAL ) AND NOT d IS BOUND.\nENDIF.\n",
            "IF a IS NOT INITIAL AND NOT b IS NOT INITIAL AND NOT ( c IS INITIAL ) AND d IS NOT BOUND.\nENDIF.\n",
            &["NOT a IS → a IS +NOT", "NOT d IS → d IS +NOT"],
        );
    }
}
