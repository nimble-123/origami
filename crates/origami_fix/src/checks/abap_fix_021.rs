//! ABAP-FIX-021: component values common to all rows of `VALUE` in front of
//! the rows.

use super::terms::{
    Assignment, Statement, call_bracket, constant_operand, fail, fallible, free, glued,
    has_leading_comment, has_trailing_comment, keep_all, kind, text, whole_data_object,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PRAGMA, WORD};
use origami_syntax::{CommentSyntax, TokenIndex, TriviaKind, TriviaPosition};
use std::ops::Range;

/// The words in front of a `WORD` whose glued `(` runs no code.
const CONSTRUCTORS: &[&str] = &[
    "VALUE",
    "CONV",
    "CORRESPONDING",
    "CAST",
    "REF",
    "EXACT",
    "REDUCE",
    "FILTER",
    "COND",
    "SWITCH",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let anchor = edit.anchor.0 as usize;
    let st = Statement::of(step, anchor).ok_or_else(|| fail("the anchor is in no statement"))?;

    // Pattern 1.
    if !st.expression_statement() {
        return Err(fail("Pattern 1: the statement is no expression statement"));
    }
    if st.range().any(|k| matches!(kind(step, k), COLON | COMMA)) {
        return Err(fail("Pattern 1: the statement has a colon or a comma"));
    }
    // V: the anchor is the `(` of R1, directly inside B, which follows T
    // and V.
    let v = st
        .enclosing(anchor)
        .and_then(|b| b.checked_sub(2))
        .filter(|&v| v >= st.range().start)
        .ok_or_else(|| fail("Pattern 2: the anchor stands in no `VALUE T(`"))?;
    let Rewrite {
        first_row,
        span,
        after,
    } = rewrite(&st, v)?;
    if first_row != anchor {
        return Err(fail(format!(
            "the anchor `{}` is not the `(` of the first row",
            text(step, anchor)
        )));
    }
    // Of two `VALUE` whose ranges overlap or touch, the first is
    // rewritten.
    if let Some(u) = (st.range().start..v).find(|&u| {
        free(step, u, &["VALUE"])
            && rewrite(&st, u).is_ok_and(|r| r.span.start <= span.end && span.start <= r.span.end)
    }) {
        return Err(fail(format!(
            "the `VALUE` at {u} comes first and its range overlaps or touches this one"
        )));
    }
    if edit.range != span || edit.with != after {
        return Err(fail(format!(
            "the common assignments must move in front of the rows: {span:?} by {after:?}, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    Ok(())
}

/// The edit the pattern gives at a `VALUE`.
struct Rewrite {
    /// The `(` of R1, the anchor.
    first_row: usize,
    span: Range<usize>,
    after: Vec<Item>,
}

/// The pattern at the `VALUE` `v` and the edit it gives.
fn rewrite(st: &Statement, v: usize) -> Result<Rewrite, Violation> {
    let step = st.step();
    // Pattern 2.
    let (tt, b) = (v + 1, v + 2);
    if !(b < st.period()
        && free(step, v, &["VALUE"])
        && kind(step, tt) == WORD
        && !glued(step, tt)
        && kind(step, b) == LPAREN
        && glued(step, b))
    {
        return Err(fail("Pattern 2: no `VALUE T(` at the anchor's bracket"));
    }
    let close = st
        .closer(b)
        .ok_or_else(|| fail("Pattern 2: the bracket of `VALUE` is not closed"))?;
    // Pattern 3.
    let top = st.walk(b + 1, close);
    let rows: Vec<usize> = top
        .iter()
        .filter(|&&(k, d)| d == 0 && kind(step, k) == LPAREN && !glued(step, k))
        .map(|&(k, _)| k)
        .collect();
    if rows.len() < 2 {
        return Err(fail("Pattern 3: fewer than two rows"));
    }
    if top
        .iter()
        .any(|&(k, d)| d == 0 && k < rows[0] && free(step, k, &["FOR"]))
    {
        return Err(fail("Pattern 3: `FOR` stands in front of the rows"));
    }
    let end_of = |r: usize| st.closer(r).unwrap_or(close);
    for w in rows.windows(2) {
        let between = end_of(w[0]) + 1..w[1];
        if !between.is_empty() && st.assignment_list(between).is_none() {
            return Err(fail(
                "Pattern 3: what stands between two rows is no assignment list",
            ));
        }
    }
    if end_of(rows[rows.len() - 1]) + 1 != close {
        return Err(fail("Pattern 3: more than `)` follows the last row"));
    }
    // Pattern 4.
    let lists = rows
        .iter()
        .map(|&r| st.assignment_list(r + 1..end_of(r)))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| fail("Pattern 4: a row is no assignment list"))?;
    let lower = |k: usize| text(step, k).to_ascii_lowercase();
    if lists.iter().any(|l| {
        l.iter()
            .enumerate()
            .any(|(j, a)| l[..j].iter().any(|b| lower(b.name) == lower(a.name)))
    }) {
        return Err(fail("Pattern 4: a row assigns a component twice"));
    }
    // Pattern 5: a commented-out row.
    if (b..=close).any(|k| commented_out_row(step, k)) {
        return Err(fail("Pattern 5: a `*` comment in the bracket holds a row"));
    }
    // Pattern 6.
    let same = |x: &Range<usize>, y: &Range<usize>| {
        x.len() == y.len()
            && x.clone().zip(y.clone()).all(|(i, j)| {
                kind(step, i) == kind(step, j)
                    && glued(step, i) == glued(step, j)
                    && if kind(step, i) == WORD {
                        text(step, i).eq_ignore_ascii_case(text(step, j))
                    } else {
                        text(step, i) == text(step, j)
                    }
            })
    };
    let code = (b + 1..close).any(|k| runs_code(st, k));
    let find = |l: &[Assignment], n: usize| l.iter().position(|a| lower(a.name) == lower(n));
    let mut moved: Vec<&Assignment> = Vec::new();
    let mut removed: Vec<&Assignment> = Vec::new();
    for a in &lists[0] {
        let partners: Option<Vec<&Assignment>> = lists[1..]
            .iter()
            .map(|l| {
                find(l, a.name)
                    .map(|j| &l[j])
                    .filter(|p| same(&a.value, &p.value))
            })
            .collect();
        let Some(partners) = partners else {
            continue; // not common
        };
        if !whole_data_object(step, &a.value) {
            continue;
        }
        if !constant_operand(step, &a.value) && code {
            continue;
        }
        if fallible(step, &a.value)
            && !lists.iter().all(|l| {
                let j = find(l, a.name).unwrap_or(0);
                l[..j].iter().all(|x| constant_operand(step, &x.value))
            })
        {
            continue;
        }
        moved.push(a);
        removed.extend(partners);
    }
    // Pattern 7.
    if moved.is_empty() {
        return Err(fail("Pattern 7: no assignment of the first row moves"));
    }
    // Pattern 8.
    for a in moved.iter().chain(&removed) {
        if let Some(k) = a.tokens().find(|&k| {
            kind(step, k) == PRAGMA || has_leading_comment(step, k) || has_trailing_comment(step, k)
        }) {
            return Err(fail(format!(
                "Pattern 8: a comment or pragma at `{}` in an assignment that moves or goes",
                text(step, k)
            )));
        }
    }
    if let Some(a) = removed.iter().find(|a| glued(step, a.value.end)) {
        return Err(fail(format!(
            "Pattern 8: the token after the removed `{}` is glued",
            text(step, a.name)
        )));
    }

    // The range and sequence.
    let last = removed
        .iter()
        .map(|a| a.value.end)
        .max()
        .unwrap_or(rows[0] + 1);
    let span = rows[0]..last;
    let out: Vec<usize> = moved
        .iter()
        .chain(&removed)
        .flat_map(|a| a.tokens())
        .collect();
    let mut after: Vec<Item> = moved
        .iter()
        .flat_map(|a| keep_all(step, a.tokens()))
        .collect();
    after.extend(
        keep_all(step, span.clone()).filter(|x| !x.kept().is_some_and(|k| out.contains(&k))),
    );
    Ok(Rewrite {
        first_row: rows[0],
        span,
        after,
    })
}

/// Whether a value that contains token `k` may run code: `k` is a free
/// `NEW`, or the `(` of a call bracket glued to a `WORD` that does not
/// directly follow a constructor word.
fn runs_code(st: &Statement, k: usize) -> bool {
    let step = st.step();
    free(step, k, &["NEW"]) || (call_bracket(st, k) && !(k >= 2 && free(step, k - 2, CONSTRUCTORS)))
}

/// Whether a `*` comment whose text, after its `*` and blanks, starts with
/// `(` is attached to token `k`.
fn commented_out_row(step: &Step, k: usize) -> bool {
    [TriviaPosition::Leading, TriviaPosition::Trailing]
        .into_iter()
        .any(|p| {
            step.comments(TokenIndex(k as u32), p).any(|c| {
                matches!(
                    c.kind,
                    TriviaKind::Comment {
                        syntax: CommentSyntax::AbapStar,
                        ..
                    }
                ) && c
                    .text(&step.text)
                    .trim_start_matches(['*', ' ', '\t'])
                    .starts_with('(')
            })
        })
}
