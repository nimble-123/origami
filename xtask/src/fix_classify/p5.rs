//! The keys of ABAP-FIX-027 to 031 ("Differences from ABAP Cleaner 1.29.2" in
//! docs/REWRITES.md), for `fix-compare`, and the alignment of ABAP Cleaner's
//! statements with the input's for these rules.
//!
//! As in the sibling modules, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`), both as the group of statements one input statement
//! became (empty when it was removed), from the specification's definitions
//! read anew from the tokens; the rules are not called.

use super::p2::{Ctx, File, lead_is};
use super::p4::{NO, same_tokens, solve};
use super::*;

// ---- the alignment ---------------------------------------------------------

fn is_endif(s: &Stmt) -> bool {
    lead_is(s, "ENDIF")
}

/// Whether the statement is the `CONTINUE` or `RETURN` that a rewrite writes
/// behind an `IF`.
fn is_leave(s: &Stmt) -> bool {
    s.n() == 2 && (lead_is(s, "CONTINUE") || lead_is(s, "RETURN"))
}

/// The elements of a `CHECK:` chain, or `None` for another statement.
fn check_chain(s: &Stmt) -> Option<usize> {
    (lead_is(s, "CHECK") && s.has(COLON))
        .then(|| chain_elements(s))
        .flatten()
        .filter(|&n| n >= 2)
}

/// For each statement of the input the number of statements ABAP Cleaner's
/// output holds for it, for the rules ABAP-FIX-027 to 031. The `ENDIF`
/// statements are left out of both sides first, since ABAP Cleaner and origami
/// write one into each group of a rewritten `CHECK` or `IF` and remove the
/// `ENDIF` of a rewritten `IF` block: then an `IF` or `CHECK` is kept or
/// becomes `IF` and `CONTINUE` or `RETURN`, and a chain becomes one such pair
/// for each element. `None` when no assignment exists.
pub(crate) fn align(id: &str, x: &[Stmt], y: &[Stmt], ctx: &Ctx) -> Option<Vec<usize>> {
    let xr: Vec<usize> = (0..x.len()).filter(|&k| !is_endif(&x[k])).collect();
    let yr: Vec<&Stmt> = y.iter().filter(|s| !is_endif(s)).collect();
    let blocks = matches!(id, "ABAP-FIX-030" | "ABAP-FIX-031");
    let allowed: Vec<Vec<usize>> = xr
        .iter()
        .map(|&k| {
            let s = &x[k];
            match id {
                "ABAP-FIX-027" | "ABAP-FIX-028" if lead_is(s, "CHECK") => match check_chain(s) {
                    Some(n) => vec![1, n, 2 * n],
                    None => vec![1, 2],
                },
                "ABAP-FIX-030" | "ABAP-FIX-031" if lead_is(s, "IF") => vec![1, 2],
                _ => vec![1],
            }
        })
        .collect();
    let reduced = solve(&allowed, yr.len(), &|k, j, size| {
        let s = &x[xr[k]];
        match size {
            1 => u32::from(!same_tokens(s, yr[j])),
            2 if check_chain(s).is_none() => {
                if lead_is(yr[j], "IF") && is_leave(yr[j + 1]) {
                    0
                } else {
                    NO
                }
            }
            n if check_chain(s) == Some(n) => {
                if yr[j..j + n].iter().all(|t| lead_is(t, "CHECK")) {
                    0
                } else {
                    NO
                }
            }
            n if check_chain(s).is_some_and(|c| n == 2 * c) => {
                let pairs =
                    (0..n / 2).all(|p| lead_is(yr[j + 2 * p], "IF") && is_leave(yr[j + 2 * p + 1]));
                if pairs { 0 } else { NO }
            }
            _ => NO,
        }
    })?;
    // the full sizes: a rewritten group gets its `ENDIF`, a rewritten block
    // loses its closer
    let mut sizes = vec![1; x.len()];
    for (&k, &n) in xr.iter().zip(&reduced) {
        let s = &x[k];
        sizes[k] = match (n, check_chain(s)) {
            (2, None) => 3,
            (n, Some(c)) if n == 2 * c => 3 * c,
            (n, _) => n,
        };
        if blocks
            && n == 2
            && let Some(d) = ctx.closer_of(k)
        {
            sizes[d] = 0;
        }
    }
    (sizes.iter().sum::<usize>() == y.len()).then_some(sizes)
}

// ---- the keys --------------------------------------------------------------

/// The index of the first period of the group, behind the condition.
fn condition_end(g: &Stmt) -> Option<usize> {
    (1..g.n()).find(|&k| g.kind(k) == PERIOD)
}

/// Whether the group is a rewritten `IF c. CONTINUE|RETURN. ENDIF.`.
fn rewritten(g: &Stmt) -> bool {
    let Some(p) = condition_end(g) else {
        return false;
    };
    lead_is(g, "IF")
        && g.n() == p + 5
        && matches!(g.t(p + 1), "CONTINUE" | "RETURN")
        && g.kind(p + 2) == PERIOD
        && g.t(p + 3) == "ENDIF"
        && g.kind(p + 4) == PERIOD
}

/// The condition of a rewritten group, as token texts.
fn condition(g: &Stmt) -> Vec<&str> {
    let p = condition_end(g).unwrap_or(1);
    (1..p).map(|k| g.t(k)).collect()
}

/// A condition with each comparison with `abap_false` written as the
/// comparison with `abap_true` that means the same for a Boolean:
/// `x = abap_false` as `x <> abap_true`, `x <> abap_false` as `x = abap_true`.
/// ABAP Cleaner negates `x = abap_true` as `x = abap_false` ("assuming
/// abap_undefined is never used"); origami writes `x <> abap_true`.
fn canonical_bool(cond: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = cond.iter().map(|t| t.to_string()).collect();
    for k in 0..cond.len().saturating_sub(1) {
        if cond[k + 1] == "ABAP_FALSE" && matches!(cond[k], "=" | "<>") {
            out[k] = if cond[k] == "=" { "<>" } else { "=" }.to_string();
            out[k + 1] = "ABAP_TRUE".to_string();
        }
    }
    out
}

const BYTE_OPERATORS: &[&str] = &[
    "BYTE-CO", "BYTE-CN", "BYTE-CA", "BYTE-NA", "BYTE-CS", "BYTE-NS",
];

/// The key of a condition that origami and ABAP Cleaner both negated, and
/// wrote differently.
fn negation_key(o: &Stmt, c: &Stmt) -> &'static str {
    let (oc, cc) = (condition(o), condition(c));
    if oc == cc {
        return UNEXPLAINED;
    }
    // `byte`: the operator of the byte comparison is swapped
    let has_byte = |t: &[&str]| t.iter().any(|w| BYTE_OPERATORS.contains(w));
    if has_byte(&oc) && has_byte(&cc) && oc.first() == Some(&"NOT") && cc.first() != Some(&"NOT") {
        return "byte";
    }
    // `de-morgan`: origami wrote `NOT ( … )` where ABAP Cleaner negated the
    // parts: the `AND`s and `OR`s of the inside are the other way round
    if oc.len() > 3 && oc[0] == "NOT" && oc[1] == "(" && oc[oc.len() - 1] == ")" {
        let inner = &oc[2..oc.len() - 1];
        let count = |t: &[&str], w: &str| t.iter().filter(|x| **x == w).count();
        if cc.first() != Some(&"NOT")
            && count(inner, "AND") + count(inner, "OR") > 0
            && count(inner, "AND") == count(&cc, "OR")
            && count(inner, "OR") == count(&cc, "AND")
        {
            return "de-morgan";
        }
    }
    // `abap-bool`: `x <> abap_true` where ABAP Cleaner wrote `x = abap_false`
    if canonical_bool(&cc) == canonical_bool(&oc) {
        return "abap-bool";
    }
    UNEXPLAINED
}

/// Whether origami's comment condition (5) fails for the `IF` block of
/// statement `f.k`: a comment inside the `IF`, behind it other than at the
/// period, or on the `ENDIF` other than in front of it.
fn block_commented(f: &File) -> bool {
    let i = &f.stmts[f.k];
    let inside = |s: &Stmt, period_trailing_ok: bool| {
        (1..s.n()).any(|k| s.leading[k])
            || (0..s.n()).any(|k| s.trailing[k] && !(period_trailing_ok && k + 1 == s.n()))
    };
    let closer = f.ctx.closer_of(f.k).map(|d| &f.stmts[d]);
    inside(i, true) || closer.is_some_and(|d| inside(d, false))
}

/// The statements `B` of the block of `f.k` and `A` of the loop or
/// procedure whose end chain it belongs to; `None` when it belongs to none.
fn block_sizes(f: &File, openers: &[&str]) -> Option<(usize, usize)> {
    let d = f.ctx.closer_of(f.k)?;
    let (mut inner, mut end) = (f.k, d);
    loop {
        let p = f.ctx.parent_of(inner)?;
        let pc = f.ctx.closer_of(p)?;
        if pc == end + 1 && lead_is(&f.stmts[p], "IF") {
            inner = p;
            end = pc;
            continue;
        }
        return (pc == end + 1 && openers.iter().any(|w| lead_is(&f.stmts[p], w)))
            .then(|| (d - f.k - 1, pc - p - 1));
    }
}

pub(super) fn classify_if_block(id: &str, i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let openers: &[&str] = if id == "ABAP-FIX-030" {
        &["LOOP", "DO", "WHILE"]
    } else {
        &["METHOD", "FORM", "FUNCTION"]
    };
    let (o_new, c_new) = (rewritten(o), rewritten(c));
    if o_new && c_new {
        return negation_key(o, c);
    }
    // `line-count`, `comment`
    if !lead_is(i, "IF") {
        return UNEXPLAINED;
    }
    if o_new && c.plain() == i.plain() {
        // origami rewrote a block ABAP Cleaner counts too small in lines
        return "line-count";
    }
    if c_new && o.plain() == i.plain() {
        if block_commented(f) {
            return "comment";
        }
        // origami left a block its statement count finds too small
        return match block_sizes(f, openers) {
            Some((b, a)) if b < 8 || 2 * b < a => "line-count",
            _ => UNEXPLAINED,
        };
    }
    UNEXPLAINED
}

pub(super) fn classify_check(
    id: &str,
    i: &Stmt,
    o: &Stmt,
    c: &Stmt,
    group: usize,
    f: &File,
) -> &'static str {
    let (o_new, c_new) = (rewritten(o), rewritten(c));
    if o_new && c_new {
        // `with-loop`: ABAP Cleaner's `RETURN` where origami writes `CONTINUE`
        // in a `WITH` loop
        let word = |g: &Stmt| condition_end(g).map(|p| g.t(p + 1).to_string());
        if word(o) != word(c)
            && f.ctx.lies_in(f.stmts, f.k, &["WITH"])
            && condition(o) == condition(c)
        {
            return "with-loop";
        }
        return negation_key(o, c);
    }
    if !lead_is(i, "CHECK") || o.plain() != i.plain() {
        return UNEXPLAINED;
    }
    // `chain`: ABAP Cleaner unchains `CHECK:` and converts each element
    if i.has(COLON) && group > 1 {
        return "chain";
    }
    if !(c_new || group > 1 && c.tokens.iter().any(|t| t.0 == "IF")) {
        return UNEXPLAINED;
    }
    // `cleanup`: in a `CLEANUP` block of a `TRY` block
    let cleanup = f.ctx.enclosing(f.k).any(|o| {
        lead_is(&f.stmts[o], "TRY")
            && (o + 1..f.k)
                .any(|j| lead_is(&f.stmts[j], "CLEANUP") && f.ctx.parent_of(j) == Some(o))
    });
    if cleanup {
        return "cleanup";
    }
    if f.ctx.lies_in(f.stmts, f.k, &["WITH"]) {
        return "with-loop";
    }
    // `define` (ABAP-FIX-028): the file holds a macro definition
    if id == "ABAP-FIX-028" && f.stmts.iter().any(|s| lead_is(s, "DEFINE")) {
        return "define";
    }
    UNEXPLAINED
}

pub(super) fn classify_029(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let ret = c.n() == 2 && lead_is(c, "RETURN");
    if !lead_is(i, "EXIT") || o.plain() != i.plain() || !ret {
        return UNEXPLAINED;
    }
    if f.ctx.procedure(f.stmts, f.k).is_none() {
        return "event-block";
    }
    let cleanup = f.ctx.enclosing(f.k).any(|o| {
        lead_is(&f.stmts[o], "TRY")
            && (o + 1..f.k)
                .any(|j| lead_is(&f.stmts[j], "CLEANUP") && f.ctx.parent_of(j) == Some(o))
    });
    if cleanup {
        return "cleanup";
    }
    if f.stmts.iter().any(|s| lead_is(s, "DEFINE")) {
        return "define";
    }
    UNEXPLAINED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_compare::statements;

    /// A group of statements as one; none for the empty source.
    fn group(src: &str) -> Stmt {
        let all = statements(src).expect("a source that parses");
        if all.is_empty() {
            Stmt::empty(1)
        } else {
            Stmt::merge(&all)
        }
    }

    const EIGHT: &str = "a1 = 1.\na2 = 1.\na3 = 1.\na4 = 1.\na5 = 1.\na6 = 1.\na7 = 1.\na8 = 1.\n";

    /// The key of statement `k` of the file `src` when origami and ABAP
    /// Cleaner wrote `o` and `c` (sources of the statements it became),
    /// `group` statements of ABAP Cleaner's.
    fn key(id: &str, src: &str, k: usize, o: &str, c: &str, group: usize) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        let ctx = Ctx::new(src, &stmts).expect("a structure");
        let file = File {
            stmts: &stmts,
            k,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        let (i, o, c) = (&stmts[k], group_of(o), group_of(c));
        match id {
            "ABAP-FIX-027" | "ABAP-FIX-028" => classify_check(id, i, &o, &c, group, &file),
            "ABAP-FIX-029" => classify_029(i, &o, &c, &file),
            _ => classify_if_block(id, i, &o, &c, &file),
        }
    }

    /// The group of `src`; an `IF` that stays has no `ENDIF` in its group, so
    /// the one the source needs to parse is left out again.
    fn group_of(src: &str) -> Stmt {
        match statements(src) {
            Some(_) => group(src),
            None => statements(&format!("{src}ENDIF.\n"))
                .expect("a source that parses")
                .remove(0),
        }
    }

    #[test]
    fn keys_of_abap_fix_027() {
        let k = |src: &str, at, o: &str, c: &str, g| key("ABAP-FIX-027", src, at, o, c, g);
        let looped = |b: &str| format!("LOOP AT t INTO s.\n{b}ENDLOOP.\n");
        let src = looped("CHECK x = abap_true.\n");
        let origami = "IF x <> abap_true.\nCONTINUE.\nENDIF.\n";
        // abap-bool
        assert_eq!(
            k(
                &src,
                1,
                origami,
                "IF x = abap_false.\nCONTINUE.\nENDIF.\n",
                3
            ),
            "abap-bool"
        );
        assert_eq!(
            k(
                &src,
                1,
                origami,
                "IF x = abap_true.\nCONTINUE.\nENDIF.\n",
                3
            ),
            UNEXPLAINED
        );
        // de-morgan
        let src = looped("CHECK a <> 1 AND b <> 2.\n");
        assert_eq!(
            k(
                &src,
                1,
                "IF NOT ( a <> 1 AND b <> 2 ).\nCONTINUE.\nENDIF.\n",
                "IF a = 1 OR b = 2.\nCONTINUE.\nENDIF.\n",
                3
            ),
            "de-morgan"
        );
        // byte
        let src = looped("CHECK a BYTE-CO b.\n");
        assert_eq!(
            k(
                &src,
                1,
                "IF NOT a BYTE-CO b.\nCONTINUE.\nENDIF.\n",
                "IF a BYTE-CN b.\nCONTINUE.\nENDIF.\n",
                3
            ),
            "byte"
        );
        // chain: origami leaves it, ABAP Cleaner converts each element
        let src = looped("CHECK: a = 1, b = 2.\n");
        let chain = "IF a <> 1.\nCONTINUE.\nENDIF.\nIF b <> 2.\nCONTINUE.\nENDIF.\n";
        assert_eq!(k(&src, 1, "CHECK: a = 1, b = 2.\n", chain, 6), "chain");
        assert_eq!(k(&src, 1, "CHECK: a = 1, b = 2.\n", "", 1), UNEXPLAINED);
        // cleanup
        let src = looped("TRY.\nx = 1.\nCLEANUP.\nCHECK a = 1.\nENDTRY.\n");
        assert_eq!(
            k(
                &src,
                4,
                "CHECK a = 1.\n",
                "IF a <> 1.\nCONTINUE.\nENDIF.\n",
                3
            ),
            "cleanup"
        );
        // with-loop: ABAP Cleaner writes RETURN
        let src = "WITH t AS x SELECT * FROM x INTO @DATA(r).\nCHECK a = 1.\nENDWITH.\n";
        assert_eq!(
            k(
                src,
                1,
                "IF a <> 1.\nCONTINUE.\nENDIF.\n",
                "IF a <> 1.\nRETURN.\nENDIF.\n",
                3
            ),
            "with-loop"
        );
        // nothing explains it
        let src = looped("CHECK a = 1.\n");
        assert_eq!(
            k(
                &src,
                1,
                "CHECK a = 1.\n",
                "IF a <> 1.\nCONTINUE.\nENDIF.\n",
                3
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_028() {
        let k = |src: &str, at, o: &str, c: &str, g| key("ABAP-FIX-028", src, at, o, c, g);
        let src = "DEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\nMETHOD m.\na = 1.\nCHECK b = 1.\nENDMETHOD.\n";
        assert_eq!(
            k(src, 4, "CHECK b = 1.\n", "IF b <> 1.\nRETURN.\nENDIF.\n", 3),
            "define"
        );
        let src = "METHOD m.\na = 1.\nCHECK b = 1.\nENDMETHOD.\n";
        assert_eq!(
            k(src, 2, "CHECK b = 1.\n", "IF b <> 1.\nRETURN.\nENDIF.\n", 3),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                src,
                2,
                "IF b <> 1.\nRETURN.\nENDIF.\n",
                "IF b = abap_false.\nRETURN.\nENDIF.\n",
                3
            ),
            UNEXPLAINED
        );
        let src = "METHOD m.\na = 1.\nCHECK b = abap_true.\nENDMETHOD.\n";
        assert_eq!(
            k(
                src,
                2,
                "IF b <> abap_true.\nRETURN.\nENDIF.\n",
                "IF b = abap_false.\nRETURN.\nENDIF.\n",
                3
            ),
            "abap-bool"
        );
    }

    #[test]
    fn keys_of_abap_fix_029() {
        let k = |src: &str, at, o: &str, c: &str| key("ABAP-FIX-029", src, at, o, c, 1);
        // an event block
        assert_eq!(
            k("START-OF-SELECTION.\nEXIT.\n", 1, "EXIT.\n", "RETURN.\n"),
            "event-block"
        );
        // a procedure: origami should have rewritten it
        assert_eq!(
            k("FORM f.\nEXIT.\nENDFORM.\n", 1, "EXIT.\n", "RETURN.\n"),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                "FORM f.\nTRY.\nx = 1.\nCLEANUP.\nEXIT.\nENDTRY.\nENDFORM.\n",
                4,
                "EXIT.\n",
                "RETURN.\n"
            ),
            "cleanup"
        );
        assert_eq!(
            k(
                "DEFINE m.\nx = 1.\nEND-OF-DEFINITION.\nFORM f.\nEXIT.\nENDFORM.\n",
                3,
                "EXIT.\n",
                "RETURN.\n"
            ),
            "define"
        );
    }

    #[test]
    fn keys_of_abap_fix_030_and_031() {
        let looped = |b: &str| format!("LOOP AT t INTO s.\nz = 1.\n{b}ENDLOOP.\n");
        let block = |cond: &str| format!("IF {cond}.\n{EIGHT}ENDIF.\n");
        let src = looped(&block("x = abap_true"));
        let k = |src: &str, at, o: &str, c: &str| key("ABAP-FIX-030", src, at, o, c, 1);
        let new = |cond: &str| format!("IF {cond}.\nCONTINUE.\nENDIF.\n");
        // negation
        assert_eq!(
            k(&src, 2, &new("x <> abap_true"), &new("x = abap_false")),
            "abap-bool"
        );
        let src2 = looped(&block("a <> 1 AND b <> 2"));
        assert_eq!(
            k(
                &src2,
                2,
                &new("NOT ( a <> 1 AND b <> 2 )"),
                &new("a = 1 OR b = 2")
            ),
            "de-morgan"
        );
        // only origami rewrites: the block is small in lines
        let kept = "IF x = abap_true.\n";
        assert_eq!(k(&src, 2, &new("x <> abap_true"), kept), "line-count");
        // only ABAP Cleaner: a small block, a comment
        let small = looped("IF x = 1.\na = 1.\nENDIF.\n");
        assert_eq!(k(&small, 2, "IF x = 1.\n", &new("x <> 1")), "line-count");
        let commented = looped(&format!("IF x = 1.\n{EIGHT}ENDIF. \" end\n"));
        assert_eq!(k(&commented, 2, "IF x = 1.\n", &new("x <> 1")), "comment");
        // origami should have rewritten it
        assert_eq!(
            k(&src, 2, "IF x = abap_true.\n", &new("x <> abap_true")),
            UNEXPLAINED
        );
        // a block in a procedure: ABAP-FIX-031
        let m = format!("METHOD m.\nz = 1.\n{}ENDMETHOD.\n", block("a = 1"));
        assert_eq!(
            key(
                "ABAP-FIX-031",
                &m,
                2,
                "IF a = 1.\n",
                "IF a <> 1.\nRETURN.\nENDIF.\n",
                1
            ),
            UNEXPLAINED
        );
        let m = "METHOD m.\nz = 1.\nIF a = 1.\nb = 1.\nENDIF.\nENDMETHOD.\n".to_string();
        assert_eq!(
            key(
                "ABAP-FIX-031",
                &m,
                2,
                "IF a = 1.\n",
                "IF a <> 1.\nRETURN.\nENDIF.\n",
                1
            ),
            "line-count"
        );
    }

    #[test]
    fn statements_are_aligned_with_the_input() {
        let s = |src: &str| statements(src).unwrap();
        let ctx = |src: &str| Ctx::new(src, &s(src)).unwrap();
        // 027: a CHECK that becomes IF, CONTINUE, ENDIF, one that stays
        let src = "LOOP AT t INTO s.\nCHECK a = 1.\nCHECK b = 2.\nENDLOOP.\n";
        let y = s("LOOP AT t INTO s.\nIF a <> 1.\nCONTINUE.\nENDIF.\nCHECK b = 2.\nENDLOOP.\n");
        assert_eq!(
            align("ABAP-FIX-027", &s(src), &y, &ctx(src)),
            Some(vec![1, 3, 1, 1])
        );
        // a chain converted by ABAP Cleaner
        let src = "LOOP AT t INTO s.\nCHECK: a = 1, b = 2.\nENDLOOP.\n";
        let y = s(
            "LOOP AT t INTO s.\nIF a <> 1.\nCONTINUE.\nENDIF.\nIF b <> 2.\nCONTINUE.\nENDIF.\nENDLOOP.\n",
        );
        assert_eq!(
            align("ABAP-FIX-027", &s(src), &y, &ctx(src)),
            Some(vec![1, 6, 1])
        );
        // 030: the IF of a rewritten block becomes three statements, its ENDIF none
        let src = format!("LOOP AT t INTO s.\nIF a = 1.\n{EIGHT}ENDIF.\nENDLOOP.\n");
        let out = format!("LOOP AT t INTO s.\nIF a <> 1.\nCONTINUE.\nENDIF.\n{EIGHT}ENDLOOP.\n");
        let sizes = align("ABAP-FIX-030", &s(&src), &s(&out), &ctx(&src)).unwrap();
        assert_eq!(sizes.len(), 12);
        assert_eq!((sizes[1], sizes[10]), (3, 0));
        // a block that stays keeps its ENDIF
        assert_eq!(
            align("ABAP-FIX-030", &s(&src), &s(&src), &ctx(&src)),
            Some(vec![1; 12])
        );
        // nested blocks of an end chain, only the outer one rewritten
        let src =
            format!("LOOP AT t INTO s.\nIF a = 1.\nIF b = 1.\n{EIGHT}ENDIF.\nENDIF.\nENDLOOP.\n");
        let out = format!(
            "LOOP AT t INTO s.\nIF a <> 1.\nCONTINUE.\nENDIF.\nIF b = 1.\n{EIGHT}ENDIF.\nENDLOOP.\n"
        );
        let sizes = align("ABAP-FIX-030", &s(&src), &s(&out), &ctx(&src)).unwrap();
        assert_eq!((sizes[1], sizes[2], sizes[11], sizes[12]), (3, 1, 1, 0));
    }
}
