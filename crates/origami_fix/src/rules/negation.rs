//! The negation N(c) of docs/REWRITES.md ("Negated conditions"), shared by
//! ABAP-FIX-027, 028, 030 and 031: a token operation on the condition c of an
//! `IF` or `CHECK` statement, read on c alone.

use super::terms::Terms;
use crate::{Item, Step};
use origami_abap::kinds::*;
use std::ops::Range;

/// The comparison operators of the table of complements, with their
/// complement.
const COMPLEMENTS: &[(&str, &str)] = &[
    ("=", "<>"),
    ("EQ", "<>"),
    ("<>", "="),
    ("NE", "="),
    ("><", "="),
    ("<", ">="),
    ("LT", ">="),
    (">=", "<"),
    ("GE", "<"),
    ("=>", "<"),
    (">", "<="),
    ("GT", "<="),
    ("<=", ">"),
    ("LE", ">"),
    ("=<", ">"),
    ("CO", "CN"),
    ("CN", "CO"),
    ("CA", "NA"),
    ("NA", "CA"),
    ("CS", "NS"),
    ("NS", "CS"),
    ("CP", "NP"),
    ("NP", "CP"),
];

/// The other operator words besides the comparison operators.
const OTHERS: &[&str] = &["AND", "OR", "EQUIV", "NOT", "IS", "IN", "BETWEEN"];

fn complement(op: &str) -> Option<&'static str> {
    COMPLEMENTS.iter().find(|(o, _)| *o == op).map(|(_, c)| *c)
}

fn new(text: &str) -> Item {
    Item::New {
        text: text.to_string(),
        glued: false,
    }
}

/// The negation of the condition `c` (the tokens `c` of `step`), as the
/// items that stand in the place of c; `None` when c has no negation
/// (line 1: one data object) or holds a `PRAGMA`, `COLON` or `COMMA`.
pub fn negate(step: &Step, terms: &Terms, c: Range<usize>) -> Option<Vec<Item>> {
    if c.is_empty()
        || c.clone()
            .any(|i| matches!(terms.kind(i), PRAGMA | COLON | COMMA | OPAQUE))
    {
        return None;
    }
    let keep = |r: Range<usize>| r.map(|i| Item::keep(step, i));
    // the operator words: free words at depth 0
    let ops: Vec<(usize, String)> = terms
        .at_depth_0(c.clone())
        .into_iter()
        .filter(|&i| terms.free_word(i))
        .map(|i| (i, terms.text(i).to_ascii_uppercase()))
        .filter(|(_, t)| OTHERS.contains(&t.as_str()) || complement(t).is_some())
        .collect();
    let count = |w: &str| ops.iter().filter(|(_, t)| t == w).count();
    let one_relational =
        count("OR") == 0 && count("EQUIV") == 0 && count("AND") <= count("BETWEEN");
    // 1
    if terms.data_object(c.start) == Some(c.end) {
        return None;
    }
    // 2
    if !one_relational {
        return Some(
            [new("NOT"), new("(")]
                .into_iter()
                .chain(keep(c.clone()))
                .chain([new(")")])
                .collect(),
        );
    }
    // 3
    if terms.free_is(c.start, "NOT") {
        return (c.len() > 1).then(|| keep(c.start + 1..c.end).collect());
    }
    let words: Vec<&str> = ops.iter().map(|(_, t)| t.as_str()).collect();
    let at = |k: usize| ops[k].0;
    // 4
    if let [(op, text)] = &ops[..]
        && let Some(comp) = complement(text)
        && *op > c.start
        && *op + 1 < c.end
    {
        let mut items: Vec<Item> = keep(c.start..*op).collect();
        items.push(Item::New {
            text: comp.to_string(),
            glued: terms.glued(*op),
        });
        items.extend(keep(*op + 1..c.end));
        return Some(items);
    }
    // 5
    if words == ["IS"] && at(0) + 1 < c.end {
        let mut items: Vec<Item> = keep(c.start..at(0) + 1).collect();
        items.push(new("NOT"));
        items.extend(keep(at(0) + 1..c.end));
        return Some(items);
    }
    if words == ["IS", "NOT"] && at(1) == at(0) + 1 && at(1) + 1 < c.end {
        return Some(without(step, &c, at(1)));
    }
    // 6
    if words == ["IN"] && at(0) > c.start && at(0) + 1 < c.end {
        let mut items: Vec<Item> = keep(c.start..at(0)).collect();
        items.push(new("NOT"));
        items.extend(keep(at(0)..c.end));
        return Some(items);
    }
    if words == ["NOT", "IN"] && at(0) + 1 == at(1) && at(0) > c.start && at(1) + 1 < c.end {
        return Some(without(step, &c, at(0)));
    }
    // 7
    if words == ["BETWEEN", "AND"] && at(0) > c.start {
        let mut items: Vec<Item> = keep(c.start..at(0)).collect();
        items.push(new("NOT"));
        items.extend(keep(at(0)..c.end));
        return Some(items);
    }
    if words == ["NOT", "BETWEEN", "AND"] && at(0) + 1 == at(1) && at(0) > c.start {
        return Some(without(step, &c, at(0)));
    }
    // 8
    Some([new("NOT")].into_iter().chain(keep(c)).collect())
}

/// c without its token `i`.
fn without(step: &Step, c: &Range<usize>, i: usize) -> Vec<Item> {
    (c.start..c.end)
        .filter(|&k| k != i)
        .map(|k| Item::keep(step, k))
        .collect()
}

/// Whether the first item of N(c) is a kept token that is glued: written
/// behind a new `IF` or the kept one it would change the statement's first
/// word, so the rules leave such a statement.
pub fn starts_glued(items: &[Item]) -> bool {
    matches!(items.first(), Some(Item::Kept { glued: true, .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use origami_syntax::TokenIndex;

    /// N(c) of `c` as text, the new tokens marked with a `+`.
    fn n(c: &str) -> Option<String> {
        let step = Step::new(format!("IF {c}.\nENDIF.\n")).expect("a source that parses");
        let terms = Terms::new(&step);
        let stmt = step.statements[0].clone();
        let items = negate(&step, &terms, stmt.start + 1..stmt.end - 1)?;
        Some(
            items
                .iter()
                .map(|x| match x {
                    Item::New { text, .. } => format!("+{text}"),
                    other => step
                        .token_text(TokenIndex(other.kept().unwrap() as u32))
                        .to_string(),
                })
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    #[test]
    fn a_data_object_has_no_negation() {
        assert_eq!(n("sel"), None);
        assert_eq!(n("lo->attr"), None);
        assert_eq!(n("'X'"), None);
    }

    #[test]
    fn what_is_not_one_relational_expression_gets_brackets() {
        assert_eq!(n("a = 1 AND b = 2").unwrap(), "+NOT +( a = 1 AND b = 2 +)");
        assert_eq!(n("a = 1 OR b = 2").unwrap(), "+NOT +( a = 1 OR b = 2 +)");
        assert_eq!(
            n("a = 1 EQUIV b = 2").unwrap(),
            "+NOT +( a = 1 EQUIV b = 2 +)"
        );
        // a leading NOT does not help when the whole is not one expression
        assert_eq!(
            n("NOT a = 1 AND b = 2").unwrap(),
            "+NOT +( NOT a = 1 AND b = 2 +)"
        );
        assert_eq!(
            n("a BETWEEN 1 AND 5 AND b = 2").unwrap(),
            "+NOT +( a BETWEEN 1 AND 5 AND b = 2 +)"
        );
    }

    #[test]
    fn a_leading_not_is_removed() {
        assert_eq!(n("NOT a IS INITIAL").unwrap(), "a IS INITIAL");
        assert_eq!(n("NOT lo->m( )").unwrap(), "lo -> m ( )");
        assert_eq!(n("NOT ( a AND b )").unwrap(), "( a AND b )");
        assert_eq!(n("NOT a BETWEEN 1 AND 5").unwrap(), "a BETWEEN 1 AND 5");
        assert_eq!(n("not a IN r").unwrap(), "a IN r");
    }

    #[test]
    fn a_comparison_gets_its_complement() {
        for (op, comp) in [
            ("=", "<>"),
            ("EQ", "<>"),
            ("<>", "="),
            ("NE", "="),
            ("><", "="),
            ("<", ">="),
            ("LT", ">="),
            (">=", "<"),
            ("GE", "<"),
            ("=>", "<"),
            (">", "<="),
            ("GT", "<="),
            ("<=", ">"),
            ("LE", ">"),
            ("=<", ">"),
            ("CO", "CN"),
            ("CN", "CO"),
            ("CA", "NA"),
            ("NA", "CA"),
            ("CS", "NS"),
            ("NS", "CS"),
            ("CP", "NP"),
            ("NP", "CP"),
        ] {
            assert_eq!(
                n(&format!("a {op} b")).unwrap(),
                format!("a +{comp} b"),
                "{op}"
            );
        }
        assert_eq!(
            n("ls_item-active = abap_true").unwrap(),
            "ls_item-active +<> abap_true"
        );
        assert_eq!(n("lv_n > 0").unwrap(), "lv_n +<= 0");
        // letter case of the input does not matter, the new word is upper case
        assert_eq!(n("a eq b").unwrap(), "a +<> b");
    }

    #[test]
    fn is_in_and_between_gain_or_lose_a_not() {
        assert_eq!(n("a IS INITIAL").unwrap(), "a IS +NOT INITIAL");
        assert_eq!(n("a IS NOT INITIAL").unwrap(), "a IS INITIAL");
        assert_eq!(n("lo IS BOUND").unwrap(), "lo IS +NOT BOUND");
        assert_eq!(
            n("lo IS INSTANCE OF cl_x").unwrap(),
            "lo IS +NOT INSTANCE OF cl_x"
        );
        assert_eq!(n("a IN r").unwrap(), "a +NOT IN r");
        assert_eq!(n("a NOT IN r").unwrap(), "a IN r");
        assert_eq!(n("a BETWEEN 1 AND 5").unwrap(), "a +NOT BETWEEN 1 AND 5");
        assert_eq!(n("a NOT BETWEEN 1 AND 5").unwrap(), "a BETWEEN 1 AND 5");
    }

    #[test]
    fn everything_else_gets_not_in_front() {
        assert_eq!(
            n("lo_x->is_valid( ls_item )").unwrap(),
            "+NOT lo_x -> is_valid ( ls_item )"
        );
        assert_eq!(n("a BYTE-CO b").unwrap(), "+NOT a BYTE-CO b");
        assert_eq!(n("( a = b )").unwrap(), "+NOT ( a = b )");
        assert_eq!(n("a = b = c").unwrap(), "+NOT a = b = c");
        // an operator word that is a name only adds a word
        assert_eq!(n("eq( )").unwrap(), "+NOT eq ( )");
    }

    #[test]
    fn operator_words_inside_brackets_do_not_count() {
        // the comparison inside the call is at depth 1
        assert_eq!(n("lo->m( a = 1 )").unwrap(), "+NOT lo -> m ( a = 1 )");
        assert_eq!(
            n("xsdbool( a = 1 OR b = 2 )").unwrap(),
            "+NOT xsdbool ( a = 1 OR b = 2 )"
        );
    }

    #[test]
    fn conditions_with_pragmas_commas_or_colons_have_none() {
        assert_eq!(n("a = 1 ##NEEDED"), None);
    }
}
