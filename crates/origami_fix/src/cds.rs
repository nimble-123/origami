//! Rewrites of CDS sources, engine stage E4 (docs/REWRITES.md, "CDS
//! sources (E4)").
//!
//! The edit model is the ABAP one ([`Edit`], [`Item`], [`Violation`],
//! [`Rewritten`], [`Applied`]); what differs is the unit. CDS has no
//! statements, so an edit's range is a **run** of whole annotations of one
//! scope, the unit of correspondence, of fallback (W005) and of F.6. This
//! module holds the CDS step, the rule registry, the reader of annotations
//! the generic checker uses (apart from any rule's), the apply, the generic
//! checks (F.1, F.2, F.4, the run and the model check) and the pipeline
//! with its passes (F.7) and fallback. The ABAP pipeline's step, apply and
//! checker are built around statements and the ABAP token kinds; CDS needs
//! only their run-based subset, so it lives here, next to them, and shares
//! their types.

use crate::{Applied, Edit, Item, Rewritten, Violation};
use origami_cds::kinds::*;
use origami_syntax::{
    Code, Diagnostic, Language, SourceText, Token, TokenIndex, TokenStream, Trivia, TriviaPosition,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// A CDS rewrite rule: finds the places to rewrite in one step's input.
pub type CdsRuleFn = fn(&CdsStep) -> Vec<Edit>;

/// The F.3 check of one CDS rule, called after the generic checks of the
/// edit's run passed.
pub type CdsCheckFn = fn(t: &CdsTransition, edit: &Edit) -> Result<(), Violation>;

/// A CDS rule as the pipeline runs it.
#[derive(Debug, Clone, Copy)]
pub struct CdsRule {
    /// `CDS-FIX-001` etc.; rules run in the order of their IDs (F.7).
    pub id: &'static str,
    pub edits: CdsRuleFn,
    /// `None` when no check is registered: every edit of the rule fails F.3.
    pub check: Option<CdsCheckFn>,
    /// The file kinds the rule is specified for; it runs on no other.
    pub kinds: &'static [Language],
}

/// The CDS rules: ID, rule, file kinds. Sorted by ID.
const RULES: &[(&str, CdsRuleFn, &[Language])] = &[(
    "CDS-FIX-001",
    crate::rules::cds_fix_001::edits,
    &[Language::Ddls, Language::Ddlx],
)];

/// The CDS rule with this ID and its check (from
/// [`crate::checks::CDS_CHECKS`]), if the ID is registered.
pub fn rule(id: &str) -> Option<CdsRule> {
    let &(id, edits, kinds) = RULES.iter().find(|(r, ..)| *r == id)?;
    let check = crate::checks::CDS_CHECKS
        .iter()
        .find(|(c, _)| *c == id)
        .map(|&(_, f)| f);
    Some(CdsRule {
        id,
        edits,
        check,
        kinds,
    })
}

/// The IDs of all registered CDS rules, in order.
pub fn rule_ids() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|(id, ..)| *id)
}

/// The tokens and comments of one CDS source at one step of the pipeline,
/// lexed from text as the formatter lexes it.
#[derive(Debug, Clone)]
pub struct CdsStep {
    /// Normalized source text (LF line breaks, no BOM).
    pub text: String,
    pub stream: TokenStream,
    /// The file kind: DDLS, DDLX, DCL, BDEF or SRVD.
    pub lang: Language,
    /// Indices into `stream.trivia` of the comments, by ascending anchor.
    comments: Vec<usize>,
}

impl CdsStep {
    /// Lexes `text` as `lang` and runs the structural pass; an error there
    /// is E001 or E002.
    pub fn new(text: String, lang: Language) -> Result<CdsStep, Diagnostic> {
        let stream = origami_cds::lex(&SourceText::from_normalized(text.as_str()), lang)?;
        origami_cds::structure::check(&stream)?;
        let comments = (0..stream.trivia.len())
            .filter(|&k| stream.trivia[k].is_comment())
            .collect();
        Ok(CdsStep {
            text,
            stream,
            lang,
            comments,
        })
    }

    pub fn tokens(&self) -> &[Token] {
        &self.stream.tokens
    }

    pub fn token_text(&self, i: TokenIndex) -> &str {
        self.stream.tokens[i.0 as usize].text(&self.text)
    }

    /// The comments attached to token `i` in `position`, in source order;
    /// `i` may be the end-of-file anchor.
    pub fn comments(
        &self,
        i: TokenIndex,
        position: TriviaPosition,
    ) -> impl Iterator<Item = &Trivia> + '_ {
        let trivia = &self.stream.trivia;
        let from = self.comments.partition_point(|&k| trivia[k].anchor < i);
        self.comments[from..]
            .iter()
            .map(move |&k| &trivia[k])
            .take_while(move |c| c.anchor == i)
            .filter(move |c| c.position == position)
    }

    // korsai-ignore[duplicate-body]: the check of CDS-FIX-001 is written apart from the generic one (docs/REWRITES.md)
    fn has_comment(&self, i: usize, position: TriviaPosition) -> bool {
        self.comments(TokenIndex(i as u32), position)
            .next()
            .is_some()
    }
}

// ---- the checker's reader of annotations -------------------------------------------

/// One leaf of an annotation: its introducer (`AT` or `AT_LT`), its path,
/// and its value tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Leaf {
    introducer: u16,
    path: Vec<String>,
    value: Vec<(u16, String)>,
    /// The value tokens as token indices.
    tokens: Vec<usize>,
}

/// One annotation: its tokens and, when it is readable, its leaves.
#[derive(Debug, Clone)]
struct Annotation {
    range: Range<usize>,
    introducer: u16,
    leaves: Option<Vec<Leaf>>,
}

/// The kinds that may follow a value, or a name without value, glued to it:
/// what ends an item, an element, a bracket or the annotation.
const ENDS: &[u16] = &[COMMA, SEMICOLON, RBRACE, RBRACKET, RPAREN, AT, AT_LT];

/// Reads the annotations of `tokens` (of `text`) from token `from` up to
/// `to`: each `@` or `@<` that starts one, with its extent. An unreadable
/// annotation is returned without leaves; it reaches as far as its name,
/// `:` and one value, brackets matched and glued tokens followed, so that
/// an annotation directly behind it stays in its scope.
fn annotations(text: &str, tokens: &[Token], from: usize, to: usize) -> Vec<Annotation> {
    let mut out = Vec::new();
    let mut i = from;
    while i < to {
        let k = tokens[i].kind;
        if k != AT && k != AT_LT {
            i += 1;
            continue;
        }
        let mut r = Reader {
            text,
            tokens,
            at: i + 1,
            end: to,
            leaves: Vec::new(),
            introducer: k,
        };
        let ok = r.annotation();
        let end = if ok { r.at } else { rough_end(tokens, i, to) };
        out.push(Annotation {
            range: i..end,
            introducer: k,
            leaves: ok.then_some(r.leaves),
        });
        i = end;
    }
    out
}

/// Where an unreadable annotation starting at `i` ends: behind its name
/// (identifiers and glued dots), a `:` and one value (a bracket with all it
/// holds, or one token), and the glued tokens that follow, other than
/// those of `ENDS`; never in front of `i + 1`, never behind `to`.
fn rough_end(tokens: &[Token], i: usize, to: usize) -> usize {
    let kind = |j: usize| (j < to).then(|| tokens[j].kind);
    // One token, or a bracket with all it holds.
    let one = |j: usize| -> usize {
        if !matches!(kind(j), Some(LBRACE | LBRACKET | LPAREN)) {
            return (j + 1).min(to);
        }
        let mut depth = 0usize;
        for (k, t) in tokens.iter().enumerate().take(to).skip(j) {
            match t.kind {
                LBRACE | LBRACKET | LPAREN => depth += 1,
                RBRACE | RBRACKET | RPAREN => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
        }
        to
    };
    let mut j = i + 1;
    while matches!(kind(j), Some(IDENT | DOT)) && (j == i + 1 || tokens[j].glued) {
        j += 1;
    }
    if kind(j) == Some(COLON) {
        j = one(j + 1);
    }
    while kind(j).is_some_and(|k| !ENDS.contains(&k)) && tokens[j].glued {
        j = one(j);
    }
    j.max(i + 1).min(to)
}

struct Reader<'a> {
    text: &'a str,
    tokens: &'a [Token],
    at: usize,
    end: usize,
    leaves: Vec<Leaf>,
    introducer: u16,
}

impl Reader<'_> {
    fn kind(&self, i: usize) -> Option<u16> {
        (i < self.end).then(|| self.tokens[i].kind)
    }

    fn glued(&self, i: usize) -> bool {
        i < self.end && self.tokens[i].glued
    }

    fn text(&self, i: usize) -> &str {
        self.tokens[i].text(self.text)
    }

    /// Whether what was read last is continued by a glued token that does
    /// not end it, also behind `end`: then it was no value or name.
    fn continued(&self) -> bool {
        self.tokens
            .get(self.at)
            .is_some_and(|t| t.glued && !ENDS.contains(&t.kind))
    }

    /// A name: an `IDENT`, then pairs of a glued `DOT` and a glued `IDENT`.
    fn name(&mut self) -> Option<Vec<String>> {
        if self.kind(self.at) != Some(IDENT) {
            return None;
        }
        let mut path = vec![self.text(self.at).to_string()];
        self.at += 1;
        while self.kind(self.at) == Some(DOT)
            && self.glued(self.at)
            && self.kind(self.at + 1) == Some(IDENT)
            && self.glued(self.at + 1)
        {
            path.push(self.text(self.at + 1).to_string());
            self.at += 2;
        }
        Some(path)
    }

    /// The annotation after its introducer: a name, optionally `:` and a
    /// value.
    fn annotation(&mut self) -> bool {
        let Some(path) = self.name() else {
            return false;
        };
        self.item(path)
    }

    /// The rest of an item whose name was `path`: nothing, or `:` and a
    /// value.
    fn item(&mut self, path: Vec<String>) -> bool {
        if self.kind(self.at) != Some(COLON) {
            self.leaf(path, Vec::new());
            return !self.continued();
        }
        self.at += 1;
        match self.kind(self.at) {
            Some(LBRACE) => {
                self.at += 1;
                if self.kind(self.at) == Some(RBRACE) {
                    return false; // an empty object
                }
                loop {
                    let Some(name) = self.name() else {
                        return false;
                    };
                    let mut sub = path.clone();
                    sub.extend(name);
                    if !self.item(sub) {
                        return false;
                    }
                    match self.kind(self.at) {
                        Some(COMMA) => self.at += 1,
                        Some(RBRACE) => {
                            self.at += 1;
                            return !self.continued();
                        }
                        _ => return false,
                    }
                }
            }
            Some(LBRACKET) => {
                let start = self.at;
                if !self.array() {
                    return false;
                }
                self.leaf(path, (start..self.at).collect());
                !self.continued()
            }
            _ => {
                let start = self.at;
                if !self.scalar() {
                    return false;
                }
                self.leaf(path, (start..self.at).collect());
                !self.continued()
            }
        }
    }

    fn leaf(&mut self, path: Vec<String>, tokens: Vec<usize>) {
        let value = tokens
            .iter()
            .map(|&i| (self.tokens[i].kind, self.text(i).to_string()))
            .collect();
        self.leaves.push(Leaf {
            introducer: self.introducer,
            path,
            value,
            tokens,
        });
    }

    /// An array: `[`, values separated by `COMMA`, `]`; not empty, no
    /// trailing comma.
    fn array(&mut self) -> bool {
        self.at += 1;
        loop {
            if !self.value() || self.continued() {
                return false;
            }
            match self.kind(self.at) {
                Some(COMMA) => self.at += 1,
                Some(RBRACKET) => {
                    self.at += 1;
                    return true;
                }
                _ => return false,
            }
        }
    }

    /// A value inside an array: an object, an array or a scalar, read for
    /// its extent only (an array is one leaf).
    fn value(&mut self) -> bool {
        match self.kind(self.at) {
            Some(LBRACE) => {
                self.at += 1;
                if self.kind(self.at) == Some(RBRACE) {
                    return false;
                }
                loop {
                    if self.name().is_none()
                        || self.kind(self.at) != Some(COLON) && self.continued()
                    {
                        return false;
                    }
                    if self.kind(self.at) == Some(COLON) {
                        self.at += 1;
                        if !self.value() || self.continued() {
                            return false;
                        }
                    }
                    match self.kind(self.at) {
                        Some(COMMA) => self.at += 1,
                        Some(RBRACE) => {
                            self.at += 1;
                            return true;
                        }
                        _ => return false,
                    }
                }
            }
            Some(LBRACKET) => self.array(),
            _ => self.scalar(),
        }
    }

    /// A scalar: a `STRING`, an `ENUM_VALUE`, `true`, `false` or `null`, a
    /// number with an optional glued `-` and exponent, or `#( … )`.
    fn scalar(&mut self) -> bool {
        let i = self.at;
        match self.kind(i) {
            Some(STRING | ENUM_VALUE) => {
                self.at += 1;
                true
            }
            Some(IDENT) => {
                let t = self.text(i).to_ascii_lowercase();
                let ok = matches!(t.as_str(), "true" | "false" | "null");
                self.at += usize::from(ok);
                ok
            }
            Some(PUNCT) if self.text(i) == "-" => {
                if self.kind(i + 1) == Some(NUMBER) && self.glued(i + 1) {
                    self.at += 1;
                    self.number()
                } else {
                    false
                }
            }
            Some(NUMBER) => self.number(),
            Some(PUNCT) if self.text(i) == "#" => {
                if self.kind(i + 1) != Some(LPAREN) || !self.glued(i + 1) {
                    return false;
                }
                let mut depth = 0usize;
                let mut j = i + 1;
                while j < self.end {
                    match self.tokens[j].kind {
                        LPAREN => depth += 1,
                        RPAREN => {
                            depth -= 1;
                            if depth == 0 {
                                self.at = j + 1;
                                return true;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                false
            }
            _ => false,
        }
    }

    /// A `NUMBER` and, optionally, an exponent of exactly a glued `E`, a
    /// glued `-` and a glued `NUMBER`. Any other glued continuation
    /// (`1E5`, `1E+5`, `1e-5`) is left to `continued`, which refuses it.
    fn number(&mut self) -> bool {
        self.at += 1;
        let e = self.at;
        let exponent = self.kind(e) == Some(IDENT)
            && self.glued(e)
            && self.text(e) == "E"
            && self.kind(e + 1) == Some(PUNCT)
            && self.glued(e + 1)
            && self.text(e + 1) == "-"
            && self.kind(e + 2) == Some(NUMBER)
            && self.glued(e + 2);
        if exponent {
            self.at = e + 3;
        }
        true
    }
}

/// The runs that a range may be: for each annotation start, the scope it
/// belongs to (an index), its extent and whether it is readable.
struct Scopes {
    annotations: Vec<Annotation>,
    /// For each annotation, its scope.
    scope: Vec<usize>,
    /// For each scope, whether it is left as a whole: an annotation of it
    /// is unreadable or holds a comment.
    left: Vec<bool>,
}

impl Scopes {
    fn of(step: &CdsStep) -> Scopes {
        let tokens = step.tokens();
        let annotations = annotations(&step.text, tokens, 0, tokens.len());
        let mut scope = Vec::with_capacity(annotations.len());
        let mut left: Vec<bool> = Vec::new();
        for (k, a) in annotations.iter().enumerate() {
            // A scope goes on while each annotation starts where the one
            // before it ended, readable or not.
            let joined = k > 0 && annotations[k - 1].range.end == a.range.start;
            if !joined {
                left.push(false);
            }
            let r = &a.range;
            let inner = (r.start + 1..r.end).any(|i| step.has_comment(i, TriviaPosition::Leading))
                || (r.start..r.end - 1).any(|i| step.has_comment(i, TriviaPosition::Trailing));
            let s = left.len() - 1;
            left[s] |= a.leaves.is_none() || inner;
            scope.push(s);
        }
        Scopes {
            annotations,
            scope,
            left,
        }
    }

    /// Whether the edits with ranges `a` and `b`, where `b` starts where `a`
    /// ends, are different runs: a comment stands between them, or the
    /// introducer or the scope changes.
    fn apart(&self, step: &CdsStep, a: &Range<usize>, b: &Range<usize>) -> bool {
        let x = self.annotations.iter().position(|x| x.range.end == a.end);
        let y = self
            .annotations
            .iter()
            .position(|y| y.range.start == b.start);
        let (Some(x), Some(y)) = (x, y) else {
            return false;
        };
        self.scope[x] != self.scope[y]
            || self.annotations[x].introducer != self.annotations[y].introducer
            || step.has_comment(a.end - 1, TriviaPosition::Trailing)
            || step.has_comment(b.start, TriviaPosition::Leading)
    }

    /// The annotations that range `r` consists of: whole, consecutive,
    /// readable annotations of one scope with one introducer.
    fn run(&self, r: &Range<usize>) -> Result<Range<usize>, &'static str> {
        let a = &self.annotations;
        let first = a
            .iter()
            .position(|x| x.range.start == r.start)
            .ok_or("the range does not start at an annotation")?;
        if self.left[self.scope[first]] {
            return Err(
                "the range lies in a scope with an annotation the checker cannot read or a comment inside an annotation",
            );
        }
        let mut k = first;
        loop {
            let x = &a[k];
            if x.leaves.is_none() {
                return Err("the range holds an annotation the checker cannot read");
            }
            if x.introducer != a[first].introducer {
                return Err("the range mixes `@` and `@<`");
            }
            if x.range.end == r.end {
                return Ok(first..k + 1);
            }
            if x.range.end > r.end || k + 1 == a.len() || self.scope[k + 1] != self.scope[k] {
                return Err("the range is no run of whole annotations of one scope");
            }
            k += 1;
        }
    }

    /// The model of annotations `k`: the concatenation of their leaves.
    fn model(&self, k: Range<usize>) -> Vec<&Leaf> {
        self.annotations[k]
            .iter()
            .flat_map(|a| a.leaves.iter().flatten())
            .collect()
    }
}

// ---- the generic checker ------------------------------------------------------------

/// Failed checks by unit: the input token that starts the run; `None` for
/// the whole file.
type Failures = BTreeMap<Option<usize>, Violation>;

/// Where the input went, valid for the runs that passed [`compare`].
#[derive(Debug, Default)]
struct Mapping {
    /// For each input token, its index in the output; `None` for one that
    /// an edit names.
    tokens: Vec<Option<usize>>,
    /// For each edit, by the start of its range, the output index of its
    /// first item.
    edits: BTreeMap<usize, usize>,
}

/// One step as a CDS rule's check (F.3) sees it: the input, the output, and
/// where each edit's sequence stands.
pub struct CdsTransition<'a> {
    pub before: &'a CdsStep,
    pub after: &'a CdsStep,
    mapping: &'a Mapping,
}

impl CdsTransition<'_> {
    /// Where token `i` of the input stands in the output; `None` for a
    /// token an edit names.
    pub fn after_index(&self, i: TokenIndex) -> Option<TokenIndex> {
        self.mapping
            .tokens
            .get(i.0 as usize)
            .copied()
            .flatten()
            .map(|k| TokenIndex(k as u32))
    }

    /// The output tokens that hold `edit`'s sequence.
    pub fn output(&self, edit: &Edit) -> Option<Range<usize>> {
        let start = *self.mapping.edits.get(&edit.range.start)?;
        Some(start..start + edit.with.len())
    }
}

/// Checks the report before anything is applied: each edit carries the
/// step's rule ID and its anchor lies in its range (F.1), the rule has a
/// check (F.3), its range is a run (F.6: whole, consecutive, readable
/// annotations of one scope with one introducer, no comment between or
/// inside them, those leading its first token and trailing its last left
/// aside), its sequence keeps exactly the value tokens of the run's leaves,
/// each once and in the order of the model (F.2), its new tokens are only
/// introducers, identifiers of the run's paths, `.`, `:`, `,`, `{` and `}`,
/// and the ranges of two edits neither overlap nor touch unless they are
/// different runs (F.2).
fn report(
    step: &CdsStep,
    scopes: &Scopes,
    rule: &str,
    has_check: bool,
    edits: &[Edit],
) -> Failures {
    let mut failures = Failures::new();
    let mut ranges: Vec<&Range<usize>> = Vec::new();
    for e in edits {
        let unit = Some(e.range.start);
        match report_one(step, scopes, rule, has_check, e) {
            Ok(()) => ranges.push(&e.range),
            Err(v) => {
                failures.entry(unit).or_insert(v);
            }
        }
    }
    // Two runs may meet (a comment between them, another introducer or
    // scope); ranges that overlap, or touch within a run, may not.
    ranges.sort_by_key(|r| r.start);
    for w in ranges.windows(2) {
        let touch = w[0].end == w[1].start && !scopes.apart(step, w[0], w[1]);
        if w[0].end > w[1].start || touch {
            failures.entry(Some(w[1].start)).or_insert_with(|| {
                Violation::new("F.2", "the ranges of two edits overlap or touch")
            });
        }
    }
    failures
}

fn report_one(
    step: &CdsStep,
    scopes: &Scopes,
    rule: &str,
    has_check: bool,
    e: &Edit,
) -> Result<(), Violation> {
    if e.rule != rule {
        return Err(Violation::new(
            "F.1",
            format!("{rule} reported an edit of {}", e.rule),
        ));
    }
    if !has_check {
        return Err(Violation::new(
            "F.3",
            format!("no check is registered for {rule}"),
        ));
    }
    let r = &e.range;
    if r.is_empty() || r.end > step.tokens().len() {
        return Err(Violation::new("F.2", "an edit with an empty range"));
    }
    if !r.contains(&(e.anchor.0 as usize)) {
        return Err(Violation::new("F.1", "the anchor lies outside the range"));
    }
    let run = scopes.run(r).map_err(|m| Violation::new("F.6", m))?;
    // No comment between or inside the annotations of the run.
    for i in r.clone() {
        let lead = i > r.start && step.has_comment(i, TriviaPosition::Leading);
        let trail = i + 1 < r.end && step.has_comment(i, TriviaPosition::Trailing);
        if lead || trail {
            return Err(Violation::new(
                "F.4",
                "a comment stands between or inside the annotations of the run",
            ));
        }
    }
    // The value tokens of the model, kept each once and in order.
    let model = scopes.model(run);
    let values: Vec<usize> = model
        .iter()
        .flat_map(|l| l.tokens.iter().copied())
        .collect();
    let mut kept = Vec::new();
    let paths: BTreeSet<&str> = model
        .iter()
        .flat_map(|l| l.path.iter().map(String::as_str))
        .collect();
    for x in &e.with {
        match x {
            Item::Kept { token, .. } => kept.push(token.0 as usize),
            Item::New { text, .. } => {
                let allowed = matches!(text.as_str(), "@" | "@<" | "." | ":" | "," | "{" | "}")
                    || paths.contains(text.as_str());
                if !allowed {
                    return Err(Violation::new(
                        "F.2",
                        format!("the new token `{text}` is none a run may get"),
                    ));
                }
            }
            Item::Converted { .. } | Item::Comment(_) => {
                return Err(Violation::new(
                    "F.2",
                    "an edit of annotations converts a comma or edits a comment",
                ));
            }
        }
    }
    if kept != values {
        return Err(Violation::new(
            "F.2",
            "the sequence does not keep the value tokens of the run, each once and in order",
        ));
    }
    Ok(())
}

/// The output of `edits` applied to `step`: the text around the ranges as
/// it stands (the comments that lead a run's first token and trail its
/// last stay in front of and behind it), each range replaced by its
/// sequence, a blank in front of each item that is not glued.
fn apply(step: &CdsStep, edits: &[Edit]) -> String {
    let (text, tokens) = (step.text.as_str(), step.tokens());
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|e| e.range.start);
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    for e in edits {
        out.push_str(&text[at..tokens[e.range.start].start as usize]);
        for (k, x) in e.with.iter().enumerate() {
            if k > 0 && !x.glued() {
                out.push(' ');
            }
            match x {
                Item::Kept { token, .. } => out.push_str(tokens[token.0 as usize].text(text)),
                Item::New { text: t, .. } => out.push_str(t),
                Item::Converted { .. } | Item::Comment(_) => {}
            }
        }
        at = tokens[e.range.end - 1].end as usize;
    }
    out.push_str(&text[at..]);
    out
}

/// Compares the output with the input (F.2, F.4) and checks the model of
/// each run against that of its output (the model check). The edits passed
/// [`report`].
fn compare(
    before: &CdsStep,
    scopes: &Scopes,
    after: &CdsStep,
    edits: &[Edit],
) -> (Failures, Mapping) {
    let mut failures = Failures::new();
    let mut mapping = Mapping {
        tokens: vec![None; before.tokens().len()],
        edits: BTreeMap::new(),
    };
    let by_start: BTreeMap<usize, &Edit> = edits.iter().map(|e| (e.range.start, e)).collect();
    let (bt, at) = (before.tokens(), after.tokens());
    let lead = TriviaPosition::Leading;
    let trail = TriviaPosition::Trailing;
    let same = |a: &[&Trivia], b: Vec<&Trivia>| {
        a.len() == b.len()
            && a.iter()
                .zip(&b)
                .all(|(x, y)| x.kind == y.kind && x.text(&before.text) == y.text(&after.text))
    };
    let (mut i, mut o) = (0usize, 0usize);
    let fail_file = |m: &str| Violation::new("F.2", m.to_string());
    while i < bt.len() {
        let Some(e) = by_start.get(&i) else {
            // A token no edit names: the same token, glue and comments.
            let ok = o < at.len()
                && bt[i].kind == at[o].kind
                && bt[i].glued == at[o].glued
                && bt[i].text(&before.text) == at[o].text(&after.text)
                && same(
                    &before
                        .comments(TokenIndex(i as u32), lead)
                        .collect::<Vec<_>>(),
                    after.comments(TokenIndex(o as u32), lead).collect(),
                )
                && same(
                    &before
                        .comments(TokenIndex(i as u32), trail)
                        .collect::<Vec<_>>(),
                    after.comments(TokenIndex(o as u32), trail).collect(),
                );
            if !ok {
                failures.insert(None, fail_file("a token no edit names changed"));
                return (failures, mapping);
            }
            mapping.tokens[i] = Some(o);
            (i, o) = (i + 1, o + 1);
            continue;
        };
        let n = e.with.len();
        let unit = Some(e.range.start);
        mapping.edits.insert(i, o);
        if o + n > at.len() {
            failures.insert(None, fail_file("the output ends early"));
            return (failures, mapping);
        }
        if let Err(v) = run_output(before, scopes, after, e, o) {
            failures.insert(unit, v);
        }
        (i, o) = (e.range.end, o + n);
    }
    let eof_before: Vec<&Trivia> = before.comments(before.stream.eof_anchor(), lead).collect();
    if o != at.len()
        || !same(
            &eof_before,
            after.comments(after.stream.eof_anchor(), lead).collect(),
        )
    {
        failures.insert(None, fail_file("the end of the file changed"));
    }
    (failures, mapping)
}

/// The output of one run, at output token `o`: the sequence as reported
/// (F.2), the comments that led the run's first token on the output's
/// first, the one that trailed its last on the output's last, none in
/// between (F.4), and the same model (the model check).
fn run_output(
    before: &CdsStep,
    scopes: &Scopes,
    after: &CdsStep,
    e: &Edit,
    o: usize,
) -> Result<(), Violation> {
    let (bt, at) = (before.tokens(), after.tokens());
    let n = e.with.len();
    for (k, x) in e.with.iter().enumerate() {
        let b = &at[o + k];
        let found = b.text(&after.text);
        let ok = match x {
            Item::Kept { token, glued } => {
                let a = &bt[token.0 as usize];
                a.kind == b.kind && a.text(&before.text) == found && *glued == b.glued
            }
            Item::New { text, glued } => {
                let kind = match text.as_str() {
                    "@" => AT,
                    "@<" => AT_LT,
                    "." => DOT,
                    ":" => COLON,
                    "," => COMMA,
                    "{" => LBRACE,
                    "}" => RBRACE,
                    _ => IDENT,
                };
                text == found && *glued == b.glued && b.kind == kind
            }
            Item::Converted { .. } | Item::Comment(_) => false,
        };
        if !ok {
            return Err(Violation::new(
                "F.2",
                format!("item {k} of the sequence is `{found}` in the output, or its glue differs"),
            ));
        }
    }
    // Comments: those around the run stay around it, none inside.
    let (first, last) = (e.range.start, e.range.end - 1);
    let texts = |s: &CdsStep, i: usize, p: TriviaPosition| -> Vec<String> {
        s.comments(TokenIndex(i as u32), p)
            .map(|c| c.text(&s.text).to_string())
            .collect()
    };
    for k in 0..n {
        let want_lead = if k == 0 {
            texts(before, first, TriviaPosition::Leading)
        } else {
            Vec::new()
        };
        let want_trail = if k + 1 == n {
            texts(before, last, TriviaPosition::Trailing)
        } else {
            Vec::new()
        };
        if texts(after, o + k, TriviaPosition::Leading) != want_lead
            || texts(after, o + k, TriviaPosition::Trailing) != want_trail
        {
            return Err(Violation::new(
                "F.4",
                "the comments around the run changed, or one stands inside its output",
            ));
        }
    }
    // The model check: the output is whole, readable annotations of the
    // run's introducer, with the same leaves in the same order.
    let run = scopes.run(&e.range).map_err(|m| Violation::new("F.6", m))?;
    let wanted: Vec<&Leaf> = scopes.model(run);
    let introducer = wanted.first().map_or(AT, |l| l.introducer);
    let out = annotations(&after.text, at, o, o + n);
    let covered = out.first().is_some_and(|a| a.range.start == o)
        && out.windows(2).all(|w| w[0].range.end == w[1].range.start)
        && out.last().is_some_and(|a| a.range.end == o + n);
    if !covered
        || out
            .iter()
            .any(|a| a.leaves.is_none() || a.introducer != introducer)
    {
        return Err(Violation::new(
            "F.6",
            "the output of the run is no sequence of whole annotations of its introducer",
        ));
    }
    let found: Vec<&Leaf> = out.iter().flat_map(|a| a.leaves.iter().flatten()).collect();
    let same = wanted.len() == found.len()
        && wanted
            .iter()
            .zip(&found)
            .all(|(a, b)| a.introducer == b.introducer && a.path == b.path && a.value == b.value);
    if !same {
        return Err(Violation::new(
            "F.2",
            "the model of the run changed: other leaves, paths, values or order",
        ));
    }
    Ok(())
}

// ---- the pipeline ----------------------------------------------------------------------

/// The passes over the rules end when one makes no edit (F.7, F.8).
const MAX_PASSES: usize = 4;

/// Rewrites normalized CDS source text of kind `lang` with those of `rules`
/// that are specified for it, in the order of their IDs. A source with a
/// structural error (E001, E002) is not rewritten (F.9).
pub fn rewrite(text: &str, lang: Language, rules: &[CdsRule]) -> Rewritten {
    let mut rules: Vec<CdsRule> = rules
        .iter()
        .filter(|r| r.kinds.contains(&lang))
        .copied()
        .collect();
    rules.sort_by_key(|r| r.id);
    rules.dedup_by_key(|r| r.id);
    if rules.is_empty() {
        return Rewritten::default();
    }
    let Ok(input) = CdsStep::new(text.to_string(), lang) else {
        return Rewritten::default();
    };
    let mut discarded: BTreeMap<usize, (&'static str, Violation)> = BTreeMap::new();
    loop {
        let (rule, failures) = match run(&input, &rules, &discarded) {
            Ok((step, applied)) => {
                let diagnostics = discarded
                    .iter()
                    .map(|(&k, (rule, v))| {
                        let tokens = input.tokens();
                        let end = Scopes::of(&input)
                            .annotations
                            .iter()
                            .find(|a| a.range.start == k)
                            .map_or(k + 1, |a| a.range.end);
                        let range = tokens[k].start..tokens[end - 1].end;
                        warning("annotation", rule, v, range)
                    })
                    .collect();
                return Rewritten {
                    text: (!applied.is_empty()).then_some(step.text),
                    applied,
                    diagnostics,
                    groups: Vec::new(),
                    findings: Vec::new(),
                };
            }
            Err(failed) => failed,
        };
        let before = discarded.len();
        let file = failures.get(&None).cloned();
        for (k, v) in failures {
            if let Some(k) = k {
                discarded.entry(k).or_insert((rule, v));
            }
        }
        let file = file.or_else(|| {
            (discarded.len() == before)
                .then(|| Violation::new("F.2", "a difference remained in a discarded run"))
        });
        if let Some(v) = file {
            return Rewritten {
                diagnostics: vec![warning("file", rule, &v, 0..0)],
                ..Rewritten::default()
            };
        }
    }
}

/// One round: all rules from the input, without the edits of `discarded`
/// runs, in passes until a pass makes no edit. Fails with the rule whose
/// step failed and the failed runs, by the input token that starts them.
fn run(
    input: &CdsStep,
    rules: &[CdsRule],
    discarded: &BTreeMap<usize, (&'static str, Violation)>,
) -> Result<(CdsStep, Vec<Applied>), (&'static str, Failures)> {
    let mut step = input.clone();
    // For each token of `step`, the input token that starts its unit: the
    // token itself, or for the output of an edit the start of its run.
    let mut origin: Vec<usize> = (0..input.tokens().len()).collect();
    let mut applied: Vec<Applied> = Vec::new();
    for _ in 0..MAX_PASSES {
        let mut edited = false;
        for rule in rules {
            let mut edits = (rule.edits)(&step);
            edits.retain(|e| {
                origin
                    .get(e.range.start)
                    .is_none_or(|o| !discarded.contains_key(o))
            });
            if edits.is_empty() {
                continue;
            }
            edited = true;
            let failed = |failures: Failures| {
                let failures = failures
                    .into_iter()
                    .map(|(k, v)| (k.and_then(|k| origin.get(k).copied()), v))
                    .collect();
                Err((rule.id, failures))
            };
            let scopes = Scopes::of(&step);
            let failures = report(&step, &scopes, rule.id, rule.check.is_some(), &edits);
            if !failures.is_empty() {
                return failed(failures);
            }
            let after = match CdsStep::new(apply(&step, &edits), step.lang) {
                Ok(after) => after,
                Err(d) => {
                    // Blame the runs whose edits fail alone.
                    let mut failures = Failures::new();
                    for e in &edits {
                        let alone = apply(&step, std::slice::from_ref(e));
                        if let Err(d) = CdsStep::new(alone, step.lang) {
                            failures.insert(
                                Some(e.range.start),
                                Violation::new(
                                    "F.2",
                                    format!(
                                        "the rewritten source has a structural error: {}",
                                        d.message
                                    ),
                                ),
                            );
                        }
                    }
                    if failures.is_empty() {
                        failures.insert(
                            None,
                            Violation::new(
                                "F.2",
                                format!(
                                    "the rewritten source has a structural error: {}",
                                    d.message
                                ),
                            ),
                        );
                    }
                    return failed(failures);
                }
            };
            let (mut failures, mapping) = compare(&step, &scopes, &after, &edits);
            let t = CdsTransition {
                before: &step,
                after: &after,
                mapping: &mapping,
            };
            if let Some(check) = rule.check {
                for e in &edits {
                    let unit = Some(e.range.start);
                    if !failures.contains_key(&unit)
                        && !failures.contains_key(&None)
                        && let Err(v) = check(&t, e)
                    {
                        failures.insert(unit, v);
                    }
                }
            }
            if !failures.is_empty() {
                return failed(failures);
            }
            // Earlier notes follow their tokens; an edit's note is its first
            // new token (`--review`).
            let n = after.tokens().len();
            for a in &mut applied {
                let i = a.token.0 as usize;
                let to = match edits.iter().find(|e| e.range.contains(&i)) {
                    Some(e) => mapping.edits[&e.range.start],
                    None => mapping.tokens.get(i).copied().flatten().unwrap_or(n),
                };
                a.token = TokenIndex(to as u32);
            }
            for e in &edits {
                let start = mapping.edits[&e.range.start];
                let first = e
                    .with
                    .iter()
                    .position(|x| matches!(x, Item::New { .. }))
                    .unwrap_or(0);
                applied.push(Applied {
                    rule: rule.id,
                    token: TokenIndex((start + first) as u32),
                    comment: None,
                });
            }
            let mut next = vec![0; n];
            for (i, m) in mapping.tokens.iter().enumerate() {
                if let Some(o) = m {
                    next[*o] = origin[i];
                }
            }
            for e in &edits {
                let start = mapping.edits[&e.range.start];
                for slot in &mut next[start..start + e.with.len()] {
                    *slot = origin[e.range.start];
                }
            }
            origin = next;
            step = after;
        }
        if !edited {
            break;
        }
    }
    Ok((step, applied))
}

fn warning(scope: &str, rule: &str, v: &Violation, range: Range<u32>) -> Diagnostic {
    Diagnostic::new(
        Code::W005,
        format!(
            "Rewrites of this {scope} discarded: {rule} failed check {} ({})",
            v.invariant, v.message
        ),
        range,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    type Leaves = Vec<(String, Vec<String>)>;

    fn leaves(src: &str) -> Vec<Option<Leaves>> {
        let step = CdsStep::new(src.to_string(), Language::Ddls).unwrap();
        annotations(&step.text, step.tokens(), 0, step.tokens().len())
            .into_iter()
            .map(|a| {
                a.leaves.map(|l| {
                    l.into_iter()
                        .map(|l| (l.path.join("."), l.value.into_iter().map(|v| v.1).collect()))
                        .collect()
                })
            })
            .collect()
    }

    fn leaf(path: &str, value: &[&str]) -> (String, Vec<String>) {
        (path.into(), value.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn the_reader_reads_the_leaves_of_annotations() {
        assert_eq!(
            leaves("@A.b.c: 1 @A.b: { d: 'x', e.f: #E } @G define view v as select from t { k }"),
            [
                Some(vec![leaf("A.b.c", &["1"])]),
                Some(vec![leaf("A.b.d", &["'x'"]), leaf("A.b.e.f", &["#E"])]),
                Some(vec![leaf("G", &[])]),
            ]
        );
        // Arrays are leaves as a whole; numbers with signs and exponents.
        assert_eq!(
            leaves("@A: [ 'x', { b: 1 } ] @C: -1.5E-3 @D: true"),
            [
                Some(vec![leaf(
                    "A",
                    &["[", "'x'", ",", "{", "b", ":", "1", "}", "]"]
                )]),
                Some(vec![leaf("C", &["-", "1.5", "E", "-", "3"])]),
                Some(vec![leaf("D", &["true"])]),
            ]
        );
        // An empty object, a value that is none.
        assert_eq!(leaves("@A: { }"), [None]);
        assert_eq!(leaves("@A: foo"), [None]);
        // Strict: a glued continuation, other exponents, trailing commas.
        for v in [
            "1E5",
            "1E+5",
            "1e-5",
            "[ 1, ]",
            "{ y: }",
            "[ ]",
            "{ y: 1 }x",
            "'a'b",
        ] {
            assert_eq!(leaves(&format!("@A: {v}")), [None], "{v}");
        }
        assert_eq!(
            leaves("@A: 1E-5"),
            [Some(vec![leaf("A", &["1", "E", "-", "5"])])]
        );
    }

    #[test]
    fn an_unreadable_annotation_keeps_its_scope_together() {
        let step = CdsStep::new(
            "@X: [ ] @A.b.c: 1 @A.b.d: 2 define view v as select from t { k }".into(),
            Language::Ddls,
        )
        .unwrap();
        let scopes = Scopes::of(&step);
        let ranges: Vec<Range<usize>> =
            scopes.annotations.iter().map(|a| a.range.clone()).collect();
        // `@X: [ ]` reaches to its `]`; the others follow it in its scope,
        // which is left as a whole.
        assert_eq!(ranges, [0..5, 5..13, 13..21]);
        assert_eq!(scopes.scope, [0, 0, 0]);
        assert_eq!(scopes.left, [true]);
        assert!(scopes.run(&(5..21)).is_err());
    }
}
