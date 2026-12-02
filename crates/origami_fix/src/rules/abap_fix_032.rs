//! ABAP-FIX-032: `"` instead of `*` for comment lines of text
//! (docs/REWRITES.md).

use crate::{CommentChange, CommentEdit, Edit, Step};
use origami_abap::kinds::PERIOD;
use origami_syntax::{CommentSyntax, Placement, TokenIndex, TriviaKind, TriviaPosition};

const ID: &str = "ABAP-FIX-032";

/// The first words (condition 6) that make a line look like code.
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

/// A blank of the code-like test: a blank or a tab.
pub(super) fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// A letter, a digit or `_` (Unicode letters and digits).
fn word_char(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric() || c == '_'
}

/// Whether the content `k` of a comment line looks like code (conditions 1
/// to 7).
pub(super) fn code_like(k: &str) -> bool {
    let chars: Vec<char> = k.chars().collect();
    let at = |i: isize| usize::try_from(i).ok().and_then(|i| chars.get(i)).copied();
    // 1
    if k.starts_with('"') {
        return true;
    }
    // 2
    for (i, _) in chars.iter().enumerate() {
        let rest: String = chars[i..].iter().collect();
        let before = at(i as isize - 1);
        for op in ["?=", "+=", "-=", "&&", "="] {
            if rest.starts_with(op) {
                let after = at((i + op.chars().count()) as isize);
                if before.is_none_or(blank) && after.is_none_or(blank) {
                    return true;
                }
            }
        }
        for op in ["->", "=>"] {
            if rest.starts_with(op) {
                let after = at((i + 2) as isize);
                if before.is_some_and(word_char) && after.is_some_and(word_char) {
                    return true;
                }
            }
        }
    }
    // 3
    for i in 1..chars.len() {
        if chars[i] == '(' && word_char(chars[i - 1]) {
            let after = chars.get(i + 1).copied();
            if after.is_none_or(|c| blank(c) || c == ')') {
                return true;
            }
        }
    }
    // 4
    for q in ['\'', '`', '|'] {
        if chars.iter().filter(|&&c| c == q).count() >= 2 {
            return true;
        }
    }
    // 5
    if k.starts_with('(') || k.ends_with(')') || k.ends_with(").") {
        return true;
    }
    // 6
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
    // 7
    if k.ends_with(['.', ',', ':'])
        && word.chars().count() >= 2
        && word
            .chars()
            .all(|c| c.is_uppercase() || c.is_numeric() || c == '_' || c == '-')
    {
        return true;
    }
    false
}

/// Whether the line is generated (the Workbench writes and regenerates it).
pub(super) fn generated(line: &str) -> bool {
    ["*\"", "*&", "* <SIGNATURE>", "* | ", "* +-"]
        .iter()
        .any(|p| line.starts_with(p))
        || line == "* |"
}

/// The text of a `*` line as `"` line, from T the text after the first `*`,
/// before the blanks common to the run are removed: the part of "After" that
/// reads one line.
fn separators(t: &str) -> String {
    let stars = t.chars().take_while(|&c| c == '*').count();
    let after = &t[stars..];
    let mut t = t.to_string();
    if after.chars().any(|c| c != '*' && c != ' ') && stars > 0 {
        t = after.to_string();
    }
    let trailing = t.chars().rev().take_while(|&c| c == '*').count();
    if trailing > 0 {
        let keep = t.len() - trailing;
        t = format!("{}{}", &t[..keep], "-".repeat(trailing));
    }
    t
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let text = &step.text;
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let line_of = |at: usize| line_starts.partition_point(|&s| s <= at) - 1;
    let first_tokens: Vec<usize> = step.statements.iter().map(|s| s.start).collect();
    let end = step.tokens().len();

    // Every comment line `*` with its token, index and line, in order; the
    // index counts all the comments leading the token.
    struct Line {
        token: usize,
        index: usize,
        line: usize,
        text: String,
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut counter: Option<(usize, usize)> = None;
    for c in step.stream.trivia.iter().filter(|c| c.is_comment()) {
        if c.position != TriviaPosition::Leading {
            continue;
        }
        let token = c.anchor.0 as usize;
        let index = match counter {
            Some((t, n)) if t == token => n,
            _ => 0,
        };
        counter = Some((token, index + 1));
        let star = matches!(
            c.kind,
            TriviaKind::Comment {
                syntax: CommentSyntax::AbapStar,
                placement: Placement::OwnLine,
            }
        );
        if star {
            lines.push(Line {
                token,
                index,
                line: line_of(c.start as usize),
                text: c.text(text).to_string(),
            });
        }
    }

    let mut out = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        // a run: consecutive lines leading the same token
        let mut e = k + 1;
        while e < lines.len()
            && lines[e].token == lines[k].token
            && lines[e].line == lines[e - 1].line + 1
        {
            e += 1;
        }
        let run = &lines[k..e];
        k = e;
        let token = run[0].token;
        // the token is the first of a statement, the end of the file, or a
        // statement's period, behind which `format` puts the lines
        // (ABAP-SPACE-001): they then lead the next statement
        let period = token != end && step.tokens()[token].kind == PERIOD;
        if token != end && !period && first_tokens.binary_search(&token).is_err() {
            continue;
        }
        if run.iter().any(|l| {
            let content = l.text[1..].trim_start_matches('*').trim_matches(blank);
            l.text.chars().any(char::is_control) || generated(&l.text) || code_like(content)
        }) {
            continue;
        }
        let ts: Vec<String> = run.iter().map(|l| separators(&l.text[1..])).collect();
        let min = ts
            .iter()
            .filter(|t| !t.is_empty())
            .map(|t| t.chars().take_while(|&c| c == ' ').count())
            .min()
            .unwrap_or(0);
        for (l, t) in run.iter().zip(&ts) {
            let t = &t[min.min(t.len())..];
            let new = if t.is_empty() {
                "\"".to_string()
            } else {
                format!("\" {t}")
            };
            out.push(Edit::comment(
                ID,
                CommentEdit {
                    token: TokenIndex(l.token as u32),
                    position: TriviaPosition::Leading,
                    index: l.index,
                    change: CommentChange::Text(new),
                },
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::rules::testing;

    /// `before` is rewritten to `after`, with the rule's check.
    #[track_caller]
    fn case(before: &str, after: &str) {
        testing::registered(ID, before, after);
    }

    #[track_caller]
    fn none(before: &str) {
        testing::registered(ID, before, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "* compute the total\nlv_total = lv_net + lv_tax.\n",
            "\" compute the total\nlv_total = lv_net + lv_tax.\n",
        );
        case("**** heading ****\nx = 1.\n", "\" heading ----\nx = 1.\n");
        case(
            "*****\n*   first\nx = 1.\n",
            "\" ----\n\"    first\nx = 1.\n",
        );
        case("*** x\n*text\nx = 1.\n", "\"  x\n\" text\nx = 1.\n");
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        for line in [
            "*    lo_contract_exp->assert_equals( lo_contract_act ).",
            "* call run(",
            "*&---------------------------------------------------------------------*",
            "*&      Form  create_fieldcat",
            "*\"  IMPORTING",
            "*\"     VALUE(IV_NAME) TYPE  STRING",
        ] {
            none(&format!("{line}\nx = 1.\n"));
        }
    }

    #[test]
    fn a_run_is_converted_as_a_whole_or_not_at_all() {
        // one code-like line keeps the run
        none("* some text\n* lv_x = 1.\n* more text\nx = 1.\n");
        // a blank line ends the run
        case(
            "* some text\n\n* lv_x = 1.\nx = 1.\n",
            "\" some text\n\n* lv_x = 1.\nx = 1.\n",
        );
        // a `"` line ends it too
        case(
            "* text one\n\" between\n* lv_x = 1.\nx = 1.\n",
            "\" text one\n\" between\n* lv_x = 1.\nx = 1.\n",
        );
        // in front of the end of the file
        case("x = 1.\n* the end of it\n", "x = 1.\n\" the end of it\n");
    }

    #[test]
    fn lines_inside_a_statement_and_blanks() {
        none("x = 1 +\n* inside\n  2.\n");
        case("*\n* a\nx = 1.\n", "\"\n\" a\nx = 1.\n");
        // the common blanks are removed
        case("*   a\n*     b\nx = 1.\n", "\" a\n\"   b\nx = 1.\n");
    }

    #[test]
    fn tabs_leave_the_run() {
        none("* some\ttext\nx = 1.\n");
        none("*\ttext\nx = 1.\n");
    }

    #[test]
    fn other_control_characters_leave_the_run() {
        for c in ['\r', '\u{b}', '\u{c}', '\u{1}', '\u{85}'] {
            none(&format!("* abc{c}def\n* more\nx = 1.\n"));
        }
    }

    #[test]
    fn lines_in_front_of_a_period_lead_the_next_statement() {
        // `format` puts the period in front of them (ABAP-SPACE-001)
        case("x = 1\n* note\n.\ny = 2.\n", "x = 1\n\" note\n.\ny = 2.\n");
        case("x = 1\n* note\n.\n", "x = 1\n\" note\n.\n");
        // a run of its own beside the lines that lead the next statement
        case(
            "x = 1\n* a\n.\n* b\ny = 2.\n",
            "x = 1\n\" a\n.\n\" b\ny = 2.\n",
        );
        none("x = 1\n* a = b\n.\n");
    }

    #[test]
    fn generated_lines() {
        none("* <SIGNATURE>------------------------------------------\nx = 1.\n");
        none("* | text\n* more text\nx = 1.\n");
        none("* +-------+\nx = 1.\n");
        none("* |\n* text\nx = 1.\n");
        none("*\" local interface\nx = 1.\n");
    }

    #[test]
    fn the_code_like_conditions() {
        for text in [
            "* \"comment\"",
            "* a = b",
            "* a ?= b",
            "* a += 1",
            "* a && b",
            "* lo->m",
            "* zcl_x=>m",
            "* call m( x )",
            "* call m( )",
            "* call m(",
            "* say 'hello'",
            "* say `hello`",
            "* say |hello|",
            "* (see below",
            "* see below)",
            "* see below).",
            "* DATA lv TYPE i",
            "* data lv",
            "* Data(lv) = 1",
            "* ENDIF.",
            "* PERFORM xyz",
            "* TEXT_ID.",
            "* ÄÖ,",
        ] {
            none(&format!("{text}\nx = 1.\n"));
        }
        // text that is not code-like
        for text in [
            "* a == b",
            "* dont use =>",
            "* the user's name",
            "* Data is stored here",
            "* result: ok",
            "* Das ist ein Text",
            "* A1B: text",
        ] {
            case(
                &format!("{text}\nx = 1.\n"),
                &format!("\" {}\nx = 1.\n", &text[2..]),
            );
        }
    }

    #[test]
    fn separators() {
        case("*** heading\nx = 1.\n", "\" heading\nx = 1.\n");
        case("* heading ***\nx = 1.\n", "\" heading ---\nx = 1.\n");
        case("*---------*\nx = 1.\n", "\" ----------\nx = 1.\n");
    }

    #[test]
    fn interaction_with_removals_and_splits() {
        // ABAP-FIX-022 leaves its comment lines in front of the next statement
        testing::together(
            &["ABAP-FIX-022", ID],
            None,
            "* explain\n.\nx = 1.\n",
            "\" explain\nx = 1.\n",
        );
        testing::together(
            &["ABAP-FIX-025", ID],
            None,
            "* the first\nDATA: a TYPE i,\n* the second\n      b TYPE i.\n",
            "\" the first\nDATA a TYPE i.\n\" the second\nDATA b TYPE i.\n",
        );
    }
}
