//! ABAP-FIX-023: no empty visibility sections.

use super::context::Blocks;
use super::terms::{
    Statement, fail, free, has_leading_comment, has_trailing_comment, kind, text, word_in,
};
use crate::{Edit, Step, Transition, Violation};
use origami_abap::kinds::{PERIOD, WORD};
use std::ops::Range;

const SECTIONS: &[&str] = &["PUBLIC", "PROTECTED", "PRIVATE"];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();

    // Pattern 1.
    if !section(step, s) {
        return Err(fail(
            "Pattern 1: the statement is not `PUBLIC SECTION.`, `PROTECTED SECTION.` or `PRIVATE SECTION.`",
        ));
    }
    // Pattern 2: the innermost block around S is opened by `CLASS c
    // DEFINITION …`.
    let blocks = Blocks::of(step)?;
    let (o, closer) = blocks
        .innermost(s)
        .filter(|&(o, _)| class_definition(step, o))
        .ok_or_else(|| {
            fail("Pattern 2: the statement lies in no block of a `CLASS … DEFINITION`")
        })?;
    // Pattern 3.
    let next = s + 1;
    if next != closer && !section(step, next) {
        return Err(fail(format!(
            "Pattern 3: the next statement, at `{}`, is neither a section statement nor the `ENDCLASS`",
            text(step, step.statements[next].start)
        )));
    }
    // Pattern 4.
    if (o + 1..closer).all(|k| section_like(step, k)) {
        return Err(fail(
            "Pattern 4: the class holds no statement but its section statements",
        ));
    }
    // Pattern 5.
    let o_range = &step.statements[o];
    if global(step, o_range) && !(final_addition(step, o_range) && !inheriting(step, o_range)) {
        return Err(fail(
            "Pattern 5: the class is global (`PUBLIC`) and not `FINAL`, or it inherits",
        ));
    }
    // Pattern 6.
    if let Some(k) = range.clone().find(|&k| {
        has_trailing_comment(step, k) || (k != range.start && has_leading_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 6: a comment is attached to `{}` other than in front of the statement",
            text(step, k)
        )));
    }
    if has_leading_comment(step, step.statements[next].start) {
        return Err(fail(
            "Pattern 6: a comment leads the first token of the next statement",
        ));
    }

    // The report: S removed, anchored at its first token.
    if edit.anchor.0 as usize != range.start || edit.range != range || !edit.with.is_empty() {
        return Err(fail(format!(
            "the empty section {range:?} must be removed from its first token, the edit at {} replaces {:?} by {:?}",
            edit.anchor.0, edit.range, edit.with
        )));
    }
    if t.group(edit).is_none_or(|g| !g.is_empty()) {
        return Err(fail("the statement is not removed from the output"));
    }
    Ok(())
}

/// Pattern 1: statement `s` is exactly two free words, `PUBLIC`,
/// `PROTECTED` or `PRIVATE` in keyword position and `SECTION`, and the
/// period; so it holds no pragma.
fn section(step: &Step, s: usize) -> bool {
    let Some(r) = step.statements.get(s) else {
        return false;
    };
    let Some(st) = Statement::of(step, r.start) else {
        return false;
    };
    r.len() == 3
        && st.keyword().is_some_and(|k| SECTIONS.contains(&k.as_str()))
        && free(step, r.start, SECTIONS)
        && free(step, r.start + 1, &["SECTION"])
        && kind(step, r.start + 2) == PERIOD
}

/// For Pattern 4, a section statement in the widest sense: its first token
/// `PUBLIC`, `PROTECTED` or `PRIVATE` in keyword position, followed by a
/// free `SECTION`, whatever follows (a pragma too).
fn section_like(step: &Step, s: usize) -> bool {
    let r = &step.statements[s];
    let Some(st) = Statement::of(step, r.start) else {
        return false;
    };
    r.len() >= 3
        && st.keyword().is_some_and(|k| SECTIONS.contains(&k.as_str()))
        && free(step, r.start + 1, &["SECTION"])
}

/// Statement `o` is `CLASS c DEFINITION …`: `CLASS` its first token in
/// keyword position, a word, and the free word `DEFINITION`.
fn class_definition(step: &Step, o: usize) -> bool {
    let r = &step.statements[o];
    let Some(st) = Statement::of(step, r.start) else {
        return false;
    };
    let f = r.start;
    st.keyword().as_deref() == Some("CLASS")
        && f + 2 < st.period()
        && kind(step, f + 1) == WORD
        && free(step, f + 2, &["DEFINITION"])
}

/// The addition `PUBLIC`: a free `PUBLIC` anywhere in O whose token before
/// it is not the free word `CREATE`.
fn global(step: &Step, o: &Range<usize>) -> bool {
    o.clone()
        .any(|k| free(step, k, &["PUBLIC"]) && !(k > o.start && free(step, k - 1, &["CREATE"])))
}

/// A free `INHERITING` anywhere in O.
fn inheriting(step: &Step, o: &Range<usize>) -> bool {
    o.clone().any(|k| free(step, k, &["INHERITING"]))
}

/// The addition `FINAL`: a free `FINAL` after `DEFINITION`, not the name
/// after `FROM` and not in the list after `FRIENDS`.
fn final_addition(step: &Step, o: &Range<usize>) -> bool {
    let from = o.start + 3;
    let friends = (from..o.end)
        .find(|&k| free(step, k, &["FRIENDS"]))
        .unwrap_or(o.end);
    (from..friends).any(|k| free(step, k, &["FINAL"]) && !word_in(step, k - 1, &["FROM"]))
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Step};
    use origami_syntax::TokenIndex;

    /// Statement `nth` removed. The generic checks reject these inputs
    /// first (F.4), so the pipeline never asks the check; asked directly, it
    /// must reject them too.
    fn removed(src: &str, nth: usize) -> String {
        let edits = move |step: &Step| {
            let r = step.statements[nth].clone();
            vec![Edit {
                rule: "ABAP-FIX-023",
                anchor: TokenIndex(r.start as u32),
                range: r,
                with: Vec::new(),
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_and_pragmas_the_generic_checks_reject_first() {
        let class = |section: &str| {
            format!(
                "CLASS c DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS m.\n{section}ENDCLASS.\n"
            )
        };
        let cases = [
            ("  PRIVATE SECTION. \" nothing\n", "Pattern 6"),
            ("  PRIVATE \" nothing\n  SECTION.\n", "Pattern 6"),
            ("  PRIVATE SECTION ##NEEDED.\n", "Pattern 1"),
        ];
        for (section, why) in cases {
            let src = class(section);
            let message = removed(&src, 3);
            assert!(message.starts_with(why), "{src}: {message}");
        }
    }
}
