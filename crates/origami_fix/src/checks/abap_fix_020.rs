//! ABAP-FIX-020: string template instead of a concatenation with `&&`.

use super::terms::{
    Statement, commute, data_object, fail, free, glued, has_leading_comment, has_trailing_comment,
    kind, output_kind, reserved, text, whole_data_object, word_in,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::{
    CHAR_LITERAL, COLON, COMMA, LPAREN, PERIOD, PRAGMA, STRING_LITERAL, TEMPLATE_FULL,
    TEMPLATE_HEAD, TEMPLATE_MIDDLE, TEMPLATE_TAIL,
};
use origami_syntax::TokenIndex;
use std::ops::Range;

/// The longest template the rule writes (Pattern 8).
const MAX: usize = 120;

/// The constructor operators no data-object operand starts with
/// ("Terms of this rule", "chain").
const CONSTRUCTORS: &[&str] = &[
    "NEW",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A character or string literal not followed by a glued `(`.
    Text,
    /// A `TEMPLATE_FULL`, or a `TEMPLATE_HEAD` up to its `TEMPLATE_TAIL`.
    Template,
    /// A complete data object.
    Data,
}

#[derive(Debug, Clone)]
struct Operand {
    kind: Kind,
    range: Range<usize>,
    /// For a template, its parts: the `TEMPLATE_*` tokens that open,
    /// continue and close it, in order.
    parts: Vec<usize>,
}

impl Operand {
    /// The embedded expressions of a template: the tokens between two
    /// consecutive parts.
    fn expressions(&self) -> Vec<Range<usize>> {
        self.parts.windows(2).map(|w| w[0] + 1..w[1]).collect()
    }

    /// The text this operand shows towards its left (`first`) or right
    /// neighbour, when it is a text literal or a template.
    fn facing(&self, step: &Step, first: bool) -> Option<String> {
        match self.kind {
            Kind::Text => Some(literal_text(step, self.range.start)),
            Kind::Template => {
                let parts = &self.parts;
                let p = if first {
                    parts[0]
                } else {
                    parts[parts.len() - 1]
                };
                Some(part_text(step, p).to_string())
            }
            Kind::Data => None,
        }
    }

    fn embeds(&self, step: &Step) -> bool {
        self.kind == Kind::Data
            || (self.kind == Kind::Template && kind(step, self.range.start) == TEMPLATE_HEAD)
    }
}

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let anchor = edit.anchor.0 as usize;
    let st = Statement::of(step, anchor).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();

    // Pattern 1.
    let keyword = st.keyword();
    if !st.expression_statement() || matches!(keyword.as_deref(), Some("DELETE" | "MODIFY")) {
        return Err(fail(
            "Pattern 1: the statement is no expression statement, or a `DELETE` or `MODIFY`",
        ));
    }
    if keyword.as_deref() == Some("INSERT") {
        let top: Vec<usize> = st
            .walk(range.start, st.period())
            .into_iter()
            .filter(|&(_, d)| d == 0)
            .map(|(k, _)| k)
            .collect();
        let into_table = top.windows(2).any(|w| {
            w[1] == w[0] + 1 && free(step, w[0], &["INTO"]) && free(step, w[1], &["TABLE"])
        });
        if !into_table {
            return Err(fail("Pattern 1: an `INSERT` without `INTO TABLE`"));
        }
    }
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 1: the statement has a colon or a comma"));
    }
    // The chain C with an operand at the anchor.
    let ops = (range.start..=anchor)
        .find_map(|s| chain(&st, s).filter(|c| c.iter().any(|o| o.range.start == anchor)))
        .ok_or_else(|| {
            fail(format!(
                "no chain has an operand at `{}`",
                text(step, anchor)
            ))
        })?;
    let c = ops[0].range.start..ops[ops.len() - 1].range.end;
    // Pattern 2.
    if (range.start..c.start).any(|k| {
        matches!(kind(step, k), TEMPLATE_HEAD | TEMPLATE_MIDDLE)
            && st.closer(k).is_none_or(|e| e >= c.end)
    }) {
        return Err(fail("Pattern 2: the chain lies inside a template"));
    }
    // Pattern 3 (first half).
    if !ops.iter().any(|o| o.kind != Kind::Data) {
        return Err(fail(
            "Pattern 3: the chain has no text literal and no template",
        ));
    }
    // Pattern 4.
    for o in &ops {
        if let Some(e) = o
            .expressions()
            .into_iter()
            .find(|e| !whole_data_object(step, e))
        {
            return Err(fail(format!(
                "Pattern 4: the embedded expression at `{}` is not one data object",
                text(step, e.start)
            )));
        }
        if o.kind == Kind::Text && text(step, o.range.start).chars().any(|ch| ch < ' ') {
            return Err(fail(
                "Pattern 4: a text literal holds a character below U+0020",
            ));
        }
    }
    // Pattern 5.
    let objects: Vec<Range<usize>> = ops
        .iter()
        .flat_map(|o| match o.kind {
            Kind::Data => vec![o.range.clone()],
            _ => o.expressions(),
        })
        .collect();
    for (i, a) in objects.iter().enumerate() {
        if let Some(b) = objects[i + 1..].iter().find(|b| !commute(step, a, b)) {
            return Err(fail(format!(
                "Pattern 5: `{}` and `{}` do not commute",
                text(step, a.start),
                text(step, b.start)
            )));
        }
    }
    // Pattern 6.
    if c.clone().any(|k| kind(step, k) == PRAGMA) {
        return Err(fail("Pattern 6: a pragma stands in the chain"));
    }
    // The runs; Pattern 3 (second half), 7 and 8 for every embedding run.
    let runs = runs(step, &ops);
    let embedding: Vec<&[Operand]> = runs
        .iter()
        .copied()
        .filter(|r| r.len() >= 2 && r.iter().any(|o| o.embeds(step)))
        .collect();
    if embedding.is_empty() {
        return Err(fail("Pattern 3: no run embeds an operand"));
    }
    let mut mine = None;
    for run in &embedding {
        let first = &run[0];
        let last = &run[run.len() - 1];
        let r = first.range.start..last.range.end;
        let removed_first = first.kind != Kind::Data;
        let removed_last = last.kind != Kind::Data;
        for k in r.clone() {
            let lead_ok = k == r.start && removed_first;
            let trail_ok = k + 1 == r.end && removed_last;
            if (has_leading_comment(step, k) && !lead_ok)
                || (has_trailing_comment(step, k) && !trail_ok)
            {
                return Err(fail(format!(
                    "Pattern 7: a comment is attached to `{}` inside a run",
                    text(step, k)
                )));
            }
        }
        let after = sequence(step, run);
        let len: usize = after
            .iter()
            .enumerate()
            .map(|(j, x)| {
                let s = match x {
                    Item::New { text, .. } => text.chars().count(),
                    Item::Kept { token, .. } => step.token_text(*token).chars().count(),
                    Item::Converted { .. } => 1,
                    Item::Comment(_) => 0,
                };
                s + usize::from(j > 0 && !x.glued())
            })
            .sum();
        if len > MAX {
            return Err(fail(format!(
                "Pattern 8: the template of the run at `{}` would be {len} characters long",
                text(step, r.start)
            )));
        }
        if r.start == anchor {
            mine = Some((r, after));
        }
    }
    let (span, after) = mine.ok_or_else(|| {
        fail(format!(
            "`{}` is not the first token of an embedding run",
            text(step, anchor)
        ))
    })?;

    // The report.
    if edit.range != span || edit.with != after {
        return Err(fail(format!(
            "the run {span:?} must become one template {after:?}, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    let n = after.len();
    for (j, x) in after.iter().enumerate() {
        if let Item::New { text, .. } = x {
            let want = match (text.starts_with('|'), j + 1 == n) {
                (true, true) => TEMPLATE_FULL,
                (true, false) => TEMPLATE_HEAD,
                (false, true) => TEMPLATE_TAIL,
                (false, false) => TEMPLATE_MIDDLE,
            };
            if output_kind(t, edit, j)? != want {
                return Err(fail(format!(
                    "the new `{text}` is no template part of the expected kind in the output"
                )));
            }
        }
    }
    Ok(())
}

/// The operand at `k` ("Terms of this rule", "chain").
fn operand(st: &Statement, k: usize) -> Option<Operand> {
    let step = st.step();
    let t = step.tokens();
    let one = |kind| {
        Some(Operand {
            kind,
            range: k..k + 1,
            parts: if kind == Kind::Template {
                vec![k]
            } else {
                Vec::new()
            },
        })
    };
    match t[k].kind {
        CHAR_LITERAL | STRING_LITERAL
            if !t.get(k + 1).is_some_and(|n| n.kind == LPAREN && n.glued) =>
        {
            return one(Kind::Text);
        }
        TEMPLATE_FULL => return one(Kind::Template),
        TEMPLATE_HEAD => {
            let mut parts = vec![k];
            let mut c = st.closer(k)?;
            parts.push(c);
            while kind(step, c) == TEMPLATE_MIDDLE {
                c = st.closer(c)?;
                parts.push(c);
            }
            return (kind(step, c) == TEMPLATE_TAIL).then_some(Operand {
                kind: Kind::Template,
                range: k..c + 1,
                parts,
            });
        }
        _ => {}
    }
    if reserved(step, k) || word_in(step, k, CONSTRUCTORS) {
        return None;
    }
    let e = data_object(step, k)?;
    let complete = e <= st.period() && (!t[e].glued || matches!(t[e].kind, PERIOD | COMMA));
    complete.then_some(Operand {
        kind: Kind::Data,
        range: k..e,
        parts: Vec::new(),
    })
}

/// The chain that starts at `s`, if one does: two or more operands joined
/// by free, unglued `&&`, its first token not glued, and neither the token
/// in front of it nor the token after it the word `&&` or `&`.
fn chain(st: &Statement, s: usize) -> Option<Vec<Operand>> {
    let step = st.step();
    let amp = |k: usize| word_in(step, k, &["&&", "&"]);
    if s >= st.period() || glued(step, s) || (s > st.range().start && amp(s - 1)) {
        return None;
    }
    let mut ops = Vec::new();
    let mut k = s;
    loop {
        let o = operand(st, k)?;
        k = o.range.end;
        ops.push(o);
        if k < st.period() && free(step, k, &["&&"]) && !glued(step, k) {
            k += 1;
        } else {
            break;
        }
    }
    (ops.len() >= 2 && !amp(k)).then_some(ops)
}

/// The text of a text literal: between its delimiters, a doubled delimiter
/// read as one, without the trailing blanks of a character literal, then
/// `\`, `|`, `{` and `}` escaped.
fn literal_text(step: &Step, k: usize) -> String {
    let raw = text(step, k);
    let q = &raw[..1];
    let inner = raw[1..raw.len() - 1].replace(&q.repeat(2), q);
    let inner = if kind(step, k) == CHAR_LITERAL {
        inner.trim_end_matches(' ').to_string()
    } else {
        inner
    };
    let mut out = String::with_capacity(inner.len());
    for ch in inner.chars() {
        if matches!(ch, '\\' | '|' | '{' | '}') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// The text of a template part: its token text without its first and last
/// character.
fn part_text(step: &Step, k: usize) -> &str {
    let s = text(step, k);
    &s[1..s.len() - 1]
}

/// Whether a text consists of blanks and `\n`, `\r`, `\t` only, with at
/// least one of these escape sequences.
fn control_only(s: &str) -> bool {
    let mut escapes = 0;
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' => {}
            '\\' if matches!(chars.next(), Some('n' | 'r' | 't')) => escapes += 1,
            _ => return false,
        }
    }
    escapes > 0
}

/// The runs of a chain: its operands split between every two neighbours
/// kept apart.
fn runs<'o>(step: &Step, ops: &'o [Operand]) -> Vec<&'o [Operand]> {
    let mut out = Vec::new();
    let mut from = 0;
    for j in 1..ops.len() {
        let apart = match (ops[j - 1].facing(step, false), ops[j].facing(step, true)) {
            (Some(l), Some(r)) => control_only(&l) || control_only(&r),
            _ => false,
        };
        if apart {
            out.push(&ops[from..j]);
            from = j;
        }
    }
    out.push(&ops[from..]);
    out
}

/// The sequence of the edit that writes `run` as one template.
fn sequence(step: &Step, run: &[Operand]) -> Vec<Item> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut open = false;
    let first_glued = glued(step, run[0].range.start);
    let embed = |out: &mut Vec<Item>, text: &mut String, open: &mut bool, e: Range<usize>| {
        out.push(Item::New {
            text: format!("{}{text}{{", if *open { "}" } else { "|" }),
            glued: if *open { false } else { first_glued },
        });
        *open = true;
        text.clear();
        out.extend(e.clone().map(|k| Item::Kept {
            token: TokenIndex(k as u32),
            glued: k != e.start && glued(step, k),
        }));
    };
    for o in run {
        match o.kind {
            Kind::Text => text.push_str(&literal_text(step, o.range.start)),
            Kind::Data => embed(&mut out, &mut text, &mut open, o.range.clone()),
            Kind::Template => {
                let parts = &o.parts;
                text.push_str(part_text(step, parts[0]));
                for w in parts.windows(2) {
                    embed(&mut out, &mut text, &mut open, w[0] + 1..w[1]);
                    text.push_str(part_text(step, w[1]));
                }
            }
        }
    }
    out.push(Item::New {
        text: format!("{}{text}|", if open { "}" } else { "|" }),
        glued: if open { false } else { first_glued },
    });
    out
}
