//! The keys of ABAP-FIX-040 to ABAP-FIX-042 ("Differences from ABAP Cleaner
//! 1.29.2" in docs/REWRITES.md), for `fix-compare`.
//!
//! As in the sibling modules, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`); the specification's definitions (E5, the conditions of
//! the three rules) are read anew from the tokens, the rules and their E5
//! are not called. Where several conditions of a rule fail in one
//! statement, the key of the first in the order of the conditions gets it.
//! The reading is smaller than E5's: a key is assigned only when its own
//! condition is found, never because nothing else fits.

use super::p2::{File, lead, lead_is, tail_start, tx, variable_name};
use super::*;

/// The type of an entry, as far as the keys need it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Str,
    C,
    Csequence,
    Other,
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

/// The type a declaration element states ("Type"), `LIKE` followed one
/// level down.
fn element_type(f: &File, k: usize, s: &Stmt, e: &Range<usize>, depth: usize) -> Ty {
    let mut from = e.start + 1;
    let mut bracket = false;
    if from < e.end && s.kind(from) == LPAREN && s.glued(from) {
        match s.close_of(from) {
            Some(close) if close < e.end => {
                from = close + 1;
                bracket = true;
            }
            _ => return Ty::Other,
        }
    }
    let to = s
        .at_depth_0(from..e.end)
        .into_iter()
        .find(|&x| s.free_is(x, "VALUE") || s.free_is(x, "READ-ONLY"))
        .unwrap_or(e.end);
    let r: Vec<&str> = (from..to).map(|x| s.t(x)).collect();
    match r.as_slice() {
        [] => Ty::C,
        ["LENGTH", _] => Ty::C,
        ["TYPE", "STRING"] if !bracket => Ty::Str,
        ["TYPE", "C"] | ["TYPE", "C", "LENGTH", _] => Ty::C,
        ["LIKE", y] if depth < 4 && !y.contains('-') => {
            declared(f, k, y, depth + 1).map_or(Ty::Other, |d| d.ty)
        }
        _ => Ty::Other,
    }
}

/// What the procedure of statement `k` declares for the name `name`.
struct Declared {
    ty: Ty,
    inline: bool,
}

fn declared(f: &File, k: usize, name: &str, depth: usize) -> Option<Declared> {
    let p = f.ctx.procedure(f.stmts, k)?;
    // the parameters of a form, and of the method element
    let signature = &f.stmts[p];
    if lead_is(signature, "FORM") {
        let found = (0..signature.n()).find(|&x| {
            signature.kind(x) == WORD
                && signature.t(x) == name
                && (x == 0 || signature.t(x - 1) != "TYPE")
        });
        if let Some(x) = found {
            let after = if signature.kind(x + 1) == RPAREN {
                x + 2
            } else {
                x + 1
            };
            return Some(Declared {
                ty: parameter_type(signature, after),
                inline: false,
            });
        }
    }
    if lead_is(signature, "METHOD")
        && let Some(e) = method_element(f, p)
    {
        let (s, e) = e;
        let found = e.clone().find(|&x| {
            s.kind(x) == WORD && s.t(x) == name && (x + 1 < e.end) && {
                s.free_is(x + 1, "TYPE") || s.free_is(x + 1, "LIKE") || s.kind(x + 1) == RPAREN
            }
        });
        if let Some(x) = found {
            let after = if s.kind(x + 1) == RPAREN {
                x + 2
            } else {
                x + 1
            };
            return Some(Declared {
                ty: parameter_type(s, after),
                inline: false,
            });
        }
    }
    for j in p + 1..k {
        let s = &f.stmts[j];
        if let Some((l, w)) = lead(s)
            && matches!(w, "DATA" | "STATICS" | "CONSTANTS")
        {
            for e in elements(s, l) {
                if s.kind(e.start) == WORD && s.t(e.start) == name {
                    return Some(Declared {
                        ty: element_type(f, j, s, &e, depth),
                        inline: false,
                    });
                }
            }
        }
        // `DATA(name) = …` as the first tokens of the statement
        if s.n() > 6
            && matches!(s.t(0), "DATA" | "FINAL")
            && s.kind(1) == LPAREN
            && s.t(2) == name
            && s.kind(3) == RPAREN
            && s.free_is(4, "=")
        {
            return Some(Declared {
                ty: inline_type(s),
                inline: true,
            });
        }
    }
    None
}

/// The type of `DATA(x) = rest .`.
fn inline_type(s: &Stmt) -> Ty {
    let r = 5..tail_start(s);
    if r.len() == 1 {
        match s.kind(r.start) {
            STRING_LITERAL | TEMPLATE_FULL => return Ty::Str,
            CHAR_LITERAL => return Ty::C,
            _ => {}
        }
    }
    if r.len() > 1 && s.kind(r.start) == TEMPLATE_HEAD && s.close_of(r.start) == Some(r.end - 1) {
        return Ty::Str;
    }
    if r.len() > 1 && s.at_depth_0(r).into_iter().any(|x| s.free_is(x, "&&")) {
        return Ty::Str;
    }
    Ty::Other
}

fn parameter_type(s: &Stmt, at: usize) -> Ty {
    if at + 1 < s.n() && s.free_is(at, "TYPE") && s.kind(at + 1) == WORD {
        return match s.t(at + 1) {
            "STRING" => Ty::Str,
            "C" => Ty::C,
            "CSEQUENCE" => Ty::Csequence,
            _ => Ty::Other,
        };
    }
    Ty::Other
}

/// The `METHODS` element that declares the method of procedure `p`, with
/// its statement, when the file has exactly one.
fn method_element<'a>(f: &File<'a>, p: usize) -> Option<(&'a Stmt, Range<usize>)> {
    let s = &f.stmts[p];
    let (definition, m) = if s.n() == 3 && s.kind(1) == WORD {
        let class = f.ctx.parent_of(p)?;
        let c = &f.stmts[class];
        if !(c.n() == 4
            && c.kinds == [WORD, WORD, WORD, PERIOD]
            && c.t(0) == "CLASS"
            && c.t(2) == "IMPLEMENTATION")
        {
            return None;
        }
        let name = c.t(1);
        let definitions: Vec<usize> = (0..f.stmts.len())
            .filter(|&k| {
                lead_is(&f.stmts[k], "CLASS")
                    && tx(&f.stmts[k], 1) == name
                    && f.ctx.closer_of(k).is_some()
                    && (0..f.stmts[k].n()).any(|x| f.stmts[k].free_is(x, "DEFINITION"))
            })
            .collect();
        let [d] = definitions.as_slice() else {
            return None;
        };
        (*d, s.t(1))
    } else if s.n() == 5 && s.kinds == [WORD, WORD, SELECTOR, WORD, PERIOD] {
        let name = s.t(1);
        let interfaces: Vec<usize> = (0..f.stmts.len())
            .filter(|&k| {
                lead_is(&f.stmts[k], "INTERFACE")
                    && tx(&f.stmts[k], 1) == name
                    && f.ctx.closer_of(k).is_some()
            })
            .collect();
        let [d] = interfaces.as_slice() else {
            return None;
        };
        (*d, s.t(3))
    } else {
        return None;
    };
    let closer = f.ctx.closer_of(definition)?;
    let mut found = Vec::new();
    for t in &f.stmts[definition + 1..closer] {
        if let Some((l, w)) = lead(t)
            && matches!(w, "METHODS" | "CLASS-METHODS")
        {
            for e in elements(t, l) {
                if t.kind(e.start) == WORD
                    && t.t(e.start).strip_prefix('!').unwrap_or(t.t(e.start)) == m
                {
                    found.push((t, e));
                }
            }
        }
    }
    let [(t, e)] = found.as_slice() else {
        return None;
    };
    Some((*t, e.clone()))
}

/// Whether the signature of the method of procedure `p` is known.
fn signature_known(f: &File, p: usize) -> bool {
    let Some((s, e)) = method_element(f, p) else {
        return false;
    };
    !e.clone().any(|x| {
        s.free_is(x, "REDEFINITION")
            || (s.free_is(x, "FOR")
                && !(x + 1 < e.end && matches!(s.t(x + 1), "TESTING" | "EVENT")))
    })
}

/// Condition 5 of ABAP-FIX-040: the method of procedure `p` lies in the
/// block of `CLASS c IMPLEMENTATION.`, `CLASS c DEFINITION` opens a block,
/// none of these statements holds `INHERITING`, and no token of their blocks
/// is `word`.
fn class_allows(f: &File, p: usize, word: &str) -> bool {
    let Some(class) = f.ctx.parent_of(p) else {
        return false;
    };
    let c = &f.stmts[class];
    if !(c.n() == 4
        && c.kinds == [WORD, WORD, WORD, PERIOD]
        && c.t(0) == "CLASS"
        && c.t(2) == "IMPLEMENTATION")
    {
        return false;
    }
    let definitions: Vec<usize> = (0..f.stmts.len())
        .filter(|&k| {
            lead_is(&f.stmts[k], "CLASS")
                && tx(&f.stmts[k], 1) == c.t(1)
                && (0..f.stmts[k].n()).any(|x| f.stmts[k].free_is(x, "DEFINITION"))
        })
        .collect();
    let opening: Vec<usize> = definitions
        .iter()
        .copied()
        .filter(|&k| f.ctx.closer_of(k).is_some())
        .collect();
    if opening.is_empty()
        || definitions
            .iter()
            .any(|&k| (0..f.stmts[k].n()).any(|x| f.stmts[k].free_is(x, "INHERITING")))
    {
        return false;
    }
    !opening.iter().any(|&k| {
        let end = f.ctx.closer_of(k).unwrap_or(k);
        f.stmts[k..=end]
            .iter()
            .any(|s| (0..s.n()).any(|x| s.kind(x) == WORD && s.t(x) == word))
    })
}

/// Whether a comment or a pragma stands from the keyword to the tail.
fn inside_comment_or_pragma(i: &Stmt) -> bool {
    let end = tail_start(i);
    (0..end).any(|x| i.trailing[x] || (x > 0 && i.leading[x]) || i.kind(x) == PRAGMA)
}

/// ABAP-FIX-040 and ABAP-FIX-041: the key of one statement that differs.
pub(super) fn classify_text(id: &str, i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let keyword = if id == "ABAP-FIX-040" {
        "CONDENSE"
    } else {
        "TRANSLATE"
    };
    if i.t(0) != keyword {
        return UNEXPLAINED;
    }
    let rewrote = |x: &Stmt| x.plain() != i.plain();
    let (by_origami, by_cleaner) = (rewrote(o), rewrote(c));
    let v = i.t(1);
    // origami rewrote, ABAP Cleaner did not
    if by_origami && !by_cleaner {
        if declared(f, f.k, v, 0).is_some_and(|d| d.inline) {
            return "inline";
        }
        return UNEXPLAINED;
    }
    // ABAP Cleaner rewrote, origami did not
    if by_origami || !by_cleaner {
        return UNEXPLAINED;
    }
    // condition 1
    if i.has(COLON) || i.has(COMMA) {
        return "chain";
    }
    // condition 2
    if v.starts_with('<') {
        return "field-symbol";
    }
    if v.contains(['-', '+']) {
        return "type-unknown";
    }
    // condition 3
    if inside_comment_or_pragma(i) {
        return "comment";
    }
    // condition 4
    let d = declared(f, f.k, v, 0);
    let typed = d
        .as_ref()
        .is_some_and(|d| matches!(d.ty, Ty::Str | Ty::C | Ty::Csequence));
    if !typed || f.ctx.procedure(f.stmts, f.k).is_none() {
        return "type-unknown";
    }
    // condition 5
    let procedure = f.ctx.procedure(f.stmts, f.k).expect("a procedure");
    let word = match (id, tx(i, 3)) {
        ("ABAP-FIX-040", _) => "CONDENSE",
        (_, "UPPER") => "TO_UPPER",
        (_, "LOWER") => "TO_LOWER",
        _ => "TRANSLATE",
    };
    if lead_is(&f.stmts[procedure], "METHOD") && !class_allows(f, procedure, word) {
        return "inheriting";
    }
    // condition 6 of ABAP-FIX-041
    if id == "ABAP-FIX-041" && tx(i, 2) == "USING" {
        let mask = tx(i, 3);
        let inner = &mask[1..mask.len().saturating_sub(1)];
        let delimiter = &mask[..1];
        let m: Vec<char> = inner
            .replace(&format!("{delimiter}{delimiter}"), delimiter)
            .chars()
            .collect();
        let pairs: Vec<char> = m.chunks(2).filter(|p| p.len() == 2).map(|p| p[0]).collect();
        let mut sorted = pairs.clone();
        sorted.sort_unstable();
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return "duplicate-from";
        }
        if pairs.contains(&' ') && d.is_some_and(|d| d.ty != Ty::Str) {
            return "blank-from";
        }
    }
    UNEXPLAINED
}

/// The `ME` `->` pairs of a statement, as the index of `ME`.
fn pairs(s: &Stmt) -> Vec<usize> {
    (0..s.n().saturating_sub(2))
        .filter(|&x| {
            s.t(x) == "ME"
                && s.kind(x) == WORD
                && s.t(x + 1) == "->"
                && s.kind(x + 1) == SELECTOR
                && s.glued(x + 1)
                && !(x > 0 && s.glued(x) && s.kind(x - 1) == SELECTOR)
        })
        .collect()
}

/// For each pair of `i`, whether `x` lacks it; `None` when `x` is not `i`
/// with some pairs removed.
fn removed(i: &Stmt, x: &Stmt, at: &[usize]) -> Option<Vec<bool>> {
    let mut out = Vec::new();
    let mut p = 0;
    let mut j = 0;
    while j < i.n() {
        if at.contains(&j) {
            let kept = x.tokens.get(p).is_some_and(|t| t.0 == "ME")
                && x.tokens.get(p + 1).is_some_and(|t| t.0 == "->");
            out.push(!kept);
            if kept {
                p += 2;
            }
            j += 2;
        } else {
            if x.tokens.get(p)?.0 != i.tokens[j].0 {
                return None;
            }
            p += 1;
            j += 1;
        }
    }
    (p == x.n()).then_some(out)
}

/// Whether procedure `p` is closed: no macro and no include in the file, no
/// test seam or enhancement in the procedure, a name `data` or `final`
/// nowhere in a declaration the tokens show.
fn not_closed(f: &File, p: usize) -> bool {
    let words = [
        "TEST-SEAM",
        "ENHANCEMENT-POINT",
        "ENHANCEMENT-SECTION",
        "ENHANCEMENT",
    ];
    let end = f.ctx.closer_of(p).unwrap_or(f.stmts.len() - 1);
    f.stmts.iter().any(|s| {
        lead_is(s, "DEFINE") || (lead_is(s, "INCLUDE") && !matches!(tx(s, 1), "TYPE" | "STRUCTURE"))
    }) || f.stmts[p..=end]
        .iter()
        .any(|s| words.iter().any(|w| lead_is(s, w)))
        || f.stmts.iter().any(|s| {
            lead(s).is_some_and(|(l, w)| {
                matches!(w, "DATA" | "CLASS-DATA" | "STATICS" | "CONSTANTS")
                    && elements(s, l)
                        .iter()
                        .any(|e| matches!(s.t(e.start), "DATA" | "FINAL"))
            })
        })
}

/// ABAP-FIX-042: the `me->` that ABAP Cleaner removes from the statement,
/// those origami removes, and those both remove; `None` when one output is
/// not the input with some of them removed.
pub(crate) fn me_units(i: &Stmt, o: &Stmt, c: &Stmt) -> Option<(usize, usize, usize)> {
    let at = pairs(i);
    let (by_origami, by_cleaner) = (removed(i, o, &at)?, removed(i, c, &at)?);
    let count = |f: &dyn Fn(usize) -> bool| (0..at.len()).filter(|&n| f(n)).count();
    Some((
        count(&|n| by_cleaner[n]),
        count(&|n| by_origami[n]),
        count(&|n| by_cleaner[n] && by_origami[n]),
    ))
}

/// ABAP-FIX-042: the key of one statement that differs.
pub(super) fn classify_042(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let at = pairs(i);
    let (Some(by_origami), Some(by_cleaner)) = (removed(i, o, &at), removed(i, c, &at)) else {
        return UNEXPLAINED;
    };
    let procedure = f.ctx.procedure(f.stmts, f.k);
    let mut key: Option<&'static str> = None;
    for (n, &x) in at.iter().enumerate() {
        let k = match (by_origami[n], by_cleaner[n]) {
            (true, true) | (false, false) => continue,
            (true, false) => {
                // origami removed it, ABAP Cleaner left it
                let load = procedure
                    .and_then(|p| f.ctx.parent_of(p))
                    .and_then(|class| {
                        let name = tx(&f.stmts[class], 1);
                        (0..f.stmts.len()).find(|&d| {
                            lead_is(&f.stmts[d], "CLASS")
                                && tx(&f.stmts[d], 1) == name
                                && f.ctx.closer_of(d).is_some()
                                && (d..=f.ctx.closer_of(d).unwrap_or(d)).any(|j| {
                                    let s = &f.stmts[j];
                                    lead_is(s, "CLASS")
                                        && s.tokens.iter().any(|t| t.0 == "LOAD")
                                        && s.tokens.iter().any(|t| t.0 == "DEFINITION")
                                })
                        })
                    })
                    .is_some();
                if load { "definition-load" } else { UNEXPLAINED }
            }
            (false, true) => {
                // ABAP Cleaner removed it, origami left it: the first
                // condition that fails
                let Some(p) = procedure else {
                    return UNEXPLAINED;
                };
                let call = i.kind(x + 3) == LPAREN && i.glued(x + 3);
                let name = variable_name(i.t(x + 2));
                if lead_is(&f.stmts[p], "METHOD") && not_closed(f, p) {
                    "not-closed"
                } else if lead_is(&f.stmts[p], "METHOD") && f.stmts[p].has(PRAGMA) {
                    // a pragma in the opener: the signature is not known
                    "opener-pragma"
                } else if lead_is(&f.stmts[p], "METHOD") && !signature_known(f, p) && call {
                    "signature"
                } else if i.tokens.iter().enumerate().any(|(y, t)| {
                    y + 1 < i.n()
                        && matches!(t.0.as_str(), "WHERE" | "ON" | "HAVING")
                        && i.kind(y) == WORD
                }) || lead(i).is_some_and(|(_, w)| {
                    matches!(
                        w,
                        "SELECT"
                            | "WITH"
                            | "OPEN"
                            | "FETCH"
                            | "UPDATE"
                            | "INSERT"
                            | "MODIFY"
                            | "DELETE"
                            | "LOOP"
                            | "READ"
                    )
                }) {
                    "where"
                } else if helper_name(f, p, name) {
                    "expression-name"
                } else {
                    UNEXPLAINED
                }
            }
        };
        if key.is_some_and(|key| key != k) || k == UNEXPLAINED {
            return UNEXPLAINED;
        }
        key = Some(k);
    }
    key.unwrap_or(UNEXPLAINED)
}

/// Whether procedure `p` has a helper field of `FOR` or `LET` with this name.
fn helper_name(f: &File, p: usize, name: &str) -> bool {
    let end = f.ctx.closer_of(p).unwrap_or(f.stmts.len() - 1);
    f.stmts[p..=end].iter().any(|s| {
        (0..s.n().saturating_sub(1)).any(|x| {
            s.kind(x + 1) == WORD
                && s.t(x + 1) == name
                && matches!(s.t(x), "FOR" | "GROUPS" | "LET" | "INIT")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_compare::statements;

    /// The key of the statement `from_end` statements from the end of `src`
    /// for a change that origami writes as `o` and ABAP Cleaner as `c`; the
    /// rest of the file is the same on both sides.
    fn key(id: &str, src: &str, from_end: usize, o: &str, c: &str) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        let at = stmts.len() - from_end;
        let ctx = Ctx::new(src, &stmts).expect("a structure");
        let one = |t: &str| Stmt::merge(&statements(t).expect("a statement"));
        let side = |t: &str| -> Vec<Stmt> {
            stmts
                .iter()
                .enumerate()
                .map(|(k, s)| if k == at { one(t) } else { s.clone() })
                .collect()
        };
        let (os, cs) = (side(o), side(c));
        let file = File {
            stmts: &stmts,
            k: at,
            ctx: &ctx,
            origami: &os,
            cleaner: &cs,
        };
        let (i, o, c) = (&stmts[at], &os[at], &cs[at]);
        match id {
            "ABAP-FIX-042" => classify_042(i, o, c, &file),
            _ => classify_text(id, i, o, c, &file),
        }
    }

    /// The statement in a form, then in a method of a class with `def`.
    fn in_form(body: &str) -> String {
        format!("FORM f.\n{body}ENDFORM.\n")
    }

    fn in_method(def: &str, body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    #[test]
    fn condense_keys() {
        let (s, done) = ("CONDENSE lv_t.", "lv_t = condense( lv_t ).");
        let k = |decl: &str, stmt: &str, o: &str, c: &str| {
            key(
                "ABAP-FIX-040",
                &in_form(&format!("  {decl}\n  {stmt}\n")),
                2,
                o,
                c,
            )
        };
        // origami leaves, ABAP Cleaner rewrites
        assert_eq!(k("DATA lv_t TYPE char10.", s, s, done), "type-unknown");
        assert_eq!(k("DATA lv_t TYPE n LENGTH 5.", s, s, done), "type-unknown");
        assert_eq!(k("DATA lv_t TYPE string.", s, s, done), UNEXPLAINED);
        assert_eq!(
            k(
                "FIELD-SYMBOLS <lv_t> TYPE string.",
                "CONDENSE <lv_t>.",
                "CONDENSE <lv_t>.",
                "<lv_t> = condense( <lv_t> )."
            ),
            "field-symbol"
        );
        assert_eq!(
            k(
                "DATA lv_t TYPE string.",
                "CONDENSE: lv_t.",
                "CONDENSE: lv_t.",
                done
            ),
            "chain"
        );
        assert_eq!(
            k(
                "DATA lv_t TYPE string.",
                "CONDENSE lv_t \" c\n    NO-GAPS.",
                "CONDENSE lv_t \" c\n    NO-GAPS.",
                "lv_t = condense( val = lv_t from = ` ` to = `` )."
            ),
            "comment"
        );
        // origami rewrites, ABAP Cleaner leaves
        assert_eq!(k("DATA(lv_t) = `a`.", s, done, s), "inline");
        assert_eq!(k("DATA lv_t TYPE string.", s, done, s), UNEXPLAINED);
        // the class of a method
        let m = |def: &str, o: &str, c: &str| {
            key(
                "ABAP-FIX-040",
                &in_method(def, &format!("    DATA lv_t TYPE string.\n    {s}\n")),
                3,
                o,
                c,
            )
        };
        assert_eq!(
            m("METHODS m.\n    METHODS condense.", s, done),
            "inheriting"
        );
        assert_eq!(m("METHODS m.", s, done), UNEXPLAINED);
    }

    #[test]
    fn translate_keys() {
        let k = |decl: &str, stmt: &str, c: &str| {
            key(
                "ABAP-FIX-041",
                &in_form(&format!("  {decl}\n  {stmt}\n")),
                2,
                stmt,
                c,
            )
        };
        let abac = "lv_t = translate( val = lv_t from = `aa` to = `bc` ).";
        assert_eq!(
            k(
                "DATA lv_t TYPE string.",
                "TRANSLATE lv_t USING 'abac'.",
                abac
            ),
            "duplicate-from"
        );
        let blank = "lv_t = translate( val = lv_t from = ` ` to = `X` ).";
        assert_eq!(
            k(
                "DATA lv_t TYPE c LENGTH 5.",
                "TRANSLATE lv_t USING ' X'.",
                blank
            ),
            "blank-from"
        );
        assert_eq!(
            k(
                "DATA lv_t TYPE string.",
                "TRANSLATE lv_t USING ' X'.",
                blank
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k(
                "DATA lv_t TYPE i.",
                "TRANSLATE lv_t TO UPPER CASE.",
                "lv_t = to_upper( lv_t )."
            ),
            "type-unknown"
        );
    }

    #[test]
    fn me_keys() {
        let (s, done) = ("me->log( ).", "log( ).");
        let k = |def: &str, extra: &str, stmt: &str, o: &str, c: &str| {
            key(
                "ABAP-FIX-042",
                &in_method(def, &format!("{extra}    {stmt}\n")),
                3,
                o,
                c,
            )
        };
        let def = "METHODS m IMPORTING iv TYPE string.";
        assert_eq!(k("METHODS m REDEFINITION.", "", s, s, done), "signature");
        assert_eq!(k(def, "", s, s, done), UNEXPLAINED);
        assert_eq!(
            k(
                def,
                "",
                "x = me->b WHERE y = 1.",
                "x = me->b WHERE y = 1.",
                "x = b WHERE y = 1."
            ),
            "where"
        );
        let define = "    DEFINE d.\n    END-OF-DEFINITION.\n";
        assert_eq!(
            k(def, define, "me->a = 1.", "me->a = 1.", "a = 1."),
            "not-closed"
        );
        // origami only, in a class whose definition holds a DEFINITION LOAD
        let src = in_method(def, "    me->a = 1.\n").replace(
            "ENDCLASS.\nCLASS lcl IMPLEMENTATION.",
            "CLASS lcl DEFINITION LOAD.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.",
        );
        assert_eq!(
            key("ABAP-FIX-042", &src, 3, "a = 1.", "me->a = 1."),
            "definition-load"
        );
        assert_eq!(
            k(def, "", "me->a = 1.", "a = 1.", "me->a = 1."),
            UNEXPLAINED
        );
        // both remove it
        assert_eq!(k(def, "", s, done, done), UNEXPLAINED);
        // a pragma in the opener of the method
        let src = in_method(def, "    me->a = 1.\n")
            .replace("METHOD m.", "METHOD m ##ADT_SUPPRESS_GENERATION.");
        assert_eq!(
            key("ABAP-FIX-042", &src, 3, "me->a = 1.", "a = 1."),
            "opener-pragma"
        );
    }
}
