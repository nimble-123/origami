//! The keys of the differences docs/REWRITES.md documents for ABAP-FIX-004
//! to ABAP-FIX-009 ("Differences from ABAP Cleaner 1.29.2"), for
//! `fix-compare`; the keys of ABAP-FIX-006 and ABAP-FIX-010 to ABAP-FIX-015
//! are in `fix_classify/p2.rs`.
//!
//! Each key tests its own condition on the statement as written (`input`),
//! on origami's output (`o`) and on ABAP Cleaner's (`c`, formatted by
//! origami too): a key is assigned only when what the specification says
//! about it holds, never because nothing else fits. The statements are
//! compared as token lists in upper case, so layout and letter case do not
//! matter. This module reads the specification's definitions ("Data
//! object", "Depth") anew; it does not call the rules.

use crate::fix_compare::{Stmt, UNEXPLAINED};
use origami_abap::kinds::*;
use std::ops::Range;

mod p2;
mod p3;
mod p4;
mod p5;
mod p6;
mod p7;
pub(crate) use p2::{Ctx, File};
pub(crate) use p4::align;
pub(crate) use p5::align as align_flow;
pub(crate) use p6::me_units;

impl Stmt {
    fn n(&self) -> usize {
        self.tokens.len()
    }
    fn t(&self, i: usize) -> &str {
        &self.tokens[i].0
    }
    fn glued(&self, i: usize) -> bool {
        self.tokens[i].1
    }
    fn kind(&self, i: usize) -> u16 {
        self.kinds[i]
    }
    fn period(&self) -> usize {
        self.n() - 1
    }
    /// The token texts without the `PRAGMA` tokens.
    fn plain(&self) -> Vec<&str> {
        (0..self.n())
            .filter(|&i| self.kind(i) != PRAGMA)
            .map(|i| self.t(i))
            .collect()
    }
    /// A `WORD` that is not glued to the token before it and not followed by
    /// a glued `(`, `[` or selector ("Name word").
    fn free(&self, i: usize) -> bool {
        self.kind(i) == WORD
            && !self.glued(i)
            && !(i + 1 < self.n()
                && self.glued(i + 1)
                && matches!(self.kind(i + 1), LPAREN | LBRACKET | SELECTOR))
    }
    fn free_is(&self, i: usize, w: &str) -> bool {
        self.free(i) && self.t(i) == w
    }
    fn has(&self, kind: u16) -> bool {
        self.kinds.contains(&kind)
    }
    /// The tokens of `range` at bracket depth 0, brackets themselves left out.
    fn at_depth_0(&self, range: Range<usize>) -> Vec<usize> {
        let mut depth = 0i32;
        let mut out = Vec::new();
        for i in range {
            match self.kind(i) {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => depth += 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => depth -= 1,
                TEMPLATE_MIDDLE => {}
                _ if depth == 0 => out.push(i),
                _ => {}
            }
        }
        out
    }
    /// The closing bracket of the opening bracket `open`.
    fn close_of(&self, open: usize) -> Option<usize> {
        let mut depth = 0i32;
        for i in open..self.n() {
            match self.kind(i) {
                LPAREN | LBRACKET | LBRACE | TEMPLATE_HEAD => depth += 1,
                RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(i);
            }
        }
        None
    }
}

/// The index after the data object that starts at token `i` ("Terms",
/// "Data object"): a head, selector pairs, at most one glued bracket of
/// words and literals.
fn data_object_end(s: &Stmt, i: usize) -> Option<usize> {
    let n = s.n();
    if i >= n {
        return None;
    }
    match s.kind(i) {
        WORD => {
            let inline = i + 1 < n && s.kind(i + 1) == LPAREN && s.glued(i + 1);
            if inline && matches!(s.t(i), "DATA" | "FINAL") {
                return None;
            }
        }
        CHAR_LITERAL | STRING_LITERAL => {}
        _ => return None,
    }
    let mut j = i + 1;
    while j + 1 < n
        && s.kind(j) == SELECTOR
        && s.glued(j)
        && s.kind(j + 1) == WORD
        && s.glued(j + 1)
    {
        j += 2;
    }
    if j < n && s.kind(j) == LPAREN && s.glued(j) {
        let mut k = j + 1;
        while k < n && s.glued(k) && matches!(s.kind(k), WORD | CHAR_LITERAL | STRING_LITERAL) {
            k += 1;
        }
        if k > j + 1 && k < n && s.kind(k) == RPAREN && s.glued(k) {
            j = k + 1;
        }
    }
    Some(j)
}

/// A head that is a name: a `WORD` not starting with a digit or a sign.
fn is_name(s: &Stmt, i: usize) -> bool {
    s.kind(i) == WORD
        && !s
            .t(i)
            .starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-')
}

/// Whether the data object `range` ends in a glued bracket whose content is
/// not one number (the offset and length of `x+off(len)` and `x(*)`).
fn length_is_not_a_number(s: &Stmt, range: Range<usize>) -> bool {
    let Some(open) = range.clone().find(|&i| s.kind(i) == LPAREN && s.glued(i)) else {
        return false;
    };
    let inner = open + 1..range.end - 1;
    !(inner.len() == 1 && s.t(inner.start).chars().all(|c| c.is_ascii_digit()))
}

fn no_pragmas(s: &Stmt, range: Range<usize>) -> Vec<String> {
    range
        .filter(|&i| s.kind(i) != PRAGMA)
        .map(|i| s.t(i).to_string())
        .collect()
}

/// The elements of a chain: its statement is `prefix : e1 , e2 .`; `None`
/// without a colon.
fn chain_elements(s: &Stmt) -> Option<usize> {
    let colon = (0..s.n()).find(|&i| s.kind(i) == COLON)?;
    let commas = s
        .at_depth_0(colon + 1..s.period())
        .into_iter()
        .filter(|&i| s.kind(i) == COMMA)
        .count();
    Some(commas + 1)
}

/// How many statements ABAP Cleaner makes of `s`: a chain of two or more
/// elements it splits (ABAP-FIX-004 and 005, option `ProcessChains`).
pub(crate) fn split_into(id: &str, s: &Stmt) -> usize {
    let lead = s.tokens.first().map_or("", |t| t.0.as_str());
    let own = match id {
        "ABAP-FIX-004" => lead == "MOVE",
        "ABAP-FIX-005" => matches!(lead, "ADD" | "SUBTRACT" | "MULTIPLY" | "DIVIDE"),
        "ABAP-FIX-010" => lead == "CREATE" && s.tokens.get(1).is_some_and(|t| t.0 == "OBJECT"),
        "ABAP-FIX-012" => lead == "CALL" && s.tokens.get(1).is_some_and(|t| t.0 == "METHOD"),
        "ABAP-FIX-040" => lead == "CONDENSE",
        "ABAP-FIX-041" => lead == "TRANSLATE",
        _ => false,
    };
    if own {
        chain_elements(s).unwrap_or(1)
    } else {
        1
    }
}

// ---- ABAP-FIX-004 ----------------------------------------------------------

/// `MOVE S TO D`, split at the token `t`: D, `=` or `?=`, S, without pragmas.
struct Move {
    t: usize,
    s: Range<usize>,
    d: Range<usize>,
}

fn move_split(s: &Stmt, t: usize) -> Option<Move> {
    let d_start = t + 1;
    let d_end = data_object_end(s, d_start)?;
    (is_name(s, d_start) && (d_end..s.period()).all(|i| s.kind(i) == PRAGMA)).then_some(Move {
        t,
        s: 1..t,
        d: d_start..d_end,
    })
}

fn move_tokens(s: &Stmt, m: &Move, exact: bool) -> Vec<String> {
    let mut out = no_pragmas(s, m.d.clone());
    out.push(if s.t(m.t) == "?TO" { "?=" } else { "=" }.into());
    if exact {
        out.extend(["EXACT", "#", "("].map(String::from));
    }
    out.extend(no_pragmas(s, m.s.clone()));
    if exact {
        out.push(")".into());
    }
    out.push(".".into());
    out
}

/// The `TO` or `?TO` words of a `MOVE` at depth 0.
fn move_tos(s: &Stmt) -> Vec<usize> {
    s.at_depth_0(1..s.period())
        .into_iter()
        .filter(|&i| s.free_is(i, "TO") || s.free_is(i, "?TO"))
        .collect()
}

fn is_move(s: &Stmt) -> bool {
    s.tokens.first().is_some_and(|t| t.0 == "MOVE")
        && s.kinds[0] == WORD
        && !s.has(COLON)
        && !s.has(COMMA)
}

fn classify_004(i: &Stmt, o: &Stmt, c: &Stmt, group: usize) -> &'static str {
    let unchanged = o.plain() == i.plain();
    if group > 1 && chain_elements(i).is_some_and(|n| n == group) && unchanged && !c.has(COLON) {
        return "chain";
    }
    if !is_move(i) {
        return UNEXPLAINED;
    }
    let tos = move_tos(i);
    // `exact`: `MOVE EXACT S TO D` becomes `D = EXACT #( S )`.
    if let [t] = tos[..]
        && unchanged
        && let Some(first) = (1..t).find(|&k| i.kind(k) != PRAGMA)
        && i.free_is(first, "EXACT")
        && let Some(m) = move_split(i, t)
    {
        let s_without = Move {
            s: first + 1..t,
            ..m
        };
        return if c.plain() == move_tokens(i, &s_without, true) {
            "exact"
        } else {
            UNEXPLAINED
        };
    }
    // `to-name`: two `TO` at depth 0; ABAP Cleaner reads one of them as the
    // keyword.
    if tos.len() == 2
        && unchanged
        && tos.iter().filter_map(|&t| move_split(i, t)).any(|m| {
            (1..m.t).any(|k| i.kind(k) != PRAGMA) && c.plain() == move_tokens(i, &m, false)
        })
    {
        return "to-name";
    }
    let [t] = tos[..] else {
        return UNEXPLAINED;
    };
    let Some(m) = move_split(i, t) else {
        return UNEXPLAINED;
    };
    let s_ok = (1..t)
        .find(|&k| i.kind(k) != PRAGMA)
        .is_some_and(|k| !i.free_is(k, "EXACT"));
    if !s_ok {
        return UNEXPLAINED;
    }
    let expected = move_tokens(i, &m, false);
    // `offset-target`: origami rewrites, ABAP Cleaner leaves the statement
    // because the length of the target is not a number.
    if o.plain() == expected && c.plain() == i.plain() && length_is_not_a_number(i, m.d.clone()) {
        return "offset-target";
    }
    // `comment`: condition 6 leaves the statement; ABAP Cleaner rewrites it.
    let z = m.d.end;
    let last_s = t - 1;
    let tr = |k: usize| i.trailing[k];
    let condition_6_fails = tr(0) || (tr(t) && tr(last_s)) || (i.glued(z) && (tr(last_s) || tr(t)));
    if unchanged && condition_6_fails && c.plain() == expected {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-005 ----------------------------------------------------------

/// `ADD S TO D`, `SUBTRACT S FROM D`, `MULTIPLY D BY S`, `DIVIDE D BY S`.
struct Calc {
    op: &'static str,
    word: usize,
    /// Whether the target comes second (`ADD`, `SUBTRACT`).
    target_second: bool,
    a: Range<usize>,
    b: Range<usize>,
}

impl Calc {
    fn d(&self) -> &Range<usize> {
        if self.target_second { &self.b } else { &self.a }
    }
    fn s(&self) -> &Range<usize> {
        if self.target_second { &self.a } else { &self.b }
    }
}

/// The words of the four statements: the joining word, the operator and
/// whether the target comes second.
fn calc_words(lead: &str) -> Option<(&'static str, &'static str, bool)> {
    Some(match lead {
        "ADD" => ("TO", "+", true),
        "SUBTRACT" => ("FROM", "-", true),
        "MULTIPLY" => ("BY", "*", false),
        "DIVIDE" => ("BY", "/", false),
        _ => return None,
    })
}

/// The statement read as the specification's pattern (conditions 1 to 4),
/// operands as data objects, the target's head a name.
fn calc_parse(s: &Stmt) -> Option<Calc> {
    let (word, op, target_second) = calc_words(s.t(0))?;
    if s.kind(0) != WORD || s.has(COLON) || s.has(COMMA) {
        return None;
    }
    let a_end = data_object_end(s, 1)?;
    s.free_is(a_end, word).then_some(())?;
    let b_end = data_object_end(s, a_end + 1)?;
    (b_end..s.period())
        .all(|i| s.kind(i) == PRAGMA)
        .then_some(())?;
    let c = Calc {
        op,
        word: a_end,
        target_second,
        a: 1..a_end,
        b: a_end + 1..b_end,
    };
    is_name(s, c.d().start).then_some(c)
}

fn calc_tokens(s: &Stmt, c: &Calc, long: bool) -> Vec<String> {
    let mut out = no_pragmas(s, c.d().clone());
    if long {
        out.push("=".into());
        out.extend(no_pragmas(s, c.d().clone()));
        out.push(c.op.into());
    } else {
        out.push(format!("{}=", c.op));
    }
    out.extend(no_pragmas(s, c.s().clone()));
    out.push(".".into());
    out
}

/// Condition 5 of ABAP-FIX-005 fails.
fn calc_comment_fails(s: &Stmt, c: &Calc) -> bool {
    let tr = |k: usize| s.trailing[k];
    let last_a = c.a.end - 1;
    tr(0)
        || (tr(c.word) && tr(last_a))
        || (c.target_second && s.glued(c.b.end) && (tr(last_a) || tr(c.word)))
}

fn classify_005(i: &Stmt, o: &Stmt, c: &Stmt, group: usize) -> &'static str {
    let unchanged = o.plain() == i.plain();
    if group > 1 && chain_elements(i).is_some_and(|n| n == group) && unchanged && !c.has(COLON) {
        return "chain";
    }
    let Some((word, op, target_second)) = calc_words(i.t(0)) else {
        return UNEXPLAINED;
    };
    if i.kind(0) != WORD || i.has(COLON) || i.has(COMMA) {
        return UNEXPLAINED;
    }
    if let Some(p) = calc_parse(i) {
        let short = calc_tokens(i, &p, false);
        let long = calc_tokens(i, &p, true);
        // `release-unset`: origami wrote the long form, ABAP Cleaner `op=`.
        if o.plain() == long && c.plain() == short {
            return "release-unset";
        }
        // `offset-target`: ABAP Cleaner leaves the statement.
        if o.plain() == short && c.plain() == i.plain() && length_is_not_a_number(i, p.d().clone())
        {
            return "offset-target";
        }
        // `comment`: condition 5 leaves the statement; ABAP Cleaner rewrites.
        if unchanged && calc_comment_fails(i, &p) && c.plain() == short {
            return "comment";
        }
        return UNEXPLAINED;
    }
    // The statement as `K X word Y` with the operands as written, pragmas
    // aside: `pragma` when a pragma stands from the keyword to the end of
    // the second operand and the operands are data objects, `expression-
    // operand` when one is not.
    let Some(j) = i
        .at_depth_0(1..i.period())
        .into_iter()
        .find(|&k| i.free_is(k, word))
    else {
        return UNEXPLAINED;
    };
    let end = (j + 1..i.period())
        .rev()
        .find(|&k| i.kind(k) != PRAGMA)
        .map_or(j + 1, |k| k + 1);
    let (x, y) = (1..j, j + 1..end);
    let (d, s) = if target_second {
        (y.clone(), x.clone())
    } else {
        (x.clone(), y.clone())
    };
    let mut expected = no_pragmas(i, d.clone());
    expected.push(format!("{op}="));
    expected.extend(no_pragmas(i, s));
    expected.push(".".into());
    if !unchanged || c.plain() != expected {
        return UNEXPLAINED;
    }
    let pragma_inside = (1..end).any(|k| i.kind(k) == PRAGMA);
    let objects = operand_is_data_object(i, &x) && operand_is_data_object(i, &y);
    if !objects {
        "expression-operand"
    } else if pragma_inside {
        "pragma"
    } else {
        UNEXPLAINED
    }
}

/// Whether the tokens `r` of `s`, pragmas left out, are one data object.
fn operand_is_data_object(s: &Stmt, r: &Range<usize>) -> bool {
    let idx: Vec<usize> = r.clone().filter(|&k| s.kind(k) != PRAGMA).collect();
    let own = s.slice(&idx);
    own.n() > 0 && data_object_end(&own, 0) == Some(own.n())
}

// ---- ABAP-FIX-007 ----------------------------------------------------------

/// The plain brackets `( … )` of the statement: a `(` that is not glued and
/// whose next token is not `SELECT`, with its `)`.
fn plain_pairs(s: &Stmt) -> Vec<(usize, usize)> {
    (0..s.n())
        .filter(|&l| {
            s.kind(l) == LPAREN && !s.glued(l) && !(l + 1 < s.n() && s.free_is(l + 1, "SELECT"))
        })
        .filter_map(|l| s.close_of(l).map(|m| (l, m)))
        .collect()
}

/// The pairs of `i` whose removal gives `out`, if there is such a set (at
/// most 14 candidate pairs are tried).
fn removed_pairs(i: &Stmt, out: &[&str]) -> Option<Vec<(usize, usize)>> {
    let pairs = plain_pairs(i);
    if pairs.len() > 14 {
        return None;
    }
    (0u32..1 << pairs.len()).find_map(|mask| {
        let set: Vec<(usize, usize)> = (0..pairs.len())
            .filter(|&k| mask >> k & 1 == 1)
            .map(|k| pairs[k])
            .collect();
        let kept: Vec<&str> = (0..i.n())
            .filter(|&k| !set.iter().any(|&(l, m)| k == l || k == m))
            .map(|k| i.t(k))
            .collect();
        (kept == out).then_some(set)
    })
}

fn is_bool_bracket(i: &Stmt, open: usize) -> bool {
    open >= 1
        && i.kind(open) == LPAREN
        && i.glued(open)
        && matches!(i.t(open - 1), "XSDBOOL" | "BOOLC")
}

fn classify_007(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let (ot, ct): (Vec<&str>, Vec<&str>) = (
        o.tokens.iter().map(|t| t.0.as_str()).collect(),
        c.tokens.iter().map(|t| t.0.as_str()).collect(),
    );
    let (Some(ro), Some(rc)) = (removed_pairs(i, &ot), removed_pairs(i, &ct)) else {
        return UNEXPLAINED;
    };
    // kept by ABAP Cleaner, removed by origami
    let by_origami: Vec<(usize, usize)> = ro.iter().filter(|p| !rc.contains(p)).copied().collect();
    // removed by ABAP Cleaner, kept by origami
    let by_cleaner: Vec<(usize, usize)> = rc.iter().filter(|p| !ro.contains(p)).copied().collect();
    if by_origami.is_empty() == by_cleaner.is_empty() {
        return UNEXPLAINED;
    }
    let one = |pairs: &[(usize, usize)], key: &dyn Fn(usize, usize) -> Option<&'static str>| {
        let keys: Vec<Option<&'static str>> = pairs.iter().map(|&(l, m)| key(l, m)).collect();
        match keys.first() {
            Some(Some(k)) if keys.iter().all(|x| x == &Some(*k)) => *k,
            _ => UNEXPLAINED,
        }
    };
    if !by_cleaner.is_empty() {
        // `comment`: condition 6 leaves the pair.
        return one(&by_cleaner, &|l, m| {
            let tr = |k: usize| i.trailing[k];
            let fails = (tr(l) && tr(l - 1))
                || (tr(m) && tr(m - 1))
                || (i.glued(m + 1) && (i.leading[m] || tr(m - 1)));
            fails.then_some("comment")
        });
    }
    one(&by_origami, &|l, m| {
        // `bool-eq`: directly inside `xsdbool( )` or `boolc( )`, with a
        // comparison `=` at depth 0 in the content.
        if is_bool_bracket(i, l - 1) && i.close_of(l - 1) == Some(m + 1) {
            let eq = i
                .at_depth_0(l + 1..m)
                .into_iter()
                .any(|k| i.free_is(k, "="));
            if eq {
                return Some("bool-eq");
            }
        }
        // `not-logical`: the brackets of an operand after `WHEN` of a
        // `SWITCH`, the condition of an obsolete `WHILE … VARY`, and the
        // operand of `EXISTS`.
        let switch_when = l >= 1 && i.t(l - 1) == "WHEN" && (0..l).any(|k| i.free_is(k, "SWITCH"));
        let while_vary = l == 1 && i.t(0) == "WHILE" && i.t(m + 1) == "VARY";
        let exists = i.t(l + 1) == "EXISTS";
        if switch_when || while_vary || exists {
            return Some("not-logical");
        }
        // `nested`: inside brackets that ABAP Cleaner and origami both
        // removed, outside ABAP SQL.
        let sql = matches!(i.t(0), "SELECT" | "WITH" | "OPEN");
        let outer = plain_pairs(i)
            .into_iter()
            .any(|(pl, pm)| pl < l && m < pm && ro.contains(&(pl, pm)) && rc.contains(&(pl, pm)));
        (outer && !sql).then_some("nested")
    })
}

// ---- ABAP-FIX-008 ----------------------------------------------------------

/// The words in front of which the specification's scope starts a
/// statement: those of "Logical regions" and `CASE`, `MESSAGE`, `WRITE`.
const SCOPE_008: &[&str] = &[
    "IF", "ELSEIF", "WHILE", "CHECK", "ASSERT", "WAIT", "LOOP", "DELETE", "MODIFY", "SELECT",
    "WITH", "OPEN", "UPDATE", "RETURN", "APPEND", "INSERT", "CALL", "RAISE", "READ", "CASE",
    "MESSAGE", "WRITE",
];

/// Condition 1 of ABAP-FIX-008: the statement's first token is in name
/// position, or in keyword position with a word of the list.
fn in_scope_008(s: &Stmt) -> bool {
    s.kinds.first() == Some(&WORD)
        && s.lead
            .as_ref()
            .is_none_or(|w| SCOPE_008.contains(&w.as_str()))
}

/// The `EXPORTING` tokens of `i` whose removal gives `out`.
fn removed_exporting(i: &Stmt, out: &[&str]) -> Option<Vec<usize>> {
    let all: Vec<usize> = (0..i.n()).filter(|&k| i.t(k) == "EXPORTING").collect();
    if all.len() > 14 {
        return None;
    }
    (0u32..1 << all.len()).find_map(|mask| {
        let set: Vec<usize> = (0..all.len())
            .filter(|&k| mask >> k & 1 == 1)
            .map(|k| all[k])
            .collect();
        let kept: Vec<&str> = (0..i.n())
            .filter(|k| !set.contains(k))
            .map(|k| i.t(k))
            .collect();
        (kept == out).then_some(set)
    })
}

fn classify_008(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let (ot, ct): (Vec<&str>, Vec<&str>) = (
        o.tokens.iter().map(|t| t.0.as_str()).collect(),
        c.tokens.iter().map(|t| t.0.as_str()).collect(),
    );
    let (Some(ro), Some(rc)) = (removed_exporting(i, &ot), removed_exporting(i, &ct)) else {
        return UNEXPLAINED;
    };
    let extra: Vec<usize> = rc.iter().filter(|k| !ro.contains(k)).copied().collect();
    if extra.is_empty() || ro.iter().any(|k| !rc.contains(k)) {
        return UNEXPLAINED;
    }
    let key = |e: usize| {
        let next_to_pragma =
            (e >= 1 && i.kind(e - 1) == PRAGMA) || (e + 1 < i.n() && i.kind(e + 1) == PRAGMA);
        if next_to_pragma {
            "pragma"
        } else if !in_scope_008(i) {
            "out-of-scope"
        } else {
            UNEXPLAINED
        }
    };
    let first = key(extra[0]);
    if extra.iter().all(|&e| key(e) == first) {
        first
    } else {
        UNEXPLAINED
    }
}

// ---- ABAP-FIX-009 ----------------------------------------------------------

/// A token that starts with `!` and has an underscore in the rest.
fn escaped_with_underscore(t: &str) -> bool {
    t.strip_prefix('!').is_some_and(|n| n.contains('_'))
}

fn classify_009(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    if o.n() != c.n() || o.n() != i.n() {
        return UNEXPLAINED;
    }
    let (mut added, mut plain, mut kept_with_underscore) = (false, false, Vec::new());
    for k in 0..o.n() {
        let (x, y) = (o.t(k), c.t(k));
        if x == y {
            continue;
        }
        if y.strip_prefix('!') == Some(x) && !x.starts_with('!') {
            added = true;
        } else if x.strip_prefix('!') == Some(y) {
            if escaped_with_underscore(x) {
                kept_with_underscore.push(k);
            } else {
                plain = true;
            }
        } else {
            return UNEXPLAINED;
        }
    }
    // `comment`: ABAP Cleaner removes `!` from names of a run that origami
    // left because a comment stands between its candidates.
    let comment_run = |k: usize| {
        let neighbour = |n: usize| escaped_with_underscore(o.t(n));
        (k >= 1 && neighbour(k - 1) && (o.trailing[k - 1] || o.leading[k]))
            || (k + 1 < o.n() && neighbour(k + 1) && (o.trailing[k] || o.leading[k + 1]))
    };
    if added {
        // a statement where ABAP Cleaner also removes a `!` origami leaves
        // counts as `add-escape` too
        "add-escape"
    } else if !kept_with_underscore.is_empty() {
        if !plain && kept_with_underscore.iter().all(|&k| comment_run(k)) {
            "comment"
        } else {
            UNEXPLAINED
        }
    } else if plain {
        "plain-name"
    } else {
        UNEXPLAINED
    }
}

/// The key of one statement that differs; `group` is the number of
/// statements ABAP Cleaner made of it, `f` the file the statement is in.
pub(crate) fn classify(
    id: &str,
    i: &Stmt,
    o: &Stmt,
    c: &Stmt,
    group: usize,
    f: &File,
) -> &'static str {
    match id {
        "ABAP-FIX-006" => p2::classify_006(i, o, c),
        "ABAP-FIX-010" => p2::classify_010(i, o, c, group, f),
        "ABAP-FIX-011" => p2::classify_011(i, o, c),
        "ABAP-FIX-012" => p2::classify_012(i, o, c, group, f),
        "ABAP-FIX-013" => p2::classify_013(i, o, c, f),
        "ABAP-FIX-014" => p2::classify_014(i, o, c, f),
        "ABAP-FIX-015" => p2::classify_015(i, o, c),
        "ABAP-FIX-016" => p3::classify_016(i, o, c),
        "ABAP-FIX-017" => p3::classify_017(i, o, c),
        "ABAP-FIX-018" => p7::classify_018(i, o, c, f),
        "ABAP-FIX-019" => p7::classify_019(i, o, c, f),
        "ABAP-FIX-020" => p3::classify_020(i, o, c),
        "ABAP-FIX-021" => p3::classify_021(i, o, c),
        "ABAP-FIX-022" => p4::classify_022(i, o, c, f),
        "ABAP-FIX-023" => p4::classify_023(i, o, c, f),
        "ABAP-FIX-024" => p4::classify_024(i, o, c, f),
        "ABAP-FIX-025" => p4::classify_025(i, o, c),
        "ABAP-FIX-026" => p4::classify_026(i, o, c),
        "ABAP-FIX-027" | "ABAP-FIX-028" => p5::classify_check(id, i, o, c, group, f),
        "ABAP-FIX-029" => p5::classify_029(i, o, c, f),
        "ABAP-FIX-030" | "ABAP-FIX-031" => p5::classify_if_block(id, i, o, c, f),
        "ABAP-FIX-040" | "ABAP-FIX-041" => p6::classify_text(id, i, o, c, f),
        "ABAP-FIX-042" => p6::classify_042(i, o, c, f),
        "ABAP-FIX-004" => classify_004(i, o, c, group),
        "ABAP-FIX-005" => classify_005(i, o, c, group),
        "ABAP-FIX-007" => classify_007(i, o, c),
        "ABAP-FIX-008" => classify_008(i, o, c),
        "ABAP-FIX-009" => classify_009(i, o, c),
        _ => UNEXPLAINED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_compare::statements;

    /// The closing statement a source that opens a block needs.
    fn closer_of(src: &str) -> &'static str {
        match src.split_whitespace().next() {
            Some("IF") => "\nENDIF.",
            Some("WHILE") => "\nENDWHILE.",
            _ => "",
        }
    }

    /// The statements of `src` as one.
    fn st(src: &str) -> Stmt {
        let closer = closer_of(src);
        Stmt::merge(&statements(&format!("{src}{closer}")).expect("a source that parses"))
    }

    /// The key of the change from `i` to `o` (origami) and `c` (ABAP Cleaner).
    fn key(id: &str, i: &str, o: &str, c: &str) -> &'static str {
        let si = st(i);
        let group = if split_into(id, &si) > 1 {
            statements(c).unwrap().len()
        } else {
            1
        };
        let src = format!("{i}{}", closer_of(i));
        let stmts = statements(&src).expect("a source that parses");
        let ctx = Ctx::new(&src, &stmts).expect("a structure");
        let file = File {
            stmts: &stmts,
            k: 0,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        classify(id, &si, &st(o), &st(c), group, &file)
    }

    #[test]
    fn keys_of_abap_fix_004() {
        let k = |i, o, c| key("ABAP-FIX-004", i, o, c);
        let chain = "MOVE: a TO b, c TO d.";
        assert_eq!(k(chain, chain, "b = a.\nd = c.\n"), "chain");
        // a chain of one is ABAP-FIX-003's, not one of these chains
        assert_eq!(k("MOVE: a TO b.", "MOVE: a TO b.", "b = a."), UNEXPLAINED);
        let exact = "MOVE EXACT a TO b.";
        assert_eq!(k(exact, exact, "b = EXACT #( a )."), "exact");
        assert_eq!(k(exact, exact, "b = a."), UNEXPLAINED);
        let commented = "MOVE a \" c\n  TO b.";
        assert_eq!(k(commented, commented, "b = a \" c\n  ."), "comment");
        // nothing stops origami here
        assert_eq!(k("MOVE a TO b.", "MOVE a TO b.", "b = a."), UNEXPLAINED);
        assert_eq!(
            k("MOVE a TO lv_x(*).", "lv_x(*) = a.", "MOVE a TO lv_x(*)."),
            "offset-target"
        );
        assert_eq!(
            k(
                "MOVE a TO lv_x+lv_off(lv_len).",
                "lv_x+lv_off(lv_len) = a.",
                "MOVE a TO lv_x+lv_off(lv_len)."
            ),
            "offset-target"
        );
        // a numeric length is left by neither
        assert_eq!(
            k("MOVE a TO lv_x(2).", "lv_x(2) = a.", "MOVE a TO lv_x(2)."),
            UNEXPLAINED
        );
        assert_eq!(k("MOVE to TO b.", "MOVE to TO b.", "b = to."), "to-name");
        assert_eq!(k("MOVE a TO to.", "MOVE a TO to.", "to = a."), "to-name");
        assert_eq!(k("MOVE a TO to.", "MOVE a TO to.", "a = to."), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_005() {
        let k = |i, o, c| key("ABAP-FIX-005", i, o, c);
        let chain = "ADD: 1 TO a, 2 TO b.";
        assert_eq!(k(chain, chain, "a += 1.\nb += 2.\n"), "chain");
        let expr = "ADD a + b TO c.";
        assert_eq!(k(expr, expr, "c += a + b."), "expression-operand");
        let call = "DIVIDE a BY get( ).";
        assert_eq!(k(call, call, "a /= get( )."), "expression-operand");
        assert_eq!(k(expr, expr, "c += a."), UNEXPLAINED);
        let pragma = "ADD 1 ##NEEDED TO x.";
        assert_eq!(k(pragma, pragma, "x += 1 ##NEEDED."), "pragma");
        let commented = "ADD 1 \" c\n  TO x.";
        assert_eq!(k(commented, commented, "x += 1 \" c\n  ."), "comment");
        assert_eq!(
            k(
                "ADD 1 TO x+off(len).",
                "x+off(len) += 1.",
                "ADD 1 TO x+off(len)."
            ),
            "offset-target"
        );
        assert_eq!(k("ADD 1 TO x.", "x = x + 1.", "x += 1."), "release-unset");
        assert_eq!(
            k("MULTIPLY x BY 2.", "x = x * 2.", "x *= 2."),
            "release-unset"
        );
        assert_eq!(k("ADD 1 TO x.", "x += 1.", "x = x + 1."), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_007() {
        let k = |i, o, c| key("ABAP-FIX-007", i, o, c);
        assert_eq!(
            k(
                "x = xsdbool( ( a = b ) ).",
                "x = xsdbool( a = b ).",
                "x = xsdbool( ( a = b ) )."
            ),
            "bool-eq"
        );
        // a comparison with < is removed by both: this is no difference
        assert_eq!(
            k(
                "x = xsdbool( ( a < b ) ).",
                "x = xsdbool( a < b ).",
                "x = xsdbool( ( a < b ) )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                "x = SWITCH #( a WHEN ( b + c ) THEN 1 ).",
                "x = SWITCH #( a WHEN b + c THEN 1 ).",
                "x = SWITCH #( a WHEN ( b + c ) THEN 1 )."
            ),
            "not-logical"
        );
        assert_eq!(
            k(
                "WHILE ( a = b ) VARY i FROM 1 NEXT i.",
                "WHILE a = b VARY i FROM 1 NEXT i.",
                "WHILE ( a = b ) VARY i FROM 1 NEXT i."
            ),
            "not-logical"
        );
        assert_eq!(
            k(
                "IF ( EXISTS ( a ) ).",
                "IF EXISTS ( a ).",
                "IF ( EXISTS ( a ) )."
            ),
            "not-logical"
        );
        assert_eq!(
            k(
                "IF ( a = xsdbool( ( b < c ) ) ).",
                "IF a = xsdbool( b < c ).",
                "IF a = xsdbool( ( b < c ) )."
            ),
            "nested"
        );
        let commented = "IF ( a = b \" c\n  ).";
        assert_eq!(k(commented, commented, "IF a = b \" c\n  ."), "comment");
        // origami kept brackets that ABAP Cleaner removed, without a reason
        assert_eq!(
            k("IF ( a = b ).", "IF ( a = b ).", "IF a = b."),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_008() {
        let k = |i, o, c| key("ABAP-FIX-008", i, o, c);
        let a = "lo->m( ##PRAGMA EXPORTING a = 1 ).";
        assert_eq!(k(a, a, "lo->m( ##PRAGMA a = 1 )."), "pragma");
        let b = "lo->m( EXPORTING ##PRAGMA a = 1 ).";
        assert_eq!(k(b, b, "lo->m( ##PRAGMA a = 1 )."), "pragma");
        let d = "DATA x TYPE i VALUE lo->m( EXPORTING a = 1 ).";
        assert_eq!(
            k(d, d, "DATA x TYPE i VALUE lo->m( a = 1 )."),
            "out-of-scope"
        );
        let m = "my_macro lo->m( EXPORTING a = 1 ).";
        assert_eq!(k(m, m, "my_macro lo->m( a = 1 )."), "out-of-scope");
        // in scope, no pragma: origami should have rewritten it
        let e = "lo->m( EXPORTING a = 1 ).";
        assert_eq!(k(e, e, "lo->m( a = 1 )."), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_009() {
        let k = |i, o, c| key("ABAP-FIX-009", i, o, c);
        assert_eq!(
            k(
                "METHODS m IMPORTING !iv_a TYPE i text TYPE string.",
                "METHODS m IMPORTING iv_a TYPE i text TYPE string.",
                "METHODS m IMPORTING iv_a TYPE i !text TYPE string."
            ),
            "add-escape"
        );
        let i = "METHODS m IMPORTING !textid TYPE i.";
        assert_eq!(k(i, i, "METHODS m IMPORTING textid TYPE i."), "plain-name");
        // a name with an underscore that origami left and ABAP Cleaner removed
        let i = "METHODS m IMPORTING VALUE(!iv_a) TYPE i.";
        assert_eq!(
            k(i, i, "METHODS m IMPORTING VALUE(iv_a) TYPE i."),
            UNEXPLAINED
        );
        // a comment between the candidates of a run
        let i = "METHODS m FOR EVENT e OF c IMPORTING !a_b \" c\n  !c_d.";
        assert_eq!(
            k(
                i,
                i,
                "METHODS m FOR EVENT e OF c IMPORTING a_b \" c\n  c_d."
            ),
            "comment"
        );
    }
}
