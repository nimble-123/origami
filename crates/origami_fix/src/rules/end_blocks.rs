//! What ABAP-FIX-030 and 031 read alike (docs/REWRITES.md): the `IF` blocks
//! at the end of a loop or a procedure and their re-closing.

use super::blocks::Blocks;
use super::flow::added;
use super::negation;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::block_pairs::Role;
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

/// The smallest number of statements B of a block that qualifies.
const MIN_STATEMENTS: usize = 8;

/// The lead words of the statements that make a block's logic exceptional.
const EXCEPTIONAL: &[&str] = &["RAISE", "MESSAGE", "RETURN", "EXIT"];

/// The edits of one rule: for each block whose opener has one of the lead
/// words `openers` (a loop, or a procedure), the blocks of its end chain from
/// the first one on as long as each qualifies, each re-closed with the added
/// statements `word.` and `ENDIF.` and its `ENDIF` removed.
pub fn edits(step: &Step, id: &'static str, openers: &[&str], word: &str) -> Vec<Edit> {
    let terms = Terms::new(step);
    let n = step.statements.len();
    let candidates: Vec<usize> = (0..n)
        .filter(|&o| {
            matches!(step.block_role(o), Some(Role::Opener(_)))
                && terms
                    .keyword(&step.statements[o])
                    .is_some_and(|w| openers.contains(&w.as_str()))
        })
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    let mut out = Vec::new();
    for o in candidates {
        let Some(e) = step.block_pair(o) else {
            continue;
        };
        // A: the statements between the opener and the closer
        let a = e - o - 1;
        let mut next = e;
        while next > o + 1 {
            let d = next - 1;
            if step.block_role(d) != Some(Role::Closer) {
                break;
            }
            let Some(f) = step.block_pair(d).filter(|&f| f > o) else {
                break;
            };
            let Some(items) = qualifies(step, &terms, &blocks, f, d, a) else {
                break;
            };
            out.push(opener_edit(step, id, f, items, word));
            out.push(closer_edit(step, id, d));
            next = d;
        }
    }
    out.sort_by_key(|e| e.range.start);
    out
}

/// Whether the `IF` block `f` to `d` qualifies in a loop or procedure with `a`
/// statements: N(c) of its condition.
fn qualifies(
    step: &Step,
    terms: &Terms,
    blocks: &Blocks,
    f: usize,
    d: usize,
    a: usize,
) -> Option<Vec<Item>> {
    let (fs, ds) = (&step.statements[f], &step.statements[d]);
    // 1
    if terms.keyword(fs).as_deref() != Some("IF")
        || fs
            .clone()
            .any(|i| matches!(terms.kind(i), PRAGMA | COLON | COMMA | OPAQUE))
        || (f + 1..d).any(|j| {
            blocks.parent(j) == Some(f) && matches!(blocks.lead(j), Some("ELSE" | "ELSEIF"))
        })
    {
        return None;
    }
    // 2
    let b = d - f - 1;
    if b < MIN_STATEMENTS || 2 * b < a {
        return None;
    }
    // 3
    if (f + 1..d).any(|j| {
        blocks.parent(j) == Some(f) && blocks.lead(j).is_some_and(|w| EXCEPTIONAL.contains(&w))
    }) {
        return None;
    }
    // 5
    let around = |s: &Range<usize>, trailing_at_period: bool| {
        s.clone().all(|i| {
            (i == s.start || !terms.has_leading_comment(i))
                && (!terms.has_trailing_comment(i) || (trailing_at_period && i + 1 == s.end))
        })
    };
    if !around(fs, true) || !around(ds, false) {
        return None;
    }
    // 4
    let items = negation::negate(step, terms, fs.start + 1..fs.end - 1)?;
    (!negation::starts_glued(&items)).then_some(items)
}

/// The edit of the `IF` statement `f`: the kept `IF`, N(c), the kept period
/// and the added statements.
fn opener_edit(step: &Step, id: &'static str, f: usize, items: Vec<Item>, word: &str) -> Edit {
    let fs = step.statements[f].clone();
    let mut with = vec![Item::keep(step, fs.start)];
    with.extend(items);
    with.push(Item::keep(step, fs.end - 1));
    with.extend(added(word));
    Edit {
        rule: id,
        anchor: TokenIndex(fs.start as u32),
        range: fs,
        with,
    }
}

/// The removed `ENDIF` statement `d`.
fn closer_edit(step: &Step, id: &'static str, d: usize) -> Edit {
    let ds = step.statements[d].clone();
    Edit {
        rule: id,
        anchor: TokenIndex(ds.start as u32),
        range: ds,
        with: Vec::new(),
    }
}
