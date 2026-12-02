//! The block structure of a step (docs/REWRITES.md "Terms": blocks,
//! procedures, loops, local variable), built once per rule call for the
//! rules of ABAP-FIX-010, 013 and 014.

use super::shared::{elements, names};
use super::structure_level::{StructureLevels, is_pair, lead_at};
use super::terms::Terms;
use crate::Step;
use origami_abap::block_pairs::Role;
use origami_abap::kinds::*;
use origami_abap::structure;
use origami_syntax::TokenIndex;

/// The lead words of the openers of a procedure.
const PROCEDURES: &[&str] = &["METHOD", "FORM", "FUNCTION"];
/// The lead words of the openers of a loop.
const LOOPS: &[&str] = &["LOOP", "DO", "WHILE", "SELECT", "WITH", "PROVIDE"];

pub struct Blocks<'a> {
    step: &'a Step,
    /// The lead word of each statement, in upper case.
    leads: Vec<Option<String>>,
    /// The opener of the innermost block each statement lies in.
    parent: Vec<Option<usize>>,
    /// The closer of each opener.
    closer: Vec<Option<usize>>,
    /// The opener of the innermost procedure each statement lies in.
    procedure: Vec<Option<usize>>,
    /// Whether each statement lies in a loop, or a block opened by `TRY`.
    in_loop: Vec<bool>,
    in_try: Vec<bool>,
    /// The first tokens of the chain elements each statement declares as
    /// local variables ("Local variable").
    declared: Vec<Vec<usize>>,
}

impl<'a> Blocks<'a> {
    pub fn new(step: &'a Step, terms: &Terms) -> Blocks<'a> {
        let n = step.statements.len();
        let roles: Vec<Option<Role>> = match structure::check(&step.text, &step.stream) {
            Ok(statements) if statements.len() == n => {
                statements.into_iter().map(|s| s.role).collect()
            }
            _ => vec![None; n],
        };
        let leads: Vec<Option<usize>> = step.statements.iter().map(|s| lead_at(step, s)).collect();
        let word =
            |k: usize| leads[k].map(|i| step.token_text(TokenIndex(i as u32)).to_ascii_uppercase());
        let lead_words: Vec<Option<String>> = (0..n).map(word).collect();
        let is =
            |k: usize, set: &[&str]| lead_words[k].as_deref().is_some_and(|w| set.contains(&w));

        let mut parent = vec![None; n];
        let mut closer = vec![None; n];
        let mut procedure = vec![None; n];
        let mut in_loop = vec![false; n];
        let mut in_try = vec![false; n];
        let mut stack: Vec<usize> = Vec::new();
        for k in 0..n {
            if roles[k] == Some(Role::Closer)
                && let Some(opener) = stack.pop()
            {
                closer[opener] = Some(k);
            }
            if let Some(&p) = stack.last() {
                parent[k] = Some(p);
                procedure[k] = if is(p, PROCEDURES) {
                    Some(p)
                } else {
                    procedure[p]
                };
                in_loop[k] = is(p, LOOPS) || in_loop[p];
                in_try[k] = is(p, &["TRY"]) || in_try[p];
            }
            if matches!(roles[k], Some(Role::Opener(_))) {
                stack.push(k);
            }
        }

        let levels = StructureLevels::new(step);
        let declared = (0..n)
            .map(|k| {
                let stmt = &step.statements[k];
                let Some(lead) = leads[k]
                    .filter(|_| lead_words[k].as_deref() == Some("DATA") && levels.level(k) == 0)
                else {
                    return Vec::new();
                };
                if stmt
                    .clone()
                    .any(|i| is_pair(step, i, "BEGIN") || is_pair(step, i, "END"))
                {
                    return Vec::new();
                }
                elements(terms, stmt, lead)
                    .into_iter()
                    .map(|e| e.start)
                    .filter(|&i| terms.kind(i) == WORD)
                    .collect()
            })
            .collect();
        Blocks {
            step,
            leads: lead_words,
            parent,
            closer,
            procedure,
            in_loop,
            in_try,
            declared,
        }
    }

    /// The lead word of statement `k`, in upper case.
    pub fn lead(&self, k: usize) -> Option<&str> {
        self.leads[k].as_deref()
    }

    /// The opener of the innermost procedure statement `k` lies in.
    pub fn procedure(&self, k: usize) -> Option<usize> {
        self.procedure[k]
    }

    /// The closer of the block that `opener` opens.
    pub fn closer(&self, opener: usize) -> Option<usize> {
        self.closer[opener]
    }

    /// Whether statement `k` lies in a loop or in a block opened by `TRY`.
    pub fn in_loop_or_try(&self, k: usize) -> bool {
        self.in_loop[k] || self.in_try[k]
    }

    /// Whether statement `k` lies in a loop.
    pub fn in_loop(&self, k: usize) -> bool {
        self.in_loop[k]
    }

    /// The opener of the innermost block statement `k` lies in.
    pub fn parent(&self, k: usize) -> Option<usize> {
        self.parent[k]
    }

    /// Whether statement `k` lies in a block opened by `TRY`.
    pub fn in_try(&self, k: usize) -> bool {
        self.in_try[k]
    }

    /// The openers of the blocks statement `k` lies in, the innermost first.
    pub fn enclosing(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent[k], |&p| self.parent[p])
    }

    /// The statements of the procedure of statement `k` in front of it, the
    /// opener not included.
    pub fn procedure_before(&self, k: usize) -> Option<std::ops::Range<usize>> {
        self.procedure[k].map(|p| p + 1..k)
    }

    /// The token that declares the word with this variable name as a local
    /// variable for statement `k` ("Local variable"): the first token of the
    /// first chain element of a statement in front of `k` in its procedure
    /// whose text equals the name. `None` when `k` lies in no procedure.
    pub fn declaration(&self, k: usize, name: &str) -> Option<usize> {
        self.procedure_before(k)?.find_map(|j| {
            self.declared[j].iter().copied().find(|&i| {
                self.step
                    .token_text(TokenIndex(i as u32))
                    .eq_ignore_ascii_case(name)
            })
        })
    }

    /// Whether the word at token `i` names this variable name ("Terms"), in
    /// any letter case: `lv_x`, `lv_x-a`, `lv_x+2` and `lv_y+lv_x` name
    /// `lv_x`.
    pub fn is_variable(&self, i: usize, name: &str) -> bool {
        self.step.tokens()[i].kind == WORD
            && names(self.step.token_text(TokenIndex(i as u32)), name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Per statement: its procedure, whether it lies in a loop and in a
    /// `TRY` block, and the local variables it declares.
    type Row = (Option<usize>, bool, bool, Vec<usize>);

    fn blocks(src: &str) -> (Step, Vec<Row>) {
        let step = Step::new(src.to_string()).unwrap();
        let terms = Terms::new(&step);
        let b = Blocks::new(&step, &terms);
        let rows = (0..step.statements.len())
            .map(|k| {
                (
                    b.procedure(k),
                    b.in_loop[k],
                    b.in_try(k),
                    b.declared[k].clone(),
                )
            })
            .collect();
        (step, rows)
    }

    #[test]
    fn procedures_loops_and_try_blocks() {
        let (_, rows) = blocks(
            "CLASS c IMPLEMENTATION.\nMETHOD m.\nDATA a TYPE i.\nTRY.\nLOOP AT t INTO x.\nx = 1.\nENDLOOP.\nCATCH cx.\nENDTRY.\nENDMETHOD.\nENDCLASS.\n",
        );
        // 0 CLASS, 1 METHOD, 2 DATA, 3 TRY, 4 LOOP, 5 x = 1, 6 ENDLOOP,
        // 7 CATCH, 8 ENDTRY, 9 ENDMETHOD, 10 ENDCLASS
        assert_eq!(rows[2].0, Some(1));
        assert!(!rows[4].1 && rows[4].2);
        assert!(rows[5].1 && rows[5].2);
        assert!(!rows[6].1 && rows[6].2);
        assert!(!rows[7].1 && rows[7].2);
        assert!(!rows[9].2 && rows[9].0.is_none());
        assert_eq!(rows[0].0, None);
    }

    #[test]
    fn local_variables() {
        let src = "METHOD m.\nDATA: a TYPE i, b(3) TYPE c.\nDATA BEGIN OF s.\nDATA c.\nDATA END OF s.\nFINAL(f) = 1.\nx = 1.\nENDMETHOD.\n";
        let step = Step::new(src.to_string()).unwrap();
        let terms = Terms::new(&step);
        let b = Blocks::new(&step, &terms);
        let text = |i: Option<usize>| i.map(|i| step.token_text(TokenIndex(i as u32)));
        assert_eq!(text(b.declaration(6, "a")), Some("a"));
        assert_eq!(text(b.declaration(6, "B")), Some("b"));
        // components between BEGIN OF and END OF, inline declarations and
        // unknown names are no local variables
        assert_eq!(b.declaration(6, "c"), None);
        assert_eq!(b.declaration(6, "s"), None);
        assert_eq!(b.declaration(6, "f"), None);
        assert_eq!(b.declaration(6, "x"), None);
        // only statements in front of the statement count
        assert_eq!(b.declaration(1, "a"), None);
    }
}
