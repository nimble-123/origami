//! CDS-FIX-001: structured annotations from the third level on
//! (docs/REWRITES.md, "CDS-FIX-001" and "CDS sources (E4)").
//!
//! The check reads the annotations of the input with its own reader, apart
//! from the rule's and the generic checker's, finds the scope and the run of
//! the edit, and accepts the edit only when the scope is taken (the Pattern),
//! the range is exactly the maximal run, the run is not yet written
//! canonically, and the output is exactly the canonical writing W(R).
//!
//! As the specification states: an unreadable annotation reaches over its
//! name, one value and the glued tokens behind it, and keeps the annotation
//! directly behind it in its scope; the exponent of a number is exactly a
//! glued `E`, `-` and `NUMBER`; the paths of condition 2 are compared
//! across `@` and `@<`; condition 3 compares kind and text only; the anchor
//! is the run's first token; and every `glued` flag of the output is the
//! one "After" states.

use crate::cds::{CdsStep, CdsTransition};
use crate::{Edit, Violation};
use origami_cds::kinds::*;
use origami_syntax::{Language, TokenIndex, TriviaPosition};
use std::ops::Range;

pub fn check(t: &CdsTransition, edit: &Edit) -> Result<(), Violation> {
    let w = writing(t.before, edit)?;
    // After: the output is exactly W(R).
    let out = t
        .output(edit)
        .ok_or_else(|| violation("After: the output of the edit is not found"))?;
    let after = t.after;
    let exact = out.len() == w.len()
        && w.iter().zip(out).all(|(x, o)| {
            let b = &after.tokens()[o];
            b.kind == x.kind
                && after.token_text(TokenIndex(o as u32)) == x.text
                && x.glued == b.glued
        });
    if !exact {
        return fail("After: the output is not the canonical writing of the run");
    }
    Ok(())
}

/// The Pattern, the range and the anchor of `edit` in `step`, and, when
/// they hold, W(R) for its run.
fn writing(step: &CdsStep, edit: &Edit) -> Result<Vec<Tok>, Violation> {
    let fail = |m: &str| Err(violation(m));
    if !matches!(step.lang, Language::Ddls | Language::Ddlx) {
        return fail("File kinds: the rule takes DDLS and DDLX files only");
    }
    let annotations = read(step);
    let k = annotations
        .iter()
        .position(|a| a.range.start == edit.range.start)
        .ok_or_else(|| violation("the range does not start at an annotation"))?;
    let scope = scope_of(&annotations, k);
    let s = &annotations[scope.clone()];
    // Condition 1: every annotation of the scope is readable, without a
    // comment inside it.
    if s.iter().any(|a| a.leaves.is_none()) {
        return fail("Pattern 1: the scope holds an annotation that is not readable");
    }
    if s.iter().any(|a| comment_inside(step, &a.range)) {
        return fail("Pattern 1: a comment stands inside an annotation of the scope");
    }
    // Condition 2: the paths, without regard to letter case, all different
    // and none the beginning of another.
    let paths: Vec<Vec<String>> = s
        .iter()
        .flat_map(|a| a.leaves.iter().flatten())
        .map(|l| {
            l.path
                .iter()
                .map(|&i| text(step, i).to_lowercase())
                .collect()
        })
        .collect();
    for (m, p) in paths.iter().enumerate() {
        for (n, q) in paths.iter().enumerate() {
            if m != n && p.len() <= q.len() && q[..p.len()] == p[..] {
                return fail(
                    "Pattern 2: a path of the scope repeats or begins another (letter case aside)",
                );
            }
        }
    }
    // The run: maximal, one introducer, no comment between its annotations.
    let run = run_of(step, &annotations, scope, k);
    if run.start != k {
        return fail("After: the range does not start at the first annotation of its run");
    }
    let r = &annotations[run.clone()];
    let tokens = r[0].range.start..r[r.len() - 1].range.end;
    if edit.range != tokens {
        return fail("After: the range is not the whole run");
    }
    if edit.anchor != TokenIndex(tokens.start as u32) {
        return fail("After: the anchor is not the first token of the run");
    }
    // Condition 3: the canonical writing differs from the run.
    let leaves: Vec<&Leaf> = r.iter().flat_map(|a| a.leaves.iter().flatten()).collect();
    let first = step.tokens()[tokens.start].glued;
    let w = canonical(step, r[0].introducer, first, &leaves);
    // Kind and text only: a run that differs from W(R) in glue alone is
    // left as written.
    let same = w.len() == tokens.len()
        && w.iter()
            .zip(tokens.clone())
            .all(|(x, i)| x.kind == step.tokens()[i].kind && x.text == text(step, i));
    if same {
        return fail("Pattern 3: the run is written canonically already");
    }
    Ok(w)
}

fn violation(message: &str) -> Violation {
    Violation::new("F.3", message)
}

fn fail(message: &str) -> Result<(), Violation> {
    Err(violation(message))
}

fn text(step: &CdsStep, i: usize) -> &str {
    step.token_text(TokenIndex(i as u32))
}

fn commented(step: &CdsStep, i: usize, side: TriviaPosition) -> bool {
    step.comments(TokenIndex(i as u32), side).next().is_some()
}

/// Whether a comment stands inside the tokens `r`: one leading a token
/// after the first, or trailing a token before the last.
fn comment_inside(step: &CdsStep, r: &Range<usize>) -> bool {
    r.clone().any(|i| {
        (i > r.start && commented(step, i, TriviaPosition::Leading))
            || (i + 1 < r.end && commented(step, i, TriviaPosition::Trailing))
    })
}

// ---- the reader ---------------------------------------------------------------------

/// One leaf: the tokens of its path's identifiers and of its value.
struct Leaf {
    path: Vec<usize>,
    value: Option<Range<usize>>,
}

/// One annotation: its tokens (for an unreadable one, as far as its
/// brackets reach), its introducer and, when readable, its leaves.
struct Annotation {
    range: Range<usize>,
    introducer: u16,
    leaves: Option<Vec<Leaf>>,
}

/// The annotations of `step`, in order.
fn read(step: &CdsStep) -> Vec<Annotation> {
    let n = step.tokens().len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let introducer = step.tokens()[i].kind;
        if introducer != AT && introducer != AT_LT {
            i += 1;
            continue;
        }
        let mut r = Reader {
            step,
            at: i + 1,
            leaves: Vec::new(),
        };
        let ok = r.annotation() && r.ends();
        let end = if ok { r.at } else { skip(step, i) };
        out.push(Annotation {
            range: i..end,
            introducer,
            leaves: ok.then_some(r.leaves),
        });
        i = end;
    }
    out
}

/// The indices of the annotations of `k`'s scope: neighbours with no token
/// between them.
fn scope_of(a: &[Annotation], k: usize) -> Range<usize> {
    let mut from = k;
    while from > 0 && a[from - 1].range.end == a[from].range.start {
        from -= 1;
    }
    let mut to = k + 1;
    while to < a.len() && a[to - 1].range.end == a[to].range.start {
        to += 1;
    }
    from..to
}

/// The indices of the annotations of `k`'s run within `scope`: neighbours
/// of the same introducer with no comment between them.
fn run_of(step: &CdsStep, a: &[Annotation], scope: Range<usize>, k: usize) -> Range<usize> {
    let joined = |m: usize| {
        a[m - 1].introducer == a[m].introducer
            && !commented(step, a[m - 1].range.end - 1, TriviaPosition::Trailing)
            && !commented(step, a[m].range.start, TriviaPosition::Leading)
    };
    let mut from = k;
    while from > scope.start && joined(from) {
        from -= 1;
    }
    let mut to = k + 1;
    while to < scope.end && joined(to) {
        to += 1;
    }
    from..to
}

/// The end of an unreadable annotation at `i` ("CDS sources (E4)"): its
/// introducer, its name, a `:` and one value if a `:` follows (a bracket up
/// to the one that closes it), then each glued token other than `,`, `;`,
/// `}`, `]`, `)`, `@` and `@<`, brackets again matched.
fn skip(step: &CdsStep, i: usize) -> usize {
    let tokens = step.tokens();
    let kind = |j: usize| tokens.get(j).map(|t| t.kind);
    let glued = |j: usize| tokens.get(j).is_some_and(|t| t.glued);
    let delimiter = |j: usize| {
        matches!(
            kind(j),
            Some(AT | AT_LT | COMMA | SEMICOLON | RBRACE | RBRACKET | RPAREN)
        )
    };
    let mut j = i + 1;
    if kind(j) == Some(IDENT) {
        j += 1;
        while kind(j) == Some(DOT) && glued(j) && kind(j + 1) == Some(IDENT) && glued(j + 1) {
            j += 2;
        }
    }
    // The value after a `:`, then each glued token, one by one.
    let mut take = kind(j) == Some(COLON);
    j += usize::from(take);
    loop {
        if !take && !(glued(j) && !delimiter(j)) {
            return j;
        }
        take = false;
        match kind(j) {
            None => return j,
            Some(_) if delimiter(j) => return j,
            Some(LBRACE | LBRACKET | LPAREN) => {
                let mut depth = 0usize;
                while let Some(k) = kind(j) {
                    j += 1;
                    match k {
                        LBRACE | LBRACKET | LPAREN => depth += 1,
                        RBRACE | RBRACKET | RPAREN => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            Some(_) => j += 1,
        }
    }
}

struct Reader<'a> {
    step: &'a CdsStep,
    at: usize,
    leaves: Vec<Leaf>,
}

impl Reader<'_> {
    fn kind(&self, i: usize) -> Option<u16> {
        self.step.tokens().get(i).map(|t| t.kind)
    }

    fn glued(&self, i: usize) -> bool {
        self.step.tokens().get(i).is_some_and(|t| t.glued)
    }

    fn eat(&mut self, kind: u16) -> bool {
        let ok = self.kind(self.at) == Some(kind);
        self.at += usize::from(ok);
        ok
    }

    /// The annotation after its introducer: a name, optionally `:` and a
    /// value.
    fn annotation(&mut self) -> bool {
        match self.name() {
            Some(path) => self.item(path),
            None => false,
        }
    }

    /// Nothing glued follows the annotation but a delimiter: a glued token
    /// would continue its last value or name.
    fn ends(&self) -> bool {
        !self.glued(self.at)
            || matches!(
                self.kind(self.at),
                Some(AT | AT_LT | COMMA | SEMICOLON | RBRACE | RBRACKET | RPAREN)
            )
    }

    /// An `IDENT`, then pairs of a glued `DOT` and a glued `IDENT`.
    fn name(&mut self) -> Option<Vec<usize>> {
        if self.kind(self.at) != Some(IDENT) {
            return None;
        }
        let mut path = vec![self.at];
        self.at += 1;
        while self.kind(self.at) == Some(DOT)
            && self.glued(self.at)
            && self.kind(self.at + 1) == Some(IDENT)
            && self.glued(self.at + 1)
        {
            path.push(self.at + 1);
            self.at += 2;
        }
        Some(path)
    }

    /// The rest of an item named `path`: nothing, or `:` and a value; an
    /// object adds its items' names to the path.
    fn item(&mut self, path: Vec<usize>) -> bool {
        if !self.eat(COLON) {
            self.leaves.push(Leaf { path, value: None });
            return true;
        }
        if self.eat(LBRACE) {
            loop {
                let Some(name) = self.name() else {
                    return false; // an empty object among others
                };
                let mut sub = path.clone();
                sub.extend(name);
                if !self.item(sub) {
                    return false;
                }
                if self.eat(RBRACE) {
                    return true;
                }
                if !self.eat(COMMA) {
                    return false;
                }
            }
        }
        let start = self.at;
        if !self.value() {
            return false;
        }
        self.leaves.push(Leaf {
            path,
            value: Some(start..self.at),
        });
        true
    }

    /// A value read for its extent only: an object, an array or a scalar.
    fn value(&mut self) -> bool {
        if self.eat(LBRACE) {
            loop {
                if self.name().is_none() {
                    return false;
                }
                if self.eat(COLON) && !self.value() {
                    return false;
                }
                if self.eat(RBRACE) {
                    return true;
                }
                if !self.eat(COMMA) {
                    return false;
                }
            }
        }
        if self.eat(LBRACKET) {
            loop {
                if !self.value() {
                    return false; // an empty array among others
                }
                if self.eat(RBRACKET) {
                    return true;
                }
                if !self.eat(COMMA) {
                    return false;
                }
            }
        }
        self.scalar()
    }

    /// A `STRING`, an `ENUM_VALUE`, `true`, `false` or `null`, a number,
    /// or `#` with a glued `(` up to the `)` that closes it.
    fn scalar(&mut self) -> bool {
        let i = self.at;
        let step = self.step;
        let text = |j: usize| text(step, j);
        match self.kind(i) {
            Some(STRING | ENUM_VALUE) => {}
            Some(IDENT)
                if matches!(
                    text(i).to_ascii_lowercase().as_str(),
                    "true" | "false" | "null"
                ) => {}
            Some(NUMBER) => return self.number(),
            Some(PUNCT) if text(i) == "-" => {
                if self.kind(i + 1) != Some(NUMBER) || !self.glued(i + 1) {
                    return false;
                }
                self.at += 1;
                return self.number();
            }
            Some(PUNCT) if text(i) == "#" => {
                if self.kind(i + 1) != Some(LPAREN) || !self.glued(i + 1) {
                    return false;
                }
                let mut depth = 0usize;
                let mut j = i + 1;
                while let Some(k) = self.kind(j) {
                    j += 1;
                    match k {
                        LPAREN => depth += 1,
                        RPAREN => {
                            depth -= 1;
                            if depth == 0 {
                                self.at = j;
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
                return false;
            }
            _ => return false,
        }
        self.at += 1;
        true
    }

    /// A `NUMBER`, then optionally the glued `E`, `-` and `NUMBER` of an
    /// exponent.
    fn number(&mut self) -> bool {
        let n = self.at;
        self.at += 1;
        let exponent = self.kind(n + 1) == Some(IDENT)
            && self.glued(n + 1)
            && text(self.step, n + 1) == "E"
            && self.kind(n + 2) == Some(PUNCT)
            && self.glued(n + 2)
            && text(self.step, n + 2) == "-"
            && self.kind(n + 3) == Some(NUMBER)
            && self.glued(n + 3);
        if exponent {
            self.at += 3;
        }
        true
    }
}

// ---- the canonical writing ----------------------------------------------------------

/// One token of W(R): kind, text, and the `glued` flag "After" states.
struct Tok {
    kind: u16,
    text: String,
    glued: bool,
}

fn tok(kind: u16, text: &str, glued: bool) -> Tok {
    Tok {
        kind,
        text: text.to_string(),
        glued,
    }
}

/// W(R) for the leaves of a run with this introducer whose first token has
/// the flag `first`.
fn canonical(step: &CdsStep, introducer: u16, first: bool, leaves: &[&Leaf]) -> Vec<Tok> {
    let id = |l: &Leaf, d: usize| text(step, l.path[d]);
    let at = if introducer == AT { "@" } else { "@<" };
    let mut out = Vec::new();
    let mut i = 0;
    while i < leaves.len() {
        let deep = |l: &Leaf| l.path.len() > 2;
        let mut j = i + 1;
        if deep(leaves[i]) {
            while j < leaves.len()
                && deep(leaves[j])
                && (0..2).all(|d| id(leaves[j], d) == id(leaves[i], d))
            {
                j += 1;
            }
        }
        // The first introducer has the run's flag, every later one none.
        out.push(tok(introducer, at, i == 0 && first));
        let group = &leaves[i..j];
        if group.len() == 1 {
            leaf(step, group[0], 0, true, &mut out);
        } else {
            let p = common(step, group, 0);
            path(step, &group[0].path[..p], true, &mut out);
            out.push(tok(COLON, ":", true));
            out.push(tok(LBRACE, "{", false));
            items(step, group, p, &mut out);
            out.push(tok(RBRACE, "}", false));
        }
        i = j;
    }
    out
}

/// The items of `leaves` relative to their first `depth` identifiers.
fn items(step: &CdsStep, leaves: &[&Leaf], depth: usize, out: &mut Vec<Tok>) {
    let id = |l: &Leaf| text(step, l.path[depth]);
    let mut i = 0;
    while i < leaves.len() {
        let mut j = i + 1;
        while j < leaves.len() && id(leaves[j]) == id(leaves[i]) {
            j += 1;
        }
        if i > 0 {
            out.push(tok(COMMA, ",", true));
        }
        // The first identifier of an item is not glued.
        let seq = &leaves[i..j];
        if seq.len() == 1 {
            leaf(step, seq[0], depth, false, out);
        } else {
            let q = common(step, seq, depth);
            path(step, &seq[0].path[depth..q], false, out);
            out.push(tok(COLON, ":", true));
            out.push(tok(LBRACE, "{", false));
            items(step, seq, q, out);
            out.push(tok(RBRACE, "}", false));
        }
        i = j;
    }
}

/// The length of the longest common beginning of the paths of `leaves`
/// (byte for byte), from `depth` on, shorter than every path.
fn common(step: &CdsStep, leaves: &[&Leaf], depth: usize) -> usize {
    let first = &leaves[0].path;
    let mut n = depth;
    while leaves
        .iter()
        .all(|l| n + 1 < l.path.len() && text(step, l.path[n]) == text(step, first[n]))
    {
        n += 1;
    }
    n
}

/// A leaf written from identifier `depth` on: its path joined by `.` and,
/// if it has a value, a glued `:` and the value, whose first token is not
/// glued and whose other tokens keep their flags.
fn leaf(step: &CdsStep, l: &Leaf, depth: usize, glued: bool, out: &mut Vec<Tok>) {
    path(step, &l.path[depth..], glued, out);
    if let Some(v) = &l.value {
        out.push(tok(COLON, ":", true));
        for i in v.clone() {
            let glued = i > v.start && step.tokens()[i].glued;
            out.push(tok(step.tokens()[i].kind, text(step, i), glued));
        }
    }
}

/// Identifiers joined by `.`s, the first with the flag `glued` (glued to
/// an introducer, not glued in an item), each `.` and the identifier
/// behind it glued.
fn path(step: &CdsStep, ids: &[usize], glued: bool, out: &mut Vec<Tok>) {
    for (k, &i) in ids.iter().enumerate() {
        if k > 0 {
            out.push(tok(DOT, ".", true));
        }
        out.push(tok(IDENT, text(step, i), k > 0 || glued));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: &str = "define view entity Z as select from t { key k }\n";

    /// The check alone on an edit of the tokens of `part` in `src` (DDLS),
    /// anchored at its first token, before any output: the generic checker
    /// refuses these scopes first, so the pipeline never asks the check.
    fn alone(src: &str, part: &str) -> String {
        let step = CdsStep::new(src.to_string(), Language::Ddls).expect("a valid source");
        let from = step.text.find(part).expect("the part") as u32;
        let to = from + part.len() as u32;
        let inside: Vec<usize> = (0..step.tokens().len())
            .filter(|&i| step.tokens()[i].start >= from && step.tokens()[i].end <= to)
            .collect();
        let range = inside[0]..inside[inside.len() - 1] + 1;
        let edit = Edit {
            rule: "CDS-FIX-001",
            anchor: TokenIndex(range.start as u32),
            range,
            with: Vec::new(),
        };
        match writing(&step, &edit) {
            Ok(_) => panic!("accepted: {src:?}"),
            Err(v) => v.message,
        }
    }

    #[test]
    fn the_check_alone_leaves_scopes_the_generic_checker_cannot_read() {
        let two = "@A.b.c: 1\n@A.b.d: 2";
        let mut cases: Vec<(String, &str)> = Vec::new();
        for rest in [
            "@X: { }",
            "@X.y: [ ]",
            "@X: foo",
            "@X: { y: }",
            "@X: [ 1, ]",
        ] {
            cases.push((format!("{two}\n{rest}\n{VIEW}"), two));
            cases.push((format!("{rest}\n{two}\n{VIEW}"), two));
        }
        for v in ["1E5", "#X.Y", "1E+5", "1e-5"] {
            cases.push((format!("@A.b.c: 2\n@A.b.d: {v}\n{VIEW}"), "@A.b.c: 2"));
        }
        cases.extend([
            (
                format!("{two}\n// split\n@X: {{ y: 1, // inside\n z: 2 }}\n{VIEW}"),
                two,
            ),
            (
                format!("{two}\n// split\n@X: {{ y: 1, /* inside */ z: 2 }}\n{VIEW}"),
                two,
            ),
            (format!("@X: [ ] {two}\n{VIEW}"), two),
            (
                format!("@A.b.c: 1E5 @A.b.d: 2 @A.b.e: 3\n{VIEW}"),
                "@A.b.d: 2 @A.b.e: 3",
            ),
            (
                format!(
                    "{two}\n// a comment between the runs\n\
                     @E.f.g: 'x' @E.f.h: /* inside */ 'y'\n{VIEW}"
                ),
                two,
            ),
            (format!("@X-y {two}\n{VIEW}"), two),
            (format!("@X: foo {two}\n{VIEW}"), two),
        ]);
        for (src, part) in &cases {
            let m = alone(src, part);
            assert!(m.starts_with("Pattern 1"), "{src:?}: {m}");
        }
    }
}
