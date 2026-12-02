//! The comparison of ABAP-FIX-032, 033, 034 and 039 with ABAP Cleaner, by
//! comment (docs/REWRITES.md, "ABAP-FIX-032 to ABAP-FIX-037: ABAP Cleaner
//! side" and "ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side"): the
//! rules change comments, not statements, so the statement comparison of
//! `fix-compare` does not see what they change. Each comment line of the
//! input (a `*` line for ABAP-FIX-032, an end-of comment behind a closer for
//! ABAP-FIX-033, a pseudo comment for ABAP-FIX-034) is looked up in the
//! outputs of both tools; the unit counted is that comment, and a comment that
//! only one tool changes is a difference with its key. ABAP-FIX-039 is
//! compared by word: the unit is a word of a comment that a tool corrects,
//! and the `TODO` lines ABAP Cleaner adds are differences of their own.
//!
//! Like the statement classifiers, each key tests its own condition from the
//! specification's definitions, read anew from the tokens; the rules are not
//! called.

use crate::fix_compare::UNEXPLAINED;
use origami_abap::kinds::*;
use origami_fix::Step;
use origami_syntax::{CommentSyntax, Placement, TriviaKind, TriviaPosition};
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_general_category::{GeneralCategory, get_general_category};

/// A comment of a source with what the keys read of it.
#[derive(Debug, Clone)]
pub(crate) struct Comment {
    pub(crate) text: String,
    syntax: CommentSyntax,
    own_line: bool,
    leading: bool,
    /// The token it is attached to, as an index.
    anchor: usize,
    /// The statement of the anchor, and whether the anchor is its first token.
    statement: Option<usize>,
    first: bool,
    /// The line of the comment, from 1.
    pub(crate) line: usize,
    /// The kind of the anchor token.
    anchor_kind: Option<u16>,
}

/// The comments of `text` in source order, with the statements they belong to.
pub(crate) fn comments(text: &str) -> Option<(Vec<Comment>, Step)> {
    let step = Step::new(text.to_string()).ok()?;
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let mut out = Vec::new();
    for c in step.stream.trivia.iter().filter(|c| c.is_comment()) {
        let TriviaKind::Comment { syntax, placement } = c.kind else {
            continue;
        };
        let anchor = c.anchor.0 as usize;
        let statement = step.statement_of(c.anchor);
        out.push(Comment {
            text: c.text(text).to_string(),
            syntax,
            own_line: placement == Placement::OwnLine,
            leading: c.position == TriviaPosition::Leading,
            anchor,
            statement,
            first: statement.is_some_and(|s| step.statements[s].start == anchor),
            line: starts.partition_point(|&s| s <= c.start as usize),
            anchor_kind: step.tokens().get(anchor).map(|t| t.kind),
        });
    }
    Some((out, step))
}

/// One difference: its key, the line of the input, the input comment and
/// what the two tools made of it.
pub(crate) type Difference = (&'static str, usize, String, String, String);

/// What the comparison of one file counted.
#[derive(Default)]
pub(crate) struct Outcome {
    pub(crate) cleaner: usize,
    pub(crate) origami: usize,
    pub(crate) same: usize,
    pub(crate) diffs: Vec<Difference>,
}

fn file_problem(why: String) -> Outcome {
    Outcome {
        diffs: vec![(UNEXPLAINED, 0, "(file)".into(), why, String::new())],
        ..Outcome::default()
    }
}

pub(crate) fn compare(id: &str, input: &str, ours: &str, theirs: &str) -> Outcome {
    let (Some((i, si)), Some((o, _)), Some((c, sc))) =
        (comments(input), comments(ours), comments(theirs))
    else {
        return file_problem("(not readable)".into());
    };
    match id {
        "ABAP-FIX-032" => compare_032(&i, &o, &c),
        "ABAP-FIX-033" => compare_033(&i, &si, &o, &c),
        "ABAP-FIX-039" => compare_039(&i, &o, &c, &sc),
        _ => compare_034(&i, &o, &c),
    }
}

// ---- ABAP-FIX-032 ----------------------------------------------------------

const WORDS: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "CLASS-DATA",
    "CLASS-EVENTS",
    "CLASS-METHODS",
    "METHODS",
    "EVENTS",
    "INTERFACES",
    "ALIASES",
    "TYPE-POOLS",
    "IF",
    "ELSE",
    "ELSEIF",
    "ENDIF",
    "LOOP",
    "ENDLOOP",
    "DO",
    "ENDDO",
    "WHILE",
    "ENDWHILE",
    "CASE",
    "WHEN",
    "ENDCASE",
    "TRY",
    "CATCH",
    "CLEANUP",
    "ENDTRY",
    "METHOD",
    "ENDMETHOD",
    "CLASS",
    "ENDCLASS",
    "INTERFACE",
    "ENDINTERFACE",
    "FORM",
    "ENDFORM",
    "FUNCTION",
    "ENDFUNCTION",
    "MODULE",
    "ENDMODULE",
    "PERFORM",
    "CALL",
    "SELECT",
    "ENDSELECT",
    "WITH",
    "ENDWITH",
    "PROVIDE",
    "ENDPROVIDE",
    "APPEND",
    "INSERT",
    "MODIFY",
    "DELETE",
    "READ",
    "CLEAR",
    "FREE",
    "MOVE",
    "CONCATENATE",
    "SPLIT",
    "CONDENSE",
    "REPLACE",
    "FIND",
    "TRANSLATE",
    "SHIFT",
    "WRITE",
    "RETURN",
    "EXIT",
    "CONTINUE",
    "CHECK",
    "RAISE",
    "MESSAGE",
    "ASSIGN",
    "UNASSIGN",
    "CREATE",
    "SORT",
    "COLLECT",
    "AUTHORITY-CHECK",
    "COMMIT",
    "ROLLBACK",
    "SUBMIT",
    "LEAVE",
    "SET",
    "GET",
    "EXPORTING",
    "IMPORTING",
    "CHANGING",
    "RECEIVING",
    "EXCEPTIONS",
    "TABLES",
    "INCLUDE",
    "REPORT",
    "PARAMETERS",
    "SELECT-OPTIONS",
    "ADD",
    "SUBTRACT",
    "MULTIPLY",
    "DIVIDE",
    "ASSERT",
    "OPEN",
    "CLOSE",
    "FETCH",
    "UPDATE",
    "AT",
    "ENDAT",
    "NEW",
    "DEFINE",
    "END-OF-DEFINITION",
];

fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn word_char(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric() || c == '_'
}

/// The content K of a `*` line: the text after its leading run of `*`,
/// without blanks at both ends.
fn content(line: &str) -> &str {
    line.trim_start_matches('*').trim_matches(blank)
}

/// Whether K looks like code (conditions 1 to 7 of ABAP-FIX-032).
fn code_like(k: &str) -> bool {
    let chars: Vec<char> = k.chars().collect();
    let around = |i: usize, len: usize| {
        let before = i.checked_sub(1).map(|b| chars[b]);
        let after = chars.get(i + len).copied();
        (before, after)
    };
    let slice = |i: usize, len: usize| {
        chars[i..(i + len).min(chars.len())]
            .iter()
            .collect::<String>()
    };
    if k.starts_with('"') {
        return true;
    }
    for i in 0..chars.len() {
        for op in ["?=", "+=", "-=", "&&", "="] {
            if slice(i, op.len()) == op {
                let (b, a) = around(i, op.len());
                if b.is_none_or(blank) && a.is_none_or(blank) {
                    return true;
                }
            }
        }
        for op in ["->", "=>"] {
            if slice(i, 2) == op {
                let (b, a) = around(i, 2);
                if b.is_some_and(word_char) && a.is_some_and(word_char) {
                    return true;
                }
            }
        }
        if chars[i] == '('
            && i > 0
            && word_char(chars[i - 1])
            && chars.get(i + 1).is_none_or(|&c| blank(c) || c == ')')
        {
            return true;
        }
    }
    if ['\'', '`', '|']
        .iter()
        .any(|&q| chars.iter().filter(|&&c| c == q).count() >= 2)
    {
        return true;
    }
    if k.starts_with('(') || k.ends_with(')') || k.ends_with(").") {
        return true;
    }
    let first = k.split(blank).next().unwrap_or("");
    let word = first.strip_suffix(['.', ',', ':']).unwrap_or(first);
    if WORDS
        .iter()
        .any(|w| word == *w || word == w.to_ascii_lowercase())
    {
        return true;
    }
    let upper = k.to_uppercase();
    if ["DATA(", "FINAL(", "FIELD-SYMBOL("]
        .iter()
        .any(|p| upper.starts_with(p))
    {
        return true;
    }
    k.ends_with(['.', ',', ':'])
        && word.chars().count() >= 2
        && word
            .chars()
            .all(|c| c.is_uppercase() || c.is_numeric() || c == '_' || c == '-')
}

fn generated(line: &str) -> bool {
    ["*\"", "*&", "* <SIGNATURE>", "* | ", "* +-"]
        .iter()
        .any(|p| line.starts_with(p))
        || line == "* |"
}

/// Why origami leaves the `*` line `at`, from its run: the key of the first
/// condition of the pattern that the run fails (in the order of the keys of
/// the specification), or `None` when the run is one origami converts.
fn why_left(i: &[Comment], at: usize) -> Option<&'static str> {
    let star = |c: &Comment| c.syntax == CommentSyntax::AbapStar && c.own_line && c.leading;
    let (mut from, mut to) = (at, at + 1);
    while from > 0
        && star(&i[from - 1])
        && i[from - 1].anchor == i[at].anchor
        && i[from - 1].line + 1 == i[from].line
    {
        from -= 1;
    }
    while to < i.len()
        && star(&i[to])
        && i[to].anchor == i[at].anchor
        && i[to].line == i[to - 1].line + 1
    {
        to += 1;
    }
    let run = &i[from..to];
    if !run[0].first && run[0].statement.is_some() {
        return Some("in-statement");
    }
    if run.iter().any(|c| code_like(content(&c.text))) {
        return Some("code-like");
    }
    if run.iter().any(|c| generated(&c.text)) {
        return Some("generated");
    }
    None
}

fn compare_032(i: &[Comment], o: &[Comment], c: &[Comment]) -> Outcome {
    if o.len() != i.len() || c.len() != i.len() {
        return file_problem(format!("{} / {} / {} comments", i.len(), o.len(), c.len()));
    }
    let mut out = Outcome::default();
    for (k, line) in i.iter().enumerate() {
        if !(line.syntax == CommentSyntax::AbapStar && line.own_line) {
            continue;
        }
        let converted = |x: &Comment| !x.text.starts_with('*');
        let (by_o, by_c) = (converted(&o[k]), converted(&c[k]));
        out.origami += usize::from(by_o);
        out.cleaner += usize::from(by_c);
        let diff = |key| {
            (
                key,
                line.line,
                line.text.clone(),
                o[k].text.clone(),
                c[k].text.clone(),
            )
        };
        match (by_o, by_c) {
            (true, true) => out.same += 1,
            (false, true) => out.diffs.push(diff(why_left(i, k).unwrap_or(UNEXPLAINED))),
            // the lines of a run origami converts and ABAP Cleaner leaves as
            // code or generated, by its dictionary
            (true, false) => out.diffs.push(diff("text-heuristic")),
            (false, false) => {}
        }
    }
    out
}

// ---- ABAP-FIX-033 ----------------------------------------------------------

/// The closers without a limit on the distance to their opener.
const UNLIMITED: &[&str] = &[
    "ENDMETHOD",
    "ENDFUNCTION",
    "ENDFORM",
    "ENDMODULE",
    "ENDCLASS",
    "ENDINTERFACE",
];

fn count_of(list: &[Comment], text: &str) -> usize {
    list.iter().filter(|c| c.text == text).count()
}

fn compare_033(i: &[Comment], step: &Step, o: &[Comment], c: &[Comment]) -> Outcome {
    let mut out = Outcome::default();
    let text = &step.text;
    for line in i {
        // an end-of comment behind the period of a closer
        let Some(s) = line.statement else { continue };
        let stmt = &step.statements[s];
        if line.leading || line.own_line || line.anchor + 1 != stmt.end {
            continue;
        }
        let lead =
            &text[step.tokens()[stmt.start].start as usize..step.tokens()[stmt.start].end as usize];
        let lead = lead.to_ascii_uppercase();
        if !lead.starts_with("END") || step.block_role(s).is_none() {
            continue;
        }
        let gone = |list: &[Comment]| count_of(list, &line.text) < count_of(i, &line.text);
        let (by_o, by_c) = (gone(o), gone(c));
        out.origami += usize::from(by_o);
        out.cleaner += usize::from(by_c);
        let diff = |key| {
            (
                key,
                line.line,
                line.text.clone(),
                String::new(),
                String::new(),
            )
        };
        match (by_o, by_c) {
            (true, true) => out.same += 1,
            (false, true) => {
                let opener = step.block_pair(s);
                let far =
                    opener.is_some_and(|p| s - p - 1 > 20) && !UNLIMITED.contains(&lead.as_str());
                let fuzzy = opener.is_some_and(|p| parts_of(&line.text, step, p));
                out.diffs.push(diff(if far {
                    "far"
                } else if fuzzy {
                    "fuzzy"
                } else {
                    UNEXPLAINED
                }));
            }
            (true, false) => out.diffs.push(diff(UNEXPLAINED)),
            (false, false) => {}
        }
    }
    out
}

/// Whether each word of the comment is a part of the text of the opener `p`
/// (ABAP Cleaner matches a comment to parts of an identifier).
fn parts_of(comment: &str, step: &Step, p: usize) -> bool {
    let r = &step.statements[p];
    let from = step.tokens()[r.start].start as usize;
    let to = step.tokens()[r.end - 1].end as usize;
    let opener = step.text[from..to].to_ascii_lowercase();
    let words: Vec<String> = comment
        .trim_start_matches('"')
        .split(|c: char| c.is_whitespace() || c == '.')
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    !words.is_empty() && words.iter().all(|w| opener.contains(w.as_str()))
}

// ---- ABAP-FIX-034 ----------------------------------------------------------

/// The IDs only the system's list has, and the one ABAP Cleaner corrects.
const SYSTEM_ONLY: &[&str] = &[
    "AUTOBJ_DEP",
    "AUTOBJ_OBS",
    "COMMON_OK",
    "FM_EXC_OK",
    "NON_UTC",
];

/// The ID of a pseudo comment `"#EC ID …`, upper case as written.
fn pseudo_id(text: &str) -> Option<&str> {
    text.get(..4).filter(|p| p.eq_ignore_ascii_case("\"#EC"))?;
    let rest = text[4..].trim_start_matches(' ');
    let end = rest.find(' ').unwrap_or(rest.len());
    Some(&rest[..end])
}

/// Whether the text R of a pseudo comment stands behind more than one blank
/// after the ID (condition 2 of ABAP-FIX-034 leaves such a comment).
fn several_blanks(text: &str) -> bool {
    let Some(rest) = text.get(4..).and_then(|r| r.strip_prefix(' ')) else {
        return false;
    };
    let end = rest
        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .unwrap_or(rest.len());
    let tail = &rest[end..];
    let blanks = tail.chars().take_while(|&c| blank(c)).count();
    end > 0 && blanks >= 2 && !tail.trim_matches(blank).is_empty()
}

fn compare_034(i: &[Comment], o: &[Comment], c: &[Comment]) -> Outcome {
    let mut out = Outcome::default();
    for line in i {
        let Some(id) = pseudo_id(&line.text) else {
            continue;
        };
        // Code Inspector pseudo comments are no pseudo comment of the system
        if id.starts_with("CI_") || id == "*" {
            continue;
        }
        let gone = |list: &[Comment]| count_of(list, &line.text) < count_of(i, &line.text);
        let (by_o, by_c) = (gone(o), gone(c));
        out.origami += usize::from(by_o);
        out.cleaner += usize::from(by_c);
        let diff = |key| {
            (
                key,
                line.line,
                line.text.clone(),
                String::new(),
                String::new(),
            )
        };
        match (by_o, by_c) {
            (true, true) => out.same += 1,
            (false, true) => {
                let key = if id == "ENHOK" {
                    "cleaner-only-id"
                } else if line.own_line {
                    "comment-line"
                } else if line
                    .anchor_kind
                    .is_some_and(|k| !matches!(k, PERIOD | COMMA))
                {
                    "mid-statement"
                } else if several_blanks(&line.text) {
                    "several-blanks"
                } else {
                    UNEXPLAINED
                };
                out.diffs.push(diff(key));
            }
            (true, false) => out.diffs.push(diff(if SYSTEM_ONLY.contains(&id) {
                "system-only-id"
            } else {
                UNEXPLAINED
            })),
            (false, false) => {}
        }
    }
    out
}

// ---- ABAP-FIX-039 ----------------------------------------------------------

/// ABAP Cleaner's British spellings, `frequent_british_english.txt` of its
/// plug-in (each line a British word, a tab and the American one), with the
/// pairs again with their first letter in upper case. Set by
/// [`set_british`].
static BRITISH: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Takes ABAP Cleaner's list of British spellings, from the text of its
/// resource file.
pub(crate) fn set_british(list: &str) {
    let upper = |s: &str| {
        let mut c = s.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect::<String>())
            .unwrap_or_default()
    };
    let mut map = HashMap::new();
    for (british, american) in list
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
    {
        map.insert(upper(british), upper(american));
        map.insert(british.to_string(), american.to_string());
    }
    let _ = BRITISH.set(map);
}

/// The characters a word starts with, and that it runs through (besides `'`):
/// a letter (Lu, Ll, Lt, Lm, Lo), a decimal digit (Nd), `-`, `_` or `/`.
fn word_start(c: char) -> bool {
    matches!(c, '-' | '_' | '/')
        || matches!(
            get_general_category(c),
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
                | GeneralCategory::DecimalNumber
        )
}

/// The words of a comment, as `TextReader` reads it: a run of word starts
/// and `'`, without one `'` at its end.
fn words_of(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let c = text[at..].chars().next().unwrap_or(' ');
        if !word_start(c) {
            at += c.len_utf8();
            continue;
        }
        let rest = &text[at..];
        let run = rest
            .find(|c: char| !(word_start(c) || c == '\''))
            .unwrap_or(rest.len());
        let word = rest[..run].strip_suffix('\'').unwrap_or(&rest[..run]);
        out.push(word);
        at += run;
    }
    out
}

/// What a tool changed in the words of a comment: for each word of the
/// input that is not kept, what stands in its place. The words are aligned
/// by their longest common subsequence.
fn changed_words(input: &[&str], output: &[&str]) -> Vec<(usize, String)> {
    let (n, m) = (input.len(), output.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for a in (0..n).rev() {
        for b in (0..m).rev() {
            lcs[a][b] = if input[a] == output[b] {
                lcs[a + 1][b + 1] + 1
            } else {
                lcs[a + 1][b].max(lcs[a][b + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < n || b < m {
        if a < n && b < m && input[a] == output[b] {
            a += 1;
            b += 1;
            continue;
        }
        // a hunk: up to the next pair of words both sides keep
        let (from_a, from_b) = (a, b);
        while (a < n || b < m) && !(a < n && b < m && input[a] == output[b]) {
            if b >= m || (a < n && lcs[a + 1][b] >= lcs[a][b + 1]) {
                a += 1;
            } else {
                b += 1;
            }
        }
        let new = output[from_b..b].join(" ");
        let dropped = a - from_a;
        for (k, i) in (from_a..a).enumerate() {
            // one word for one word, else what the hunk wrote as a whole
            let text = if dropped == b - from_b {
                output[from_b + k].to_string()
            } else {
                new.clone()
            };
            out.push((i, text));
        }
        if dropped == 0 {
            out.push((from_a, new));
        }
    }
    out
}

/// The words of condition 8 of ABAP-FIX-039.
const STATEMENT_WORDS: &[&str] = &[
    "TYPE", "LIKE", "VALUE", "TO", "INTO", "FROM", "WHERE", "AND", "OR", "EQ", "NE", "IS",
];

/// Whether the comment is one condition 3 of ABAP-FIX-039 takes as code.
fn looks_like_code(text: &str) -> bool {
    let k = if text.starts_with('*') {
        text.trim_start_matches('*')
    } else {
        text.strip_prefix('"').unwrap_or(text)
    }
    .trim_matches(blank);
    code_like(k) || k.split(blank).any(|w| STATEMENT_WORDS.contains(&w))
}

/// Whether the text is a line ABAP Cleaner adds in front of a literal or a
/// comment that precedes `MESSAGE`.
fn todo_line(text: &str) -> bool {
    text.contains("TODO: check spelling") && text.trim_end().ends_with("(ABAP cleaner)")
}

fn compare_039(i: &[Comment], o: &[Comment], c: &[Comment], sc: &Step) -> Outcome {
    if o.len() != i.len() {
        return file_problem(format!("{} / {} comments", i.len(), o.len()));
    }
    // the comments of ABAP Cleaner's output that are in the input, and the
    // lines it added
    let mut theirs: Vec<&Comment> = Vec::new();
    let mut added: Vec<usize> = Vec::new();
    for (j, line) in c.iter().enumerate() {
        if todo_line(&line.text) && !i.get(theirs.len()).is_some_and(|x| todo_line(&x.text)) {
            added.push(j);
        } else {
            theirs.push(line);
        }
    }
    if theirs.len() != i.len() {
        return file_problem(format!(
            "{} / {} / {} comments",
            i.len(),
            o.len(),
            theirs.len()
        ));
    }
    let mut out = Outcome::default();
    for (n, &j) in added.iter().enumerate() {
        // a `TODO` line in front of a comment that leads `MESSAGE`, else in
        // front of a literal
        let line = &c[j];
        let message = line.first
            && line.statement.is_some_and(|s| {
                let first = &sc.tokens()[sc.statements[s].start];
                sc.text[first.start as usize..first.end as usize].eq_ignore_ascii_case("MESSAGE")
            })
            && c.get(j + 1)
                .is_some_and(|x| x.anchor == line.anchor && !todo_line(&x.text));
        out.diffs.push((
            if message {
                "message-todo"
            } else {
                "literal-todo"
            },
            line.line - n,
            String::new(),
            String::new(),
            line.text.clone(),
        ));
    }
    for (k, line) in i.iter().enumerate() {
        let words = words_of(&line.text);
        let change = |text: &str| -> HashMap<usize, String> {
            changed_words(&words, &words_of(text)).into_iter().collect()
        };
        let (by_o, by_c) = (change(&o[k].text), change(&theirs[k].text));
        out.origami += by_o.len();
        out.cleaner += by_c.len();
        let mut all: Vec<usize> = by_o.keys().chain(by_c.keys()).copied().collect();
        all.sort_unstable();
        all.dedup();
        for w in all {
            let diff = |key| {
                (
                    key,
                    line.line,
                    line.text.clone(),
                    o[k].text.clone(),
                    theirs[k].text.clone(),
                )
            };
            match (by_o.get(&w), by_c.get(&w)) {
                (Some(x), Some(y)) if x == y => out.same += 1,
                (Some(_), Some(_)) => out.diffs.push(diff(UNEXPLAINED)),
                (None, Some(_)) => {
                    let word = words.get(w).copied().unwrap_or("");
                    let british = BRITISH.get().is_some_and(|b| b.contains_key(word));
                    let key = if line.text.starts_with("\"!") {
                        "abap-doc"
                    } else if british {
                        "british"
                    } else if !line.text.starts_with("\"#")
                        && !generated(&line.text)
                        && looks_like_code(&line.text)
                    {
                        "code-like"
                    } else {
                        UNEXPLAINED
                    };
                    out.diffs.push(diff(key));
                }
                // the words only origami corrects
                (Some(_), None) => out.diffs.push(diff("not-english")),
                (None, None) => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys of the differences between ABAP Cleaner and origami for one
    /// input.
    fn keys(id: &str, input: &str, ours: &str, theirs: &str) -> Vec<&'static str> {
        compare(id, input, ours, theirs)
            .diffs
            .iter()
            .map(|d| d.0)
            .collect()
    }

    #[test]
    fn keys_of_abap_fix_032() {
        let k = |input: &str, ours: &str, theirs: &str| keys("ABAP-FIX-032", input, ours, theirs);
        // both convert: same
        let text = "* some text\nx = 1.\n";
        let out = compare(
            "ABAP-FIX-032",
            text,
            "\" some text\nx = 1.\n",
            "\" some text\nx = 1.\n",
        );
        assert_eq!((out.cleaner, out.origami, out.same), (1, 1, 1));
        assert!(out.diffs.is_empty());
        // code-like: ABAP Cleaner converts a run with code
        let code = "* some text\n* lv_x = 1.\nx = 1.\n";
        let both = "\" some text\n\" lv_x = 1.\nx = 1.\n";
        assert_eq!(k(code, code, both), ["code-like", "code-like"]);
        // generated
        let gen_ = "* text\n* | cell\nx = 1.\n";
        assert_eq!(
            k(gen_, gen_, "\" text\n\" | cell\nx = 1.\n"),
            ["generated", "generated"]
        );
        // in a statement
        let inside = "x = 1 +\n* inside\n  2.\n";
        assert_eq!(
            k(inside, inside, "x = 1 +\n\" inside\n  2.\n"),
            ["in-statement"]
        );
        // only origami converts
        assert_eq!(k(text, "\" some text\nx = 1.\n", text), ["text-heuristic"]);
        // a run with a tab that ABAP Cleaner converts has no key
        let tab = "*\ttext\nx = 1.\n";
        assert_eq!(k(tab, tab, "\"\ttext\nx = 1.\n"), [UNEXPLAINED]);
    }

    #[test]
    fn keys_of_abap_fix_033() {
        let k = |input: &str, ours: &str, theirs: &str| keys("ABAP-FIX-033", input, ours, theirs);
        let src = "IF a.\nENDIF. \" IF a\n";
        let gone = "IF a.\nENDIF.\n";
        let out = compare("ABAP-FIX-033", src, gone, gone);
        assert_eq!((out.cleaner, out.origami, out.same), (1, 1, 1));
        // far: more than 20 statements
        let body: String = (1..=25).map(|n| format!("a{n} = 1.\n")).collect();
        let far = format!("IF a.\n{body}ENDIF. \" IF a\n");
        let far_gone = format!("IF a.\n{body}ENDIF.\n");
        assert_eq!(k(&far, &far, &far_gone), ["far"]);
        // a method closer has no limit: that is no `far`
        let method = format!("METHOD m.\n{body}ENDMETHOD. \" xyz\n");
        let method_gone = format!("METHOD m.\n{body}ENDMETHOD.\n");
        assert_eq!(k(&method, &method, &method_gone), [UNEXPLAINED]);
        // fuzzy: parts of an identifier
        let part = "LOOP AT lt_items INTO ls.\nENDLOOP. \" at items\n";
        assert_eq!(
            k(part, part, "LOOP AT lt_items INTO ls.\nENDLOOP.\n"),
            ["fuzzy"]
        );
        // anything else
        let other = "IF a.\nENDIF. \" something else\n";
        assert_eq!(k(other, other, "IF a.\nENDIF.\n"), [UNEXPLAINED]);
        // only origami removes it
        assert_eq!(k(src, gone, src), [UNEXPLAINED]);
    }

    #[test]
    fn keys_of_abap_fix_034() {
        let k = |input: &str, ours: &str, theirs: &str| keys("ABAP-FIX-034", input, ours, theirs);
        let src = "x = 1. \"#EC NEEDED\n";
        let out = compare(
            "ABAP-FIX-034",
            src,
            "x = 1 ##NEEDED.\n",
            "x = 1 ##NEEDED.\n",
        );
        assert_eq!((out.cleaner, out.origami, out.same), (1, 1, 1));
        // mid-statement
        let mid = "x = 1 \"#EC NEEDED\n  + 2.\n";
        assert_eq!(k(mid, mid, "x = 1 ##NEEDED\n  + 2.\n"), ["mid-statement"]);
        // a pseudo comment on a line of its own
        let line = "DO 2 TIMES.\n  \"#EC NEEDED\nENDDO.\n";
        assert_eq!(k(line, line, "DO 2 TIMES.\nENDDO.\n"), ["comment-line"]);
        // the ID ABAP Cleaner corrects, and IDs only the system has
        let enhok = "x = 1. \"#EC ENHOK\n";
        assert_eq!(k(enhok, enhok, "x = 1 ##ENH_OK.\n"), ["cleaner-only-id"]);
        let sys = "x = 1. \"#EC NON_UTC\n";
        assert_eq!(k(sys, "x = 1 ##NON_UTC.\n", sys), ["system-only-id"]);
        // Code Inspector pseudo comments are no pseudo comment of the rule
        let ci = "x = 1. \"#EC CI_SUBRC\n";
        assert!(keys("ABAP-FIX-034", ci, ci, ci).is_empty());
        // several blanks behind the ID: origami leaves it, ABAP Cleaner replaces it
        let blanks = "x = 1. \"#EC NEEDED     for later\n";
        assert_eq!(
            k(blanks, blanks, "x = 1 ##NEEDED. \"    for later\n"),
            ["several-blanks"]
        );
        let two = "x = 1. \"#EC NEEDED  for later\n";
        assert_eq!(k(two, two, "x = 1 ##NEEDED.\n"), ["several-blanks"]);
        // one blank, a tab, or no text behind the ID is no such comment
        let one = "x = 1. \"#EC NEEDED for later\n";
        assert_eq!(k(one, one, "x = 1 ##NEEDED. \" for later\n"), [UNEXPLAINED]);
        let tab = "x = 1. \"#EC NEEDED\tfor later\n";
        assert_eq!(k(tab, tab, "x = 1 ##NEEDED.\n"), [UNEXPLAINED]);
        assert_eq!(k(src, src, "x = 1 ##NEEDED.\n"), [UNEXPLAINED]);
        // a mid-statement comment keeps its key even with several blanks
        let both = "x = 1 \"#EC NEEDED   later\n  + 2.\n";
        assert_eq!(k(both, both, "x = 1 ##NEEDED\n  + 2.\n"), ["mid-statement"]);
    }

    #[test]
    fn words_of_a_comment() {
        assert_eq!(
            words_of("\" the adress' name, lv_x-y /a/b it's 1adress 'q'"),
            [
                "the", "adress", "name", "lv_x-y", "/a/b", "it's", "1adress", "q"
            ]
        );
        assert_eq!(words_of("\" adress''"), ["adress'"]);
    }

    #[test]
    fn changed_words_by_position() {
        let ch = |a: &str, b: &str| changed_words(&words_of(a), &words_of(b));
        assert_eq!(
            ch("\" the adress is seperate", "\" the address is separate"),
            [(1, "address".to_string()), (3, "separate".to_string())]
        );
        assert_eq!(
            ch("\" fetch atleast one", "\" fetch at least one"),
            [(1, "at least".to_string())]
        );
        assert!(ch("\" the adress", "\"  the adress").is_empty());
    }

    #[test]
    fn keys_of_abap_fix_039() {
        set_british("behaviour\tbehavior\n");
        let k = |input: &str, ours: &str, theirs: &str| keys("ABAP-FIX-039", input, ours, theirs);
        let src = "\" the adress\nx = 1.\n";
        let fixed = "\" the address\nx = 1.\n";
        let out = compare("ABAP-FIX-039", src, fixed, fixed);
        assert_eq!((out.cleaner, out.origami, out.same), (1, 1, 1));
        assert!(out.diffs.is_empty());
        // code-like: ABAP Cleaner corrects a word in a comment that looks like code
        let code = "\" lv_x = adress.\nx = 1.\n";
        assert_eq!(k(code, code, "\" lv_x = address.\nx = 1.\n"), ["code-like"]);
        let typed = "\" adress TYPE string\nx = 1.\n";
        assert_eq!(
            k(typed, typed, "\" address TYPE string\nx = 1.\n"),
            ["code-like"]
        );
        // british
        let brit = "\" the behaviour\nx = 1.\n";
        assert_eq!(k(brit, brit, "\" the behavior\nx = 1.\n"), ["british"]);
        // ABAP Doc
        let doc = "\"! the adress\nx = 1.\n";
        assert_eq!(k(doc, doc, "\"! the address\nx = 1.\n"), ["abap-doc"]);
        // a TODO line in front of a literal, and in front of MESSAGE
        let lit = "x = 'adress'.\n";
        let todo = "\" TODO: check spelling: adress (ABAP cleaner)\n";
        assert_eq!(k(lit, lit, &format!("{todo}{lit}")), ["literal-todo"]);
        let msg = "\" the adress\nMESSAGE e001(zz).\n";
        assert_eq!(k(msg, msg, &format!("{todo}{msg}")), ["message-todo"]);
        // only origami corrects it
        assert_eq!(k(src, fixed, src), ["not-english"]);
        // another correction
        assert_eq!(k(src, fixed, "\" the adresse\nx = 1.\n"), [UNEXPLAINED]);
        // a word the comment is read with
        let case = "\" the adress\nx = 1.\n";
        assert_eq!(
            k(case, "\" the Address\nx = 1.\n", "\" the address\nx = 1.\n"),
            [UNEXPLAINED]
        );
    }
}
