//! ABAP-FIX-040: `condense( )` instead of `CONDENSE` for a text of known
//! type. The parts ABAP-FIX-041 shares (the operand, conditions 3 to 5,
//! the comparison of the sequence) are here too.

use super::context::min_release;
use super::e5::{self, Kind, Type};
use super::terms::{
    Statement, fail, free, glued, has_leading_comment, has_trailing_comment, kind, name,
    output_kind, tail, text,
};
use crate::{Edit, Item, Release, Step, Transition, Violation};
use origami_abap::kinds::{
    COLON, COMMA, LBRACKET, LPAREN, PRAGMA, RPAREN, SELECTOR, STRING_LITERAL, WORD,
};

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    min_release(t, Release::new(7, 2))?;
    let step = t.before;
    let op = operand(step, edit, "CONDENSE")?;
    // Pattern 2: optionally `NO-GAPS`, then the tail.
    let no_gaps = match op.z - (op.v + 1) {
        0 => false,
        1 if free(step, op.v + 1, &["NO-GAPS"]) => true,
        _ => {
            return Err(fail(format!(
                "Pattern 2: `{}` follows the operand instead of `NO-GAPS` or the end of the statement",
                text(step, op.v + 1)
            )));
        }
    };
    quiet(step, &op)?;
    typed(step, &op)?;
    class_without(step, &op, "condense")?;

    let v = text(step, op.v).to_string();
    let mut want = vec![
        Want::Kept(op.v, glued(step, op.k)),
        Want::Word("="),
        Want::Word("condense"),
        Want::Open,
    ];
    if no_gaps {
        want.extend([
            Want::Word("val"),
            Want::Word("="),
            Want::Text(v),
            Want::Word("from"),
            Want::Word("="),
            Want::Literal("` `".into()),
            Want::Word("to"),
            Want::Word("="),
            Want::Literal("``".into()),
        ]);
    } else {
        want.push(Want::Text(v));
    }
    want.push(Want::Close);
    sequence(t, edit, &op, &want)
}

/// The statement of a `CONDENSE` or `TRANSLATE`: its first token K, the
/// operand V after it, and the first token of its tail.
pub(super) struct Operand {
    pub k: usize,
    pub v: usize,
    /// The first token of the tail (the period without one).
    pub z: usize,
    /// The statement of K.
    pub s: usize,
}

/// Condition 1 with `keyword` and the operand of condition 2: K is the
/// anchor, the statement's first token, the `WORD` `keyword` in keyword
/// position; the statement holds no colon and no comma; V, the token after
/// K, is one `WORD` that is a name without `-` and `+`, not glued to K and
/// followed by no glued `(`, `[` or selector, and stands in front of the
/// tail.
pub(super) fn operand(step: &Step, edit: &Edit, keyword: &str) -> Result<Operand, Violation> {
    let k = edit.anchor.0 as usize;
    let st = Statement::of(step, k).ok_or_else(|| fail("the anchor is in no statement"))?;
    let r = st.range();
    if k != r.start || st.keyword().as_deref() != Some(keyword) {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the statement's first token `{keyword}` in keyword position",
            text(step, k)
        )));
    }
    if r.clone().any(|i| matches!(kind(step, i), COLON | COMMA)) {
        return Err(fail("Pattern 1: the statement holds a colon or a comma"));
    }
    let z = tail(step, st.period());
    let v = k + 1;
    let word = text(step, v);
    // Reading: a name that starts with `<` (a field symbol) is no operand
    // of condition 2 either.
    if v >= z
        || kind(step, v) != WORD
        || !name(step, v)
        || word.contains(['-', '+'])
        || word.starts_with('<')
        || glued(step, v)
    {
        return Err(fail(format!(
            "Pattern 2: `{word}` is no name without `-` and `+`, not glued to `{keyword}`"
        )));
    }
    if v + 1 < step.tokens().len()
        && glued(step, v + 1)
        && matches!(kind(step, v + 1), LPAREN | LBRACKET | SELECTOR)
    {
        return Err(fail(format!(
            "Pattern 2: a glued `{}` follows `{word}`",
            text(step, v + 1)
        )));
    }
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    Ok(Operand { k, v, z, s })
}

/// Condition 3: no pragma from K to the token in front of the tail, and no
/// comment attached to these tokens except comments that lead K.
pub(super) fn quiet(step: &Step, op: &Operand) -> Result<(), Violation> {
    if let Some(i) = (op.k..op.z).find(|&i| kind(step, i) == PRAGMA) {
        return Err(fail(format!(
            "Pattern 3: the pragma `{}` stands in the statement",
            text(step, i)
        )));
    }
    if let Some(i) = (op.k..op.z)
        .find(|&i| has_trailing_comment(step, i) || (i != op.k && has_leading_comment(step, i)))
    {
        return Err(fail(format!(
            "Pattern 3: a comment is attached to `{}`",
            text(step, i)
        )));
    }
    Ok(())
}

/// Condition 4: the statement lies in a procedure P, and V's name resolves
/// in it (E5) to a variable, static or parameter of type `string` or `c`,
/// or a parameter of type `csequence`. Returns the entry's type.
pub(super) fn typed(step: &Step, op: &Operand) -> Result<Type, Violation> {
    let file = e5::file(step);
    let o = file
        .procedure_of(op.s)
        .ok_or_else(|| fail("Pattern 4: the statement lies in no procedure"))?;
    let p = file.procedure(step, o);
    let v = text(step, op.v);
    let e = p.resolve(v, op.s).ok_or_else(|| {
        fail(format!(
            "Pattern 4: `{v}` resolves to no entry of the procedure (E5)"
        ))
    })?;
    let ok = matches!(
        (e.kind, e.ty),
        (
            Kind::Variable | Kind::Static | Kind::Parameter,
            Type::String | Type::C
        ) | (Kind::Parameter, Type::Csequence)
    );
    if !ok {
        return Err(fail(format!(
            "Pattern 4: `{v}` is an entry of kind {:?} and type {:?}",
            e.kind, e.ty
        )));
    }
    Ok(e.ty)
}

/// Condition 5 for a method: it lies in the block of `CLASS c
/// IMPLEMENTATION`, the file has a `CLASS c DEFINITION` that opens a
/// block, no such statement holds the free word `INHERITING`, and no token
/// of their blocks is the `WORD` `word`.
pub(super) fn class_without(step: &Step, op: &Operand, word: &str) -> Result<(), Violation> {
    let file = e5::file(step);
    let Some(o) = file.procedure_of(op.s) else {
        return Err(fail("Pattern 4: the statement lies in no procedure"));
    };
    let p = file.procedure(step, o);
    if p.lead != "METHOD" {
        return Ok(());
    }
    let Some((_, c)) = &p.class else {
        return Err(fail(
            "Pattern 5: the method lies in no block of `CLASS c IMPLEMENTATION`",
        ));
    };
    let facts = file.class(step, c);
    if !facts.block {
        return Err(fail(format!(
            "Pattern 5: the file has no `CLASS {c} DEFINITION` that opens a block"
        )));
    }
    if facts.inherits {
        return Err(fail(format!("Pattern 5: the class `{c}` inherits")));
    }
    if facts.has_word(word) {
        return Err(fail(format!(
            "Pattern 5: a token of the definition of `{c}` is `{word}`"
        )));
    }
    Ok(())
}

/// One item the sequence must hold.
pub(super) enum Want {
    /// V, kept, with this `glued` flag.
    Kept(usize, bool),
    /// A new `WORD`, not glued, any letter case.
    Word(&'static str),
    /// A new `WORD` with this text (V's), not glued, any letter case.
    Text(String),
    /// A new `(`, glued.
    Open,
    /// A new `)`, not glued.
    Close,
    /// A new string literal, not glued, byte for byte.
    Literal(String),
}

/// The range runs from K to the token in front of the tail, and the
/// sequence is `want`, item for item, each new token lexing in the output
/// as the kind it is meant as.
pub(super) fn sequence(
    t: &Transition,
    edit: &Edit,
    op: &Operand,
    want: &[Want],
) -> Result<(), Violation> {
    if edit.range != (op.k..op.z) {
        return Err(fail(format!(
            "the edit must name the tokens {:?} from the keyword to the tail, it names {:?}",
            op.k..op.z,
            edit.range
        )));
    }
    if edit.with.len() != want.len() {
        return Err(fail(format!(
            "the sequence has {} items instead of {}: {:?}",
            edit.with.len(),
            want.len(),
            edit.with
        )));
    }
    for (i, (item, w)) in edit.with.iter().zip(want).enumerate() {
        let new = |x: &str, g: bool, ci: bool| {
            matches!(item, Item::New { text, glued }
                if *glued == g && (if ci { text.eq_ignore_ascii_case(x) } else { text == x }))
        };
        let (ok, lexed) = match w {
            Want::Kept(v, g) => (
                matches!(item, Item::Kept { token, glued } if token.0 as usize == *v && glued == g),
                None,
            ),
            Want::Word(x) => (new(x, false, true), Some(WORD)),
            Want::Text(x) => (new(x, false, true), Some(WORD)),
            Want::Open => (new("(", true, false), Some(LPAREN)),
            Want::Close => (new(")", false, false), Some(RPAREN)),
            Want::Literal(x) => (new(x, false, false), Some(STRING_LITERAL)),
        };
        if !ok {
            return Err(fail(format!(
                "item {i} of the sequence is {item:?}, not the one the rewrite writes"
            )));
        }
        if let Some(want) = lexed
            && output_kind(t, edit, i)? != want
        {
            return Err(fail(format!(
                "the new token at item {i} lexes as another kind in the output"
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

    /// The `CONDENSE` statement's edit as the specification writes it, the
    /// operand at `CONDENSE` + 1, without `NO-GAPS` handling.
    fn edit(step: &Step) -> Vec<Edit> {
        let r = step
            .statements
            .iter()
            .find(|r| (r.start..r.end).any(|k| step.token_text(TokenIndex(k as u32)) == "CONDENSE"))
            .unwrap();
        let k = r
            .clone()
            .find(|&k| step.token_text(TokenIndex(k as u32)) == "CONDENSE")
            .unwrap();
        let v = step.token_text(TokenIndex(k as u32 + 1));
        let new = |t: &str, glued: bool| Item::New {
            text: t.into(),
            glued,
        };
        vec![Edit {
            rule: "ABAP-FIX-040",
            anchor: TokenIndex(k as u32),
            range: k..r.end - 1,
            with: vec![
                Item::Kept {
                    token: TokenIndex(k as u32 + 1),
                    glued: false,
                },
                new("=", false),
                new("condense", false),
                new("(", true),
                new(v, false),
                new(")", false),
            ],
        }]
    }

    /// Inputs the generic checks reject first (F.4), so the pipeline never
    /// asks the check; asked directly, it must reject them too.
    #[test]
    fn rejects_what_the_generic_checks_reject_first() {
        let form = |body: &str| format!("FORM f.\nDATA lv TYPE string.\n{body}ENDFORM.\n");
        for (body, pattern) in [
            // A comment trailing `CONDENSE` would leave its statement.
            ("CONDENSE \" c\n  lv.\n", "Pattern 3"),
            // A pragma that is no tail would be removed.
            ("CONDENSE lv ##P NO-GAPS.\n", "Pattern 2"),
            ("CONDENSE lv ##P.\n", ""),
        ] {
            let result =
                check_directly_at(&form(body), Some(Release::new(7, 58)), edit, super::check);
            match pattern {
                "" => assert!(result.is_err(), "{body}: the tail is not in the range"),
                _ => {
                    let message = result.unwrap_err().message;
                    assert!(message.starts_with(pattern), "{body}: {message}");
                }
            }
        }
    }
}
