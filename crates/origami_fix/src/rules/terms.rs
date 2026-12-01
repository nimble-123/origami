//! The shared definitions of docs/REWRITES.md ("Terms", "Logical regions")
//! that the rules of `ABAP-FIX-001` and `ABAP-FIX-002` read their patterns
//! with. Only the rules use this module.
//!
//! Token positions are indices into `step.tokens()`. Where the text is
//! ambiguous, the reading that reports fewer places is taken (see the notes
//! on [`Terms::in_scope`] and [`Terms::regions`]).

use crate::Step;
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::collections::BTreeSet;
use std::ops::Range;

/// Operators that are reserved but not arithmetic.
const COMPARISON: &[&str] = &[
    "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE",
];
const ASSIGNMENT: &[&str] = &["?=", "+=", "-=", "*=", "/=", "&&="];
/// Arithmetic and string operators: reserved, but they do not end an operand.
const ARITHMETIC: &[&str] = &[
    "+", "-", "*", "/", "**", "DIV", "MOD", "&&", "&", "BIT-AND", "BIT-OR", "BIT-XOR", "BIT-NOT",
];
const LOGICAL: &[&str] = &[
    "AND", "OR", "EQUIV", "NOT", "IS", "IN", "BETWEEN", "LIKE", "ESCAPE", "EXISTS", "CASE",
];
const OPENERS: &[&str] = &[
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
const ENDERS: &[&str] = &[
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
/// The first words of the statements in scope ("Logical regions").
const SCOPE: &[&str] = &[
    "IF", "ELSEIF", "WHILE", "CHECK", "ASSERT", "WAIT", "LOOP", "DELETE", "MODIFY", "SELECT",
    "WITH", "OPEN", "UPDATE", "RETURN", "APPEND", "INSERT", "CALL", "RAISE", "READ",
];
/// The statements in which a free `WHERE` at depth 0 opens a region.
const WHERE_STATEMENTS: &[&str] = &[
    "LOOP", "DELETE", "MODIFY", "SELECT", "WITH", "OPEN", "UPDATE",
];

fn any(set: &[&str], text: &str) -> bool {
    set.iter().any(|w| w.eq_ignore_ascii_case(text))
}

/// A token range in which a logical expression stands: `start..end`,
/// including the tokens of nested brackets, which [`Terms::level`] leaves
/// out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub start: usize,
    pub end: usize,
}

/// A region, its level tokens and which of them it owns ([`Terms::owned`]).
pub struct Owned {
    pub region: Region,
    pub level: Vec<usize>,
    pub own: Vec<bool>,
}

pub struct Terms<'a> {
    step: &'a Step,
}

impl<'a> Terms<'a> {
    pub fn new(step: &'a Step) -> Terms<'a> {
        Terms { step }
    }

    /// The number of tokens of the step.
    pub fn len(&self) -> usize {
        self.step.tokens().len()
    }

    /// The texts of the comments attached to token `i`, leading and trailing.
    pub fn comment_texts(&self, i: usize) -> Vec<&'a str> {
        [TriviaPosition::Leading, TriviaPosition::Trailing]
            .into_iter()
            .flat_map(|p| self.step.comments(TokenIndex(i as u32), p))
            .map(|c| c.text(&self.step.text))
            .collect()
    }

    pub fn kind(&self, i: usize) -> u16 {
        self.step.tokens()[i].kind
    }

    pub fn text(&self, i: usize) -> &'a str {
        self.step.token_text(TokenIndex(i as u32))
    }

    pub fn glued(&self, i: usize) -> bool {
        self.step.tokens()[i].glued
    }

    /// A `WORD` glued to the token before it, or followed by a glued `(`,
    /// `[` or selector.
    pub fn name_word(&self, i: usize) -> bool {
        self.kind(i) == WORD
            && (self.glued(i)
                || self
                    .step
                    .tokens()
                    .get(i + 1)
                    .is_some_and(|n| n.glued && matches!(n.kind, LPAREN | LBRACKET | SELECTOR)))
    }

    pub fn free_word(&self, i: usize) -> bool {
        self.kind(i) == WORD && !self.name_word(i)
    }

    pub fn free_is(&self, i: usize, w: &str) -> bool {
        self.free_word(i) && self.text(i).eq_ignore_ascii_case(w)
    }

    /// A free word of the reserved sets.
    pub fn reserved(&self, i: usize) -> bool {
        self.free_word(i) && {
            let t = self.text(i);
            [COMPARISON, ASSIGNMENT, ARITHMETIC, LOGICAL, OPENERS, ENDERS]
                .iter()
                .any(|set| any(set, t))
        }
    }

    /// A free word that is reserved and not arithmetic.
    pub fn reserved_not_arithmetic(&self, i: usize) -> bool {
        self.reserved(i) && !any(ARITHMETIC, self.text(i))
    }

    pub fn operand_end(&self, i: usize) -> bool {
        match self.kind(i) {
            RPAREN | RBRACKET | CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_TAIL => {
                true
            }
            WORD => self.name_word(i) || !self.reserved(i),
            _ => false,
        }
    }

    pub fn operand_start(&self, i: usize) -> bool {
        match self.kind(i) {
            LPAREN => !self.glued(i),
            CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD | AT => true,
            WORD => self.name_word(i) || !self.reserved(i),
            _ => false,
        }
    }

    /// The previous token that is not a pragma.
    pub fn prev(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&k| self.kind(k) != PRAGMA)
    }

    /// The next token that is not a pragma.
    pub fn next(&self, i: usize) -> Option<usize> {
        (i + 1..self.step.tokens().len()).find(|&k| self.kind(k) != PRAGMA)
    }

    /// Whether token `i` carries an end-of-line comment.
    pub fn has_trailing_comment(&self, i: usize) -> bool {
        self.step
            .comments(TokenIndex(i as u32), TriviaPosition::Trailing)
            .next()
            .is_some()
    }

    /// Whether token `i` carries a comment in front of it.
    pub fn has_leading_comment(&self, i: usize) -> bool {
        self.step
            .comments(TokenIndex(i as u32), TriviaPosition::Leading)
            .next()
            .is_some()
    }

    /// An opening bracket that is nested: a glued `(`, a `[`, a `(` before
    /// the free word `SELECT`, the start of a string template, and (not
    /// named in the text, only inside templates) a `{`.
    pub fn nested_open(&self, i: usize) -> bool {
        match self.kind(i) {
            LPAREN => {
                self.glued(i) || (i + 1 < self.step.tokens().len() && self.free_is(i + 1, "SELECT"))
            }
            LBRACKET | LBRACE | TEMPLATE_HEAD => true,
            _ => false,
        }
    }

    /// The index after the bracket that the nested opener `i` starts, at
    /// most `limit`.
    pub fn skip_nested(&self, i: usize, limit: usize) -> usize {
        let mut depth = 0i32;
        for j in i..limit {
            depth += match self.kind(j) {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => -1,
                _ => 0,
            };
            if depth == 0 {
                return j + 1;
            }
        }
        limit
    }

    /// The first word of the statement, in upper case, when it stands in
    /// keyword position.
    pub fn keyword(&self, stmt: &Range<usize>) -> Option<String> {
        (self.kind(stmt.start) == WORD
            && keyword_position(
                &self.step.text,
                self.step.tokens(),
                stmt.start,
                stmt.end - 1,
            ))
        .then(|| self.text(stmt.start).to_ascii_uppercase())
    }

    /// Whether the statement is in scope. The first token must be a `WORD`:
    /// a statement that starts with another token (a pragma, a bracket) is
    /// out of scope, which the text leaves open.
    pub fn in_scope(&self, stmt: &Range<usize>) -> bool {
        self.in_scope_with(stmt, &[])
    }

    /// Whether the statement is in scope with `extra` first words besides
    /// those of "Logical regions" (ABAP-FIX-008 adds `CASE`, `MESSAGE` and
    /// `WRITE`).
    pub fn in_scope_with(&self, stmt: &Range<usize>, extra: &[&str]) -> bool {
        if self.kind(stmt.start) != WORD {
            return false;
        }
        match self.keyword(stmt) {
            Some(first) => any(SCOPE, &first) || any(extra, &first),
            None => true,
        }
    }

    /// The tokens of `range` at depth 0: not inside any bracket, plain or
    /// nested, and no bracket token itself.
    pub fn at_depth_0(&self, range: Range<usize>) -> Vec<usize> {
        let mut out = Vec::new();
        let mut depth = 0u32;
        let mut j = range.start;
        while j < range.end {
            if self.nested_open(j) {
                j = self.skip_nested(j, range.end);
                continue;
            }
            match self.kind(j) {
                LPAREN => depth += 1,
                RPAREN => depth = depth.saturating_sub(1),
                _ if depth == 0 => out.push(j),
                _ => {}
            }
            j += 1;
        }
        out
    }

    /// The closing bracket of the opening bracket `open`, over brackets of
    /// every kind.
    pub fn matching_close(&self, open: usize) -> Option<usize> {
        let mut depth = 0i32;
        for j in open..self.step.tokens().len() {
            depth += match self.kind(j) {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => -1,
                _ => 0,
            };
            if depth == 0 {
                return Some(j);
            }
        }
        None
    }

    /// Whether token `i` is a name ("Terms", "Data object"): a `WORD` whose
    /// text does not start with a digit or a sign.
    pub fn is_name(&self, i: usize) -> bool {
        self.kind(i) == WORD
            && !self
                .text(i)
                .starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-')
    }

    /// The index after the data object ("Terms") that starts at token `i`,
    /// read forward: the head, selector pairs, at most one glued bracket.
    pub fn data_object(&self, i: usize) -> Option<usize> {
        let n = self.step.tokens().len();
        match self.kind(i) {
            WORD => {
                let inline = i + 1 < n && self.kind(i + 1) == LPAREN && self.glued(i + 1);
                if inline
                    && (self.text(i).eq_ignore_ascii_case("DATA")
                        || self.text(i).eq_ignore_ascii_case("FINAL"))
                {
                    return None;
                }
            }
            CHAR_LITERAL | STRING_LITERAL => {}
            _ => return None,
        }
        let mut j = i + 1;
        while j + 1 < n
            && self.kind(j) == SELECTOR
            && self.glued(j)
            && self.kind(j + 1) == WORD
            && self.glued(j + 1)
        {
            j += 2;
        }
        if j < n && self.kind(j) == LPAREN && self.glued(j) {
            let mut k = j + 1;
            while k < n
                && self.glued(k)
                && matches!(self.kind(k), WORD | CHAR_LITERAL | STRING_LITERAL)
            {
                k += 1;
            }
            if k > j + 1 && k < n && self.kind(k) == RPAREN && self.glued(k) {
                j = k + 1;
            }
        }
        Some(j)
    }

    /// The logical regions of a statement. A free `WHERE`, `WHILE` or
    /// `UNTIL` "inside a nested bracket" counts only when it stands at
    /// depth 0 of that bracket, not inside a plain bracket within it, and an
    /// `xsdbool` or `boolc` counts only when it is not glued to the token
    /// before it (not a method of that name). A statement with a verbatim
    /// token has none.
    pub fn regions(&self, stmt: &Range<usize>) -> Vec<Region> {
        let period = stmt.end - 1;
        if !self.in_scope(stmt) || stmt.clone().any(|i| self.kind(i) == OPAQUE) {
            return Vec::new();
        }
        let first = self.keyword(stmt);
        let first = first.as_deref();
        let mut starts = BTreeSet::new();
        // The statement opener at the second token.
        let id_form = first == Some("ASSERT") && self.free_is(stmt.start + 1, "ID");
        if matches!(first, Some("IF" | "ELSEIF" | "WHILE" | "CHECK"))
            || (first == Some("ASSERT") && !id_form)
        {
            starts.insert(stmt.start + 1);
        }
        let mut wait_done = false;
        let mut condition_done = false;
        // One entry per open bracket (whether it is nested), and the plain
        // depth inside each nested bracket, the statement itself first.
        let mut open: Vec<bool> = Vec::new();
        let mut plain: Vec<u32> = vec![0];
        for j in stmt.start..period {
            match self.kind(j) {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => {
                    let nested = self.nested_open(j);
                    open.push(nested);
                    if nested {
                        plain.push(0);
                    } else if let Some(d) = plain.last_mut() {
                        *d += 1;
                    }
                    continue;
                }
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => {
                    if open.pop() == Some(true) && plain.len() > 1 {
                        plain.pop();
                    } else if let Some(d) = plain.last_mut() {
                        *d = d.saturating_sub(1);
                    }
                    continue;
                }
                WORD => {}
                _ => continue,
            }
            let text = self.text(j);
            if !self.glued(j)
                && (text.eq_ignore_ascii_case("xsdbool") || text.eq_ignore_ascii_case("boolc"))
                && self.kind(j + 1) == LPAREN
                && self.glued(j + 1)
            {
                starts.insert(j + 2);
                continue;
            }
            if !self.free_word(j) {
                continue;
            }
            let word = text.to_ascii_uppercase();
            let top = plain.len() == 1;
            let depth0 = plain.last() == Some(&0);
            match word.as_str() {
                "UNTIL" if first == Some("WAIT") && top && depth0 && !wait_done => {
                    wait_done = true;
                    starts.insert(j + 1);
                }
                "CONDITION" if id_form && top && depth0 && !condition_done => {
                    condition_done = true;
                    starts.insert(j + 1);
                }
                "WHERE" if depth0 && (!top || first.is_some_and(|f| any(WHERE_STATEMENTS, f))) => {
                    starts.insert(j + 1);
                }
                "ON" | "HAVING" if matches!(first, Some("SELECT" | "WITH" | "OPEN")) => {
                    starts.insert(j + 1);
                }
                "WHEN" if j != stmt.start => {
                    starts.insert(j + 1);
                }
                "WHILE" | "UNTIL" if !top && depth0 => {
                    starts.insert(j + 1);
                }
                _ => {}
            }
        }
        starts
            .into_iter()
            .filter(|&s| s <= period)
            .map(|start| Region {
                start,
                end: self.region_end(start, period),
            })
            .collect()
    }

    /// The end of the region that starts at `start`: the first closer of an
    /// outer bracket, free opener or ender at depth 0, or the period.
    fn region_end(&self, start: usize, period: usize) -> usize {
        let mut depth = 0u32;
        let mut j = start;
        while j < period {
            match self.kind(j) {
                _ if self.nested_open(j) => {
                    j = self.skip_nested(j, period);
                    continue;
                }
                LPAREN => depth += 1,
                RPAREN if depth > 0 => depth -= 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_MIDDLE | TEMPLATE_TAIL => return j,
                WORD if depth == 0
                    && self.free_word(j)
                    && (any(OPENERS, self.text(j)) || any(ENDERS, self.text(j))) =>
                {
                    return j;
                }
                _ => {}
            }
            j += 1;
        }
        period
    }

    /// The regions of a statement with their level tokens, and for each
    /// token whether the region owns it: when regions overlap, a token
    /// belongs to the innermost one, the one that starts last.
    pub fn owned(&self, stmt: &Range<usize>) -> Vec<Owned> {
        let regions: Vec<(Region, Vec<usize>)> = self
            .regions(stmt)
            .into_iter()
            .map(|r| {
                let level = self.level(&r);
                (r, level)
            })
            .collect();
        regions
            .iter()
            .map(|(r, level)| Owned {
                region: r.clone(),
                own: level
                    .iter()
                    .map(|t| {
                        !regions
                            .iter()
                            .any(|(o, l)| o.start > r.start && l.binary_search(t).is_ok())
                    })
                    .collect(),
                level: level.clone(),
            })
            .collect()
    }

    /// The tokens of the region without those inside nested brackets.
    pub fn level(&self, r: &Region) -> Vec<usize> {
        let mut out = Vec::new();
        let mut j = r.start;
        while j < r.end {
            if self.nested_open(j) {
                j = self.skip_nested(j, r.end);
            } else {
                out.push(j);
                j += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regions_of(src: &str) -> Vec<String> {
        let step = Step::new(src.to_string()).unwrap();
        let t = Terms::new(&step);
        let mut out = Vec::new();
        for s in &step.statements {
            for r in t.regions(s) {
                let words: Vec<&str> = t.level(&r).iter().map(|&i| t.text(i)).collect();
                out.push(words.join(" "));
            }
        }
        out
    }

    #[test]
    fn regions_of_the_statement_openers() {
        assert_eq!(regions_of("CHECK: a EQ b, c NE d."), [": a EQ b , c NE d"]);
        assert_eq!(regions_of("ASSERT ID z CONDITION a EQ b."), ["a EQ b"]);
        assert_eq!(
            regions_of("ASSERT ID z FIELDS a EQ b."),
            Vec::<String>::new()
        );
        assert_eq!(regions_of("WAIT UNTIL a EQ b UP TO 5 SECONDS."), ["a EQ b"]);
        assert_eq!(
            regions_of("rv = xsdbool( lines( lt ) GT 0 )."),
            ["lines GT 0"]
        );
        assert_eq!(
            regions_of("x = COND #( WHEN a EQ b THEN 1 WHEN c EQ d THEN 2 ELSE 3 )."),
            ["a EQ b", "c EQ d"]
        );
        assert_eq!(regions_of("DATA ne TYPE i VALUE 1."), Vec::<String>::new());
    }
}
