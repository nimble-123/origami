//! ABAP-FIX-018: `assert_true` and `assert_false` instead of `assert_equals`.
//! Proof basis: released SAP class (`CL_ABAP_UNIT_ASSERT`).
//!
//! The check does not use the edit's range (docs/REWRITES.md, "Check
//! (F.3)"): it reads the call from the input statement, tests the
//! conditions there, and compares the output statement with the call the
//! specification derives from the input. Where the specification leaves a
//! reading open, the check takes the stricter one:
//!
//! * Condition 7: the run of removed tokens that holds M is not tested for
//!   a glued token after it; N takes M's place, glued, and `(` stays glued
//!   to it.
//! * Condition 6: an offset (a `+` in a word of `act`) excludes `act` as an
//!   offset and length does ("Excluded").
//! * The form of the output is fixed by the input: `act` without its name
//!   exactly when the input passes only `exp` and `act` and no `EXPORTING`.
//! * The new method name is all lower case or all upper case, as "After"
//!   writes it; every token of the bracket keeps its text, kind and `glued`
//!   flag.
//! * Condition 3: a name with and without a leading `!` is the same name.
//! * Condition 8: a statement starts with `CLASS` and `cl_abap_unit_assert`
//!   also behind pragmas and with a colon between the two.
//! * The anchor is M, and the statement has one output statement.
//!
//! Condition 9 (no declaration of `abap_true` or `abap_false` in the file,
//! no `DEFINE`) was added to the specification after the first version of
//! this check.

use super::terms::{
    Assignment, Statement, call_bracket, fail, free, glued, has_leading_comment,
    has_trailing_comment, inline_declaration, kind, lead_word, name, tail, text, whole_data_object,
    word_in,
};
use crate::{Edit, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA, SELECTOR, WORD};

/// The additions that may not stand in the call bracket (condition 3).
const ADDITIONS: &[&str] = &[
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
];

/// The parameter names condition 4 admits.
const NAMES: &[&str] = &["exp", "act", "msg", "level", "quit"];

/// A standalone call `cl_abap_unit_assert=>assert_equals( … )` as conditions
/// 1 to 4 of ABAP-FIX-018 read it.
pub(super) struct Call<'a> {
    pub st: Statement<'a>,
    /// The method name M.
    pub m: usize,
    /// The `(` and `)` of the call bracket B.
    pub open: usize,
    pub close: usize,
    /// The `EXPORTING` that stands first in B.
    pub exporting: Option<usize>,
    pub params: Vec<Assignment>,
    /// The indices into `params` of `exp` and `act`.
    pub exp: usize,
    pub act: usize,
}

/// A parameter name in lower case, a leading `!` left out.
pub(super) fn param_name(step: &Step, k: usize) -> String {
    let t = text(step, k);
    t.strip_prefix('!').unwrap_or(t).to_ascii_lowercase()
}

/// Conditions 1 to 4 of ABAP-FIX-018 (ABAP-FIX-019 shares them) on the
/// statement of `anchor`, and that the anchor is M.
pub(super) fn assert_equals_call(step: &Step, anchor: usize) -> Result<Call<'_>, Violation> {
    let st = Statement::of(step, anchor).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let f = range.start;
    let z = tail(step, st.period());

    // Condition 1: `cl_abap_unit_assert=>assert_equals(` … `)`, then the
    // tail.
    let m = f + 2;
    let open = f + 3;
    if !(open < z
        && word_in(step, f, &["cl_abap_unit_assert"])
        && kind(step, f + 1) == SELECTOR
        && text(step, f + 1) == "=>"
        && glued(step, f + 1)
        && word_in(step, m, &["assert_equals"])
        && glued(step, m))
    {
        return Err(fail(
            "condition 1: the statement does not start with `cl_abap_unit_assert=>assert_equals`",
        ));
    }
    if !call_bracket(&st, open) {
        return Err(fail("condition 1: no call bracket follows `assert_equals`"));
    }
    let close = st
        .closer(open)
        .ok_or_else(|| fail("condition 1: open bracket"))?;
    if close + 1 != z {
        return Err(fail(
            "condition 1: more than the tail and the period follow the call",
        ));
    }
    // Condition 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("condition 2: the statement has a colon or a comma"));
    }
    // Condition 3.
    let exporting = free(step, open + 1, &["EXPORTING"]).then_some(open + 1);
    let from = exporting.map_or(open + 1, |e| e + 1);
    if let Some((k, _)) = st
        .walk(from, close)
        .into_iter()
        .find(|&(k, d)| d == 0 && free(step, k, ADDITIONS))
    {
        return Err(fail(format!(
            "condition 3: the call bracket holds `{}`",
            text(step, k)
        )));
    }
    let params = st.assignment_list(from..close).ok_or_else(|| {
        fail("condition 3: the call bracket holds no assignment list of parameters")
    })?;
    for (j, a) in params.iter().enumerate() {
        if params[..j]
            .iter()
            .any(|b| param_name(step, b.name) == param_name(step, a.name))
        {
            return Err(fail(format!(
                "condition 3: the parameter `{}` is passed twice",
                text(step, a.name)
            )));
        }
    }
    // Condition 4.
    if let Some(a) = params
        .iter()
        .find(|a| !NAMES.contains(&param_name(step, a.name).as_str()))
    {
        return Err(fail(format!(
            "condition 4: the parameter `{}` is not one of exp, act, msg, level and quit",
            text(step, a.name)
        )));
    }
    let find = |n: &str| params.iter().position(|a| param_name(step, a.name) == n);
    let (Some(exp), Some(act)) = (find("exp"), find("act")) else {
        return Err(fail("condition 4: the call does not pass both exp and act"));
    };
    if anchor != m {
        return Err(fail(format!(
            "the anchor must be the method name `{}`, not `{}`",
            text(step, m),
            text(step, anchor)
        )));
    }
    Ok(Call {
        st,
        m,
        open,
        close,
        exporting,
        params,
        exp,
        act,
    })
}

/// The local class condition (condition 8 of ABAP-FIX-018, 9 of
/// ABAP-FIX-019): no statement of the file starts with the words `CLASS`
/// and `cl_abap_unit_assert`, pragmas in front and a colon between the two
/// skipped.
pub(super) fn no_local_class(step: &Step, condition: &str) -> Result<(), Violation> {
    for r in &step.statements {
        let mut words = r.clone().filter(|&k| !matches!(kind(step, k), PRAGMA));
        let (Some(a), Some(mut b)) = (words.next(), words.next()) else {
            continue;
        };
        if kind(step, b) == COLON {
            match words.next() {
                Some(c) => b = c,
                None => continue,
            }
        }
        if word_in(step, a, &["CLASS"]) && word_in(step, b, &["cl_abap_unit_assert"]) {
            return Err(fail(format!(
                "{condition}: the file defines a class `{}`",
                text(step, b)
            )));
        }
    }
    Ok(())
}

/// The comment and glue condition (condition 7 of ABAP-FIX-018, 8 of
/// ABAP-FIX-019) for the tokens the edit removes, M among them: no comment
/// leads or trails one, and the token after each run of removed tokens in
/// the call bracket is not glued.
pub(super) fn removable(
    step: &Step,
    call: &Call,
    removed: &[usize],
    condition: &str,
) -> Result<(), Violation> {
    for &k in std::iter::once(&call.m).chain(removed) {
        if has_leading_comment(step, k) || has_trailing_comment(step, k) {
            return Err(fail(format!(
                "{condition}: a comment is attached to `{}`, which the edit removes",
                text(step, k)
            )));
        }
    }
    for &k in removed {
        if !removed.contains(&(k + 1)) && glued(step, k + 1) {
            return Err(fail(format!(
                "{condition}: `{}` after the removed `{}` is glued",
                text(step, k + 1),
                text(step, k)
            )));
        }
    }
    Ok(())
}

/// The method name N for M: `new` in upper case when M has no lower-case
/// letter, in lower case otherwise.
pub(super) fn new_name(step: &Step, m: usize, new: &str) -> String {
    if text(step, m).chars().any(|c| c.is_ascii_lowercase()) {
        new.to_ascii_lowercase()
    } else {
        new.to_ascii_uppercase()
    }
}

/// Compares the one output statement of `edit` with the call the
/// specification derives from the input: the tokens in front of the method
/// name and from `)` to the period those of the input, the method name
/// `name`, glued, opening a call bracket, and in the bracket the input's
/// tokens of B without `removed`, each with its kind, text and `glued`
/// flag.
pub(super) fn output_is(
    t: &Transition,
    edit: &Edit,
    call: &Call,
    name: &str,
    removed: &[usize],
) -> Result<(), Violation> {
    let (step, out) = (t.before, t.after);
    let group = t
        .group(edit)
        .ok_or_else(|| fail("the statement has no output"))?;
    if group.len() != 1 {
        return Err(fail(format!(
            "the statement must stay one statement, not {}",
            group.len()
        )));
    }
    let r = out.statements[group.start].clone();
    let ost = Statement::of(out, r.start).ok_or_else(|| fail("the output statement is missing"))?;
    let same = |i: usize, j: usize| {
        kind(step, i) == kind(out, j)
            && text(step, i) == text(out, j)
            && glued(step, i) == glued(out, j)
    };
    let f = call.st.range().start;
    let (g, n, open) = (r.start, r.start + 2, r.start + 3);
    if !(open < r.end && same(f, g) && same(f + 1, g + 1)) {
        return Err(fail(
            "the tokens in front of the method name must be those of the input",
        ));
    }
    if !(kind(out, n) == WORD && text(out, n) == name && glued(out, n)) {
        return Err(fail(format!(
            "the method name must be `{name}`, glued, not `{}`",
            text(out, n)
        )));
    }
    if !call_bracket(&ost, open) {
        return Err(fail(format!("no call bracket follows `{name}`")));
    }
    let close = ost
        .closer(open)
        .ok_or_else(|| fail("the output bracket is open"))?;
    let suffix = call.close..call.st.range().end;
    if r.end - close != suffix.len() || !suffix.clone().zip(close..r.end).all(|(i, j)| same(i, j)) {
        return Err(fail(
            "the tokens from the closing bracket to the period must be those of the input",
        ));
    }
    let want: Vec<usize> = (call.open + 1..call.close)
        .filter(|k| !removed.contains(k))
        .collect();
    let got = open + 1..close;
    if want.len() != got.len() || !want.iter().zip(got).all(|(&i, j)| same(i, j)) {
        let show = |s: &Step, ks: &mut dyn Iterator<Item = usize>| {
            ks.map(|k| text(s, k).to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        return Err(fail(format!(
            "the bracket must hold `{}`, not `{}`",
            show(step, &mut want.iter().copied()),
            show(out, &mut (open + 1..close))
        )));
    }
    Ok(())
}

/// The lead words of the statements that declare names (condition 9).
const DECLARING: &[&str] = &[
    "DATA",
    "CLASS-DATA",
    "CONSTANTS",
    "STATICS",
    "TYPES",
    "RANGES",
    "TABLES",
    "NODES",
    "PARAMETERS",
    "SELECT-OPTIONS",
    "ALIASES",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "FORM",
];

/// Condition 9: no statement of the file declares the name `abap_true` or
/// `abap_false`, and the file holds no `DEFINE` statement. A statement
/// declares the name when it holds a `WORD` whose text is the name (a
/// leading `!` ignored) that is the `WORD` of an inline declaration, or
/// when its lead word is one of [`DECLARING`] and the word does not stand
/// directly after the word `VALUE` or `DEFAULT`.
fn no_hiding_constant(step: &Step) -> Result<(), Violation> {
    let is_name = |k: usize| {
        let t = text(step, k);
        let t = t.strip_prefix('!').unwrap_or(t);
        kind(step, k) == WORD
            && (t.eq_ignore_ascii_case("abap_true") || t.eq_ignore_ascii_case("abap_false"))
    };
    for r in &step.statements {
        let lead = lead_word(step, r);
        if lead.as_deref() == Some("DEFINE") {
            return Err(fail("condition 9: the file holds a `DEFINE` statement"));
        }
        let declaring = lead.is_some_and(|w| DECLARING.contains(&w.as_str()));
        for k in r.clone() {
            let inline = k >= 2 && is_name(k) && inline_declaration(step, k - 2);
            let declared = declaring
                && is_name(k)
                && !(k > r.start && word_in(step, k - 1, &["VALUE", "DEFAULT"]));
            if inline || declared {
                return Err(fail(format!(
                    "condition 9: the file declares `{}`",
                    text(step, k)
                )));
            }
        }
    }
    Ok(())
}

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let call = assert_equals_call(step, edit.anchor.0 as usize)?;
    let (exp, act) = (&call.params[call.exp], &call.params[call.act]);

    // Condition 5.
    let k = exp.value.start;
    let value = if exp.value.len() == 1 && free(step, k, &["abap_true"]) {
        "true"
    } else if exp.value.len() == 1 && free(step, k, &["abap_false"]) {
        "false"
    } else {
        return Err(fail(
            "condition 5: the value of exp is not the word `abap_true` or `abap_false`",
        ));
    };
    // Condition 6.
    let v = act.value.clone();
    let h = v.start;
    if !whole_data_object(step, &v) {
        return Err(fail("condition 6: the value of act is no data object"));
    }
    if !name(step, h) || text(step, h).starts_with('<') {
        return Err(fail(format!(
            "condition 6: the head `{}` of act is no name or a field symbol",
            text(step, h)
        )));
    }
    let deref = v.clone().any(|k| {
        kind(step, k) == SELECTOR
            && text(step, k) == "->"
            && v.contains(&(k + 1))
            && text(step, k + 1).starts_with('*')
    });
    if deref {
        return Err(fail("condition 6: act holds a dereference `->*`"));
    }
    // The tokens of a data object with a name as head are words, selectors
    // and a glued bracket at the end; the bracket is a length, a `+` in a
    // word an offset.
    if v.clone()
        .any(|k| !matches!(kind(step, k), WORD | SELECTOR) || text(step, k).contains('+'))
    {
        return Err(fail("condition 6: act has an offset or a length"));
    }
    let variable = text(step, h);
    let variable = &variable[..variable.find(['-', '+']).unwrap_or(variable.len())];
    if ["sy", "syst"]
        .iter()
        .any(|s| s.eq_ignore_ascii_case(variable))
    {
        return Err(fail(format!(
            "condition 6: act is the system field `{}`",
            text(step, h)
        )));
    }
    // Condition 8.
    no_local_class(step, "condition 8")?;
    // Condition 9.
    no_hiding_constant(step)?;

    // The removed tokens: the name, `=` and value of `exp`; the name and `=`
    // of `act` when it is then the only parameter and no `EXPORTING`
    // stands.
    let mut removed: Vec<usize> = exp.tokens().collect();
    if call.exporting.is_none() && call.params.len() == 2 {
        removed.extend([act.name, act.name + 1]);
    }
    removed.sort_unstable();
    // Condition 7.
    removable(step, &call, &removed, "condition 7")?;

    let n = new_name(step, call.m, &format!("assert_{value}"));
    output_is(t, edit, &call, &n, &removed)
}
