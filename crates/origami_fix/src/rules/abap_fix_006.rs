//! ABAP-FIX-006: calculation assignment instead of `a = a + b`
//! (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-006";

/// The operators of the calculation assignments.
const OPERATORS: &[&str] = &["+", "-", "*", "/"];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(&terms, stmt))
        .collect()
}

/// The operators of R that condition 8 allows after the operator `o`.
fn allowed(o: &str) -> &'static [&'static str] {
    if matches!(o, "+" | "-") {
        &["*", "/", "DIV", "MOD", "**"]
    } else {
        &["**"]
    }
}

fn edit(terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    let period = stmt.end - 1;
    // 2
    let a = stmt.start;
    if !terms.is_name(a) {
        return None;
    }
    let a_end = terms.data_object(a)?;
    // 3
    let e = a_end;
    if e >= period || terms.kind(e) != WORD || terms.text(e) != "=" || terms.glued(e) {
        return None;
    }
    // 4
    let (c, len) = (e + 1, a_end - a);
    let c_end = c + len;
    if c_end >= period
        || !(0..len).all(|k| {
            terms.kind(a + k) == terms.kind(c + k)
                && terms.text(a + k).eq_ignore_ascii_case(terms.text(c + k))
                && (k == 0 && !terms.glued(c) || k > 0 && terms.glued(a + k) == terms.glued(c + k))
        })
    {
        return None;
    }
    // 5
    let o = c_end;
    if terms.kind(o) != WORD || terms.glued(o) || !OPERATORS.contains(&terms.text(o)) {
        return None;
    }
    // 6
    let r = o + 1;
    let mut r_end = period;
    while r_end > r && terms.kind(r_end - 1) == PRAGMA {
        r_end -= 1;
    }
    if r >= r_end || terms.glued(r) {
        return None;
    }
    // 7
    if (r..r_end).any(|i| terms.kind(i) == WORD && terms.text(i) == "#") {
        return None;
    }
    // 8
    let allowed = allowed(terms.text(o));
    let is_allowed = |i: usize| {
        terms.free_word(i)
            && allowed
                .iter()
                .any(|w| terms.text(i).eq_ignore_ascii_case(w))
    };
    let level = terms.at_depth_0(r..r_end);
    if level.iter().any(|&i| terms.reserved(i) && !is_allowed(i)) {
        return None;
    }
    // 9
    let arithmetic = level.iter().any(|&i| is_allowed(i));
    let one_object = terms.data_object(r) == Some(r_end);
    let bracketed = terms.kind(r) == LPAREN
        && !terms.nested_open(r)
        && terms.matching_close(r) == Some(r_end - 1)
        && r + 2 < r_end
        && terms.at_depth_0(r + 1..r_end - 1).into_iter().any(|i| {
            terms.free_word(i)
                && ["+", "-", "*", "/", "DIV", "MOD", "**"]
                    .iter()
                    .any(|w| terms.text(i).eq_ignore_ascii_case(w))
        });
    if !(arithmetic || one_object || bracketed) {
        return None;
    }
    // 10
    let trailing = [a_end - 1, e, c_end - 1]
        .into_iter()
        .filter(|&i| terms.has_trailing_comment(i))
        .count();
    if trailing > 1 {
        return None;
    }

    Some(Edit {
        rule: ID,
        anchor: TokenIndex(e as u32),
        range: e..o + 1,
        with: vec![Item::New {
            text: format!("{}=", terms.text(o)),
            glued: false,
        }],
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
            Some(Release::new(7, 54)),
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
            "lv_length = lv_length - lo_typedesc->length.\n",
            "lv_length -= lo_typedesc->length.\n",
            &["= lv_length - → +-="],
        );
        case(
            "<ls_line>-x = <ls_line>-x / zcl_c=>factor.\n",
            "<ls_line>-x /= zcl_c=>factor.\n",
            &["= <ls_line>-x / → +/="],
        );
        case(
            "lv_date+4(2) = lv_date+4(2) - 1.\n",
            "lv_date+4(2) -= 1.\n",
            &["= lv_date+4 ( 2 ) - → +-="],
        );
        case(
            "date_to = date_to - date_to+6(2).\n",
            "date_to -= date_to+6(2).\n",
            &["= date_to - → +-="],
        );
        case(
            "lv_count = lv_count + lines( lt_tab ) * 2.\n",
            "lv_count += lines( lt_tab ) * 2.\n",
            &["= lv_count + → ++="],
        );
        case(
            "rv_time = rv_time - iv_days * lc_seconds_per_day.\n",
            "rv_time -= iv_days * lc_seconds_per_day.\n",
            &["= rv_time - → +-="],
        );
        case(
            "lv_value = lv_value * lv_base ** 2.\n",
            "lv_value *= lv_base ** 2.\n",
            &["= lv_value * → +*="],
        );
        case(
            "lv_offset = lv_offset + ( lv_len - 1 ).\n",
            "lv_offset += ( lv_len - 1 ).\n",
            &["= lv_offset + → ++="],
        );
        case("lv_x = lv_x - -1.\n", "lv_x -= -1.\n", &["= lv_x - → +-="]);
        case(
            "lv_total = lv_total + 1 ##NEEDED.\n",
            "lv_total += 1 ##NEEDED.\n",
            &["= lv_total + → ++="],
        );
        case(
            "lv_sum = lv_sum \" running total\n          + lv_item.\n",
            "lv_sum \" running total\n+= lv_item.\n",
            &["= lv_sum + → ++="],
        );
    }

    #[test]
    fn all_four_operators() {
        for op in ["+", "-", "*", "/"] {
            case(
                &format!("a = a {op} b.\n"),
                &format!("a {op}= b.\n"),
                &[&format!("= a {op} → +{op}=")],
            );
        }
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("a = a + b - c.\n");
        none("a = a * b / c.\n");
        none("a = a + - b.\n");
        none("a = a + COND #( WHEN b = 1 THEN 2 ELSE 3 ).\n");
        none("a = a + lo->get( ).\n");
        none("a = a * ( -1 ).\n");
        none("len = len - offset.\n");
        none("a = b + a.\n");
        none("lt_tab[ 1 ]-x = lt_tab[ 1 ]-x + 1.\n");
        none("a = a && b.\n");
    }

    #[test]
    fn the_precedence_table() {
        case("a = a + b * c.\n", "a += b * c.\n", &["= a + → ++="]);
        case("a = a - b * c.\n", "a -= b * c.\n", &["= a - → +-="]);
        case("a = a - b MOD c.\n", "a -= b MOD c.\n", &["= a - → +-="]);
        case("a = a + b DIV c.\n", "a += b DIV c.\n", &["= a + → ++="]);
        case(
            "a = a * b ** c ** d.\n",
            "a *= b ** c ** d.\n",
            &["= a * → +*="],
        );
        for long in [
            "a = a - b - c.\n",
            "a = a + b - c.\n",
            "a = a + b + c.\n",
            "a = a * b + c.\n",
            "a = a / b * c.\n",
            "a = a * b DIV c.\n",
            "a = a * b MOD c.\n",
            "a = a / b / c.\n",
        ] {
            none(long);
        }
    }

    #[test]
    fn hash_anywhere_in_r() {
        none("a = a + b * CONV #( c ).\n");
        none("a = a + ( COND #( WHEN b = 1 THEN 2 ELSE 3 ) ).\n");
        none("a = a * CONV #( c ).\n");
        // a # in a literal is no WORD
        case("a = a + b * '#'.\n", "a += b * '#'.\n", &["= a + → ++="]);
    }

    #[test]
    fn the_forms_of_r() {
        // one data object
        case("a = a + 1.\n", "a += 1.\n", &["= a + → ++="]);
        case(
            "a = a + lo->attr-comp.\n",
            "a += lo->attr-comp.\n",
            &["= a + → ++="],
        );
        case(
            "a = a + 'Total'(001).\n",
            "a += 'Total'(001).\n",
            &["= a + → ++="],
        );
        case("a = a + <fs>.\n", "a += <fs>.\n", &["= a + → ++="]);
        case(
            "a = a + lv_x+lv_off(lv_len).\n",
            "a += lv_x+lv_off(lv_len).\n",
            &["= a + → ++="],
        );
        // an arithmetic expression with a built-in function operand
        case(
            "a = a + strlen( b ) * 2.\n",
            "a += strlen( b ) * 2.\n",
            &["= a + → ++="],
        );
        // brackets around an arithmetic expression
        case(
            "a = a - ( b - c ).\n",
            "a -= ( b - c ).\n",
            &["= a - → +-="],
        );
        case(
            "a = a * ( b + c ) ** 2.\n",
            "a *= ( b + c ) ** 2.\n",
            &["= a * → +*="],
        );
        // one call, built-in function, table expression, constructor
        // expression, or one operand in brackets
        none("a = a + lines( lt_tab ).\n");
        none("a = a + strlen( b ).\n");
        none("a = a + lt_tab[ 1 ].\n");
        none("a = a + CONV i( b ).\n");
        none("a = a * ( ( b + c ) ).\n");
        none("a = a + ( b ).\n");
        none("a = a + ( lines( lt_tab ) ).\n");
        // brackets around a call and more behind them: reserved at depth 0
        none("a = a + ( b + c ) - d.\n");
        // nothing behind the operator, R glued to it
        none("a = a +.\n");
        none("a = a + ##P.\n");
        none("a = a +b.\n");
    }

    #[test]
    fn reserved_words_in_r() {
        none("a = a + b = c.\n");
        none("a = a + b AND c.\n");
        none("a = a + b && c.\n");
        none("a = a + b BIT-AND c.\n");
        none("a = a + offset.\n");
        // a reserved word that is a name word is no operator
        case(
            "a = a + lo->eq * 2.\n",
            "a += lo->eq * 2.\n",
            &["= a + → ++="],
        );
        // inside brackets nothing counts
        case(
            "a = a + lines( VALUE ty_t( ( 1 ) ) ) * 2.\n",
            "a += lines( VALUE ty_t( ( 1 ) ) ) * 2.\n",
            &["= a + → ++="],
        );
    }

    #[test]
    fn the_target() {
        case("A = a + 1.\n", "A += 1.\n", &["= a + → ++="]);
        case(
            "group = group + 1.\n",
            "group += 1.\n",
            &["= group + → ++="],
        );
        case(
            "sy-index = sy-index + 1.\n",
            "sy-index += 1.\n",
            &["= sy-index + → ++="],
        );
        case(
            "lr_ref->* = lr_ref->* + 1.\n",
            "lr_ref->* += 1.\n",
            &["= lr_ref -> * + → ++="],
        );
        case(
            "lo->attr = lo->attr + 1.\n",
            "lo->attr += 1.\n",
            &["= lo -> attr + → ++="],
        );
        case(
            "zcl_c=>c = zcl_c=>c + 1.\n",
            "zcl_c=>c += 1.\n",
            &["= zcl_c => c + → ++="],
        );
        case(
            "x+off(len) = x+off(len) + 1.\n",
            "x+off(len) += 1.\n",
            &["= x+off ( len ) + → ++="],
        );
        case("x(*) = x(*) + 1.\n", "x(*) += 1.\n", &["= x ( * ) + → ++="]);
        // a call or table expression in the target, an inline declaration, ?=
        none("lo->get( )->x = lo->get( )->x + 1.\n");
        none("lt_tab[ get( ) ]-x = lt_tab[ get( ) ]-x + 1.\n");
        none("DATA(a) = DATA(a) + 1.\n");
        none("a ?= a + 1.\n");
        none("a += a + 1.\n");
        // the copy differs
        none("a = A-x + 1.\n");
        none("a-x = a + 1.\n");
        none("lo->a = lo->b + 1.\n");
        none("a = a-x + 1.\n");
        none("a+1(2) = a+1(3) + 1.\n");
        // a number is no name
        none("1 = 1 + 1.\n");
        none("-1 = -1 + 1.\n");
    }

    #[test]
    fn what_the_statement_must_look_like() {
        // a pragma in front, between the parts
        none("##P a = a + 1.\n");
        none("a ##P = a + 1.\n");
        none("a = ##P a + 1.\n");
        none("a = a ##P + 1.\n");
        // chains, colons, commas
        none("a = a + 1, b = b + 1.\n");
        none("a: = a + 1.\n");
        none("a = a + 1: b.\n");
        // glued
        none("a =a + 1.\n");
        none("a = a+ 1.\n");
        // a macro call and a macro body
        none("my_macro a = a + 1.\n");
        none("DEFINE m.\n  a = a + 1.\nEND-OF-DEFINITION.\n");
        // other statements
        none("IF a = a + 1.\nENDIF.\n");
        none("DATA a TYPE i VALUE a + 1.\n");
    }

    #[test]
    fn comments() {
        // the comment trailed the copy of the target
        case("a = a \" c\n  + 1.\n", "a \" c\n+= 1.\n", &["= a + → ++="]);
        // after the target
        case(
            "a \" c\n  = a + 1.\n",
            "a \" c\n  += 1.\n",
            &["= a + → ++="],
        );
        // after the operator: it trails the new token
        case(
            "a = a + \" c\n  1.\n",
            "a += \" c\n  1.\n",
            &["= a + → ++="],
        );
        // after the equals sign
        case("a = \" c\n  a + 1.\n", "a \" c\n+= 1.\n", &["= a + → ++="]);
        // two end-of-line comments on A, E and C: condition 10
        none("a \" one\n  = a \" two\n  + 1.\n");
        none("a = \" one\n  a \" two\n  + 1.\n");
        none("a \" one\n  = \" two\n  a + 1.\n");
    }

    #[test]
    fn below_the_minimum_release_the_rule_does_not_run() {
        let before = "a = a + 1.\n";
        testing::registered_at(ID, Some(Release::new(7, 53)), before, before);
        testing::registered_at(ID, None, before, before);
        testing::registered_at(ID, Some(Release::new(7, 54)), before, "a += 1.\n");
        testing::registered_at(ID, Some(Release::new(7, 58)), before, "a += 1.\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-004 writes the long form, this rule rewrites it in the pass
        testing::together(
            &["ABAP-FIX-004", "ABAP-FIX-006"],
            Some(Release::new(7, 54)),
            "MOVE a + 1 TO a.\n",
            "a += 1.\n",
        );
        // ABAP-FIX-005 writes the short form itself from 7.54; below it the
        // long form stays
        testing::together(
            &["ABAP-FIX-005", "ABAP-FIX-006"],
            Some(Release::new(7, 54)),
            "ADD 1 TO a.\n",
            "a += 1.\n",
        );
        testing::together(
            &["ABAP-FIX-005", "ABAP-FIX-006"],
            Some(Release::new(7, 53)),
            "ADD 1 TO a.\n",
            "a = a + 1.\n",
        );
        // ABAP-FIX-003 first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-006"],
            Some(Release::new(7, 54)),
            "a: = a + 1.\n",
            "a += 1.\n",
        );
        // ABAP-FIX-008 independently in R
        testing::together(
            &["ABAP-FIX-006", "ABAP-FIX-008"],
            Some(Release::new(7, 54)),
            "a = a + lo->m( EXPORTING a = 1 ) * 2.\n",
            "a += lo->m( a = 1 ) * 2.\n",
        );
    }
}
