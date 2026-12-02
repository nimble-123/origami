//! The keys of ABAP-FIX-016, 017, 020 and 021 ("Differences from ABAP Cleaner
//! 1.29.2" in docs/REWRITES.md), for `fix-compare`.
//!
//! As in the sibling modules, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`), from the specification's definitions read anew from the
//! tokens; the rules are not called. Where several conditions of a rule fail
//! in one statement, the key of the first in the order of the conditions gets
//! it.

use super::p2::{same, strings, tail_start, tx, without_pragmas};
use super::*;

// ---- ABAP-FIX-016 ----------------------------------------------------------

/// The additions after `DEFINITION` (token 2) up to the tail, as rank and
/// tokens; `None` when a word is no addition.
fn additions_016(s: &Stmt) -> Option<Vec<(u8, Range<usize>)>> {
    let tail = tail_start(s);
    let word = |k: usize, w: &str| k < tail && s.free_is(k, w) && !s.glued(k);
    let plain = |k: usize| k < tail && s.kind(k) == WORD && !s.glued(k);
    let mut out = Vec::new();
    let mut i = 3;
    while i < tail {
        let (rank, len) = if word(i, "PUBLIC") {
            (1, 1)
        } else if word(i, "INHERITING") && word(i + 1, "FROM") && plain(i + 2) {
            (2, 3)
        } else if word(i, "ABSTRACT") {
            (3, 1)
        } else if word(i, "FINAL") {
            (4, 1)
        } else if word(i, "CREATE")
            && ["PUBLIC", "PROTECTED", "PRIVATE"]
                .iter()
                .any(|w| word(i + 1, w))
        {
            (5, 2)
        } else if word(i, "SHARED") && word(i + 1, "MEMORY") && word(i + 2, "ENABLED") {
            (6, 3)
        } else if word(i, "FOR") && word(i + 1, "TESTING") {
            (7, 2)
        } else if word(i, "RISK")
            && word(i + 1, "LEVEL")
            && ["CRITICAL", "DANGEROUS", "HARMLESS"]
                .iter()
                .any(|w| word(i + 2, w))
        {
            (8, 3)
        } else if word(i, "DURATION") && ["SHORT", "MEDIUM", "LONG"].iter().any(|w| word(i + 1, w))
        {
            (9, 2)
        } else if word(i, "FOR")
            && (word(i + 1, "BEHAVIOR") || word(i + 1, "EVENTS"))
            && word(i + 2, "OF")
            && plain(i + 3)
        {
            (10, 4)
        } else if word(i, "FRIENDS") || (word(i, "GLOBAL") && word(i + 1, "FRIENDS")) {
            let first = if word(i, "FRIENDS") { i + 1 } else { i + 2 };
            if first >= tail || !(first..tail).all(plain) {
                return None;
            }
            out.push((11, i..tail));
            break;
        } else {
            return None;
        };
        out.push((rank, i..i + len));
        i += len;
    }
    let mut ranks: Vec<u8> = out.iter().map(|a| a.0).collect();
    ranks.sort_unstable();
    ranks.windows(2).all(|w| w[0] != w[1]).then_some(out)
}

pub(super) fn classify_016(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    if i.t(0) != "CLASS" || tx(i, 2) != "DEFINITION" || i.has(COLON) || i.has(COMMA) {
        return UNEXPLAINED;
    }
    // the additions, without the pragmas, in the order of their ranks
    let (q, _) = without_pragmas(i);
    let Some(mut adds) = additions_016(&q) else {
        return UNEXPLAINED;
    };
    adds.sort_by_key(|a| a.0);
    let mut expected = strings(&q, 0..3);
    for (_, r) in &adds {
        expected.extend(strings(&q, r.clone()));
    }
    expected.push(".".into());
    let tail = tail_start(i);
    let pragma_inside = (3..tail).any(|k| i.kind(k) == PRAGMA);
    // `pragma`: ABAP Cleaner reorders around a pragma, origami leaves it
    if pragma_inside && o.plain() == i.plain() && same(c.plain(), &expected) {
        return "pragma";
    }
    // `comment`: ABAP Cleaner leaves a comment in front of the period,
    // origami rewrites what no comment is attached to
    let comment = (2..i.period()).any(|k| i.trailing[k]) || i.leading[i.period()];
    if comment && !pragma_inside && same(o.plain(), &expected) && c.plain() == i.plain() {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-017 ----------------------------------------------------------

/// The methods and their lead parameters, as in the specification's table.
const METHODS_017: &[(&[&str], &[&str])] = &[
    (
        &[
            "ASSERT_EQUALS",
            "ASSERT_EQUALS_FLOAT",
            "ASSERT_DIFFERS",
            "ASSERT_CHAR_CP",
            "ASSERT_CHAR_NP",
        ],
        &["EXP", "ACT"],
    ),
    (
        &["ASSERT_THAT", "ASSUME_THAT"],
        &["EXP", "ACT", "ACT_AS_TEXT"],
    ),
    (&["ASSERT_NUMBER_BETWEEN"], &["LOWER", "UPPER", "NUMBER"]),
    (
        &["ASSERT_TEXT_MATCHES", "ASSERT_TEXT_NOT_MATCHES"],
        &["PATTERN", "TEXT"],
    ),
    (
        &["ASSERT_TABLE_CONTAINS", "ASSERT_TABLE_NOT_CONTAINS"],
        &["LINE", "TABLE"],
    ),
    (
        &["ASSERT_SUBRC", "ASSERT_RETURN_CODE", "ASSUME_RETURN_CODE"],
        &["EXP", "ACT"],
    ),
];

/// The names and the values of an assignment list.
pub(super) fn list(s: &Stmt, range: Range<usize>) -> Option<Vec<(usize, Range<usize>)>> {
    let names: Vec<usize> = s
        .at_depth_0(range.clone())
        .into_iter()
        .filter(|&k| s.kind(k) == WORD && !s.glued(k) && k + 1 < range.end && s.free_is(k + 1, "="))
        .collect();
    if names.first() != Some(&range.start) {
        return None;
    }
    let mut out = Vec::new();
    for (n, &name) in names.iter().enumerate() {
        let end = names.get(n + 1).copied().unwrap_or(range.end);
        if end <= name + 2 {
            return None;
        }
        out.push((name, name + 2..end));
    }
    Some(out)
}

pub(super) fn is_constant(s: &Stmt, r: &Range<usize>) -> bool {
    r.len() == 1
        && match s.kind(r.start) {
            CHAR_LITERAL | STRING_LITERAL => {
                !(r.end < s.n() && s.kind(r.end) == LPAREN && s.glued(r.end))
            }
            TEMPLATE_FULL => true,
            WORD => {
                let t = s.t(r.start);
                t.strip_prefix('-')
                    .unwrap_or(t)
                    .starts_with(|ch: char| ch.is_ascii_digit())
            }
            _ => false,
        }
}

pub(super) fn is_data_object(s: &Stmt, r: &Range<usize>) -> bool {
    !r.is_empty() && data_object_end(s, r.start) == Some(r.end)
}

fn is_fallible(s: &Stmt, r: &Range<usize>) -> bool {
    s.t(r.start).starts_with('<')
        || r.clone().any(|k| {
            (s.kind(k) == SELECTOR && s.t(k) == "->") || (s.kind(k) == WORD && s.t(k).contains('+'))
        })
        || (is_name(s, r.start) && s.kind(r.end - 1) == RPAREN)
}

fn commute(s: &Stmt, a: &Range<usize>, b: &Range<usize>) -> bool {
    if is_constant(s, a) || is_constant(s, b) {
        return true;
    }
    if !(is_data_object(s, a) && is_data_object(s, b)) {
        return false;
    }
    if !is_fallible(s, a) || !is_fallible(s, b) {
        return true;
    }
    let simple = |r: &Range<usize>| {
        s.t(r.start).starts_with('<')
            && !r.clone().any(|k| {
                matches!(s.kind(k), SELECTOR | LPAREN)
                    || (s.kind(k) == WORD && s.t(k).contains('+'))
            })
    };
    let var = |r: &Range<usize>| s.t(r.start).split('-').next().unwrap_or("").to_string();
    simple(a) && simple(b) && var(a) == var(b)
}

pub(super) fn classify_017(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    // `X=>method( [EXPORTING] p1 = a1 … )` as the whole statement
    if i.has(COLON) || i.has(COMMA) || i.kind(0) != WORD {
        return UNEXPLAINED;
    }
    let Some(sel) = (1..i.n()).find(|&k| i.kind(k) == SELECTOR && matches!(i.t(k), "=>" | "->"))
    else {
        return UNEXPLAINED;
    };
    let method = sel + 1;
    let open = sel + 2;
    let tail = tail_start(i);
    if open >= tail
        || i.kind(method) != WORD
        || i.kind(open) != LPAREN
        || !i.glued(open)
        || i.close_of(open) != Some(tail - 1)
        || data_object_end(i, 0) != Some(open)
    {
        return UNEXPLAINED;
    }
    let Some((_, leads)) = METHODS_017
        .iter()
        .find(|(names, _)| names.contains(&i.t(method)))
    else {
        return UNEXPLAINED;
    };
    let first = if i.free_is(open + 1, "EXPORTING") {
        open + 2
    } else {
        open + 1
    };
    let Some(params) = list(i, first..tail - 1) else {
        return UNEXPLAINED;
    };
    let names: Vec<&str> = params.iter().map(|p| i.t(p.0)).collect();
    // the new order: the lead parameters, then the others
    let mut order: Vec<usize> = leads
        .iter()
        .filter_map(|l| names.iter().position(|n| n == l))
        .collect();
    let others: Vec<usize> = (0..params.len()).filter(|k| !order.contains(k)).collect();
    order.extend(others);
    if order.iter().enumerate().all(|(k, &p)| k == p) {
        return UNEXPLAINED;
    }
    let mut expected = strings(i, 0..first);
    for &k in &order {
        expected.extend(strings(i, params[k].0..params[k].1.end));
    }
    expected.extend(strings(i, tail - 1..i.period() + 1));
    if o.plain() != i.plain() || !same(c.plain(), &expected) {
        return UNEXPLAINED;
    }
    // `own-class`: another class than `cl_abap_unit_assert`
    if i.t(0) != "CL_ABAP_UNIT_ASSERT" || i.t(sel) != "=>" {
        return "own-class";
    }
    // `side-effect`: two parameters whose order the new order reverses do
    // not commute
    let mut new_pos = vec![0; params.len()];
    for (at, &k) in order.iter().enumerate() {
        new_pos[k] = at;
    }
    for a in 0..params.len() {
        for b in a + 1..params.len() {
            if new_pos[a] > new_pos[b] && !commute(i, &params[a].1, &params[b].1) {
                return "side-effect";
            }
        }
    }
    // `comment` and `pragma`: in the range from the first to the last
    // parameter that changes its place
    let moved: Vec<usize> = (0..order.len()).filter(|&k| order[k] != k).collect();
    let (p, q) = (moved[0], moved[moved.len() - 1]);
    let range = params[p].0..params[q].1.end;
    if range.clone().any(|k| i.kind(k) == PRAGMA) {
        return "pragma";
    }
    if range.clone().any(|k| i.leading[k]) {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-020 ----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Literal,
    Template,
    Data,
}

#[derive(Clone)]
struct Op {
    range: Range<usize>,
    kind: Kind,
}

/// A chain read from the tokens, with what the conditions need.
struct Chain {
    ops: Vec<Op>,
}

/// The operand at token `i`; `period` ends the statement.
fn operand(s: &Stmt, i: usize, period: usize) -> Option<Op> {
    let glued_paren = i + 1 < period && s.kind(i + 1) == LPAREN && s.glued(i + 1);
    match s.kind(i) {
        CHAR_LITERAL | STRING_LITERAL if !glued_paren => Some(Op {
            range: i..i + 1,
            kind: Kind::Literal,
        }),
        TEMPLATE_FULL => Some(Op {
            range: i..i + 1,
            kind: Kind::Template,
        }),
        TEMPLATE_HEAD => {
            let close = s.close_of(i)?;
            (s.kind(close) == TEMPLATE_TAIL && close < period).then_some(Op {
                range: i..close + 1,
                kind: Kind::Template,
            })
        }
        WORD | CHAR_LITERAL | STRING_LITERAL => {
            if s.kind(i) == WORD
                && (crate::fix_compare::RESERVED.contains(&s.t(i)) && s.free(i)
                    || matches!(
                        s.t(i),
                        "NEW"
                            | "VALUE"
                            | "CONV"
                            | "CORRESPONDING"
                            | "CAST"
                            | "REF"
                            | "EXACT"
                            | "REDUCE"
                            | "FILTER"
                            | "COND"
                            | "SWITCH"
                            | "&&"
                            | "&"
                    ))
            {
                return None;
            }
            let end = data_object_end(s, i)?;
            let complete = end >= period || !s.glued(end) || matches!(s.kind(end), PERIOD | COMMA);
            (end <= period && complete).then_some(Op {
                range: i..end,
                kind: Kind::Data,
            })
        }
        _ => None,
    }
}

fn concat(s: &Stmt, i: usize) -> bool {
    s.free_is(i, "&&") && !s.glued(i)
}

/// The chains of the statement, none inside a template.
fn chains(s: &Stmt) -> Vec<Chain> {
    let period = s.period();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut resume = 0;
    for i in 0..period {
        let inside = depth > 0;
        match s.kind(i) {
            TEMPLATE_HEAD => depth += 1,
            TEMPLATE_TAIL => depth -= 1,
            _ => {}
        }
        if inside || i < resume || s.glued(i) {
            continue;
        }
        if i > 0 && s.kind(i - 1) == WORD && matches!(s.t(i - 1), "&&" | "&") {
            continue;
        }
        let Some(first) = operand(s, i, period) else {
            continue;
        };
        let mut ops = vec![first];
        loop {
            let end = ops.last().map_or(i, |o| o.range.end);
            if !(end < period && concat(s, end)) {
                break;
            }
            match operand(s, end + 1, period) {
                Some(o) => ops.push(o),
                None => {
                    ops.clear();
                    break;
                }
            }
        }
        let Some(last) = ops.last() else {
            continue;
        };
        let end = last.range.end;
        let literal_operator =
            end < period && s.kind(end) == WORD && matches!(s.t(end), "&&" | "&");
        if ops.len() >= 2 && !literal_operator {
            resume = end;
            out.push(Chain { ops });
        }
    }
    out
}

/// One piece of the text of a run.
enum Piece {
    Text(String),
    Expr(Range<usize>),
}

/// The text of a literal, escaped; `None` with a character below U+0020.
/// The tokens are in upper case, which does not change a length or an
/// escape sequence but for the letter of `\n`, `\r` and `\t`.
fn literal_text(s: &Stmt, i: usize) -> Option<String> {
    let t = s.t(i);
    let d = t.chars().next()?;
    let inner = t.get(1..t.len() - 1)?;
    if inner.chars().any(|ch| ch < ' ') {
        return None;
    }
    let mut text = inner.replace(&format!("{d}{d}"), &d.to_string());
    if s.kind(i) == CHAR_LITERAL {
        text.truncate(text.trim_end_matches(' ').len());
    }
    Some(
        text.chars()
            .flat_map(|ch| {
                if matches!(ch, '\\' | '|' | '{' | '}') {
                    vec!['\\', ch]
                } else {
                    vec![ch]
                }
            })
            .collect(),
    )
}

fn part_text(s: &Stmt, i: usize) -> String {
    let t = s.t(i);
    t.get(1..t.len() - 1).unwrap_or("").to_string()
}

fn control_only(text: &str) -> bool {
    let mut escapes = 0;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' => {}
            '\\' if matches!(chars.next(), Some('N' | 'R' | 'T' | 'n' | 'r' | 't')) => escapes += 1,
            _ => return false,
        }
    }
    escapes > 0
}

/// The pieces of an operand; `Err(true)` when a literal holds a character
/// below U+0020, `Err(false)` when an embedded expression is no data object.
fn pieces(s: &Stmt, o: &Op) -> Result<Vec<Piece>, bool> {
    match o.kind {
        Kind::Literal => literal_text(s, o.range.start)
            .map(|t| vec![Piece::Text(t)])
            .ok_or(true),
        Kind::Data => Ok(vec![Piece::Expr(o.range.clone())]),
        Kind::Template => {
            let mut out = vec![Piece::Text(part_text(s, o.range.start))];
            if s.kind(o.range.start) == TEMPLATE_FULL {
                return Ok(out);
            }
            let mut depth = 0;
            let mut start = o.range.start + 1;
            for j in o.range.start + 1..o.range.end {
                match s.kind(j) {
                    TEMPLATE_HEAD => depth += 1,
                    TEMPLATE_TAIL if depth > 0 => depth -= 1,
                    TEMPLATE_MIDDLE | TEMPLATE_TAIL if depth == 0 => {
                        let e = start..j;
                        if e.is_empty() || data_object_end(s, e.start) != Some(e.end) {
                            return Err(false);
                        }
                        out.push(Piece::Expr(e));
                        out.push(Piece::Text(part_text(s, j)));
                        start = j + 1;
                    }
                    _ => {}
                }
            }
            Ok(out)
        }
    }
}

/// The condition of ABAP-FIX-020 that fails for the chain, the first in the
/// order of the conditions; `None` when all hold.
fn failing(s: &Stmt, chain: &Chain) -> Option<&'static str> {
    let ops = &chain.ops;
    let mut all: Vec<Vec<Piece>> = Vec::new();
    for o in ops {
        match pieces(s, o) {
            Ok(p) => all.push(p),
            Err(true) => return Some("control-char"),
            Err(false) => return Some("call"),
        }
    }
    // 5
    let mut objects: Vec<Range<usize>> = Vec::new();
    for (o, p) in ops.iter().zip(&all) {
        match o.kind {
            Kind::Literal => objects.push(o.range.clone()),
            Kind::Template if s.kind(o.range.start) == TEMPLATE_FULL => {
                objects.push(o.range.clone())
            }
            _ => objects.extend(p.iter().filter_map(|x| match x {
                Piece::Expr(r) => Some(r.clone()),
                Piece::Text(_) => None,
            })),
        }
    }
    for a in 0..objects.len() {
        for b in a + 1..objects.len() {
            if !commute(s, &objects[a], &objects[b]) {
                return Some("can-fail");
            }
        }
    }
    // the runs
    let first_text = |p: &[Piece]| match p.first() {
        Some(Piece::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let last_text = |p: &[Piece]| match p.last() {
        Some(Piece::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    for k in 1..ops.len() {
        let apart = ops[k - 1].kind != Kind::Data
            && ops[k].kind != Kind::Data
            && (last_text(&all[k - 1]).is_some_and(|t| control_only(&t))
                || first_text(&all[k]).is_some_and(|t| control_only(&t)));
        if apart {
            runs.push(start..k);
            start = k;
        }
    }
    runs.push(start..ops.len());
    let embedding: Vec<&Range<usize>> = runs
        .iter()
        .filter(|r| {
            all[(*r).clone()]
                .iter()
                .flatten()
                .any(|p| matches!(p, Piece::Expr(_)))
        })
        .collect();
    // 7
    for run in &embedding {
        let first = ops[run.start].range.start;
        let last = ops[run.end - 1].range.end - 1;
        let start_text = matches!(
            s.kind(first),
            CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD
        );
        let end_text = matches!(
            s.kind(last),
            CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_TAIL
        );
        if (first..=last).any(|k| {
            (s.leading[k] && !(k == first && start_text))
                || (s.trailing[k] && !(k == last && end_text))
        }) {
            return Some("comment");
        }
    }
    // 8
    for run in &embedding {
        let mut texts = vec![String::new()];
        let mut exprs: Vec<Range<usize>> = Vec::new();
        for p in all[(*run).clone()].iter().flatten() {
            match p {
                Piece::Text(t) => texts.last_mut().expect("a text").push_str(t),
                Piece::Expr(r) => {
                    exprs.push(r.clone());
                    texts.push(String::new());
                }
            }
        }
        // the new tokens `|t0{`, `}ti{` and `}tn|`, the kept tokens, and a
        // blank in front of every item after the first that is not glued
        let mut width: usize = texts.iter().map(|t| t.chars().count() + 2).sum();
        let mut spaces = 0;
        for r in &exprs {
            width += r.clone().map(|j| s.t(j).chars().count()).sum::<usize>();
            spaces += 2 + r.clone().skip(1).filter(|&j| !s.glued(j)).count();
        }
        if width + spaces > 120 {
            return Some("long");
        }
    }
    // 3
    if embedding.is_empty() || ops.iter().all(|o| o.kind == Kind::Data) {
        return Some("text-only");
    }
    None
}

pub(super) fn classify_020(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let unchanged = o.plain() == i.plain();
    let chains = chains(i);
    // a `&&` outside the chains and the templates: a concatenation with a
    // call, a table expression or a constructor expression as an operand
    let in_chain = |k: usize| {
        chains.iter().any(|ch| {
            ch.ops
                .windows(2)
                .any(|w| w[0].range.end == k && w[1].range.start == k + 1)
        })
    };
    let mut depth = 0;
    let mut loose = false;
    let mut embedded = false;
    for k in 0..i.period() {
        match i.kind(k) {
            TEMPLATE_HEAD => depth += 1,
            TEMPLATE_TAIL => depth -= 1,
            _ => {}
        }
        if concat(i, k) {
            if depth > 0 {
                embedded = true;
            } else if !in_chain(k) {
                loose = true;
            }
        }
    }
    // `empty-literal`: a chain of two operands, one of them a text literal
    // with the empty text, which ABAP Cleaner leaves as written
    if c.plain() == i.plain()
        && chains.iter().any(|ch| {
            ch.ops.len() == 2
                && ch.ops.iter().any(|op| {
                    op.kind == Kind::Literal
                        && literal_text(i, op.range.start).as_deref() == Some("")
                })
        })
    {
        return "empty-literal";
    }
    if !unchanged {
        // `call`: origami rewrote the chains it takes, ABAP Cleaner embeds the
        // other operands as well
        if loose && c.plain() != i.plain() {
            return "call";
        }
        // a chain origami left for a reason of its own, as it does when the
        // statement is left whole
        if let Some(key) = chains.iter().find_map(|ch| failing(i, ch)) {
            return key;
        }
        // `multi-line`: origami rewrote a chain over several lines, ABAP
        // Cleaner works line by line
        let several_lines = chains.iter().any(|ch| {
            let first = i.lines[ch.ops[0].range.start];
            ch.ops.iter().any(|op| i.lines[op.range.start] != first)
        });
        return if several_lines {
            "multi-line"
        } else {
            UNEXPLAINED
        };
    }
    if c.plain() == i.plain() {
        return UNEXPLAINED;
    }
    // condition 1: the statement
    let in_scope = (i.kind(0) == WORD && !i.has(COLON) && !i.has(COMMA))
        && match i.lead.as_deref() {
            None => true,
            Some("DELETE" | "MODIFY") => false,
            Some("INSERT") => {
                let level = i.at_depth_0(0..i.period());
                level.iter().any(|&k| {
                    i.free_is(k, "INTO") && level.contains(&(k + 1)) && i.free_is(k + 1, "TABLE")
                })
            }
            Some(w) => [
                "APPEND", "ASSERT", "CALL", "CASE", "CHECK", "COLLECT", "CREATE", "ELSEIF", "FIND",
                "IF", "LOOP", "MESSAGE", "RAISE", "READ", "REPLACE", "RETURN", "SPLIT", "WHEN",
                "WHILE", "WRITE",
            ]
            .contains(&w),
        };
    if !in_scope {
        return "out-of-scope";
    }
    // condition 2: a concatenation inside a template
    if embedded {
        return "embedded";
    }
    if loose {
        return "call";
    }
    for ch in &chains {
        if let Some(key) = failing(i, ch) {
            return key;
        }
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-021 ----------------------------------------------------------

/// `row-comment`: both outputs have the same tokens and the same comments in
/// the same order, and a comment that trails the token in front of the `)` of
/// a row in origami's output trails that `)` in ABAP Cleaner's.
fn row_comment(o: &Stmt, c: &Stmt) -> bool {
    o.tokens == c.tokens
        && o.comments == c.comments
        && (1..o.n()).any(|k| {
            o.kind(k) == RPAREN
                && o.trailing[k - 1]
                && c.trailing[k]
                && (0..k)
                    .rev()
                    .find(|&j| o.kind(j) == LPAREN && o.close_of(j) == Some(k))
                    .is_some_and(|open| !o.glued(open))
        })
}

/// The `VALUE` expressions of the statement that have rows: the key of the
/// first row's assignments that ABAP Cleaner moves and origami leaves.
pub(super) fn classify_021(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    if row_comment(o, c) {
        return "row-comment";
    }
    if c.plain() == i.plain() || c.tokens.len() >= o.tokens.len() {
        return UNEXPLAINED;
    }
    for v in 0..i.n() {
        if !i.free_is(v, "VALUE") {
            continue;
        }
        let (t, b) = (v + 1, v + 2);
        if i.kind(t) != WORD || i.glued(t) || i.kind(b) != LPAREN || !i.glued(b) {
            continue;
        }
        let Some(close) = i.close_of(b) else {
            continue;
        };
        let mut rows: Vec<Range<usize>> = Vec::new();
        let mut j = b + 1;
        while j < close {
            let nested = i.kind(j) == LBRACKET
                || i.kind(j) == TEMPLATE_HEAD
                || (i.kind(j) == LPAREN && (i.glued(j) || i.free_is(j + 1, "SELECT")));
            if nested {
                j = i.close_of(j).map_or(close, |e| e + 1);
            } else if i.kind(j) == LPAREN {
                let end = i.close_of(j).map_or(close, |e| e + 1);
                rows.push(j..end);
                j = end;
            } else {
                j += 1;
            }
        }
        if rows.len() < 2 {
            continue;
        }
        let lists: Option<Vec<_>> = rows
            .iter()
            .map(|r| list(i, r.start + 1..r.end - 1))
            .collect();
        let Some(lists) = lists else {
            continue;
        };
        // `comment`: a comment on a common assignment
        let common: Vec<(usize, Range<usize>)> = lists[0]
            .iter()
            .filter(|(name, value)| {
                lists[1..].iter().all(|l| {
                    l.iter().any(|(n2, v2)| {
                        i.t(*n2) == i.t(*name)
                            && v2.len() == value.len()
                            && value.clone().zip(v2.clone()).all(|(a, b2)| {
                                i.kind(a) == i.kind(b2)
                                    && i.t(a) == i.t(b2)
                                    && i.glued(a) == i.glued(b2)
                            })
                    })
                })
            })
            .cloned()
            .collect();
        if common.is_empty() {
            continue;
        }
        // `for`: the rows come after a FOR
        if i.at_depth_0(b + 1..rows[0].start)
            .into_iter()
            .any(|k| i.free_is(k, "FOR"))
        {
            return "for";
        }
        // `call`: a common data object that is no constant, and code runs
        let runs_code = (b + 1..=close).any(|k| {
            i.free_is(k, "NEW")
                || (i.kind(k) == LPAREN
                    && i.glued(k)
                    && k > b + 1
                    && i.kind(k - 1) == WORD
                    && k + 1 < i.n()
                    && !i.glued(k + 1)
                    && !(k >= 2
                        && [
                            "VALUE",
                            "CONV",
                            "CORRESPONDING",
                            "CAST",
                            "REF",
                            "EXACT",
                            "REDUCE",
                            "FILTER",
                            "COND",
                            "SWITCH",
                        ]
                        .iter()
                        .any(|w| i.free_is(k - 2, w))))
        });
        if runs_code
            && common
                .iter()
                .any(|(_, v)| is_data_object(i, v) && !is_constant(i, v))
        {
            return "call";
        }
        // `expression-value`: a common value that is no data object
        if common.iter().any(|(_, v)| !is_data_object(i, v)) {
            return "expression-value";
        }
        // `comment`: comments on the assignments that move or go
        let touched = lists.iter().flat_map(|l| {
            l.iter()
                .filter(|(n, _)| common.iter().any(|(m, _)| i.t(*m) == i.t(*n)))
                .map(|(n, v)| *n..v.end)
        });
        if touched.flatten().any(|k| i.leading[k] || i.trailing[k]) {
            return "comment";
        }
    }
    UNEXPLAINED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_classify::classify;
    use crate::fix_compare::statements;

    /// The first statement of `src` (the others close its block).
    fn first(src: &str) -> Stmt {
        statements(src).expect("a source that parses").remove(0)
    }

    /// The key of the change from `i` to `o` (origami) and `c` (ABAP Cleaner).
    fn key(id: &str, i: &str, o: &str, c: &str) -> &'static str {
        let close = |s: &str| {
            if s.trim_start().to_uppercase().starts_with("CLASS") {
                format!("{s}\nENDCLASS.")
            } else {
                s.to_string()
            }
        };
        let stmts = statements(&close(i)).expect("a source that parses");
        let ctx = crate::fix_classify::Ctx::new(&close(i), &stmts).expect("a structure");
        let file = crate::fix_classify::File {
            stmts: &stmts,
            k: 0,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        classify(
            id,
            &first(&close(i)),
            &first(&close(o)),
            &first(&close(c)),
            1,
            &file,
        )
    }

    #[test]
    fn keys_of_abap_fix_016() {
        let k = |i, o, c| key("ABAP-FIX-016", i, o, c);
        let p = "CLASS c DEFINITION FINAL ##NEEDED INHERITING FROM x.";
        let sorted = "CLASS c DEFINITION INHERITING FROM x FINAL ##NEEDED.";
        assert_eq!(k(p, p, sorted), "pragma");
        // not in the order of the ranks, no pragma, origami changed it as well
        assert_eq!(
            k(p, p, "CLASS c DEFINITION FINAL INHERITING FROM x ##NEEDED."),
            UNEXPLAINED
        );
        let plain = "CLASS c DEFINITION FINAL INHERITING FROM x.";
        assert_eq!(
            k(plain, plain, "CLASS c DEFINITION INHERITING FROM x FINAL."),
            UNEXPLAINED
        );
        assert_eq!(k(p, sorted, sorted), UNEXPLAINED);
        // a comment in front of the period: origami rewrites, ABAP Cleaner leaves
        let c = "CLASS c DEFINITION \" c\n  FINAL INHERITING FROM x.";
        let after = "CLASS c DEFINITION \" c\n  INHERITING FROM x FINAL.";
        assert_eq!(k(c, after, c), "comment");
        assert_eq!(
            k(plain, "CLASS c DEFINITION INHERITING FROM x FINAL.", plain),
            UNEXPLAINED
        );
        assert_eq!(k(c, c, c), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_017() {
        let k = |i, o, c| key("ABAP-FIX-017", i, o, c);
        let call = "cl_abap_unit_assert=>assert_equals( act = lo->get( ) exp = lv_x ).";
        let sorted = "cl_abap_unit_assert=>assert_equals( exp = lv_x act = lo->get( ) ).";
        assert_eq!(k(call, call, sorted), "side-effect");
        // a pair that commutes: origami would have rewritten it
        let plain = "cl_abap_unit_assert=>assert_equals( act = lv_a exp = lv_x ).";
        assert_eq!(
            k(
                plain,
                plain,
                "cl_abap_unit_assert=>assert_equals( exp = lv_x act = lv_a )."
            ),
            UNEXPLAINED
        );
        // another class
        let own = "lo_assert->assert_equals( act = lv_a exp = 1 ).";
        assert_eq!(
            k(own, own, "lo_assert->assert_equals( exp = 1 act = lv_a )."),
            "own-class"
        );
        // comment lines and pragmas in the range
        let commented = "cl_abap_unit_assert=>assert_equals(\n* c\n  act = lv_a exp = 1 ).";
        let reordered = "cl_abap_unit_assert=>assert_equals(\n* c\n  exp = 1 act = lv_a ).";
        assert_eq!(k(commented, commented, reordered), "comment");
        let pragma = "cl_abap_unit_assert=>assert_equals( act = lv_a ##P exp = 1 ).";
        assert_eq!(
            k(
                pragma,
                pragma,
                "cl_abap_unit_assert=>assert_equals( exp = 1 act = lv_a ##P )."
            ),
            "pragma"
        );
        // origami rewrote the call: no difference of this kind
        assert_eq!(k(call, sorted, sorted), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_020() {
        let k = |i: &str, o: &str, c: &str| key("ABAP-FIX-020", i, o, c);
        // text only
        let t = "lv_x = 'a' && 'b'.";
        assert_eq!(k(t, t, "lv_x = |ab|."), "text-only");
        let embedding = "lv_x = lv_a && 'b'.";
        assert_eq!(k(embedding, embedding, "lv_x = |{ lv_a }b|."), UNEXPLAINED);
        // a call as an operand
        let call = "lv_x = 'a' && lo->get( ).";
        assert_eq!(k(call, call, "lv_x = |a{ lo->get( ) }|."), "call");
        let call2 = "lv_x = 'a' && |{ get( ) }|.";
        assert_eq!(k(call2, call2, "lv_x = |a{ get( ) }|."), "call");
        // too long
        let long = format!("lv_x = lv_a && '{}'.", "x".repeat(111));
        assert_eq!(k(&long, &long, "lv_x = |...|."), "long");
        let fits = format!("lv_x = lv_a && '{}'.", "x".repeat(110));
        assert_eq!(k(&fits, &fits, "lv_x = |...|."), UNEXPLAINED);
        // two data objects that do not commute
        let fail = "lv_x = <ls_a>-x && ':' && <ls_b>-y.";
        assert_eq!(k(fail, fail, "lv_x = |...|."), "can-fail");
        let ok = "lv_x = <ls>-x && ':' && <ls>-y.";
        assert_eq!(k(ok, ok, "lv_x = |...|."), UNEXPLAINED);
        // a comment on a data object of a run
        let commented = "lv_x = lv_a \" c\n  && 'x'.";
        assert_eq!(
            k(commented, commented, "lv_x = |{ lv_a }x| \" c\n."),
            "comment"
        );
        // a chain inside a template
        let embedded = "lv_x = |a{ COND #( WHEN a = 1 THEN 'x' && lv_c ) }|.";
        assert_eq!(k(embedded, embedded, "lv_x = |a{ lv_c }|."), "embedded");
        // DELETE
        let sql = "DELETE lt WHERE a = 'x' && lv_b.";
        assert_eq!(
            k(sql, sql, "DELETE lt WHERE a = |x{ lv_b }|."),
            "out-of-scope"
        );
        // a character below U+0020
        let control = "lv_x = 'a\tb' && lv_c.";
        assert_eq!(k(control, control, "lv_x = |a b{ lv_c }|."), "control-char");
        // origami rewrote a chain over several lines
        let lines = "lv_x = 'a' && lv_b\n  && 'c'.";
        assert_eq!(k(lines, "lv_x = |a{ lv_b }c|.", lines), "multi-line");
        let one = "lv_x = 'a' && lv_b && 'c'.";
        assert_eq!(k(one, "lv_x = |a{ lv_b }c|.", one), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_021() {
        let k = |i: &str, o: &str, c: &str| key("ABAP-FIX-021", i, o, c);
        let call = "x = VALUE #( ( a = lv_a b = get( ) ) ( a = lv_a b = get( ) ) ).";
        let moved = "x = VALUE #( a = lv_a ( b = get( ) ) ( b = get( ) ) ).";
        assert_eq!(k(call, call, moved), "call");
        // no code: origami would have moved it
        let plain = "x = VALUE #( ( a = lv_a b = 1 ) ( a = lv_a b = 1 ) ).";
        assert_eq!(
            k(plain, plain, "x = VALUE #( a = lv_a b = 1 ( ) ( ) )."),
            UNEXPLAINED
        );
        // a constant moves although code runs
        let constant = "x = VALUE #( ( a = 1 b = get( 1 ) ) ( a = 1 b = get( 2 ) ) ).";
        assert_eq!(
            k(
                constant,
                constant,
                "x = VALUE #( a = 1 ( b = get( 1 ) ) ( b = get( 2 ) ) )."
            ),
            UNEXPLAINED
        );
        // an expression as the common value
        let expr = "x = VALUE #( ( a = lv_a + 1 b = 1 ) ( a = lv_a + 1 b = 2 ) ).";
        assert_eq!(
            k(
                expr,
                expr,
                "x = VALUE #( a = lv_a + 1 ( b = 1 ) ( b = 2 ) )."
            ),
            "expression-value"
        );
        // a comment on a common assignment
        let commented = "x = VALUE #( ( a = 1 \" c\n  b = 2 ) ( a = 1 b = 3 ) ).";
        assert_eq!(
            k(
                commented,
                commented,
                "x = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) )."
            ),
            "comment"
        );
        // behind FOR
        let f = "x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = 1 ) ( a = 1 ) ).";
        assert_eq!(
            k(f, f, "x = VALUE #( FOR i = 1 UNTIL i > 2 a = 1 ( ) ( ) )."),
            "for"
        );
        let none = "x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = 1 ) ( a = 2 ) ).";
        assert_eq!(
            k(
                none,
                none,
                "x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = 1 ) )."
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn key_empty_literal_of_abap_fix_020() {
        let k = |i: &str, o: &str, c: &str| key("ABAP-FIX-020", i, o, c);
        // the chain as written has two operands, one an empty text literal,
        // and ABAP Cleaner leaves the statement
        let i = "rv = escape_text( <ref> && `` ).";
        assert_eq!(k(i, "rv = escape_text( |{ <ref> }| ).", i), "empty-literal");
        // a character literal of blanks has the empty text as well
        let blank = "rv = lv_a && ' '.";
        assert_eq!(k(blank, "rv = |{ lv_a }|.", blank), "empty-literal");
        // a text that is not empty, three operands, ABAP Cleaner rewrote
        let text = "rv = lv_a && `x`.";
        assert_eq!(k(text, "rv = |{ lv_a }x|.", text), UNEXPLAINED);
        let three = "rv = lv_a && `` && lv_b.";
        assert_eq!(k(three, "rv = |{ lv_a }{ lv_b }|.", three), UNEXPLAINED);
        assert_eq!(
            k(
                i,
                "rv = escape_text( |{ <ref> }| ).",
                "rv = escape_text( |{ <ref> }| )."
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn key_row_comment_of_abap_fix_021() {
        let k = |i: &str, o: &str, c: &str| key("ABAP-FIX-021", i, o, c);
        let i = "x = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ).";
        let inside = "x = VALUE #( a = 1 ( b = 2 \" c\n ) ( b = 3 ) ).";
        let behind = "x = VALUE #( a = 1 ( b = 2 ) \" c\n ( b = 3 ) ).";
        assert_eq!(k(i, inside, behind), "row-comment");
        // the same in both: no difference of this kind
        assert_eq!(k(i, inside, inside), UNEXPLAINED);
        // other tokens
        let other = "x = VALUE #( a = 1 ( b = 4 ) \" c\n ( b = 3 ) ).";
        assert_eq!(k(i, inside, other), UNEXPLAINED);
        // another comment
        let changed = "x = VALUE #( a = 1 ( b = 2 ) \" d\n ( b = 3 ) ).";
        assert_eq!(k(i, inside, changed), UNEXPLAINED);
        // the comment trails a token that is no row's last
        let early = "x = VALUE #( a = 1 ( b = 2 \" c\n ) ( b = 3 ) ).";
        let late = "x = VALUE #( a = 1 ( b = 2 ) ( b = 3 \" c\n ) ).";
        assert_eq!(k(i, early, late), UNEXPLAINED);
    }
}
