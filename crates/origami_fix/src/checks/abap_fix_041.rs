//! ABAP-FIX-041: `to_upper( )`, `to_lower( )` and `translate( )` instead
//! of `TRANSLATE`.

use super::abap_fix_040::{Want, class_without, operand, quiet, sequence, typed};
use super::context::min_release;
use super::e5::Type;
use super::terms::{fail, free, glued, kind, text};
use crate::{Edit, Release, Transition, Violation};
use origami_abap::kinds::{CHAR_LITERAL, LPAREN, STRING_LITERAL};

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    min_release(t, Release::new(7, 2))?;
    let step = t.before;
    let op = operand(step, edit, "TRANSLATE")?;
    // Pattern 2: the case form or the mask form, then the tail.
    let after = op.v + 1;
    let form = match op.z - after {
        3 if free(step, after, &["TO"])
            && free(step, after + 1, &["UPPER", "LOWER"])
            && free(step, after + 2, &["CASE"]) =>
        {
            if free(step, after + 1, &["UPPER"]) {
                Form::Case("to_upper")
            } else {
                Form::Case("to_lower")
            }
        }
        2 if free(step, after, &["USING"])
            && matches!(kind(step, after + 1), CHAR_LITERAL | STRING_LITERAL)
            && !(kind(step, after + 2) == LPAREN && glued(step, after + 2)) =>
        {
            Form::Mask(after + 1)
        }
        _ => {
            return Err(fail(format!(
                "Pattern 2: `{}` follows the operand instead of `TO UPPER CASE`, `TO LOWER CASE` or `USING` and one literal",
                text(step, after.min(op.z))
            )));
        }
    };
    quiet(step, &op)?;
    let ty = typed(step, &op)?;
    let v = text(step, op.v).to_string();
    let mut want = vec![Want::Kept(op.v, glued(step, op.k)), Want::Word("=")];
    match form {
        Form::Case(function) => {
            class_without(step, &op, function)?;
            want.extend([Want::Word(function), Want::Open, Want::Text(v)]);
        }
        Form::Mask(m) => {
            class_without(step, &op, "translate")?;
            let (from, to) = pairs(text(step, m), ty)?;
            want.extend([
                Want::Word("translate"),
                Want::Open,
                Want::Word("val"),
                Want::Word("="),
                Want::Text(v),
                Want::Word("from"),
                Want::Word("="),
                Want::Literal(literal(&from)),
                Want::Word("to"),
                Want::Word("="),
                Want::Literal(literal(&to)),
            ]);
        }
    }
    want.push(Want::Close);
    sequence(t, edit, &op, &want)
}

/// The two forms of condition 2.
enum Form {
    /// `TO UPPER CASE` or `TO LOWER CASE`, with the function it becomes.
    Case(&'static str),
    /// `USING` and the mask at this token.
    Mask(usize),
}

/// Condition 6: the mask m read from the literal `mask` (its delimiters
/// removed, each pair of delimiters inside read as one), its pairs, and
/// the first and the second characters of the pairs in their order.
fn pairs(mask: &str, ty: Type) -> Result<(String, String), Violation> {
    let q = &mask[..1];
    let m = mask[1..mask.len() - 1].replace(&q.repeat(2), q);
    let chars: Vec<char> = m.chars().collect();
    // Reading: ABAP counts characters in UTF-16 code units; a character
    // outside the BMP would be two of them, so the pairs would differ.
    if chars.iter().any(|c| c.len_utf16() != 1) {
        return Err(fail(
            "Pattern 6: the mask holds a character outside the Basic Multilingual Plane",
        ));
    }
    if chars.len() < 2 {
        return Err(fail("Pattern 6: the mask has fewer than two characters"));
    }
    let (mut from, mut to) = (String::new(), String::new());
    for pair in chars.as_chunks::<2>().0 {
        if from.contains(pair[0]) {
            return Err(fail(format!(
                "Pattern 6: `{}` is the first character of two pairs",
                pair[0]
            )));
        }
        if pair[0] == ' ' && ty != Type::String {
            return Err(fail(
                "Pattern 6: a pair replaces a blank in an operand that is no `string`",
            ));
        }
        from.push(pair[0]);
        to.push(pair[1]);
    }
    Ok((from, to))
}

/// A string literal of `s`, each backquote written twice.
fn literal(s: &str) -> String {
    format!("`{}`", s.replace('`', "``"))
}
