//! The keys of ABAP-FIX-022 to 026 ("Differences from ABAP Cleaner 1.29.2"
//! in docs/REWRITES.md), for `fix-compare`, and the alignment of ABAP
//! Cleaner's statements with the input's for the rules that remove or split
//! statements.
//!
//! As in the sibling modules, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`), both as the group of statements one input statement
//! became (empty when it was removed), from the specification's definitions
//! read anew from the tokens; the rules are not called.

use super::p2::{File, lead, lead_is};
use super::*;

// ---- the alignment ---------------------------------------------------------

/// The declarations ABAP-FIX-025 unchains.
const DECLARATIONS_025: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "CLASS-DATA",
    "FIELD-SYMBOLS",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "INTERFACES",
    "ALIASES",
];

fn empty_statement(s: &Stmt) -> bool {
    s.kinds.iter().all(|k| matches!(*k, PERIOD | COLON | COMMA))
}

fn is_section(s: &Stmt) -> bool {
    s.n() >= 3
        && ["PUBLIC", "PROTECTED", "PRIVATE"]
            .iter()
            .any(|w| s.free_is(0, w))
        && s.free_is(1, "SECTION")
}

/// The depth-0 free `=` words of a statement in name position.
fn equals(s: &Stmt) -> Vec<usize> {
    if s.kind(0) != WORD || lead(s).is_some() || s.has(COLON) || s.has(COMMA) {
        return Vec::new();
    }
    s.at_depth_0(0..s.period())
        .into_iter()
        .filter(|&k| s.free_is(k, "="))
        .collect()
}

/// How many statements ABAP Cleaner may have made of `s` when it runs `id`.
fn allowed(id: &str, s: &Stmt) -> Vec<usize> {
    match id {
        "ABAP-FIX-022" if empty_statement(s) => vec![1, 0],
        "ABAP-FIX-023" if is_section(s) => vec![1, 0],
        "ABAP-FIX-024" if lead_is(s, "CLEAR") => vec![1, 0],
        // ABAP Cleaner unchains the declarations and, with its option
        // `ExecuteOnComplexCommands`, other chains with the colon after more
        // than the keyword
        "ABAP-FIX-025" => match chain_elements(s) {
            Some(n) if n >= 2 => (1..=n).collect(),
            _ => vec![1],
        },
        "ABAP-FIX-026" => match equals(s).len() {
            n if n >= 2 => vec![1, n],
            _ => vec![1],
        },
        _ => vec![1],
    }
}

/// For each statement `x` of the input the number of statements `y` of ABAP
/// Cleaner's output it became, as a monotone assignment of the least cost: a
/// statement that stays costs 1 when its tokens changed, a group of
/// statements of a split costs nothing when each starts with the lead word of
/// the chain (ABAP-FIX-025), a removed statement nothing. `None` when no
/// assignment exists.
pub(crate) fn align(id: &str, x: &[Stmt], y: &[Stmt]) -> Option<Vec<usize>> {
    let allowed: Vec<Vec<usize>> = x.iter().map(|s| allowed(id, s)).collect();
    solve(&allowed, y.len(), &|k, j, size| match size {
        0 => 0,
        1 => u32::from(!same_tokens(&x[k], &y[j])),
        _ => {
            let lead = &x[k].tokens[0].0;
            let ok = id != "ABAP-FIX-025" || y[j..j + size].iter().all(|s| s.tokens[0].0 == *lead);
            if ok { 0 } else { NO }
        }
    })
}

/// The cost of an impossible assignment.
pub(super) const NO: u32 = u32::MAX / 2;

pub(super) fn same_tokens(a: &Stmt, b: &Stmt) -> bool {
    a.tokens
        .iter()
        .map(|t| &t.0)
        .eq(b.tokens.iter().map(|t| &t.0))
}

/// The assignment of least cost: statement `k` of the input becomes `size`
/// statements, one of `allowed[k]`, starting at statement `j` of the output
/// of `m` statements, which costs `cost(k, j, size)`.
pub(super) fn solve(
    allowed: &[Vec<usize>],
    m: usize,
    cost: &dyn Fn(usize, usize, usize) -> u32,
) -> Option<Vec<usize>> {
    let n = allowed.len();
    let mut lo = vec![0usize; n + 1];
    let mut hi = vec![0usize; n + 1];
    for k in 0..n {
        lo[k + 1] = lo[k] + allowed[k].iter().min().copied().unwrap_or(1);
        hi[k + 1] = hi[k] + allowed[k].iter().max().copied().unwrap_or(1);
    }
    // cost and choice per state (statement, position in y)
    let mut f: Vec<Vec<(u32, usize)>> = Vec::with_capacity(n + 1);
    f.push(vec![(0, 0)]);
    for k in 0..n {
        let width = hi[k + 1].min(m).saturating_sub(lo[k + 1]) + 1;
        let mut next = vec![(NO, 0usize); width];
        for (d, &(c, _)) in f[k].iter().enumerate() {
            if c >= NO {
                continue;
            }
            let j = lo[k] + d;
            for &size in &allowed[k] {
                let j2 = j + size;
                if j2 > m || j2 < lo[k + 1] || j2 - lo[k + 1] >= width {
                    continue;
                }
                let total = c.saturating_add(cost(k, j, size));
                let slot = &mut next[j2 - lo[k + 1]];
                if total < slot.0 || (total == slot.0 && size == 1) {
                    *slot = (total, size);
                }
            }
        }
        f.push(next);
    }
    if m < lo[n] || m - lo[n] >= f[n].len() || f[n][m - lo[n]].0 >= NO {
        return None;
    }
    let mut sizes = vec![0; n];
    let mut j = m;
    for k in (0..n).rev() {
        let size = f[k + 1][j - lo[k + 1]].1;
        sizes[k] = size;
        j -= size;
    }
    Some(sizes)
}

// ---- the keys --------------------------------------------------------------

/// The comments of `s` attached to a token other than the first token's
/// leading comments.
fn commented_inside(s: &Stmt) -> bool {
    s.trailing.iter().any(|&t| t) || s.leading.iter().skip(1).any(|&l| l)
}

/// Conditions 1 and 2 of ABAP-FIX-022 for statement `k`: empty, with no
/// comment but leading comments of its first token, and, with such comments,
/// followed by a statement that is not empty.
fn taken_022(stmts: &[Stmt], k: usize) -> bool {
    let s = &stmts[k];
    empty_statement(s)
        && !commented_inside(s)
        && (!s.leading.first().is_some_and(|&l| l)
            || stmts[k + 1..].iter().any(|n| !empty_statement(n)))
}

/// Whether the token behind statement `k` (the first token of the first
/// statement after it that conditions 1 and 2 do not take) is glued.
fn glued_behind(stmts: &[Stmt], k: usize) -> bool {
    (k + 1..stmts.len())
        .find(|&j| !taken_022(stmts, j))
        .is_some_and(|j| stmts[j].glued(0))
}

pub(super) fn classify_022(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    if !empty_statement(i) || o.plain() != i.plain() || !c.tokens.is_empty() {
        UNEXPLAINED
    } else if commented_inside(i) {
        "comment"
    } else if taken_022(f.stmts, f.k) && glued_behind(f.stmts, f.k) {
        "glued"
    } else {
        UNEXPLAINED
    }
}

/// The comment lines the class builder writes into a class pool.
fn generated(comment: &str) -> bool {
    comment.starts_with("*\"*")
}

pub(super) fn classify_023(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let next = f.stmts.get(f.k + 1);
    if is_section(i)
        && i.n() == 3
        && o.plain() == i.plain()
        && c.tokens.is_empty()
        && i.comments
            .iter()
            .chain(next.iter().flat_map(|n| &n.comments))
            .any(|x| generated(x))
    {
        "include-warning"
    } else {
        UNEXPLAINED
    }
}

/// The comment ABAP Cleaner writes in front of a `CLEAR` at the end of a
/// procedure, normalized.
fn todo_comment() -> String {
    crate::fix_compare::norm("\" TODO: remove needless CLEAR (ABAP cleaner)")
}

pub(super) fn classify_024(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    if !lead_is(i, "CLEAR") || o.plain() != i.plain() {
        return UNEXPLAINED;
    }
    // `end-of-procedure`: the statement as it is, one comment line more
    let todo = todo_comment();
    if c.plain() == i.plain() && c.comments.len() == i.comments.len() + 1 {
        let mut rest = c.comments.clone();
        if let Some(at) = rest.iter().position(|x| *x == todo) {
            rest.remove(at);
            if rest == i.comments {
                return "end-of-procedure";
            }
        }
    }
    if c.plain() == i.plain() {
        return UNEXPLAINED;
    }
    // `assert-before`: ABAP Cleaner lets `ASSERT`, `BREAK-POINT` and
    // `LOG-POINT` stand in front of the `CLEAR`
    let procedure = f.ctx.procedure(f.stmts, f.k);
    if procedure.is_some_and(|p| {
        (p + 1..f.k).any(|j| {
            ["ASSERT", "BREAK-POINT", "LOG-POINT"]
                .iter()
                .any(|w| lead_is(&f.stmts[j], w))
        })
    }) {
        return "assert-before";
    }
    // `comment`: comments on what would be removed
    if commented_inside(i) {
        return "comment";
    }
    UNEXPLAINED
}

/// Whether the statement holds `BEGIN OF` or `END OF`.
fn structure(s: &Stmt) -> bool {
    (0..s.n().saturating_sub(1)).any(|k| {
        s.kind(k) == WORD
            && matches!(s.t(k), "BEGIN" | "END")
            && s.kind(k + 1) == WORD
            && s.t(k + 1) == "OF"
    })
}

pub(super) fn classify_025(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    let Some(colon) = (0..i.n()).find(|&k| i.kind(k) == COLON) else {
        return UNEXPLAINED;
    };
    // `colon-comment`: the same statements, the comments in other places
    if o.plain() == c.plain() {
        let (mut a, mut b) = (o.comments.clone(), c.comments.clone());
        a.sort();
        b.sort();
        return if a == b && colon == 1 && (i.trailing[colon] || i.leading[colon + 1]) {
            "colon-comment"
        } else {
            UNEXPLAINED
        };
    }
    if o.plain() != i.plain() || c.plain() == i.plain() {
        return UNEXPLAINED;
    }
    let declaration = lead(i).is_some_and(|(_, w)| DECLARATIONS_025.contains(&w))
        && (1..colon).all(|k| i.kind(k) == PRAGMA);
    // `structure`
    if declaration && structure(i) {
        return "structure";
    }
    // `pragma`: a pragma at the start of an element, or in front of the colon
    if declaration
        && ((0..i.n().saturating_sub(1)).any(|k| i.kind(k) == COMMA && i.kind(k + 1) == PRAGMA)
            || i.kind(1) == PRAGMA)
    {
        return "pragma";
    }
    // `complex`: the colon stands after more than the keyword
    if !declaration && colon > 1 && chain_elements(i).is_some_and(|n| n >= 2) {
        return "complex";
    }
    UNEXPLAINED
}

pub(super) fn classify_026(i: &Stmt, o: &Stmt, c: &Stmt) -> &'static str {
    if equals(i).len() < 2 || o.plain() != i.plain() || c.plain() == i.plain() {
        return UNEXPLAINED;
    }
    if i.has(PRAGMA) {
        "pragma"
    } else if commented_inside(i) {
        "comment"
    } else {
        UNEXPLAINED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_compare::statements;

    /// A group of statements as one; none for the empty source.
    fn group(src: &str) -> Stmt {
        let all = statements(src).expect("a source that parses");
        if all.is_empty() {
            Stmt {
                line: 1,
                text: String::new(),
                tokens: Vec::new(),
                kinds: Vec::new(),
                leading: Vec::new(),
                trailing: Vec::new(),
                lines: Vec::new(),
                comments: Vec::new(),
                lead: None,
            }
        } else {
            Stmt::merge(&all)
        }
    }

    /// The key of statement `k` of `src` when origami and ABAP Cleaner wrote
    /// `o` and `c` (sources of the statements it became).
    fn key(id: &str, src: &str, k: usize, o: &str, c: &str) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        let ctx = crate::fix_classify::Ctx::new(src, &stmts).expect("a structure");
        let file = File {
            stmts: &stmts,
            k,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        let (i, o, c) = (&stmts[k], group(o), group(c));
        match id {
            "ABAP-FIX-022" => classify_022(i, &o, &c, &file),
            "ABAP-FIX-023" => classify_023(i, &o, &c, &file),
            "ABAP-FIX-024" => classify_024(i, &o, &c, &file),
            "ABAP-FIX-025" => classify_025(i, &o, &c),
            _ => classify_026(i, &o, &c),
        }
    }

    #[test]
    fn keys_of_abap_fix_022() {
        let k = |src: &str, at, o: &str, c: &str| key("ABAP-FIX-022", src, at, o, c);
        let src = "x = 1.\n... \" placeholder\n";
        // the third period carries the comment: origami leaves it, ABAP
        // Cleaner removes it
        assert_eq!(k(src, 3, ".", ""), "comment");
        // no comment on it: origami should have removed it
        assert_eq!(k("x = 1.\n...\n", 3, ".", ""), UNEXPLAINED);
        // ABAP Cleaner kept it as well, or origami removed it
        assert_eq!(k(src, 3, ".", "."), UNEXPLAINED);
        assert_eq!(k(src, 3, "", ""), UNEXPLAINED);
        // a statement that is not empty
        assert_eq!(k("x = 1. \" c\n", 0, "x = 1.", ""), UNEXPLAINED);
        // the first two periods of `... " c` are glued to the third, which
        // carries the comment and stays: origami leaves them
        let glued = "x = 1.\n... \" placeholder\n";
        assert_eq!(k(glued, 1, ".", ""), "glued");
        assert_eq!(k(glued, 2, ".", ""), "glued");
        // a period glued to the next statement, behind a comment line, at
        // the start of the file, and the empty statements in between
        assert_eq!(k("\" c\n.y = 2.\n", 0, ".", ""), "glued");
        assert_eq!(k(".y = 2.\n", 0, ".", ""), "glued");
        assert_eq!(k("x = 1.\n..y = 2.\n", 1, ".", ""), "glued");
        // the token behind is not glued: origami should have removed it
        assert_eq!(k("x = 1.\n. y = 2.\n", 1, ".", ""), UNEXPLAINED);
        assert_eq!(k("x = 1.\n...\n", 1, ".", ""), UNEXPLAINED);
        // a statement that conditions 1 and 2 do not take stands behind, so
        // its token counts, not the later one
        assert_eq!(k("x = 1.\n.\n. \" c\n.y = 2.\n", 1, ".", ""), UNEXPLAINED);
        // ABAP Cleaner kept it
        assert_eq!(k(glued, 1, ".", "."), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_023() {
        let k = |src: &str, at, o: &str, c: &str| key("ABAP-FIX-023", src, at, o, c);
        let src = "CLASS c DEFINITION FINAL.\n  PUBLIC SECTION.\n    METHODS m.\n  PROTECTED SECTION.\n*\"* do not include other source files here!!!\n  PRIVATE SECTION.\nENDCLASS.\n";
        // origami leaves the section whose next statement has the generated
        // comment in front of it, ABAP Cleaner removes both
        let section = "PRIVATE SECTION.";
        assert_eq!(k(src, 3, "PROTECTED SECTION.", ""), "include-warning");
        assert_eq!(k(src, 3, "PROTECTED SECTION.", section), UNEXPLAINED);
        // another comment
        let other = src.replace("*\"* do not include other source files here!!!", "\" c");
        assert_eq!(k(&other, 3, "PROTECTED SECTION.", ""), UNEXPLAINED);
        // origami removed it too
        assert_eq!(k(src, 3, "", ""), UNEXPLAINED);
    }

    #[test]
    fn keys_of_abap_fix_024() {
        let k = |src: &str, at, o: &str, c: &str| key("ABAP-FIX-024", src, at, o, c);
        let m = |body: &str| format!("METHOD m.\nDATA a TYPE i.\n{body}ENDMETHOD.\n");
        // ABAP Cleaner adds a comment in front of the CLEAR at the end
        let src = m("a = 1.\nCLEAR a.\n");
        let todo = "\" TODO: remove needless CLEAR (ABAP cleaner)\nCLEAR a.\n";
        assert_eq!(k(&src, 3, "CLEAR a.", todo), "end-of-procedure");
        assert_eq!(k(&src, 3, "CLEAR a.", "CLEAR a.\n"), UNEXPLAINED);
        assert_eq!(
            k(&src, 3, "CLEAR a.", "\" another\nCLEAR a.\n"),
            UNEXPLAINED
        );
        // ASSERT in front of the CLEAR
        let assert = m("ASSERT 1 = 1.\nCLEAR a.\n");
        assert_eq!(k(&assert, 3, "CLEAR a.", ""), "assert-before");
        let log = m("BREAK-POINT.\nCLEAR a.\n");
        assert_eq!(k(&log, 3, "CLEAR a.", ""), "assert-before");
        // no statement in front that ABAP Cleaner skips
        let plain = m("CLEAR a.\n");
        assert_eq!(k(&plain, 2, "CLEAR a.", ""), UNEXPLAINED);
        // a comment on what would be removed
        let commented = m("CLEAR a. \" c\n");
        assert_eq!(k(&commented, 2, "CLEAR a. \" c\n", ""), "comment");
        let chain = m("CLEAR: b, a \" c\n  .\n");
        assert_eq!(
            k(&chain, 2, "CLEAR: b, a \" c\n  .\n", "CLEAR: b.\n"),
            "comment"
        );
    }

    #[test]
    fn keys_of_abap_fix_025() {
        let k = |src: &str, o: &str, c: &str| key("ABAP-FIX-025", src, 0, o, c);
        // a structure in the chain: ABAP Cleaner unchains the rest
        let s = "TYPES: BEGIN OF s, a TYPE i, END OF s, t TYPE i.\n";
        assert_eq!(
            k(
                s,
                s,
                "TYPES: BEGIN OF s, a TYPE i, END OF s.\nTYPES t TYPE i.\n"
            ),
            "structure"
        );
        assert_eq!(k(s, s, s), UNEXPLAINED);
        // the colon after more than the keyword
        let c = "APPEND x TO : a, b.\n";
        assert_eq!(k(c, c, "APPEND x TO a.\nAPPEND x TO b.\n"), "complex");
        let eq = "lv_x = : 1, 2.\n";
        assert_eq!(k(eq, eq, "lv_x = 1.\nlv_x = 2.\n"), "complex");
        // a pragma at the start of an element
        let p = "DATA: a TYPE i, ##NEEDED b TYPE i.\n";
        assert_eq!(
            k(p, p, "DATA a TYPE i ##NEEDED.\nDATA b TYPE i.\n"),
            "pragma"
        );
        let q = "DATA ##NEEDED: a TYPE i, b TYPE i.\n";
        assert_eq!(k(q, q, "DATA a TYPE i.\nDATA b TYPE i.\n"), "pragma");
        // plain chains origami should have unchained
        let d = "DATA: a TYPE i, b TYPE i.\n";
        assert_eq!(k(d, d, "DATA a TYPE i.\nDATA b TYPE i.\n"), UNEXPLAINED);
        // comments after the colon: the same statements, the comments elsewhere
        let cc = "DATA: \" first\n  a TYPE i, b TYPE i.\n";
        assert_eq!(
            k(
                cc,
                "DATA \" first\n  a TYPE i.\nDATA b TYPE i.\n",
                "\" first\nDATA a TYPE i.\nDATA b TYPE i.\n"
            ),
            "colon-comment"
        );
        assert_eq!(
            k(
                cc,
                "DATA \" first\n  a TYPE i.\nDATA b TYPE i.\n",
                "\" other\nDATA a TYPE i.\nDATA b TYPE i.\n"
            ),
            UNEXPLAINED
        );
        // comment lines between the colon and the first element
        let doc = "METHODS:\n\"! doc\n  a,\n  b.\n";
        assert_eq!(
            k(
                doc,
                "METHODS\n\"! doc\n  a.\nMETHODS b.\n",
                "\"! doc\nMETHODS a.\nMETHODS b.\n"
            ),
            "colon-comment"
        );
        // no comment after the colon
        let late = "METHODS: a,\n  \"! doc\n  b.\n";
        assert_eq!(
            k(
                late,
                "METHODS a.\n\"! doc\nMETHODS b.\n",
                "METHODS a.\nMETHODS b. \"! doc\n"
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_026() {
        let k = |src: &str, o: &str, c: &str| key("ABAP-FIX-026", src, 0, o, c);
        let split = "b = c.\na = b.\n";
        let p = "a = b = c ##NEEDED.\n";
        assert_eq!(k(p, p, split), "pragma");
        let comment = "a = \" c\n  b = c.\n";
        assert_eq!(k(comment, comment, split), "comment");
        let plain = "a = b = c.\n";
        assert_eq!(k(plain, plain, split), UNEXPLAINED);
        assert_eq!(k(p, "b = c ##NEEDED.\na = b.\n", split), UNEXPLAINED);
        // a single assignment is no multiple assignment
        let one = "a = b. \" c\n";
        assert_eq!(k(one, one, "a = b.\n"), UNEXPLAINED);
    }

    #[test]
    fn statements_are_aligned_with_the_input() {
        let s = |src: &str| statements(src).unwrap();
        // 022: removed periods, the one that stays
        let x = s("a = 1..\n...\nb = 2.\n");
        let y = s("a = 1.\nb = 2.\n");
        assert_eq!(align("ABAP-FIX-022", &x, &y), Some(vec![1, 0, 0, 0, 0, 1]));
        // the third period stays
        let y = s("a = 1.\n.\nb = 2.\n");
        let sizes = align("ABAP-FIX-022", &x, &y).unwrap();
        assert_eq!(sizes.iter().sum::<usize>(), 3);
        // 023: the first of two sections is kept, the second removed
        let x = s("CLASS c DEFINITION.\nPUBLIC SECTION.\nPRIVATE SECTION.\nENDCLASS.\n");
        let y = s("CLASS c DEFINITION.\nPUBLIC SECTION.\nENDCLASS.\n");
        assert_eq!(align("ABAP-FIX-023", &x, &y), Some(vec![1, 1, 0, 1]));
        // 025: a chain becomes statements that start with its keyword
        let x = s("DATA: a TYPE i, b TYPE i, c TYPE i.\nDATA d TYPE i.\n");
        let y = s("DATA a TYPE i.\nDATA b TYPE i.\nDATA c TYPE i.\nDATA d TYPE i.\n");
        assert_eq!(align("ABAP-FIX-025", &x, &y), Some(vec![3, 1]));
        // a chain that is left stays one
        let y = s("DATA: a TYPE i, b TYPE i, c TYPE i.\nDATA d TYPE i.\n");
        assert_eq!(align("ABAP-FIX-025", &x, &y), Some(vec![1, 1]));
        // 026: one assignment per equals sign
        let x = s("a = b = c = 1.\nd = 2.\n");
        let y = s("c = 1.\nb = c.\na = b.\nd = 2.\n");
        assert_eq!(align("ABAP-FIX-026", &x, &y), Some(vec![3, 1]));
        // no assignment exists
        let y = s("a = 1.\n");
        assert_eq!(align("ABAP-FIX-026", &x, &y), None);
    }
}
