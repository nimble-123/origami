//! The keys of ABAP-FIX-006 and ABAP-FIX-010 to ABAP-FIX-015 ("Differences
//! from ABAP Cleaner 1.29.2" in docs/REWRITES.md), for `fix-compare`.
//!
//! As in the parent module, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`): the specification's definitions are read anew from the
//! tokens, the rules are not called. Where several conditions of a rule fail
//! in one statement, the key of the first in the order of the conditions
//! gets it, and `comment` and `pragma` only a statement that nothing else
//! stops ("the comparison ignores comments"). The statements of the file
//! (`stmts`, the input's) and its block structure ([`Ctx`]) give the
//! conditions that read other statements.

use super::*;
use crate::fix_compare::{RESERVED, norm};
use origami_abap::block_pairs::Role;
use origami_abap::structure;
use origami_fix::Step;

/// The block structure of one input file: the block each statement lies in,
/// the closer of each block, and the structure level of each statement.
pub(crate) struct Ctx {
    parent: Vec<Option<usize>>,
    closer: Vec<Option<usize>>,
    level: Vec<i32>,
}

/// The first token that is not a pragma and its upper-case text, when it is
/// a `WORD` in keyword position ("Structure level": lead word).
pub(super) fn lead(s: &Stmt) -> Option<(usize, &str)> {
    let i = (0..s.n()).find(|&i| s.kind(i) != PRAGMA)?;
    let next = s.tokens.get(i + 1);
    let keyword = next.is_none_or(|n| {
        !((n.1 && matches!(s.kinds[i + 1], LPAREN | LBRACKET | SELECTOR))
            || (s.kinds[i + 1] == WORD
                && matches!(n.0.as_str(), "=" | "?=" | "+=" | "-=" | "*=" | "/=" | "&&=")))
    });
    (s.kind(i) == WORD && keyword).then(|| (i, s.t(i)))
}

pub(super) fn lead_is(s: &Stmt, w: &str) -> bool {
    lead(s).is_some_and(|(_, l)| l == w)
}

/// The text of token `i`, empty past the end.
pub(super) fn tx(s: &Stmt, i: usize) -> &str {
    s.tokens.get(i).map_or("", |t| t.0.as_str())
}

/// Whether token `i` is a `WORD` that is no name word and has this text.
pub(super) fn free_at(s: &Stmt, i: usize, w: &str) -> bool {
    i < s.n() && s.free_is(i, w)
}

pub(super) fn same(a: Vec<&str>, b: &[String]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

pub(super) fn strings(s: &Stmt, r: Range<usize>) -> Vec<String> {
    no_pragmas(s, r)
}

/// `s` without its pragma tokens, and for each token of it the index in `s`.
pub(super) fn without_pragmas(s: &Stmt) -> (Stmt, Vec<usize>) {
    let idx: Vec<usize> = (0..s.n()).filter(|&k| s.kind(k) != PRAGMA).collect();
    (s.slice(&idx), idx)
}

/// The index of the first token of the tail: the pragmas in front of the
/// period.
pub(super) fn tail_start(s: &Stmt) -> usize {
    let mut t = s.period();
    while t > 0 && s.kind(t - 1) == PRAGMA {
        t -= 1;
    }
    t
}

/// Whether the word `w` (upper case) occurs in `text` as a word, bounded by
/// the ends or by characters that are no letters, digits or underscores.
pub(super) fn has_word(text: &str, w: &str) -> bool {
    let (t, w) = (
        text.to_uppercase().into_bytes(),
        w.to_uppercase().into_bytes(),
    );
    let boundary = |b: u8| !(b.is_ascii_alphanumeric() || b == b'_');
    !w.is_empty()
        && t.windows(w.len()).enumerate().any(|(k, x)| {
            x == w.as_slice()
                && (k == 0 || boundary(t[k - 1]))
                && t.get(k + w.len()).is_none_or(|&b| boundary(b))
        })
}

pub(super) fn variable_name(t: &str) -> &str {
    t.split('-').next().unwrap_or(t)
}

/// The chain elements of a declaration whose lead word is token `lead`.
fn elements(s: &Stmt, lead: usize) -> Vec<Range<usize>> {
    let mut from = lead + 1;
    if from < s.period() && s.kind(from) == COLON {
        from += 1;
    }
    let mut out = Vec::new();
    let mut start = from;
    for j in s.at_depth_0(from..s.period()) {
        if s.kind(j) == COMMA {
            out.push(start..j);
            start = j + 1;
        }
    }
    out.push(start..s.period());
    out.retain(|e| !e.is_empty());
    out
}

const DECLARATIONS: &[&str] = &[
    "TYPES",
    "DATA",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "RANGES",
];

/// The `BEGIN OF` minus the `END OF` outside brackets of a declaration.
fn balance(s: &Stmt) -> i32 {
    let words: Vec<usize> = (0..s.n()).filter(|&k| s.kind(k) != PRAGMA).collect();
    let mut depth = 0i32;
    let mut sum = 0;
    for (n, &k) in words.iter().enumerate() {
        match s.kind(k) {
            LPAREN | LBRACKET | TEMPLATE_HEAD => depth += 1,
            RPAREN | RBRACKET | TEMPLATE_TAIL => depth -= 1,
            WORD if depth <= 0
                && words
                    .get(n + 1)
                    .is_some_and(|&m| s.kind(m) == WORD && s.t(m) == "OF") =>
            {
                match s.t(k) {
                    "BEGIN" => sum += 1,
                    "END" => sum -= 1,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    sum
}

impl Ctx {
    pub(crate) fn new(text: &str, stmts: &[Stmt]) -> Option<Ctx> {
        let step = Step::new(text.to_string()).ok()?;
        let roles = structure::check(&step.text, &step.stream).ok()?;
        if roles.len() != stmts.len() {
            return None;
        }
        let n = stmts.len();
        let (mut parent, mut closer) = (vec![None; n], vec![None; n]);
        let mut stack: Vec<usize> = Vec::new();
        for (k, st) in roles.iter().enumerate() {
            if st.role == Some(Role::Closer)
                && let Some(opener) = stack.pop()
            {
                closer[opener] = Some(k);
            }
            parent[k] = stack.last().copied();
            if matches!(st.role, Some(Role::Opener(_))) {
                stack.push(k);
            }
        }
        let mut level = Vec::with_capacity(n);
        let mut sum = 0;
        for s in stmts {
            level.push(sum);
            if lead(s).is_some_and(|(_, w)| DECLARATIONS.contains(&w)) {
                sum += balance(s);
            }
        }
        Some(Ctx {
            parent,
            closer,
            level,
        })
    }

    /// The closer of the block that statement `k` opens.
    pub(crate) fn closer_of(&self, k: usize) -> Option<usize> {
        self.closer[k]
    }

    /// The opener of the block that statement `k` closes.
    pub(crate) fn opener_of(&self, k: usize) -> Option<usize> {
        self.closer.iter().position(|c| *c == Some(k))
    }

    /// The opener of the innermost block statement `k` lies in.
    pub(super) fn parent_of(&self, k: usize) -> Option<usize> {
        self.parent[k]
    }

    /// The openers of the blocks statement `k` lies in, innermost first.
    pub(super) fn enclosing(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.parent[k], |&p| self.parent[p])
    }

    /// The opener of the procedure statement `k` lies in.
    pub(super) fn procedure(&self, stmts: &[Stmt], k: usize) -> Option<usize> {
        self.enclosing(k)
            .find(|&b| matches!(lead(&stmts[b]), Some((_, "METHOD" | "FORM" | "FUNCTION"))))
    }

    pub(super) fn lies_in(&self, stmts: &[Stmt], k: usize, openers: &[&str]) -> bool {
        self.enclosing(k)
            .any(|b| lead(&stmts[b]).is_some_and(|(_, w)| openers.contains(&w)))
    }

    /// The token (statement, index) that declares the word with this
    /// variable name as a local variable for statement `k`.
    fn declaration(&self, stmts: &[Stmt], k: usize, name: &str) -> Option<(usize, usize)> {
        let p = self.procedure(stmts, k)?;
        (p + 1..k).find_map(|j| {
            let s = &stmts[j];
            let (l, w) = lead(s)?;
            if w != "DATA"
                || self.level[j] != 0
                || (0..s.n()).any(|x| {
                    s.kind(x) == WORD && matches!(s.t(x), "BEGIN" | "END") && tx(s, x + 1) == "OF"
                })
            {
                return None;
            }
            elements(s, l)
                .into_iter()
                .map(|e| e.start)
                .find(|&x| s.kind(x) == WORD && s.t(x) == name.to_uppercase())
                .map(|x| (j, x))
        })
    }
}

/// The statement as the file's `k`-th, with what it needs of the rest.
pub(crate) struct File<'a> {
    pub(crate) stmts: &'a [Stmt],
    pub(crate) k: usize,
    pub(crate) ctx: &'a Ctx,
    /// origami's output and ABAP Cleaner's for each statement of `stmts`
    /// (ABAP Cleaner's statements of one input statement merged); empty
    /// where a test needs only the input.
    pub(crate) origami: &'a [Stmt],
    pub(crate) cleaner: &'a [Stmt],
}

/// The comment lines (normalized) that `longer` has in front of those of
/// `shorter`, when `longer` has no other difference in its comments.
fn extra_leading_comments<'a>(longer: &'a Stmt, shorter: &Stmt) -> Option<&'a [String]> {
    let extra = longer.comments.len().checked_sub(shorter.comments.len())?;
    (extra > 0 && longer.comments[extra..] == shorter.comments[..])
        .then(|| &longer.comments[..extra])
}

/// The statement before statement `k` of the file, in the input and as
/// origami and ABAP Cleaner wrote it.
fn before<'a>(f: &'a File) -> Option<(&'a Stmt, &'a Stmt, &'a Stmt)> {
    let p = f.k.checked_sub(1)?;
    Some((f.stmts.get(p)?, f.origami.get(p)?, f.cleaner.get(p)?))
}

/// `comment-before-period` (ABAP-FIX-012): the statement as origami wrote it
/// has the tokens of ABAP Cleaner's, and in front of its comments those
/// comment lines that stood in front of the period of the statement before it
/// in the input; that statement is a `CALL METHOD` that both tools rewrote.
fn comment_before_period(o: &Stmt, c: &Stmt, f: &File) -> bool {
    let Some((prev, o_prev, c_prev)) = before(f) else {
        return false;
    };
    let Some(extra) = extra_leading_comments(o, c) else {
        return false;
    };
    o.plain() == c.plain()
        && call_method(prev).is_some()
        && o_prev.plain() != prev.plain()
        && c_prev.plain() != prev.plain()
        && prev.leading[prev.period()]
        && extra.iter().all(|e| prev.comments.contains(e))
}

/// `comment-moved` (ABAP-FIX-013): the text of ABAP Cleaner's statement is
/// the text of origami's with comment lines in front of it, and these are
/// comments of the statement before it in the input (ABAP Cleaner wrote them
/// behind that statement, where they lead this one); the tokens of the two
/// are the same. The statement before is a call with `RECEIVING` that ABAP
/// Cleaner rewrote and origami left, and a comment trailed a token in front
/// of `RECEIVING`.
fn comment_moved(o: &Stmt, c: &Stmt, f: &File) -> bool {
    let Some((prev, o_prev, c_prev)) = before(f) else {
        return false;
    };
    let (q, at) = without_pragmas(prev);
    let Some(r) = receiving(&q) else {
        return false;
    };
    let (ot, ct) = (norm(&o.text), norm(&c.text));
    let Some(lead) = ct.strip_suffix(ot.as_str()).filter(|l| !l.is_empty()) else {
        return false;
    };
    // the lead is made of comments of the statement before, in their order
    let mut rest = lead;
    for comment in &prev.comments {
        if let Some(r) = rest.strip_prefix(comment.as_str()) {
            rest = r;
        }
    }
    o.plain() == c.plain()
        && rest.is_empty()
        && o_prev.plain() == prev.plain()
        && c_prev.plain() != prev.plain()
        && (0..at[r.receiving]).any(|k| prev.trailing[k])
}

/// Whether ABAP Cleaner split a chain `i` of `group` elements, and origami
/// left it: the `chain` key of the rules that unchain.
fn is_chain(i: &Stmt, o: &Stmt, c: &Stmt, group: usize, made: &str) -> bool {
    group > 1
        && chain_elements(i) == Some(group)
        && o.plain() == i.plain()
        && !c.has(COLON)
        && c.tokens.iter().filter(|t| t.0 == made).count() >= group
}

// ---- ABAP-FIX-006 ----------------------------------------------------------

/// `A = A op R .`: the copy of the target, the operator and the rest.
struct Long {
    a: Range<usize>,
    e: usize,
    op: usize,
    r: Range<usize>,
}

fn long_006(s: &Stmt) -> Option<Long> {
    if s.has(COLON) || s.has(COMMA) || !is_name(s, 0) {
        return None;
    }
    let a_end = data_object_end(s, 0)?;
    let e = a_end;
    if s.kind(e) != WORD || tx(s, e) != "=" || s.glued(e) {
        return None;
    }
    let c = e + 1;
    let op = c + a_end;
    if op >= s.period()
        || !(0..a_end).all(|k| {
            s.kind(k) == s.kind(c + k)
                && s.t(k) == s.t(c + k)
                && if k == 0 {
                    !s.glued(c)
                } else {
                    s.glued(k) == s.glued(c + k)
                }
        })
        || s.kind(op) != WORD
        || !matches!(s.t(op), "+" | "-" | "*" | "/")
        || s.glued(op)
    {
        return None;
    }
    let mut r_end = s.period();
    while r_end > op + 1 && s.kind(r_end - 1) == PRAGMA {
        r_end -= 1;
    }
    (r_end > op + 1).then_some(Long {
        a: 0..a_end,
        e,
        op,
        r: op + 1..r_end,
    })
}

/// `A op= R .`, with R as given.
fn short_006(s: &Stmt, l: &Long, r: &[String]) -> Vec<String> {
    let mut out = strings(s, l.a.clone());
    out.push(format!("{}=", s.t(l.op)));
    out.extend(r.iter().cloned());
    out.push(".".into());
    out
}

/// The free words of the rest at depth 0 that are reserved.
fn reserved_at_0(s: &Stmt, r: Range<usize>) -> Vec<usize> {
    s.at_depth_0(r)
        .into_iter()
        .filter(|&k| s.free(k) && RESERVED.contains(&s.t(k)))
        .collect()
}

/// R as `( X )`, a plain bracket that is all of R: the tokens of X.
fn bracketed(s: &Stmt, r: &Range<usize>) -> Option<Range<usize>> {
    (s.kind(r.start) == LPAREN
        && !s.glued(r.start)
        && !free_at(s, r.start + 1, "SELECT")
        && s.close_of(r.start) == Some(r.end - 1)
        && r.len() > 2)
        .then(|| r.start + 1..r.end - 1)
}

pub(super) fn classify_006(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let unchanged = o.plain() == i.plain();
    let left_by_cleaner = c.plain() == i.plain();
    if let Some(l) = long_006(i) {
        let op = i.t(l.op);
        let r = strings(i, l.r.clone());
        let short = short_006(i, &l, &r);
        let level0 = i.at_depth_0(l.r.clone());
        let has_free = |w: &[&str]| level0.iter().any(|&k| i.free(k) && w.contains(&i.t(k)));
        let hash = l.r.clone().any(|k| i.kind(k) == WORD && i.t(k) == "#");
        let inner = bracketed(i, &l.r);
        let unbracketed = inner.clone().map(|x| short_006(i, &l, &strings(i, x)));
        if unchanged && same(c.plain(), &short) {
            // ABAP Cleaner rewrote what origami left
            if op == "+" && has_free(&["+", "-"]) {
                return "additive-rest";
            }
            if hash {
                return "hash-constructor";
            }
            let operators = reserved_at_0(i, l.r.clone());
            if operators.iter().any(|&k| {
                i.t(k).chars().any(|ch| ch.is_ascii_alphabetic())
                    && !matches!(i.t(k), "DIV" | "MOD")
            }) {
                return "reserved-name";
            }
            if operators.is_empty()
                && inner.is_none()
                && data_object_end(i, l.r.start) != Some(l.r.end)
            {
                return "single-operand";
            }
            return UNEXPLAINED;
        }
        if unchanged
            && let (Some(x), Some(u)) = (&inner, &unbracketed)
            && same(c.plain(), u)
        {
            // the brackets of one operand: `( -1 )`, `( ( b + c ) )`, or of a
            // constructor expression with `#`
            if hash {
                return "hash-constructor";
            }
            return if reserved_at_0(i, x.clone()).is_empty() {
                "bracket-operand"
            } else {
                UNEXPLAINED
            };
        }
        if same(o.plain(), &short) && left_by_cleaner {
            // origami rewrote what ABAP Cleaner left
            let higher: &[&str] = if op == "-" {
                &["*", "/", "DIV", "MOD", "**"]
            } else {
                &["**"]
            };
            if op != "+" && has_free(higher) {
                return "higher-priority";
            }
            let between = (l.a.end - 1..=l.op).any(|k| i.trailing[k])
                || (l.e..=l.r.start).any(|k| i.leading[k]);
            if between && !(0..i.n()).any(|k| i.kind(k) == PRAGMA) {
                return "comment";
            }
            if (0..i.n()).any(|k| i.kind(k) == PRAGMA) {
                return "pragma";
            }
            if length_is_not_a_number(i, l.a.clone()) {
                return "offset-target";
            }
        }
        return UNEXPLAINED;
    }
    // `a = b op a`, `a = - a op b`
    if unchanged
        && !i.has(COLON)
        && !i.has(COMMA)
        && is_name(i, 0)
        && let Some(a_end) = data_object_end(i, 0)
        && i.free_is(a_end, "=")
    {
        let a = strings(i, 0..a_end);
        let mut end = i.period();
        while end > a_end + 1 && i.kind(end - 1) == PRAGMA {
            end -= 1;
        }
        let body = strings(i, a_end + 1..end);
        let copy_len = a.len();
        // `a = b op a`: one operand, `+` or `*`, the copy of the target
        if body.len() > copy_len + 1 {
            let (b, tail) = body.split_at(body.len() - copy_len - 1);
            let op = &tail[0];
            if tail[1..] == a[..]
                && matches!(op.as_str(), "+" | "*")
                && data_object_end(
                    &i.slice(&(a_end + 1..a_end + 1 + b.len()).collect::<Vec<_>>()),
                    0,
                ) == Some(b.len())
            {
                let mut expected = a.clone();
                expected.push(format!("{op}="));
                expected.extend(b.iter().cloned());
                expected.push(".".into());
                if same(c.plain(), &expected) {
                    return "operand-at-end";
                }
            }
        }
        // `a = - a * b`, `a = - a / b`
        if body.len() > copy_len + 2 && body[0] == "-" && body[1..=copy_len] == a[..] {
            let op = &body[copy_len + 1];
            if matches!(op.as_str(), "*" | "/") {
                let mut expected = a.clone();
                expected.push(format!("{op}="));
                expected.push("-".into());
                expected.extend(body[copy_len + 2..].iter().cloned());
                expected.push(".".into());
                if same(c.plain(), &expected) {
                    return "sign-first";
                }
            }
        }
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-010 ----------------------------------------------------------

/// `CREATE OBJECT T [TYPE K] [EXPORTING P] tail .`
struct Create {
    t: Range<usize>,
    class: Option<usize>,
    /// The index of `EXPORTING` and the parameters.
    exporting: Option<(usize, Range<usize>)>,
}

fn create_object(s: &Stmt) -> Option<Create> {
    if !lead_is(s, "CREATE")
        || s.t(0) != "CREATE"
        || tx(s, 1) != "OBJECT"
        || s.has(COLON)
        || s.has(COMMA)
    {
        return None;
    }
    let t_end = data_object_end(s, 2)?;
    let tail = tail_start(s);
    let mut next = t_end;
    let mut class = None;
    if free_at(s, next, "TYPE") && next + 1 < tail && s.kind(next + 1) == WORD {
        class = Some(next + 1);
        next += 2;
    }
    let exporting = if next < tail {
        if !free_at(s, next, "EXPORTING") || next + 1 >= tail {
            return None;
        }
        let p = next + 1..tail;
        if s.at_depth_0(p.clone())
            .iter()
            .any(|&k| s.free_is(k, "EXCEPTIONS"))
        {
            return None;
        }
        Some((next, p))
    } else {
        None
    };
    Some(Create {
        t: 2..t_end,
        class,
        exporting,
    })
}

fn new_tokens(
    s: &Stmt,
    target: Range<usize>,
    class: Option<usize>,
    params: Option<&Range<usize>>,
) -> Vec<String> {
    let mut out = strings(s, target);
    out.push("=".into());
    out.push("NEW".into());
    out.push(class.map_or("#".to_string(), |k| s.t(k).to_string()));
    out.push("(".into());
    if let Some(p) = params {
        out.extend(strings(s, p.clone()));
    }
    out.push(")".into());
    out.push(".".into());
    out
}

/// Whether the word with this variable name stands in the statements `from`
/// to `to` (exclusive), except at the token `except`, or in a verbatim token.
fn used_in(
    stmts: &[Stmt],
    range: Range<usize>,
    name: &str,
    except: Option<(usize, usize)>,
) -> bool {
    range.into_iter().any(|j| {
        (0..stmts[j].n()).any(|x| {
            Some((j, x)) != except
                && match stmts[j].kind(x) {
                    WORD => variable_name(stmts[j].t(x)) == name.to_uppercase(),
                    _ => false,
                }
        })
    })
}

pub(super) fn classify_010(i: &Stmt, o: &Stmt, c: &Stmt, group: usize, f: &File) -> &'static str {
    if is_chain(i, o, c, group, "NEW") {
        return "chain";
    }
    // the statement without its pragmas, for the shape of conditions 1 to 4
    let (q, at) = without_pragmas(i);
    let Some(cr) = create_object(&q) else {
        return UNEXPLAINED;
    };
    let expected = new_tokens(
        &q,
        cr.t.clone(),
        cr.class,
        cr.exporting.as_ref().map(|e| &e.1),
    );
    if o.plain() != i.plain() || !same(c.plain(), &expected) {
        return UNEXPLAINED;
    }
    let tail = tail_start(i);
    // conditions 3 and 6: the target
    let target_is_plain = cr.t.len() == 1
        && i.kind(2) == WORD
        && is_name(i, 2)
        && !i.t(2).starts_with('<')
        && !i.t(2).contains('-');
    let name = variable_name(i.t(2));
    let declared = f.ctx.declaration(f.stmts, f.k, name);
    if !target_is_plain || f.ctx.procedure(f.stmts, f.k).is_none() || declared.is_none() {
        return "not-local";
    }
    // condition 7
    if f.ctx.lies_in(
        f.stmts,
        f.k,
        &["LOOP", "DO", "WHILE", "SELECT", "WITH", "PROVIDE", "TRY"],
    ) {
        return "loop-or-try";
    }
    // condition 8: the procedure's statements in front, the rest of this one,
    // and a verbatim token of the file
    let p = f.ctx.procedure(f.stmts, f.k).unwrap_or(f.k);
    let after =
        (3..i.n()).any(|x| i.kind(x) == WORD && variable_name(i.t(x)) == name.to_uppercase());
    let verbatim = f
        .stmts
        .iter()
        .any(|s| (0..s.n()).any(|x| s.kind(x) == OPAQUE && has_word(s.t(x), i.t(2))));
    if used_in(f.stmts, p + 1..f.k, name, declared) || after || verbatim {
        return "used-before";
    }
    // condition 9
    if (p + 1..f.k).any(|j| {
        lead_is(&f.stmts[j], "ASSIGN")
            && (0..f.stmts[j].n()).any(|x| f.stmts[j].kind(x) == LPAREN && !f.stmts[j].glued(x))
    }) {
        return "dynamic-assign";
    }
    // conditions 4 and 5, which nothing else stops
    if (0..tail).any(|x| i.kind(x) == PRAGMA) {
        return "pragma";
    }
    let e = cr.exporting.as_ref().map(|e| e.0);
    if [Some(0), Some(1), cr.class, e]
        .into_iter()
        .flatten()
        .any(|x| i.trailing[at[x]])
    {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-011 ----------------------------------------------------------

pub(super) fn classify_011(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    if !lead_is(i, "RAISE") || i.t(0) != "RAISE" || o.plain() != i.plain() || i.has(COMMA) {
        return UNEXPLAINED;
    }
    // the index of `TYPE`
    let t = match (tx(i, 1), tx(i, 2)) {
        ("EXCEPTION" | "SHORTDUMP", _) => 2,
        ("RESUMABLE", "EXCEPTION") => 3,
        _ => return UNEXPLAINED,
    };
    if !free_at(i, t, "TYPE") {
        return UNEXPLAINED;
    }
    let mut expected = strings(i, 0..t);
    expected.push("NEW".into());
    if i.has(COLON) {
        // `RAISE EXCEPTION TYPE: cx_a.` becomes `RAISE EXCEPTION NEW:( cx_a ).`
        expected.push(":".into());
        expected.push("(".into());
        expected.extend(strings(i, t + 2..i.period()));
        expected.push(")".into());
        expected.push(".".into());
        return if i.kind(t + 1) == COLON && same(c.plain(), &expected) {
            "chain"
        } else {
            UNEXPLAINED
        };
    }
    // `TYPE X [EXPORTING P]` as `NEW X( P )`
    let (x, tail) = (t + 1, tail_start(i));
    if x >= tail || i.kind(x) != WORD {
        return UNEXPLAINED;
    }
    expected.push(i.t(x).to_string());
    expected.push("(".into());
    let e = (x + 1 < tail).then_some(x + 1);
    if let Some(e) = e {
        if !free_at(i, e, "EXPORTING") {
            return UNEXPLAINED;
        }
        expected.extend(strings(i, e + 1..tail));
    }
    expected.push(")".into());
    expected.push(".".into());
    if same(c.plain(), &expected) && (i.trailing[x] || e.is_some_and(|e| i.trailing[e])) {
        "comment"
    } else {
        UNEXPLAINED
    }
}

// ---- ABAP-FIX-012 ----------------------------------------------------------

/// `CALL METHOD D (…)` or `CALL METHOD D [P] tail .`
struct CallMethod {
    /// The method designator D.
    d: Range<usize>,
    /// The call bracket, if the statement has one.
    bracket: bool,
    /// The parameter list, in form B.
    p: Range<usize>,
}

fn call_method(s: &Stmt) -> Option<CallMethod> {
    if !lead_is(s, "CALL")
        || s.t(0) != "CALL"
        || tx(s, 1) != "METHOD"
        || s.has(COLON)
        || s.has(COMMA)
    {
        return None;
    }
    if s.kind(2) != WORD || s.free_is(2, "OF") {
        return None;
    }
    let mut d_end = 3;
    while d_end + 1 < s.n()
        && s.kind(d_end) == SELECTOR
        && s.glued(d_end)
        && s.kind(d_end + 1) == WORD
        && s.glued(d_end + 1)
    {
        d_end += 2;
    }
    let tail = tail_start(s);
    if s.kind(d_end) == LPAREN {
        return Some(CallMethod {
            d: 2..d_end,
            bracket: true,
            p: d_end..tail,
        });
    }
    (d_end <= tail).then_some(CallMethod {
        d: 2..d_end,
        bracket: false,
        p: d_end..tail,
    })
}

pub(super) fn classify_012(i: &Stmt, o: &Stmt, c: &Stmt, group: usize, f: &File) -> &'static str {
    if is_chain(i, o, c, group, "(") {
        return "chain";
    }
    if comment_before_period(o, c, f) {
        return "comment-before-period";
    }
    let Some(cm) = call_method(i) else {
        return UNEXPLAINED;
    };
    // what ABAP Cleaner wrote: D( P ), or the call with its bracket
    let mut expected = strings(i, cm.d.clone());
    if cm.bracket {
        expected.extend(strings(i, cm.p.clone()));
    } else {
        expected.push("(".into());
        expected.extend(strings(i, cm.p.clone()));
        expected.push(")".into());
    }
    expected.push(".".into());
    let unchanged = o.plain() == i.plain();
    // `exporting`: origami's output is the same once EXPORTING is taken out
    if !unchanged {
        let ct: Vec<&str> = c.tokens.iter().map(|t| t.0.as_str()).collect();
        let Some(removed) = removed_exporting(o, &ct) else {
            return UNEXPLAINED;
        };
        return if !removed.is_empty()
            && removed.iter().all(|&k| k > 0 && o.kind(k - 1) == LPAREN)
            && same(o.plain(), &expected)
        {
            "exporting"
        } else {
            UNEXPLAINED
        };
    }
    if !same(c.plain(), &expected) {
        return UNEXPLAINED;
    }
    let first_word = tx(i, cm.p.start);
    if !cm.bracket
        && !cm.p.is_empty()
        && matches!(first_word, "PARAMETER-TABLE" | "EXCEPTION-TABLE")
    {
        return "parameter-table";
    }
    if !cm.bracket && cm.d.len() == 1 && !i.t(2).contains('_') {
        return "keyword-name";
    }
    if i.trailing[0] || i.trailing[1] || (!cm.bracket && i.trailing[cm.d.end - 1]) {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-013 ----------------------------------------------------------

/// `F…( … RECEIVING r = X )` as a whole statement.
struct Receiving {
    open: usize,
    receiving: usize,
    x: Range<usize>,
    inline: bool,
}

fn receiving(s: &Stmt) -> Option<Receiving> {
    if s.has(COLON)
        || s.has(COMMA)
        || s.kind(0) != WORD
        || !s.glued(1)
        || !matches!(s.kind(1), LPAREN | SELECTOR)
    {
        return None;
    }
    let tail = tail_start(s);
    let close = tail.checked_sub(1)?;
    if s.kind(close) != RPAREN {
        return None;
    }
    // the bracket that ends at `close`
    let open = (1..close)
        .rev()
        .find(|&k| s.kind(k) == LPAREN && s.close_of(k) == Some(close))?;
    if !s.glued(open) || s.kind(open - 1) != WORD || s.glued(open + 1) {
        return None;
    }
    let inside = s.at_depth_0(open + 1..close);
    let mut r = inside.iter().filter(|&&k| s.free_is(k, "RECEIVING"));
    let receiving = *r.next()?;
    if r.next().is_some() || inside.iter().any(|&k| s.free_is(k, "EXCEPTIONS")) {
        return None;
    }
    let x_start = receiving + 3;
    if x_start >= close || !s.free_is(receiving + 2, "=") || s.kind(receiving + 1) != WORD {
        return None;
    }
    let inline = x_start + 3 < close
        && matches!(s.t(x_start), "DATA" | "FINAL")
        && s.kind(x_start + 1) == LPAREN
        && s.kind(x_start + 3) == RPAREN
        && x_start + 4 == close;
    let x = x_start..if inline { x_start + 4 } else { close };
    // no inline declaration in front of RECEIVING
    if (open + 1..receiving)
        .any(|k| matches!(s.t(k), "DATA" | "FINAL") && s.kind(k + 1) == LPAREN && s.glued(k + 1))
    {
        return None;
    }
    Some(Receiving {
        open,
        receiving,
        x,
        inline,
    })
}

pub(super) fn classify_013(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    if comment_moved(o, c, f) {
        return "comment-moved";
    }
    // the statement without its pragmas, for the shape of conditions 1 to 5
    let (q, at) = without_pragmas(i);
    let Some(r) = receiving(&q) else {
        return UNEXPLAINED;
    };
    let mut expected = strings(&q, r.x.clone());
    expected.push("=".into());
    expected.push(q.t(0).to_string());
    expected.extend(strings(&q, 1..r.receiving));
    expected.push(")".into());
    expected.push(".".into());
    if o.plain() != i.plain() || !same(c.plain(), &expected) {
        return UNEXPLAINED;
    }
    // condition 5: the receiver is a field symbol, or no single name
    let single = r.x.len() == 1 && is_name(&q, r.x.start);
    if !r.inline && q.t(r.x.start).starts_with('<') {
        return "field-symbol";
    }
    if !r.inline && !single {
        return "receiver";
    }
    // condition 6
    let name = variable_name(q.t(r.x.start));
    if !r.inline
        && (r.open + 1..r.receiving).any(|k| {
            q.kind(k) == WORD
                && variable_name(q.t(k)) == name.to_uppercase()
                && !free_at(&q, k + 1, "=")
        })
    {
        return "receiver-in-args";
    }
    // condition 7
    let in_procedure = f.ctx.procedure(f.stmts, f.k).is_some();
    if !in_procedure || (!r.inline && f.ctx.declaration(f.stmts, f.k, name).is_none()) {
        return "not-local";
    }
    if f.ctx.lies_in(f.stmts, f.k, &["TRY"]) {
        return "in-try";
    }
    // condition 8: a pragma from RECEIVING to the end of the receiver, or a
    // comment on one of these tokens
    let mut moved = r.receiving..r.x.end;
    if (at[r.receiving]..at[r.x.end]).any(|k| i.kind(k) == PRAGMA) {
        return "pragma";
    }
    if moved.any(|k| q.leading[k] || q.trailing[k]) {
        return "comment";
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-014 ----------------------------------------------------------

/// `DESCRIBE TABLE T LINES L tail .`
struct Describe {
    t: Range<usize>,
    l: Range<usize>,
}

fn describe(s: &Stmt) -> Option<Describe> {
    if !lead_is(s, "DESCRIBE")
        || s.t(0) != "DESCRIBE"
        || tx(s, 1) != "TABLE"
        || s.has(COLON)
        || s.has(COMMA)
    {
        return None;
    }
    let mut t_end = data_object_end(s, 2)?;
    if s.kind(t_end) == LBRACKET
        && s.glued(t_end)
        && s.kind(t_end + 1) == RBRACKET
        && s.glued(t_end + 1)
    {
        t_end += 2;
    }
    if !free_at(s, t_end, "LINES") {
        return None;
    }
    let l = t_end + 1;
    let l_end = match s.t(l) {
        "DATA" | "FINAL" if s.kind(l + 1) == LPAREN => l + 4,
        _ if is_name(s, l) => data_object_end(s, l)?,
        _ => return None,
    };
    (l_end..s.period())
        .all(|k| s.kind(k) == PRAGMA)
        .then_some(Describe {
            t: 2..t_end,
            l: l..l_end,
        })
}

/// Condition 6 of ABAP-FIX-014: the procedure of statement `k` is no method
/// of a class that has no definition in the file, inherits, or has a token
/// `lines`.
fn method_of_unsafe_class(f: &File) -> bool {
    let Some(p) = f.ctx.procedure(f.stmts, f.k) else {
        return false;
    };
    if !lead_is(&f.stmts[p], "METHOD") {
        return false;
    }
    let class_of = |k: usize| -> Option<String> {
        let s = &f.stmts[k];
        lead_is(s, "CLASS").then(|| tx(s, 1).to_string())
    };
    let Some(name) = f
        .ctx
        .enclosing(p)
        .find(|&b| {
            lead_is(&f.stmts[b], "CLASS")
                && (0..f.stmts[b].n()).any(|x| f.stmts[b].free_is(x, "IMPLEMENTATION"))
        })
        .and_then(class_of)
    else {
        return true;
    };
    let definitions: Vec<usize> = (0..f.stmts.len())
        .filter(|&k| {
            f.ctx.closer[k].is_some()
                && class_of(k).is_some_and(|n| n == name)
                && (0..f.stmts[k].n()).any(|x| f.stmts[k].free_is(x, "DEFINITION"))
        })
        .collect();
    definitions.is_empty()
        || definitions.iter().any(|&k| {
            let end = f.ctx.closer[k].unwrap_or(k);
            (0..f.stmts[k].n()).any(|x| f.stmts[k].free_is(x, "INHERITING"))
                || f.stmts[k..=end]
                    .iter()
                    .any(|s| (0..s.n()).any(|x| s.kind(x) == WORD && s.t(x) == "LINES"))
        })
}

/// Condition 7: a token of the file with `-TFILL` or `-TLENG`, a `WORD` `SY`
/// or `SYST`, or a verbatim token with one of them as a word.
fn reads_sy_fields(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| {
        (0..s.n()).any(|x| {
            s.t(x).contains("-TFILL")
                || s.t(x).contains("-TLENG")
                || (s.kind(x) == WORD && matches!(s.t(x), "SY" | "SYST"))
                || (s.kind(x) == OPAQUE && (has_word(s.t(x), "SY") || has_word(s.t(x), "SYST")))
        })
    })
}

pub(super) fn classify_014(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let Some(d) = describe(i) else {
        return UNEXPLAINED;
    };
    let mut expected = strings(i, d.l.clone());
    expected.extend(["=".to_string(), "LINES".to_string(), "(".to_string()]);
    expected.extend(strings(i, d.t.clone()));
    expected.extend([")".to_string(), ".".to_string()]);
    // origami rewrote, ABAP Cleaner left the statement with a pragma
    if same(o.plain(), &expected) && c.plain() == i.plain() {
        return if (0..i.n()).any(|k| i.kind(k) == PRAGMA) {
            "pragma"
        } else {
            UNEXPLAINED
        };
    }
    if o.plain() != i.plain() || !same(c.plain(), &expected) {
        return UNEXPLAINED;
    }
    // condition 6, 7, 8
    if method_of_unsafe_class(f) {
        return "lines-shadow";
    }
    if reads_sy_fields(f.stmts) {
        return "sy-fields";
    }
    if let Some(p) = f.ctx.procedure(f.stmts, f.k) {
        let end = f.ctx.closer[p].unwrap_or(f.stmts.len() - 1);
        if (f.k..=end).any(|j| lead_is(&f.stmts[j], "INCLUDE")) {
            return "include";
        }
    }
    UNEXPLAINED
}

// ---- ABAP-FIX-015 ----------------------------------------------------------

/// What a row of the table does with an element: the range of the tokens it
/// replaces and the tokens it writes, from the element's tokens alone.
struct Row {
    length: Option<usize>,
    range: Range<usize>,
    sequence: Vec<String>,
}

/// The row of the table for the element `e` of `s`, with conditions 4 and 6
/// left out.
fn row_015(s: &Stmt, e: &Range<usize>) -> Option<Row> {
    let end = e.end;
    let n = e.clone().find(|&k| s.kind(k) != PRAGMA)?;
    if !is_name(s, n) {
        return None;
    }
    let level0 = s.at_depth_0(e.clone());
    let free = |w: &str| level0.iter().any(|&k| s.free_is(k, w));
    if free("LIKE") || free("OCCURS") {
        return None;
    }
    let text = |k: usize| s.tokens[k].0.clone();
    let mut rest = n + 1;
    let mut length = None;
    if rest < end && s.kind(rest) == LPAREN && s.glued(rest) {
        if rest + 2 < end
            && s.kind(rest + 1) == WORD
            && s.glued(rest + 1)
            && s.kind(rest + 2) == RPAREN
            && s.glued(rest + 2)
        {
            length = Some(rest + 1);
            rest += 3;
        } else {
            return None;
        }
    } else if rest < end && s.glued(rest) {
        return None;
    }
    let at_rest = |w: &str| rest < end && s.free_is(rest, w);
    let is_t = |k: usize| {
        k < end
            && s.free(k)
            && matches!(s.t(k), "C" | "N" | "X" | "P")
            && (k + 1 == end || !s.glued(k + 1))
    };
    let next_is = |k: usize, w: &str| k + 1 < end && s.free_is(k + 1, w);
    if !at_rest("TYPE") && free("DECIMALS") {
        return None;
    }
    let (range, sequence): (Range<usize>, Vec<String>) = if let Some(l) = length {
        if free("LENGTH") {
            return None;
        }
        if !at_rest("TYPE") {
            (
                n..rest,
                vec![text(n), "TYPE".into(), "C".into(), "LENGTH".into(), text(l)],
            )
        } else if is_t(rest + 1) {
            let t = rest + 1;
            let mut q = vec![text(n), "TYPE".into(), text(t), "LENGTH".into(), text(l)];
            if s.t(t) == "P" && !next_is(t, "DECIMALS") {
                q.extend(["DECIMALS".to_string(), "0".to_string()]);
            }
            (n..t + 1, q)
        } else {
            return None;
        }
    } else if at_rest("LENGTH") {
        if rest + 1 >= end {
            return None;
        }
        (n..n + 1, vec![text(n), "TYPE".into(), "C".into()])
    } else if at_rest("TYPE") {
        let t = rest + 1;
        if !is_t(t) {
            return None;
        }
        if s.t(t) != "P" {
            if next_is(t, "LENGTH") {
                return None;
            }
            (t..t + 1, vec![text(t), "LENGTH".into(), "1".into()])
        } else if next_is(t, "LENGTH") {
            let len = t + 2;
            if len >= end || next_is(len, "DECIMALS") {
                return None;
            }
            (len..len + 1, vec![text(len), "DECIMALS".into(), "0".into()])
        } else if next_is(t, "DECIMALS") {
            if t + 2 >= end {
                return None;
            }
            (t..t + 1, vec![text(t), "LENGTH".into(), "8".into()])
        } else {
            (
                t..t + 1,
                vec![
                    text(t),
                    "LENGTH".into(),
                    "8".into(),
                    "DECIMALS".into(),
                    "0".into(),
                ],
            )
        }
    } else {
        (
            n..n + 1,
            vec![
                text(n),
                "TYPE".into(),
                "C".into(),
                "LENGTH".into(),
                "1".into(),
            ],
        )
    };
    let added = |w: &str| sequence.iter().skip(1).any(|x| x == w);
    if ["TYPE", "LENGTH", "DECIMALS"].iter().any(|w| {
        added(w)
            && level0
                .iter()
                .any(|&k| !range.contains(&k) && s.free_is(k, w))
    }) {
        return None;
    }
    Some(Row {
        length,
        range,
        sequence,
    })
}

/// The element `e` as the row writes it: the tokens of the element, without
/// pragmas, with the range replaced by the sequence.
fn applied_015(s: &Stmt, e: &Range<usize>, row: &Row) -> Vec<String> {
    let mut out = strings(s, e.start..row.range.start);
    out.extend(row.sequence.iter().cloned());
    out.extend(strings(s, row.range.end..e.end));
    out
}

/// `pragma`: the element has no row because a pragma stands in it after its
/// first token (it hides a `TYPE`, `LENGTH` or `DECIMALS` from the row), and
/// ABAP Cleaner wrote the row of the element without its pragmas.
fn key_015_pragma(i: &Stmt, e: &Range<usize>, xc: &[String]) -> &'static str {
    let first = e.clone().find(|&k| i.kind(k) != PRAGMA);
    if !first.is_some_and(|f| (f..e.end).any(|k| i.kind(k) == PRAGMA)) {
        return UNEXPLAINED;
    }
    let (q, at) = without_pragmas(i);
    let start = at.iter().position(|&k| k >= e.start).unwrap_or(at.len());
    let end = at.iter().position(|&k| k >= e.end).unwrap_or(at.len());
    let eq = start..end;
    match row_015(&q, &eq) {
        Some(row) if xc == applied_015(&q, &eq, &row) => "pragma",
        _ => UNEXPLAINED,
    }
}

/// The key of one element that origami left as written and ABAP Cleaner
/// changed: `xi` the element as written, `xc` ABAP Cleaner's.
fn key_015(i: &Stmt, e: &Range<usize>, xi: &[String], xc: &[String]) -> &'static str {
    let Some(row) = row_015(i, e) else {
        return key_015_pragma(i, e, xc);
    };
    // `leading-zero`: the length stays in its brackets, what is missing after
    // them is added
    if let Some(len) = row.length
        && i.t(len).len() >= 2
        && i.t(len).starts_with('0')
    {
        let mut rest = xi.iter().peekable();
        let mut inserted = Vec::new();
        for a in xc {
            if rest.peek() == Some(&a) {
                rest.next();
            } else {
                inserted.push(a.as_str());
            }
        }
        return if rest.peek().is_none()
            && !inserted.is_empty()
            && inserted
                .iter()
                .all(|t| matches!(*t, "TYPE" | "C" | "DECIMALS" | "0"))
        {
            "leading-zero"
        } else {
            UNEXPLAINED
        };
    }
    if xc != applied_015(i, e, &row) {
        return UNEXPLAINED;
    }
    let (first, last) = (row.range.start, row.range.end - 1);
    if row.range.clone().any(|x| i.kind(x) == PRAGMA) {
        "pragma"
    } else if row
        .range
        .clone()
        .any(|x| (x != last && i.trailing[x]) || (x != first && i.leading[x]))
    {
        "comment"
    } else {
        UNEXPLAINED
    }
}

pub(super) fn classify_015(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let (Some((li, w)), Some((lo, _)), Some((lc, _))) = (lead(i), lead(o), lead(c)) else {
        return UNEXPLAINED;
    };
    if !matches!(w, "DATA" | "CLASS-DATA" | "STATICS" | "CONSTANTS" | "TYPES") {
        return UNEXPLAINED;
    }
    let (ei, eo, ec) = (elements(i, li), elements(o, lo), elements(c, lc));
    if ei.len() != eo.len() || ei.len() != ec.len() {
        return UNEXPLAINED;
    }
    let mut key: Option<&'static str> = None;
    for k in 0..ei.len() {
        let xi = strings(i, ei[k].clone());
        let (xo, xc) = (strings(o, eo[k].clone()), strings(c, ec[k].clone()));
        if xo == xc {
            continue;
        }
        // origami left the element, ABAP Cleaner changed it
        let this = if xo == xi {
            key_015(i, &ei[k], &xi, &xc)
        } else {
            UNEXPLAINED
        };
        if this == UNEXPLAINED || key.is_some_and(|x| x != this) {
            return UNEXPLAINED;
        }
        key = Some(this);
    }
    key.unwrap_or(UNEXPLAINED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_classify::{classify, split_into};
    use crate::fix_compare::statements;

    fn one(src: &str) -> Stmt {
        Stmt::merge(&statements(src).expect("a source that parses"))
    }

    /// The key of statement `k` of the file `src`, written as `o` by origami
    /// and as `c` by ABAP Cleaner.
    fn key(id: &str, src: &str, k: usize, o: &str, c: &str) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        let ctx = Ctx::new(src, &stmts).expect("a block structure");
        let group = if split_into(id, &stmts[k]) > 1 {
            statements(c).expect("parses").len()
        } else {
            1
        };
        let file = File {
            stmts: &stmts,
            k,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        classify(id, &stmts[k], &one(o), &one(c), group, &file)
    }

    /// A statement alone in a file.
    fn key1(id: &str, i: &str, o: &str, c: &str) -> &'static str {
        key(id, i, 0, o, c)
    }

    /// `body` in a method with `lo` and `lv_x` declared: statement 3 is the
    /// first of the body.
    fn method(body: &str) -> String {
        format!("METHOD m.\n  DATA lo TYPE REF TO lcl_x.\n  DATA lv_x TYPE i.\n{body}ENDMETHOD.\n")
    }

    #[test]
    fn keys_of_abap_fix_006() {
        let k = |i, o, c| key1("ABAP-FIX-006", i, o, c);
        let same = |i, c| k(i, i, c);
        assert_eq!(same("a = a + b - c.", "a += b - c."), "additive-rest");
        assert_eq!(same("a = a - b - c.", "a -= b - c."), UNEXPLAINED);
        assert_eq!(
            same("a = a + lines( lt_tab ).", "a += lines( lt_tab )."),
            "single-operand"
        );
        assert_eq!(same("a = a + get( ).", "a += get( )."), "single-operand");
        assert_eq!(same("a = a + b.", "a += b."), UNEXPLAINED);
        assert_eq!(same("a = a * ( -1 ).", "a *= -1."), "bracket-operand");
        assert_eq!(
            same("a = a * ( ( b + c ) ).", "a *= ( b + c )."),
            "bracket-operand"
        );
        assert_eq!(same("a = a * ( -1 ).", "a *= ( -1 )."), UNEXPLAINED);
        assert_eq!(same("a = 2 * a.", "a *= 2."), "operand-at-end");
        assert_eq!(same("a = b + a.", "a += b."), "operand-at-end");
        assert_eq!(same("a = 2 - a.", "a -= 2."), UNEXPLAINED);
        assert_eq!(
            same("len = len - offset.", "len -= offset."),
            "reserved-name"
        );
        assert_eq!(same("a = a - b.", "a -= b."), UNEXPLAINED);
        assert_eq!(
            k("rv = rv - iv * lc.", "rv -= iv * lc.", "rv = rv - iv * lc."),
            "higher-priority"
        );
        assert_eq!(
            k("a = a + b * c.", "a += b * c.", "a = a + b * c."),
            UNEXPLAINED
        );
        assert_eq!(
            same(
                "a = a + COND #( WHEN b = 1 THEN 2 ELSE 3 ).",
                "a += COND #( WHEN b = 1 THEN 2 ELSE 3 )."
            ),
            "hash-constructor"
        );
        assert_eq!(
            same(
                "a = a + ( COND #( WHEN b = 1 THEN 2 ELSE 3 ) ).",
                "a += COND #( WHEN b = 1 THEN 2 ELSE 3 )."
            ),
            "hash-constructor"
        );
        // without `#` it is a single operand
        assert_eq!(
            same("a = a + CONV i( b ).", "a += CONV i( b )."),
            "single-operand"
        );
        assert_eq!(same("a = - a * b.", "a *= - b."), "sign-first");
        assert_eq!(same("a = - a / b.", "a /= - b."), "sign-first");
        assert_eq!(same("a = - a + b.", "a += - b."), UNEXPLAINED);
        assert_eq!(
            k("a = a \" c\n  + 1.", "a += 1.", "a = a \" c\n  + 1."),
            "comment"
        );
        assert_eq!(k("a = a + 1.", "a += 1.", "a = a + 1."), UNEXPLAINED);
        assert_eq!(
            k(
                "a = a + 1 ##NEEDED.",
                "a += 1 ##NEEDED.",
                "a = a + 1 ##NEEDED."
            ),
            "pragma"
        );
        assert_eq!(
            k(
                "x+off(len) = x+off(len) + 1.",
                "x+off(len) += 1.",
                "x+off(len) = x+off(len) + 1."
            ),
            "offset-target"
        );
        assert_eq!(
            k("x(2) = x(2) + 1.", "x(2) += 1.", "x(2) = x(2) + 1."),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_010() {
        let k = |src: &str, at: usize, c: &str| {
            let o = statements(src).unwrap()[at].text.clone();
            key("ABAP-FIX-010", src, at, &o, c)
        };
        // not-local: an attribute, outside a procedure, a component, a
        // selector, a field symbol, a variable declared nowhere
        assert_eq!(
            k(&method("  CREATE OBJECT mo_x.\n"), 3, "mo_x = NEW #( )."),
            "not-local"
        );
        assert_eq!(k("CREATE OBJECT lo.\n", 0, "lo = NEW #( )."), "not-local");
        assert_eq!(
            k(
                &method("  CREATE OBJECT lo->ref.\n"),
                3,
                "lo->ref = NEW #( )."
            ),
            "not-local"
        );
        assert_eq!(
            k(&method("  CREATE OBJECT <lo>.\n"), 3, "<lo> = NEW #( )."),
            "not-local"
        );
        // a local variable that nothing stops: no key
        assert_eq!(
            k(&method("  CREATE OBJECT lo.\n"), 3, "lo = NEW #( )."),
            UNEXPLAINED
        );
        // loop-or-try
        for (open, close) in [("LOOP AT lt INTO ls.", "ENDLOOP."), ("TRY.", "ENDTRY.")] {
            assert_eq!(
                k(
                    &method(&format!("  {open}\n    CREATE OBJECT lo.\n  {close}\n")),
                    4,
                    "lo = NEW #( )."
                ),
                "loop-or-try"
            );
        }
        assert_eq!(
            k(
                &method("  LOOP AT lt INTO ls.\n  ENDLOOP.\n  CREATE OBJECT lo.\n"),
                5,
                "lo = NEW #( )."
            ),
            UNEXPLAINED
        );
        // used-before
        assert_eq!(
            k(
                &method("  IF lo IS INITIAL.\n  ENDIF.\n  CREATE OBJECT lo.\n"),
                5,
                "lo = NEW #( )."
            ),
            "used-before"
        );
        assert_eq!(
            k(
                &method("  CREATE OBJECT lo EXPORTING io = lo.\n"),
                3,
                "lo = NEW #( io = lo )."
            ),
            "used-before"
        );
        assert_eq!(
            k(
                &method("  CREATE OBJECT lo.\n  lo->m( ).\n"),
                3,
                "lo = NEW #( )."
            ),
            UNEXPLAINED
        );
        // dynamic-assign
        assert_eq!(
            k(
                &method("  ASSIGN (lv_name) TO <fs>.\n  CREATE OBJECT lo.\n"),
                4,
                "lo = NEW #( )."
            ),
            "dynamic-assign"
        );
        assert_eq!(
            k(
                &method("  ASSIGN lv_x TO <fs>.\n  CREATE OBJECT lo.\n"),
                4,
                "lo = NEW #( )."
            ),
            UNEXPLAINED
        );
        // chain
        let chain = "CREATE OBJECT: lo, lo2.\n";
        assert_eq!(k(chain, 0, "lo = NEW #( ).\nlo2 = NEW #( ).\n"), "chain");
        assert_eq!(
            k("CREATE OBJECT: lo.\n", 0, "lo = NEW #( ).\n"),
            UNEXPLAINED
        );
        // pragma and comment, only where nothing else stops
        assert_eq!(
            k(
                &method("  CREATE OBJECT lo ##P EXPORTING a = 1.\n"),
                3,
                "lo = NEW #( a = 1 )."
            ),
            "pragma"
        );
        assert_eq!(
            k(
                &method("  CREATE OBJECT \" c\n    lo.\n"),
                3,
                "lo = NEW #( )."
            ),
            "comment"
        );
        // a comment behind the target is no reason
        assert_eq!(
            k(
                &method("  CREATE OBJECT lo \" c\n    TYPE lcl_x.\n"),
                3,
                "lo = NEW lcl_x( )."
            ),
            UNEXPLAINED
        );
        // not-local goes before a comment
        assert_eq!(
            k("CREATE OBJECT \" c\n  lo.\n", 0, "lo = NEW #( )."),
            "not-local"
        );
        // a macro body naming the target
        let verbatim = format!(
            "DEFINE init.\n  CLEAR lo.\nEND-OF-DEFINITION.\n{}",
            method("  CREATE OBJECT lo.\n")
        );
        assert_eq!(k(&verbatim, 5, "lo = NEW #( )."), "used-before");
    }

    #[test]
    fn keys_of_abap_fix_011() {
        let k = |i, c| key1("ABAP-FIX-011", i, i, c);
        let i = "RAISE EXCEPTION TYPE zcx \" c\n  EXPORTING a = 1.";
        assert_eq!(k(i, "RAISE EXCEPTION NEW zcx( a = 1 )."), "comment");
        assert_eq!(
            k(
                "RAISE EXCEPTION TYPE zcx EXPORTING a = 1.",
                "RAISE EXCEPTION NEW zcx( a = 1 )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                "RAISE SHORTDUMP TYPE zcx \" c\n  .",
                "RAISE SHORTDUMP NEW zcx( )."
            ),
            "comment"
        );
        assert_eq!(
            k(
                "RAISE EXCEPTION TYPE: cx_a.",
                "RAISE EXCEPTION NEW:( cx_a )."
            ),
            "chain"
        );
        assert_eq!(
            k(
                "RAISE EXCEPTION TYPE: cx_a.",
                "RAISE EXCEPTION NEW cx_a( )."
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_012() {
        let k = |i, o, c| key1("ABAP-FIX-012", i, o, c);
        assert_eq!(
            k(
                "CALL METHOD lo->m EXPORTING a = 1.",
                "lo->m( EXPORTING a = 1 ).",
                "lo->m( a = 1 )."
            ),
            "exporting"
        );
        // EXPORTING taken out where other additions stand is no such key
        assert_eq!(
            k(
                "CALL METHOD lo->m EXPORTING a = 1 IMPORTING b = c.",
                "lo->m( EXPORTING a = 1 IMPORTING b = c ).",
                "lo->m( a = 1 IMPORTING b = c )."
            ),
            "exporting"
        );
        assert_eq!(
            k(
                "CALL METHOD lo->m EXPORTING a = 1.",
                "lo->m( EXPORTING a = 1 ).",
                "lo->n( a = 1 )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                "CALL METHOD lo->m PARAMETER-TABLE lt.",
                "CALL METHOD lo->m PARAMETER-TABLE lt.",
                "lo->m( PARAMETER-TABLE lt )."
            ),
            "parameter-table"
        );
        assert_eq!(
            k(
                "CALL METHOD lo->m EXPORTING a = 1.",
                "CALL METHOD lo->m EXPORTING a = 1.",
                "lo->m( EXPORTING a = 1 )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k("CALL METHOD init.", "CALL METHOD init.", "init( )."),
            "keyword-name"
        );
        assert_eq!(
            k("CALL METHOD do_it.", "CALL METHOD do_it.", "do_it( )."),
            UNEXPLAINED
        );
        let i = "CALL METHOD lo->m \" c\n  EXPORTING a = 1.";
        assert_eq!(k(i, i, "lo->m( EXPORTING a = 1 )."), "comment");
        assert_eq!(
            k(
                "CALL METHOD lo->m( ) \" c\n  .",
                "CALL METHOD lo->m( ) \" c\n  .",
                "lo->m( )."
            ),
            UNEXPLAINED
        );
        let chain = "CALL METHOD: lo->a, lo->b.";
        assert_eq!(k(chain, chain, "lo->a( ).\nlo->b( ).\n"), "chain");
        assert_eq!(k(chain, chain, "lo->a( )."), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_013() {
        let k = |src: &str, at: usize, c: &str| {
            let o = statements(src).unwrap()[at].text.clone();
            key("ABAP-FIX-013", src, at, &o, c)
        };
        assert_eq!(
            k(
                &method("  lo->m( RECEIVING r = <fs>-x ).\n"),
                3,
                "<fs>-x = lo->m( )."
            ),
            "field-symbol"
        );
        assert_eq!(
            k(
                &method("  lo->m( RECEIVING r = lo2->attr ).\n"),
                3,
                "lo2->attr = lo->m( )."
            ),
            "receiver"
        );
        assert_eq!(
            k(
                &method("  lo->m( IMPORTING e = lv_x RECEIVING r = lv_x ).\n"),
                3,
                "lv_x = lo->m( IMPORTING e = lv_x )."
            ),
            "receiver-in-args"
        );
        // a formal parameter named like the receiver is no use
        assert_eq!(
            k(
                &method("  lo->m( lv_x = 1 RECEIVING r = lv_x ).\n"),
                3,
                "lv_x = lo->m( lv_x = 1 )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                &method("  lo->m( RECEIVING r = mv_attr ).\n"),
                3,
                "mv_attr = lo->m( )."
            ),
            "not-local"
        );
        assert_eq!(
            k(
                "lo->m( RECEIVING r = DATA(lv_y) ).\n",
                0,
                "DATA(lv_y) = lo->m( )."
            ),
            "not-local"
        );
        assert_eq!(
            k(
                &method("  TRY.\n    lo->m( RECEIVING r = lv_x ).\n  CATCH cx.\n  ENDTRY.\n"),
                4,
                "lv_x = lo->m( )."
            ),
            "in-try"
        );
        assert_eq!(
            k(
                &method("  TRY.\n  CATCH cx.\n  ENDTRY.\n  lo->m( RECEIVING r = lv_x ).\n"),
                6,
                "lv_x = lo->m( )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                &method("  lo->m(\n*   a = 1\n    RECEIVING r = lv_x ).\n"),
                3,
                "lv_x = lo->m( )."
            ),
            "comment"
        );
        assert_eq!(
            k(
                &method("  lo->m( a = 1 \" c\n    RECEIVING r = lv_x ).\n"),
                3,
                "lv_x = lo->m( a = 1 )."
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                &method("  lo->m( RECEIVING r = lv_x ##P ).\n"),
                3,
                "lv_x = lo->m( )."
            ),
            "pragma"
        );
        // a not-local receiver with a comment is not-local
        assert_eq!(
            k(
                &method("  lo->m(\n*   a\n    RECEIVING r = mv_a ).\n"),
                3,
                "mv_a = lo->m( )."
            ),
            "not-local"
        );
    }

    #[test]
    fn keys_of_abap_fix_014() {
        let form = |body: &str| format!("FORM f.\n  DESCRIBE TABLE lt LINES n.\n{body}ENDFORM.\n");
        let k = |src: &str, at: usize| {
            let o = statements(src).unwrap()[at].text.clone();
            key("ABAP-FIX-014", src, at, &o, "n = lines( lt ).")
        };
        assert_eq!(k(&form(""), 1), UNEXPLAINED);
        // sy-fields: a read of the fields anywhere in the file
        assert_eq!(k(&form("  x = sy-tfill.\n"), 1), "sy-fields");
        assert_eq!(k(&form("  x = sy.\n"), 1), "sy-fields");
        assert_eq!(k(&form("  x = sy-subrc.\n"), 1), UNEXPLAINED);
        // include: behind the statement, in its procedure
        assert_eq!(k(&form("  INCLUDE zinc.\n"), 1), "include");
        assert_eq!(
            k(
                "FORM g.\n  INCLUDE zinc.\nENDFORM.\nFORM f.\n  DESCRIBE TABLE lt LINES n.\nENDFORM.\n",
                4
            ),
            UNEXPLAINED
        );
        // lines-shadow: a method of a class that inherits or has `lines`
        let class = |def: &str| {
            format!(
                "CLASS c DEFINITION{def}.\nENDCLASS.\nCLASS c IMPLEMENTATION.\n  METHOD m.\n    DESCRIBE TABLE lt LINES n.\n  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        assert_eq!(k(&class(" INHERITING FROM d"), 4), "lines-shadow");
        assert_eq!(k(&class(""), 4), UNEXPLAINED);
        let with_lines = "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    METHODS lines.\nENDCLASS.\nCLASS c IMPLEMENTATION.\n  METHOD m.\n    DESCRIBE TABLE lt LINES n.\n  ENDMETHOD.\nENDCLASS.\n";
        assert_eq!(k(with_lines, 6), "lines-shadow");
        // origami rewrote, ABAP Cleaner left the pragma
        let i = "FORM f.\n  DESCRIBE TABLE lt LINES n ##NEEDED.\nENDFORM.\n";
        let stmts = statements(i).unwrap();
        let ctx = Ctx::new(i, &stmts).unwrap();
        let file = File {
            stmts: &stmts,
            k: 1,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        let pragma =
            |o: &str, c: &str| classify("ABAP-FIX-014", &stmts[1], &one(o), &one(c), 1, &file);
        let input = "DESCRIBE TABLE lt LINES n ##NEEDED.";
        assert_eq!(pragma("n = lines( lt ) ##NEEDED.", input), "pragma");
        assert_eq!(
            pragma("n = lines( lt ) ##NEEDED.", "n = lines( lt )."),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_015() {
        let k = |i, c| key1("ABAP-FIX-015", i, i, c);
        assert_eq!(k("DATA y(05).", "DATA y(05) TYPE c."), "leading-zero");
        assert_eq!(
            k("DATA z(05) TYPE p.", "DATA z(05) TYPE p DECIMALS 0."),
            "leading-zero"
        );
        assert_eq!(k("DATA y(5).", "DATA y(5) TYPE c."), UNEXPLAINED);
        assert_eq!(
            k(
                "DATA lv_x(5) \" width\n  TYPE p.",
                "DATA lv_x TYPE p LENGTH 5 DECIMALS 0."
            ),
            "comment"
        );
        assert_eq!(
            k(
                "DATA lv_x(5) TYPE p.",
                "DATA lv_x TYPE p LENGTH 5 DECIMALS 0."
            ),
            UNEXPLAINED
        );
        // a comment behind the element is no reason
        assert_eq!(
            k(
                "DATA lv_x \" flag\n  VALUE 1.",
                "DATA lv_x TYPE c LENGTH 1 VALUE 1."
            ),
            UNEXPLAINED
        );
        // a pragma that hides a TYPE from the first row
        assert_eq!(
            k("DATA lv_x(5) ##P TYPE c.", "DATA lv_x TYPE c LENGTH 5."),
            "pragma"
        );
        assert_eq!(
            k("DATA lv_x(5) ##P TYPE c.", "DATA lv_x TYPE c LENGTH 6."),
            UNEXPLAINED
        );
        // one element of a chain differs, the others agree
        assert_eq!(
            k(
                "DATA: a, b(05).",
                "DATA: a TYPE c LENGTH 1,\n      b(05) TYPE c."
            ),
            UNEXPLAINED
        );
        let i = "DATA: a, b(05).";
        assert_eq!(
            key1(
                "ABAP-FIX-015",
                i,
                "DATA: a TYPE c LENGTH 1, b(05).",
                "DATA: a TYPE c LENGTH 1, b(05) TYPE c."
            ),
            "leading-zero"
        );
    }

    /// The key of statement `k` of the file `src`, with origami's and ABAP
    /// Cleaner's statements `os` and `cs` for each statement of it.
    fn key_seq(id: &str, src: &str, k: usize, os: &[&str], cs: &[&str]) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        let ctx = Ctx::new(src, &stmts).expect("a block structure");
        let origami: Vec<Stmt> = os.iter().map(|x| one(x)).collect();
        let cleaner: Vec<Stmt> = cs.iter().map(|x| one(x)).collect();
        let file = File {
            stmts: &stmts,
            k,
            ctx: &ctx,
            origami: &origami,
            cleaner: &cleaner,
        };
        classify(id, &stmts[k], &origami[k], &cleaner[k], 1, &file)
    }

    #[test]
    fn key_comment_before_period_of_abap_fix_012() {
        let src = "CALL METHOD lo->m EXPORTING a = 1\n* c1\n* c2\n  .\nlo->n( ).\n";
        let k = |src: &str, os: &[&str], cs: &[&str]| key_seq("ABAP-FIX-012", src, 1, os, cs);
        let os = ["lo->m( EXPORTING a = 1 ).", "* c1\n* c2\nlo->n( )."];
        let cs = ["lo->m( a = 1\n* c1\n* c2\n ).", "lo->n( )."];
        assert_eq!(k(src, &os, &cs), "comment-before-period");
        // the statement before is no CALL METHOD
        let call = "lo->m( EXPORTING a = 1\n* c1\n* c2\n  ).\nlo->n( ).\n";
        assert_eq!(k(call, &os, &cs), UNEXPLAINED);
        // ABAP Cleaner left the statement before
        let left = ["CALL METHOD lo->m EXPORTING a = 1.", "lo->n( )."];
        assert_eq!(k(src, &os, &left), UNEXPLAINED);
        // the comment lines were not in front of its period
        let early = "CALL METHOD lo->m\n* c1\n* c2\n  EXPORTING a = 1.\nlo->n( ).\n";
        assert_eq!(k(early, &os, &cs), UNEXPLAINED);
        // other comment lines than those of the statement before
        let other = ["lo->m( EXPORTING a = 1 ).", "* x1\n* x2\nlo->n( )."];
        assert_eq!(k(src, &other, &cs), UNEXPLAINED);
        // different tokens
        let tokens = ["lo->m( EXPORTING a = 1 ).", "* c1\n* c2\nlo->o( )."];
        assert_eq!(k(src, &tokens, &cs), UNEXPLAINED);
    }

    #[test]
    fn key_comment_moved_of_abap_fix_013() {
        let src = "DATA x TYPE i.\nlo->m( a = 1 \" c1\n  RECEIVING r = x ).\nx = 2.\n";
        let k = |src: &str, os: &[&str], cs: &[&str]| key_seq("ABAP-FIX-013", src, 2, os, cs);
        let os = [
            "DATA x TYPE i.",
            "lo->m( a = 1 \" c1\n RECEIVING r = x ).",
            "x = 2.",
        ];
        let cs = ["DATA x TYPE i.", "x = lo->m( a = 1 ).", "\" c1\nx = 2."];
        assert_eq!(k(src, &os, &cs), "comment-moved");
        // origami rewrote the statement before as well
        let both = ["DATA x TYPE i.", "x = lo->m( a = 1 ).", "x = 2."];
        assert_eq!(k(src, &both, &cs), UNEXPLAINED);
        // ABAP Cleaner left it
        let left = [
            "DATA x TYPE i.",
            "lo->m( a = 1 \" c1\n RECEIVING r = x ).",
            "x = 2.",
        ];
        assert_eq!(k(src, &os, &left), UNEXPLAINED);
        // the comment is not one of the statement before
        let other = ["DATA x TYPE i.", "x = lo->m( a = 1 ).", "\" other\nx = 2."];
        assert_eq!(k(src, &os, &other), UNEXPLAINED);
        // the comment did not trail a token in front of RECEIVING
        let behind = "DATA x TYPE i.\nlo->m( a = 1\n  RECEIVING r = x \" c1\n  ).\nx = 2.\n";
        assert_eq!(k(behind, &os, &cs), UNEXPLAINED);
        // the statement before is no call with RECEIVING
        let plain = "DATA x TYPE i.\nlo->m( a = 1 ). \" c1\nx = 2.\n";
        assert_eq!(k(plain, &os, &cs), UNEXPLAINED);
    }
}
