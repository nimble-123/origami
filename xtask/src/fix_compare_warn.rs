//! The warning rules of `fix-compare` (docs/REWRITES.md, "Warnings without a
//! change", "Locally (proof 3)").
//!
//! The corresponding ABAP Cleaner rule runs alone with its default options
//! and writes the file it would change; this module reads what it marked
//! from a line diff of input and output, as **units**: for ABAP-FIX-043 the
//! parameters it writes a `" TODO: parameter NAME …` line for (matched by
//! method and name), for ABAP-FIX-044 the declarations it deletes, comments
//! out, marks with a TODO comment or gives a `##NEEDED` (matched by the name
//! and the procedure it is declared in). The units of origami are its
//! findings, W006 and W007. A unit that only ABAP Cleaner marks gets the key
//! of the first documented difference whose condition holds; a unit that
//! only origami marks is "unexplained" until it has been looked at.
//!
//! As in the other `fix-compare` modules, each key tests its own condition
//! on the tokens of the input, read anew from the specification; the rules
//! are not called.

use crate::fix_compare::{UNEXPLAINED, norm};
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_core::{FixSet, LanguageHint, Options, fix_set};
use origami_fix::Step;
use origami_syntax::{Code, LangOptions, SourceText, TokenIndex, TriviaPosition};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

/// What one rule did to one file, as `fix-compare` counts it.
#[derive(Default)]
pub(crate) struct Out {
    pub skipped: Option<&'static str>,
    pub cleaner_changed: bool,
    pub origami_changed: bool,
    pub identical: bool,
    /// ABAP Cleaner's units, origami's, and those both mark.
    pub units: (usize, usize, usize),
    /// The units that only one tool marks: key, input line, input text,
    /// origami's text, ABAP Cleaner's text.
    pub diffs: Vec<(&'static str, usize, String, String, String)>,
}

// The line diff ----------------------------------------------------------

/// Lines `a` of the input became lines `b` of the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub a: Range<usize>,
    pub b: Range<usize>,
}

/// The hunks of the line diff of `a` and `b`: ABAP Cleaner's rules change a
/// few lines in a few places, so the walk through both sides gets back into
/// step after a change at the smallest change after which two lines in a row
/// are equal again.
pub(crate) fn hunks(a: &[&str], b: &[&str]) -> Vec<Hunk> {
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        let mut found = None;
        'size: for size in 1..=(a.len() - i + b.len() - j) {
            for da in 0..=size {
                let db = size - da;
                if i + da + 1 < a.len()
                    && j + db + 1 < b.len()
                    && a[i + da] == b[j + db]
                    && a[i + da + 1] == b[j + db + 1]
                {
                    found = Some((da, db));
                    break 'size;
                }
            }
            if size > 400 {
                break;
            }
        }
        let (da, db) = found.unwrap_or((a.len() - i, b.len() - j));
        out.push(Hunk {
            a: i..i + da,
            b: j..j + db,
        });
        i += da;
        j += db;
    }
    if i < a.len() || j < b.len() {
        out.push(Hunk {
            a: i..a.len(),
            b: j..b.len(),
        });
    }
    out
}

// The input --------------------------------------------------------------

/// A declaration of the input: a chain element of `DATA`, `CONSTANTS`,
/// `STATICS` or `FIELD-SYMBOLS`, or an inline declaration.
#[derive(Debug, Clone)]
struct Decl {
    /// Upper case, without `!`.
    name: String,
    token: usize,
    /// The lines (from 1) of its first and last token.
    lines: Range<usize>,
    /// The line of the first token of its statement.
    stmt_line: usize,
    inline: bool,
    /// The opener of the procedure it lies in.
    proc: Option<usize>,
    /// The tokens of its extent.
    extent: Range<usize>,
}

struct Input {
    step: Step,
    /// The line (from 1) of each token.
    line: Vec<usize>,
    /// The lead word of each statement, upper case.
    lead: Vec<Option<String>>,
    /// The opener of the procedure each statement lies in.
    proc: Vec<Option<usize>>,
    decls: Vec<Decl>,
}

const PROCEDURES: [&str; 3] = ["METHOD", "FORM", "FUNCTION"];

impl Input {
    fn new(text: &str) -> Option<Input> {
        let step = Step::new(text.to_string()).ok()?;
        let tokens = step.tokens();
        let mut line = Vec::with_capacity(tokens.len());
        let (mut n, mut from) = (1, 0);
        for t in tokens {
            n += text[from..t.start as usize].matches('\n').count();
            from = t.start as usize;
            line.push(n);
        }
        let lead: Vec<Option<String>> = step
            .statements
            .iter()
            .map(|s| {
                let first = s.clone().find(|&i| tokens[i].kind != PRAGMA)?;
                (tokens[first].kind == WORD && keyword_position(text, tokens, first, s.end - 1))
                    .then(|| tokens[first].text(text).to_ascii_uppercase())
            })
            .collect();
        let mut proc = vec![None; step.statements.len()];
        let mut stack: Vec<(usize, bool)> = Vec::new();
        for k in 0..step.statements.len() {
            if step.block_role(k) == Some(origami_abap::block_pairs::Role::Closer) {
                stack.pop();
            }
            proc[k] = stack.iter().rev().find(|e| e.1).map(|e| e.0);
            if matches!(
                step.block_role(k),
                Some(origami_abap::block_pairs::Role::Opener(_))
            ) {
                let is_proc = lead[k].as_deref().is_some_and(|w| PROCEDURES.contains(&w));
                stack.push((k, is_proc));
            }
        }
        let mut input = Input {
            step,
            line,
            lead,
            proc,
            decls: Vec::new(),
        };
        input.decls = input.read_decls(text);
        Some(input)
    }

    fn text(&self, i: usize) -> &str {
        self.step.token_text(TokenIndex(i as u32))
    }

    fn kind(&self, i: usize) -> u16 {
        self.step.tokens()[i].kind
    }

    fn glued(&self, i: usize) -> bool {
        self.step.tokens()[i].glued
    }

    fn is(&self, i: usize, w: &str) -> bool {
        self.kind(i) == WORD && self.text(i).eq_ignore_ascii_case(w)
    }

    /// The tokens of `range` at bracket depth 0.
    fn at_depth_0(&self, range: Range<usize>) -> Vec<usize> {
        let mut depth = 0i32;
        let mut out = Vec::new();
        for i in range {
            match self.kind(i) {
                LPAREN | LBRACKET | TEMPLATE_HEAD => depth += 1,
                RPAREN | RBRACKET | TEMPLATE_TAIL => depth -= 1,
                _ if depth == 0 => out.push(i),
                _ => {}
            }
        }
        out
    }

    /// The chain elements of the declaration statement `k`, with the lead
    /// word at `lead`.
    fn elements(&self, k: usize, lead: usize) -> Vec<Range<usize>> {
        let stmt = &self.step.statements[k];
        let period = stmt.end - 1;
        let mut from = lead + 1;
        if from < period && self.kind(from) == COLON {
            from += 1;
        }
        let mut out = Vec::new();
        let mut start = from;
        for j in self.at_depth_0(from..period) {
            if self.kind(j) == COMMA {
                out.push(start..j);
                start = j + 1;
            }
        }
        out.push(start..period);
        out.retain(|e| !e.is_empty());
        out
    }

    /// `BEGIN OF` or `END OF` at the token `i`.
    fn pair(&self, i: usize, first: &str) -> bool {
        self.is(i, first)
            && (i + 1..self.step.tokens().len())
                .find(|&j| self.kind(j) != PRAGMA)
                .is_some_and(|j| self.is(j, "OF"))
    }

    fn read_decls(&self, _text: &str) -> Vec<Decl> {
        let mut out = Vec::new();
        for k in 0..self.step.statements.len() {
            let stmt = self.step.statements[k].clone();
            let stmt_line = self.line[stmt.start];
            // inline declarations
            for i in stmt.clone() {
                let inline = i + 3 < stmt.end
                    && self.kind(i) == WORD
                    && (self.is(i, "DATA") || self.is(i, "FINAL") || self.is(i, "FIELD-SYMBOL"))
                    && self.kind(i + 1) == LPAREN
                    && self.kind(i + 2) == WORD
                    && self.kind(i + 3) == RPAREN
                    && (i + 1..=i + 3).all(|j| self.glued(j));
                if inline {
                    out.push(Decl {
                        name: self
                            .text(i + 2)
                            .trim_start_matches('!')
                            .to_ascii_uppercase(),
                        token: i + 2,
                        lines: self.line[i + 2]..self.line[i + 2] + 1,
                        stmt_line,
                        inline: true,
                        proc: self.proc[k],
                        extent: i..i + 4,
                    });
                }
            }
            // declaration statements
            let Some(lead_word) = self.lead[k].as_deref() else {
                continue;
            };
            if !matches!(
                lead_word,
                "DATA" | "CONSTANTS" | "STATICS" | "FIELD-SYMBOLS"
            ) {
                continue;
            }
            let Some(lead) = stmt.clone().find(|&i| self.kind(i) != PRAGMA) else {
                continue;
            };
            let mut level = 0i32;
            let mut group: Option<usize> = None;
            for e in self.elements(k, lead) {
                if self.pair(e.start, "BEGIN") {
                    if level == 0
                        && let Some(n) = (e.start + 1..e.end)
                            .filter(|&i| self.kind(i) != PRAGMA)
                            .nth(1)
                    {
                        group = Some(out.len());
                        out.push(Decl {
                            name: self.text(n).trim_start_matches('!').to_ascii_uppercase(),
                            token: n,
                            lines: self.line[e.start]..self.line[e.end - 1] + 1,
                            stmt_line,
                            inline: false,
                            proc: self.proc[k],
                            extent: e.clone(),
                        });
                    }
                    level += 1;
                } else if self.pair(e.start, "END") {
                    level -= 1;
                    if level == 0
                        && let Some(g) = group.take()
                    {
                        out[g].extent.end = e.end;
                        out[g].lines.end = self.line[e.end - 1] + 1;
                    }
                } else if level == 0 && self.kind(e.start) == WORD {
                    out.push(Decl {
                        name: self
                            .text(e.start)
                            .trim_start_matches('!')
                            .to_ascii_uppercase(),
                        token: e.start,
                        lines: self.line[e.start]..self.line[e.end - 1] + 1,
                        stmt_line,
                        inline: false,
                        proc: self.proc[k],
                        extent: e.clone(),
                    });
                }
            }
        }
        out
    }

    /// The declarations that a marker at input line `line` (from 1) belongs
    /// to: those whose first token stands on the line, or the inline ones of
    /// the statement that starts on it.
    fn decls_at(&self, line: usize) -> Vec<&Decl> {
        self.decls
            .iter()
            .filter(|d| self.line[d.token] == line || (d.inline && d.stmt_line == line))
            .collect()
    }

    /// The statements of the body of the procedure that opens at statement
    /// `opener`.
    fn body(&self, opener: usize) -> Range<usize> {
        opener + 1..self.step.block_pair(opener).unwrap_or(opener + 1)
    }

    fn body_tokens(&self, opener: usize) -> impl Iterator<Item = usize> + '_ {
        self.body(opener)
            .flat_map(move |k| self.step.statements[k].clone())
    }

    /// The procedure's name tokens after `METHOD`, `FORM` or `FUNCTION`.
    fn proc_name(&self, opener: usize) -> String {
        let s = &self.step.statements[opener];
        s.clone()
            .filter(|&i| self.kind(i) != PRAGMA && self.kind(i) != PERIOD)
            .skip(1)
            .take_while(|&i| i == s.start + 1 || self.glued(i))
            .map(|i| self.text(i).to_ascii_uppercase())
            .collect()
    }

    /// The opener of the procedure that starts last at or before input line
    /// `line` (from 1), and lies around it.
    fn proc_at(&self, line: usize) -> Option<usize> {
        let k = (0..self.step.statements.len())
            .rev()
            .find(|&k| self.line[self.step.statements[k].start] <= line && self.proc_start(k))?;
        let close = self.step.block_pair(k)?;
        (self.line[self.step.statements[close].end - 1] >= line).then_some(k)
    }

    fn proc_start(&self, k: usize) -> bool {
        self.lead[k]
            .as_deref()
            .is_some_and(|w| PROCEDURES.contains(&w))
            && matches!(
                self.step.block_role(k),
                Some(origami_abap::block_pairs::Role::Opener(_))
            )
            && self.step.block_pair(k).is_some()
    }
}

// What a token mentions --------------------------------------------------

/// Whether `text` holds `name` bounded by anything but a letter, a digit or
/// `_` (docs/REWRITES.md, "Warnings without a change", "mentions").
fn mentions(text: &str, name: &str) -> bool {
    let (t, n) = (text.as_bytes(), name.as_bytes());
    let boundary = |b: u8| !(b.is_ascii_alphanumeric() || b == b'_');
    !n.is_empty()
        && t.windows(n.len()).enumerate().any(|(i, w)| {
            w.eq_ignore_ascii_case(n)
                && (i == 0 || boundary(t[i - 1]))
                && t.get(i + n.len()).is_none_or(|&b| boundary(b))
        })
}

fn literal(kind: u16) -> bool {
    matches!(
        kind,
        CHAR_LITERAL
            | STRING_LITERAL
            | TEMPLATE_FULL
            | TEMPLATE_HEAD
            | TEMPLATE_MIDDLE
            | TEMPLATE_TAIL
    )
}

// The reasons a procedure is not analysable -------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Dynamic,
    Unrecognized,
    Macro,
}

/// The first condition of "analysable" that fails for the procedure at
/// `opener`, in the order dynamic, unrecognized, macro and the rest; `None`
/// when it is analysable. Each is read from the tokens.
fn why_not(f: &Input, text: &str, opener: usize) -> Option<Why> {
    let step = &f.step;
    let tokens = step.tokens();
    let stmt = &step.statements[opener];
    let kinds_are =
        |ks: &[u16]| stmt.len() == ks.len() && stmt.clone().zip(ks).all(|(i, &k)| f.kind(i) == k);
    let plain = match f.lead[opener].as_deref() {
        Some("METHOD") => {
            kinds_are(&[WORD, WORD, PERIOD]) || kinds_are(&[WORD, WORD, SELECTOR, WORD, PERIOD])
        }
        Some("FUNCTION") => kinds_are(&[WORD, WORD, PERIOD]),
        Some("FORM") => {
            stmt.len() >= 3 && f.is(stmt.start, "FORM") && f.kind(stmt.start + 1) == WORD
        }
        _ => false,
    };
    if !plain {
        return Some(Why::Macro);
    }
    // the statements `format` does not recognize
    let none = BTreeSet::new();
    let r = origami_abap::format(
        &SourceText::from_normalized(text),
        &LangOptions::default(),
        &none,
        &none,
        false,
    );
    let all = r
        .diagnostics
        .iter()
        .any(|d| d.code == Code::W004 || d.severity() >= origami_syntax::Severity::Error);
    let w003: BTreeSet<u32> = r
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::W003)
        .map(|d| d.start)
        .collect();
    let macros: BTreeSet<String> = (0..step.statements.len())
        .filter(|&k| f.lead[k].as_deref() == Some("DEFINE"))
        .filter_map(|k| {
            let s = &step.statements[k];
            let lead = s.clone().find(|&i| f.kind(i) != PRAGMA)?;
            (lead + 1..s.end)
                .find(|&i| f.kind(i) != PRAGMA)
                .map(|i| f.text(i).to_ascii_lowercase())
        })
        .collect();
    let mut found: Vec<Why> = Vec::new();
    if all {
        found.push(Why::Unrecognized);
    }
    for k in f.body(opener) {
        let s = &step.statements[k];
        if w003.contains(&tokens[s.start].start) || tokens[s.start].glued {
            found.push(Why::Unrecognized);
        }
        if let Some(first) = s.clone().find(|&i| f.kind(i) != PRAGMA)
            && f.kind(first) == WORD
            && macros.contains(&f.text(first).to_ascii_lowercase())
        {
            found.push(Why::Macro);
        }
        let second = f.lead[k]
            .as_ref()
            .and_then(|_| s.clone().filter(|&i| f.kind(i) != PRAGMA).nth(1));
        match f.lead[k].as_deref() {
            Some("INCLUDE") if !second.is_some_and(|i| f.is(i, "TYPE") || f.is(i, "STRUCTURE")) => {
                found.push(Why::Macro);
            }
            Some(
                "TEST-SEAM"
                | "TEST-INJECTION"
                | "ENHANCEMENT-POINT"
                | "ENHANCEMENT-SECTION"
                | "ENHANCEMENT",
            ) => found.push(Why::Macro),
            Some("ASSIGN") if s.clone().any(|i| f.is(i, "INCREMENT")) => found.push(Why::Dynamic),
            _ => {}
        }
        for i in s.clone() {
            if f.kind(i) == OPAQUE {
                found.push(Why::Macro);
            }
            if f.kind(i) == LPAREN && i + 1 < tokens.len() && f.glued(i + 1) {
                let before = i.checked_sub(1);
                let selector = before.is_some_and(|b| {
                    f.kind(b) == SELECTOR
                        || (f.kind(b) == WORD
                            && ["->", "=>", "~"].iter().any(|e| f.text(b).ends_with(e)))
                });
                if !f.glued(i) || (f.glued(i) && selector) {
                    found.push(Why::Dynamic);
                }
            }
        }
    }
    // dynamic first, then unrecognized, then the rest
    [Why::Dynamic, Why::Unrecognized, Why::Macro]
        .into_iter()
        .find(|w| found.contains(w))
}

// What a declaration is marked with --------------------------------------

/// Whether any of the tokens `ranges` is `##NEEDED` or has a `"#EC NEEDED`
/// comment attached.
fn needed(f: &Input, ranges: &[Range<usize>]) -> bool {
    let step = &f.step;
    ranges.iter().any(|r| {
        r.clone().filter(|&i| i < step.tokens().len()).any(|i| {
            (f.kind(i) == PRAGMA && f.text(i).eq_ignore_ascii_case("##NEEDED"))
                || [TriviaPosition::Leading, TriviaPosition::Trailing]
                    .into_iter()
                    .any(|p| {
                        step.comments(TokenIndex(i as u32), p).any(|c| {
                            c.text(&step.text)
                                .to_ascii_uppercase()
                                .starts_with("\"#EC NEEDED")
                        })
                    })
        })
    })
}

// ABAP Cleaner's units ---------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Unit {
    /// What matches the unit with origami's.
    key: String,
    /// The input line (from 1).
    line: usize,
    name: String,
    /// The TODO text of ABAP Cleaner (043).
    todo: String,
}

fn units_043(f: &Input, a: &[&str], b: &[&str]) -> Vec<Unit> {
    let mut out = Vec::new();
    for h in hunks(a, b) {
        for l in &b[h.b.clone()] {
            let t = l.trim();
            let Some(rest) = t.strip_prefix("\" TODO: parameter ") else {
                continue;
            };
            let name = rest.split(' ').next().unwrap_or("").to_ascii_uppercase();
            let Some(opener) = f.proc_at(h.a.start.max(1)) else {
                continue;
            };
            out.push(Unit {
                key: format!("{}.{name}", f.proc_name(opener)),
                line: f.line[f.step.statements[opener].start],
                name,
                todo: t.to_string(),
            });
        }
    }
    out
}

/// What ABAP Cleaner's UNUSED_VARIABLES does at one place.
struct Marked {
    /// The declarations deleted or commented out, and those it marks with a
    /// TODO "is never used".
    never_used: Vec<Unit>,
    /// The declarations it marks as assigned but never read, or with
    /// `##NEEDED`: the input line and whether an inline declaration stands
    /// there.
    assigned: Vec<(usize, bool)>,
}

fn units_044(f: &Input, a: &[&str], b: &[&str]) -> Marked {
    let mut m = Marked {
        never_used: Vec::new(),
        assigned: Vec::new(),
    };
    let code = |l: &str| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('*') && !t.starts_with('"')
    };
    for h in hunks(a, b) {
        let after: Vec<&str> = b[h.b.clone()].iter().copied().filter(|l| code(l)).collect();
        let after_text = after.join(" ").to_ascii_uppercase();
        // a declaration whose first token is in the lines the hunk replaced
        // and whose name does not stand in the code behind it: deleted or
        // commented out
        for d in f.decls.iter().filter(|d| !d.inline) {
            let line = f.line[d.token];
            if line > h.a.start
                && line <= h.a.end
                && !mentions(&after_text, &d.name)
                && h.a.start < h.a.end
            {
                m.never_used.push(unit_of(f, d, String::new()));
            }
        }
        for l in &b[h.b.clone()] {
            let t = l.trim();
            let todo = t.find("\" TODO: variable ").map(|at| &t[at..]);
            let Some(todo) = todo else { continue };
            // the TODO stands in front of the declaration, or at the end of
            // its line (a changed line)
            let line = h.a.start + 1;
            let at = f.decls_at(line);
            if todo.contains("is never used (ABAP") {
                if let Some(d) = at.first() {
                    m.never_used.push(unit_of(f, d, todo.to_string()));
                }
            } else {
                m.assigned.push((line, at.iter().any(|d| d.inline)));
            }
        }
        // `##NEEDED` added to a line
        if h.a.len() == 1
            && h.b.len() == 1
            && b[h.b.start].to_ascii_uppercase().contains("##NEEDED")
            && !a[h.a.start].to_ascii_uppercase().contains("##NEEDED")
        {
            let line = h.a.start + 1;
            m.assigned
                .push((line, f.decls_at(line).iter().any(|d| d.inline)));
        }
    }
    m.never_used.sort_by_key(|u| (u.key.clone(), u.line));
    m.never_used.dedup_by(|x, y| x.key == y.key);
    m
}

fn unit_of(f: &Input, d: &Decl, todo: String) -> Unit {
    let proc = d.proc.map_or(0, |p| f.line[f.step.statements[p].start]);
    Unit {
        key: format!("{proc}:{}", d.name),
        line: f.line[d.token],
        name: d.name.clone(),
        todo,
    }
}

// The keys ---------------------------------------------------------------

/// The key of a parameter that ABAP Cleaner marks and ABAP-FIX-043 does
/// not, in the order of the documented differences.
fn key_043(f: &Input, text: &str, u: &Unit) -> &'static str {
    let step = &f.step;
    let Some((method, _)) = u.key.split_once('.') else {
        return UNEXPLAINED;
    };
    // the implementation: the procedure on the unit's line
    let Some(opener) = f.proc_at(u.line) else {
        return UNEXPLAINED;
    };
    if f.proc_name(opener) != method {
        return UNEXPLAINED;
    }
    let body: Vec<usize> = f.body_tokens(opener).collect();
    let hits = |lit: bool| {
        body.iter().any(|&i| {
            mentions(f.text(i), &u.name) && f.kind(i) != PRAGMA && literal(f.kind(i)) == lit
        })
    };
    // literal: the name stands only in literals or templates
    if hits(true) && !hits(false) {
        return "literal";
    }
    if hits(false) {
        return if u.todo.contains("never cleared or assigned") {
            "not-assigned"
        } else {
            "mentioned"
        };
    }
    // an empty body
    let empty = !f.body(opener).any(|k| {
        let s = &step.statements[k];
        s.clone()
            .any(|i| !matches!(f.kind(i), PERIOD | COLON | COMMA | PRAGMA))
            && !f.lead[k].as_deref().is_some_and(|w| {
                matches!(
                    w,
                    "DATA"
                        | "TYPES"
                        | "CONSTANTS"
                        | "STATICS"
                        | "FIELD-SYMBOLS"
                        | "ASSERT"
                        | "BREAK-POINT"
                        | "LOG-POINT"
                )
            })
    });
    if empty {
        return "empty";
    }
    match why_not(f, text, opener) {
        Some(Why::Dynamic) => return "dynamic",
        Some(Why::Unrecognized) => return "unrecognized",
        Some(Why::Macro) => return "macro",
        None => {}
    }
    // the declaration of the method in the file
    let m = method.rsplit('~').next().unwrap_or(method);
    if method.contains('~') {
        return "interface-method";
    }
    let defs: Vec<Range<usize>> = (0..step.statements.len())
        .filter(|&k| matches!(f.lead[k].as_deref(), Some("METHODS" | "CLASS-METHODS")))
        .flat_map(|k| {
            let s = step.statements[k].clone();
            let lead = s.clone().find(|&i| f.kind(i) != PRAGMA)?;
            Some(
                f.elements(k, lead)
                    .into_iter()
                    .filter(|e| {
                        f.kind(e.start) == WORD
                            && f.text(e.start)
                                .trim_start_matches('!')
                                .eq_ignore_ascii_case(m)
                    })
                    .map(|e| (k, e))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .map(|(k, e)| {
            // the element and what every element of its statement shares
            let s = step.statements[k].clone();
            s.start..e.end + 1
        })
        .collect();
    let type_like = |i: usize| f.is(i, "TYPE") || f.is(i, "LIKE");
    for d in &defs {
        let words: Vec<usize> = d.clone().filter(|&i| f.kind(i) != PRAGMA).collect();
        if words.windows(2).any(|w| type_like(w[0]) && type_like(w[1])) {
            return "type-named";
        }
    }
    if defs.iter().any(|d| needed(f, std::slice::from_ref(d))) {
        return "needed";
    }
    UNEXPLAINED
}

/// The key of a declaration that ABAP Cleaner deletes, comments out or marks
/// as never used and ABAP-FIX-044 does not report.
fn key_044(f: &Input, text: &str, u: &Unit) -> &'static str {
    let Some(d) = f
        .decls
        .iter()
        .find(|d| f.line[d.token] == u.line && d.name == u.name && !d.inline)
    else {
        return UNEXPLAINED;
    };
    let Some(opener) = d.proc else {
        return "event-block";
    };
    if why_not(f, text, opener).is_some() {
        return "not-analysable";
    }
    let body: Vec<usize> = f.body_tokens(opener).collect();
    let others = |lit: bool| {
        body.iter().any(|&i| {
            !d.extent.contains(&i) && mentions(f.text(i), &d.name) && literal(f.kind(i)) == lit
        })
    };
    if others(true) && !others(false) {
        return "literal";
    }
    // another entry of the procedure has the name: a declaration of data or
    // a type
    let types = f.body(opener).any(|k| {
        f.lead[k].as_deref() == Some("TYPES")
            && f.step.statements[k]
                .clone()
                .find(|&i| f.kind(i) != PRAGMA)
                .is_some_and(|lead| {
                    f.elements(k, lead).iter().any(|e| {
                        f.kind(e.start) == WORD
                            && f.text(e.start)
                                .trim_start_matches('!')
                                .eq_ignore_ascii_case(&d.name)
                    })
                })
    });
    let data = f
        .decls
        .iter()
        .any(|x| x.token != d.token && x.proc == d.proc && x.name == d.name);
    if types || data {
        return "shared-name";
    }
    // a word of the body mentions the name, as a component, a formal
    // parameter, a keyword or in a name that holds it (`<name>`)
    if others(false) {
        return "mentioned";
    }
    UNEXPLAINED
}

// The comparison ---------------------------------------------------------

pub(crate) fn compare(id: &'static str, input: &Path, cleaner: &Path) -> Out {
    let mut r = Out::default();
    let bytes = std::fs::read(input).expect("corpus file");
    let text = String::from_utf8_lossy(&bytes);
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .replace("\r\n", "\n");
    let hint = LanguageHint::Path(input.to_string_lossy().into_owned());
    let rule = origami_fix::warning_rule(id).expect("registered warning rule");
    let f = fix_set(
        &bytes,
        &hint,
        &Options::default(),
        &FixSet {
            rules: &[],
            cds: &[],
            warnings: &[rule],
            release: crate::fix_oracle::RELEASE,
        },
    );
    let Ok(cleaned) = std::fs::read(cleaner) else {
        r.skipped = Some("ABAP Cleaner");
        return r;
    };
    let cleaned = String::from_utf8_lossy(&cleaned);
    let cleaned = cleaned
        .strip_prefix('\u{feff}')
        .unwrap_or(&cleaned)
        .replace("\r\n", "\n");
    r.cleaner_changed = norm(&cleaned) != norm(&text);
    if f.result.output.is_none() {
        r.skipped = Some("origami");
        return r;
    }
    let Some(input) = Input::new(&text) else {
        r.skipped = Some("origami");
        return r;
    };
    // origami's units
    let mut mine: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for d in &f.result.diagnostics {
        if d.code != Code::W006 && d.code != Code::W007 {
            continue;
        }
        let parts: Vec<&str> = d.message.split('`').collect();
        let line = d.range.start.line as usize;
        let key = if id == "ABAP-FIX-043" {
            format!(
                "{}.{}",
                parts.get(3).copied().unwrap_or(""),
                parts.get(1).copied().unwrap_or("")
            )
        } else {
            let name = parts.get(1).copied().unwrap_or("").to_string();
            let proc = input
                .decls
                .iter()
                .find(|x| input.line[x.token] == line && x.name == name && !x.inline)
                .and_then(|x| x.proc)
                .map_or(0, |p| input.line[input.step.statements[p].start]);
            format!("{proc}:{name}")
        };
        mine.insert(key, (line, d.message.clone()));
    }
    r.origami_changed = !mine.is_empty();
    // ABAP Cleaner's units
    let a: Vec<&str> = text.lines().collect();
    let b: Vec<&str> = cleaned.lines().collect();
    let (theirs, assigned): (Vec<Unit>, Vec<(usize, bool)>) = if id == "ABAP-FIX-043" {
        (units_043(&input, &a, &b), Vec::new())
    } else {
        let m = units_044(&input, &a, &b);
        (m.never_used, m.assigned)
    };
    let line_text = |line: usize| {
        a.get(line.wrapping_sub(1))
            .copied()
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut same = 0;
    let mut cleaner_units = 0;
    let mut seen = BTreeSet::new();
    for u in &theirs {
        if !seen.insert(u.key.clone()) {
            continue;
        }
        cleaner_units += 1;
        if mine.contains_key(&u.key) {
            same += 1;
            continue;
        }
        let key = if id == "ABAP-FIX-043" {
            key_043(&input, &text, u)
        } else {
            key_044(&input, &text, u)
        };
        r.diffs.push((
            key,
            u.line,
            line_text(u.line),
            String::new(),
            u.todo.clone(),
        ));
    }
    for (line, inline) in &assigned {
        cleaner_units += 1;
        let key = if *inline { "inline" } else { "assigned" };
        r.diffs.push((
            key,
            *line,
            line_text(*line),
            String::new(),
            "TODO: assigned but never used, or ##NEEDED".into(),
        ));
    }
    for (k, (line, message)) in &mine {
        if !seen.contains(k) {
            r.diffs.push((
                UNEXPLAINED,
                *line,
                line_text(*line),
                message.clone(),
                String::new(),
            ));
        }
    }
    r.units = (cleaner_units, mine.len(), same);
    r.identical = r.diffs.is_empty();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_diff_finds_inserted_deleted_and_changed_lines() {
        let a = ["a", "b", "c", "d", "e", "f"];
        let b = ["a", "X", "b", "c", "e", "f2", "f3", "x"];
        let h = hunks(&a, &b);
        assert_eq!(
            h.iter()
                .map(|h| (h.a.clone(), h.b.clone()))
                .collect::<Vec<_>>(),
            [(1..1, 1..2), (3..6, 4..8)]
        );
        assert_eq!(hunks(&a, &a), []);
    }

    fn class(def: &str, body: &str) -> String {
        format!(
            "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS c IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn unit(name: &str, line: usize, todo: &str) -> Unit {
        Unit {
            key: format!("M.{name}"),
            line,
            name: name.into(),
            todo: todo.into(),
        }
    }

    #[test]
    fn the_keys_of_043_are_read_from_the_tokens() {
        let def = "METHODS m IMPORTING iv_a TYPE i.";
        let key = |def: &str, body: &str, todo: &str| {
            let text = class(def, body);
            let f = Input::new(&text).unwrap();
            key_043(&f, &text, &unit("IV_A", 6, todo))
        };
        assert_eq!(key(def, "    WRITE '@KERNEL iv_a'.\n", ""), "literal");
        assert_eq!(key(def, "    x = |{ iv_a }|.\n", ""), "mentioned");
        assert_eq!(
            key(
                "METHODS m EXPORTING iv_a TYPE i.",
                "    x = iv_a.\n",
                "TODO: parameter IV_A is never cleared or assigned"
            ),
            "not-assigned"
        );
        assert_eq!(key(def, "    ...\n", ""), "empty");
        assert_eq!(key(def, "    ASSIGN (n) TO <f>.\n", ""), "dynamic");
        assert_eq!(key(def, "    x = 1.\n", ""), UNEXPLAINED);
        assert_eq!(
            key(
                "METHODS m IMPORTING type TYPE string iv_a TYPE i.",
                "    x = 1.\n",
                ""
            ),
            "type-named"
        );
        assert_eq!(
            key(
                "METHODS m IMPORTING iv_a TYPE i ##NEEDED.",
                "    x = 1.\n",
                ""
            ),
            "needed"
        );
    }

    #[test]
    fn the_keys_of_044_are_read_from_the_tokens() {
        let key = |src: &str, name: &str, line: usize| {
            let f = Input::new(src).unwrap();
            key_044(
                &f,
                src,
                &Unit {
                    key: String::new(),
                    line,
                    name: name.into(),
                    todo: String::new(),
                },
            )
        };
        let form = |body: &str| format!("FORM f.\n{body}ENDFORM.\n");
        assert_eq!(
            key(&form("  DATA lv_a TYPE i.\n  WRITE 'lv_a'.\n"), "LV_A", 2),
            "literal"
        );
        assert_eq!(
            key(
                &form("  DATA lv_a TYPE i.\n  ASSIGN (n) TO <f>.\n"),
                "LV_A",
                2
            ),
            "not-analysable"
        );
        assert_eq!(
            key(
                &form("  DATA lv_a TYPE i.\n  TYPES lv_a TYPE i.\n"),
                "LV_A",
                2
            ),
            "shared-name"
        );
        assert_eq!(
            key(&form("  DATA lv_a TYPE i.\n  WRITE <lv_a>.\n"), "LV_A", 2),
            "mentioned"
        );
        assert_eq!(
            key(
                "DATA gv_a TYPE i.\nSTART-OF-SELECTION.\n  WRITE 1.\n",
                "GV_A",
                1
            ),
            "event-block"
        );
    }
}
