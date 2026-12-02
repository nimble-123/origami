//! ABAP-FIX-042: no `me->` where no local name hides the member.

use super::e5;
use super::terms::{Statement, fail, free, glued, kind, lead_word, text, word_in};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{PRAGMA, SELECTOR, WORD};

/// The free words that may stand in front of M (condition 4).
const OPERATORS: &[&str] = &[
    "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE", "?=",
    "+=", "-=", "*=", "/=", "&&=",
];

/// The first words of the statements condition 5 leaves.
const LEFT: &[&str] = &[
    "SELECT", "WITH", "OPEN", "FETCH", "UPDATE", "INSERT", "MODIFY", "DELETE", "LOOP", "READ",
];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let m = edit.anchor.0 as usize;
    let st = Statement::of(step, m).ok_or_else(|| fail("the anchor is in no statement"))?;
    let r = st.range();

    // Pattern 1.
    let selector_in_front = m > r.start && glued(step, m) && kind(step, m - 1) == SELECTOR;
    if !word_in(step, m, &["ME"])
        || selector_in_front
        || m + 2 >= r.end
        || kind(step, m + 1) != SELECTOR
        || text(step, m + 1) != "->"
        || !glued(step, m + 1)
        || kind(step, m + 2) != WORD
        || !glued(step, m + 2)
    {
        return Err(fail(format!(
            "Pattern 1: `{}` is not the word `me` followed by a glued `->` and a glued word",
            text(step, m)
        )));
    }
    let n = m + 2;
    // Reading: N's name is cut at the first `+` as well as at the first
    // `-` (`me->mv_x+2(3)` names the member `mv_x`), as "Occurrences" cuts
    // a name.
    let member = text(step, n);
    let member = member.find(['-', '+']).map_or(member, |at| &member[..at]);

    // Pattern 2.
    let s = step
        .statement_of(edit.anchor)
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let file = e5::file(step);
    let o = file
        .procedure_of(s)
        .ok_or_else(|| fail("Pattern 2: the statement lies in no procedure"))?;
    let p = file.procedure(step, o);
    if p.lead != "METHOD" {
        return Err(fail(format!(
            "Pattern 2: the procedure is a `{}`, not a method",
            p.lead
        )));
    }
    if let Err(why) = &p.closed {
        return Err(fail(format!("Pattern 2: {why}")));
    }
    if let Err(why) = &p.signature {
        return Err(fail(format!("Pattern 2: the signature is unknown: {why}")));
    }

    // Pattern 3.
    if let Some(e) = p.named(member).next() {
        return Err(fail(format!(
            "Pattern 3: the method has an entry `{}` ({:?}) with the member's name",
            text(step, e.token),
            e.kind
        )));
    }

    // Pattern 4.
    let first = r.clone().find(|&k| kind(step, k) != PRAGMA);
    if first != Some(m) && !(m > r.start && free(step, m - 1, OPERATORS)) {
        return Err(fail(format!(
            "Pattern 4: `me` is not the statement's first token, and `{}` in front of it is no assignment or comparison operator",
            text(step, m - 1)
        )));
    }

    // Pattern 5. Reading: the lead word counts as well as the first token,
    // so a pragma in front of `SELECT` does not take the statement in.
    if let Some(k) = r
        .clone()
        .find(|&k| free(step, k, &["WHERE", "ON", "HAVING"]))
    {
        return Err(fail(format!(
            "Pattern 5: the statement holds `{}`",
            text(step, k)
        )));
    }
    for w in [st.keyword(), lead_word(step, &r)].into_iter().flatten() {
        if LEFT.contains(&w.as_str()) {
            return Err(fail(format!("Pattern 5: the statement starts with `{w}`")));
        }
    }

    // The report: `N` in the place of `me->N`, with `me`'s glue.
    let want = vec![Item::Kept {
        token: origami_syntax::TokenIndex(n as u32),
        glued: glued(step, m),
    }];
    if edit.range != (m..n + 1) || edit.with != want {
        return Err(fail(format!(
            "`me->N` must become `N` with the glue of `me`, the edit replaces {:?} by {:?}",
            edit.range, edit.with
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::e5::builds;
    use super::super::terms::{check_directly, check_directly_at};
    use crate::{Edit, Item, Release, Step};
    use origami_syntax::TokenIndex;
    use std::time::Instant;

    /// `body` in method `m` of a local class.
    fn class(body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING iv TYPE string.\nENDCLASS.\n\
             CLASS lcl IMPLEMENTATION.\n  METHOD m.\n    DATA lv TYPE string.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    /// The edit of every `me->` of the file.
    fn me(step: &Step) -> Vec<Edit> {
        (0..step.tokens().len())
            .filter(|&i| {
                step.token_text(TokenIndex(i as u32))
                    .eq_ignore_ascii_case("me")
            })
            .map(|i| Edit {
                rule: "ABAP-FIX-042",
                anchor: TokenIndex(i as u32),
                range: i..i + 3,
                with: vec![Item::Kept {
                    token: TokenIndex(i as u32 + 2),
                    glued: step.tokens()[i].glued,
                }],
            })
            .collect()
    }

    /// The edit of every `CONDENSE v.` of the file.
    fn condense(step: &Step) -> Vec<Edit> {
        let new = |t: &str, glued: bool| Item::New {
            text: t.into(),
            glued,
        };
        step.statements
            .iter()
            .filter(|r| step.token_text(TokenIndex(r.start as u32)) == "CONDENSE")
            .map(|r| {
                let k = r.start;
                let v = step.token_text(TokenIndex(k as u32 + 1));
                Edit {
                    rule: "ABAP-FIX-040",
                    anchor: TokenIndex(k as u32),
                    range: k..k + 2,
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
                }
            })
            .collect()
    }

    #[test]
    fn n_edits_in_one_procedure_build_e5_once() {
        // E5 is built once per step input and procedure, not once per edit
        // (docs/REWRITES.md, "Local declarations (E5)").
        let n = 400;
        let body: String = (0..n).map(|i| format!("    me->mv_{i} = lv.\n")).collect();
        let src = class(&body);
        assert_eq!(me(&Step::new(src.clone()).unwrap()).len(), n);
        let before = builds();
        let start = Instant::now();
        check_directly(&src, me, super::check).unwrap();
        let took = start.elapsed();
        assert_eq!(builds(), (before.0 + 1, before.1 + 1), "{n} edits");
        // A measurement for the record, not a bound that could flake.
        eprintln!("{n} edits of ABAP-FIX-042 in one method checked in {took:?}");

        // The same for ABAP-FIX-040 in a `FORM`.
        let body: String = (0..n).map(|_| "CONDENSE lv.\n").collect();
        let src = format!("FORM f.\nDATA lv TYPE string.\n{body}ENDFORM.\n");
        let before = builds();
        check_directly_at(
            &src,
            Some(Release::new(7, 58)),
            condense,
            super::super::abap_fix_040::check,
        )
        .unwrap();
        assert_eq!(builds(), (before.0 + 1, before.1 + 1), "{n} edits");
    }
}
