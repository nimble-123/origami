//! ABAP-FIX-014: `lines( )` instead of `DESCRIBE TABLE … LINES`.

use super::context::{Blocks, verbatim_has_word};
use super::terms::{
    Statement, data_object, fail, free, glued, has_leading_comment, has_trailing_comment,
    inline_declaration, kind, lead_word, name, output_kind, tail, text, word_in,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LBRACKET, LPAREN, PRAGMA, RBRACKET, RPAREN, WORD};
use origami_syntax::TokenIndex;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let d = edit.anchor.0 as usize;
    let st = Statement::of(step, d).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    // Pattern 1.
    if d != range.start
        || st.keyword().as_deref() != Some("DESCRIBE")
        || d + 1 >= period
        || !free(step, d + 1, &["TABLE"])
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `DESCRIBE` in keyword position followed by `TABLE`",
            text(step, d)
        )));
    }
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3: T, `LINES`, L, the tail.
    let table = d + 2;
    let mut lines = data_object(step, table)
        .filter(|_| table < period)
        .ok_or_else(|| fail("Pattern 3: no data object after `DESCRIBE TABLE`"))?;
    let glued_at = |k: usize, want: u16| kind(step, k) == want && glued(step, k);
    if glued_at(lines, LBRACKET) && glued_at(lines + 1, RBRACKET) {
        lines += 2;
    }
    let l = lines + 1;
    let z = tail(step, period);
    if lines >= z || !free(step, lines, &["LINES"]) {
        return Err(fail(format!(
            "Pattern 3: `{}` follows the table instead of `LINES`",
            text(step, lines)
        )));
    }
    let l_end = if inline_declaration(step, l) {
        Some(l + 4)
    } else {
        data_object(step, l).filter(|_| name(step, l))
    };
    if l_end != Some(z) {
        return Err(fail(format!(
            "Pattern 3: `{}` after `LINES` is no inline declaration and no data object with a name up to the end of the statement",
            text(step, l)
        )));
    }
    // Pattern 4.
    let head = text(step, l).to_ascii_lowercase();
    if head.starts_with("sy-") || head.starts_with("syst-") {
        return Err(fail(format!(
            "Pattern 4: the target `{}` is a system field",
            text(step, l)
        )));
    }
    // Pattern 5.
    if (d..z).any(|k| kind(step, k) == PRAGMA) {
        return Err(fail("Pattern 5: a pragma stands inside the statement"));
    }
    if let Some(k) =
        (d..z).find(|&k| has_trailing_comment(step, k) || (k != d && has_leading_comment(step, k)))
    {
        return Err(fail(format!(
            "Pattern 5: a comment is attached to `{}`",
            text(step, k)
        )));
    }
    // Pattern 6.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let blocks = Blocks::of(step)?;
    let (opener, closer) = blocks
        .procedure(s)
        .ok_or_else(|| fail("Pattern 6: the statement lies in no procedure"))?;
    if blocks.lead(opener).as_deref() == Some("METHOD") {
        class_without_lines(step, &blocks, opener)?;
    }
    // Pattern 7.
    if let Some(k) = (0..step.tokens().len()).find(|&k| {
        let x = text(step, k).to_ascii_uppercase();
        x.contains("-TFILL") || x.contains("-TLENG")
    }) {
        return Err(fail(format!(
            "Pattern 7: `{}` in the file reads `-TFILL` or `-TLENG`",
            text(step, k)
        )));
    }
    if (0..step.tokens().len()).any(|k| word_in(step, k, &["SY", "SYST"])) {
        return Err(fail("Pattern 7: the file names `sy` or `syst` as a word"));
    }
    if verbatim_has_word(step, "sy") || verbatim_has_word(step, "syst") {
        return Err(fail(
            "Pattern 7: a verbatim token of the file names `sy` or `syst`",
        ));
    }
    // Pattern 8.
    if let Some(k) = (s..=closer).find(|&k| blocks.lead(k).as_deref() == Some("INCLUDE")) {
        return Err(fail(format!(
            "Pattern 8: an `INCLUDE` stands at token {} in front of the procedure's end",
            step.statements[k].start
        )));
    }

    // The report: `L = lines( T )`.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut after: Vec<Item> = (l..z)
        .map(|k| {
            keep(
                k,
                if k == l {
                    glued(step, d)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    let at = after.len();
    after.extend([new("=", false), new("lines", false), new("(", true)]);
    after.extend((table..lines).map(|k| keep(k, k != table && glued(step, k))));
    after.push(new(")", false));
    if edit.range != (d..z) || edit.with != after {
        return Err(fail(format!(
            "`DESCRIBE TABLE T LINES L` must become `L = lines( T )`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    for (k, want) in [
        (at, WORD),
        (at + 1, WORD),
        (at + 2, LPAREN),
        (after.len() - 1, RPAREN),
    ] {
        if output_kind(t, edit, k)? != want {
            return Err(fail(format!(
                "the new token at {k} has another kind in the output"
            )));
        }
    }
    Ok(())
}

/// Condition 6 for a method: the method lies in the block of `CLASS c
/// IMPLEMENTATION`, and the file has a `CLASS c DEFINITION` (without
/// `DEFERRED` and `LOAD`) that opens a block; no such statement inherits,
/// and no token of their blocks is the word `lines`.
fn class_without_lines(step: &Step, blocks: &Blocks, method: usize) -> Result<(), Violation> {
    let statement = |k: usize| step.statements[k].clone();
    let name = blocks
        .around(method)
        .map(|(o, _)| statement(o))
        .find_map(|r| {
            let is = |i: usize, w: &str| r.start + i < r.end && word_in(step, r.start + i, &[w]);
            (r.len() == 4
                && lead_word(step, &r).as_deref() == Some("CLASS")
                && kind(step, r.start + 1) == WORD
                && is(2, "IMPLEMENTATION"))
            .then(|| text(step, r.start + 1))
        })
        .ok_or_else(|| {
            fail("Pattern 6: the method lies in no block of `CLASS c IMPLEMENTATION`")
        })?;
    let definitions: Vec<usize> = (0..step.statements.len())
        .filter(|&k| {
            let r = statement(k);
            lead_word(step, &r).as_deref() == Some("CLASS")
                && r.start + 2 < r.end
                && text(step, r.start + 1).eq_ignore_ascii_case(name)
                && free(step, r.start + 2, &["DEFINITION"])
                && !r.clone().any(|i| free(step, i, &["DEFERRED", "LOAD"]))
        })
        .collect();
    if !definitions.iter().any(|&k| blocks.closer(k).is_some()) {
        return Err(fail(format!(
            "Pattern 6: the file has no `CLASS {name} DEFINITION`"
        )));
    }
    for k in definitions {
        if statement(k).any(|i| free(step, i, &["INHERITING"])) {
            return Err(fail(format!("Pattern 6: the class `{name}` inherits")));
        }
        let end = blocks
            .closer(k)
            .map_or(statement(k).end, |c| step.statements[c].end);
        if (step.statements[k].start..end).any(|i| word_in(step, i, &["LINES"])) {
            return Err(fail(format!(
                "Pattern 6: the class `{name}` has a token `lines`"
            )));
        }
    }
    Ok(())
}
