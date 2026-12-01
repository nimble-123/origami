//! ABAP-FIX-015: explicit type, length and decimals in declarations.

use super::context::elements;
use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, kind, lead_word, name,
    output_kind, text, word_in,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, PRAGMA, RPAREN, WORD};
use std::ops::Range;

/// The lead words of the declaration statements of this rule.
const DECLARATIONS: &[&str] = &["DATA", "CLASS-DATA", "STATICS", "CONSTANTS", "TYPES"];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let a = edit.anchor.0 as usize;
    let st = Statement::of(step, a).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;

    // The declaration statement and the element that holds the anchor.
    if !lead_word(step, &range).is_some_and(|w| DECLARATIONS.contains(&w.as_str())) {
        return Err(fail(
            "the statement's lead word is not `DATA`, `CLASS-DATA`, `STATICS`, `CONSTANTS` or `TYPES`",
        ));
    }
    let lead = (range.start..period)
        .find(|&k| kind(step, k) != PRAGMA)
        .ok_or_else(|| fail("the statement has no lead word"))?;
    if range
        .clone()
        .any(|k| kind(step, k) == COLON && k != lead + 1)
    {
        return Err(fail("a colon does not directly follow the lead word"));
    }
    let all = elements(step, &range);
    let at = all
        .iter()
        .position(|e| e.contains(&a))
        .ok_or_else(|| fail("the anchor lies in no element of the declaration"))?;
    let el = all[at].clone();

    // Pattern 1.
    let enums = |e: &Range<usize>| {
        i64::from(starts(step, e, &["BEGIN", "OF", "ENUM"]))
            - i64::from(starts(step, e, &["END", "OF", "ENUM"]))
    };
    let level: i64 = (0..s)
        .filter(|&k| lead_word(step, &step.statements[k]).as_deref() == Some("TYPES"))
        .flat_map(|k| elements(step, &step.statements[k]))
        .chain(all[..at].iter().cloned())
        .map(|e| enums(&e))
        .sum();
    if level != 0 {
        return Err(fail(format!(
            "Pattern 1: the element has enumeration level {level}"
        )));
    }
    if starts(step, &el, &["BEGIN", "OF"]) || starts(step, &el, &["END", "OF"]) {
        return Err(fail(
            "Pattern 1: the element starts with `BEGIN OF` or `END OF`",
        ));
    }
    // Pattern 2.
    let inside = |k: usize| k < el.end;
    let n = el
        .clone()
        .find(|&k| kind(step, k) != PRAGMA)
        .filter(|&n| name(step, n))
        .ok_or_else(|| fail("Pattern 2: the element does not start with a name"))?;
    let glued_at = |k: usize, want: u16| inside(k) && kind(step, k) == want && glued(step, k);
    let length = (glued_at(n + 1, LPAREN) && glued_at(n + 2, WORD) && glued_at(n + 3, RPAREN))
        .then_some(n + 2);
    // Followed by the period, a comma or a token that is not glued.
    let blank_after = |k: usize| matches!(kind(step, k + 1), PERIOD | COMMA) || !glued(step, k + 1);
    if length.is_none() && !blank_after(n) {
        return Err(fail(format!(
            "Pattern 2: `{}` after the name `{}` is glued",
            text(step, n + 1),
            text(step, n)
        )));
    }
    // Pattern 3.
    let top: Vec<usize> = st
        .walk(el.start, el.end)
        .into_iter()
        .filter(|&(_, d)| d == 0)
        .map(|(k, _)| k)
        .collect();
    if let Some(&k) = top
        .iter()
        .find(|&&k| free(step, k, &["LIKE", "OCCURS", "STRUCTURE"]))
    {
        return Err(fail(format!(
            "Pattern 3: the element holds `{}`",
            text(step, k)
        )));
    }
    // Pattern 4.
    if let Some(l) = length {
        let x = text(step, l);
        if x.len() >= 2 && x.starts_with('0') {
            return Err(fail(format!(
                "Pattern 4: the length `{x}` has a leading zero"
            )));
        }
    }
    // Pattern 5: the row.
    let rest = length.map_or(n + 1, |l| l + 2);
    let is = |k: usize, w: &str| inside(k) && free(step, k, &[w]);
    if length.is_some() && el.clone().any(|k| free(step, k, &["LENGTH"])) {
        return Err(fail(
            "Pattern 5: the element has a length in brackets and `LENGTH`",
        ));
    }
    if !is(rest, "TYPE") && top.iter().any(|&k| free(step, k, &["DECIMALS"])) {
        return Err(fail("Pattern 5: the element has `DECIMALS` without `TYPE`"));
    }
    let x = |k: usize| text(step, k);
    let (first, last, sequence) = if is(rest, "TYPE") {
        let ty = rest + 1;
        if !(inside(ty) && free(step, ty, &["c", "n", "x", "p"]) && blank_after(ty)) {
            return Err(fail(format!(
                "Pattern 5: `TYPE {}` is no type `c`, `n`, `x` or `p`",
                if inside(ty) { text(step, ty) } else { "" }
            )));
        }
        let p = word_in(step, ty, &["p"]);
        let next = ty + 1;
        match length {
            Some(l) if !p => (n, ty, vec![x(n), x(rest), x(ty), "LENGTH", x(l)]),
            Some(l) if is(next, "DECIMALS") => (n, ty, vec![x(n), x(rest), x(ty), "LENGTH", x(l)]),
            Some(l) => (
                n,
                ty,
                vec![x(n), x(rest), x(ty), "LENGTH", x(l), "DECIMALS", "0"],
            ),
            None if !p && is(next, "LENGTH") => {
                return Err(fail("Pattern 5: `TYPE` with a length matches no row"));
            }
            None if !p => (ty, ty, vec![x(ty), "LENGTH", "1"]),
            None if is(next, "LENGTH") => {
                let len = next + 1;
                if !inside(len) || is(len + 1, "DECIMALS") {
                    return Err(fail(
                        "Pattern 5: `TYPE p LENGTH` without a length or with `DECIMALS` matches no row",
                    ));
                }
                (len, len, vec![x(len), "DECIMALS", "0"])
            }
            None if is(next, "DECIMALS") => {
                if !inside(next + 1) {
                    return Err(fail("Pattern 5: `DECIMALS` without a value"));
                }
                (ty, ty, vec![x(ty), "LENGTH", "8"])
            }
            None => (ty, ty, vec![x(ty), "LENGTH", "8", "DECIMALS", "0"]),
        }
    } else if let Some(l) = length {
        (n, l + 1, vec![x(n), "TYPE", "c", "LENGTH", x(l)])
    } else if is(rest, "LENGTH") {
        if !inside(rest + 1) {
            return Err(fail("Pattern 5: `LENGTH` without a length"));
        }
        (n, n, vec![x(n), "TYPE", "c"])
    } else {
        (n, n, vec![x(n), "TYPE", "c", "LENGTH", "1"])
    };
    // The rows read only the start of the rest, so a pragma in front of a
    // `TYPE`, `LENGTH` or `DECIMALS` hides it (`DATA lv ##P LENGTH 5.`). A
    // row must not add a word the element already has at depth 0 outside
    // the range. The words it adds are its `TYPE`, `LENGTH` and `DECIMALS`
    // after N, a `TYPE` written anew from the range included, in any letter
    // case.
    let row = first..=last;
    let after_n = &sequence[usize::from(first == n)..];
    for w in ["TYPE", "LENGTH", "DECIMALS"] {
        let adds = after_n.iter().any(|x| x.eq_ignore_ascii_case(w));
        if adds
            && top
                .iter()
                .any(|&k| !row.contains(&k) && free(step, k, &[w]))
        {
            return Err(fail(format!(
                "Pattern 5: the row adds `{w}`, and the element has one already"
            )));
        }
    }
    // Pattern 6.
    if (first..=last).any(|k| kind(step, k) == PRAGMA) {
        return Err(fail("Pattern 6: a pragma stands in the range of the row"));
    }
    if let Some(k) = (first..=last).find(|&k| {
        (k != first && has_leading_comment(step, k)) || (k != last && has_trailing_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 6: a comment is attached to `{}` inside the range of the row",
            text(step, k)
        )));
    }

    // The report: the range written anew as the row's sequence.
    let after: Vec<Item> = sequence
        .iter()
        .enumerate()
        .map(|(i, w)| Item::New {
            text: w.to_string(),
            glued: i == 0 && glued(step, first),
        })
        .collect();
    if edit.anchor.0 as usize != first || edit.range != (first..last + 1) || edit.with != after {
        return Err(fail(format!(
            "the element must have {:?} replaced by {after:?} at anchor {first}, the edit replaces {:?} by {:?} at anchor {}",
            first..last + 1,
            edit.range,
            edit.with,
            edit.anchor.0
        )));
    }
    for k in 0..after.len() {
        if output_kind(t, edit, k)? != WORD {
            return Err(fail(format!(
                "the new token at {k} is no word in the output"
            )));
        }
    }
    Ok(())
}

/// Whether element `e`, after the pragmas it starts with, starts with the
/// words `words`.
fn starts(step: &Step, e: &Range<usize>, words: &[&str]) -> bool {
    let Some(f) = e.clone().find(|&k| kind(step, k) != PRAGMA) else {
        return false;
    };
    f + words.len() <= e.end
        && words
            .iter()
            .enumerate()
            .all(|(i, w)| word_in(step, f + i, &[w]))
}
