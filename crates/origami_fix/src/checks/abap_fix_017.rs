//! ABAP-FIX-017: expectation in front of the actual value in
//! `cl_abap_unit_assert` calls.

use super::terms::{
    Statement, call_bracket, commute, fail, free, glued, has_leading_comment, keep_all, kind, tail,
    text, word_in,
};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PRAGMA, SELECTOR, WORD};

/// The methods and their lead parameters (Pattern 4).
const LEAD: &[(&[&str], &[&str])] = &[
    (
        &[
            "assert_equals",
            "assert_equals_float",
            "assert_differs",
            "assert_char_cp",
            "assert_char_np",
        ],
        &["exp", "act"],
    ),
    (
        &["assert_that", "assume_that"],
        &["exp", "act", "act_as_text"],
    ),
    (&["assert_number_between"], &["lower", "upper", "number"]),
    (
        &["assert_text_matches", "assert_text_not_matches"],
        &["pattern", "text"],
    ),
    (
        &["assert_table_contains", "assert_table_not_contains"],
        &["line", "table"],
    ),
    (
        &["assert_subrc", "assert_return_code", "assume_return_code"],
        &["exp", "act"],
    ),
];

const ADDITIONS: &[&str] = &[
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let anchor = edit.anchor.0 as usize;
    let st = Statement::of(step, anchor).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let f = range.start;
    let z = tail(step, st.period());

    // Pattern 1: `cl_abap_unit_assert=>M(` … `)`, then the tail.
    let m = f + 2;
    let b = f + 3;
    if !(b < z
        && word_in(step, f, &["cl_abap_unit_assert"])
        && kind(step, f + 1) == SELECTOR
        && text(step, f + 1) == "=>"
        && glued(step, f + 1)
        && kind(step, m) == WORD
        && glued(step, m))
    {
        return Err(fail(
            "Pattern 1: the statement does not start with `cl_abap_unit_assert=>` and a method name",
        ));
    }
    let lead = LEAD
        .iter()
        .find(|(methods, _)| word_in(step, m, methods))
        .map(|(_, lead)| *lead)
        .ok_or_else(|| {
            fail(format!(
                "Pattern 1: `{}` is no method of the table",
                text(step, m)
            ))
        })?;
    if !call_bracket(&st, b) {
        return Err(fail(format!(
            "Pattern 1: no call bracket follows `{}`",
            text(step, m)
        )));
    }
    let close = st
        .closer(b)
        .ok_or_else(|| fail("Pattern 1: open bracket"))?;
    if close + 1 != z {
        return Err(fail(
            "Pattern 1: more than the tail and the period follow the call",
        ));
    }
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let exporting = free(step, b + 1, &["EXPORTING"]);
    let from = if exporting { b + 2 } else { b + 1 };
    if let Some((k, _)) = st
        .walk(from, close)
        .into_iter()
        .find(|&(k, d)| d == 0 && free(step, k, ADDITIONS))
    {
        return Err(fail(format!(
            "Pattern 3: the call bracket holds `{}`",
            text(step, k)
        )));
    }
    let params = st.assignment_list(from..close).ok_or_else(|| {
        fail("Pattern 3: the call bracket holds no assignment list of parameters")
    })?;
    let lower = |k: usize| text(step, k).to_ascii_lowercase();
    for (j, a) in params.iter().enumerate() {
        if params[..j].iter().any(|b| lower(b.name) == lower(a.name)) {
            return Err(fail(format!(
                "Pattern 3: the parameter `{}` is passed twice",
                text(step, a.name)
            )));
        }
    }
    // Pattern 4: the new order, as indices into `params`.
    let leads: Vec<usize> = lead
        .iter()
        .filter_map(|l| params.iter().position(|a| lower(a.name) == *l))
        .collect();
    if leads.iter().enumerate().all(|(j, &i)| i == j) {
        return Err(fail(
            "Pattern 4: the lead parameters are already the first, in order",
        ));
    }
    let order: Vec<usize> = leads
        .iter()
        .copied()
        .chain((0..params.len()).filter(|i| !leads.contains(i)))
        .collect();
    // Pattern 5: every two parameters the new order reverses commute.
    let pos = |i: usize| order.iter().position(|&o| o == i).unwrap_or(i);
    for i in 0..params.len() {
        for j in i + 1..params.len() {
            if pos(j) < pos(i) && !commute(step, &params[i].value, &params[j].value) {
                return Err(fail(format!(
                    "Pattern 5: the values of `{}` and `{}` do not commute",
                    text(step, params[i].name),
                    text(step, params[j].name)
                )));
            }
        }
    }
    // Pattern 6: P and Q, the first and last parameter that change place.
    let changed: Vec<usize> = (0..params.len()).filter(|&i| order[i] != i).collect();
    let (Some(&p), Some(&q)) = (changed.first(), changed.last()) else {
        return Err(fail("Pattern 4: the new order changes nothing"));
    };
    let span = params[p].name..params[q].value.end;
    if let Some(k) = span.clone().find(|&k| kind(step, k) == PRAGMA) {
        return Err(fail(format!(
            "Pattern 6: the pragma `{}` stands in the range",
            text(step, k)
        )));
    }
    if let Some(k) = span.clone().find(|&k| has_leading_comment(step, k)) {
        return Err(fail(format!(
            "Pattern 6: a comment leads `{}`",
            text(step, k)
        )));
    }

    // The report: the parameters from P to Q in the new order.
    let after: Vec<Item> = order[p..=q]
        .iter()
        .flat_map(|&i| keep_all(step, params[i].tokens()))
        .collect();
    if anchor != span.start || edit.range != span || edit.with != after {
        return Err(fail(format!(
            "the parameters {span:?} must stand in the new order, the edit at {anchor} replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    Ok(())
}
