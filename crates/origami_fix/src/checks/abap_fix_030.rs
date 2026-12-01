//! ABAP-FIX-030: `IF … CONTINUE` instead of a long `IF` block at the end
//! of a loop. The end chain, the conditions and the "After" are shared with
//! ABAP-FIX-031.

use super::context::Blocks;
use super::terms::{
    Negation, Statement, fail, has_leading_comment, has_trailing_comment, kind, negation,
    new_tokens_lex, text,
};
use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::block_pairs::Role;
use origami_abap::kinds::{COLON, COMMA, PRAGMA};
use origami_syntax::TokenIndex;

/// The lead words of exceptional logic (condition 3).
const EXCEPTIONAL: &[&str] = &["RAISE", "MESSAGE", "RETURN", "EXIT"];

/// The least number of statements of a block (condition 2).
const MIN_STATEMENTS: usize = 8;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    block_at_end(t, edit, &["LOOP", "DO", "WHILE"], "loop", "CONTINUE")
}

/// The check of ABAP-FIX-030 and 031: `edit` is one of the two edits of an
/// `IF` block I of the end chain of a block L whose opener has a lead word
/// of `ends`: the opener F becomes `IF N(c).` with the added statements
/// `word.` and `ENDIF.`, or the closer D is removed.
pub(super) fn block_at_end(
    t: &Transition,
    edit: &Edit,
    ends: &[&str],
    what: &str,
    word: &str,
) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let blocks = Blocks::of(step)?;
    // The block I of the edit: opened or closed by the anchor's statement.
    let (f, d) = match (blocks.closer(s), blocks.opener(s)) {
        (Some(d), _) => (s, d),
        (None, Some(f)) => (f, s),
        (None, None) => {
            return Err(fail(
                "Pattern: the statement of the anchor neither opens nor closes a block",
            ));
        }
    };
    if blocks.lead(f).as_deref() != Some("IF") {
        return Err(fail("Pattern 1: the block is no `IF` block"));
    }
    // The end chain: from D on, closers of `IF` blocks up to E, the closer
    // of L.
    let mut e = d + 1;
    while blocks
        .opener(e)
        .is_some_and(|o| blocks.lead(o).as_deref() == Some("IF"))
    {
        e += 1;
    }
    let l = blocks
        .opener(e)
        .filter(|&l| blocks.lead(l).is_some_and(|w| ends.contains(&w.as_str())))
        .ok_or_else(|| {
            let next = step
                .statements
                .get(e)
                .map_or("the end of the file", |r| text(step, r.start));
            fail(format!(
                "Pattern: the block is not in the end chain of a {what}: `{next}` follows the `ENDIF`s"
            ))
        })?;
    let a = e - l - 1;
    // Every block of the chain from I1 to I qualifies.
    let mut negated = None;
    for k in (d..e).rev() {
        let o = blocks.opener(k).unwrap_or(k);
        let n = qualifies(step, &blocks, o, k, a).map_err(|v| {
            fail(format!(
                "{} (the `IF` at `{}` of the end chain)",
                v.message,
                text(step, step.statements[o].start)
            ))
        })?;
        if k == d {
            negated = Some(n);
        }
    }
    let n = negated.ok_or_else(|| fail("the block is missing from its end chain"))?;
    // The rule takes the chain from I1 on: the blocks around I in it are
    // taken in the same step, their `ENDIF`s removed.
    if let Some(k) = (d + 1..e).find(|&k| {
        let first = TokenIndex(step.statements[k].start as u32);
        t.after_index(first).is_some()
    }) {
        return Err(fail(format!(
            "End chain: the `IF` block closed at `{}` around this one is not taken in the same step",
            text(step, step.statements[k].start)
        )));
    }

    let (fr, dr) = (step.statements[f].clone(), step.statements[d].clone());
    if s == f {
        // F becomes `IF N(c).` with `word.` and `ENDIF.`; `IF` and the
        // period kept.
        let new = |text: &str, glued: bool| Item::New {
            text: text.to_string(),
            glued,
        };
        let mut expected = vec![Item::keep(step, fr.start)];
        expected.extend(n.items.iter().cloned());
        expected.push(Item::keep(step, fr.end - 1));
        expected.extend([
            new(word, false),
            Item::period(true),
            new("ENDIF", false),
            Item::period(true),
        ]);
        if edit.anchor.0 as usize != fr.start || edit.range != fr || edit.with != expected {
            return Err(fail(format!(
                "the opener {fr:?} must become `IF N(c).` (line {} of \"Negated conditions\") with `{word}.` and `ENDIF.`, anchored at `IF`; the edit at {} replaces {:?} by {:?}",
                n.line, edit.anchor.0, edit.range, edit.with
            )));
        }
        new_tokens_lex(t, edit)?;
        if t.reclosed(edit) != Some(d) {
            return Err(fail(
                "the opener does not re-close its block with the removal of its `ENDIF`",
            ));
        }
    } else {
        // D is removed, anchored at `ENDIF`.
        if edit.anchor.0 as usize != dr.start || edit.range != dr || !edit.with.is_empty() {
            return Err(fail(format!(
                "the closer {dr:?} must be removed from `ENDIF`; the edit at {} replaces {:?} by {:?}",
                edit.anchor.0, edit.range, edit.with
            )));
        }
        if t.reclosed(edit) != Some(f) || t.group(edit).is_none_or(|g| !g.is_empty()) {
            return Err(fail(
                "the `ENDIF` is not removed together with its re-closed opener",
            ));
        }
    }
    Ok(())
}

/// Whether the `IF` block opened by statement `f` and closed by `d`
/// qualifies (conditions 1 to 5) in a block of `a` statements; its N(c).
fn qualifies(
    step: &Step,
    blocks: &Blocks,
    f: usize,
    d: usize,
    a: usize,
) -> Result<Negation, Violation> {
    let fr = step.statements[f].clone();
    let dr = step.statements[d].clone();
    // Condition 1.
    let st = Statement::of(step, fr.start).ok_or_else(|| fail("the statement is missing"))?;
    if st.keyword().as_deref() != Some("IF") {
        return Err(fail(
            "Pattern 1: the first token is not `IF` in keyword position",
        ));
    }
    if let Some(k) = fr
        .clone()
        .find(|&k| matches!(kind(step, k), COLON | COMMA | PRAGMA))
    {
        return Err(fail(format!(
            "Pattern 1: the `IF` holds `{}` (a colon, comma or pragma)",
            text(step, k)
        )));
    }
    // A statement of the block itself: one that lies directly in it and
    // that the structural pass reads as a block's intermediate statement
    // (`ELSE`, `ELSEIF`, also a `WHEN` or `CATCH` standing there).
    let own = |k: &usize| blocks.innermost(*k) == Some((f, d));
    if let Some(k) = (f + 1..d)
        .filter(own)
        .find(|&k| step.block_role(k) == Some(Role::Intermediate))
    {
        return Err(fail(format!(
            "Pattern 1: `{}` belongs to the block",
            text(step, step.statements[k].start)
        )));
    }
    // Condition 2.
    let b = d - f - 1;
    if b < MIN_STATEMENTS || 2 * b < a {
        return Err(fail(format!(
            "Pattern 2: the block holds {b} statements, fewer than {MIN_STATEMENTS} or than half of {a}"
        )));
    }
    // Condition 3.
    if let Some(w) = (f + 1..d)
        .filter(own)
        .filter_map(|k| blocks.lead(k))
        .find(|w| EXCEPTIONAL.contains(&w.as_str()))
    {
        return Err(fail(format!(
            "Pattern 3: `{w}` stands in the block (exceptional logic)"
        )));
    }
    // Condition 4.
    let n = negation(step, fr.start + 1..fr.end - 1).ok_or_else(|| {
        fail("Pattern 4: the condition has no negation (one data object, line 1)")
    })?;
    // Condition 5.
    let period = fr.end - 1;
    if let Some(k) = fr.clone().find(|&k| {
        (k != fr.start && has_leading_comment(step, k))
            || (k != period && has_trailing_comment(step, k))
    }) {
        return Err(fail(format!(
            "Pattern 5: a comment is attached to `{}` inside the `IF`",
            text(step, k)
        )));
    }
    if let Some(k) = dr
        .clone()
        .find(|&k| has_trailing_comment(step, k) || (k != dr.start && has_leading_comment(step, k)))
    {
        return Err(fail(format!(
            "Pattern 5: a comment is attached to `{}` of the `ENDIF` other than in front of it",
            text(step, k)
        )));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::{Blocks, qualifies};
    use crate::Step;

    /// Why the first `IF` block of `src` does not qualify in a loop of `a`
    /// statements; `None` when it does.
    fn why(src: &str, a: usize) -> Option<String> {
        let step = Step::new(src.to_string()).unwrap();
        let blocks = Blocks::of(&step).unwrap();
        let f = (0..step.statements.len())
            .find(|&s| blocks.lead(s).as_deref() == Some("IF"))
            .unwrap();
        let d = blocks.closer(f).unwrap();
        qualifies(&step, &blocks, f, d, a).err().map(|v| v.message)
    }

    fn body() -> String {
        (1..=8).map(|i| format!("  x{i} = {i}.\n")).collect()
    }

    #[test]
    fn rejects_what_the_generic_checks_reject_first() {
        // `ELSE` and `ELSEIF` of the block (F.6 rejects the unit first), an
        // end-of-line comment behind `ENDIF` and a comment inside it (F.4
        // rejects the removal first).
        let b = body();
        for (src, reason) in [
            (
                format!("IF a = 1.\n{b}ELSE.\n  y = 1.\nENDIF.\n"),
                "Pattern 1",
            ),
            (
                format!("IF a = 1.\n{b}ELSEIF b = 1.\nENDIF.\n"),
                "Pattern 1",
            ),
            (format!("IF a = 1.\n{b}ENDIF. \" end\n"), "Pattern 5"),
            (format!("IF a = 1.\n{b}ENDIF\n\" in\n.\n"), "Pattern 5"),
        ] {
            let message = why(&src, 10).unwrap_or_default();
            assert!(message.starts_with(reason), "{src}: {message}");
        }
        // Any other statement of the block itself that stands in it.
        for w in ["WHEN 2.", "CATCH cx_root.", "CLEANUP."] {
            let src = format!("IF a = 1.\n{b}{w}\nENDIF.\n");
            let message = why(&src, 10).unwrap_or_default();
            assert!(message.starts_with("Pattern 1"), "{src}: {message}");
        }
        // An `ELSE` of a nested block is not the block's own.
        let nested = format!("IF a = 1.\n{b}  IF c = 1.\n  ELSE.\n  ENDIF.\nENDIF.\n");
        assert_eq!(why(&nested, 12), None);
    }
}
