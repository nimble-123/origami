//! ABAP-FIX-015: explicit type, length and decimals in declarations
//! (docs/REWRITES.md).

use super::shared::elements;
use super::structure_level::lead_at;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-015";

/// The lead words of the declaration statements of this rule.
const DECLARATIONS: &[&str] = &["DATA", "CLASS-DATA", "STATICS", "CONSTANTS", "TYPES"];

/// The words a row's sequence can add.
const ADDED: &[&str] = &["TYPE", "LENGTH", "DECIMALS"];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits = Vec::new();
    // the enumeration level in front of the current statement: the elements
    // of all TYPES statements before it
    let mut level = 0i32;
    for stmt in &step.statements {
        let Some(lead) = lead_at(step, stmt) else {
            continue;
        };
        let word = terms.text(lead).to_ascii_uppercase();
        if !DECLARATIONS.contains(&word.as_str()) || stmt.clone().any(|i| terms.kind(i) == OPAQUE) {
            continue;
        }
        // the colon, if there is one, directly follows the lead word
        let colons: Vec<usize> = stmt.clone().filter(|&i| terms.kind(i) == COLON).collect();
        let chain_ok = colons.is_empty() || colons == [lead + 1];
        let mut here = level;
        for element in elements(&terms, stmt, lead) {
            if chain_ok && here == 0 {
                edits.extend(edit(&terms, element.clone()));
            }
            here += enumeration(&terms, &element);
        }
        if word == "TYPES" {
            level = here;
        }
    }
    edits
}

/// The first tokens of an element that are not pragmas.
fn words<'a>(terms: &'a Terms, element: &Range<usize>) -> impl Iterator<Item = usize> + 'a {
    element.clone().filter(|&i| terms.kind(i) != PRAGMA)
}

/// +1 for an element that starts with `BEGIN OF ENUM`, -1 for one that starts
/// with `END OF ENUM`, else 0.
fn enumeration(terms: &Terms, element: &Range<usize>) -> i32 {
    let w: Vec<usize> = words(terms, element).take(3).collect();
    let is = |k: usize, s: &str| {
        w.get(k)
            .is_some_and(|&i| terms.kind(i) == WORD && terms.text(i).eq_ignore_ascii_case(s))
    };
    match (is(0, "BEGIN"), is(0, "END")) {
        (true, _) if is(1, "OF") && is(2, "ENUM") => 1,
        (_, true) if is(1, "OF") && is(2, "ENUM") => -1,
        _ => 0,
    }
}

/// What a row of the table does with an element.
struct Row {
    /// The range of the tokens it replaces.
    range: Range<usize>,
    /// The tokens it writes.
    sequence: Vec<String>,
}

fn row(terms: &Terms, element: &Range<usize>) -> Option<Row> {
    let end = element.end;
    let text = |i: usize| terms.text(i).to_string();
    let first = element.clone().find(|&i| terms.kind(i) != PRAGMA)?;
    // condition 1: BEGIN OF, END OF
    let n = first;
    if terms.kind(n) == WORD
        && (terms.text(n).eq_ignore_ascii_case("BEGIN")
            || terms.text(n).eq_ignore_ascii_case("END"))
        && words(terms, element)
            .nth(1)
            .is_some_and(|i| terms.kind(i) == WORD && terms.text(i).eq_ignore_ascii_case("OF"))
    {
        return None;
    }
    // 2
    if !terms.is_name(n) {
        return None;
    }
    let mut rest = n + 1;
    let mut length = None;
    if rest < end && terms.kind(rest) == LPAREN && terms.glued(rest) {
        if rest + 2 < end
            && terms.kind(rest + 1) == WORD
            && terms.glued(rest + 1)
            && terms.kind(rest + 2) == RPAREN
            && terms.glued(rest + 2)
        {
            length = Some(rest + 1);
            rest += 3;
        } else {
            return None;
        }
    } else if rest < end && terms.glued(rest) {
        return None;
    }
    // 3
    let level0 = terms.at_depth_0(element.clone());
    let free = |w: &str| level0.iter().any(|&i| terms.free_is(i, w));
    // `STRUCTURE` (`DATA x STRUCTURE y`, `INCLUDE STRUCTURE y`) is not a
    // type: the rows would write `TYPE c LENGTH 1` in front of it. The text
    // does not name it; reading that rewrites less.
    if free("LIKE") || free("OCCURS") || free("STRUCTURE") {
        return None;
    }
    // 4
    if let Some(l) = length {
        let t = terms.text(l);
        if t.len() >= 2 && t.starts_with('0') {
            return None;
        }
        if free("LENGTH") {
            return None;
        }
    }
    // 5
    let at_rest = |w: &str| rest < end && terms.free_is(rest, w);
    let is_t = |i: usize| {
        i < end
            && terms.free_word(i)
            && ["c", "n", "x", "p"]
                .iter()
                .any(|w| terms.text(i).eq_ignore_ascii_case(w))
            && (i + 1 == end || !terms.glued(i + 1))
    };
    let is_p = |i: usize| terms.text(i).eq_ignore_ascii_case("p");
    let next_is = |i: usize, w: &str| i + 1 < end && terms.free_is(i + 1, w);
    if !at_rest("TYPE") && free("DECIMALS") {
        return None;
    }
    let row = if let Some(l) = length {
        let (n_text, l_text) = (text(n), text(l));
        if !at_rest("TYPE") {
            Row {
                range: n..rest,
                sequence: vec![n_text, "TYPE".into(), "c".into(), "LENGTH".into(), l_text],
            }
        } else if is_t(rest + 1) {
            let t = rest + 1;
            let mut sequence = vec![n_text, text(rest), text(t), "LENGTH".into(), l_text];
            if is_p(t) && !next_is(t, "DECIMALS") {
                sequence.extend(["DECIMALS".to_string(), "0".to_string()]);
            }
            Row {
                range: n..t + 1,
                sequence,
            }
        } else {
            return None;
        }
    } else if at_rest("LENGTH") {
        if rest + 1 >= end {
            return None;
        }
        Row {
            range: n..n + 1,
            sequence: vec![text(n), "TYPE".into(), "c".into()],
        }
    } else if at_rest("TYPE") {
        let t = rest + 1;
        if !is_t(t) {
            return None;
        }
        if !is_p(t) {
            if next_is(t, "LENGTH") {
                return None;
            }
            Row {
                range: t..t + 1,
                sequence: vec![text(t), "LENGTH".into(), "1".into()],
            }
        } else if next_is(t, "LENGTH") {
            let len = t + 2;
            if len >= end || next_is(len, "DECIMALS") {
                return None;
            }
            Row {
                range: len..len + 1,
                sequence: vec![text(len), "DECIMALS".into(), "0".into()],
            }
        } else if next_is(t, "DECIMALS") {
            if t + 2 >= end {
                return None;
            }
            Row {
                range: t..t + 1,
                sequence: vec![text(t), "LENGTH".into(), "8".into()],
            }
        } else {
            Row {
                range: t..t + 1,
                sequence: vec![
                    text(t),
                    "LENGTH".into(),
                    "8".into(),
                    "DECIMALS".into(),
                    "0".into(),
                ],
            }
        }
    } else {
        Row {
            range: n..n + 1,
            sequence: vec![
                text(n),
                "TYPE".into(),
                "c".into(),
                "LENGTH".into(),
                "1".into(),
            ],
        }
    };
    // a word the sequence would add that the element already holds at depth 0
    // outside the range; a `TYPE` copied from the range counts, in any letter
    // case, so that the decision does not depend on how the input writes it
    if row.sequence.iter().skip(1).any(|w| {
        ADDED.iter().any(|a| a.eq_ignore_ascii_case(w))
            && level0
                .iter()
                .any(|&i| !row.range.contains(&i) && terms.free_is(i, w))
    }) {
        return None;
    }
    Some(row)
}

fn edit(terms: &Terms, element: Range<usize>) -> Option<Edit> {
    let row = row(terms, &element)?;
    // 6
    let (first, last) = (row.range.start, row.range.end - 1);
    if row.range.clone().any(|i| {
        terms.kind(i) == PRAGMA
            || (i != last && terms.has_trailing_comment(i))
            || (i != first && terms.has_leading_comment(i))
    }) {
        return None;
    }
    let with = row
        .sequence
        .into_iter()
        .enumerate()
        .map(|(k, text)| Item::New {
            text,
            glued: k == 0 && terms.glued(first),
        })
        .collect();
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(first as u32),
        range: row.range,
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
            "DATA lv_flag.\n",
            "DATA lv_flag TYPE c LENGTH 1.\n",
            &["lv_flag → +lv_flag +TYPE +c +LENGTH +1"],
        );
        case(
            "DATA lv_text(30).\n",
            "DATA lv_text TYPE c LENGTH 30.\n",
            &["lv_text ( 30 ) → +lv_text +TYPE +c +LENGTH +30"],
        );
        case(
            "DATA lv_num TYPE n.\n",
            "DATA lv_num TYPE n LENGTH 1.\n",
            &["n → +n +LENGTH +1"],
        );
        case(
            "DATA lv_amount TYPE p.\n",
            "DATA lv_amount TYPE p LENGTH 8 DECIMALS 0.\n",
            &["p → +p +LENGTH +8 +DECIMALS +0"],
        );
        case(
            "DATA lv_rate(5) TYPE p DECIMALS 2.\n",
            "DATA lv_rate TYPE p LENGTH 5 DECIMALS 2.\n",
            &["lv_rate ( 5 ) TYPE p → +lv_rate +TYPE +p +LENGTH +5"],
        );
        case(
            "DATA lv_price TYPE p LENGTH 10.\n",
            "DATA lv_price TYPE p LENGTH 10 DECIMALS 0.\n",
            &["10 → +10 +DECIMALS +0"],
        );
        case(
            "CONSTANTS lc_yes VALUE 'X'.\n",
            "CONSTANTS lc_yes TYPE c LENGTH 1 VALUE 'X'.\n",
            &["lc_yes → +lc_yes +TYPE +c +LENGTH +1"],
        );
        case(
            "DATA: lv_a, lv_b(3) TYPE x, lv_c TYPE i.\n",
            "DATA: lv_a TYPE c LENGTH 1, lv_b TYPE x LENGTH 3, lv_c TYPE i.\n",
            &[
                "lv_a → +lv_a +TYPE +c +LENGTH +1",
                "lv_b ( 3 ) TYPE x → +lv_b +TYPE +x +LENGTH +3",
            ],
        );
        case(
            "TYPES ty_code(4).\n",
            "TYPES ty_code TYPE c LENGTH 4.\n",
            &["ty_code ( 4 ) → +ty_code +TYPE +c +LENGTH +4"],
        );
        case(
            "DATA lv_len(lc_len) ##NEEDED.\n",
            "DATA lv_len TYPE c LENGTH lc_len ##NEEDED.\n",
            &["lv_len ( lc_len ) → +lv_len +TYPE +c +LENGTH +lc_len"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("DATA lv_x LIKE lv_y.\n");
        none("DATA lt_lines(72) OCCURS 0.\n");
        none("DATA lv_i(4) TYPE i.\n");
        none("DATA gv_jobno(03) TYPE n.\n");
        none(
            "TYPES: BEGIN OF ENUM ty_color,\n         red,\n         green,\n       END OF ENUM ty_color.\n",
        );
        none("DATA lv_x(5) \" width\n  TYPE p.\n");
    }

    #[test]
    fn every_row_of_the_table() {
        // N, rest not starting with TYPE or LENGTH
        case(
            "DATA lv_x VALUE 'A'.\n",
            "DATA lv_x TYPE c LENGTH 1 VALUE 'A'.\n",
            &["lv_x → +lv_x +TYPE +c +LENGTH +1"],
        );
        case(
            "CLASS-DATA gv_x READ-ONLY.\n",
            "CLASS-DATA gv_x TYPE c LENGTH 1 READ-ONLY.\n",
            &["gv_x → +gv_x +TYPE +c +LENGTH +1"],
        );
        // N LENGTH len
        case(
            "DATA lv_x LENGTH 5.\n",
            "DATA lv_x TYPE c LENGTH 5.\n",
            &["lv_x → +lv_x +TYPE +c"],
        );
        // N(L), rest not starting with TYPE
        case(
            "DATA lv_x(5) VALUE 'A'.\n",
            "DATA lv_x TYPE c LENGTH 5 VALUE 'A'.\n",
            &["lv_x ( 5 ) → +lv_x +TYPE +c +LENGTH +5"],
        );
        // N(L) TYPE t
        for t in ["c", "n", "x", "C"] {
            case(
                &format!("DATA lv_x(5) TYPE {t}.\n"),
                &format!("DATA lv_x TYPE {t} LENGTH 5.\n"),
                &[&format!(
                    "lv_x ( 5 ) TYPE {t} → +lv_x +TYPE +{t} +LENGTH +5"
                )],
            );
        }
        // N(L) TYPE p, with and without DECIMALS
        case(
            "DATA lv_x(5) TYPE p.\n",
            "DATA lv_x TYPE p LENGTH 5 DECIMALS 0.\n",
            &["lv_x ( 5 ) TYPE p → +lv_x +TYPE +p +LENGTH +5 +DECIMALS +0"],
        );
        // N TYPE t
        for t in ["c", "n", "x", "N"] {
            case(
                &format!("DATA lv_x TYPE {t}.\n"),
                &format!("DATA lv_x TYPE {t} LENGTH 1.\n"),
                &[&format!("{t} → +{t} +LENGTH +1")],
            );
        }
        case(
            "DATA lv_x TYPE c VALUE 'A'.\n",
            "DATA lv_x TYPE c LENGTH 1 VALUE 'A'.\n",
            &["c → +c +LENGTH +1"],
        );
        // N TYPE p, with DECIMALS, with LENGTH
        case(
            "DATA lv_x TYPE p DECIMALS 2.\n",
            "DATA lv_x TYPE p LENGTH 8 DECIMALS 2.\n",
            &["p → +p +LENGTH +8"],
        );
        case(
            "DATA lv_x TYPE p LENGTH 10 DECIMALS 2.\n",
            "DATA lv_x TYPE p LENGTH 10 DECIMALS 2.\n",
            &[],
        );
        case(
            "DATA lv_x TYPE p LENGTH 10 VALUE 1.\n",
            "DATA lv_x TYPE p LENGTH 10 DECIMALS 0 VALUE 1.\n",
            &["10 → +10 +DECIMALS +0"],
        );
        // already explicit
        none("DATA lv_x TYPE c LENGTH 1.\n");
        none("DATA lv_x TYPE n LENGTH 4.\n");
        none("DATA lv_x TYPE i.\n");
        none("DATA lv_x TYPE string.\n");
        none("DATA lv_x TYPE REF TO cl_x.\n");
        none("DATA lv_x TYPE STANDARD TABLE OF ty WITH EMPTY KEY.\n");
        none("DATA lv_x TYPE d.\n");
        none("DATA lv_x(8) TYPE d.\n");
        none("DATA lv_x(8) TYPE t.\n");
        none("DATA lv_x(8) TYPE f.\n");
        none("DATA lv_x(8) TYPE string.\n");
        none("DATA lv_x(8) TYPE zty.\n");
    }

    #[test]
    fn the_case_of_the_tokens_stays() {
        case(
            "data LV_X(5) type P.\n",
            "data LV_X type P LENGTH 5 DECIMALS 0.\n",
            &["LV_X ( 5 ) type P → +LV_X +type +P +LENGTH +5 +DECIMALS +0"],
        );
        case(
            "data lv_n type N.\n",
            "data lv_n type N LENGTH 1.\n",
            &["N → +N +LENGTH +1"],
        );
    }

    #[test]
    fn the_five_statements() {
        for lead in ["DATA", "CLASS-DATA", "STATICS", "CONSTANTS", "TYPES"] {
            case(
                &format!("{lead} lv_x.\n"),
                &format!("{lead} lv_x TYPE c LENGTH 1.\n"),
                &["lv_x → +lv_x +TYPE +c +LENGTH +1"],
            );
        }
        for lead in [
            "PARAMETERS",
            "SELECT-OPTIONS",
            "FIELD-SYMBOLS",
            "RANGES",
            "METHODS",
            "CLASS-METHODS",
            "EVENTS",
            "INCLUDE",
            "TABLES",
        ] {
            none(&format!("{lead} lv_x.\n"));
        }
        // a pragma in front of the lead word
        case(
            "##NEEDED DATA lv_x.\n",
            "##NEEDED DATA lv_x TYPE c LENGTH 1.\n",
            &["lv_x → +lv_x +TYPE +c +LENGTH +1"],
        );
        // a name word, not a keyword
        none("data = 1.\n");
        none("DEFINE m.\n  DATA &1.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn chains() {
        // glued and spaced commas
        case(
            "DATA: a,b(3),c TYPE n,\n      d TYPE p.\n",
            "DATA: a TYPE c LENGTH 1,b TYPE c LENGTH 3,c TYPE n LENGTH 1,\n      d TYPE p LENGTH 8 DECIMALS 0.\n",
            &[
                "a → +a +TYPE +c +LENGTH +1",
                "b ( 3 ) → +b +TYPE +c +LENGTH +3",
                "n → +n +LENGTH +1",
                "p → +p +LENGTH +8 +DECIMALS +0",
            ],
        );
        case(
            "DATA : a , b(3) .\n",
            "DATA : a TYPE c LENGTH 1 , b TYPE c LENGTH 3 .\n",
            &[
                "a → +a +TYPE +c +LENGTH +1",
                "b ( 3 ) → +b +TYPE +c +LENGTH +3",
            ],
        );
        // a colon that does not follow the lead word
        none("DATA lv_x: a, b.\n");
        none("DATA a, b: c.\n");
        // elements in brackets of VALUE
        case(
            "DATA: a VALUE 'A', b VALUE 'B'.\n",
            "DATA: a TYPE c LENGTH 1 VALUE 'A', b TYPE c LENGTH 1 VALUE 'B'.\n",
            &["a → +a +TYPE +c +LENGTH +1", "b → +b +TYPE +c +LENGTH +1"],
        );
    }

    #[test]
    fn begin_of_end_of_and_enumerations() {
        case(
            "DATA: BEGIN OF ls,\n        a,\n        b(3),\n      END OF ls.\n",
            "DATA: BEGIN OF ls,\n        a TYPE c LENGTH 1,\n        b TYPE c LENGTH 3,\n      END OF ls.\n",
            &[
                "a → +a +TYPE +c +LENGTH +1",
                "b ( 3 ) → +b +TYPE +c +LENGTH +3",
            ],
        );
        none("DATA BEGIN OF ls OCCURS 0.\n");
        none("TYPES BEGIN OF ts.\nTYPES END OF ts.\n");
        // in front of, inside, and behind an enumeration
        case(
            "TYPES BEGIN OF ENUM ty_e.\nTYPES red.\nTYPES END OF ENUM ty_e.\nTYPES ty_x(3).\n",
            "TYPES BEGIN OF ENUM ty_e.\nTYPES red.\nTYPES END OF ENUM ty_e.\nTYPES ty_x TYPE c LENGTH 3.\n",
            &["ty_x ( 3 ) → +ty_x +TYPE +c +LENGTH +3"],
        );
        case(
            "TYPES ty_a(2).\nTYPES: BEGIN OF ENUM ty_e,\n  red,\n  green,\nEND OF ENUM ty_e.\n",
            "TYPES ty_a TYPE c LENGTH 2.\nTYPES: BEGIN OF ENUM ty_e,\n  red,\n  green,\nEND OF ENUM ty_e.\n",
            &["ty_a ( 2 ) → +ty_a +TYPE +c +LENGTH +2"],
        );
        // a nested enumeration inside a structure, behind it the level is 0
        case(
            "TYPES: BEGIN OF ENUM ty_e,\n  red,\nEND OF ENUM ty_e,\n  ty_z(2).\n",
            "TYPES: BEGIN OF ENUM ty_e,\n  red,\nEND OF ENUM ty_e,\n  ty_z TYPE c LENGTH 2.\n",
            &["ty_z ( 2 ) → +ty_z +TYPE +c +LENGTH +2"],
        );
        // BASE TYPE and STRUCTURE of an enumeration, other statements inside
        none(
            "TYPES BEGIN OF ENUM ty_e BASE TYPE n.\nTYPES red VALUE IS INITIAL.\nTYPES END OF ENUM ty_e.\n",
        );
        none("TYPES BEGIN OF ENUM ty_e.\nDATA lv_x.\nTYPES END OF ENUM ty_e.\n");
    }

    #[test]
    fn like_occurs_and_other_additions() {
        none("DATA lv_x LIKE lv_y.\n");
        none("DATA lv_x(5) LIKE lv_y.\n");
        none("DATA x STRUCTURE y.\n");
        none("DATA: BEGIN OF ls,\n        INCLUDE STRUCTURE zs,\n      END OF ls.\n");
        none("DATA lt_x OCCURS 0.\n");
        // a length together with LENGTH
        none("DATA lv_x(5) LENGTH 5.\n");
        none("DATA lv_x(5) TYPE c LENGTH 5.\n");
        // a TYPE or LENGTH the pragma hides from the first row
        none("DATA lv_x ##P LENGTH 5.\n");
        none("DATA lv_x ##P TYPE c.\n");
        none("DATA lv_x ##P DECIMALS 2.\n");
        none("DATA lv_x DECIMALS 2.\n");
        none("DATA lv_x(5) DECIMALS 2.\n");
        // a TYPE behind a LENGTH
        none("DATA lv_x LENGTH 5 TYPE c.\n");
        none("DATA lv_x TYPE p DECIMALS 2 LENGTH 5.\n");
        // an unclear element
        none("DATA lv_x(lc_a + 1) TYPE c.\n");
        none("DATA lv_x[].\n");
        none("DATA 1.\n");
        none("DATA.\n");
        none("DATA lv_x TYPE.\n");
        none("DATA lv_x LENGTH.\n");
        none("DATA lv_x TYPE p LENGTH.\n");
        none("DATA lv_x TYPE p DECIMALS.\n");
        none("DATA lv_x TYPE c LENGTH 1 TYPE n.\n");
    }

    #[test]
    fn leading_zeros_in_the_length() {
        none("DATA gv_jobno(03) TYPE n.\n");
        none("DATA y(05).\n");
        none("DATA z(05) TYPE p.\n");
        none("DATA z(05) TYPE c.\n");
        none("DATA: a(05), b(05).\n");
        // zero and numbers without a leading zero are fine
        case(
            "DATA y(0).\n",
            "DATA y TYPE c LENGTH 0.\n",
            &["y ( 0 ) → +y +TYPE +c +LENGTH +0"],
        );
        case(
            "DATA y(30).\n",
            "DATA y TYPE c LENGTH 30.\n",
            &["y ( 30 ) → +y +TYPE +c +LENGTH +30"],
        );
        // in a chain the other elements are rewritten
        case(
            "DATA: a(05), b.\n",
            "DATA: a(05), b TYPE c LENGTH 1.\n",
            &["b → +b +TYPE +c +LENGTH +1"],
        );
    }

    #[test]
    fn comments_and_pragmas() {
        // a comment behind the element, in front of the statement
        case(
            "\" flag\nDATA lv_x. \" the flag\n",
            "\" flag\nDATA lv_x TYPE c LENGTH 1. \" the flag\n",
            &["lv_x → +lv_x +TYPE +c +LENGTH +1"],
        );
        case(
            "DATA lv_x \" flag\n  VALUE 'A'.\n",
            "DATA lv_x TYPE c LENGTH 1 \" flag\n  VALUE 'A'.\n",
            &["lv_x → +lv_x +TYPE +c +LENGTH +1"],
        );
        case(
            "DATA: lv_a, \" first\n      lv_b.\n",
            "DATA: lv_a TYPE c LENGTH 1, \" first\n      lv_b TYPE c LENGTH 1.\n",
            &[
                "lv_a → +lv_a +TYPE +c +LENGTH +1",
                "lv_b → +lv_b +TYPE +c +LENGTH +1",
            ],
        );
        // a comment inside the range
        none("DATA lv_x(5) \" width\n  TYPE p.\n");
        none("DATA lv_x(\" c\n5) TYPE c.\n");
        // a pragma inside the range
        none("DATA lv_x(5) ##P TYPE c.\n");
        // a pragma at the end of the element
        case(
            "DATA lv_x TYPE n ##NEEDED.\n",
            "DATA lv_x TYPE n LENGTH 1 ##NEEDED.\n",
            &["n → +n +LENGTH +1"],
        );
        // a pragma in front of the element
        case(
            "DATA: ##NEEDED lv_x, lv_y.\n",
            "DATA: ##NEEDED lv_x TYPE c LENGTH 1, lv_y TYPE c LENGTH 1.\n",
            &[
                "lv_x → +lv_x +TYPE +c +LENGTH +1",
                "lv_y → +lv_y +TYPE +c +LENGTH +1",
            ],
        );
    }

    #[test]
    fn interaction_with_abap_fix_003() {
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-015"],
            None,
            "DATA: lv_x(3).\n",
            "DATA lv_x TYPE c LENGTH 3.\n",
        );
    }
}
