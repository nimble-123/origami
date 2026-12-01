//! ABAP-FIX-006: calculation assignment instead of `a = a + b`.

use super::context::min_release;
use super::terms::{
    Statement, data_object, fail, free, glued, has_trailing_comment, kind, name, output_kind,
    reserved, tail, text, word_in,
};
use crate::{Edit, Item, Release, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, WORD};

/// The operators after `+` and `-`, and after `*` and `/`, that condition 8
/// allows.
const AFTER_ADDITIVE: &[&str] = &["*", "/", "DIV", "MOD", "**"];
const AFTER_MULTIPLICATIVE: &[&str] = &["**"];

/// The operators that make a bracketed R an arithmetic expression.
const ARITHMETIC: &[&str] = &["+", "-", "*", "/", "DIV", "MOD", "**"];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let e = edit.anchor.0 as usize;
    let st = Statement::of(step, e).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    min_release(t, Release::new(7, 54))?;
    // Pattern 1.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 1: the statement has a colon or a comma"));
    }
    // Pattern 2: A is range.start .. e.
    let a = range.start;
    let a_end = data_object(step, a)
        .filter(|_| name(step, a))
        .ok_or_else(|| {
            fail(format!(
                "Pattern 2: `{}` does not start a data object whose head is a name",
                text(step, a)
            ))
        })?;
    // Pattern 3.
    if e != a_end || !word_in(step, e, &["="]) || glued(step, e) {
        return Err(fail(format!(
            "Pattern 3: `{}` is not the unglued `=` directly after the target",
            text(step, e)
        )));
    }
    // Pattern 4: C is e + 1 .. o.
    let len = a_end - a;
    let o = e + 1 + len;
    if o >= period {
        return Err(fail("Pattern 4: no copy of the target after `=`"));
    }
    for k in 0..len {
        let (x, c) = (a + k, e + 1 + k);
        let glue = if k == 0 { false } else { glued(step, x) };
        if kind(step, c) != kind(step, x)
            || glued(step, c) != glue
            || !text(step, c).eq_ignore_ascii_case(text(step, x))
        {
            return Err(fail(format!(
                "Pattern 4: `{}` after `=` is not the copy of `{}`",
                text(step, c),
                text(step, x)
            )));
        }
    }
    // Pattern 5.
    if !word_in(step, o, &["+", "-", "*", "/"]) || glued(step, o) {
        return Err(fail(format!(
            "Pattern 5: `{}` after the copy is not an unglued `+`, `-`, `*` or `/`",
            text(step, o)
        )));
    }
    let op = text(step, o);
    // Pattern 6: R is o + 1 .. z.
    let (r, z) = (o + 1, tail(step, period));
    if r >= z || glued(step, r) {
        return Err(fail(
            "Pattern 6: the rest is empty or glued to the operator",
        ));
    }
    // Pattern 7.
    if let Some(k) = (r..z).find(|&k| word_in(step, k, &["#"])) {
        return Err(fail(format!("Pattern 7: the rest holds `#` at {k}")));
    }
    // Pattern 8.
    let allowed = if matches!(op, "+" | "-") {
        AFTER_ADDITIVE
    } else {
        AFTER_MULTIPLICATIVE
    };
    let top: Vec<usize> = st
        .walk(r, z)
        .into_iter()
        .filter(|&(_, d)| d == 0)
        .map(|(k, _)| k)
        .collect();
    if let Some(&k) = top
        .iter()
        .find(|&&k| reserved(step, k) && !free(step, k, allowed))
    {
        return Err(fail(format!(
            "Pattern 8: the rest holds the reserved word `{}` at depth 0 after `{op}`",
            text(step, k)
        )));
    }
    // Pattern 9.
    let arithmetic = top.iter().any(|&k| free(step, k, allowed));
    let one_operand = data_object(step, r) == Some(z);
    let bracket = kind(step, r) == LPAREN
        && !st.nested(r)
        && st.closer(r) == Some(z - 1)
        && z - 1 > r + 1
        && st
            .walk(r + 1, z - 1)
            .into_iter()
            .any(|(k, d)| d == 0 && free(step, k, ARITHMETIC));
    if !(arithmetic || one_operand || bracket) {
        return Err(fail(
            "Pattern 9: the rest is no arithmetic expression, no data object and no arithmetic expression in brackets",
        ));
    }
    // Pattern 10.
    let comments = [a_end - 1, e, o - 1]
        .iter()
        .filter(|&&k| has_trailing_comment(step, k))
        .count();
    if comments > 1 {
        return Err(fail(format!(
            "Pattern 10: {comments} of the target, `=` and the copy have an end-of-line comment"
        )));
    }

    // The report: `=`, the copy and the operator become `op=`.
    let after = [Item::New {
        text: format!("{op}="),
        glued: false,
    }];
    if edit.range != (e..o + 1) || edit.with != after {
        return Err(fail(format!(
            "`= A {op}` must become `{op}=`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    if output_kind(t, edit, 0)? != WORD {
        return Err(fail(format!("`{op}=` is no word in the output")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly_at;
    use crate::{Edit, Item, Release, Step};
    use origami_syntax::TokenIndex;

    /// The first `=` up to the `+` after it replaced by `+=`, checked
    /// directly at `release`.
    fn calc(src: &str, release: Option<Release>) -> String {
        let edits = |step: &Step| {
            let at = |w: &str| {
                (0..)
                    .find(|&i| step.token_text(TokenIndex(i as u32)) == w)
                    .unwrap()
            };
            let (e, o) = (at("="), at("+"));
            vec![Edit {
                rule: "ABAP-FIX-006",
                anchor: TokenIndex(e as u32),
                range: e..o + 1,
                with: vec![Item::New {
                    text: "+=".into(),
                    glued: false,
                }],
            }]
        };
        check_directly_at(src, release, edits, super::check)
            .unwrap_err()
            .message
    }

    /// The generic checks reject these inputs first (F.4: two end-of-line
    /// comments on the target, a pragma removed), so the pipeline never
    /// asks the check; asked directly, it must reject them too.
    #[test]
    fn rejects_what_the_generic_checks_reject_first() {
        let r754 = Some(Release::new(7, 54));
        let src = "a \" c1\n  = a \" c2\n  + 1.\n";
        assert!(calc(src, r754).starts_with("Pattern 10"));
        assert!(calc(src, None).starts_with("minimum release"));
        assert!(calc("a = ##P a + 1.\n", r754).starts_with("Pattern 4"));
        assert!(calc("a = a ##P + 1.\n", r754).starts_with("Pattern 5"));
    }
}
