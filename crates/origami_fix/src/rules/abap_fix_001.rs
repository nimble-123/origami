//! ABAP-FIX-001: comparison operators as symbols (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Change, Edit, Step};
use origami_syntax::TokenIndex;
use std::collections::BTreeSet;

const ID: &str = "ABAP-FIX-001";

/// The symbol for a comparison word, any letter case.
fn symbol(text: &str) -> Option<&'static str> {
    const TABLE: &[(&str, &str)] = &[
        ("EQ", "="),
        ("NE", "<>"),
        ("><", "<>"),
        ("LT", "<"),
        ("GT", ">"),
        ("LE", "<="),
        ("=<", "<="),
        ("GE", ">="),
        ("=>", ">="),
    ];
    TABLE
        .iter()
        .find(|(w, _)| w.eq_ignore_ascii_case(text))
        .map(|&(_, s)| s)
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut anchors = BTreeSet::new();
    for stmt in &step.statements {
        // Only statements with a candidate need their regions.
        if !stmt.clone().any(|i| symbol_at(&terms, i).is_some()) {
            continue;
        }
        for r in terms.owned(stmt) {
            anchors.extend(
                r.level
                    .iter()
                    .zip(&r.own)
                    .filter(|&(&i, &own)| own && rewritable(&terms, i))
                    .map(|(&i, _)| i),
            );
        }
    }
    anchors
        .into_iter()
        .filter_map(|i| {
            Some(Edit {
                rule: ID,
                anchor: TokenIndex(i as u32),
                change: Change::Replace(symbol_at(&terms, i)?.to_string()),
                names: vec![TokenIndex(i as u32)],
            })
        })
        .collect()
}

/// Condition 1 of the pattern: a free word that is one of the operators.
fn symbol_at(terms: &Terms, i: usize) -> Option<&'static str> {
    if terms.free_word(i) {
        symbol(terms.text(i))
    } else {
        None
    }
}

/// Conditions 1, 2 and 4 of the pattern for a token of a region.
fn rewritable(terms: &Terms, i: usize) -> bool {
    symbol_at(terms, i).is_some()
        && !terms.glued(i)
        && !terms.glued(i + 1)
        && terms.prev(i).is_some_and(|p| terms.operand_end(p))
        && terms.next(i).is_some_and(|n| terms.operand_start(n))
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

    const EQ: &str = "replace(EQ -> =) [EQ]";
    const NE: &str = "replace(NE -> <>) [NE]";

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "IF a EQ b OR c ne d.\nENDIF.\n",
            "IF a = b OR c <> d.\nENDIF.\n",
            &[EQ, "replace(ne -> <>) [ne]"],
        );
        case(
            "LOOP AT lt_items INTO ls_item WHERE amount GE lv_min.\nENDLOOP.\n",
            "LOOP AT lt_items INTO ls_item WHERE amount >= lv_min.\nENDLOOP.\n",
            &["replace(GE -> >=) [GE]"],
        );
        case(
            "SELECT * FROM t AS a INNER JOIN u AS b ON a~k EQ b~k\n  WHERE a~f NE @lv_f INTO TABLE @DATA(lt_rows).\n",
            "SELECT * FROM t AS a INNER JOIN u AS b ON a~k = b~k\n  WHERE a~f <> @lv_f INTO TABLE @DATA(lt_rows).\n",
            &[EQ, NE],
        );
        case(
            "CHECK: sy-subrc EQ 0, lv_count LT 10.\n",
            "CHECK: sy-subrc = 0, lv_count < 10.\n",
            &[EQ, "replace(LT -> <) [LT]"],
        );
        case(
            "rv_ok = xsdbool( lines( lt_items ) GT 0 ).\n",
            "rv_ok = xsdbool( lines( lt_items ) > 0 ).\n",
            &["replace(GT -> >) [GT]"],
        );
        case(
            "lv_x = COND #( WHEN lo->eq EQ 1 THEN 2 ).\n",
            "lv_x = COND #( WHEN lo->eq = 1 THEN 2 ).\n",
            &[EQ],
        );
        case(
            "IF a >< b AND b => c OR c =< d.\nENDIF.\n",
            "IF a <> b AND b >= c OR c <= d.\nENDIF.\n",
            &[
                "replace(>< -> <>) [><]",
                "replace(=> -> >=) [=>]",
                "replace(=< -> <=) [=<]",
            ],
        );
    }

    #[test]
    fn the_examples_through_the_registered_rule_and_its_check() {
        for (before, after) in [
            (
                "IF a EQ b OR c ne d.\nENDIF.\n",
                "IF a = b OR c <> d.\nENDIF.\n",
            ),
            (
                "SELECT * FROM t AS a INNER JOIN u AS b ON a~k EQ b~k\n  WHERE a~f NE @lv_f INTO TABLE @DATA(lt_rows).\n",
                "SELECT * FROM t AS a INNER JOIN u AS b ON a~k = b~k\n  WHERE a~f <> @lv_f INTO TABLE @DATA(lt_rows).\n",
            ),
            (
                "CHECK: sy-subrc EQ 0, lv_count LT 10.\n",
                "CHECK: sy-subrc = 0, lv_count < 10.\n",
            ),
            (
                "rv_ok = xsdbool( lines( lt_items ) GT 0 ).\n",
                "rv_ok = xsdbool( lines( lt_items ) > 0 ).\n",
            ),
            (
                "lv_x = COND #( WHEN lo->eq EQ 1 THEN 2 ).\n",
                "lv_x = COND #( WHEN lo->eq = 1 THEN 2 ).\n",
            ),
            (
                "IF a >< b AND b => c OR c =< d.\nENDIF.\n",
                "IF a <> b AND b >= c OR c <= d.\nENDIF.\n",
            ),
            (
                "IF a EQ \" note\n   b.\nENDIF.\n",
                "IF a = \" note\n   b.\nENDIF.\n",
            ),
            (
                "IF a EQ ##PRAGMA b.\nENDIF.\n",
                "IF a = ##PRAGMA b.\nENDIF.\n",
            ),
            ("IF eq EQ 1.\nENDIF.\n", "IF eq EQ 1.\nENDIF.\n"),
        ] {
            testing::registered(ID, before, after);
        }
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("IF eq EQ 1.\nENDIF.\n");
        none("DATA ne TYPE i.\n");
        none("SELECT-OPTIONS s_date FOR sy-datum DEFAULT sy-datum OPTION eq SIGN i.\n");
        none("SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.\n");
        none("READ TABLE lt_items INTO ls_item WITH KEY id EQ 1.\n");
        none("lo_obj->check( a EQ b ).\n");
        none("SELECT * FROM t INTO TABLE @lt_rows UP TO lt ROWS.\n");
    }

    #[test]
    fn every_letter_case() {
        case(
            "if a Eq b and c nE d or e lT f.\nendif.\n",
            "if a = b and c <> d or e < f.\nendif.\n",
            &[
                "replace(Eq -> =) [Eq]",
                "replace(nE -> <>) [nE]",
                "replace(lT -> <) [lT]",
            ],
        );
    }

    #[test]
    fn the_places_that_open_a_region() {
        case(
            "WHILE a LE b.\nENDWHILE.\n",
            "WHILE a <= b.\nENDWHILE.\n",
            &["replace(LE -> <=) [LE]"],
        );
        case(
            "IF a = b.\nELSEIF a NE c.\nENDIF.\n",
            "IF a = b.\nELSEIF a <> c.\nENDIF.\n",
            &[NE],
        );
        case("ASSERT a EQ b.\n", "ASSERT a = b.\n", &[EQ]);
        case(
            "ASSERT ID zid CONDITION a EQ b.\n",
            "ASSERT ID zid CONDITION a = b.\n",
            &[EQ],
        );
        none("ASSERT ID zid SUBKEY a EQ b.\n");
        case(
            "WAIT UNTIL a EQ b UP TO 5 SECONDS.\n",
            "WAIT UNTIL a = b UP TO 5 SECONDS.\n",
            &[EQ],
        );
        case(
            "DELETE lt_items WHERE id EQ 1.\n",
            "DELETE lt_items WHERE id = 1.\n",
            &[EQ],
        );
        case(
            "MODIFY lt_items FROM ls_item TRANSPORTING f WHERE id EQ 1.\n",
            "MODIFY lt_items FROM ls_item TRANSPORTING f WHERE id = 1.\n",
            &[EQ],
        );
        case(
            "UPDATE t SET f = 1 WHERE k EQ 2.\n",
            "UPDATE t SET f = 1 WHERE k = 2.\n",
            &[EQ],
        );
        case(
            "SELECT SINGLE f FROM t WHERE k EQ @lv_k AND g GT 1 INTO @lv_f.\n",
            "SELECT SINGLE f FROM t WHERE k = @lv_k AND g > 1 INTO @lv_f.\n",
            &[EQ, "replace(GT -> >) [GT]"],
        );
        case(
            "SELECT f FROM t GROUP BY f HAVING COUNT( * ) GT 1 INTO TABLE @lt_f.\n",
            "SELECT f FROM t GROUP BY f HAVING COUNT( * ) > 1 INTO TABLE @lt_f.\n",
            &["replace(GT -> >) [GT]"],
        );
        case(
            "SELECT * FROM t WHERE k IN ( SELECT k FROM u WHERE x EQ 1 ) INTO TABLE @lt.\n",
            "SELECT * FROM t WHERE k IN ( SELECT k FROM u WHERE x = 1 ) INTO TABLE @lt.\n",
            &[EQ],
        );
        case(
            "SELECT a FROM t CROSS JOIN ( u INNER JOIN v ON u~k EQ v~k ) INTO TABLE @lt.\n",
            "SELECT a FROM t CROSS JOIN ( u INNER JOIN v ON u~k = v~k ) INTO TABLE @lt.\n",
            &[EQ],
        );
        case(
            "SELECT CASE WHEN a EQ 1 THEN 'x' ELSE 'y' END AS c FROM t INTO TABLE @lt.\n",
            "SELECT CASE WHEN a = 1 THEN 'x' ELSE 'y' END AS c FROM t INTO TABLE @lt.\n",
            &[EQ],
        );
        case(
            "lt_r = VALUE #( FOR x IN lt WHERE ( a EQ b ) ( x ) ).\n",
            "lt_r = VALUE #( FOR x IN lt WHERE ( a = b ) ( x ) ).\n",
            &[EQ],
        );
        case(
            "lt_r = FILTER #( lt WHERE a EQ 1 ).\n",
            "lt_r = FILTER #( lt WHERE a = 1 ).\n",
            &[EQ],
        );
        case(
            "lv_r = REDUCE i( INIT s = 0 FOR n = 0 WHILE n LT 5 NEXT s = s + n ).\n",
            "lv_r = REDUCE i( INIT s = 0 FOR n = 0 WHILE n < 5 NEXT s = s + n ).\n",
            &["replace(LT -> <) [LT]"],
        );
        case(
            "lv_r = SWITCH #( lv_a WHEN 1 THEN COND #( WHEN b EQ c THEN 1 ) ).\n",
            "lv_r = SWITCH #( lv_a WHEN 1 THEN COND #( WHEN b = c THEN 1 ) ).\n",
            &[EQ],
        );
        case(
            "DATA(lv_ok) = boolc( a NE b ).\n",
            "DATA(lv_ok) = boolc( a <> b ).\n",
            &[NE],
        );
        case(
            "lv_s = |{ xsdbool( a EQ b ) }|.\n",
            "lv_s = |{ xsdbool( a = b ) }|.\n",
            &[EQ],
        );
    }

    #[test]
    fn a_region_ends_at_an_opener_an_ender_or_a_closer() {
        case(
            "lv_x = COND #( WHEN a EQ b THEN c ELSE d ).\n",
            "lv_x = COND #( WHEN a = b THEN c ELSE d ).\n",
            &[EQ],
        );
        none("lv_x = a EQ b.\n");
        none("lv_x = COND #( WHEN a THEN b EQ c ).\n");
        none("SELECT * FROM t WHERE k = 1 ORDER BY a EQ b INTO TABLE @lt.\n");
        case(
            "CHECK: a EQ b, c NE d.\n",
            "CHECK: a = b, c <> d.\n",
            &[EQ, NE],
        );
    }

    #[test]
    fn nested_brackets_are_not_part_of_a_region() {
        none("IF lo_obj->check( a EQ b ).\nENDIF.\n");
        none("IF lt_items[ id EQ 1 ]-f = 2.\nENDIF.\n");
        none("IF |{ a EQ b }| = c.\nENDIF.\n");
        none("IF cond( a EQ b ) = c.\nENDIF.\n");
        // a plain bracket belongs to the region
        case(
            "IF ( a EQ b ) AND ( c NE d ).\nENDIF.\n",
            "IF ( a = b ) AND ( c <> d ).\nENDIF.\n",
            &[EQ, NE],
        );
        // an opener inside a nested bracket starts a region of its own
        case(
            "IF xsdbool( a EQ b ) = abap_true AND c EQ d.\nENDIF.\n",
            "IF xsdbool( a = b ) = abap_true AND c = d.\nENDIF.\n",
            &[EQ, EQ],
        );
    }

    #[test]
    fn statements_out_of_scope() {
        none("DATA lv TYPE i VALUE 1.\n");
        none("lv_x = a EQ b.\n");
        none("PARAMETERS p_a TYPE c DEFAULT 'a' OBLIGATORY.\n");
        none("SET PARAMETER ID 'X' FIELD a EQ b.\n");
        none("WRITE a EQ b.\n");
        none("zmacro a EQ b.\n");
    }

    #[test]
    fn operands_that_look_like_operators_or_keywords() {
        none("IF a EQ ne.\nENDIF.\n");
        none("IF lt LT gt.\nENDIF.\n");
        none("IF group EQ 1.\nENDIF.\n");
        none("IF a EQ case.\nENDIF.\n");
        none("IF a EQ NOT b.\nENDIF.\n");
        case(
            "IF a EQ b AND eq EQ 1 AND c GT d.\nENDIF.\n",
            "IF a = b AND eq EQ 1 AND c > d.\nENDIF.\n",
            &[EQ, "replace(GT -> >) [GT]"],
        );
        // names, not words
        case(
            "IF lo->eq EQ lo->ne.\nENDIF.\n",
            "IF lo->eq = lo->ne.\nENDIF.\n",
            &[EQ],
        );
        case(
            "IF eq( ) EQ ne( ).\nENDIF.\n",
            "IF eq( ) = ne( ).\nENDIF.\n",
            &[EQ],
        );
        case(
            "IF a EQ lo->m( ) AND t~k NE 1.\nENDIF.\n",
            "IF a = lo->m( ) AND t~k <> 1.\nENDIF.\n",
            &[EQ, NE],
        );
        // operands of other kinds
        case(
            "IF 'x' EQ `y` AND |{ a }| NE b AND ( c ) EQ ( d ).\nENDIF.\n",
            "IF 'x' = `y` AND |{ a }| <> b AND ( c ) = ( d ).\nENDIF.\n",
            &[EQ, NE, EQ],
        );
        // `-1` is one word; the sign token `-` is reserved
        case("IF a EQ -1.\nENDIF.\n", "IF a = -1.\nENDIF.\n", &[EQ]);
        none("IF a EQ - 1.\nENDIF.\n");
    }

    #[test]
    fn glued_operators_and_literals() {
        none("IF a EQ'x'.\nENDIF.\n");
        none("IF a EQ(1).\nENDIF.\n");
        // a literal that spells the word is not a candidate
        none("r_opt = VALUE #( sign = 'I' option = 'EQ' ).\n");
        none("IF a = 'EQ'.\nENDIF.\n");
        none("IF a = |EQ|.\nENDIF.\n");
    }

    #[test]
    fn comments_and_pragmas_stay_where_they_are() {
        case(
            "IF a EQ \" note\n   b.\nENDIF.\n",
            "IF a = \" note\n   b.\nENDIF.\n",
            &[EQ],
        );
        case(
            "IF a EQ ##PRAGMA b.\nENDIF.\n",
            "IF a = ##PRAGMA b.\nENDIF.\n",
            &[EQ],
        );
        case(
            "IF a ##PRAGMA EQ b.\nENDIF.\n",
            "IF a ##PRAGMA = b.\nENDIF.\n",
            &[EQ],
        );
        case(
            "IF a \" before\n  EQ b.\nENDIF.\n",
            "IF a \" before\n  = b.\nENDIF.\n",
            &[EQ],
        );
    }

    #[test]
    fn a_macro_body_is_never_read() {
        none("DEFINE m.\n  IF a EQ b.\n  ENDIF.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn a_mixed_statement_yields_the_right_subset() {
        case(
            "SELECT * FROM t WHERE a EQ @x AND eq EQ 1 AND b NE lo->m( c EQ d ) INTO TABLE @lt.\n",
            "SELECT * FROM t WHERE a = @x AND eq EQ 1 AND b <> lo->m( c EQ d ) INTO TABLE @lt.\n",
            &[EQ, NE],
        );
    }
}
