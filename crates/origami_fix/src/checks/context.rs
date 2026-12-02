//! The terms of docs/REWRITES.md that read other statements of the file:
//! structure level (ABAP-FIX-003), blocks, procedures and loops, chain
//! elements, local variables, and words in verbatim tokens. Only the checks
//! use this module; each check builds what it needs once per call.

use super::terms::{Statement, fail, kind, lead_word, neighbours, text, word_in};
use crate::{Release, Step, Transition, Violation};
use origami_abap::block_pairs::Role;
use origami_abap::kinds::{COLON, COMMA, OPAQUE, PRAGMA, WORD};
use origami_abap::structure;
use std::ops::Range;

/// The lead words of the declarations (ABAP-FIX-003, "Structure level").
const DECLARATIONS: &[&str] = &[
    "TYPES",
    "DATA",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "RANGES",
];

/// A `WORD` `word` whose next token, pragmas skipped, is the `WORD` `OF`:
/// a `BEGIN OF` or an `END OF`, brackets not considered.
pub(super) fn of_after(step: &Step, i: usize, word: &str) -> bool {
    word_in(step, i, &[word])
        && neighbours(step, i)
            .1
            .is_some_and(|n| word_in(step, n, &["OF"]))
}

/// The `BEGIN OF` and `END OF` outside brackets of statement `r`, as
/// (begins, ends).
fn begins_and_ends(step: &Step, r: &Range<usize>) -> (i64, i64) {
    let Some(st) = Statement::of(step, r.start) else {
        return (0, 0);
    };
    r.clone()
        .filter(|&i| !st.in_bracket(i))
        .fold((0, 0), |(b, e), i| {
            (
                b + i64::from(of_after(step, i, "BEGIN")),
                e + i64::from(of_after(step, i, "END")),
            )
        })
}

/// Whether statement `r` holds a `BEGIN OF` or an `END OF` outside brackets
/// (ABAP-FIX-003, "Structure level").
pub(super) fn begin_or_end(step: &Step, r: &Range<usize>) -> bool {
    begins_and_ends(step, r) != (0, 0)
}

/// The number of `BEGIN OF` minus the number of `END OF` outside brackets
/// in a declaration; 0 for every other statement.
pub(super) fn balance(step: &Step, r: &Range<usize>) -> i64 {
    if !lead_word(step, r).is_some_and(|w| DECLARATIONS.contains(&w.as_str())) {
        return 0;
    }
    let (b, e) = begins_and_ends(step, r);
    b - e
}

/// The structure level of every statement: the sum of the balances of the
/// statements in front of it.
fn levels(step: &Step) -> Vec<i64> {
    let mut level = 0;
    step.statements
        .iter()
        .map(|r| {
            let here = level;
            level += balance(step, r);
            here
        })
        .collect()
}

/// The chain elements of declaration `r`: the token ranges after its lead
/// word, or after a colon directly behind it, up to each `COMMA` outside
/// brackets or the period. Empty for a statement without a lead word.
pub(super) fn elements(step: &Step, r: &Range<usize>) -> Vec<Range<usize>> {
    let Some(st) = Statement::of(step, r.start) else {
        return Vec::new();
    };
    let Some(lead) = lead_word(step, r).and(r.clone().find(|&i| kind(step, i) != PRAGMA)) else {
        return Vec::new();
    };
    let period = st.period();
    let mut start = lead + 1;
    if start < period && kind(step, start) == COLON {
        start += 1;
    }
    let ends =
        (start..=period).filter(|&k| k == period || (kind(step, k) == COMMA && !st.in_bracket(k)));
    ends.map(|k| {
        let e = start..k;
        start = k + 1;
        e
    })
    .collect()
}

/// The variable name of a word: its text up to the first `-` or `+`.
pub(super) fn variable_name(word: &str) -> &str {
    let end = word.find(['-', '+']).unwrap_or(word.len());
    &word[..end]
}

/// Whether `word` names the variable `var`, in any letter case: the word's
/// variable name is `var`, or an offset in it is: the text from a `+` up to
/// the next `-` or `+` (`lv_y+lv_x` names `lv_x`).
pub(super) fn names_variable(word: &str, var: &str) -> bool {
    std::iter::once(0)
        .chain(word.match_indices('+').map(|(at, _)| at + 1))
        .any(|start| variable_name(&word[start..]).eq_ignore_ascii_case(var))
}

/// Whether some verbatim token of the file contains `word` as a word:
/// bounded on both sides by the token's start or end or by a character
/// that is not a letter, a digit or `_`, in any letter case.
pub(super) fn verbatim_has_word(step: &Step, word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    let inner = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..step.tokens().len())
        .filter(|&i| kind(step, i) == OPAQUE)
        .any(|i| {
            let hay = text(step, i).to_ascii_lowercase();
            let b = hay.as_bytes();
            hay.match_indices(&word).any(|(at, _)| {
                let end = at + word.len();
                (at == 0 || !inner(b[at - 1])) && (end == b.len() || !inner(b[end]))
            })
        })
}

/// Fails unless `abap_release` is set and at least `min`: below its
/// minimum release a rule does not run.
pub(super) fn min_release(t: &Transition, min: Release) -> Result<(), Violation> {
    match t.before.release {
        Some(r) if r >= min => Ok(()),
        Some(r) => Err(fail(format!(
            "minimum release {min}: the rule does not run at abap_release {r}"
        ))),
        None => Err(fail(format!(
            "minimum release {min}: the rule does not run without abap_release"
        ))),
    }
}

/// The blocks of the file as the structural pass pairs them, and the
/// structure levels of its statements.
pub(super) struct Blocks<'a> {
    step: &'a Step,
    /// Each block as the statement indices of its opener and its closer.
    pairs: Vec<(usize, usize)>,
    levels: Vec<i64>,
}

impl<'a> Blocks<'a> {
    pub fn of(step: &'a Step) -> Result<Blocks<'a>, Violation> {
        let statements = structure::check(&step.text, &step.stream)
            .map_err(|d| fail(format!("the structural pass failed: {}", d.message)))?;
        let mut open = Vec::new();
        let mut pairs = Vec::new();
        for (s, st) in statements.iter().enumerate() {
            match st.role {
                Some(Role::Opener(_)) => open.push(s),
                Some(Role::Closer) => {
                    if let Some(o) = open.pop() {
                        pairs.push((o, s));
                    }
                }
                _ => {}
            }
        }
        Ok(Blocks {
            step,
            pairs,
            levels: levels(step),
        })
    }

    /// The lead word of statement `s`.
    pub fn lead(&self, s: usize) -> Option<String> {
        lead_word(self.step, &self.step.statements[s])
    }

    /// The blocks statement `s` lies in, as (opener, closer).
    pub fn around(&self, s: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.pairs
            .iter()
            .copied()
            .filter(move |&(o, c)| o < s && s < c)
    }

    /// The closer of the block opened by statement `o`.
    pub fn closer(&self, o: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.0 == o).map(|p| p.1)
    }

    /// The procedure statement `s` lies in: a block whose opener has the
    /// lead word `METHOD`, `FORM` or `FUNCTION`.
    pub fn procedure(&self, s: usize) -> Option<(usize, usize)> {
        self.around(s).find(|&(o, _)| {
            matches!(
                self.lead(o).as_deref(),
                Some("METHOD" | "FORM" | "FUNCTION")
            )
        })
    }

    /// The lead word of a block statement `s` lies in that is opened by one
    /// of `words`.
    pub fn inside(&self, s: usize, words: &[&str]) -> Option<String> {
        self.around(s)
            .filter_map(|(o, _)| self.lead(o))
            .find(|w| words.contains(&w.as_str()))
    }

    /// The first token of the chain element that declares `v` as a local
    /// variable for statement `s` in the procedure opened by `o` ("Terms",
    /// "Local variable"): a `DATA` statement of the procedure in front of
    /// `s`, at structure level 0, without `BEGIN OF` and `END OF`, with an
    /// element that starts with a `WORD` whose text is `v`'s variable name.
    pub fn local(&self, o: usize, s: usize, v: &str) -> Option<usize> {
        self.local_elements(o, s, v).first().map(|e| e.start)
    }

    /// Every chain element that declares `v` as a local variable for
    /// statement `s` in the procedure opened by `o`, in the order of the
    /// file (see [`Self::local`]); empty when `v` is no local variable.
    pub fn local_elements(&self, o: usize, s: usize, v: &str) -> Vec<Range<usize>> {
        let step = self.step;
        let name = variable_name(v);
        (o + 1..s)
            .filter(|&k| self.lead(k).as_deref() == Some("DATA") && self.levels[k] == 0)
            .filter(|&k| begins_and_ends(step, &step.statements[k]) == (0, 0))
            .flat_map(|k| elements(step, &step.statements[k]))
            .filter(|e| {
                e.start < e.end
                    && kind(step, e.start) == WORD
                    && text(step, e.start).eq_ignore_ascii_case(name)
            })
            .collect()
    }

    /// The structure level of statement `s` (ABAP-FIX-003).
    pub fn level(&self, s: usize) -> i64 {
        self.levels[s]
    }

    /// The innermost block statement `s` lies in, as (opener, closer).
    pub fn innermost(&self, s: usize) -> Option<(usize, usize)> {
        self.around(s).max_by_key(|&(o, _)| o)
    }

    /// The opener of the block closed by statement `c`.
    pub fn opener(&self, c: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.1 == c).map(|p| p.0)
    }

    /// Whether statement `s` lies in a loop ("Terms", "Blocks").
    pub fn in_loop(&self, s: usize) -> bool {
        self.inside(s, LOOPS).is_some()
    }

    /// Whether statement `s` lies in a `CLEANUP` block (ABAP-FIX-027,
    /// condition 3): for a `TRY` block that `s` lies in, a `CLEANUP`
    /// statement of that block stands in front of `s`.
    pub fn in_cleanup(&self, s: usize) -> bool {
        self.around(s)
            .filter(|&(o, _)| self.lead(o).as_deref() == Some("TRY"))
            .any(|block| {
                (block.0 + 1..s).any(|k| {
                    self.lead(k).as_deref() == Some("CLEANUP") && self.innermost(k) == Some(block)
                })
            })
    }

    /// Whether the file holds a `DEFINE` statement (ABAP-FIX-028,
    /// condition 5).
    pub fn defines_macro(&self) -> bool {
        (0..self.step.statements.len()).any(|k| self.lead(k).as_deref() == Some("DEFINE"))
    }
}

/// The lead words of the openers of loops ("Terms", "Blocks").
pub(super) const LOOPS: &[&str] = &["LOOP", "DO", "WHILE", "SELECT", "WITH", "PROVIDE"];

#[cfg(test)]
mod tests {
    use super::{names_variable, variable_name};

    #[test]
    fn variable_names_end_at_a_component_or_an_offset() {
        assert_eq!(variable_name("ls_s-comp"), "ls_s");
        assert_eq!(variable_name("lv_x+2"), "lv_x");
        assert_eq!(variable_name("<fs>+2"), "<fs>");
        assert_eq!(variable_name("ls_s-comp+2"), "ls_s");
        assert_eq!(variable_name("lo"), "lo");
    }

    #[test]
    fn offsets_name_their_variables() {
        assert!(names_variable("LV_X", "lv_x"));
        assert!(names_variable("lv_x+2", "lv_x"));
        assert!(names_variable("lv_y+lv_x", "lv_x"));
        assert!(names_variable("ls_s-comp+lv_x", "lv_x"));
        assert!(names_variable("lv_y+ls_o-off", "ls_o"));
        assert!(!names_variable("lv_y+2", "lv_x"));
        assert!(!names_variable("lv_xy", "lv_x"));
        assert!(!names_variable("+=", "lv_x"));
    }
}
