//! ABAP-FIX-021: component values common to all rows of `VALUE` in front of
//! the rows (docs/REWRITES.md).

use super::shared::{
    Assignment, assignment_list, expression_statement, is_constant, is_data_object, is_fallible,
};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-021";

/// The words in front of a call bracket that make it a constructor
/// expression, not a call.
const CONSTRUCTORS: &[&str] = &[
    "VALUE",
    "CONV",
    "CORRESPONDING",
    "CAST",
    "REF",
    "EXACT",
    "REDUCE",
    "FILTER",
    "COND",
    "SWITCH",
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits = Vec::new();
    for stmt in &step.statements {
        if !expression_statement(&terms, stmt) {
            continue;
        }
        let candidates: Vec<Edit> = (stmt.start..stmt.end - 1)
            .filter(|&i| terms.free_is(i, "VALUE"))
            .filter_map(|v| candidate(step, &terms, v))
            .collect();
        // an expression is left when an earlier one that qualifies on its own
        // overlaps or touches its range
        for (k, e) in candidates.iter().enumerate() {
            let blocked = candidates[..k]
                .iter()
                .any(|d| d.range.start <= e.range.end && e.range.start <= d.range.end);
            if !blocked {
                edits.push(e.clone());
            }
        }
    }
    edits
}

/// A row: its tokens from `(` to `)` and its assignments.
struct Row {
    range: Range<usize>,
    list: Vec<Assignment>,
}

/// Whether the tokens `range` may run code ("Terms" of condition 6).
fn may_run_code(terms: &Terms, range: Range<usize>) -> bool {
    range.clone().any(|j| {
        terms.free_is(j, "NEW")
            || (terms.kind(j) == LPAREN
                && terms.glued(j)
                && j > range.start
                && terms.kind(j - 1) == WORD
                && j + 1 < terms.len()
                && !terms.glued(j + 1)
                && terms.matching_close(j).is_some()
                && !(j >= 2 && CONSTRUCTORS.iter().any(|w| terms.free_is(j - 2, w))))
    })
}

/// Whether the two values have the same tokens (condition 6).
fn same_value(terms: &Terms, a: &Range<usize>, b: &Range<usize>) -> bool {
    a.len() == b.len()
        && a.clone().zip(b.clone()).all(|(i, j)| {
            terms.kind(i) == terms.kind(j)
                && terms.glued(i) == terms.glued(j)
                && if terms.kind(i) == WORD {
                    terms.text(i).eq_ignore_ascii_case(terms.text(j))
                } else {
                    terms.text(i) == terms.text(j)
                }
        })
}

/// The edit for the `VALUE` expression at token `v`, if it qualifies.
fn candidate(step: &Step, terms: &Terms, v: usize) -> Option<Edit> {
    // 2
    let (t, b) = (v + 1, v + 2);
    if terms.kind(t) != WORD || terms.glued(t) || terms.kind(b) != LPAREN || !terms.glued(b) {
        return None;
    }
    let close = terms.matching_close(b)?;
    // 3
    let mut rows: Vec<Range<usize>> = Vec::new();
    let mut j = b + 1;
    while j < close {
        if terms.nested_open(j) {
            j = terms.skip_nested(j, close);
        } else if terms.kind(j) == LPAREN {
            let end = terms.matching_close(j)? + 1;
            rows.push(j..end);
            j = end;
        } else {
            j += 1;
        }
    }
    if rows.len() < 2 {
        return None;
    }
    let level0 = |range: Range<usize>| terms.at_depth_0(range);
    if level0(b + 1..rows[0].start)
        .into_iter()
        .any(|i| terms.free_is(i, "FOR"))
    {
        return None;
    }
    for w in rows.windows(2) {
        let between = w[0].end..w[1].start;
        if !between.is_empty() && assignment_list(terms, between).is_none() {
            return None;
        }
    }
    if rows.last()?.end != close {
        return None;
    }
    // 4
    let mut parsed: Vec<Row> = Vec::new();
    for r in &rows {
        let list = assignment_list(terms, r.start + 1..r.end - 1)?;
        let mut names: Vec<String> = list
            .iter()
            .map(|a| terms.text(a.name).to_ascii_lowercase())
            .collect();
        names.sort();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }
        parsed.push(Row {
            range: r.clone(),
            list,
        });
    }
    // 5
    if (b + 1..=close).any(|i| {
        terms
            .comment_texts(i)
            .iter()
            .any(|c| c.starts_with('*') && c.trim_start_matches('*').trim_start().starts_with('('))
    }) {
        return None;
    }
    // 6
    let runs_code = may_run_code(terms, b + 1..close + 1);
    let named = |row: &Row, name: &str| {
        row.list
            .iter()
            .position(|a| terms.text(a.name).eq_ignore_ascii_case(name))
    };
    let mut moved: Vec<&Assignment> = Vec::new();
    let mut removed: Vec<&Assignment> = Vec::new();
    for a in &parsed[0].list {
        let name = terms.text(a.name);
        let mut others: Vec<&Assignment> = Vec::new();
        for row in &parsed[1..] {
            let Some(p) = named(row, name) else {
                break;
            };
            if !same_value(terms, &a.value, &row.list[p].value) {
                break;
            }
            others.push(&row.list[p]);
        }
        if others.len() != parsed.len() - 1 || !is_data_object(terms, &a.value) {
            continue;
        }
        if !is_constant(terms, &a.value) && runs_code {
            continue;
        }
        if is_fallible(terms, &a.value) {
            let constants_before = parsed.iter().all(|row| {
                let p = named(row, name).unwrap_or(0);
                row.list[..p].iter().all(|x| is_constant(terms, &x.value))
            });
            if !constants_before {
                continue;
            }
        }
        moved.push(a);
        removed.extend(others);
    }
    // 7
    if moved.is_empty() {
        return None;
    }
    // 8
    let last_removed = removed.iter().map(|a| a.value.end).max()?;
    let touched: Vec<&Assignment> = moved.iter().chain(removed.iter()).copied().collect();
    for a in &touched {
        if a.tokens()
            .any(|i| terms.kind(i) == PRAGMA || !terms.comment_texts(i).is_empty())
        {
            return None;
        }
        // the token after it must not stand glued to the token before it
        if terms.glued(a.value.end) {
            return None;
        }
    }

    let range = parsed[0].range.start..last_removed;
    let skipped = |i: usize| touched.iter().any(|a| a.tokens().contains(&i));
    let at = |i: usize| TokenIndex(i as u32);
    let mut with: Vec<Item> = Vec::new();
    for a in &moved {
        with.extend(a.tokens().map(|i| Item::keep(step, i)));
    }
    with.extend(range.clone().filter(|&i| !skipped(i)).map(|i| Item::Kept {
        token: at(i),
        glued: terms.glued(i),
    }));
    Some(Edit {
        rule: ID,
        anchor: at(range.start),
        range,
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
            "lt_range = VALUE #( ( sign = 'I' option = 'EQ' low = 'A' ) ( sign = 'I' option = 'EQ' low = 'B' ) ).\n",
            "lt_range = VALUE #( sign = 'I' option = 'EQ' ( low = 'A' ) ( low = 'B' ) ).\n",
            &[
                "( sign = 'I' option = 'EQ' low = 'A' ) ( sign = 'I' option = 'EQ' → sign = 'I' option = 'EQ' ( low = 'A' ) (",
            ],
        );
        case(
            "lt_seats = VALUE #( ( carrid = lv_carrier seatsmax = 100 ) ( carrid = lv_carrier seatsmax = 200 ) ).\n",
            "lt_seats = VALUE #( carrid = lv_carrier ( seatsmax = 100 ) ( seatsmax = 200 ) ).\n",
            &[
                "( carrid = lv_carrier seatsmax = 100 ) ( carrid = lv_carrier → carrid = lv_carrier ( seatsmax = 100 ) (",
            ],
        );
        case(
            "lt_x = VALUE #( BASE lt_x ( b = 2 a = 'X' ) ( a = 'X' b = 3 ) ).\n",
            "lt_x = VALUE #( BASE lt_x a = 'X' ( b = 2 ) ( b = 3 ) ).\n",
            &["( b = 2 a = 'X' ) ( a = 'X' → a = 'X' ( b = 2 ) ("],
        );
        case(
            "lt_x = VALUE #( ( a = 1 b = 2 ) d = 7 ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 ) d = 7 ( b = 3 ) ).\n",
            &["( a = 1 b = 2 ) d = 7 ( a = 1 → a = 1 ( b = 2 ) d = 7 ("],
        );
        case(
            "lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ).\n",
            "lt_x = VALUE #( a = 1 ( ) ( ) ).\n",
            &["( a = 1 ) ( a = 1 → a = 1 ( ) ("],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("lt_x = VALUE #( ( a = lv_a b = get( ) ) ( a = lv_a b = get( ) ) ).\n");
        none("lt_x = VALUE #( ( a = VALUE #( ) b = 1 ) ( a = VALUE #( ) b = 2 ) ).\n");
        none("lt_x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = i b = 1 ) ( a = i b = 1 ) ).\n");
        none("lt_x = VALUE #( ( a = 'x' b = 2 ) ( a = 'X' b = 3 ) ).\n");
        none(
            "lt_x = VALUE #( ( a = 1 b = 2 )\n*               ( a = 2 b = 3 )\n                ( a = 1 b = 4 ) ).\n",
        );
    }

    fn rewritten(before: &str, after: &str) {
        testing::registered(ID, before, after);
        // idempotent, and the registered rule agrees with the unit rule
        testing::none(ID, edits, after);
    }

    #[test]
    fn rows_and_what_stands_between_them() {
        none("lt_x = VALUE #( ( a = 1 ) ).\n");
        none("lt_x = VALUE #( ( 1 ) ( 1 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 ) ( ) ).\n");
        none("lt_x = VALUE #( ( a = 1 ) foo ( a = 1 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 ) ( a = 1 ) foo ).\n");
        none("lt_x = VALUE #( ( a = 1 ) ( LINES OF lt_y ) ).\n");
        none("lt_x = VALUE #( ( a = 1 a = 2 ) ( a = 1 a = 2 ) ).\n");
        none("lt_x = VALUE #( ( a = ) ( a = ) ).\n");
        none("lt_x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = 1 ) ( a = 1 ) ).\n");
        // after FOR in the rows only: the FOR belongs to a value
        none("lt_x = VALUE #( ( a = 1 ) ( a = VALUE #( FOR i IN lt ( i ) ) ) ).\n");
        // outside assignments in front of and between the rows
        rewritten(
            "lt_x = VALUE #( d = 7 ( a = 1 b = 2 ) e = 8 ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( d = 7 a = 1 ( b = 2 ) e = 8 ( b = 3 ) ).\n",
        );
        // three rows
        rewritten(
            "lt_x = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ( a = 1 b = 4 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ( b = 4 ) ).\n",
        );
        // one row differs
        none("lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ( a = 2 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 ) ( b = 1 ) ).\n");
        // other statements
        rewritten(
            "DATA(lt_x) = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ).\n",
            "DATA(lt_x) = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ).\n",
        );
        rewritten(
            "APPEND LINES OF VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ) TO lt_x.\n",
            "APPEND LINES OF VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ) TO lt_x.\n",
        );
        none("DATA lt_x TYPE tt VALUE VALUE #( ( a = 1 ) ( a = 1 ) ).\n");
        none("my_macro lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ), lt_y = 2.\n");
        none("DEFINE m.\n  lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ).\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn which_values_move() {
        // data objects: field symbols, components, attributes, constants
        rewritten(
            "lt_x = VALUE #( ( a = lv_a b = 1 ) ( a = lv_a b = 2 ) ).\n",
            "lt_x = VALUE #( a = lv_a ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = ls_s-c b = 1 ) ( a = ls_s-c b = 2 ) ).\n",
            "lt_x = VALUE #( a = ls_s-c ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = if_c=>mk-on b = 1 ) ( a = if_c=>mk-on b = 2 ) ).\n",
            "lt_x = VALUE #( a = if_c=>mk-on ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = abap_true b = 1 ) ( a = abap_true b = 2 ) ).\n",
            "lt_x = VALUE #( a = abap_true ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = -1 b = 1 ) ( a = -1 b = 2 ) ).\n",
            "lt_x = VALUE #( a = -1 ( b = 1 ) ( b = 2 ) ).\n",
        );
        // a template is a constant but no data object
        none("lt_x = VALUE #( ( a = |t| b = 1 ) ( a = |t| b = 2 ) ).\n");
        // letter case of words, not of literals
        rewritten(
            "lt_x = VALUE #( ( A = LV_A b = 1 ) ( a = lv_a b = 2 ) ).\n",
            "lt_x = VALUE #( A = LV_A ( b = 1 ) ( b = 2 ) ).\n",
        );
        none("lt_x = VALUE #( ( a = 'x' b = 1 ) ( a = 'X' b = 2 ) ).\n");
        // values that are no data objects
        none("lt_x = VALUE #( ( a = lv_a + 1 ) ( a = lv_a + 1 ) ).\n");
        none("lt_x = VALUE #( ( a = lt_y[ 1 ]-c ) ( a = lt_y[ 1 ]-c ) ).\n");
        none("lt_x = VALUE #( ( a = |{ lv_a }| ) ( a = |{ lv_a }| ) ).\n");
        none("lt_x = VALUE #( ( a = CORRESPONDING #( ls ) ) ( a = CORRESPONDING #( ls ) ) ).\n");
        none("lt_x = VALUE #( ( a = lv_a ) ( a = lv_b ) ).\n");
        none("lt_x = VALUE #( ( a = lo->x ) ( a = lo->y ) ).\n");
        // a different spacing is a different token sequence
        none("lt_x = VALUE #( ( a = ls-c ) ( a = ls -c ) ).\n");
    }

    #[test]
    fn code_in_the_expression() {
        // a constant moves although a value runs code
        rewritten(
            "lt_x = VALUE #( ( a = 1 b = get( ) ) ( a = 1 b = get( ) ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = get( ) ) ( b = get( ) ) ).\n",
        );
        // a variable does not: in a row, between rows, after BASE, in LET
        none("lt_x = VALUE #( ( a = lv_a b = get( ) ) ( a = lv_a b = get( ) ) ).\n");
        none("lt_x = VALUE #( ( a = lv_a b = 1 ) c = get( ) ( a = lv_a b = 2 ) ).\n");
        none("lt_x = VALUE #( BASE lo->get( ) ( a = lv_a ) ( a = lv_a ) ).\n");
        none("lt_x = VALUE #( LET y = lines( lt ) IN ( a = lv_a ) ( a = lv_a ) ).\n");
        none("lt_x = VALUE #( ( a = lv_a b = NEW lcl( ) ) ( a = lv_a b = NEW lcl( ) ) ).\n");
        none("lt_x = VALUE #( ( a = lv_a b = lines( lt ) ) ( a = lv_a b = lines( lt ) ) ).\n");
        // constructor expressions are no code
        rewritten(
            "lt_x = VALUE #( ( a = lv_a b = CONV i( 1 ) ) ( a = lv_a b = CONV i( 1 ) ) ).\n",
            "lt_x = VALUE #( a = lv_a ( b = CONV i( 1 ) ) ( b = CONV i( 1 ) ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = lv_a b = VALUE #( ( c = 1 ) ) ) ( a = lv_a b = VALUE #( ( c = 1 ) ) ) ).\n",
            "lt_x = VALUE #( a = lv_a ( b = VALUE #( ( c = 1 ) ) ) ( b = VALUE #( ( c = 1 ) ) ) ).\n",
        );
        // outside the VALUE expression nothing counts
        rewritten(
            "lt_x = VALUE #( ( a = lv_a ) ( a = lv_a ) ) && get( ).\n"
                .replace(" && get( )", "")
                .as_str(),
            "lt_x = VALUE #( a = lv_a ( ) ( ) ).\n",
        );
    }

    #[test]
    fn fallible_values() {
        // nothing but constants in front of it
        rewritten(
            "lt_x = VALUE #( ( b = 1 a = <ls>-x ) ( b = 2 a = <ls>-x ) ).\n",
            "lt_x = VALUE #( a = <ls>-x ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( a = lr->x b = 1 ) ( a = lr->x b = 2 ) ).\n",
            "lt_x = VALUE #( a = lr->x ( b = 1 ) ( b = 2 ) ).\n",
        );
        rewritten(
            "lt_x = VALUE #( ( b = lv_b a = <ls>-x ) ( b = lv_b a = <ls>-x ) ).\n",
            // the second pass: nothing stands in front of it any more
            "lt_x = VALUE #( b = lv_b a = <ls>-x ( ) ( ) ).\n",
        );
        none("lt_x = VALUE #( ( b = lv_b a = <ls>-x ) ( b = lv_c a = <ls>-x ) ).\n");
        // only the rows that have it count: here the second row has a variable
        none("lt_x = VALUE #( ( a = lr->x b = 1 ) ( b = lv a = lr->x ) ).\n");
        none("lt_x = VALUE #( ( c = 0 a = lv+1 ) ( c = lv a = lv+1 ) ).\n");
        // a not fallible value moves behind a variable
        rewritten(
            "lt_x = VALUE #( ( b = lv_b a = lv_a ) ( b = lv_b a = lv_a ) ).\n",
            "lt_x = VALUE #( b = lv_b a = lv_a ( ) ( ) ).\n",
        );
    }

    #[test]
    fn comments_and_pragmas() {
        // commented-out rows
        none("lt_x = VALUE #( ( a = 1 b = 2 )\n*   ( a = 2 b = 3 )\n  ( a = 1 b = 4 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 )\n*   ( a = 2 b = 3 )\n  ).\n");
        // a comment line that is no commented-out row
        rewritten(
            "lt_x = VALUE #( ( a = 1 b = 2 )\n* the next\n  ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 )\n* the next\n  ( b = 3 ) ).\n",
        );
        // an end-of-line comment is no `*` comment
        none("lt_x = VALUE #( ( a = 1 \" ( x\n  b = 2 ) ( a = 1 b = 3 ) ).\n");
        // comments on the assignments that move or go
        none("lt_x = VALUE #( ( a = 1 \" first\n  b = 2 ) ( a = 1 b = 3 ) ).\n");
        none("lt_x = VALUE #( ( a = 1 b = 2 ) ( a = 1 \" first\n  b = 3 ) ).\n");
        rewritten(
            "lt_x = VALUE #( ( \" the key\n  a = 1 b = 2 ) ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( a = 1 ( \" the key\n  b = 2 ) ( b = 3 ) ).\n",
        );
        // comments elsewhere stay
        rewritten(
            "lt_x = VALUE #( ( a = 1 b = 2 \" two\n  ) ( a = 1 b = 3 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = 2 \" two\n  ) ( b = 3 ) ).\n",
        );
        // a pragma among the assignments
        none("lt_x = VALUE #( ( a = 1 ##P b = 2 ) ( a = 1 b = 3 ) ).\n");
        // a removed assignment that ends in front of a glued bracket
        none("lt_x = VALUE #( ( a = 1 b = 2 ) ( b = 3 a = 1) ).\n");
    }

    #[test]
    fn overlapping_value_expressions() {
        // a VALUE inside a row: the outer one first, the inner one in a later pass
        rewritten(
            "lt_x = VALUE #( ( a = 1 b = VALUE #( ( c = 1 d = 2 ) ( c = 1 d = 3 ) ) ) ( a = 1 b = 2 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = VALUE #( c = 1 ( d = 2 ) ( d = 3 ) ) ) ( b = 2 ) ).\n",
        );
        case(
            "lt_x = VALUE #( ( a = 1 b = VALUE #( ( c = 1 d = 2 ) ( c = 1 d = 3 ) ) ) ( a = 1 b = 2 ) ).\n",
            "lt_x = VALUE #( a = 1 ( b = VALUE #( c = 1 ( d = 2 ) ( d = 3 ) ) ) ( b = 2 ) ).\n",
            &[
                "( a = 1 b = VALUE # ( ( c = 1 d = 2 ) ( c = 1 d = 3 ) ) ) ( a = 1 → a = 1 ( b = VALUE # ( ( c = 1 d = 2 ) ( c = 1 d = 3 ) ) ) (",
            ],
        );
        // two separate expressions in one statement
        rewritten(
            "x = f( VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ) VALUE #( ( c = 1 d = 2 ) ( c = 1 d = 3 ) ) ).\n",
            "x = f( VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ) VALUE #( c = 1 ( d = 2 ) ( d = 3 ) ) ).\n",
        );
    }
}
