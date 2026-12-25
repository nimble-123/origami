//! Helpers of the rules of ABAP-FIX-006 and ABAP-FIX-010 to ABAP-FIX-015
//! that read the same terms of docs/REWRITES.md: the tail of a statement, a
//! parameter list behind `EXPORTING`, the chain elements of a declaration,
//! an inline declaration and a word inside a verbatim token.

use super::terms::Terms;
use crate::Step;
use origami_abap::kinds::*;
use std::ops::Range;

/// The index of the first token of the tail ("Terms"): the `PRAGMA` tokens
/// directly in front of the period of `stmt`. The period when there are none.
pub fn tail_start(terms: &Terms, stmt: &Range<usize>) -> usize {
    let mut t = stmt.end - 1;
    while t > stmt.start && terms.kind(t - 1) == PRAGMA {
        t -= 1;
    }
    t
}

/// The additions after the class of `CREATE OBJECT` and `RAISE … TYPE`:
/// `from` up to the tail `tail` is either empty (`Some(None)`) or the free
/// `WORD` `EXPORTING` and a parameter list P that is not empty, starts with
/// a `WORD` and the free `WORD` `=` and has no free `EXCEPTIONS` at depth 0
/// (`Some(Some((E, P)))`). Anything else is `None`.
pub fn exporting(terms: &Terms, from: usize, tail: usize) -> Option<Option<(usize, Range<usize>)>> {
    if from == tail {
        return Some(None);
    }
    if from > tail || !terms.free_is(from, "EXPORTING") {
        return None;
    }
    let p = from + 1..tail;
    if p.len() < 2
        || terms.kind(p.start) != WORD
        || !terms.free_is(p.start + 1, "=")
        || terms
            .at_depth_0(p.clone())
            .into_iter()
            .any(|i| terms.free_is(i, "EXCEPTIONS"))
    {
        return None;
    }
    Some(Some((from, p)))
}

/// The end of the inline declaration ("Terms") that starts at token `i`:
/// `DATA(x)` or `FINAL(x)`.
pub fn inline_declaration(terms: &Terms, i: usize, limit: usize) -> Option<usize> {
    (i + 3 < limit
        && terms.kind(i) == WORD
        && (terms.text(i).eq_ignore_ascii_case("DATA")
            || terms.text(i).eq_ignore_ascii_case("FINAL"))
        && terms.kind(i + 1) == LPAREN
        && terms.kind(i + 2) == WORD
        && terms.kind(i + 3) == RPAREN
        && (i + 1..=i + 3).all(|k| terms.glued(k)))
    .then_some(i + 4)
}

/// The chain elements of a declaration ("Local variable"): the token ranges
/// after the lead word at `lead`, or after a colon directly behind it, up to
/// the next `COMMA` at depth 0 or the period. Empty elements are left out.
pub fn elements(terms: &Terms, stmt: &Range<usize>, lead: usize) -> Vec<Range<usize>> {
    let period = stmt.end - 1;
    let mut from = lead + 1;
    if from < period && terms.kind(from) == COLON {
        from += 1;
    }
    let mut out = Vec::new();
    let mut start = from;
    for j in terms.at_depth_0(from..period) {
        if terms.kind(j) == COMMA {
            out.push(start..j);
            start = j + 1;
        }
    }
    out.push(start..period);
    out.retain(|e| !e.is_empty());
    out
}

/// The elements of a chain whose colon directly follows the first token of
/// `stmt` (docs/REWRITES.md, "Chains" of ABAP-FIX-004 and 005, and
/// ABAP-FIX-025): the token ranges after the colon, separated by the
/// `COMMA`s. `None` unless the statement has no other colon, every comma of
/// it stands at depth 0, there are two or more elements and none is empty.
pub fn chain_elements(terms: &Terms, stmt: &Range<usize>) -> Option<Vec<Range<usize>>> {
    let colon = stmt.start + 1;
    let period = stmt.end - 1;
    if colon >= period || terms.kind(colon) != COLON {
        return None;
    }
    let body = colon + 1..period;
    if body.clone().any(|i| terms.kind(i) == COLON) {
        return None;
    }
    let all = body.clone().filter(|&i| terms.kind(i) == COMMA).count();
    let mut elements = Vec::new();
    let mut start = body.start;
    for j in terms.at_depth_0(body) {
        if terms.kind(j) == COMMA {
            elements.push(start..j);
            start = j + 1;
        }
    }
    if elements.len() != all {
        return None;
    }
    elements.push(start..period);
    (elements.len() >= 2 && elements.iter().all(|e| !e.is_empty())).then_some(elements)
}

/// Whether no comment is attached to a token of `stmt` except comments that
/// lead its first token and comments that trail a comma or the period.
pub fn only_chain_comments(terms: &Terms, stmt: &Range<usize>) -> bool {
    stmt.clone().all(|i| {
        (i == stmt.start || !terms.has_leading_comment(i))
            && (matches!(terms.kind(i), COMMA | PERIOD) || !terms.has_trailing_comment(i))
    })
}

/// The variable name of a word ("Terms"): its text up to the first `-` or
/// `+` (`lv_x` for `lv_x+2`, the word of `lv_x+2(3)`).
pub fn variable_name(text: &str) -> &str {
    text.split(['-', '+']).next().unwrap_or(text)
}

/// Whether a word with this text names the variable name `name` ("Terms"):
/// its own variable name or that of an offset after a `+` is `name`, in any
/// letter case (`lv_y+lv_x` names `lv_y` and `lv_x`).
pub fn names(text: &str, name: &str) -> bool {
    text.split('+')
        .any(|part| variable_name(part).eq_ignore_ascii_case(name))
}

/// Whether `text` contains `word` as a word, in any letter case: bounded on
/// both sides by the start or end of `text` or by a character that is not a
/// letter, a digit or `_` (ABAP-FIX-010, condition 8).
pub fn contains_word(text: &str, word: &str) -> bool {
    let (t, w) = (text.as_bytes(), word.as_bytes());
    let boundary = |b: u8| !(b.is_ascii_alphanumeric() || b == b'_');
    !w.is_empty()
        && t.windows(w.len()).enumerate().any(|(i, x)| {
            x.eq_ignore_ascii_case(w)
                && (i == 0 || boundary(t[i - 1]))
                && t.get(i + w.len()).is_none_or(|&b| boundary(b))
        })
}

/// Whether `text` contains `needle` in any letter case.
pub fn contains_ci(text: &str, needle: &str) -> bool {
    let n = needle.as_bytes();
    text.as_bytes()
        .windows(n.len())
        .any(|w| w.eq_ignore_ascii_case(n))
}

/// Whether the file reads `sy-tfill` or `sy-tleng` in any way
/// the tokens show.
pub fn reads_system_fields(step: &Step, terms: &Terms) -> bool {
    (0..step.tokens().len()).any(|i| {
        let text = terms.text(i);
        contains_ci(text, "-tfill")
            || contains_ci(text, "-tleng")
            || (terms.kind(i) == WORD
                && (text.eq_ignore_ascii_case("sy") || text.eq_ignore_ascii_case("syst")))
            || (terms.kind(i) == OPAQUE
                && (contains_word(text, "sy") || contains_word(text, "syst")))
    })
}

/// An assignment of an assignment list ("Terms"): the name token and the
/// tokens of its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub name: usize,
    pub value: Range<usize>,
}

impl Assignment {
    /// The tokens of the assignment: name, `=` and value.
    pub fn tokens(&self) -> Range<usize> {
        self.name..self.value.end
    }
}

/// The assignments of the token range `range` read as an assignment list
/// ("Terms"); `None` when it is none.
pub fn assignment_list(terms: &Terms, range: Range<usize>) -> Option<Vec<Assignment>> {
    let names: Vec<usize> = terms
        .at_depth_0(range.clone())
        .into_iter()
        .filter(|&i| {
            terms.kind(i) == WORD
                && !terms.glued(i)
                && i + 1 < range.end
                && terms.free_is(i + 1, "=")
        })
        .collect();
    if names.first() != Some(&range.start) {
        return None;
    }
    let mut out = Vec::new();
    for (k, &name) in names.iter().enumerate() {
        let end = names.get(k + 1).copied().unwrap_or(range.end);
        if end <= name + 2 {
            return None;
        }
        out.push(Assignment {
            name,
            value: name + 2..end,
        });
    }
    Some(out)
}

/// Whether the tokens `r` are one constant ("Terms").
pub fn is_constant(terms: &Terms, r: &Range<usize>) -> bool {
    if r.len() != 1 {
        return false;
    }
    let i = r.start;
    match terms.kind(i) {
        CHAR_LITERAL | STRING_LITERAL => {
            !(i + 1 < terms.len() && terms.kind(i + 1) == LPAREN && terms.glued(i + 1))
        }
        TEMPLATE_FULL => true,
        WORD => {
            let t = terms.text(i);
            t.strip_prefix('-')
                .unwrap_or(t)
                .starts_with(|c: char| c.is_ascii_digit())
        }
        _ => false,
    }
}

/// Whether the tokens `r` are one data object ("Terms").
pub fn is_data_object(terms: &Terms, r: &Range<usize>) -> bool {
    !r.is_empty() && terms.data_object(r.start) == Some(r.end)
}

/// Whether the data object `r` is fallible ("Terms").
pub fn is_fallible(terms: &Terms, r: &Range<usize>) -> bool {
    terms.text(r.start).starts_with('<')
        || r.clone().any(|i| {
            (terms.kind(i) == SELECTOR && terms.text(i) == "->")
                || (terms.kind(i) == WORD && terms.text(i).contains('+'))
        })
        || (terms.is_name(r.start) && terms.kind(r.end - 1) == RPAREN)
}

/// Whether two operands commute ("Terms"): the operands are token ranges.
pub fn commute(terms: &Terms, a: &Range<usize>, b: &Range<usize>) -> bool {
    if is_constant(terms, a) || is_constant(terms, b) {
        return true;
    }
    if !(is_data_object(terms, a) && is_data_object(terms, b)) {
        return false;
    }
    if !is_fallible(terms, a) || !is_fallible(terms, b) {
        return true;
    }
    let plain = |r: &Range<usize>| {
        terms.text(r.start).starts_with('<')
            && !r.clone().any(|i| {
                matches!(terms.kind(i), SELECTOR | LPAREN)
                    || (terms.kind(i) == WORD && terms.text(i).contains('+'))
            })
    };
    plain(a)
        && plain(b)
        && variable_name(terms.text(a.start))
            .eq_ignore_ascii_case(variable_name(terms.text(b.start)))
}

/// The first words of the expression statements besides a name in name
/// position ("Terms").
const EXPRESSION_WORDS: &[&str] = &[
    "APPEND", "ASSERT", "CALL", "CASE", "CHECK", "COLLECT", "CREATE", "DELETE", "ELSEIF", "FIND",
    "IF", "INSERT", "LOOP", "MESSAGE", "MODIFY", "RAISE", "READ", "REPLACE", "RETURN", "SPLIT",
    "WHEN", "WHILE", "WRITE",
];

/// Whether the statement is an expression statement ("Terms") that holds no
/// colon, no comma and no verbatim token.
pub fn expression_statement(terms: &Terms, stmt: &Range<usize>) -> bool {
    terms.kind(stmt.start) == WORD
        && !stmt
            .clone()
            .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
        && terms
            .keyword(stmt)
            .is_none_or(|w| EXPRESSION_WORDS.contains(&w.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_verbatim_text() {
        assert!(contains_word("DATA lo_x.", "lo_x"));
        assert!(contains_word("(LO_X)", "lo_x"));
        assert!(!contains_word("DATA lo_x2.", "lo_x"));
        assert!(!contains_word("DATA xlo_x.", "lo_x"));
        assert!(!contains_word("DATA lo_x_.", "lo_x"));
        assert!(contains_word("lo_x", "lo_x"));
        assert!(contains_ci("a SY-TFILL b", "-tfill"));
        assert!(!contains_ci("a", "-tfill"));
    }

    #[test]
    fn variable_names() {
        assert_eq!(variable_name("ls_s-comp"), "ls_s");
        assert_eq!(variable_name("lo"), "lo");
        assert_eq!(variable_name("-1"), "");
        assert_eq!(variable_name("lv_x+2"), "lv_x");
        assert_eq!(variable_name("ls_s-comp+2"), "ls_s");
        assert_eq!(variable_name("<fs>+2"), "<fs>");
    }

    #[test]
    fn names_with_offsets() {
        assert!(names("lv_x", "LV_X"));
        assert!(names("lv_x+2", "lv_x"));
        assert!(names("ls_s-comp+2", "ls_s"));
        assert!(names("lv_y+lv_x", "lv_x"));
        assert!(names("ls_s-comp+lv_x", "lv_x"));
        assert!(names("lv_y+ls_o-off", "ls_o"));
        assert!(!names("lv_y+2", "lv_x"));
        assert!(!names("lv_x2", "lv_x"));
        assert!(!names("+", "lv_x"));
    }
}
