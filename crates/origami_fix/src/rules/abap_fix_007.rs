//! ABAP-FIX-007: no brackets around a whole logical expression
//! (docs/REWRITES.md).

use super::terms::{Region, Terms};
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-007";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits = Vec::new();
    for stmt in &step.statements {
        for region in terms.regions(stmt) {
            if let Some((l, m)) = pair(&terms, stmt, &region) {
                edits.extend([l, m].map(|i| Edit {
                    rule: ID,
                    anchor: TokenIndex(i as u32),
                    range: i..i + 1,
                    with: Vec::new(),
                }));
            }
        }
    }
    edits.sort_by_key(|e| e.range.start);
    edits
}

/// The brackets `(` and `)` that region `r` can lose.
fn pair(terms: &Terms, stmt: &Range<usize>, r: &Region) -> Option<(usize, usize)> {
    // 1
    let l = r.start;
    if l >= stmt.end - 1 || terms.kind(l) != LPAREN || terms.nested_open(l) {
        return None;
    }
    // 2
    if terms.free_is(l - 1, "WHERE") && innermost_bracket_is_nested(terms, stmt, l - 1) {
        return None;
    }
    // 3
    let m = terms.matching_close(l)?;
    if terms.kind(m) != RPAREN || m >= r.end || !(m + 1..r.end).all(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    // 4
    if m == l + 1 || terms.data_object(l + 1) == Some(m) {
        return None;
    }
    if terms.kind(l + 1) == LPAREN
        && !terms.nested_open(l + 1)
        && terms.matching_close(l + 1) == Some(m - 1)
    {
        return None;
    }
    // 5
    let after = m + 1;
    if terms.glued(l + 1)
        || terms.glued(m)
        || (terms.glued(after) && !matches!(terms.kind(after), PERIOD | COMMA))
    {
        return None;
    }
    // 6
    if terms.has_trailing_comment(l) && terms.has_trailing_comment(l - 1) {
        return None;
    }
    if terms.has_trailing_comment(m) && terms.has_trailing_comment(m - 1) {
        return None;
    }
    if terms.glued(after) && (terms.has_leading_comment(m) || terms.has_trailing_comment(m - 1)) {
        return None;
    }
    Some((l, m))
}

/// Whether the bracket that encloses token `i` most closely is nested
/// ("Terms").
fn innermost_bracket_is_nested(terms: &Terms, stmt: &Range<usize>, i: usize) -> bool {
    let mut open: Vec<bool> = Vec::new();
    for j in stmt.start..i {
        match terms.kind(j) {
            LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => open.push(terms.nested_open(j)),
            RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => {
                open.pop();
            }
            _ => {}
        }
    }
    open.last() == Some(&true)
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    const PAIR: &[&str] = &["( → ", ") → "];

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "IF ( sy-subrc <> 0 ).\nENDIF.\n",
            "IF sy-subrc <> 0.\nENDIF.\n",
            PAIR,
        );
        case(
            "IF a = 1.\nELSEIF ( a = b AND c = d ).\nENDIF.\n",
            "IF a = 1.\nELSEIF a = b AND c = d.\nENDIF.\n",
            PAIR,
        );
        case(
            "IF ( response IS NOT INITIAL AND ( status = 200 OR status = 201 ) ).\nENDIF.\n",
            "IF response IS NOT INITIAL AND ( status = 200 OR status = 201 ).\nENDIF.\n",
            PAIR,
        );
        case(
            "IF ( lo_obj->is_valid( ) ).\nENDIF.\n",
            "IF lo_obj->is_valid( ).\nENDIF.\n",
            PAIR,
        );
        case(
            "DELETE result WHERE ( status GE 200 AND status LT 300 ).\n",
            "DELETE result WHERE status GE 200 AND status LT 300.\n",
            PAIR,
        );
        case(
            "LOOP AT itab INTO wa WHERE ( a = 1 ) GROUP BY wa-b INTO DATA(group).\nENDLOOP.\n",
            "LOOP AT itab INTO wa WHERE a = 1 GROUP BY wa-b INTO DATA(group).\nENDLOOP.\n",
            PAIR,
        );
        case(
            "SELECT id FROM t WHERE ( id >= 1 AND id <= 4 ) INTO TABLE @it.\n",
            "SELECT id FROM t WHERE id >= 1 AND id <= 4 INTO TABLE @it.\n",
            PAIR,
        );
        case(
            "x = COND #( WHEN ( a = b ) THEN 1 ELSE 2 ).\n",
            "x = COND #( WHEN a = b THEN 1 ELSE 2 ).\n",
            PAIR,
        );
        case(
            "x = xsdbool( ( a < b ) ).\n",
            "x = xsdbool( a < b ).\n",
            PAIR,
        );
        case(
            "IF ( a = xsdbool( ( b < c ) ) ).\nENDIF.\n",
            "IF a = xsdbool( b < c ).\nENDIF.\n",
            &["( → ", "( → ", ") → ", ") → "],
        );
        case(
            "IF ( \" still needed?\n             a = b ).\nENDIF.\n",
            "IF \" still needed?\n             a = b.\nENDIF.\n",
            PAIR,
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("IF ( a = b ) AND ( c = d ).\nENDIF.\n");
        none("IF NOT ( a = b ).\nENDIF.\n");
        none("IF ( ( a = b ) ).\nENDIF.\n");
        none("LOOP AT itab INTO wa WHERE (lv_cond).\nENDLOOP.\n");
        none("x = VALUE #( FOR w IN itab WHERE ( a = 1 ) ( w ) ).\n");
        none("IF ( a = b \" still needed?\n   ).\nENDIF.\n");
    }

    #[test]
    fn brackets_that_do_not_enclose_the_whole_region() {
        none("IF a = b AND ( c = d OR e = f ).\nENDIF.\n");
        none("IF ( a + b ) = c.\nENDIF.\n");
        none("IF ( a = b ) OR c = d.\nENDIF.\n");
        none("IF a = b OR ( c = d ).\nENDIF.\n");
        none("IF ( a = b ) AND ( c = d ) OR ( e = f ).\nENDIF.\n");
    }

    #[test]
    fn nested_brackets_each_by_their_own_pair() {
        // two pairs in one region: only the outer encloses all of it
        case(
            "IF ( ( a = b ) AND ( c = d ) ).\nENDIF.\n",
            "IF ( a = b ) AND ( c = d ).\nENDIF.\n",
            PAIR,
        );
        // a pair inside the operand of a nested call
        case(
            "IF ( lo->m( xsdbool( ( a = b ) ) ) ).\nENDIF.\n",
            "IF lo->m( xsdbool( a = b ) ).\nENDIF.\n",
            &["( → ", "( → ", ") → ", ") → "],
        );
        // two regions in one statement
        case(
            "x = COND #( WHEN ( a = b ) THEN 1 WHEN ( c = d ) THEN 2 ELSE 3 ).\n",
            "x = COND #( WHEN a = b THEN 1 WHEN c = d THEN 2 ELSE 3 ).\n",
            &["( → ", ") → ", "( → ", ") → "],
        );
        // double brackets: the content is enclosed by one pair
        none("x = xsdbool( ( ( a < b ) ) ).\n");
    }

    #[test]
    fn the_regions_of_the_statements() {
        for (before, after) in [
            ("WHILE ( a = b ).\nENDWHILE.\n", "WHILE a = b.\nENDWHILE.\n"),
            ("CHECK ( a = b ).\n", "CHECK a = b.\n"),
            ("ASSERT ( a = b ).\n", "ASSERT a = b.\n"),
            (
                "ASSERT ID z CONDITION ( a = b ).\n",
                "ASSERT ID z CONDITION a = b.\n",
            ),
            (
                "WAIT UNTIL ( a = b ) UP TO 5 SECONDS.\n",
                "WAIT UNTIL a = b UP TO 5 SECONDS.\n",
            ),
            (
                "MODIFY itab FROM wa TRANSPORTING a WHERE ( a = 1 ).\n",
                "MODIFY itab FROM wa TRANSPORTING a WHERE a = 1.\n",
            ),
            (
                "UPDATE t SET a = 1 WHERE ( b = 2 ).\n",
                "UPDATE t SET a = 1 WHERE b = 2.\n",
            ),
            (
                "SELECT a FROM t INNER JOIN u ON ( t~a = u~a ) INTO TABLE @it.\n",
                "SELECT a FROM t INNER JOIN u ON t~a = u~a INTO TABLE @it.\n",
            ),
            (
                "SELECT a FROM t GROUP BY a HAVING ( COUNT( * ) > 1 ) INTO TABLE @it.\n",
                "SELECT a FROM t GROUP BY a HAVING COUNT( * ) > 1 INTO TABLE @it.\n",
            ),
            (
                "x = REDUCE i( INIT s = 0 FOR j = 1 UNTIL ( j > 5 ) NEXT s += j ).\n",
                "x = REDUCE i( INIT s = 0 FOR j = 1 UNTIL j > 5 NEXT s += j ).\n",
            ),
            (
                "x = REDUCE i( INIT s = 0 FOR j = 1 WHILE ( j < 5 ) NEXT s += j ).\n",
                "x = REDUCE i( INIT s = 0 FOR j = 1 WHILE j < 5 NEXT s += j ).\n",
            ),
            ("x = boolc( ( a = b ) ).\n", "x = boolc( a = b ).\n"),
        ] {
            case(before, after, PAIR);
        }
    }

    #[test]
    fn the_where_of_a_nested_bracket_is_left() {
        none("x = FILTER #( itab WHERE ( a = 1 ) ).\n");
        none("x = VALUE #( FOR w IN itab WHERE ( a = 1 ) ( w ) ).\n");
        // the region runs to the end of the bracket: ( i ) is part of it
        none("x = VALUE #( FOR i = 0 UNTIL ( i > 5 ) ( i ) ).\n");
        none("SELECT a FROM t WHERE a IN ( SELECT a FROM u WHERE ( b = 1 ) ) INTO TABLE @it.\n");
        // the WHERE of the statement itself is not nested
        case(
            "LOOP AT itab INTO wa WHERE ( a = 1 ).\nENDLOOP.\n",
            "LOOP AT itab INTO wa WHERE a = 1.\nENDLOOP.\n",
            PAIR,
        );
    }

    #[test]
    fn dynamic_conditions_and_data_objects() {
        none("LOOP AT itab INTO wa WHERE ( lv_cond ).\nENDLOOP.\n");
        none("IF ( lv_flag ).\nENDIF.\n");
        none("IF ( lo->flag ).\nENDIF.\n");
        none("IF ( ls-flag ).\nENDIF.\n");
        none("IF ( 1 ).\nENDIF.\n");
        none("IF ( 'X' ).\nENDIF.\n");
        none("IF ( ).\nENDIF.\n");
        // a call or a table expression is no data object
        case(
            "IF ( lo->is_valid( ) ).\nENDIF.\n",
            "IF lo->is_valid( ).\nENDIF.\n",
            PAIR,
        );
        case(
            "IF ( lt_tab[ 1 ]-flag ).\nENDIF.\n",
            "IF lt_tab[ 1 ]-flag.\nENDIF.\n",
            PAIR,
        );
    }

    #[test]
    fn glue() {
        // the token after ( is glued
        none("IF (a = b ).\nENDIF.\n");
        // ) is glued
        none("IF ( a = b).\nENDIF.\n");
        // a glued ( is a call, not a logical bracket
        none("if(a = b ).\n");
        // the token after ) is glued, unless it is a period or a comma
        none("x = xsdbool( ( a < b )).\n");
    }

    #[test]
    fn pragmas_after_the_brackets() {
        case(
            "IF ( a = b ) ##NEEDED.\nENDIF.\n",
            "IF a = b ##NEEDED.\nENDIF.\n",
            PAIR,
        );
        none("IF ( a = b )##NEEDED.\nENDIF.\n");
    }

    #[test]
    fn comments() {
        // a comment line before the ( leads the first token of the content
        case(
            "IF\n  \" lead\n  ( a = b ).\nENDIF.\n",
            "IF\n  \" lead\n  a = b.\nENDIF.\n",
            PAIR,
        );
        // a comment line before the ) leads the token after it
        case(
            "IF ( a = b\n  \" lead\n  ) ##NEEDED.\nENDIF.\n",
            "IF a = b\n  \" lead\n  ##NEEDED.\nENDIF.\n",
            PAIR,
        );
        // a comment behind the ) trails the content
        case(
            "IF ( a = b ) \" tail\n  .\nENDIF.\n",
            "IF a = b \" tail\n  .\nENDIF.\n",
            PAIR,
        );
        // condition 6
        none("IF \" c\n  ( \" d\n  a = b ).\nENDIF.\n");
        none("IF ( a = b \" c\n  ) \" d\n  .\nENDIF.\n");
        none("IF ( a = b \" c\n  ).\nENDIF.\n");
        none("IF ( a = b\n  \" lead\n  ).\nENDIF.\n");
    }

    #[test]
    fn several_statements() {
        case(
            "IF ( a = b ).\n  x = xsdbool( ( c < d ) ).\n  IF ( e = f ) AND g = h.\n  ENDIF.\nENDIF.\n",
            "IF a = b.\n  x = xsdbool( c < d ).\n  IF ( e = f ) AND g = h.\n  ENDIF.\nENDIF.\n",
            &["( → ", ") → ", "( → ", ") → "],
        );
    }

    #[test]
    fn statements_out_of_scope_and_verbatim_regions() {
        none("my_macro IF ( a = b ).\n");
        none("DATA a TYPE i VALUE IF ( a = b ).\n");
        none("DEFINE m.\n  IF ( &1 = &2 ).\n  ENDIF.\nEND-OF-DEFINITION.\n");
        // a chain: ABAP-FIX-003 removes the colon first
        none("CHECK: ( a = b ).\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-001 and ABAP-FIX-002 work inside the brackets as well
        testing::together(
            &["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-007"],
            None,
            "IF ( NOT a IS INITIAL ).\nENDIF.\n",
            "IF a IS NOT INITIAL.\nENDIF.\n",
        );
        testing::together(
            &["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-007"],
            None,
            "IF ( a EQ b AND NOT c IS INITIAL ).\nENDIF.\n",
            "IF a = b AND c IS NOT INITIAL.\nENDIF.\n",
        );
        // ABAP-FIX-003 removes the colon of CHECK: first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-007"],
            None,
            "CHECK: ( a = b ).\n",
            "CHECK a = b.\n",
        );
    }
}
