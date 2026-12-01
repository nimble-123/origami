//! ABAP-FIX-005: calculation assignment instead of `ADD`, `SUBTRACT`,
//! `MULTIPLY`, `DIVIDE` (docs/REWRITES.md).

use super::shared::{chain_elements, only_chain_comments};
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
    let kind = Kind {
        word,
        op,
        target_is_first,
    };
    let k = stmt.start;
    let period = stmt.end - 1;
    // a verbatim token never belongs to a rewritten statement
    if stmt.clone().any(|i| terms.kind(i) == OPAQUE) {
        return None;
    }
    // "Chains"
    if terms.kind(k + 1) == COLON {
        return chain(step, terms, stmt, &kind);
    }
    // 2
    if stmt.clone().any(|i| matches!(terms.kind(i), COLON | COMMA)) {
        return None;
    }
    // 3, 4
    let p = parts(terms, &kind, k + 1..period)?;
    // 5
    if terms.has_trailing_comment(k) {
        return None;
    }
    let (last_a, trailing_j) = (
        terms.has_trailing_comment(p.a.end - 1),
        terms.has_trailing_comment(p.a.end),
    );
    if trailing_j && last_a {
        return None;
    }
    if !target_is_first && terms.glued(p.b.end) && (last_a || trailing_j) {
        return None;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(k as u32),
        range: k..p.b.end,
        with: assignment(step, terms, &kind, &p, terms.glued(k)),
    })
}

/// What distinguishes the four statements.
struct Kind {
    /// The joining word.
    word: &'static str,
    /// The operator of the long form.
    op: &'static str,
    /// Whether the target comes first (`MULTIPLY`, `DIVIDE`).
    target_is_first: bool,
}

/// The operands of one `ADD a TO b`: the data objects A and B.
struct Parts {
    a: Range<usize>,
    b: Range<usize>,
}

impl Parts {
    /// The target D and the source S.
    fn target_and_source(&self, kind: &Kind) -> (Range<usize>, Range<usize>) {
        if kind.target_is_first {
            (self.a.clone(), self.b.clone())
        } else {
            (self.b.clone(), self.a.clone())
        }
    }
}

/// Conditions 3 and 4 for the tokens `range` in the place of those after
/// the keyword. The joining word J stands at the end of A.
fn parts(terms: &Terms, kind: &Kind, range: Range<usize>) -> Option<Parts> {
    // 3
    let a_end = terms.data_object(range.start)?;
    if a_end >= range.end || !terms.free_is(a_end, kind.word) {
        return None;
    }
    let b_start = a_end + 1;
    if b_start >= range.end {
        return None;
    }
    let b_end = terms.data_object(b_start)?;
    if b_end > range.end || !(b_end..range.end).all(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    let p = Parts {
        a: range.start..a_end,
        b: b_start..b_end,
    };
    // 4
    let (d, _) = p.target_and_source(kind);
    terms.is_name(d.start).then_some(p)
}

/// The sequence of one statement or chain element. The first item takes
/// `first_glued`.
fn assignment(step: &Step, terms: &Terms, kind: &Kind, p: &Parts, first_glued: bool) -> Vec<Item> {
    let (d, s) = p.target_and_source(kind);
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
    let mut with = kept(&d, first_glued);
    if step.release.is_some_and(|r| r >= CALCULATION_ASSIGNMENT) {
        with.push(new(&format!("{}=", kind.op), false));
    } else {
        with.push(new("=", false));
        with.extend(
            d.clone()
                .map(|i| new(terms.text(i), i != d.start && terms.glued(i))),
        );
        with.push(new(kind.op, false));
    }
    with.extend(kept(&s, false));
    with
}

/// "Chains (E2)": `ADD: e1, e2, … en.`
fn chain(step: &Step, terms: &Terms, stmt: &Range<usize>, kind: &Kind) -> Option<Edit> {
    let k = stmt.start;
    let elements = chain_elements(terms, stmt)?;
    if !only_chain_comments(terms, stmt) || stmt.clone().any(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    let mut with = Vec::new();
    let mut last = k;
    for (n, e) in elements.iter().enumerate() {
        let p = parts(terms, kind, e.clone())?;
        with.extend(assignment(step, terms, kind, &p, n == 0 && terms.glued(k)));
        if n + 1 < elements.len() {
            with.push(Item::converted(step, e.end));
        }
        last = p.b.end;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(k as u32),
        range: k..last,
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
    fn chains() {
        case(
            "ADD: retcode TO rc, 1 TO count.\n",
            "rc += retcode. count += 1.\n",
            &["ADD : retcode TO rc , 1 TO count → rc ++= retcode +. count ++= 1"],
        );
        long(
            "ADD: retcode TO rc, 1 TO count.\n",
            "rc = rc + retcode. count = count + 1.\n",
            &["ADD : retcode TO rc , 1 TO count → rc += +rc ++ retcode +. count += +count ++ 1"],
        );
        case(
            "MULTIPLY: a BY 2, b BY 3.\n",
            "a *= 2. b *= 3.\n",
            &["MULTIPLY : a BY 2 , b BY 3 → a +*= 2 +. b +*= 3"],
        );
        case(
            "x = 1.SUBTRACT: 1 FROM a, 2 FROM b.\n",
            "x = 1.a -= 1. b -= 2.\n",
            &["SUBTRACT : 1 FROM a , 2 FROM b → a +-= 1 +. b +-= 2"],
        );
        case(
            "\" k\nDIVIDE: a BY 2, \" one\n  b BY 3. \" end\n",
            "\" k\na /= 2. \" one\n  b /= 3. \" end\n",
            &["DIVIDE : a BY 2 , b BY 3 → a +/= 2 +. b +/= 3"],
        );
    }

    #[test]
    fn chains_left_as_written() {
        none("ADD: 1 TO a.\n");
        none("ADD 10 TO: a, b.\n");
        none("ADD: 1 TO a, get( ) TO b.\n");
        none("ADD: 1 TO a, 2 TO.\n");
        none("ADD: 1 TO a, , 2 TO b.\n");
        none("ADD: 1 TO a, : 2 TO b.\n");
        none("ADD: 1 TO a ##P, 2 TO b.\n");
        none("ADD: 1 TO a \" c\n  , 2 TO b.\n");
        none("ADD: \" c\n  1 TO a, 2 TO b.\n");
        none("ADD: 1 TO a,\n  \" two\n  2 TO b.\n");
        none("ADD: 1 TO a, 2 TO b, 3 THEN 4 UNTIL 5 GIVING m.\n");
    }

    #[test]
    fn several_statements() {
        case(
            "ADD 1 TO a.\nADD: 2 TO b, 3 TO c.\nSUBTRACT x FROM d.\nADD 1 THEN 2 UNTIL 3 GIVING m.\n",
            "a += 1.\nb += 2. c += 3.\nd -= x.\nADD 1 THEN 2 UNTIL 3 GIVING m.\n",
            &[
                "ADD 1 TO a → a ++= 1",
                "ADD : 2 TO b , 3 TO c → b ++= 2 +. c ++= 3",
                "SUBTRACT x FROM d → d +-= x",
            ],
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
