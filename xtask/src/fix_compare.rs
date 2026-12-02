//! `fix-compare [work-dir]`: origami's rewrite rules against ABAP Cleaner on
//! every ABAP file of the corpus (ADR 0001, "How a rewrite is proven", item
//! 3). Local only: CI has no ABAP Cleaner.
//!
//! For each rule, ABAP Cleaner runs with only the corresponding rule active
//! and its default options (`Compare rule`, scripts/abap-cleaner-compare),
//! and origami's `fix` with only that rule. ABAP Cleaner's output is then
//! formatted by origami as well, so that both outputs went through the same
//! formatter, and the two are compared modulo layout: whitespace removed,
//! letters upper case, as `rules.tsv` counts. A file that differs is split
//! into statements (origami's structural pass, each statement with the
//! comments in front of it), and every statement that differs is assigned
//! to one of the differences docs/REWRITES.md documents for that rule, or
//! to "unexplained".
//!
//! A file counts as changed by ABAP Cleaner when its output differs from
//! the input modulo layout, and as changed by origami when `fix` reports a
//! rewrite. A file one of the tools gives no output for (ABAP Cleaner: a
//! parse or check error) is counted, not compared.
//!
//! Writes `scripts/abap-cleaner-compare/fix-compare.tsv` (counts per rule)
//! and `fix-compare-statements.tsv` (every differing statement with its
//! file, input line, the input and both outputs). Fails when a statement is
//! unexplained. Needs `ABAP_CLEANER_PLUGINS` as `bench-compare` does;
//! ABAP Cleaner's outputs go to `work-dir` (default `target/fix-compare`).

use crate::bench_matrix::compile_abap_cleaner_bench;
use crate::corpus::{files, manifest};
use crate::fix_classify::{Ctx, File, classify, split_into};
use crate::{parallel, root};
use origami_abap::structure::keyword_position;
use origami_core::{LanguageHint, Options, fix, format};
use origami_fix::Step;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

/// origami's rule, ABAP Cleaner's rule, and the keys of the differences
/// docs/REWRITES.md documents for the rule ("Differences from ABAP Cleaner").
const RULES: &[(&str, &str, &[&str])] = &[
    (
        "ABAP-FIX-001",
        "COMPARISON_OPERATOR",
        &[
            "bool-eq",
            "reserved-name",
            "glued-or-sign",
            "read-key",
            "macro-body",
            "obsolete-in-class",
        ],
    ),
    (
        "ABAP-FIX-002",
        "NOT_IS",
        &["not-case", "realign", "reserved-name", "macro-body"],
    ),
    (
        "ABAP-FIX-003",
        "CHAIN_OF_ONE",
        &[
            "colon-comment",
            "pragma-colon",
            "glued-bracket",
            "structure-statement",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-004",
        "MOVE_TO",
        &[
            "chain",
            "exact",
            "comment",
            "offset-target",
            "to-name",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-005",
        "ADD_TO_ETC",
        &[
            "chain",
            "expression-operand",
            "comment",
            "pragma",
            "offset-target",
            "release-unset",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-006",
        "CALCULATION_ASSIGNMENT",
        &[
            "additive-rest",
            "single-operand",
            "bracket-operand",
            "operand-at-end",
            "reserved-name",
            "higher-priority",
            "macro-body",
            "hash-constructor",
            "sign-first",
            "comment",
            "pragma",
            "offset-target",
            "realign",
        ],
    ),
    (
        "ABAP-FIX-007",
        "NEEDLESS_PARENTHESES",
        &[
            "bool-eq",
            "not-logical",
            "nested",
            "comment",
            "realign",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-008",
        "EXPORTING_KEYWORD",
        &["pragma", "out-of-scope", "realign", "macro-body"],
    ),
    (
        "ABAP-FIX-009",
        "ESCAPE_CHAR_FOR_PARAMS",
        &["add-escape", "plain-name", "comment", "realign"],
    ),
    (
        "ABAP-FIX-010",
        "CREATE_OBJECT",
        &[
            "not-local",
            "loop-or-try",
            "used-before",
            "dynamic-assign",
            "chain",
            "pragma",
            "comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-011",
        "RAISE_TYPE",
        &["comment", "chain", "macro-body"],
    ),
    (
        "ABAP-FIX-012",
        "CALL_METHOD",
        &[
            "exporting",
            "parameter-table",
            "keyword-name",
            "comment",
            "chain",
            "macro-body",
            "comment-before-period",
        ],
    ),
    (
        "ABAP-FIX-013",
        "RECEIVING_KEYWORD",
        &[
            "not-local",
            "in-try",
            "field-symbol",
            "receiver",
            "receiver-in-args",
            "comment",
            "pragma",
            "macro-body",
            "comment-moved",
        ],
    ),
    (
        "ABAP-FIX-014",
        "DESCRIBE_TABLE",
        &[
            "sy-fields",
            "lines-shadow",
            "include",
            "pragma",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-015",
        "IMPLICIT_TYPE",
        &["leading-zero", "comment", "pragma", "realign", "macro-body"],
    ),
    (
        "ABAP-FIX-016",
        "CLASS_DEFINITION",
        &["pragma", "comment", "realign", "macro-body"],
    ),
    (
        "ABAP-FIX-017",
        "ASSERT_PARAMETER_ORDER",
        &[
            "side-effect",
            "own-class",
            "comment",
            "pragma",
            "realign",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-018",
        "ASSERT_EQUALS_BOOLEAN",
        &[
            "act-expression",
            "act-generic",
            "act-literal",
            "act-system-field",
            "parameter",
            "comment",
            "local-class",
            "abap-constant",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-019",
        "ASSERT_EQUALS_SUBRC",
        &[
            "exp-not-number",
            "side-effect",
            "parameter",
            "exporting",
            "comment",
            "local-class",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-020",
        "STRING_TEMPLATE",
        &[
            "text-only",
            "call",
            "long",
            "multi-line",
            "can-fail",
            "comment",
            "embedded",
            "out-of-scope",
            "control-char",
            "empty-literal",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-021",
        "VALUE_STATEMENT",
        &[
            "call",
            "expression-value",
            "comment",
            "for",
            "row-comment",
            "realign",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-022",
        "EMPTY_COMMAND",
        &["comment", "glued", "macro-body"],
    ),
    (
        "ABAP-FIX-023",
        "EMPTY_SECTIONS",
        &["include-warning", "macro-body"],
    ),
    (
        "ABAP-FIX-024",
        "NEEDLESS_CLEAR",
        &["end-of-procedure", "assert-before", "comment", "macro-body"],
    ),
    (
        "ABAP-FIX-025",
        "DECLARATION_CHAIN",
        &[
            "structure",
            "complex",
            "pragma",
            "colon-comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-026",
        "EQUALS_SIGN_CHAIN",
        &["comment", "pragma", "macro-body"],
    ),
    (
        "ABAP-FIX-027",
        "CHECK_IN_LOOP",
        &[
            "abap-bool",
            "de-morgan",
            "byte",
            "chain",
            "cleanup",
            "with-loop",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-028",
        "CHECK_OUTSIDE_LOOP",
        &[
            "abap-bool",
            "de-morgan",
            "byte",
            "chain",
            "cleanup",
            "macro-body",
            "define",
            "with-loop",
        ],
    ),
    (
        "ABAP-FIX-029",
        "EXIT_OUTSIDE_LOOP",
        &["event-block", "cleanup", "define", "macro-body"],
    ),
    (
        "ABAP-FIX-030",
        "IF_BLOCK_AT_LOOP_END",
        &[
            "line-count",
            "abap-bool",
            "de-morgan",
            "byte",
            "comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-031",
        "IF_BLOCK_AT_METHOD_END",
        &[
            "line-count",
            "abap-bool",
            "de-morgan",
            "byte",
            "comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-032",
        "COMMENT_TYPE",
        &["code-like", "generated", "in-statement", "text-heuristic"],
    ),
    ("ABAP-FIX-033", "END_OF_COMMENT", &["far", "fuzzy"]),
    (
        "ABAP-FIX-034",
        "PSEUDO_COMMENT",
        &[
            "mid-statement",
            "several-blanks",
            "comment-line",
            "cleaner-only-id",
            "system-only-id",
        ],
    ),
    (
        "ABAP-FIX-038",
        "CAMEL_CASE_NAME",
        &[
            "head-field",
            "short",
            "view-not-sure",
            "deviation",
            "comment",
            "no-context",
            "custom-names",
        ],
    ),
    (
        "ABAP-FIX-039",
        "TYPO",
        &[
            "code-like",
            "british",
            "literal-todo",
            "message-todo",
            "abap-doc",
            "not-english",
        ],
    ),
    (
        "ABAP-FIX-040",
        "CONDENSE",
        &[
            "inheriting",
            "type-unknown",
            "field-symbol",
            "inline",
            "chain",
            "comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-041",
        "TRANSLATE",
        &[
            "chain",
            "inheriting",
            "type-unknown",
            "field-symbol",
            "inline",
            "duplicate-from",
            "blank-from",
            "comment",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-042",
        "SELF_REFERENCE_ME",
        &[
            "signature",
            "opener-pragma",
            "where",
            "not-closed",
            "definition-load",
            "expression-name",
            "macro-body",
        ],
    ),
    (
        "ABAP-FIX-043",
        "UNUSED_PARAMETERS",
        &[
            "literal",
            "mentioned",
            "not-assigned",
            "empty",
            "dynamic",
            "unrecognized",
            "macro",
            "type-named",
            "needed",
            "interface-method",
        ],
    ),
    (
        "ABAP-FIX-044",
        "UNUSED_VARIABLES",
        &[
            "assigned",
            "inline",
            "not-analysable",
            "literal",
            "shared-name",
            "mentioned",
            "event-block",
        ],
    ),
];

/// The comparison operators among the reserved words.
const COMPARISON: &[&str] = &[
    "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE",
];

pub(crate) const UNEXPLAINED: &str = "unexplained";

/// The reserved words of docs/REWRITES.md ("Terms").
pub(crate) const RESERVED: &[&str] = &[
    "=",
    "<>",
    "<",
    ">",
    "<=",
    ">=",
    "><",
    "=<",
    "=>",
    "EQ",
    "NE",
    "LT",
    "GT",
    "LE",
    "GE",
    "?=",
    "+=",
    "-=",
    "*=",
    "/=",
    "&&=",
    "+",
    "-",
    "*",
    "/",
    "**",
    "DIV",
    "MOD",
    "&&",
    "&",
    "BIT-AND",
    "BIT-OR",
    "BIT-XOR",
    "BIT-NOT",
    "AND",
    "OR",
    "EQUIV",
    "NOT",
    "IS",
    "IN",
    "BETWEEN",
    "LIKE",
    "ESCAPE",
    "EXISTS",
    "CASE",
    "IF",
    "ELSEIF",
    "WHILE",
    "CHECK",
    "ASSERT",
    "CONDITION",
    "UNTIL",
    "WHERE",
    "ON",
    "HAVING",
    "WHEN",
    "THEN",
    "ELSE",
    "NEXT",
    "FOR",
    "LET",
    "VARY",
    "UP",
    "GROUP",
    "ORDER",
    "INTO",
    "APPENDING",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "INNER",
    "LEFT",
    "RIGHT",
    "CROSS",
    "JOIN",
    "FIELDS",
    "OFFSET",
    "BYPASSING",
    "CONNECTION",
    "PACKAGE",
    "%_HINTS",
];

/// ABAP-FIX-001's table: the symbol for an operator word or obsolete form.
fn symbol(op: &str) -> Option<&'static str> {
    Some(match op {
        "EQ" => "=",
        "NE" | "><" => "<>",
        "LT" => "<",
        "GT" => ">",
        "LE" | "=<" => "<=",
        "GE" | "=>" => ">=",
        _ => return None,
    })
}

/// The normalization of `Compare.norm`: no whitespace, upper case.
pub(crate) fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
        .flat_map(char::to_uppercase)
        .collect()
}

fn text(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    s.strip_prefix('\u{feff}')
        .unwrap_or(&s)
        .replace("\r\n", "\n")
}

/// One statement: its line, its text with the comments and blanks in front
/// of it, its tokens (upper case, glued flag) and their kinds, whether each
/// token has a comment in front of it or behind it, its comments
/// (normalized) and its lead word.
#[derive(Clone)]
pub(crate) struct Stmt {
    pub(crate) line: usize,
    pub(crate) text: String,
    pub(crate) tokens: Vec<(String, bool)>,
    pub(crate) kinds: Vec<u16>,
    pub(crate) leading: Vec<bool>,
    pub(crate) trailing: Vec<bool>,
    /// The line of each token in its source, from 0.
    pub(crate) lines: Vec<usize>,
    pub(crate) comments: Vec<String>,
    /// The first token, upper case, when it is a `WORD` in keyword position.
    pub(crate) lead: Option<String>,
}

impl Stmt {
    /// A statement that holds nothing: what an input statement became when it
    /// was removed.
    pub(crate) fn empty(line: usize) -> Stmt {
        Stmt {
            line,
            text: String::new(),
            tokens: Vec::new(),
            kinds: Vec::new(),
            leading: Vec::new(),
            trailing: Vec::new(),
            lines: Vec::new(),
            comments: Vec::new(),
            lead: None,
        }
    }

    /// Whether the two statements have the same token texts.
    pub(crate) fn same_tokens(&self, other: &Stmt) -> bool {
        self.tokens
            .iter()
            .map(|t| &t.0)
            .eq(other.tokens.iter().map(|t| &t.0))
    }

    /// The statement made of the tokens `idx` of this one.
    pub(crate) fn slice(&self, idx: &[usize]) -> Stmt {
        Stmt {
            line: self.line,
            text: String::new(),
            tokens: idx.iter().map(|&k| self.tokens[k].clone()).collect(),
            kinds: idx.iter().map(|&k| self.kinds[k]).collect(),
            lines: idx.iter().map(|&k| self.lines[k]).collect(),
            leading: idx.iter().map(|&k| self.leading[k]).collect(),
            trailing: idx.iter().map(|&k| self.trailing[k]).collect(),
            comments: Vec::new(),
            lead: None,
        }
    }

    /// The statements `group` as one: ABAP Cleaner's statements for one
    /// statement of the input.
    pub(crate) fn merge(group: &[Stmt]) -> Stmt {
        let mut m = group[0].clone();
        for g in &group[1..] {
            m.text.push_str(&g.text);
            m.tokens.extend(g.tokens.iter().cloned());
            m.kinds.extend(&g.kinds);
            m.lines.extend(&g.lines);
            m.leading.extend(&g.leading);
            m.trailing.extend(&g.trailing);
            m.comments.extend(g.comments.iter().cloned());
        }
        m
    }
}

pub(crate) fn statements(text: &str) -> Option<Vec<Stmt>> {
    let step = Step::new(text.to_string()).ok()?;
    let mut line_of: Vec<usize> = Vec::with_capacity(step.tokens().len());
    let (mut line, mut from) = (0, 0);
    for t in step.tokens() {
        line += text[from..t.start as usize].matches('\n').count();
        from = t.start as usize;
        line_of.push(line);
    }
    let mut out: Vec<Stmt> = Vec::new();
    let mut prev = 0;
    let has = |i: usize, position| {
        step.comments(TokenIndex(i as u32), position)
            .next()
            .is_some()
    };
    for r in &step.statements {
        let toks = &step.tokens()[r.clone()];
        let end = toks.last()?.end as usize;
        let lead = (toks[0].kind == origami_abap::kinds::WORD
            && keyword_position(text, step.tokens(), r.start, r.end - 1))
        .then(|| toks[0].text(text).to_uppercase());
        out.push(Stmt {
            line: text[..toks[0].start as usize].matches('\n').count() + 1,
            text: text[prev..end].to_string(),
            tokens: toks
                .iter()
                .map(|t| (t.text(text).to_uppercase(), t.glued))
                .collect(),
            kinds: toks.iter().map(|t| t.kind).collect(),
            lines: r.clone().map(|i| line_of[i]).collect(),
            leading: r.clone().map(|i| has(i, TriviaPosition::Leading)).collect(),
            trailing: r
                .clone()
                .map(|i| has(i, TriviaPosition::Trailing))
                .collect(),
            comments: Vec::new(),
            lead,
        });
        prev = end;
    }
    for c in step.stream.trivia.iter().filter(|t| t.is_comment()) {
        if let Some(s) = step.statement_of(c.anchor) {
            out[s].comments.push(norm(c.text(text)));
        }
    }
    Some(out)
}

/// For ABAP-FIX-001: whether token `j` stands in `xsdbool( … )`,
/// `boolc( … )` or the `WHERE ( … )` of a `FOR` iteration, through plain
/// brackets only.
fn in_bool_bracket(t: &[(String, bool)], j: usize) -> bool {
    let mut depth = 0;
    for k in (0..j).rev() {
        match t[k].0.as_str() {
            ")" | "]" => depth += 1,
            "(" | "[" if depth > 0 => depth -= 1,
            "(" if k > 0 => {
                let before = t[k - 1].0.as_str();
                if t[k].1 && matches!(before, "XSDBOOL" | "BOOLC") {
                    return true;
                }
                if before == "WHERE" && t[..k].iter().any(|x| x.0 == "FOR") {
                    return true;
                }
                if t[k].1 {
                    return false;
                }
            }
            "(" | "[" => return false,
            _ => {}
        }
    }
    false
}

/// The neighbour of token `j` in direction `step`, pragmas skipped.
fn neighbour(t: &[(String, bool)], j: usize, step: isize) -> Option<&str> {
    let mut k = j as isize + step;
    while let Some(x) = usize::try_from(k).ok().and_then(|k| t.get(k)) {
        if !x.0.starts_with("##") {
            return Some(&x.0);
        }
        k += step;
    }
    None
}

/// ABAP-FIX-001: the key of one statement that differs.
fn classify_001(o: &Stmt, c: &Stmt) -> &'static str {
    if o.tokens.len() != c.tokens.len() || o.comments != c.comments {
        return UNEXPLAINED;
    }
    let mut key = None;
    for j in 0..o.tokens.len() {
        let (x, y) = (&o.tokens[j].0, &c.tokens[j].0);
        if x == y {
            continue;
        }
        let k = if x == "=" && y == "EQ" && in_bool_bracket(&o.tokens, j) {
            "bool-eq"
        } else if symbol(x) == Some(y.as_str()) {
            let reserved = |w: Option<&str>| w.is_some_and(|w| RESERVED.contains(&w));
            if reserved(neighbour(&o.tokens, j, -1)) || reserved(neighbour(&o.tokens, j, 1)) {
                "reserved-name"
            } else if o.tokens[j].1
                || o.tokens
                    .get(j + 1)
                    .is_some_and(|t| t.1 || t.0 == "-" || t.0 == "+")
            {
                "glued-or-sign"
            } else if o.tokens[0].0 == "READ" {
                "read-key"
            } else {
                UNEXPLAINED
            }
        } else if matches!(y.as_str(), "><" | "=<" | "=>") && symbol(y) == Some(x.as_str()) {
            "obsolete-in-class"
        } else {
            UNEXPLAINED
        };
        if key.is_some_and(|key| key != k) || k == UNEXPLAINED {
            return UNEXPLAINED;
        }
        key = Some(k);
    }
    key.unwrap_or(UNEXPLAINED)
}

/// Whether `c` is `o` with some `NOT … IS` turned into `… IS NOT`
/// (ABAP-FIX-002's change, made in `c` only): the index of the `IS` of each
/// such place, or `None`.
fn not_moves<S: AsRef<str>>(o: &[S], c: &[S]) -> Option<Vec<usize>> {
    let o: Vec<&str> = o.iter().map(AsRef::as_ref).collect();
    let c: Vec<&str> = c.iter().map(AsRef::as_ref).collect();
    if o.len() != c.len() {
        return None;
    }
    let mut moved = Vec::new();
    let mut i = 0;
    while i < o.len() {
        if o[i] == c[i] {
            i += 1;
            continue;
        }
        let m = (i + 1..o.len()).find(|&m| o[m] == "IS")?;
        if o[i] != "NOT" || c[i..m] != o[i + 1..=m] || c[m] != "NOT" {
            return None;
        }
        moved.push(m);
        i = m + 1;
    }
    (!moved.is_empty()).then_some(moved)
}

/// ABAP-FIX-002: the key of one statement that differs.
fn classify_002(o: &Stmt, c: &Stmt) -> &'static str {
    let texts = |s: &Stmt| s.tokens.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    let t = texts(o);
    let Some(moved) = not_moves(&t, &texts(c)) else {
        return UNEXPLAINED;
    };
    if o.comments != c.comments {
        return UNEXPLAINED;
    }
    // ABAP Cleaner moved a `NOT` that origami left. A reserved word used as
    // an operand (before `IS` or a comparison operator, after a logical
    // word, a bracket or an opener), in front of the first such `IS`, ends
    // origami's region there.
    let operand = |k: usize| {
        let w = t[k].as_str();
        k > 0
            && w.chars().any(|ch| ch.is_ascii_alphabetic())
            && RESERVED.contains(&w)
            && t.get(k + 1)
                .is_some_and(|n| n == "IS" || COMPARISON.contains(&n.as_str()))
            && matches!(
                t[k - 1].as_str(),
                "NOT"
                    | "AND"
                    | "OR"
                    | "EQUIV"
                    | "("
                    | "WHERE"
                    | "IF"
                    | "ELSEIF"
                    | "WHILE"
                    | "CHECK"
                    | "ASSERT"
                    | "WHEN"
                    | "ON"
                    | "HAVING"
                    | "UNTIL"
            )
    };
    if (0..moved[0]).any(operand) {
        "reserved-name"
    } else {
        UNEXPLAINED
    }
}

/// Whether statement `k` is a macro body: the verbatim token after
/// `DEFINE name.`, which starts the statement of `END-OF-DEFINITION`.
fn macro_body(s: &[Stmt], k: usize) -> bool {
    let t = &s[k].tokens;
    k > 0
        && s[k - 1].tokens.first().is_some_and(|d| d.0 == "DEFINE")
        && t.len() >= 2
        && t[t.len() - 2].0 == "END-OF-DEFINITION"
}

/// How often the word `w` stands in `words`.
fn words(words: &[&str], w: &str) -> usize {
    words.iter().filter(|x| **x == w).count()
}

/// How often the word `second` follows the word `first` in `words`.
fn pairs(words: &[&str], first: &str, second: &str) -> usize {
    words
        .windows(2)
        .filter(|p| p[0] == first && p[1] == second)
        .count()
}

/// A statement that differs in a macro body: only the body differs, and
/// only by the change of rule `id`, which ABAP Cleaner made and origami, by
/// F.5, did not.
fn classify_macro(id: &str, o: &Stmt, c: &Stmt) -> &'static str {
    if o.tokens.len() != c.tokens.len()
        || o.comments != c.comments
        || o.tokens[1..] != c.tokens[1..]
    {
        return UNEXPLAINED;
    }
    let (x, y) = (&o.tokens[0].0, &c.tokens[0].0);
    let a: Vec<&str> = x.split_whitespace().collect();
    let b: Vec<&str> = y.split_whitespace().collect();
    let changed = match id {
        "ABAP-FIX-001" => {
            a.len() == b.len()
                && a.iter()
                    .zip(&b)
                    .all(|(p, q)| p == q || symbol(p) == Some(q))
        }
        "ABAP-FIX-002" => not_moves(&a, &b).is_some(),
        // the body, rewritten as a source of its own, is what ABAP Cleaner wrote
        "ABAP-FIX-004" | "ABAP-FIX-005" | "ABAP-FIX-007" | "ABAP-FIX-008" | "ABAP-FIX-009"
        | "ABAP-FIX-022" | "ABAP-FIX-025" | "ABAP-FIX-026" => {
            x != y
                && origami_fix::rule(id)
                    .and_then(|r| origami_fix::rewrite(x, &[r], crate::fix_oracle::RELEASE).text)
                    .is_some_and(|t| norm(&t) == norm(y))
        }
        // the change of the rule, in the words of the body: what the rule
        // removes is less, what it writes is more
        "ABAP-FIX-006" => {
            let calc = |w: &[&str]| {
                w.iter()
                    .filter(|t| matches!(**t, "+=" | "-=" | "*=" | "/="))
                    .count()
            };
            calc(&b) > calc(&a)
        }
        "ABAP-FIX-010" => {
            pairs(&a, "CREATE", "OBJECT") > pairs(&b, "CREATE", "OBJECT")
                && words(&b, "NEW") > words(&a, "NEW")
        }
        "ABAP-FIX-011" => {
            let typed = |w: &[&str]| pairs(w, "EXCEPTION", "TYPE") + pairs(w, "SHORTDUMP", "TYPE");
            typed(&a) > typed(&b) && words(&b, "NEW") > words(&a, "NEW")
        }
        "ABAP-FIX-012" => pairs(&a, "CALL", "METHOD") > pairs(&b, "CALL", "METHOD"),
        "ABAP-FIX-013" => words(&a, "RECEIVING") > words(&b, "RECEIVING"),
        "ABAP-FIX-014" => {
            pairs(&a, "DESCRIBE", "TABLE") > pairs(&b, "DESCRIBE", "TABLE") && y.contains("LINES(")
        }
        "ABAP-FIX-040" => words(&a, "CONDENSE") > words(&b, "CONDENSE") && y.contains("CONDENSE("),
        "ABAP-FIX-041" => {
            words(&a, "TRANSLATE") > words(&b, "TRANSLATE")
                && (y.contains("TO_UPPER(") || y.contains("TO_LOWER(") || y.contains("TRANSLATE("))
        }
        "ABAP-FIX-042" => x.matches("ME->").count() > y.matches("ME->").count(),
        "ABAP-FIX-016" | "ABAP-FIX-017" => {
            // the same words in another order
            let bare = |w: &[&str]| -> Vec<String> {
                w.iter()
                    .map(|t| t.trim_end_matches('.').to_string())
                    .collect()
            };
            let (mut x, mut z) = (bare(&a), bare(&b));
            x.sort_unstable();
            z.sort_unstable();
            a != b && x == z
        }
        // the call of `assert_equals` that ABAP Cleaner replaced
        "ABAP-FIX-018" | "ABAP-FIX-019" => {
            x.matches("ASSERT_EQUALS").count() > y.matches("ASSERT_EQUALS").count()
        }
        "ABAP-FIX-020" => words(&b, "&&") < words(&a, "&&") && y.contains('|'),
        // the statement the rule writes, in the words of the body
        "ABAP-FIX-027" | "ABAP-FIX-028" => {
            words(&a, "CHECK") > words(&b, "CHECK") && b.iter().any(|w| w.starts_with("ENDIF"))
        }
        "ABAP-FIX-029" => words(&a, "EXIT.") > words(&b, "EXIT.") && words(&b, "RETURN.") > 0,
        "ABAP-FIX-030" | "ABAP-FIX-031" => {
            b.iter()
                .any(|w| w.starts_with("CONTINUE") || w.starts_with("RETURN"))
                && words(&b, "ENDIF.") >= words(&a, "ENDIF.")
        }
        // fewer sections, fewer `CLEAR`s
        "ABAP-FIX-023" => words(&b, "SECTION.") < words(&a, "SECTION."),
        "ABAP-FIX-024" => b.len() < a.len() && a.iter().any(|w| w.trim_end_matches(':') == "CLEAR"),
        "ABAP-FIX-021" => b.len() < a.len() && words(&a, "VALUE") == words(&b, "VALUE"),
        "ABAP-FIX-015" => {
            let written = |w: &[&str]| words(w, "TYPE") + words(w, "LENGTH");
            written(&b) > written(&a)
        }
        _ => {
            x.matches(':').count() > y.matches(':').count()
                && norm(&x.replace(':', "")) == norm(&y.replace(':', ""))
        }
    };
    if changed { "macro-body" } else { UNEXPLAINED }
}

/// Whether the body of a macro, upper case, holds a `BEGIN OF` or an `END OF`
/// outside comments (lines with `*` in the first column, and the rest of a
/// line from a `"` outside literals).
fn body_has_structure(body: &str) -> bool {
    let mut words: Vec<String> = Vec::new();
    for line in body.lines().filter(|l| !l.starts_with('*')) {
        let mut quote = None;
        let code: String = line
            .chars()
            .take_while(|&ch| match (quote, ch) {
                (None, '"') => false,
                (None, '\'' | '`' | '|') => {
                    quote = Some(ch);
                    true
                }
                (Some(q), _) if q == ch => {
                    quote = None;
                    true
                }
                _ => true,
            })
            .collect();
        words.extend(
            code.split(|ch: char| ch.is_whitespace() || matches!(ch, ':' | ',' | '.'))
                .filter(|w| !w.is_empty())
                .map(str::to_string),
        );
    }
    words
        .windows(2)
        .any(|w| matches!(w[0].as_str(), "BEGIN" | "END") && w[1] == "OF")
}

/// For ABAP-FIX-003: per statement, whether a macro body in front of it
/// holds a `BEGIN OF` or an `END OF` outside comments.
fn after_macro_structure(s: &[Stmt]) -> Vec<bool> {
    let mut seen = false;
    (0..s.len())
        .map(|k| {
            let before = seen;
            seen |= macro_body(s, k) && body_has_structure(&s[k].tokens[0].0);
            before
        })
        .collect()
}

/// ABAP-FIX-003: the key of one statement that differs; `input` is the
/// statement as written, `macro_structure` whether a macro body in front of
/// it holds a `BEGIN OF` or an `END OF`.
fn classify_003(input: &Stmt, o: &Stmt, c: &Stmt, macro_structure: bool) -> &'static str {
    let texts = |s: &Stmt| s.tokens.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    let (ot, ct) = (texts(o), texts(c));
    if ot == ct {
        // Same code: ABAP Cleaner moved the comments behind the colon (at
        // the end of its line or on the lines below it), or behind the
        // keyword with the colon on the next line, in front of the
        // statement.
        let (mut a, mut b) = (o.comments.clone(), c.comments.clone());
        a.sort();
        b.sort();
        let lines: Vec<&str> = input.text.lines().map(str::trim).collect();
        let after_colon = lines.iter().enumerate().any(|(k, l)| {
            l.split_once(':').is_some_and(|(_, rest)| {
                let rest = rest.trim_start();
                rest.starts_with('"')
                    || rest.is_empty() && lines.get(k + 1).is_some_and(|n| n.starts_with('"'))
            })
        });
        let colon_below = lines
            .windows(2)
            .any(|w| w[0].contains('"') && w[1].starts_with(':'));
        return if a == b && (after_colon || colon_below) {
            "colon-comment"
        } else {
            UNEXPLAINED
        };
    }
    // ABAP Cleaner kept a colon that origami removed.
    if let Some(j) = (0..ct.len()).find(|&j| ct[j] == ":") {
        let mut without = ct.clone();
        without.remove(j);
        return if without == ot && o.comments == c.comments && macro_structure {
            "structure-statement"
        } else {
            UNEXPLAINED
        };
    }
    // origami kept a colon that ABAP Cleaner removed.
    let Some(j) = (0..ot.len()).find(|&j| ot[j] == ":") else {
        return UNEXPLAINED;
    };
    let mut without = ot.clone();
    without.remove(j);
    if without != ct || o.comments != c.comments {
        return UNEXPLAINED;
    }
    let pragma = |k: Option<usize>| {
        k.and_then(|k| ot.get(k))
            .is_some_and(|t| t.starts_with("##"))
    };
    if pragma(j.checked_sub(1)) || pragma(Some(j + 1)) {
        "pragma-colon"
    } else if ot.get(j + 1).is_some_and(|t| t == "(") && o.tokens[j + 1].1 {
        "glued-bracket"
    } else {
        UNEXPLAINED
    }
}

/// One statement that differs, as written to the statements file.
struct Diff {
    rule: &'static str,
    key: &'static str,
    file: String,
    line: usize,
    input: String,
    origami: String,
    cleaner: String,
}

/// What one rule did to one file.
#[derive(Default)]
struct FileResult {
    /// Why the file was not compared: a tool that gave no output.
    skipped: Option<&'static str>,
    cleaner_changed: bool,
    origami_changed: bool,
    identical: bool,
    diffs: Vec<Diff>,
    /// For the comment rules (ABAP-FIX-032 to 034 and 039), which compare comments
    /// and count them, and for ABAP-FIX-038, which counts name parts: the comments ABAP Cleaner changes, those origami
    /// changes, and those both change.
    units: (usize, usize, usize),
}

fn compare(rule: usize, name: &str, input: &Path, cleaner: &Path) -> FileResult {
    let (id, _, _) = RULES[rule];
    let mut r = FileResult::default();
    // the warning rules are compared by unit
    if origami_fix::warning_rule(id).is_some() {
        let out = crate::fix_compare_warn::compare(id, input, cleaner);
        r.skipped = out.skipped;
        r.cleaner_changed = out.cleaner_changed;
        r.origami_changed = out.origami_changed;
        r.identical = out.identical;
        r.units = out.units;
        r.diffs = out
            .diffs
            .iter()
            .map(|(key, line, i, o, c)| Diff {
                rule: id,
                key,
                file: name.to_string(),
                line: *line,
                input: i.clone(),
                origami: o.clone(),
                cleaner: c.clone(),
            })
            .collect();
        return r;
    }
    let bytes = std::fs::read(input).expect("corpus file");
    let hint = LanguageHint::Path(input.to_string_lossy().into_owned());
    let opts = Options::default();
    let f = fix(
        &bytes,
        &hint,
        &opts,
        &[origami_fix::rule(id).expect("registered rule")],
        crate::fix_oracle::RELEASE,
    );
    r.origami_changed = !f.rewrites.is_empty();
    let Ok(cleaned) = std::fs::read(cleaner) else {
        r.skipped = Some("ABAP Cleaner");
        return r;
    };
    let input_text = text(&bytes);
    r.cleaner_changed = norm(&text(&cleaned)) != norm(&input_text);
    let Some(ours) = f.result.output else {
        r.skipped = Some("origami");
        return r;
    };
    let ours = text(&ours);
    let cleaned_text = text(&cleaned);
    let theirs = text(&format(&cleaned, &hint, &opts).output.unwrap_or(cleaned));
    let theirs = if id == "ABAP-FIX-025" {
        restore_comment_quotes(&input_text, &theirs)
    } else {
        theirs
    };
    let diff = |key, line, i: &str, o: &str, c: &str| Diff {
        rule: id,
        key,
        file: name.to_string(),
        line,
        input: i.to_string(),
        origami: o.to_string(),
        cleaner: c.to_string(),
    };
    // ABAP-FIX-038 changes letter case only, which `norm` hides: it is
    // compared by name part, with the text as the tools wrote it
    if id == "ABAP-FIX-038" {
        let rule = origami_fix::rule(id).expect("registered rule");
        let written = origami_fix::rewrite(&input_text, &[rule], crate::fix_oracle::RELEASE)
            .text
            .unwrap_or_else(|| input_text.clone());
        let out = crate::fix_compare_names::compare(&input_text, &written, &cleaned_text);
        r.units = (out.cleaner, out.origami, out.same);
        r.cleaner_changed = out.cleaner > 0;
        r.identical = out.diffs.is_empty();
        r.diffs = out
            .diffs
            .iter()
            .map(|(key, line, i, o, c)| diff(key, *line, i, o, c))
            .collect();
        return r;
    }
    // the rules that change comments are compared by comment
    if matches!(
        id,
        "ABAP-FIX-032" | "ABAP-FIX-033" | "ABAP-FIX-034" | "ABAP-FIX-039"
    ) {
        let out = crate::fix_compare_comments::compare(id, &input_text, &ours, &theirs);
        r.units = (out.cleaner, out.origami, out.same);
        r.identical = norm(&ours) == norm(&theirs);
        if id == "ABAP-FIX-039" {
            // letter case and blanks are what the rule changes, so `norm`
            // would hide it: ABAP Cleaner changed a file when it corrected a
            // word or added a `TODO` line, and the files are identical when
            // the comparison by word finds no difference
            r.cleaner_changed = out.cleaner > 0
                || out
                    .diffs
                    .iter()
                    .any(|d| matches!(d.0, "literal-todo" | "message-todo"));
            r.identical = out.diffs.is_empty();
        }
        r.diffs = out
            .diffs
            .iter()
            .map(|(key, line, i, o, c)| diff(key, *line, i, o, c))
            .collect();
        return r;
    }
    // ABAP-FIX-042 counts the `me->` it and ABAP Cleaner remove
    if id == "ABAP-FIX-042"
        && let (Some(si), Some(so), Some(sc)) = (
            statements(&input_text),
            statements(&ours),
            statements(&theirs),
        )
        && si.len() == so.len()
        && si.len() == sc.len()
    {
        for k in 0..si.len() {
            if let Some((a, b, c)) = crate::fix_classify::me_units(&si[k], &so[k], &sc[k]) {
                (r.units.0, r.units.1, r.units.2) = (r.units.0 + a, r.units.1 + b, r.units.2 + c);
            }
        }
    }
    if norm(&ours) == norm(&theirs) {
        r.identical = true;
        return r;
    }
    let (Some(si), Some(so), Some(sc)) = (
        statements(&input_text),
        statements(&ours),
        statements(&theirs),
    ) else {
        r.diffs.push(diff(
            UNEXPLAINED,
            0,
            "(file)",
            "(not readable as statements)",
            "",
        ));
        return r;
    };
    // ABAP Cleaner splits the chains of ABAP-FIX-004 and 005 into statements
    // (`ProcessChains`) and removes or splits statements in the rules of
    // ABAP-FIX-022 to 026: `sizes` says how many it made of each input
    // statement, `own` how many origami made (F.6).
    let Some(ctx) = Ctx::new(&input_text, &si) else {
        r.diffs
            .push(diff(UNEXPLAINED, 0, "(file)", "(no block structure)", ""));
        return r;
    };
    let sizes: Option<Vec<usize>> = if matches!(
        id,
        "ABAP-FIX-022" | "ABAP-FIX-023" | "ABAP-FIX-024" | "ABAP-FIX-025" | "ABAP-FIX-026"
    ) {
        crate::fix_classify::align(id, &si, &sc)
    } else if matches!(
        id,
        "ABAP-FIX-027" | "ABAP-FIX-028" | "ABAP-FIX-029" | "ABAP-FIX-030" | "ABAP-FIX-031"
    ) {
        crate::fix_classify::align_flow(id, &si, &sc, &ctx)
    } else {
        Some(si.iter().map(|s| split_into(id, s)).collect())
    };
    let own: Vec<usize> = {
        let rule = origami_fix::rule(id).expect("registered rule");
        let groups = origami_fix::rewrite(&input_text, &[rule], crate::fix_oracle::RELEASE).groups;
        if groups.is_empty() {
            vec![1; si.len()]
        } else {
            groups
        }
    };
    let Some(sizes) = sizes.filter(|s| s.len() == si.len() && s.iter().sum::<usize>() == sc.len())
    else {
        let counts = format!("{} / {} / {} statements", si.len(), so.len(), sc.len());
        r.diffs.push(diff(UNEXPLAINED, 0, "(file)", &counts, ""));
        return r;
    };
    if own.len() != si.len() || own.iter().sum::<usize>() != so.len() {
        let counts = format!("{} / {} / {} statements", si.len(), so.len(), sc.len());
        r.diffs.push(diff(UNEXPLAINED, 0, "(file)", &counts, ""));
        return r;
    }
    let macro_structure = after_macro_structure(&si);
    // the statements of each input statement, as one
    let grouped = |stmts: &[Stmt], sizes: &[usize]| -> Vec<Stmt> {
        let mut at = 0;
        sizes
            .iter()
            .zip(&si)
            .map(|(&n, i)| {
                at += n;
                if n == 0 {
                    Stmt::empty(i.line)
                } else {
                    Stmt::merge(&stmts[at - n..at])
                }
            })
            .collect()
    };
    let (cs, os) = (grouped(&sc, &sizes), grouped(&so, &own));
    // a comment that ABAP Cleaner or origami left in another place than the
    // other removes or splits the statement it stands in front of: the
    // statement after a differing one with the same tokens is not another
    // difference
    let mut after_comment = false;
    // the statements of the input whose output differs
    let mut differs = vec![false; si.len()];
    // the last statement of the reach of a block keyed `comment`
    let mut comment_block_end = 0;
    for (k, (i, o)) in si.iter().zip(&os).enumerate() {
        let c = &cs[k];
        if norm(&o.text) == norm(&c.text) {
            // a statement both removed does not end the comment's reach
            after_comment &= o.tokens.is_empty() && c.tokens.is_empty();
            continue;
        }
        if after_comment && o.same_tokens(c) {
            after_comment = false;
            continue;
        }
        // a block that only ABAP Cleaner rewrote because of a comment (ABAP-FIX-030
        // and 031) moves the comments of its `ENDIF`: the statements up to the
        // one behind the `ENDIF` that differ in their comments only are no
        // other difference
        if k <= comment_block_end && o.same_tokens(c) {
            differs[k] = true;
            continue;
        }
        // the `ENDIF` that one side removed with a block that differs
        if matches!(id, "ABAP-FIX-030" | "ABAP-FIX-031")
            && (o.tokens.is_empty() || c.tokens.is_empty())
            && ctx.opener_of(k).is_some_and(|f| differs[f])
        {
            differs[k] = true;
            continue;
        }
        // ABAP-FIX-002's `not-case` and `realign` are letter case and
        // layout, which the comparison does not see.
        let key = match id {
            _ if macro_body(&os, k) => classify_macro(id, o, c),
            "ABAP-FIX-001" => classify_001(o, c),
            "ABAP-FIX-002" => classify_002(o, c),
            "ABAP-FIX-003" => classify_003(i, o, c, macro_structure[k]),
            _ => {
                let file = File {
                    stmts: &si,
                    k,
                    ctx: &ctx,
                    origami: &os,
                    cleaner: &cs,
                };
                classify(id, i, o, c, sizes[k], &file)
            }
        };
        differs[k] = true;
        if key == "comment" && matches!(id, "ABAP-FIX-030" | "ABAP-FIX-031") {
            comment_block_end = ctx.closer_of(k).map_or(0, |d| d + 1);
        }
        after_comment =
            matches!(key, "comment" | "include-warning") && (sizes[k] == 0 || own[k] == 0);
        r.diffs.push(diff(key, i.line, &i.text, &o.text, &c.text));
    }
    if r.diffs.is_empty() {
        // The difference lies after the last statement.
        r.diffs.push(diff(UNEXPLAINED, 0, "(end of file)", "", ""));
    }
    r
}

/// ABAP Cleaner's `DECLARATION_CHAIN` drops the `"` of comment lines that
/// stand between the colon and the first element (`METHODS:` followed by ABAP
/// Doc lines), which leaves them as code. Every line of `output` that is no
/// comment and that is such a comment line of `input` without its first
/// character gets the character back, so that the comparison reads the
/// comments as comments (the key `colon-comment`). Such a line is a comment
/// line after a line that ends with a colon, up to the next line of code.
fn restore_comment_quotes(input: &str, output: &str) -> String {
    let mut comments: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut after_colon = false;
    for line in input.lines().map(str::trim) {
        if let Some(body) = line.strip_prefix('"') {
            if after_colon && !body.trim().is_empty() {
                comments.insert(body.trim());
            }
        } else if !line.is_empty() {
            after_colon = line.ends_with(':');
        }
    }
    let mut out: Vec<String> = output
        .lines()
        .map(|l| {
            let t = l.trim();
            if !t.is_empty() && !t.starts_with(['"', '*']) && comments.contains(t) {
                format!("{}\"{t}", &l[..l.len() - l.trim_start().len()])
            } else {
                l.to_string()
            }
        })
        .collect();
    if output.ends_with('\n') {
        out.push(String::new());
    }
    out.join("\n")
}

/// A statement for one TSV cell: lines trimmed, line breaks as `\n`.
fn cell(s: &str) -> String {
    s.trim()
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\\n")
        .replace('\t', " ")
}

/// The text of ABAP Cleaner's `frequent_british_english.txt`, a resource of
/// its plug-in (a jar), for the key `british` of ABAP-FIX-039.
fn british_english(plugins: &str) -> Result<String, String> {
    let jar = std::fs::read_dir(plugins)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with("com.sap.adt.abapcleaner_") && n.ends_with(".jar")
            })
        })
        .ok_or("no com.sap.adt.abapcleaner_*.jar in ABAP_CLEANER_PLUGINS")?;
    let out = Command::new("unzip")
        .arg("-p")
        .arg(&jar)
        .arg("frequent_british_english.txt")
        .output()
        .map_err(|e| format!("unzip: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(format!(
            "cannot read frequent_british_english.txt from {}",
            jar.display()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn cleaner_version(plugins: &str) -> String {
    let mut jars: Vec<String> = std::fs::read_dir(plugins)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with("com.sap.adt.abapcleaner_") && n.ends_with(".jar"))
        .collect();
    jars.sort();
    jars.last()
        .and_then(|j| j.strip_suffix(".jar")?.split_once('_'))
        .map_or("?".into(), |(_, v)| v.to_string())
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let start = Instant::now();
    let plugins = std::env::var("ABAP_CLEANER_PLUGINS")
        .map_err(|_| "set ABAP_CLEANER_PLUGINS to the plugins folder of ABAP Cleaner")?;
    let work = match args {
        [] => root().join("target/fix-compare"),
        [dir] => PathBuf::from(dir),
        _ => return Err("usage: cargo xtask fix-compare [work-dir]".into()),
    };
    let m = manifest()?;
    let mut todo: Vec<(String, PathBuf)> = Vec::new();
    let mut cds: Vec<(String, PathBuf)> = Vec::new();
    for r in &m.repo {
        for (rel, path) in files(r) {
            if rel.ends_with(".abap") {
                todo.push((format!("{}/{rel}", r.name), path));
            } else {
                cds.push((format!("{}/{rel}", r.name), path));
            }
        }
    }
    if todo.is_empty() {
        return Err("no ABAP corpus files (run `cargo xtask corpus fetch`)".into());
    }
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let list = work.join("files.txt");
    let paths: Vec<String> = todo.iter().map(|t| t.1.display().to_string()).collect();
    std::fs::write(&list, paths.join("\n")).map_err(|e| e.to_string())?;
    let cp = compile_abap_cleaner_bench(&plugins)?;
    crate::fix_compare_comments::set_british(&british_english(&plugins)?);
    eprintln!(
        "ABAP Cleaner: {} files, {} rules …",
        todo.len(),
        RULES.len()
    );
    let status = Command::new("java")
        .args(["-Xmx4g", "-cp", &cp, "Compare", "rule"])
        .arg(&list)
        .arg(&work)
        .args(RULES.iter().map(|r| r.1))
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("ABAP Cleaner failed".into());
    }
    let cds = crate::fix_compare_cds::run(&work, &cp, &cds)?;
    let cleaner_time = start.elapsed();

    let jobs: Vec<(usize, usize)> = (0..RULES.len())
        .flat_map(|r| (0..todo.len()).map(move |f| (r, f)))
        .collect();
    let results = parallel(&jobs, |&(r, f)| {
        let cleaner = work.join(RULES[r].1).join(format!("{f}.abap"));
        compare(r, &todo[f].0, &todo[f].1, &cleaner)
    });

    let version = cleaner_version(&plugins);
    let mut summary = format!(
        "# ABAP Cleaner {version} and origami fix, each rule alone with default options, on the {} ABAP files and the {} DDLS, DDLX, DCL and SRVD files of the corpus; CDS-FIX-001 counts scopes, not statements, and its second row is ABAP Cleaner with SortOrder \"keep as is\" (cargo xtask fix-compare)\nrule\tabap_cleaner\tcleaner_files\torigami_files\tidentical_files\tcleaner_failed\torigami_failed\tdiffering_statements\tunexplained\tdifferences\tcleaner_units\torigami_units\tsame_units\n",
        todo.len(),
        cds.files
    );
    let mut listing = String::from("rule\tkey\tfile\tline\tinput\torigami\tabap_cleaner\n");
    let mut unexplained = 0;
    for (r, (id, cleaner, keys)) in RULES.iter().enumerate() {
        let mine: Vec<&FileResult> = jobs
            .iter()
            .zip(&results)
            .filter(|((x, _), _)| *x == r)
            .map(|(_, res)| res)
            .collect();
        let count = |f: fn(&FileResult) -> bool| mine.iter().filter(|x| f(x)).count();
        let diffs: Vec<&Diff> = mine.iter().flat_map(|x| &x.diffs).collect();
        let of = |k: &str| diffs.iter().filter(|d| d.key == k).count();
        let lost = of(UNEXPLAINED);
        unexplained += lost;
        let per_key: Vec<String> = keys.iter().map(|k| format!("{k} {}", of(k))).collect();
        let units = if matches!(
            *id,
            "ABAP-FIX-032"
                | "ABAP-FIX-033"
                | "ABAP-FIX-034"
                | "ABAP-FIX-038"
                | "ABAP-FIX-039"
                | "ABAP-FIX-042"
                | "ABAP-FIX-043"
                | "ABAP-FIX-044"
        ) {
            let sum = |f: fn(&FileResult) -> usize| mine.iter().map(|x| f(x)).sum::<usize>();
            format!(
                "{}\t{}\t{}",
                sum(|x| x.units.0),
                sum(|x| x.units.1),
                sum(|x| x.units.2)
            )
        } else {
            "\t\t".to_string()
        };
        writeln!(
            summary,
            "{id}\t{cleaner}\t{}\t{}\t{}\t{}\t{}\t{}\t{lost}\t{}\t{units}",
            count(|x| x.cleaner_changed),
            count(|x| x.origami_changed),
            count(|x| x.identical),
            count(|x| x.skipped == Some("ABAP Cleaner")),
            count(|x| x.skipped == Some("origami")),
            diffs.len(),
            per_key.join(", ")
        )
        .unwrap();
        for d in diffs {
            writeln!(
                listing,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                d.rule,
                d.key,
                d.file,
                d.line,
                cell(&d.input),
                cell(&d.origami),
                cell(&d.cleaner)
            )
            .unwrap();
        }
    }
    summary.push_str(&cds.summary);
    listing.push_str(&cds.listing);
    unexplained += cds.unexplained;
    let dir = root().join("scripts/abap-cleaner-compare");
    std::fs::write(dir.join("fix-compare.tsv"), &summary).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("fix-compare-statements.tsv"), &listing).map_err(|e| e.to_string())?;
    print!("{summary}");
    println!(
        "fix-compare: {unexplained} unexplained ({:.0?}, ABAP Cleaner {:.0?})",
        start.elapsed(),
        cleaner_time
    );
    if unexplained > 0 {
        Err(format!(
            "{unexplained} unexplained difference(s); see scripts/abap-cleaner-compare/fix-compare-statements.tsv"
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn macro_bodies_of_the_new_rules() {
        let body = |rule: &str, before: &str, after: &str| {
            let o = statements(&format!("DEFINE m.\n  {before}\nEND-OF-DEFINITION.\n")).unwrap();
            let c = statements(&format!("DEFINE m.\n  {after}\nEND-OF-DEFINITION.\n")).unwrap();
            assert!(macro_body(&o, 1));
            classify_macro(rule, &o[1], &c[1])
        };
        assert_eq!(
            body("ABAP-FIX-004", "MOVE &1 TO &2.", "&2 = &1."),
            "macro-body"
        );
        assert_eq!(
            body("ABAP-FIX-005", "ADD &1 TO &2.", "&2 += &1."),
            "macro-body"
        );
        assert_eq!(
            body("ABAP-FIX-008", "m( EXPORTING a = &1 ).", "m( a = &1 )."),
            "macro-body"
        );
        assert_eq!(
            body("ABAP-FIX-004", "MOVE &1 TO &2.", "&2 = &2."),
            UNEXPLAINED
        );
        assert_eq!(
            body("ABAP-FIX-004", "MOVE &1 TO &2.", "MOVE &1 TO &2."),
            UNEXPLAINED
        );
        for (rule, before, after) in [
            ("ABAP-FIX-006", "&1 = &1 + 1.", "&1 += 1."),
            ("ABAP-FIX-010", "CREATE OBJECT &1.", "&1 = NEW #( )."),
            (
                "ABAP-FIX-011",
                "RAISE EXCEPTION TYPE &1.",
                "RAISE EXCEPTION NEW &1( ).",
            ),
            ("ABAP-FIX-012", "CALL METHOD &1->m.", "&1->m( )."),
            (
                "ABAP-FIX-013",
                "&1->m( RECEIVING r = &2 ).",
                "&2 = &1->m( ).",
            ),
            (
                "ABAP-FIX-014",
                "DESCRIBE TABLE &1 LINES &2.",
                "&2 = lines( &1 ).",
            ),
            ("ABAP-FIX-015", "DATA &1.", "DATA &1 TYPE c LENGTH 1."),
            (
                "ABAP-FIX-016",
                "CLASS &1 DEFINITION FINAL PUBLIC.",
                "CLASS &1 DEFINITION PUBLIC FINAL.",
            ),
            (
                "ABAP-FIX-017",
                "cl_abap_unit_assert=>assert_equals( act = &1 exp = &2 ).",
                "cl_abap_unit_assert=>assert_equals( exp = &2 act = &1 ).",
            ),
            (
                "ABAP-FIX-018",
                "cl_abap_unit_assert=>assert_equals( exp = abap_true act = &1 ).",
                "cl_abap_unit_assert=>assert_true( &1 ).",
            ),
            (
                "ABAP-FIX-019",
                "cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).",
                "cl_abap_unit_assert=>assert_subrc( ).",
            ),
            ("ABAP-FIX-020", "&1 = &2 && 'a'.", "&1 = |{ &2 }a|."),
            ("ABAP-FIX-022", "&1 = 1..", "&1 = 1."),
            (
                "ABAP-FIX-023",
                "PUBLIC SECTION.\n  PRIVATE SECTION.",
                "PUBLIC SECTION.",
            ),
            ("ABAP-FIX-024", "CLEAR: &1, &2.", "CLEAR: &2."),
            (
                "ABAP-FIX-025",
                "DATA: &1 TYPE i, &2 TYPE i.",
                "DATA &1 TYPE i. DATA &2 TYPE i.",
            ),
            ("ABAP-FIX-026", "&1 = &2 = &3.", "&2 = &3. &1 = &2."),
            ("ABAP-FIX-040", "CONDENSE &1.", "&1 = condense( &1 )."),
            (
                "ABAP-FIX-041",
                "TRANSLATE &1 TO UPPER CASE.",
                "&1 = to_upper( &1 ).",
            ),
            ("ABAP-FIX-042", "me->&1 = 1.", "&1 = 1."),
            (
                "ABAP-FIX-021",
                "&1 = VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ).",
                "&1 = VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ).",
            ),
        ] {
            assert_eq!(body(rule, before, after), "macro-body", "{rule}");
            // the same text on both sides is no change of the rule
            assert_eq!(body(rule, before, before), UNEXPLAINED, "{rule}");
        }
    }

    #[test]
    fn comment_quotes_that_abap_cleaner_dropped_come_back() {
        let input = "METHODS:\n  \"! Convert it\n  \" Two words\n  \"! @parameter a | x\n  m,\n  \"! other\n  n.\n";
        let output = "  ! Convert it\n   Two words\n  \"! @parameter a | x\nMETHODS m.\n  x = 1.\n";
        assert_eq!(
            restore_comment_quotes(input, output),
            "  \"! Convert it\n   \"Two words\n  \"! @parameter a | x\nMETHODS m.\n  x = 1.\n"
        );
        // code that is no comment of the input stays, so do comments
        assert_eq!(restore_comment_quotes(input, "x = 1.\n"), "x = 1.\n");
        assert_eq!(restore_comment_quotes(input, "* other\n"), "* other\n");
        // a commented-out line of code elsewhere is not restored in the code
        let elsewhere = "x = 1.\n\" ENDIF.\nMETHODS:\n  m,\n  n.\n";
        assert_eq!(restore_comment_quotes(elsewhere, "ENDIF.\n"), "ENDIF.\n");
    }

    #[test]
    fn structure_in_macro_bodies() {
        assert!(body_has_structure("\n  DATA: BEGIN OF &1.\n"));
        assert!(body_has_structure("TYPES BEGIN OF X.\n"));
        assert!(body_has_structure("DATA: END OF &1.\n"));
        assert!(!body_has_structure(
            "* BEGIN OF change\n  CLEAR A. \" BEGIN OF X\n"
        ));
        assert!(!body_has_structure("WRITE 'BEGIN OF'.\n"));
        let src = "DEFINE m.\n  DATA: BEGIN OF &1.\nEND-OF-DEFINITION.\nDATA: a TYPE i.\n";
        let s = statements(src).unwrap();
        assert_eq!(after_macro_structure(&s), [false, false, true]);
    }
}
