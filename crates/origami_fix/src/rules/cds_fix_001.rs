//! CDS-FIX-001: structured annotations from the third level on
//! (docs/REWRITES.md). The reader of annotations is this rule's own, written
//! from the specification ("CDS sources (E4)"); it is not the checker's.

use crate::cds::CdsStep;
use crate::{Edit, Item};
use origami_cds::kinds::*;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::ops::Range;

const ID: &str = "CDS-FIX-001";

/// One leaf: the tokens of its path (identifiers) and its value tokens.
#[derive(Debug, Clone)]
struct Leaf {
    path: Vec<usize>,
    value: Option<Range<usize>>,
}

/// One annotation: its tokens, whether the rules can read it, its leaves.
#[derive(Debug, Clone)]
struct Annotation {
    tokens: Range<usize>,
    readable: bool,
    leaves: Vec<Leaf>,
}

struct Reader<'a> {
    step: &'a CdsStep,
}

impl Reader<'_> {
    fn n(&self) -> usize {
        self.step.tokens().len()
    }

    fn kind(&self, i: usize) -> Option<u16> {
        self.step.tokens().get(i).map(|t| t.kind)
    }

    fn glued(&self, i: usize) -> bool {
        self.step.tokens().get(i).is_some_and(|t| t.glued)
    }

    fn text(&self, i: usize) -> &str {
        self.step.token_text(TokenIndex(i as u32))
    }

    /// The index after the bracket that opens at `open`, matched over
    /// brackets of every kind; the end of the file when none closes it.
    fn skip_bracket(&self, open: usize) -> usize {
        let mut depth = 0i32;
        for j in open..self.n() {
            match self.kind(j) {
                Some(LBRACE | LBRACKET | LPAREN) => depth += 1,
                Some(RBRACE | RBRACKET | RPAREN) => {
                    depth -= 1;
                    if depth == 0 {
                        return j + 1;
                    }
                }
                _ => {}
            }
        }
        self.n()
    }

    fn opens(&self, i: usize) -> bool {
        matches!(self.kind(i), Some(LBRACE | LBRACKET | LPAREN))
    }

    /// The end of the annotation that starts at `i`: over its name, the
    /// colon and one value, and on over each glued token that follows other
    /// than `,`, `;`, `}`, `]`, `)`, `@` and `@<`.
    fn reach(&self, i: usize) -> usize {
        let mut j = i + 1;
        if self.kind(j) == Some(IDENT) {
            j += 1;
            while self.kind(j) == Some(DOT)
                && self.glued(j)
                && self.kind(j + 1) == Some(IDENT)
                && self.glued(j + 1)
            {
                j += 2;
            }
        }
        if self.kind(j) == Some(COLON) {
            j += 1;
            if j < self.n() {
                j = if self.opens(j) {
                    self.skip_bracket(j)
                } else {
                    j + 1
                };
            }
        }
        while j < self.n()
            && self.glued(j)
            && !matches!(
                self.kind(j),
                Some(COMMA | SEMICOLON | RBRACE | RBRACKET | RPAREN | AT | AT_LT)
            )
        {
            j = if self.opens(j) {
                self.skip_bracket(j)
            } else {
                j + 1
            };
        }
        j
    }

    /// A name at `j`: an identifier and pairs of a glued `.` and a glued
    /// identifier. The identifiers and the index behind them.
    fn name(&self, j: usize) -> Option<(Vec<usize>, usize)> {
        if self.kind(j) != Some(IDENT) {
            return None;
        }
        let mut path = vec![j];
        let mut k = j + 1;
        while self.kind(k) == Some(DOT)
            && self.glued(k)
            && self.kind(k + 1) == Some(IDENT)
            && self.glued(k + 1)
        {
            path.push(k + 1);
            k += 2;
        }
        Some((path, k))
    }

    /// A value at `j`, read for the leaves of `prefix`: the index behind it.
    fn value(&self, j: usize, prefix: &[usize], leaves: &mut Vec<Leaf>) -> Option<usize> {
        match self.kind(j)? {
            LBRACE => {
                let mut k = j + 1;
                loop {
                    let (path, after) = self.name(k)?;
                    let full: Vec<usize> = prefix.iter().chain(&path).copied().collect();
                    if self.kind(after) == Some(COLON) {
                        k = self.value(after + 1, &full, leaves)?;
                    } else {
                        leaves.push(Leaf {
                            path: full,
                            value: None,
                        });
                        k = after;
                    }
                    match self.kind(k)? {
                        COMMA => k += 1,
                        RBRACE => return Some(k + 1),
                        _ => return None,
                    }
                }
            }
            LBRACKET => {
                let mut k = j + 1;
                let mut ignored = Vec::new();
                loop {
                    k = self.value(k, &[], &mut ignored)?;
                    match self.kind(k)? {
                        COMMA => k += 1,
                        RBRACKET => {
                            leaves.push(Leaf {
                                path: prefix.to_vec(),
                                value: Some(j..k + 1),
                            });
                            return Some(k + 1);
                        }
                        _ => return None,
                    }
                }
            }
            _ => {
                let end = self.scalar(j)?;
                leaves.push(Leaf {
                    path: prefix.to_vec(),
                    value: Some(j..end),
                });
                Some(end)
            }
        }
    }

    /// A scalar at `j`: the index behind it.
    fn scalar(&self, j: usize) -> Option<usize> {
        match self.kind(j)? {
            STRING | ENUM_VALUE => Some(j + 1),
            IDENT => ["true", "false", "null"]
                .iter()
                .any(|w| self.text(j).eq_ignore_ascii_case(w))
                .then_some(j + 1),
            PUNCT if self.text(j) == "-" => {
                (self.kind(j + 1) == Some(NUMBER) && self.glued(j + 1)).then(|| self.number(j + 1))
            }
            NUMBER => Some(self.number(j)),
            PUNCT if self.text(j) == "#" => (self.kind(j + 1) == Some(LPAREN) && self.glued(j + 1))
                .then(|| self.skip_bracket(j + 1)),
            _ => None,
        }
    }

    /// The end of a number at `j` with its exponent: a glued `E`, a glued `-`
    /// and a glued number.
    fn number(&self, j: usize) -> usize {
        let exponent = self.kind(j + 1) == Some(IDENT)
            && self.glued(j + 1)
            && self.text(j + 1) == "E"
            && self.kind(j + 2) == Some(PUNCT)
            && self.glued(j + 2)
            && self.text(j + 2) == "-"
            && self.kind(j + 3) == Some(NUMBER)
            && self.glued(j + 3);
        if exponent { j + 4 } else { j + 1 }
    }

    /// The annotation that starts at `i`.
    fn annotation(&self, i: usize) -> Annotation {
        let end = self.reach(i);
        let mut leaves = Vec::new();
        let parsed = (|| {
            let (path, mut k) = self.name(i + 1)?;
            if !self.glued(i + 1) {
                return None;
            }
            if self.kind(k) == Some(COLON) {
                k = self.value(k + 1, &path, &mut leaves)?;
            } else {
                leaves.push(Leaf { path, value: None });
            }
            Some(k)
        })();
        Annotation {
            tokens: i..end,
            readable: parsed == Some(end),
            leaves: if parsed == Some(end) {
                leaves
            } else {
                Vec::new()
            },
        }
    }

    /// The scopes of the file: maximal sequences of annotations with no token
    /// between them.
    fn scopes(&self) -> Vec<Vec<Annotation>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.n() {
            if !matches!(self.kind(i), Some(AT | AT_LT)) {
                i += 1;
                continue;
            }
            let mut scope = Vec::new();
            while matches!(self.kind(i), Some(AT | AT_LT)) {
                let a = self.annotation(i);
                i = a.tokens.end.max(i + 1);
                scope.push(a);
            }
            out.push(scope);
        }
        out
    }

    fn comment(&self, i: usize, side: TriviaPosition) -> bool {
        self.step
            .comments(TokenIndex(i as u32), side)
            .next()
            .is_some()
    }

    /// Whether a comment lies between the first and the last token of the
    /// annotation.
    fn commented_inside(&self, a: &Annotation) -> bool {
        a.tokens.clone().any(|t| {
            (t > a.tokens.start && self.comment(t, TriviaPosition::Leading))
                || (t + 1 < a.tokens.end && self.comment(t, TriviaPosition::Trailing))
        })
    }
}

/// The path of a leaf in Unicode lower case.
fn lowered(r: &Reader, leaf: &Leaf) -> Vec<String> {
    leaf.path
        .iter()
        .map(|&t| r.text(t).to_lowercase())
        .collect()
}

/// The canonical writing of the leaves of a run (W(R)), as items.
struct Writer<'a> {
    r: &'a Reader<'a>,
    out: Vec<Item>,
    ok: bool,
}

impl Writer<'_> {
    fn new_token(&mut self, text: &str, glued: bool) {
        self.out.push(Item::New {
            text: text.to_string(),
            glued,
        });
    }

    /// The tokens of a value: the first not glued, the others as in the input.
    fn value(&mut self, v: &Range<usize>) {
        for t in v.clone() {
            let glued = t != v.start && self.r.glued(t);
            self.out.push(Item::Kept {
                token: TokenIndex(t as u32),
                glued,
            });
        }
    }

    /// The identifiers of `path` joined by `.`; the first has `first_glued`.
    fn path(&mut self, path: &[usize], first_glued: bool) {
        for (k, &t) in path.iter().enumerate() {
            if k > 0 {
                self.new_token(".", true);
            }
            let text = self.r.text(t).to_string();
            self.new_token(&text, k > 0 || first_glued);
        }
    }

    /// The items of the leaves `m`, their paths relative: `(path, value)`.
    fn items(&mut self, m: &[(&[usize], Option<&Range<usize>>)]) {
        let mut at = 0;
        let mut first = true;
        while at < m.len() {
            let head = self.r.text(m[at].0[0]).to_string();
            let mut end = at + 1;
            while end < m.len() && self.r.text(m[end].0[0]) == head {
                end += 1;
            }
            let seq = &m[at..end];
            at = end;
            if !first {
                self.new_token(",", true);
            }
            first = false;
            if seq.len() == 1 {
                self.path(seq[0].0, false);
                if let Some(v) = seq[0].1 {
                    self.new_token(":", true);
                    self.value(v);
                }
                continue;
            }
            let q = common(self.r, seq.iter().map(|(p, _)| *p));
            if seq.iter().any(|(p, _)| p.len() <= q) {
                self.ok = false;
                return;
            }
            self.path(&seq[0].0[..q], false);
            self.new_token(":", true);
            self.new_token("{", false);
            let rest: Vec<(&[usize], Option<&Range<usize>>)> =
                seq.iter().map(|(p, v)| (&p[q..], *v)).collect();
            self.items(&rest);
            self.new_token("}", false);
        }
    }
}

/// The number of identifiers all the paths begin with, byte for byte.
fn common<'a>(r: &Reader, paths: impl Iterator<Item = &'a [usize]>) -> usize {
    let paths: Vec<&[usize]> = paths.collect();
    let mut q = 0;
    'outer: loop {
        let Some(first) = paths[0].get(q) else { break };
        for p in &paths[1..] {
            match p.get(q) {
                Some(t) if r.text(*t) == r.text(*first) => {}
                _ => break 'outer,
            }
        }
        q += 1;
    }
    q
}

/// W(R): the items that replace the run whose leaves are `leaves`, its
/// introducer the token `introducer`, its first token glued as `first_glued`.
fn canonical(
    r: &Reader,
    introducer: usize,
    first_glued: bool,
    leaves: &[Leaf],
) -> Option<Vec<Item>> {
    let mut w = Writer {
        r,
        out: Vec::new(),
        ok: true,
    };
    let intro = r.text(introducer).to_string();
    let mut at = 0;
    let mut first = true;
    while at < leaves.len() {
        let l = &leaves[at];
        let mut end = at + 1;
        if l.path.len() > 2 {
            while end < leaves.len()
                && leaves[end].path.len() > 2
                && r.text(leaves[end].path[0]) == r.text(l.path[0])
                && r.text(leaves[end].path[1]) == r.text(l.path[1])
            {
                end += 1;
            }
        }
        let group = &leaves[at..end];
        at = end;
        w.new_token(&intro, first && first_glued);
        first = false;
        if group.len() == 1 {
            w.path(&group[0].path, true);
            if let Some(v) = &group[0].value {
                w.new_token(":", true);
                w.value(v);
            }
            continue;
        }
        let p = common(r, group.iter().map(|l| l.path.as_slice()));
        if p < 2 || group.iter().any(|l| l.path.len() <= p) {
            return None;
        }
        w.path(&group[0].path[..p], true);
        w.new_token(":", true);
        w.new_token("{", false);
        let rest: Vec<(&[usize], Option<&Range<usize>>)> = group
            .iter()
            .map(|l| (&l.path[p..], l.value.as_ref()))
            .collect();
        w.items(&rest);
        w.new_token("}", false);
    }
    w.ok.then_some(w.out)
}

/// The (kind, text) of what the items write, to compare with the input.
fn written(r: &Reader, items: &[Item]) -> Vec<(u16, String)> {
    items
        .iter()
        .map(|i| match i {
            Item::Kept { token, .. } => (
                r.step.tokens()[token.0 as usize].kind,
                r.text(token.0 as usize).to_string(),
            ),
            Item::New { text, .. } => (
                match text.as_str() {
                    "@" => AT,
                    "@<" => AT_LT,
                    "." => DOT,
                    ":" => COLON,
                    "," => COMMA,
                    "{" => LBRACE,
                    "}" => RBRACE,
                    _ => IDENT,
                },
                text.clone(),
            ),
            _ => (0, String::new()),
        })
        .collect()
}

pub fn edits(step: &CdsStep) -> Vec<Edit> {
    let r = Reader { step };
    let mut all = Vec::new();
    for scope in r.scopes() {
        // 1
        if scope.iter().any(|a| !a.readable || r.commented_inside(a)) {
            continue;
        }
        // 2
        let paths: Vec<Vec<String>> = scope
            .iter()
            .flat_map(|a| &a.leaves)
            .map(|l| lowered(&r, l))
            .collect();
        let clash = paths.iter().enumerate().any(|(i, p)| {
            paths
                .iter()
                .enumerate()
                .any(|(j, q)| i != j && q.len() >= p.len() && q[..p.len()] == p[..])
        });
        if clash {
            continue;
        }
        // the runs: the same introducer, no comment between
        let mut k = 0;
        while k < scope.len() {
            let intro = r.kind(scope[k].tokens.start);
            let mut e = k + 1;
            while e < scope.len()
                && r.kind(scope[e].tokens.start) == intro
                && !r.comment(scope[e].tokens.start, TriviaPosition::Leading)
                && !r.comment(scope[e - 1].tokens.end - 1, TriviaPosition::Trailing)
            {
                e += 1;
            }
            let run = &scope[k..e];
            k = e;
            let range = run[0].tokens.start..run[run.len() - 1].tokens.end;
            let leaves: Vec<Leaf> = run.iter().flat_map(|a| a.leaves.iter().cloned()).collect();
            let first = range.start;
            let Some(items) = canonical(&r, first, r.glued(first), &leaves) else {
                continue;
            };
            // 3: kind and text only
            let before: Vec<(u16, String)> = range
                .clone()
                .map(|t| (r.step.tokens()[t].kind, r.text(t).to_string()))
                .collect();
            if written(&r, &items) == before {
                continue;
            }
            all.push(Edit {
                rule: ID,
                anchor: TokenIndex(first as u32),
                range,
                with: items,
            });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::cds::{rewrite, rule};
    use origami_syntax::Language;

    /// `src` as a DDLS file rewritten by the rule, without a W005.
    fn run(src: &str) -> String {
        let r = rewrite(src, Language::Ddls, &[rule(ID).expect("registered")]);
        assert_eq!(r.diagnostics, [], "diagnostics for {src:?}");
        r.text.unwrap_or_else(|| src.to_string())
    }

    #[track_caller]
    fn case(before: &str, after: &str) {
        assert_eq!(run(before), after, "{before:?}");
    }

    #[track_caller]
    fn none(before: &str) {
        assert_eq!(run(before), before, "{before:?}");
    }

    const TAIL: &str = "define view entity x as select from y { a }\n";

    /// The annotations in front of a view entity.
    #[track_caller]
    fn view(before: &str, after: &str) {
        case(&format!("{before}\n{TAIL}"), &format!("{after}\n{TAIL}"));
    }

    #[track_caller]
    fn left(before: &str) {
        none(&format!("{before}\n{TAIL}"));
    }

    #[test]
    fn the_examples_of_the_specification() {
        view(
            "@ObjectModel.usageType.serviceQuality: #X\n@ObjectModel.usageType.sizeCategory: #S\n@ObjectModel.usageType.dataClass: #MIXED",
            "@ObjectModel.usageType: { serviceQuality: #X, sizeCategory: #S, dataClass: #MIXED }",
        );
        view(
            "@UI: { lineItem:       [ { position: 20, label: '1st Operand' } ],\n       identification: [ { position: 20, label: '1st Operand' } ] }",
            "@UI.lineItem: [ { position: 20, label: '1st Operand' } ] @UI.identification: [ { position: 20, label: '1st Operand' } ]",
        );
        view(
            "@UI: { headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' } }",
            "@UI.headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' }",
        );
        view(
            "@A.b.c: 1\n@A.b.d: 2\n// a comment between two runs: two edits, which meet at the comment\n@E.f.g: 'x'\n@E.f.h: 'y'",
            "@A.b: { c: 1, d: 2 }\n// a comment between two runs: two edits, which meet at the comment\n@E.f: { g: 'x', h: 'y' }",
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        left(
            "@ObjectModel.usageType.serviceQuality: #X\n@EndUserText.label: 'Travel'                -- stands between\n@ObjectModel.usageType.sizeCategory: #S",
        );
        left(
            "@Consumption.valueHelpDefinition: [ { entity.name: 'I_CurrencyStdVH',\n                                      entity.element: 'Currency' } ]",
        );
        left("@X: [ ] @A.b.c: 1 @A.b.d: 2");
        left("@A.b.c: 1E5 @A.b.d: 2");
        left(
            "@A.b.c: 1 @A.b.d: 2\n// a comment between the runs\n@E.f.g: 'x' @E.f.h: /* inside */ 'y'",
        );
        left("@A.b.c: 1 @A.b.d: 2 @a.B.C: 3");
    }

    #[test]
    fn the_other_forms() {
        // structured names and braces are one thing; nothing changes in what is canonical
        left("@A.b: { c: 1, d: 2 }");
        left("@A.b.c: 1");
        left("@A.b: 1\n@A.c: 2");
        // a deeper nesting is written out and grouped again
        view(
            "@A: { b: { c: 1, d: { e: 2, f: 3 } } }",
            "@A.b: { c: 1, d: { e: 2, f: 3 } }",
        );
        view(
            "@A.b.c.d: 1\n@A.b.c.e: 2\n@A.b.f: 3",
            "@A.b: { c: { d: 1, e: 2 }, f: 3 }",
        );
        view("@A.b.c.d: 1\n@A.b.c.e: 2", "@A.b.c: { d: 1, e: 2 }");
        // the order is kept: only neighbours are grouped
        left("@A.b.c: 1\n@X.y: 2\n@A.b.d: 3");
        view(
            "@A.b.c: 1\n@A.b.d: 2\n@X.y: 3\n@A.b.e: 4\n@A.b.f: 5",
            "@A.b: { c: 1, d: 2 } @X.y: 3 @A.b: { e: 4, f: 5 }",
        );
        // values: signs, exponents, arrays, enumerations, unchecked expressions
        view(
            "@A.b.c: -1\n@A.b.d: 1E-5\n@A.b.e: true\n@A.b.f: #X\n@A.b.g: [ 1, 2 ]",
            "@A.b: { c: -1, d: 1E-5, e: true, f: #X, g: [ 1, 2 ] }",
        );
        view(
            "@A.b.c: #(x + 1)\n@A.b.d: null",
            "@A.b: { c: #(x + 1), d: null }",
        );
        // a leaf without a value
        view("@A.b.c\n@A.b.d: 2", "@A.b: { c, d: 2 }");
    }

    #[test]
    fn introducers_and_comments() {
        // `@<` and `@` are two runs
        view(
            "@A.b.c: 1\n@A.b.d: 2\n@<E.f.g: 3\n@<E.f.h: 4",
            "@A.b: { c: 1, d: 2 }\n@<E.f: { g: 3, h: 4 }",
        );
        // a comment before the run and behind its last annotation stay
        view(
            "// one\n@A.b.c: 1\n@A.b.d: 2 // two",
            "// one\n@A.b: { c: 1, d: 2 } // two",
        );
        // the runs on both sides of a comment
        view(
            "@A.b.c: 1\n@A.b.d: 2 // between\n@A.b.e: 3\n@A.b.f: 4",
            "@A.b: { c: 1, d: 2 } // between\n@A.b: { e: 3, f: 4 }",
        );
    }

    #[test]
    fn scopes_that_are_left() {
        // a repeated name, in any letter case, and a name that is a beginning
        left("@A.b.c: 1 @A.b.c: 2 @A.b.d: 3");
        left("@A.b: 1 @A.b.c: 2 @A.b.d: 3");
        left("@A.b.c: 1 @A.b.d: 2 @a.b.C: 3");
        // unreadable annotations: empty, a trailing comma, a missing value, other exponents
        left("@A.b.c: 1 @A.b.d: 2 @X: { }");
        left("@A.b.c: 1 @A.b.d: 2 @X: [ 1, ]");
        left("@A.b.c: 1 @A.b.d: 2 @X: { y: }");
        left("@A.b.c: 1 @A.b.d: 2 @X: 1E+5");
        left("@A.b.c: 1 @A.b.d: 2 @X: 1e-5");
        left("@A.b.c: 1 @A.b.d: 2 @X: #X.Y");
        // a comment inside an annotation
        left("@A.b.c: 1 @A.b.d: /* c */ 2");
        left("@A.b.c: 1 @A.b: {\n // c\n x: 1 }");
        // the next scope is still rewritten
        case(
            &format!(
                "@X: [ ] @A.b.c: 1\n@A.b.d: 2\n{TAIL}@P.q.r: 1\n@P.q.s: 2\nentity e {{ a }}\n"
            ),
            &format!(
                "@X: [ ] @A.b.c: 1\n@A.b.d: 2\n{TAIL}@P.q: {{ r: 1, s: 2 }}\nentity e {{ a }}\n"
            ),
        );
    }

    #[test]
    fn elements_and_extensions() {
        case(
            "define view entity x as select from y {\n  @A.b.c: 1\n  @A.b.d: 2\n  a,\n  @E.f.g: 1\n  @E.f.h: 2\n  b\n}\n",
            "define view entity x as select from y {\n  @A.b: { c: 1, d: 2 }\n  a,\n  @E.f: { g: 1, h: 2 }\n  b\n}\n",
        );
        // DDLX
        let src = "@Metadata.layer: #CORE\n@UI.headerInfo.typeName: 'x'\n@UI.headerInfo.typeNamePlural: 'xs'\nannotate view v with { a }\n";
        let r = rewrite(src, Language::Ddlx, &[rule(ID).unwrap()]);
        assert_eq!(r.diagnostics, []);
        assert_eq!(
            r.text.unwrap(),
            "@Metadata.layer: #CORE @UI.headerInfo: { typeName: 'x', typeNamePlural: 'xs' }\nannotate view v with { a }\n"
        );
        // DCL and SRVD are no kinds of the rule
        let src = "@A.b.c: 1\n@A.b.d: 2\ndefine service s { expose x; }\n";
        assert!(
            rewrite(src, Language::Srvd, &[rule(ID).unwrap()])
                .text
                .is_none()
        );
    }

    #[test]
    fn a_second_run_finds_nothing() {
        for src in [
            "@A.b.c: 1\n@A.b.d: 2\n@A: { x: { y: 1, z: 2 } }\n",
            "@UI: { lineItem: [ { position: 20 } ], headerInfo: { typeName: 'a', typeNamePlural: 'b' } }\n",
        ] {
            let once = run(&format!("{src}{TAIL}"));
            assert_eq!(run(&once), once, "{src:?}");
        }
    }
}
