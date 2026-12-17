//! ABAP-FIX-045: `ASSIGN itab[ … ]` instead of `READ TABLE … ASSIGNING`.

use super::context::{Blocks, verbatim_has_word};
use super::terms::{
    Statement, data_object, fail, free, glued, has_leading_comment, has_trailing_comment, kind,
    name, output_kind, reserved, text, word_in,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{
    CHAR_LITERAL, COLON, COMMA, LBRACKET, LPAREN, OPAQUE, PERIOD, PRAGMA, RBRACKET, RPAREN,
    SELECTOR, STRING_LITERAL, WORD,
};
use origami_syntax::TokenIndex;
use std::ops::Range;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let r = edit.anchor.0 as usize;
    let st = Statement::of(step, r).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    // Pattern 1.
    if r != range.start || st.keyword().as_deref() != Some("READ") || !free(step, r + 1, &["TABLE"])
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `READ` in keyword position followed by `TABLE`",
            text(step, r)
        )));
    }
    // Pattern 2.
    if kind(step, period) != PERIOD {
        return Err(fail("Pattern 2: the statement does not end with a period"));
    }
    if let Some(k) = range
        .clone()
        .find(|&k| matches!(kind(step, k), COLON | COMMA | OPAQUE | PRAGMA))
    {
        return Err(fail(format!(
            "Pattern 2: the statement has the token `{}`",
            text(step, k)
        )));
    }
    if let Some(k) = (r..=period).find(|&k| {
        (k < period && has_trailing_comment(step, k)) || (k != r && has_leading_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 2: a comment is attached to `{}`",
            text(step, k)
        )));
    }
    // Pattern 3: T.
    let table = r + 2;
    let table_end = operand(step, table, period)
        .filter(|_| name(step, table))
        .ok_or_else(|| fail("Pattern 3: no data object without brackets after `READ TABLE`"))?;
    // Pattern 4: the key or index K and the field symbol F, in either order.
    let mut line: Option<Vec<Range<usize>>> = None;
    let mut target: Option<Range<usize>> = None;
    let mut k = table_end;
    while k < period {
        if line.is_none() && free(step, k, &["WITH"]) && free(step, k + 1, &["KEY"]) {
            let mut pairs = Vec::new();
            let mut j = k + 2;
            while j + 2 < period
                && kind(step, j) == WORD
                && name(step, j)
                && !free(step, j, &["ASSIGNING"])
                && text(step, j + 1) == "="
                && kind(step, j + 1) == WORD
            {
                if operand(step, j, period) != Some(j + 1) {
                    return Err(fail(format!(
                        "Pattern 4: the component `{}` is not one word",
                        text(step, j)
                    )));
                }
                let end = operand(step, j + 2, period).ok_or_else(|| {
                    fail(format!(
                        "Pattern 4: the value of `{}` is no data object without brackets",
                        text(step, j)
                    ))
                })?;
                pairs.push(j..end);
                j = end;
            }
            if pairs.is_empty() {
                return Err(fail("Pattern 4: `WITH KEY` is not followed by `c = v`"));
            }
            line = Some(pairs);
            k = j;
        } else if line.is_none() && free(step, k, &["INDEX"]) {
            let end = operand(step, k + 1, period)
                .ok_or_else(|| fail("Pattern 4: `INDEX` is not followed by a plain operand"))?;
            line = Some(std::iter::once(k + 1..end).collect());
            k = end;
        } else if target.is_none() && free(step, k, &["ASSIGNING"]) {
            let end = field_symbol(step, k + 1, period).ok_or_else(|| {
                fail("Pattern 4: `ASSIGNING` is not followed by `<fs>` or `FIELD-SYMBOL(<fs>)`")
            })?;
            target = Some(k + 1..end);
            k = end;
        } else {
            return Err(fail(format!(
                "Pattern 4: `{}` is not part of `WITH KEY`, `INDEX` or `ASSIGNING`",
                text(step, k)
            )));
        }
    }
    let line = line.ok_or_else(|| fail("Pattern 4: no `WITH KEY` and no `INDEX`"))?;
    let target = target.ok_or_else(|| fail("Pattern 4: no `ASSIGNING`"))?;

    // Pattern 5.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let blocks = Blocks::of(step)?;
    let (opener, closer) = blocks
        .procedure(s)
        .filter(|&(o, _)| blocks.lead(o).as_deref() == Some("METHOD"))
        .ok_or_else(|| fail("Pattern 5: the statement lies in no method"))?;
    // Pattern 6.
    if let Some(k) = (0..step.tokens().len()).find(|&k| {
        let x = text(step, k).to_ascii_uppercase();
        x.contains("-TFILL") || x.contains("-TLENG")
    }) {
        return Err(fail(format!(
            "Pattern 6: `{}` in the file reads `-TFILL` or `-TLENG`",
            text(step, k)
        )));
    }
    if (0..step.tokens().len()).any(|k| word_in(step, k, &["SY", "SYST"])) {
        return Err(fail("Pattern 6: the file names `sy` or `syst` as a word"));
    }
    if verbatim_has_word(step, "sy") || verbatim_has_word(step, "syst") {
        return Err(fail(
            "Pattern 6: a verbatim token of the file names `sy` or `syst`",
        ));
    }
    // Pattern 7.
    if let Some(k) = (s..=closer).find(|&k| blocks.lead(k).as_deref() == Some("INCLUDE")) {
        return Err(fail(format!(
            "Pattern 7: an `INCLUDE` stands at token {} in front of the method's end",
            step.statements[k].start
        )));
    }
    // Pattern 8.
    let from = step.statements[opener].start;
    let to = step.statements[closer].end;
    if let Some(k) = (from..to).find(|&k| subrc(step, k) && !zero_test(step, k)) {
        return Err(fail(format!(
            "Pattern 8: `{}` at token {k} is not compared with 0",
            text(step, k)
        )));
    }

    // The report: `ASSIGN T[ K ] TO F`.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let run = |r: &Range<usize>| -> Vec<Item> {
        r.clone()
            .map(|k| keep(k, k != r.start && glued(step, k)))
            .collect()
    };
    let mut after = vec![new("ASSIGN", glued(step, r))];
    after.extend(run(&(table..table_end)));
    let open = after.len();
    after.push(new("[", true));
    for p in &line {
        after.extend(run(p));
    }
    let close = after.len();
    after.push(new("]", false));
    after.push(new("TO", false));
    after.extend(run(&target));
    if edit.range != (r..period) || edit.with != after {
        return Err(fail(format!(
            "`READ TABLE T … ASSIGNING F` must become `ASSIGN T[ K ] TO F`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    for (k, want, expect) in [(open, "[", LBRACKET), (close, "]", RBRACKET)] {
        if output_kind(t, edit, k)? != expect {
            return Err(fail(format!(
                "the new `{want}` at {k} lexes as another kind"
            )));
        }
    }
    for (k, x) in edit.with.iter().enumerate() {
        if let Item::New { text, .. } = x
            && k != open
            && k != close
            && output_kind(t, edit, k)? != WORD
        {
            return Err(fail(format!(
                "the new token `{text}` lexes as another kind"
            )));
        }
    }
    Ok(())
}

/// The end of a plain operand at `k` (Pattern 3 and 4): a data object whose
/// tokens are words, selectors and literals only, ending before `limit`.
fn operand(step: &Step, k: usize, limit: usize) -> Option<usize> {
    if k >= limit || !matches!(kind(step, k), WORD | CHAR_LITERAL | STRING_LITERAL) {
        return None;
    }
    if kind(step, k) == WORD && reserved(step, k) {
        return None;
    }
    let end = data_object(step, k)?;
    (end <= limit
        && (k..end).all(|i| {
            matches!(
                kind(step, i),
                WORD | SELECTOR | CHAR_LITERAL | STRING_LITERAL
            )
        }))
    .then_some(end)
}

/// `<fs>` or `FIELD-SYMBOL(<fs>)` at `k`, ending before `limit`.
fn field_symbol(step: &Step, k: usize, limit: usize) -> Option<usize> {
    let angle = |i: usize| {
        kind(step, i) == WORD && {
            let x = text(step, i);
            x.len() > 2 && x.starts_with('<') && x.ends_with('>')
        }
    };
    let free_after = |i: usize| i == limit || !glued(step, i);
    if k < limit && angle(k) && free_after(k + 1) {
        return Some(k + 1);
    }
    (k + 3 < limit
        && word_in(step, k, &["FIELD-SYMBOL"])
        && kind(step, k + 1) == LPAREN
        && angle(k + 2)
        && kind(step, k + 3) == RPAREN
        && (k + 1..=k + 3).all(|i| glued(step, i))
        && free_after(k + 4))
    .then_some(k + 4)
}

fn subrc(step: &Step, k: usize) -> bool {
    word_in(step, k, &["SY-SUBRC", "SYST-SUBRC"])
}

/// `S = 0`, `S <> 0`, `S EQ 0`, `S NE 0`, the same with `0` in front, or
/// `S IS INITIAL`, `S IS NOT INITIAL`, for `S` at `k`.
fn zero_test(step: &Step, k: usize) -> bool {
    let n = step.tokens().len();
    let op = |i: usize| i < n && word_in(step, i, &["=", "<>", "EQ", "NE"]);
    let zero = |i: usize| i < n && kind(step, i) == WORD && text(step, i) == "0";
    let is = |i: usize, w: &str| i < n && word_in(step, i, &[w]);
    (op(k + 1) && zero(k + 2))
        || (k >= 2 && op(k - 1) && zero(k - 2))
        || (is(k + 1, "IS") && is(k + 2, "INITIAL"))
        || (is(k + 1, "IS") && is(k + 2, "NOT") && is(k + 3, "INITIAL"))
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly_at;
    use crate::{Edit, Item, Release, Step};
    use origami_syntax::TokenIndex;

    /// The edit of `READ TABLE lt_x ASSIGNING <ls> INDEX 1.`, the first
    /// `READ` of `src`, checked directly at 7.58: the message of the
    /// violation, or `None` when the check accepts it.
    fn checked(src: &str) -> Option<String> {
        let edits = |step: &Step| {
            let word = |i: usize| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase();
            let r = (0..).find(|&i| word(i) == "READ").unwrap();
            let keep = |i: usize, glued: bool| Item::Kept {
                token: TokenIndex(i as u32),
                glued,
            };
            let new = |t: &str, glued: bool| Item::New {
                text: t.into(),
                glued,
            };
            vec![Edit {
                rule: "ABAP-FIX-045",
                anchor: TokenIndex(r as u32),
                range: r..r + 7,
                with: vec![
                    new("ASSIGN", false),
                    keep(r + 2, false),
                    new("[", true),
                    keep(r + 6, false),
                    new("]", false),
                    new("TO", false),
                    keep(r + 4, false),
                ],
            }]
        };
        check_directly_at(src, Some(Release::new(7, 58)), edits, super::check)
            .err()
            .map(|v| v.message)
    }

    fn method(open: &str, close: &str, rest: &str) -> String {
        format!("{open} m.\n  READ TABLE lt_x ASSIGNING <ls> INDEX 1.\n{rest}{close}.\n")
    }

    #[test]
    fn accepts_the_rule_s_shape() {
        assert_eq!(checked(&method("METHOD", "ENDMETHOD", "")), None);
        assert_eq!(
            checked(&method(
                "METHOD",
                "ENDMETHOD",
                "  IF sy-subrc <> 0.\n  ENDIF.\n"
            )),
            None
        );
    }

    #[test]
    fn rejects_what_the_conditions_leave() {
        let pattern = |src: &str| checked(src).map(|m| m[..9].to_string());
        assert_eq!(
            pattern(&method("FORM", "ENDFORM", "")).as_deref(),
            Some("Pattern 5")
        );
        assert_eq!(
            pattern(&method("METHOD", "ENDMETHOD", "  x = sy-tfill.\n")).as_deref(),
            Some("Pattern 6")
        );
        assert_eq!(
            pattern(&method("METHOD", "ENDMETHOD", "  INCLUDE zinc.\n")).as_deref(),
            Some("Pattern 7")
        );
        assert_eq!(
            pattern(&method("METHOD", "ENDMETHOD", "  CHECK sy-subrc = 4.\n")).as_deref(),
            Some("Pattern 8")
        );
        assert_eq!(
            pattern(&method("METHOD", "ENDMETHOD", "  x = sy-subrc.\n")).as_deref(),
            Some("Pattern 8")
        );
        // the statement itself
        let stmt = |s: &str| pattern(&format!("METHOD m.\n  {s}\nENDMETHOD.\n"));
        assert_eq!(
            stmt("READ TABLE lt_x ASSIGNING <ls> INDEX 1 BINARY SEARCH.").as_deref(),
            Some("Pattern 4")
        );
        assert_eq!(
            stmt("READ TABLE lt_x ASSIGNING <ls> INDEX 1 ##WARN_OK.").as_deref(),
            Some("Pattern 2")
        );
        assert_eq!(
            stmt("READ TABLE lt_x INTO <ls> INDEX 1 ASSIGNING.").as_deref(),
            Some("Pattern 4")
        );
        // the edit must be the rule's
        assert!(
            checked(
                "METHOD m.\n  READ TABLE lt_x ASSIGNING <ls> INDEX 1 ASSIGNING <lt>.\nENDMETHOD.\n"
            )
            .is_some()
        );
    }
}
