//! The terms of docs/REWRITES.md ("Terms", "Logical regions") as the checks
//! read them. Only the checks use this module: the rules derive the same
//! terms on their own, so that a misreading on one side shows up as a
//! rejected edit instead of agreeing with itself.

use crate::{Edit, Item, Step, Transition, Violation};
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::ops::Range;

pub(super) const COMPARISON: &[&str] = &[
    "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE",
];
pub(super) const ASSIGNMENT: &[&str] = &["?=", "+=", "-=", "*=", "/=", "&&="];
const ARITHMETIC: &[&str] = &[
    "+", "-", "*", "/", "**", "DIV", "MOD", "&&", "&", "BIT-AND", "BIT-OR", "BIT-XOR", "BIT-NOT",
];
pub(super) const LOGICAL: &[&str] = &[
    "AND", "OR", "EQUIV", "NOT", "IS", "IN", "BETWEEN", "LIKE", "ESCAPE", "EXISTS", "CASE",
];
pub(super) const OPENERS: &[&str] = &[
    "IF",
    "ELSEIF",
    "WHILE",
    "CHECK",
    "ASSERT",
    "CONDITION",
    "UNTIL",
    "WHERE",
    "ON",
    "HAVING",
    "WHEN",
];
pub(super) const ENDERS: &[&str] = &[
    "THEN",
    "ELSE",
    "NEXT",
    "FOR",
    "LET",
    "VARY",
    "UP",
    "GROUP",
    "ORDER",
    "INTO",
    "APPENDING",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "JOIN",
    "FIELDS",
    "OFFSET",
    "BYPASSING",
    "CONNECTION",
    "PACKAGE",
    "%_HINTS",
];
/// First words in keyword position of the statements in scope.
const SCOPE: &[&str] = &[
    "IF", "ELSEIF", "WHILE", "CHECK", "ASSERT", "WAIT", "LOOP", "DELETE", "MODIFY", "SELECT",
    "WITH", "OPEN", "UPDATE", "RETURN", "APPEND", "INSERT", "CALL", "RAISE", "READ",
];

/// First words in keyword position of the expression statements ("Terms").
const EXPRESSION: &[&str] = &[
    "APPEND", "ASSERT", "CALL", "CASE", "CHECK", "COLLECT", "CREATE", "DELETE", "ELSEIF", "FIND",
    "IF", "INSERT", "LOOP", "MESSAGE", "MODIFY", "RAISE", "READ", "REPLACE", "RETURN", "SPLIT",
    "WHEN", "WHILE", "WRITE",
];

pub(super) fn fail(message: impl Into<String>) -> Violation {
    Violation::new("F.3", message)
}

pub(super) fn text(step: &Step, i: usize) -> &str {
    step.tokens()[i].text(&step.text)
}

pub(super) fn kind(step: &Step, i: usize) -> u16 {
    step.tokens()[i].kind
}

pub(super) fn glued(step: &Step, i: usize) -> bool {
    step.tokens()[i].glued
}

/// A `WORD` whose text is one of `set`, in any letter case.
pub(super) fn word_in(step: &Step, i: usize, set: &[&str]) -> bool {
    kind(step, i) == WORD && set.iter().any(|w| w.eq_ignore_ascii_case(text(step, i)))
}

/// Glued to the token before it, or followed by a glued `(`, `[` or
/// selector.
pub(super) fn name_word(step: &Step, i: usize) -> bool {
    let t = step.tokens();
    t[i].kind == WORD
        && (t[i].glued
            || t.get(i + 1)
                .is_some_and(|n| n.glued && matches!(n.kind, LPAREN | LBRACKET | SELECTOR)))
}

/// A free word whose text is one of `set`.
pub(super) fn free(step: &Step, i: usize, set: &[&str]) -> bool {
    word_in(step, i, set) && !name_word(step, i)
}

pub(super) fn reserved(step: &Step, i: usize) -> bool {
    [COMPARISON, ASSIGNMENT, ARITHMETIC, LOGICAL, OPENERS, ENDERS]
        .iter()
        .any(|set| free(step, i, set))
}

pub(super) fn operand_end(step: &Step, i: usize) -> bool {
    match kind(step, i) {
        RPAREN | RBRACKET | CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_TAIL => true,
        WORD => !reserved(step, i),
        _ => false,
    }
}

pub(super) fn operand_start(step: &Step, i: usize) -> bool {
    match kind(step, i) {
        LPAREN => !glued(step, i),
        CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD | AT => true,
        WORD => !reserved(step, i),
        _ => false,
    }
}

/// The previous and next token of `i`, skipping pragmas.
pub(super) fn neighbours(step: &Step, i: usize) -> (Option<usize>, Option<usize>) {
    let not_pragma = |&k: &usize| kind(step, k) != PRAGMA;
    (
        (0..i).rev().find(not_pragma),
        (i + 1..step.tokens().len()).find(not_pragma),
    )
}

pub(super) fn has_trailing_comment(step: &Step, i: usize) -> bool {
    step.comments(TokenIndex(i as u32), TriviaPosition::Trailing)
        .next()
        .is_some()
}

pub(super) fn has_leading_comment(step: &Step, i: usize) -> bool {
    step.comments(TokenIndex(i as u32), TriviaPosition::Leading)
        .next()
        .is_some()
}

/// The first token of statement `r` that is not a pragma, upper case, when
/// it is a word in keyword position: the lead word (ABAP-FIX-003,
/// "Structure level").
pub(super) fn lead_word(step: &Step, r: &Range<usize>) -> Option<String> {
    let p = r.clone().find(|&i| kind(step, i) != PRAGMA)?;
    (kind(step, p) == WORD && keyword_position(&step.text, step.tokens(), p, r.end - 1))
        .then(|| text(step, p).to_ascii_uppercase())
}

/// The data object whose head is token `i` ("Terms", "Data object"): the
/// index after its last token, or `None` when `i` is no head. It is read
/// forward and ends at the first token that does not continue it.
pub(super) fn data_object(step: &Step, i: usize) -> Option<usize> {
    let t = step.tokens();
    let glued_paren = |k: usize| t.get(k).is_some_and(|x| x.kind == LPAREN && x.glued);
    match kind(step, i) {
        CHAR_LITERAL | STRING_LITERAL => {}
        WORD if !(word_in(step, i, &["DATA", "FINAL"]) && glued_paren(i + 1)) => {}
        _ => return None,
    }
    // Selector pairs.
    let mut k = i + 1;
    while k + 1 < t.len()
        && t[k].kind == SELECTOR
        && t[k].glued
        && t[k + 1].kind == WORD
        && t[k + 1].glued
    {
        k += 2;
    }
    // At most one glued bracket: `(`, at least one word or literal, `)`,
    // all glued.
    if glued_paren(k) {
        let inner = t[k + 1..]
            .iter()
            .take_while(|x| x.glued && matches!(x.kind, WORD | CHAR_LITERAL | STRING_LITERAL))
            .count();
        let close = k + 1 + inner;
        if inner > 0 && t.get(close).is_some_and(|x| x.kind == RPAREN && x.glued) {
            return Some(close + 1);
        }
    }
    Some(k)
}

/// An inline declaration at `i`: the `WORD` `DATA` or `FINAL`, a glued
/// `(`, a glued `WORD` and a glued `)`.
pub(super) fn inline_declaration(step: &Step, i: usize) -> bool {
    let t = step.tokens();
    let at = |k: usize, want: u16| t.get(i + k).is_some_and(|x| x.kind == want && x.glued);
    word_in(step, i, &["DATA", "FINAL"]) && at(1, LPAREN) && at(2, WORD) && at(3, RPAREN)
}

/// The first token of the tail of the statement whose period is
/// `period`: the pragmas directly in front of the period (the period
/// itself when there are none).
pub(super) fn tail(step: &Step, period: usize) -> usize {
    let mut k = period;
    while k > 0 && kind(step, k - 1) == PRAGMA {
        k -= 1;
    }
    k
}

/// Whether the head `i` of a data object is a name: a `WORD` whose text
/// does not start with a digit or a sign.
pub(super) fn name(step: &Step, i: usize) -> bool {
    kind(step, i) == WORD
        && !text(step, i).starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-')
}

/// Whether token `i` is a constant ("Terms", "Constant"): a character or
/// string literal not followed by a glued `(`, a `TEMPLATE_FULL`, or a
/// `WORD` that starts with a digit, or with `-` and a digit.
pub(super) fn constant(step: &Step, i: usize) -> bool {
    let t = step.tokens();
    match t[i].kind {
        CHAR_LITERAL | STRING_LITERAL => !t.get(i + 1).is_some_and(|n| n.kind == LPAREN && n.glued),
        TEMPLATE_FULL => true,
        WORD => {
            let s = text(step, i);
            let s = s.strip_prefix('-').unwrap_or(s);
            s.starts_with(|c: char| c.is_ascii_digit())
        }
        _ => false,
    }
}

/// An operand as a token range: a constant when it is one constant token.
pub(super) fn constant_operand(step: &Step, r: &Range<usize>) -> bool {
    r.len() == 1 && constant(step, r.start)
}

/// Whether the tokens of `r` are exactly one data object.
pub(super) fn whole_data_object(step: &Step, r: &Range<usize>) -> bool {
    !r.is_empty() && data_object(step, r.start) == Some(r.end)
}

/// Whether the data object `r` is fallible ("Terms", "Fallible"): its head
/// starts with `<`, it contains the selector `->`, or its head is a name
/// and it contains `+` or ends with a glued bracket. The `+` is looked for
/// in every word, not only in the head (`zcl=>attr+2` can fail too).
pub(super) fn fallible(step: &Step, r: &Range<usize>) -> bool {
    let h = r.start;
    text(step, h).starts_with('<')
        || r.clone()
            .any(|k| kind(step, k) == SELECTOR && text(step, k) == "->")
        || (name(step, h)
            && (r
                .clone()
                .any(|k| kind(step, k) == WORD && text(step, k).contains('+'))
                || kind(step, r.end - 1) == RPAREN))
}

/// Whether two operands commute ("Terms", "Commute").
pub(super) fn commute(step: &Step, a: &Range<usize>, b: &Range<usize>) -> bool {
    if constant_operand(step, a) || constant_operand(step, b) {
        return true;
    }
    if !whole_data_object(step, a) || !whole_data_object(step, b) {
        return false;
    }
    if !(fallible(step, a) && fallible(step, b)) {
        return true;
    }
    // Two field symbols with the same variable name, without a selector,
    // a `+` or a glued bracket.
    let plain = |r: &Range<usize>| {
        text(step, r.start).starts_with('<')
            && !r
                .clone()
                .any(|k| matches!(kind(step, k), SELECTOR | LPAREN) || text(step, k).contains('+'))
    };
    let var = |r: &Range<usize>| {
        let w = text(step, r.start);
        w.split('-').next().unwrap_or(w).to_ascii_lowercase()
    };
    plain(a) && plain(b) && var(a) == var(b)
}

/// Whether `i` opens a call bracket ("Terms", "Call bracket"): a `(` glued
/// to a `WORD`, followed by a token that is not glued, and closed.
pub(super) fn call_bracket(st: &Statement, i: usize) -> bool {
    let step = st.step;
    i > 0
        && kind(step, i) == LPAREN
        && glued(step, i)
        && kind(step, i - 1) == WORD
        && i + 1 < st.period()
        && !glued(step, i + 1)
        && st.closer(i).is_some()
}

/// One assignment of an assignment list: its name and its value (the tokens
/// after its `=`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Assignment {
    pub name: usize,
    pub value: Range<usize>,
}

impl Assignment {
    /// All its tokens: the name, the `=` and the value.
    pub fn tokens(&self) -> Range<usize> {
        self.name..self.value.end
    }
}

/// What the `Item`s of an edit's sequence keep, in order.
pub(super) fn keep_all(step: &Step, r: Range<usize>) -> impl Iterator<Item = Item> + '_ {
    r.map(move |k| Item::keep(step, k))
}

/// The kind of item `k` of `edit`'s sequence in the output.
pub(super) fn output_kind(t: &Transition, edit: &Edit, k: usize) -> Result<u16, Violation> {
    let out = t
        .output(edit)
        .ok_or_else(|| fail("the edit is missing from the output"))?;
    Ok(t.after.tokens()[out.start + k].kind)
}

/// A logical region: its first token and the tokens that belong to it, in
/// ascending order (the tokens inside nested brackets left out).
pub(super) struct Region {
    pub start: usize,
    pub members: Vec<usize>,
}

impl Region {
    pub fn contains(&self, i: usize) -> bool {
        self.members.binary_search(&i).is_ok()
    }
}

/// One statement with its brackets matched.
pub(super) struct Statement<'a> {
    step: &'a Step,
    /// The statement's tokens, up to and including its period.
    range: Range<usize>,
    /// For each bracket opener (a `TEMPLATE_MIDDLE` too), its closer.
    closer: Vec<Option<usize>>,
    /// For each token, the opener of the innermost bracket it stands in.
    inside: Vec<Option<usize>>,
}

impl<'a> Statement<'a> {
    /// The statement that contains token `i`.
    pub fn of(step: &'a Step, i: usize) -> Option<Statement<'a>> {
        let range = step.statements[step.statement_of(TokenIndex(i as u32))?].clone();
        let s = range.start;
        let mut closer = vec![None; range.len()];
        let mut inside = vec![None; range.len()];
        let mut open: Vec<usize> = Vec::new();
        for k in range.clone() {
            inside[k - s] = open.last().copied();
            match kind(step, k) {
                LPAREN | LBRACKET | TEMPLATE_HEAD => open.push(k),
                RPAREN | RBRACKET | TEMPLATE_TAIL | TEMPLATE_MIDDLE => {
                    if let Some(o) = open.pop() {
                        closer[o - s] = Some(k);
                    }
                    if kind(step, k) == TEMPLATE_MIDDLE {
                        open.push(k);
                    }
                }
                _ => {}
            }
        }
        Some(Statement {
            step,
            range,
            closer,
            inside,
        })
    }

    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    pub fn step(&self) -> &'a Step {
        self.step
    }

    /// Whether token `i` stands inside a bracket.
    pub fn in_bracket(&self, i: usize) -> bool {
        self.inside[i - self.range.start].is_some()
    }

    /// The opener of the innermost bracket token `i` stands in.
    pub fn enclosing(&self, i: usize) -> Option<usize> {
        self.inside[i - self.range.start]
    }

    /// The token that closes the bracket opened at `i`.
    pub fn closer(&self, i: usize) -> Option<usize> {
        self.closer[i - self.range.start]
    }

    /// The token whose bracket the token `c` closes.
    pub fn opener(&self, c: usize) -> Option<usize> {
        self.range.clone().find(|&o| self.closer(o) == Some(c))
    }

    pub fn period(&self) -> usize {
        self.range.end - 1
    }

    /// The token ranges from `from` to the period, separated by the
    /// `COMMA`s outside brackets, each with the comma that ends it (`None`
    /// for the last, which ends at the period): the elements of a chain
    /// whose colon stands in front of `from`.
    pub fn split(&self, from: usize) -> Vec<(Range<usize>, Option<usize>)> {
        let period = self.period();
        let mut start = from;
        let mut out = Vec::new();
        for k in from..period {
            if kind(self.step, k) == COMMA && !self.in_bracket(k) {
                out.push((start..k, Some(k)));
                start = k + 1;
            }
        }
        out.push((start..period, None));
        out
    }

    /// The first `COMMA` of the statement that stands inside a bracket.
    pub fn comma_in_bracket(&self) -> Option<usize> {
        self.range
            .clone()
            .find(|&k| kind(self.step, k) == COMMA && self.in_bracket(k))
    }

    /// Whether the bracket opened at `i` is nested: a glued `(`, a `(`
    /// before the free word `SELECT`, a `[`, or an embedded expression of a
    /// string template.
    pub fn nested(&self, i: usize) -> bool {
        match kind(self.step, i) {
            LBRACKET | TEMPLATE_HEAD | TEMPLATE_MIDDLE => true,
            LPAREN => {
                glued(self.step, i)
                    || (i + 1 < self.period() && free(self.step, i + 1, &["SELECT"]))
            }
            _ => false,
        }
    }

    /// The token after the nested bracket opened at `i` (after the whole
    /// template for a `TEMPLATE_HEAD`).
    fn skip(&self, i: usize) -> usize {
        let mut k = i;
        loop {
            match self.closer[k - self.range.start] {
                Some(c) if kind(self.step, c) == TEMPLATE_MIDDLE => k = c,
                Some(c) => return (c + 1).min(self.period()),
                None => return self.period(),
            }
        }
    }

    /// The tokens from `from` to `end` (exclusive), nested brackets skipped
    /// as a whole, each with its depth counted from `from`. Stops at a token
    /// that closes a bracket opened before `from`.
    pub fn walk(&self, from: usize, end: usize) -> Vec<(usize, usize)> {
        self.walk_to(from, end).0
    }

    /// As [`Self::walk`], also with the index where the walk stopped and
    /// the depth there: `end` and 0 when the tokens from `from` to `end`
    /// are a range of their own, with balanced plain brackets.
    fn walk_to(&self, from: usize, end: usize) -> (Vec<(usize, usize)>, usize, usize) {
        let mut out = Vec::new();
        let mut depth = 0;
        let mut k = from;
        while k < end {
            match kind(self.step, k) {
                RPAREN if depth > 0 => {
                    depth -= 1;
                    out.push((k, depth));
                }
                RPAREN | RBRACKET | TEMPLATE_MIDDLE | TEMPLATE_TAIL => break,
                _ if self.nested(k) => {
                    k = self.skip(k);
                    continue;
                }
                LPAREN => {
                    out.push((k, depth));
                    depth += 1;
                }
                _ => out.push((k, depth)),
            }
            k += 1;
        }
        (out, k, depth)
    }

    /// The first word, upper case, when it is in keyword position.
    pub fn keyword(&self) -> Option<String> {
        let (s, step) = (self.range.start, self.step);
        (kind(step, s) == WORD && keyword_position(&step.text, step.tokens(), s, self.period()))
            .then(|| text(step, s).to_ascii_uppercase())
    }

    /// Whether the statement is an expression statement ("Terms"): its
    /// first token a `WORD` in name position, or in keyword position with
    /// one of the words of the list. A first token that is no `WORD` (a
    /// pragma) does not count as name position here.
    pub fn expression_statement(&self) -> bool {
        let (s, step) = (self.range.start, self.step);
        kind(step, s) == WORD
            && (!keyword_position(&step.text, step.tokens(), s, self.period())
                || self
                    .keyword()
                    .is_some_and(|k| EXPRESSION.contains(&k.as_str())))
    }

    /// The assignment list `r` ("Terms", "Assignment list"), or `None` when
    /// `r` is none: its names are the unglued `WORD`s at depth 0 that are
    /// followed by a free `=` at depth 0; it starts with a name, and each
    /// value has a token.
    pub fn assignment_list(&self, r: Range<usize>) -> Option<Vec<Assignment>> {
        let step = self.step;
        let (walked, stop, depth) = self.walk_to(r.start, r.end);
        if stop != r.end || depth != 0 {
            return None;
        }
        let depth0: Vec<usize> = walked
            .iter()
            .filter(|&&(_, d)| d == 0)
            .map(|&(k, _)| k)
            .collect();
        let names: Vec<usize> = depth0
            .iter()
            .copied()
            .filter(|&k| {
                kind(step, k) == WORD
                    && !glued(step, k)
                    && k + 1 < r.end
                    && depth0.contains(&(k + 1))
                    && free(step, k + 1, &["="])
            })
            .collect();
        if names.first() != Some(&r.start) {
            return None;
        }
        let mut out = Vec::new();
        for (j, &n) in names.iter().enumerate() {
            let end = names.get(j + 1).copied().unwrap_or(r.end);
            if n + 2 >= end {
                return None;
            }
            out.push(Assignment {
                name: n,
                value: n + 2..end,
            });
        }
        Some(out)
    }

    /// In name position, or in keyword position with a word of the scope
    /// list.
    pub fn in_scope(&self) -> bool {
        self.in_scope_with(&[])
    }

    /// As [`Self::in_scope`], with the words `more` added to the scope list.
    pub fn in_scope_with(&self, more: &[&str]) -> bool {
        let (s, step) = (self.range.start, self.step);
        !keyword_position(&step.text, step.tokens(), s, self.period())
            || self
                .keyword()
                .is_some_and(|k| SCOPE.contains(&k.as_str()) || more.contains(&k.as_str()))
    }

    /// The logical regions of the statement.
    pub fn regions(&self) -> Vec<Region> {
        if !self.in_scope() {
            return Vec::new();
        }
        let (s, step) = (self.range.start, self.step);
        let keyword = self.keyword();
        let kw = keyword.as_deref().unwrap_or("");
        // Outside every bracket, or directly inside a nested one.
        let top = |i: usize| self.inside[i - s].is_none();
        let in_nested = |i: usize| self.inside[i - s].is_some_and(|o| self.nested(o));
        let first_at_top =
            |w: &str| (s + 1..self.period()).find(|&i| top(i) && free(step, i, &[w]));
        let mut starts = Vec::new();
        match kw {
            "ASSERT" if free(step, s + 1, &["ID"]) => {
                starts.extend(first_at_top("CONDITION").map(|i| i + 1));
            }
            "IF" | "ELSEIF" | "WHILE" | "CHECK" | "ASSERT" => starts.push(s + 1),
            "WAIT" => starts.extend(first_at_top("UNTIL").map(|i| i + 1)),
            _ => {}
        }
        let where_at_top = matches!(
            kw,
            "LOOP" | "DELETE" | "MODIFY" | "SELECT" | "WITH" | "OPEN" | "UPDATE"
        );
        let sql = matches!(kw, "SELECT" | "WITH" | "OPEN");
        for i in s + 1..self.period() {
            let opens = (free(step, i, &["WHERE"]) && (where_at_top && top(i) || in_nested(i)))
                || (sql && free(step, i, &["ON", "HAVING"]))
                || free(step, i, &["WHEN"])
                || (free(step, i, &["WHILE", "UNTIL"]) && in_nested(i));
            if opens {
                starts.push(i + 1);
            }
            // Not glued: `cl=>xsdbool( … )` is a method call.
            if word_in(step, i, &["XSDBOOL", "BOOLC"])
                && !glued(step, i)
                && kind(step, i + 1) == LPAREN
                && glued(step, i + 1)
            {
                starts.push(i + 2);
            }
        }
        starts
            .into_iter()
            .map(|start| Region {
                start,
                members: self
                    .walk(start, self.period())
                    .into_iter()
                    .take_while(|&(k, d)| {
                        !(d == 0 && (free(step, k, OPENERS) || free(step, k, ENDERS)))
                    })
                    .map(|(k, _)| k)
                    .collect(),
            })
            .collect()
    }

    /// The innermost region token `i` belongs to: of those that hold it, the
    /// one that starts last.
    pub fn region_of(&self, i: usize) -> Option<Region> {
        self.regions()
            .into_iter()
            .filter(|r| r.contains(i))
            .max_by_key(|r| r.start)
    }
}

/// Runs `check` on `src` with `edits` applied, as the pipeline would, but
/// also when the generic checks fail: for preconditions the pipeline can
/// never reach because a generic check rejects the edit first.
#[cfg(test)]
pub(super) fn check_directly(
    src: &str,
    edits: impl Fn(&Step) -> Vec<crate::Edit>,
    check: crate::CheckFn,
) -> Result<(), Violation> {
    check_directly_at(src, None, edits, check)
}

/// As [`check_directly`], with `abap_release` set to `release`.
#[cfg(test)]
pub(super) fn check_directly_at(
    src: &str,
    release: Option<crate::Release>,
    edits: impl Fn(&Step) -> Vec<crate::Edit>,
    check: crate::CheckFn,
) -> Result<(), Violation> {
    let mut before = Step::new(src.to_string()).unwrap();
    before.release = release;
    let edits = edits(&before);
    let after = Step::new(crate::apply::apply(&before, &edits, &[])).unwrap();
    let (_, mapping) = crate::check::compare(&before, &after, &edits, &[]);
    let t = crate::Transition::new(&before, &after, &mapping);
    edits.iter().try_for_each(|e| check(&t, e))
}
