//! ABAP-FIX-010: `NEW` instead of `CREATE OBJECT`.

use super::context::{Blocks, min_release, names_variable, variable_name, verbatim_has_word};
use super::terms::{
    Statement, fail, free, glued, has_trailing_comment, kind, name, output_kind, tail, text,
};
use crate::{Edit, Item, Release, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, LPAREN, PERIOD, RPAREN, WORD};
use origami_syntax::TokenIndex;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit.anchor.0 as usize;
    let st = Statement::of(step, c).ok_or_else(|| fail("the anchor is in no statement"))?;
    let range = st.range();
    let period = st.period();

    min_release(t, Release::new(7, 40))?;
    // Pattern 1.
    if c != range.start
        || st.keyword().as_deref() != Some("CREATE")
        || c + 1 >= period
        || !free(step, c + 1, &["OBJECT"])
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `CREATE` in keyword position followed by `OBJECT`",
            text(step, c)
        )));
    }
    // Pattern 2.
    if range
        .clone()
        .any(|k| matches!(kind(step, k), COLON | COMMA))
    {
        return Err(fail("Pattern 2: the statement has a colon or a comma"));
    }
    // Pattern 3.
    let o = c + 2;
    let unglued_after = |k: usize| kind(step, k + 1) == PERIOD || !glued(step, k + 1);
    if o >= period
        || !name(step, o)
        || glued(step, o)
        || text(step, o).starts_with('<')
        || text(step, o).contains('-')
        || text(step, o).contains('+')
        || !unglued_after(o)
    {
        return Err(fail(format!(
            "Pattern 3: the target `{}` is no single unglued name without `<`, `-` and `+`",
            text(step, o)
        )));
    }
    // Pattern 4: optionally `TYPE K`, optionally `EXPORTING P`, the tail.
    let z = tail(step, period);
    let mut k = o + 1;
    let class = if k < z && free(step, k, &["TYPE"]) {
        let class = k + 1;
        if class >= z || kind(step, class) != WORD || !unglued_after(class) {
            return Err(fail(format!(
                "Pattern 4: `{}` after `TYPE` is no class name followed by a blank",
                text(step, class)
            )));
        }
        k = class + 1;
        Some(class)
    } else {
        None
    };
    let exporting = (k < z && free(step, k, &["EXPORTING"])).then_some(k);
    if let Some(x) = exporting {
        let p = x + 1;
        if p + 1 >= z || kind(step, p) != WORD || !free(step, p + 1, &["="]) {
            return Err(fail(
                "Pattern 4: the parameters after `EXPORTING` do not start with a word and `=`",
            ));
        }
        if let Some((k, _)) = st
            .walk(p, z)
            .into_iter()
            .find(|&(k, d)| d == 0 && free(step, k, &["EXCEPTIONS"]))
        {
            return Err(fail(format!(
                "Pattern 4: the parameters hold `EXCEPTIONS` at {k}"
            )));
        }
        k = z;
    }
    if k != z {
        return Err(fail(format!(
            "Pattern 4: `{}` stands where `TYPE`, `EXPORTING` or the end of the statement belongs",
            text(step, k)
        )));
    }
    // Pattern 5.
    if let Some(k) = [Some(c), Some(c + 1), class, exporting]
        .into_iter()
        .flatten()
        .find(|&k| has_trailing_comment(step, k))
    {
        return Err(fail(format!(
            "Pattern 5: `{}` has an end-of-line comment",
            text(step, k)
        )));
    }
    // Pattern 6.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let blocks = Blocks::of(step)?;
    let (opener, _) = blocks
        .procedure(s)
        .ok_or_else(|| fail("Pattern 6: the statement lies in no procedure"))?;
    let target = text(step, o);
    let declared = blocks.local(opener, s, target).ok_or_else(|| {
        fail(format!(
            "Pattern 6: `{target}` is no local variable of the procedure"
        ))
    })?;
    // Pattern 7.
    if let Some(w) = blocks.inside(
        s,
        &["LOOP", "DO", "WHILE", "SELECT", "WITH", "PROVIDE", "TRY"],
    ) {
        return Err(fail(format!(
            "Pattern 7: the statement lies in a block opened by `{w}`"
        )));
    }
    // Pattern 8.
    let var = variable_name(target);
    let names = |k: usize| kind(step, k) == WORD && names_variable(text(step, k), var);
    let before = step.statements[opener + 1].start..range.start;
    if let Some(k) = (o + 1..period)
        .chain(before.filter(|&k| k != declared))
        .find(|&k| names(k))
    {
        return Err(fail(format!(
            "Pattern 8: `{}` names the target outside its declaration",
            text(step, k)
        )));
    }
    if verbatim_has_word(step, target) {
        return Err(fail(format!(
            "Pattern 8: a verbatim token of the file contains `{target}`"
        )));
    }
    // Pattern 9.
    if let Some(k) = (opener + 1..s).find(|&k| {
        let r = &step.statements[k];
        blocks.lead(k).as_deref() == Some("ASSIGN")
            && r.clone()
                .any(|i| kind(step, i) == LPAREN && !glued(step, i))
    }) {
        return Err(fail(format!(
            "Pattern 9: a dynamic `ASSIGN` stands in front of the statement, at token {}",
            step.statements[k].start
        )));
    }

    // The report: `O = NEW K|#( P )`.
    let keep = |k: usize, glued: bool| Item::Kept {
        token: TokenIndex(k as u32),
        glued,
    };
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut after = vec![keep(o, glued(step, c)), new("=", false), new("NEW", false)];
    after.push(match class {
        Some(class) => keep(class, false),
        None => new("#", false),
    });
    let paren = after.len();
    after.push(new("(", true));
    let p = exporting.map_or(z..z, |x| x + 1..z);
    after.extend(p.clone().map(|k| keep(k, k != p.start && glued(step, k))));
    after.push(new(")", false));
    let end = if exporting.is_some() {
        z
    } else {
        class.unwrap_or(o) + 1
    };
    if edit.range != (c..end) || edit.with != after {
        return Err(fail(format!(
            "`CREATE OBJECT` must become `O = NEW …( … )`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    let mut kinds = vec![
        (1, WORD),
        (2, WORD),
        (paren, LPAREN),
        (after.len() - 1, RPAREN),
    ];
    if class.is_none() {
        kinds.push((3, WORD));
    }
    for (k, want) in kinds {
        if output_kind(t, edit, k)? != want {
            return Err(fail(format!(
                "the new token at {k} has another kind in the output"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly_at;
    use crate::{Edit, Item, Release, Step};
    use origami_syntax::TokenIndex;

    /// `CREATE OBJECT lo [TYPE K] [EXPORTING P].` in a method as `lo = NEW
    /// K|#( P )`, checked directly at 7.58.
    fn create(body: &str) -> String {
        let src = format!("METHOD m.\nDATA lo TYPE REF TO lcl.\n{body}ENDMETHOD.\n");
        let edits = |step: &Step| {
            let word = |i: usize| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase();
            let c = (0..).find(|&i| word(i) == "CREATE").unwrap();
            let z = (c..).find(|&i| word(i) == ".").unwrap();
            let keep = |i: usize, glued: bool| Item::Kept {
                token: TokenIndex(i as u32),
                glued,
            };
            let new = |t: &str, glued: bool| Item::New {
                text: t.into(),
                glued,
            };
            let mut k = c + 3;
            let mut with = vec![keep(c + 2, false), new("=", false), new("NEW", false)];
            if word(k) == "TYPE" {
                with.push(keep(k + 1, false));
                k += 2;
            } else {
                with.push(new("#", false));
            }
            with.push(new("(", true));
            if word(k) == "EXPORTING" {
                with.extend((k + 1..z).map(|i| keep(i, i != k + 1 && step.tokens()[i].glued)));
                k = z;
            }
            with.push(new(")", false));
            vec![Edit {
                rule: "ABAP-FIX-010",
                anchor: TokenIndex(c as u32),
                range: c..k,
                with,
            }]
        };
        check_directly_at(&src, Some(Release::new(7, 58)), edits, super::check)
            .unwrap_err()
            .message
    }

    /// The generic checks reject these inputs first (F.4: a comment would
    /// leave the statement; F.2: a glued `(` after a comment), so the
    /// pipeline never asks the check; asked directly, it must reject them
    /// too.
    #[test]
    fn rejects_comments_the_edit_cannot_place() {
        for body in [
            "CREATE \" c\n  OBJECT lo.\n",
            "CREATE OBJECT \" c\n  lo.\n",
            "CREATE OBJECT lo TYPE lcl \" c\n  EXPORTING a = 1.\n",
            "CREATE OBJECT lo TYPE lcl \" c\n  .\n",
            "CREATE OBJECT lo EXPORTING \" c\n  a = 1.\n",
        ] {
            let message = create(body);
            assert!(message.starts_with("Pattern 5"), "{body}: {message}");
        }
    }
}
