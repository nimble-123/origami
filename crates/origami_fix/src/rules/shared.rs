//! Helpers of the rules of ABAP-FIX-006 and ABAP-FIX-010 to ABAP-FIX-015
//! that read the same terms of docs/REWRITES.md: the tail of a statement, a
//! parameter list behind `EXPORTING`, the chain elements of a declaration,
//! an inline declaration and a word inside a verbatim token.

use super::terms::Terms;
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

/// The variable name of a word ("Terms"): its text up to the first `-`.
pub fn variable_name(text: &str) -> &str {
    text.split('-').next().unwrap_or(text)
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
    }
}
