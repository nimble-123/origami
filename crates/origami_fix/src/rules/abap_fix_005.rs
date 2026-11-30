//! ABAP-FIX-005: calculation assignment instead of `ADD`, `SUBTRACT`,
//! `MULTIPLY`, `DIVIDE` (docs/REWRITES.md).

use super::terms::Terms;
use crate::{Edit, Item, Release, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-005";

/// The calculation assignments exist from this release.
const CALCULATION_ASSIGNMENT: Release = Release::new(7, 54);

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(step, &terms, stmt))
        .collect()
}

fn edit(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    let keyword = terms.keyword(stmt)?;
    let (word, op, target_is_first) = match keyword.as_str() {
        "ADD" => ("TO", "+", false),
        "SUBTRACT" => ("FROM", "-", false),
        "MULTIPLY" => ("BY", "*", true),
        "DIVIDE" => ("BY", "/", true),
        _ => return None,
    };
    let k = stmt.start;
    let period = stmt.end - 1;
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let a_start = k + 1;
    let a_end = terms.data_object(a_start)?;
    let j = a_end;
    if !terms.free_is(j, word) {
        return None;
    }
    let b_start = j + 1;
    let b_end = terms.data_object(b_start)?;
    if !(b_end..period).all(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    // 4
    let (d, s) = if target_is_first {
        (a_start..a_end, b_start..b_end)
    } else {
        (b_start..b_end, a_start..a_end)
    };
    if !terms.is_name(d.start) {
        return None;
    }
    // 5
    if terms.has_trailing_comment(k) {
        return None;
    }
    let (last_a, trailing_j) = (
        terms.has_trailing_comment(a_end - 1),
        terms.has_trailing_comment(j),
    );
    if trailing_j && last_a {
        return None;
    }
    if !target_is_first && terms.glued(b_end) && (last_a || trailing_j) {
        return None;
    }

    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let kept = |range: &Range<usize>, first_glued: bool| -> Vec<Item> {
        let first = Item::Kept {
            token: at(range.start),
            glued: first_glued,
        };
        let others = (range.start + 1..range.end).map(|i| Item::keep(step, i));
        std::iter::once(first).chain(others).collect()
    };
    let mut with = kept(&d, terms.glued(k));
    if step.release.is_some_and(|r| r >= CALCULATION_ASSIGNMENT) {
        with.push(new(&format!("{op}="), false));
    } else {
        with.push(new("=", false));
        with.extend(
            d.clone()
                .map(|i| new(terms.text(i), i != d.start && terms.glued(i))),
        );
        with.push(new(op, false));
    }
    with.extend(kept(&s, false));
    Some(Edit {
        rule: ID,
        anchor: at(k),
        range: k..b_end,
        with,
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::Release;
    use crate::rules::testing;

    const NEW: Option<Release> = Some(Release::new(7, 54));

    /// With `abap_release` 7.54 or later.
    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(ID, edits, NEW, before, after, expected);
    }

    /// With `abap_release` below 7.54, or not set.
    fn long(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(
            ID,
            edits,
            Some(Release::new(7, 53)),
            before,
            after,
            expected,
        );
        testing::case_at(ID, edits, None, before, after, expected);
    }

    fn none(before: &str) {
        testing::case_at(ID, edits, NEW, before, before, &[]);
        testing::case_at(ID, edits, None, before, before, &[]);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "ADD 1 TO ls_struc-component.\n",
            "ls_struc-component += 1.\n",
            &["ADD 1 TO ls_struc-component → ls_struc-component ++= 1"],
        );
        case(
            "SUBTRACT lo_typedesc->length FROM lv_length.\n",
            "lv_length -= lo_typedesc->length.\n",
            &[
                "SUBTRACT lo_typedesc -> length FROM lv_length → lv_length +-= lo_typedesc -> length",
            ],
        );
        case(
            "MULTIPLY iv_value BY 2.\n",
            "iv_value *= 2.\n",
            &["MULTIPLY iv_value BY 2 → iv_value +*= 2"],
        );
        case(
            "DIVIDE lv_value BY zcl_c=>factor.\n",
            "lv_value /= zcl_c=>factor.\n",
            &["DIVIDE lv_value BY zcl_c => factor → lv_value +/= zcl_c => factor"],
        );
        case(
            "ADD 1 TO lv_date+4(2).\n",
            "lv_date+4(2) += 1.\n",
            &["ADD 1 TO lv_date+4 ( 2 ) → lv_date+4 ( 2 ) ++= 1"],
        );
        case(
            "SUBTRACT 255 FROM bytes_remain. \" Solix has length 255\n",
            "bytes_remain -= 255. \" Solix has length 255\n",
            &["SUBTRACT 255 FROM bytes_remain → bytes_remain +-= 255"],
        );
    }

    #[test]
    fn the_long_form_below_7_54_or_without_a_release() {
        long(
            "ADD 1 TO lv_date+4(2).\n",
            "lv_date+4(2) = lv_date+4(2) + 1.\n",
            &["ADD 1 TO lv_date+4 ( 2 ) → lv_date+4 ( 2 ) += +lv_date+4 +( +2 +) ++ 1"],
        );
        long(
            "MULTIPLY iv_value BY 2.\n",
            "iv_value = iv_value * 2.\n",
            &["MULTIPLY iv_value BY 2 → iv_value += +iv_value +* 2"],
        );
        long(
            "SUBTRACT lo->length FROM lv_length.\n",
            "lv_length = lv_length - lo->length.\n",
            &["SUBTRACT lo -> length FROM lv_length → lv_length += +lv_length +- lo -> length"],
        );
        long(
            "DIVIDE lo->a BY zcl_c=>factor.\n",
            "lo->a = lo->a / zcl_c=>factor.\n",
            &["DIVIDE lo -> a BY zcl_c => factor → lo -> a += +lo +-> +a +/ zcl_c => factor"],
        );
        long(
            "ADD 1 TO lv_x+lv_off(lv_len).\n",
            "lv_x+lv_off(lv_len) = lv_x+lv_off(lv_len) + 1.\n",
            &[
                "ADD 1 TO lv_x+lv_off ( lv_len ) → lv_x+lv_off ( lv_len ) += +lv_x+lv_off +( +lv_len +) ++ 1",
            ],
        );
        // 7.53 is below, 7.54 and later are not
        for release in [
            Release::new(7, 54),
            Release::new(7, 58),
            Release::new(8, 16),
        ] {
            testing::case_at(
                ID,
                edits,
                Some(release),
                "ADD 1 TO x.\n",
                "x += 1.\n",
                &["ADD 1 TO x → x ++= 1"],
            );
        }
        for release in [Release::new(7, 2), Release::new(7, 40), Release::new(7, 53)] {
            testing::case_at(
                ID,
                edits,
                Some(release),
                "ADD 1 TO x.\n",
                "x = x + 1.\n",
                &["ADD 1 TO x → x += +x ++ 1"],
            );
        }
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("ADD: retcode TO rc, 1 TO count.\n");
        none("ADD n1 THEN n2 UNTIL nz GIVING m.\n");
        none("ADD a + b TO c.\n");
        none("ADD 1 \" one more\n  TO x.\n");
        none("ADD-CORRESPONDING a TO b.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // chains
        none("ADD 10 TO: a, b.\n");
        none("ADD: 1 TO a.\n");
        // other forms of ADD
        none("ADD n1 THEN n2 UNTIL nz TO m.\n");
        none("ADD n1 THEN n2 UNTIL nz ACCORDING TO sel GIVING m.\n");
        none("ADD 1 TO x GIVING y.\n");
        // operands that are not data objects
        none("ADD get( ) TO c.\n");
        none("DIVIDE a BY get( ).\n");
        none("ADD a TO lt_tab[ 1 ]-x.\n");
        none("ADD lt_tab[ 1 ]-x TO a.\n");
        none("SUBTRACT a - b FROM c.\n");
        none("MULTIPLY a BY b + c.\n");
        none("ADD |text| TO c.\n");
        none("ADD 1 TO DATA(x).\n");
        // the target is a name: no number, no sign
        none("ADD 1 TO 2.\n");
        none("ADD 1 TO -1.\n");
        none("MULTIPLY 2 BY x.\n");
        none("DIVIDE -1 BY x.\n");
        // a character literal as the target
        none("ADD x TO 'a'.\n");
        none("MULTIPLY 'a' BY x.\n");
        none("ADD x TO `a`.\n");
        // a pragma between the keyword and the end of the second operand
        none("ADD 1 ##NEEDED TO x.\n");
        none("ADD ##NEEDED 1 TO x.\n");
        none("ADD 1 TO ##NEEDED x.\n");
        // a wrong joining word, a missing operand
        none("ADD 1 FROM x.\n");
        none("SUBTRACT 1 TO x.\n");
        none("MULTIPLY a TO b.\n");
        none("ADD 1 TO.\n");
        none("ADD TO x.\n");
        none("ADD.\n");
        // not the keyword
        none("##P ADD 1 TO x.\n");
        none("add = 1 TO x.\n");
        none("my_macro ADD 1 TO x.\n");
        none("DEFINE m.\n  ADD &1 TO &2.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn operands_that_are_data_objects() {
        for (source, shown) in [
            ("'0.1'", "'0.1'"),
            ("-1", "-1"),
            ("sy-subrc", "sy-subrc"),
            ("<fs>", "<fs>"),
            ("<ls_line>-comp", "<ls_line>-comp"),
            ("zcl_c=>c_max", "zcl_c => c_max"),
            ("lr_ref->*", "lr_ref -> *"),
            ("'Total'(001)", "'Total' ( 001 )"),
        ] {
            case(
                &format!("ADD {source} TO x.\n"),
                &format!("x += {source}.\n"),
                &[&format!("ADD {shown} TO x → x ++= {shown}")],
            );
        }
    }

    #[test]
    fn targets_named_like_keywords() {
        case(
            "ADD 1 TO index.\n",
            "index += 1.\n",
            &["ADD 1 TO index → index ++= 1"],
        );
        case(
            "MULTIPLY by BY 2.\n",
            "by *= 2.\n",
            &["MULTIPLY by BY 2 → by +*= 2"],
        );
        case(
            "ADD to TO to.\n",
            "to += to.\n",
            &["ADD to TO to → to ++= to"],
        );
    }

    #[test]
    fn layout_and_case() {
        case("add 1 to x.\n", "x += 1.\n", &["add 1 to x → x ++= 1"]);
        case("ADD 1 TO\n  x .\n", "x += 1 .\n", &["ADD 1 TO x → x ++= 1"]);
        case(
            "a = 1.ADD 1 TO x.\n",
            "a = 1.x += 1.\n",
            &["ADD 1 TO x → x ++= 1"],
        );
    }

    #[test]
    fn pragmas_and_comments() {
        // a pragma after the last operand stays where it is
        case(
            "ADD 1 TO x ##NEEDED.\n",
            "x += 1 ##NEEDED.\n",
            &["ADD 1 TO x → x ++= 1"],
        );
        case(
            "MULTIPLY x BY 2 ##NEEDED.\n",
            "x *= 2 ##NEEDED.\n",
            &["MULTIPLY x BY 2 → x +*= 2"],
        );
        // comments of the keyword and of the joining word lead the operand
        case(
            "\" k\nADD 1\n  \" j\n  TO x.\n",
            "\" k\n  \" j\nx += 1.\n",
            &["ADD 1 TO x → x ++= 1"],
        );
        // after MULTIPLY and DIVIDE the first token of the source
        case(
            "\" k\nMULTIPLY x\n  \" j\n  BY 2.\n",
            "\" k\nx *=\n  \" j\n  2.\n",
            &["MULTIPLY x BY 2 → x +*= 2"],
        );
        // a comment after the period
        case(
            "DIVIDE x BY 2. \" c\n",
            "x /= 2. \" c\n",
            &["DIVIDE x BY 2 → x +/= 2"],
        );
        // a trailing comment of the target stays with it
        case(
            "MULTIPLY x \" c\n  BY 2.\n",
            "x \" c\n *= 2.\n",
            &["MULTIPLY x BY 2 → x +*= 2"],
        );
    }

    #[test]
    fn comments_the_edit_cannot_place() {
        // the keyword has a trailing comment
        none("ADD \" c\n  1 TO x.\n");
        none("MULTIPLY \" c\n  x BY 2.\n");
        // two end-of-line comments would meet on the first operand
        none("ADD 1 \" one\n  TO \" two\n  x.\n");
        none("MULTIPLY x \" one\n  BY \" two\n  2.\n");
        // ADD, SUBTRACT: the period is glued
        none("ADD 1 \" c\n  TO x.\n");
        none("SUBTRACT 1 \" c\n  FROM x.\n");
        none("ADD 1 TO \" c\n  x.\n");
        none("SUBTRACT 1 FROM \" c\n  x.\n");
    }

    #[test]
    fn a_comment_in_multiply_and_divide_cannot_reach_the_period() {
        // the comment trailed the joining word: it trails the target
        case(
            "MULTIPLY x BY \" c\n  2.\n",
            "x \" c\n *= 2.\n",
            &["MULTIPLY x BY 2 → x +*= 2"],
        );
    }

    #[test]
    fn several_statements() {
        case(
            "ADD 1 TO a.\nADD: 2 TO b, 3 TO c.\nSUBTRACT x FROM d.\nADD 1 THEN 2 UNTIL 3 GIVING m.\n",
            "a += 1.\nADD: 2 TO b, 3 TO c.\nd -= x.\nADD 1 THEN 2 UNTIL 3 GIVING m.\n",
            &["ADD 1 TO a → a ++= 1", "SUBTRACT x FROM d → d +-= x"],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 runs first: the chain of one loses its colon
        for (release, after) in [
            (Some(Release::new(7, 54)), "x += 1.\n"),
            (Some(Release::new(7, 40)), "x = x + 1.\n"),
            (None, "x = x + 1.\n"),
        ] {
            testing::together(
                &["ABAP-FIX-003", "ABAP-FIX-005"],
                release,
                "ADD: 1 TO x.\n",
                after,
            );
        }
        // the rule does not need a release to run
        testing::together(
            &["ABAP-FIX-004", "ABAP-FIX-005"],
            None,
            "MOVE a TO b.\nSUBTRACT 1 FROM b.\n",
            "b = a.\nb = b - 1.\n",
        );
    }
}
