//! The comparison of ABAP-FIX-032, 033 and 034 with ABAP Cleaner, by comment
//! (docs/REWRITES.md, "ABAP-FIX-032 to ABAP-FIX-037: ABAP Cleaner side"): the
//! rules change comments, not statements, so the statement comparison of
//! `fix-compare` does not see what they change. Each comment line of the
//! input (a `*` line for ABAP-FIX-032, an end-of comment behind a closer for
//! ABAP-FIX-033, a pseudo comment for ABAP-FIX-034) is looked up in the
//! outputs of both tools; the unit counted is that comment, and a comment that
//! only one tool changes is a difference with its key.
//!
//! Like the statement classifiers, each key tests its own condition from the
//! specification's definitions, read anew from the tokens; the rules are not
//! called.

use crate::fix_compare::UNEXPLAINED;
use origami_abap::kinds::*;
use origami_fix::Step;
use origami_syntax::{CommentSyntax, Placement, TriviaKind, TriviaPosition};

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
    line: usize,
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
    let (Some((i, si)), Some((o, _)), Some((c, _))) =
        (comments(input), comments(ours), comments(theirs))
    else {
        return file_problem("(not readable)".into());
    };
    match id {
        "ABAP-FIX-032" => compare_032(&i, &o, &c),
        "ABAP-FIX-033" => compare_033(&i, &si, &o, &c),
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
}
