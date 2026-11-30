//! ABAP-FIX-003: chain of one without the colon.

use super::terms::{
    Statement, fail, glued, has_trailing_comment, kind, names_exactly, neighbours, text, word_in,
};
use crate::{Change, Edit, Step, Transition, Violation};
use origami_abap::kinds::{
    CHAR_LITERAL, COLON, COMMA, PRAGMA, STRING_LITERAL, TEMPLATE_FULL, TEMPLATE_HEAD, WORD,
};
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit.anchor.0 as usize;
    let range = Statement::of(step, c)
        .ok_or_else(|| fail("the anchor is in no statement"))?
        .range();
    let period = range.end - 1;

    // Pattern 1.
    if kind(step, c) != COLON {
        return Err(fail(format!("Pattern 1: `{}` is no colon", text(step, c))));
    }
    let count = |k: u16| range.clone().filter(|&i| kind(step, i) == k).count();
    if count(COLON) != 1 {
        return Err(fail("Pattern 1: the statement has more than one colon"));
    }
    if count(COMMA) != 0 {
        return Err(fail("Pattern 1: the statement has a comma"));
    }
    // Pattern 2.
    if c == range.start || c + 1 >= period {
        return Err(fail(
            "Pattern 2: the colon is the statement's first token or stands right before the period",
        ));
    }
    // Pattern 3.
    if kind(step, c - 1) == PRAGMA || kind(step, c + 1) == PRAGMA {
        return Err(fail("Pattern 3: a pragma stands next to the colon"));
    }
    // Pattern 4.
    let a = c + 1;
    if glued(step, a)
        && !matches!(
            kind(step, a),
            WORD | CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD
        )
    {
        return Err(fail(format!(
            "Pattern 4: `{}` is glued to the colon",
            text(step, a)
        )));
    }
    // Pattern 5.
    if has_trailing_comment(step, c) && has_trailing_comment(step, c - 1) {
        return Err(fail(
            "Pattern 5: the colon and the token before it both have an end-of-line comment",
        ));
    }
    // Pattern 6.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let level: i64 = step.statements[..s].iter().map(|r| balance(step, r)).sum();
    if level != 0 {
        return Err(fail(format!(
            "Pattern 6: the statement has structure level {level}"
        )));
    }
    let lead = |k: Option<usize>| {
        k.and_then(|k| step.statements.get(k))
            .and_then(|r| lead_word(step, r))
    };
    if c == range.start + 1 && word_in(step, range.start, &["TYPES"]) {
        if of_after(step, a, "BEGIN") && lead(Some(s + 1)).as_deref() == Some("INCLUDE") {
            return Err(fail(
                "Pattern 6: `TYPES: BEGIN OF` in front of an `INCLUDE`",
            ));
        }
        if of_after(step, a, "END") && lead(s.checked_sub(1)).as_deref() == Some("INCLUDE") {
            return Err(fail("Pattern 6: `TYPES: END OF` after an `INCLUDE`"));
        }
    }

    // The report: remove the colon, name it and the token after it.
    if edit.change != Change::Remove {
        return Err(fail(format!(
            "the colon must be removed, the edit reports {:?}",
            edit.change
        )));
    }
    if !names_exactly(edit, &[c, a]) {
        return Err(fail(
            "the edit must name the colon and the token after it, and no other token",
        ));
    }

    // The output: no colon, the token after it unchanged but unglued.
    if t.after_index(edit.anchor).is_some() {
        return Err(fail("the colon is still in the output"));
    }
    let word = text(step, a);
    let b = t
        .after_index(TokenIndex(a as u32))
        .ok_or_else(|| fail(format!("`{word}` is missing from the output")))?;
    let out = t.after.token(b);
    if out.kind != kind(step, a) || t.after.token_text(b) != word {
        return Err(fail(format!("`{word}` became `{}`", t.after.token_text(b))));
    }
    if out.glued {
        return Err(fail(format!("`{word}` is still glued in the output")));
    }
    Ok(())
}

/// The lead words of the declarations.
const DECLARATIONS: &[&str] = &[
    "TYPES",
    "DATA",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "RANGES",
];

/// The first token of statement `r` that is not a pragma, upper case, when
/// it is a word in keyword position.
fn lead_word(step: &Step, r: &Range<usize>) -> Option<String> {
    let p = r.clone().find(|&i| kind(step, i) != PRAGMA)?;
    (kind(step, p) == WORD && keyword_position(&step.text, step.tokens(), p, r.end - 1))
        .then(|| text(step, p).to_ascii_uppercase())
}

/// A `WORD` `word` whose next token, pragmas skipped, is the `WORD` `OF`:
/// a `BEGIN OF` or an `END OF`, brackets not considered.
fn of_after(step: &Step, i: usize, word: &str) -> bool {
    word_in(step, i, &[word])
        && neighbours(step, i)
            .1
            .is_some_and(|n| word_in(step, n, &["OF"]))
}

/// The number of `BEGIN OF` minus the number of `END OF` outside brackets
/// in a declaration; 0 for every other statement.
fn balance(step: &Step, r: &Range<usize>) -> i64 {
    if !lead_word(step, r).is_some_and(|w| DECLARATIONS.contains(&w.as_str())) {
        return 0;
    }
    let Some(st) = Statement::of(step, r.start) else {
        return 0;
    };
    r.clone()
        .filter(|&i| !st.in_bracket(i))
        .map(|i| i64::from(of_after(step, i, "BEGIN")) - i64::from(of_after(step, i, "END")))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Change, Edit};
    use origami_abap::kinds::COLON;
    use origami_syntax::TokenIndex;

    /// Removes the first colon. The generic checks reject these inputs
    /// first (F.4, F.6), so the pipeline never asks the check; asked
    /// directly, it must reject them too.
    fn colon(src: &str) -> String {
        let edits = |step: &crate::Step| {
            let c = (0..step.tokens().len())
                .find(|&i| step.tokens()[i].kind == COLON)
                .unwrap() as u32;
            vec![Edit {
                rule: "ABAP-FIX-003",
                anchor: TokenIndex(c),
                change: Change::Remove,
                names: vec![TokenIndex(c), TokenIndex(c + 1)],
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_an_empty_chain() {
        assert!(colon("CLEAR a:.\n").starts_with("Pattern 2"));
    }

    #[test]
    fn rejects_a_pragma_after_the_colon() {
        assert!(colon("DATA: ##NEEDED lv_a TYPE i.\n").starts_with("Pattern 3"));
    }

    #[test]
    fn rejects_two_end_of_line_comments() {
        let src = "DATA \" c1\n  : \" c2\n  lv TYPE i.\n";
        assert!(colon(src).starts_with("Pattern 5"));
    }
}
