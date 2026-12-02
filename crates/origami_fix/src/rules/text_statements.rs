//! What ABAP-FIX-040 and ABAP-FIX-041 share (docs/REWRITES.md): the operand
//! V of the statement, the comments they allow, and condition 4 and 5, which
//! ask E5 about the procedure the statement lies in.

use super::blocks::Blocks;
use super::e5::{Kind, Locals, Ty};
use super::shared::tail_start;
use super::terms::Terms;
use origami_abap::kinds::*;
use std::ops::Range;

/// Conditions 1 and 2, up to the operand: the statement has no colon and no
/// comma, and its second token V is one `WORD` that is a name without `-`
/// and `+`, no field symbol, not glued to the keyword and followed by no
/// glued `(`, `[` or selector. Returns V.
pub fn operand(terms: &Terms, stmt: &Range<usize>) -> Option<usize> {
    if stmt.clone().any(|i| matches!(terms.kind(i), COLON | COMMA)) {
        return None;
    }
    let v = stmt.start + 1;
    let next = v + 1;
    (next < stmt.end
        && terms.is_name(v)
        && !terms.text(v).contains(['-', '+'])
        && !terms.text(v).starts_with('<')
        && !terms.glued(v)
        && !(terms.glued(next) && matches!(terms.kind(next), LPAREN | LBRACKET | SELECTOR)))
    .then_some(v)
}

/// The end of the part of the statement the rule rewrites, `end`, is the
/// token in front of the tail: it must be the tail, and no `PRAGMA` and no
/// comment may be attached to the tokens from the keyword to the token in
/// front of the tail, except comments that lead the keyword (condition 3).
pub fn plain_up_to_tail(terms: &Terms, stmt: &Range<usize>, end: usize) -> bool {
    end == tail_start(terms, stmt)
        && (stmt.start..end).all(|i| {
            terms.kind(i) != PRAGMA
                && !terms.has_trailing_comment(i)
                && (i == stmt.start || !terms.has_leading_comment(i))
        })
}

/// Conditions 4 and 5 for the statement `k` with the operand V: the type
/// of the entry V resolves to, when the statement lies in a procedure whose
/// entry is a variable, static or parameter of the type `string` or `c`
/// (for a parameter also `csequence`), and, in a method, the class does not
/// have a component named `word`.
pub fn operand_type(
    locals: &Locals,
    blocks: &Blocks,
    terms: &Terms,
    k: usize,
    v: usize,
    word: &'static str,
) -> Option<Ty> {
    let procedure = blocks.procedure(k)?;
    if blocks.lead(procedure) == Some("METHOD") && !locals.class_allows(procedure, word) {
        return None;
    }
    let p = locals.procedure(procedure);
    let e = p.resolve(terms.text(v), k)?;
    let ok = matches!(
        (e.kind, e.ty),
        (
            Kind::Variable | Kind::Static | Kind::Parameter,
            Ty::String | Ty::C
        ) | (Kind::Parameter, Ty::Csequence)
    );
    ok.then_some(e.ty)
}
