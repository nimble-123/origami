//! ABAP-FIX-024: no `CLEAR` of a local variable at the start of a
//! procedure.

use super::context::{Blocks, names_variable};
use super::terms::{
    Statement, fail, free, has_leading_comment, has_trailing_comment, kind, name, text,
};
use crate::{Edit, Step, Transition, Violation};
use origami_abap::kinds::{COLON, PRAGMA, WORD};
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;
use std::ops::Range;

/// The lead words that may stand in front of S in its procedure.
const IN_FRONT: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "CLEAR",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = step.statements[s].clone();
    let st = Statement::of(step, range.start).ok_or_else(|| fail("the statement is missing"))?;
    let c = range.start;

    // Pattern 1.
    if st.keyword().as_deref() != Some("CLEAR") {
        return Err(fail(
            "Pattern 1: the first token is not `CLEAR` in keyword position",
        ));
    }
    let colons: Vec<usize> = range.clone().filter(|&k| kind(step, k) == COLON).collect();
    let from = match colons[..] {
        [] => c + 1,
        [k] if k == c + 1 => c + 2,
        _ => {
            return Err(fail(
                "Pattern 1: a colon that does not directly follow `CLEAR`, or two colons",
            ));
        }
    };
    let elements = st.split(from);
    if elements.iter().any(|(r, _)| r.is_empty()) {
        return Err(fail("Pattern 1: an element is empty"));
    }
    if let Some(k) = range.clone().find(|&k| kind(step, k) == PRAGMA) {
        return Err(fail(format!(
            "Pattern 1: the statement holds the pragma `{}`",
            text(step, k)
        )));
    }
    // Pattern 2.
    let blocks = Blocks::of(step)?;
    let (o, _) = blocks
        .procedure(s)
        .ok_or_else(|| fail("Pattern 2: the statement lies in no procedure"))?;
    if let Some(k) = (o + 1..s).find(|&k| {
        !blocks
            .lead(k)
            .is_some_and(|w| IN_FRONT.contains(&w.as_str()))
    }) {
        return Err(fail(format!(
            "Pattern 2: the statement at `{}` in front of it is no declaration and no `CLEAR`",
            text(step, step.statements[k].start)
        )));
    }
    // Patterns 3 and 4.
    let reasons: Vec<Result<(), String>> = elements
        .iter()
        .map(|(r, _)| needless(step, &blocks, o, s, r))
        .collect();
    let needless: Vec<bool> = reasons.iter().map(Result::is_ok).collect();
    if !needless.contains(&true) {
        let why: Vec<String> = reasons.into_iter().filter_map(Result::err).collect();
        return Err(fail(format!(
            "Pattern 4: no element is needless (Pattern 3: {})",
            why.join("; ")
        )));
    }

    // Pattern 5 and the report.
    if needless.iter().all(|&n| n) {
        if let Some(k) = range
            .clone()
            .find(|&k| has_trailing_comment(step, k) || (k != c && has_leading_comment(step, k)))
        {
            return Err(fail(format!(
                "Pattern 5: a comment is attached to `{}` other than in front of `CLEAR`",
                text(step, k)
            )));
        }
        if has_leading_comment(step, c) && range.end >= step.tokens().len() {
            return Err(fail(
                "Pattern 5: comments lead `CLEAR` and no token of the file stands after the statement",
            ));
        }
        if edit.anchor.0 as usize != c || edit.range != range || !edit.with.is_empty() {
            return Err(fail(format!(
                "every element is needless: the statement {range:?} must be removed from `CLEAR`, the edit at {} replaces {:?} by {:?}",
                edit.anchor.0, edit.range, edit.with
            )));
        }
        if t.group(edit).is_none_or(|g| !g.is_empty()) {
            return Err(fail("the statement is not removed from the output"));
        }
        return Ok(());
    }
    let runs = runs(&elements, &needless);
    if let Some(k) = runs
        .iter()
        .flat_map(|(_, r)| r.clone())
        .find(|&k| has_leading_comment(step, k) || has_trailing_comment(step, k))
    {
        return Err(fail(format!(
            "Pattern 5: a comment is attached to `{}`, which would be removed",
            text(step, k)
        )));
    }
    let Some((_, run)) = runs.iter().find(|(a, _)| *a == edit.anchor.0 as usize) else {
        return Err(fail(format!(
            "the anchor `{}` is not the first word of a run of needless elements",
            text(step, edit.anchor.0 as usize)
        )));
    };
    if edit.range != *run || !edit.with.is_empty() {
        return Err(fail(format!(
            "the needless elements must be removed as {run:?}, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    // Every run is removed, and nothing else of the statement.
    if let Some(k) = range.clone().find(|&k| {
        let removed = runs.iter().any(|(_, r)| r.contains(&k));
        removed != t.after_index(TokenIndex(k as u32)).is_none()
    }) {
        return Err(fail(format!(
            "`{}` must {} the output",
            text(step, k),
            if runs.iter().any(|(_, r)| r.contains(&k)) {
                "be removed from"
            } else {
                "stay in"
            }
        )));
    }
    Ok(())
}

/// Pattern 3: element `r` is one `WORD` V, a name without `-` and `+` that
/// does not start with `<`, a local variable declared without a `VALUE`
/// other than `VALUE IS INITIAL`, no `CLEAR` in front of the statement names
/// V, and the next statement assigns to no component of V.
fn needless(
    step: &Step,
    blocks: &Blocks,
    o: usize,
    s: usize,
    r: &Range<usize>,
) -> Result<(), String> {
    let v = r.start;
    let word = text(step, v);
    if r.len() != 1 {
        return Err(format!("`{word}` starts an element of more than one token"));
    }
    if kind(step, v) != WORD
        || !name(step, v)
        || word.contains('-')
        || word.contains('+')
        || word.starts_with('<')
    {
        return Err(format!(
            "`{word}` is no name without `-` and `+` that does not start with `<`"
        ));
    }
    let declared = blocks.local_elements(o, s, word);
    if declared.is_empty() {
        return Err(format!("`{word}` is no local variable"));
    }
    if declared.iter().any(|e| has_value(step, e)) {
        return Err(format!("`{word}` is declared with `VALUE`"));
    }
    if let Some(k) = (o + 1..s)
        .filter(|&j| blocks.lead(j).as_deref() == Some("CLEAR"))
        .flat_map(|j| step.statements[j].clone())
        .find(|&k| kind(step, k) == WORD && names_variable(text(step, k), word))
    {
        return Err(format!(
            "`{}` in a `CLEAR` in front of the statement names `{word}`",
            text(step, k)
        ));
    }
    if assigns_component(step, s + 1, word) {
        return Err(format!(
            "the next statement assigns to a component of `{word}`"
        ));
    }
    Ok(())
}

/// A free `VALUE` in the chain element `e` other than in `VALUE IS
/// INITIAL`.
fn has_value(step: &Step, e: &Range<usize>) -> bool {
    e.clone().any(|k| {
        free(step, k, &["VALUE"])
            && !(k + 2 < e.end && free(step, k + 1, &["IS"]) && free(step, k + 2, &["INITIAL"]))
    })
}

/// Whether statement `n` starts (pragmas skipped) with a `WORD` in name
/// position whose text starts with `v` and `-`.
fn assigns_component(step: &Step, n: usize, v: &str) -> bool {
    let Some(r) = step.statements.get(n) else {
        return false;
    };
    let Some(p) = r.clone().find(|&k| kind(step, k) != PRAGMA) else {
        return false;
    };
    let prefix = format!("{}-", v.to_ascii_lowercase());
    kind(step, p) == WORD
        && !keyword_position(&step.text, step.tokens(), p, r.end - 1)
        && text(step, p).to_ascii_lowercase().starts_with(&prefix)
}

/// The runs of needless elements next to each other, not all of them: each
/// with its anchor (the first element's word) and the tokens it removes,
/// the elements with the comma after each, or, for a run that ends with the
/// last element, the elements with the comma in front of the run.
fn runs(
    elements: &[(Range<usize>, Option<usize>)],
    needless: &[bool],
) -> Vec<(usize, Range<usize>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < elements.len() {
        if !needless[i] {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < elements.len() && needless[j + 1] {
            j += 1;
        }
        let anchor = elements[i].0.start;
        let tokens = match elements[j].1 {
            Some(comma) => elements[i].0.start..comma + 1,
            // The last element; a run that is not all elements has one in
            // front of it, with its comma.
            None => {
                let comma = i
                    .checked_sub(1)
                    .and_then(|p| elements[p].1)
                    .unwrap_or(elements[i].0.start);
                comma..elements[j].0.end
            }
        };
        out.push((anchor, tokens));
        i = j + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use crate::{Edit, Step};
    use origami_syntax::TokenIndex;

    /// The statement starting with `CLEAR` removed. The generic checks
    /// reject these inputs first (F.4), so the pipeline never asks the
    /// check; asked directly, it must reject them too.
    fn removed(src: &str) -> String {
        let edits = move |step: &Step| {
            let r = step
                .statements
                .iter()
                .find(|r| step.token_text(TokenIndex(r.start as u32)) == "CLEAR")
                .unwrap()
                .clone();
            vec![Edit {
                rule: "ABAP-FIX-024",
                anchor: TokenIndex(r.start as u32),
                range: r,
                with: Vec::new(),
            }]
        };
        check_directly(src, edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_comments_the_generic_checks_reject_first() {
        let method = |body: &str| format!("METHOD m.\n  DATA lv_count TYPE i.\n{body}ENDMETHOD.\n");
        let cases = [
            "  CLEAR lv_count. \" reset\n",
            "  CLEAR \" reset\n    lv_count.\n",
            "  CLEAR:\n    \" reset\n    lv_count.\n",
        ];
        for body in cases {
            let src = method(body);
            let message = removed(&src);
            assert!(message.starts_with("Pattern 5"), "{src}: {message}");
        }
        // A pragma: the generic check rejects the removal first (F.4).
        let src = method("  CLEAR lv_count ##NEEDED.\n");
        let message = removed(&src);
        assert!(message.starts_with("Pattern 1"), "{src}: {message}");
    }
}
