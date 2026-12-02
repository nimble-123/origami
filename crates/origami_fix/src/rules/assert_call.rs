//! What ABAP-FIX-018 and ABAP-FIX-019 read in the same way (docs/REWRITES.md):
//! the call of `cl_abap_unit_assert=>assert_equals` with its parameters
//! (conditions 1 to 3), the file that defines a class of that name, and the
//! edit that replaces the method name and removes tokens of the call.

use super::shared::{Assignment, assignment_list, tail_start};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

/// A parameter of the call: its name (lower case, a leading `!` dropped) and
/// its assignment.
pub struct Param {
    pub name: String,
    pub a: Assignment,
}

/// The call of conditions 1 to 3.
pub struct Call {
    /// The method name M.
    pub m: usize,
    /// The `EXPORTING` of the call bracket, when it stands there.
    pub exporting: Option<usize>,
    pub params: Vec<Param>,
}

impl Call {
    pub fn param(&self, name: &str) -> Option<&Param> {
        self.params.iter().find(|p| p.name == name)
    }
}

/// Conditions 1 to 3 of ABAP-FIX-018 for the statement `stmt`.
pub fn call(terms: &Terms, stmt: &Range<usize>) -> Option<Call> {
    // 1
    let s = stmt.start;
    if stmt.len() < 6
        || terms.kind(s) != WORD
        || !terms.text(s).eq_ignore_ascii_case("cl_abap_unit_assert")
        || terms.kind(s + 1) != SELECTOR
        || terms.text(s + 1) != "=>"
        || !terms.glued(s + 1)
        || terms.kind(s + 2) != WORD
        || !terms.text(s + 2).eq_ignore_ascii_case("assert_equals")
        || !terms.glued(s + 2)
        || terms.kind(s + 3) != LPAREN
        || !terms.glued(s + 3)
    {
        return None;
    }
    let open = s + 3;
    let tail = tail_start(terms, stmt);
    let close = tail.checked_sub(1)?;
    if terms.kind(close) != RPAREN
        || terms.matching_close(open) != Some(close)
        || open + 1 >= close
        || terms.glued(open + 1)
    {
        return None;
    }
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let exporting = terms.free_is(open + 1, "EXPORTING").then_some(open + 1);
    let first = open + 1 + usize::from(exporting.is_some());
    let list = assignment_list(terms, first..close)?;
    if terms.at_depth_0(first..close).into_iter().any(|i| {
        [
            "EXPORTING",
            "IMPORTING",
            "CHANGING",
            "RECEIVING",
            "EXCEPTIONS",
        ]
        .iter()
        .any(|w| terms.free_is(i, w))
    }) {
        return None;
    }
    let params: Vec<Param> = list
        .into_iter()
        .map(|a| {
            let text = terms.text(a.name);
            let name = text.strip_prefix('!').unwrap_or(text).to_ascii_lowercase();
            Param { name, a }
        })
        .collect();
    let mut sorted: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
    sorted.sort();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    Some(Call {
        m: s + 2,
        exporting,
        params,
    })
}

/// Condition 4 of both rules: every parameter name is one of `exp`, `act`,
/// `msg`, `level` and `quit`, and the call passes `exp` and `act`.
pub fn five_names(call: &Call) -> bool {
    call.params
        .iter()
        .all(|p| matches!(p.name.as_str(), "exp" | "act" | "msg" | "level" | "quit"))
        && call.param("exp").is_some()
        && call.param("act").is_some()
}

/// Whether a statement of the file starts with the words `CLASS` and
/// `cl_abap_unit_assert` (condition 8 of ABAP-FIX-018, condition 9 of
/// ABAP-FIX-019): pragmas in front of `CLASS` and a `COLON` between the two
/// words are skipped. The text does not say whether a pragma between `CLASS`
/// and the name is skipped as well; here it is (the stricter reading: more
/// files count as defining the class).
pub fn defines_assert_class(step: &Step, terms: &Terms) -> bool {
    step.statements.iter().any(|stmt| {
        let Some(class) = stmt.clone().find(|&i| terms.kind(i) != PRAGMA) else {
            return false;
        };
        if terms.kind(class) != WORD || !terms.text(class).eq_ignore_ascii_case("CLASS") {
            return false;
        }
        let mut rest = (class + 1..stmt.end).filter(|&i| terms.kind(i) != PRAGMA);
        let mut name = rest.next();
        if name.is_some_and(|i| terms.kind(i) == COLON) {
            name = rest.next();
        }
        name.is_some_and(|i| {
            terms.kind(i) == WORD && terms.text(i).eq_ignore_ascii_case("cl_abap_unit_assert")
        })
    })
}

/// The method name N: `new` in upper case when M has no lower-case letter,
/// in lower case otherwise.
pub fn new_name(terms: &Terms, call: &Call, new: &str) -> String {
    if terms.text(call.m).chars().any(|c| c.is_lowercase()) {
        new.to_ascii_lowercase()
    } else {
        new.to_ascii_uppercase()
    }
}

/// The edit of "After": the method name becomes `name`, the tokens
/// `removed` (in the call bracket) go. `None` when a comment leads or trails
/// a removed token or M, or when the token after a run of removed tokens is
/// glued (condition 7 of ABAP-FIX-018, condition 8 of ABAP-FIX-019).
pub fn edit(
    id: &'static str,
    terms: &Terms,
    call: &Call,
    name: String,
    mut removed: Vec<usize>,
) -> Option<Edit> {
    removed.sort_unstable();
    removed.dedup();
    let last = *removed.last()?;
    let commented = |i: usize| terms.has_leading_comment(i) || terms.has_trailing_comment(i);
    if commented(call.m) || removed.iter().any(|&i| commented(i)) {
        return None;
    }
    for (k, &i) in removed.iter().enumerate() {
        let ends_run = removed.get(k + 1) != Some(&(i + 1));
        if ends_run && terms.glued(i + 1) {
            return None;
        }
    }
    let range = call.m..last + 1;
    let mut with = vec![Item::New {
        text: name,
        glued: true,
    }];
    with.extend(
        (call.m + 1..=last)
            .filter(|i| removed.binary_search(i).is_err())
            .map(|i| Item::Kept {
                token: TokenIndex(i as u32),
                glued: terms.glued(i),
            }),
    );
    Some(Edit {
        rule: id,
        anchor: TokenIndex(call.m as u32),
        range,
        with,
    })
}
