//! The structure level of docs/REWRITES.md (ABAP-FIX-003, "Structure
//! level"): a running sum over the statements of a step of the `BEGIN OF`
//! minus the `END OF` of its declarations. Only ABAP-FIX-003 uses it.

use crate::Step;
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;
use std::ops::Range;

/// The lead words of the declarations.
const DECLARATIONS: &[&str] = &[
    "TYPES",
    "DATA",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "RANGES",
];

pub struct StructureLevels<'a> {
    step: &'a Step,
    /// The level of each statement: the balances of all statements before it.
    levels: Vec<i32>,
    /// The lead word of each statement, in upper case.
    leads: Vec<Option<String>>,
}

impl<'a> StructureLevels<'a> {
    pub fn new(step: &'a Step) -> StructureLevels<'a> {
        let leads: Vec<Option<String>> = step.statements.iter().map(|s| lead(step, s)).collect();
        let mut sum = 0;
        let levels = step
            .statements
            .iter()
            .zip(&leads)
            .map(|(stmt, lead)| {
                let level = sum;
                if lead.as_deref().is_some_and(|w| DECLARATIONS.contains(&w)) {
                    sum += balance(step, stmt);
                }
                level
            })
            .collect();
        StructureLevels {
            step,
            levels,
            leads,
        }
    }

    /// The structure level of statement `k`.
    pub fn level(&self, k: usize) -> i32 {
        self.levels[k]
    }

    /// Condition 6 of ABAP-FIX-003 for statement `k`: its level is 0, and it
    /// is neither `TYPES: BEGIN OF` in front of an `INCLUDE` nor `TYPES:
    /// END OF` behind one.
    pub fn allows_rewrite(&self, k: usize) -> bool {
        if self.levels[k] != 0 {
            return false;
        }
        let stmt = &self.step.statements[k];
        let tokens = self.step.tokens();
        let types_colon = stmt.start + 2 < stmt.end
            && tokens[stmt.start].kind == WORD
            && self
                .step
                .token_text(TokenIndex(stmt.start as u32))
                .eq_ignore_ascii_case("TYPES")
            && tokens[stmt.start + 1].kind == COLON;
        if !types_colon {
            return true;
        }
        let include = |k: Option<usize>| {
            k.and_then(|k| self.leads.get(k))
                .is_some_and(|l| l.as_deref() == Some("INCLUDE"))
        };
        if is_pair(self.step, stmt.start + 2, "BEGIN") {
            !include(Some(k + 1))
        } else if is_pair(self.step, stmt.start + 2, "END") {
            !include(k.checked_sub(1))
        } else {
            true
        }
    }
}

/// The first token that is not a pragma, when it is a `WORD` in keyword
/// position: the lead word of the statement.
pub(super) fn lead_at(step: &Step, stmt: &Range<usize>) -> Option<usize> {
    let first = stmt.clone().find(|&i| step.tokens()[i].kind != PRAGMA)?;
    (step.tokens()[first].kind == WORD
        && keyword_position(&step.text, step.tokens(), first, stmt.end - 1))
    .then_some(first)
}

/// The lead word of the statement, in upper case.
pub(super) fn lead(step: &Step, stmt: &Range<usize>) -> Option<String> {
    lead_at(step, stmt).map(|i| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase())
}

/// Whether token `i` is the `WORD` `first` and the next token that is not a
/// pragma is the `WORD` `OF`.
pub(super) fn is_pair(step: &Step, i: usize, first: &str) -> bool {
    let tokens = step.tokens();
    let text = |i: usize| step.token_text(TokenIndex(i as u32));
    tokens[i].kind == WORD
        && text(i).eq_ignore_ascii_case(first)
        && tokens[i + 1..]
            .iter()
            .position(|t| t.kind != PRAGMA)
            .map(|p| i + 1 + p)
            .is_some_and(|n| tokens[n].kind == WORD && text(n).eq_ignore_ascii_case("OF"))
}

/// The `BEGIN OF` minus the `END OF` outside brackets in a declaration, or
/// in a range of tokens of one.
pub(super) fn balance(step: &Step, stmt: &Range<usize>) -> i32 {
    let mut depth = 0;
    let mut sum = 0;
    for i in stmt.clone() {
        match step.tokens()[i].kind {
            LPAREN | LBRACKET | TEMPLATE_HEAD => depth += 1,
            RPAREN | RBRACKET | TEMPLATE_TAIL => depth -= 1,
            WORD if depth <= 0 => {
                if is_pair(step, i, "BEGIN") {
                    sum += 1;
                } else if is_pair(step, i, "END") {
                    sum -= 1;
                }
            }
            _ => {}
        }
    }
    sum
}
