//! ABAP-FIX-032: `"` instead of `*` for comment lines of text.
//!
//! A rule converts a run of `*` lines as a whole or not at all; each line is
//! its own comment edit. The check of one line therefore derives the run it
//! belongs to, tests every line of it, and requires every line of the run to
//! stand converted in the output, so that one line converted alone fails.

use super::terms::{fail, kind};
use crate::{CommentChange, Edit, Transition, Violation};
use origami_abap::kinds::{OPAQUE, PERIOD};
use origami_syntax::{CommentSyntax, Placement, Trivia, TriviaKind, TriviaPosition};

/// The first words of condition 6, compared in all upper or all lower case.
const CODE_WORDS: &[&str] = &[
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

/// The starts of a generated line, read on its whole text.
const GENERATED: &[&str] = &["*\"", "*&", "* <SIGNATURE>", "* | ", "* +-"];

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit
        .comment_edit()
        .ok_or_else(|| fail("After: ABAP-FIX-032 makes comment edits only, not token edits"))?;
    let CommentChange::Text(new) = &c.change else {
        return Err(fail(
            "After: a `*` line of a run is changed into a `\"` line, not removed or added",
        ));
    };
    if c.position != TriviaPosition::Leading {
        return Err(fail(
            "Pattern: the comment trails its token; a run leads a statement",
        ));
    }
    // The run leads the first token of a statement, the end of the file,
    // or a statement's period (`format` puts the lines behind it, where
    // they lead the next statement).
    let eof = c.token == step.stream.eof_anchor();
    if !eof {
        let i = c.token.0 as usize;
        let s = step
            .statement_of(c.token)
            .ok_or_else(|| fail("Pattern: the comment's token is in no statement"))?;
        let period = i + 1 == step.statements[s].end && kind(step, i) == PERIOD;
        if step.statements[s].start != i && !period {
            return Err(fail(
                "Pattern: a `*` line inside a statement is in no run (it leads no first token of a statement)",
            ));
        }
        if kind(step, i) == OPAQUE {
            return Err(fail("Pattern: the comment leads a verbatim region"));
        }
    }
    let leading: Vec<&Trivia> = step.comments(c.token, TriviaPosition::Leading).collect();
    let me = *leading
        .get(c.index)
        .ok_or_else(|| fail("Pattern: the comment does not exist"))?;
    if !star_line(me) {
        return Err(fail("Pattern: the comment is no `*` comment line"));
    }
    // The run: the `*` lines on consecutive lines around it.
    let line = |tr: &Trivia| {
        step.text.as_bytes()[..tr.start as usize]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
    };
    let joined = |a: &Trivia, b: &Trivia| star_line(a) && star_line(b) && line(a) + 1 == line(b);
    let mut lo = c.index;
    while lo > 0 && joined(leading[lo - 1], leading[lo]) {
        lo -= 1;
    }
    let mut hi = c.index;
    while hi + 1 < leading.len() && joined(leading[hi], leading[hi + 1]) {
        hi += 1;
    }
    let run: Vec<&str> = leading[lo..=hi]
        .iter()
        .map(|tr| tr.text(&step.text))
        .collect();
    for l in &run {
        if generated(l) {
            return Err(fail(format!(
                "Pattern: the run holds the generated line `{l}`"
            )));
        }
        if let Some(n) = code_like(l) {
            return Err(fail(format!(
                "Pattern: the run holds the code-like line `{l}` (condition {n})"
            )));
        }
    }
    let expected = after_texts(&run)?;
    let mine = &expected[c.index - lo];
    if new != mine {
        return Err(fail(format!(
            "After: `{}` must become `{mine}`, the edit writes `{new}`",
            run[c.index - lo]
        )));
    }
    // The whole run stands converted in the output.
    let out_token = if eof {
        t.after.stream.eof_anchor()
    } else {
        t.after_index(c.token)
            .ok_or_else(|| fail("the comment's token is missing in the output"))?
    };
    let out: Vec<&Trivia> = t
        .after
        .comments(out_token, TriviaPosition::Leading)
        .collect();
    if out.len() != leading.len() {
        return Err(fail(
            "After: the comment lines in front of the token changed in number",
        ));
    }
    for (k, want) in (lo..=hi).zip(&expected) {
        let found = out[k].text(&t.after.text);
        if found != want {
            return Err(fail(format!(
                "After: the run is converted as a whole; its line `{}` is `{found}` in the output, not `{want}`",
                run[k - lo]
            )));
        }
    }
    Ok(())
}

/// A `*` comment line.
fn star_line(tr: &Trivia) -> bool {
    matches!(
        tr.kind,
        TriviaKind::Comment {
            syntax: CommentSyntax::AbapStar,
            placement: Placement::OwnLine,
        }
    )
}

/// A blank for the conditions: a space or a tab.
fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// A letter, a digit or `_`: a letter is Alphabetic, a digit of the general
/// categories Nd, Nl or No (Rust's `is_alphanumeric`).
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether line `l` is generated: one of the starts, or exactly `* |` (the
/// line `* | ` with its trailing blank lost).
pub(super) fn generated(l: &str) -> bool {
    GENERATED.iter().any(|g| l.starts_with(g)) || l == "* |"
}

/// The first condition by which line `l` is code-like, or `None`.
fn code_like(l: &str) -> Option<u8> {
    content_code_like(l.trim_start_matches('*').trim_matches(blank))
}

/// The first of the conditions 1 to 7 that holds for the content `ks` of a
/// comment (without blanks at both ends), or `None`. ABAP-FIX-039 tests its
/// comments by them too.
pub(super) fn content_code_like(ks: &str) -> Option<u8> {
    let k: Vec<char> = ks.chars().collect();
    // 1.
    if k.first() == Some(&'"') {
        return Some(1);
    }
    // 2.
    let at = |p: usize, op: &str| {
        p + op.len() <= k.len() && k[p..].iter().zip(op.chars()).all(|(a, b)| *a == b)
    };
    let blank_at = |p: Option<usize>| p.is_none_or(|p| p >= k.len() || blank(k[p]));
    let word_at = |p: Option<usize>| p.is_some_and(|p| p < k.len() && word_char(k[p]));
    for p in 0..k.len() {
        for op in ["=", "?=", "+=", "-=", "&&"] {
            let n = op.len();
            if at(p, op) && blank_at(p.checked_sub(1)) && blank_at(Some(p + n)) {
                return Some(2);
            }
        }
        for op in ["->", "=>"] {
            if at(p, op) && word_at(p.checked_sub(1)) && word_at(Some(p + 2)) {
                return Some(2);
            }
        }
    }
    // 3. The end of K counts as the blank after `(`: trimming removed it.
    for p in 1..k.len() {
        if k[p] == '(' && word_char(k[p - 1]) && k.get(p + 1).is_none_or(|&n| blank(n) || n == ')')
        {
            return Some(3);
        }
    }
    // 4.
    if ['\'', '`', '|']
        .iter()
        .any(|q| k.iter().filter(|c| *c == q).count() >= 2)
    {
        return Some(4);
    }
    // 5.
    if ks.starts_with('(') || ks.ends_with(')') || ks.ends_with(").") {
        return Some(5);
    }
    // 6.
    let first = ks.split(blank).next().unwrap_or("");
    let bare = first.strip_suffix(['.', ',', ':']).unwrap_or(first);
    let cased = bare == bare.to_uppercase() || bare == bare.to_lowercase();
    if cased && CODE_WORDS.iter().any(|w| w.eq_ignore_ascii_case(bare)) {
        return Some(6);
    }
    let upper = ks.to_ascii_uppercase();
    if ["DATA(", "FINAL(", "FIELD-SYMBOL("]
        .iter()
        .any(|p| upper.starts_with(p))
    {
        return Some(6);
    }
    // 7.
    let ends = ks.ends_with(['.', ',', ':']);
    let chars: Vec<char> = bare.chars().collect();
    let shaped = chars.len() >= 2
        && chars
            .iter()
            .all(|&c| c.is_uppercase() || c.is_numeric() || c == '_' || c == '-');
    if ends && shaped {
        return Some(7);
    }
    None
}

/// The new texts of the lines of a run ("After"): with T the text after
/// the first `*`, a leading run of `*` removed when T holds a character
/// other than `*` and blank after it, a trailing run of `*` replaced by as
/// many `-`, then the smallest indentation of a non-empty line removed from
/// each; `" ` and T, or `"` for an empty T.
fn after_texts(run: &[&str]) -> Result<Vec<String>, Violation> {
    let mut ts = Vec::with_capacity(run.len());
    for l in run {
        // A tab is a blank to one reading and not to another, and no
        // control character is taken into a new text; the run is left.
        if l.chars().any(char::is_control) {
            return Err(fail(format!(
                "Pattern: the line `{}` holds a control character (a tab, a carriage return or another)",
                l.escape_debug()
            )));
        }
        let mut t = l[1..].to_string();
        let stars = t.len() - t.trim_start_matches('*').len();
        if stars > 0 && t[stars..].chars().any(|c| c != '*' && c != ' ') {
            t.drain(..stars);
        }
        let trailing = t.len() - t.trim_end_matches('*').len();
        if trailing > 0 {
            t.truncate(t.len() - trailing);
            t.push_str(&"-".repeat(trailing));
        }
        ts.push(t);
    }
    let indent = |t: &String| t.len() - t.trim_start_matches(' ').len();
    let cut = ts
        .iter()
        .filter(|t| !t.is_empty())
        .map(indent)
        .min()
        .unwrap_or(0);
    Ok(ts
        .into_iter()
        .map(|t| {
            if t.is_empty() {
                "\"".to_string()
            } else {
                format!("\" {}", &t[cut..])
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly;
    use super::{after_texts, code_like, generated};
    use crate::{CommentChange, CommentEdit, Edit, Step};
    use origami_syntax::{TokenIndex, TriviaPosition};

    #[test]
    fn rejects_an_empty_line_written_with_a_blank() {
        // The lexer drops the blank, so the generic checks reject this
        // first (F.4); asked directly, the check must reject it too. Only
        // that line's edit is asked: the generic failure leaves no output
        // to compare the rest of the run with.
        let edits = |_: &Step| {
            [(1, "\" ")]
                .into_iter()
                .map(|(index, text)| {
                    Edit::comment(
                        "ABAP-FIX-032",
                        CommentEdit {
                            token: TokenIndex(0),
                            position: TriviaPosition::Leading,
                            index,
                            change: CommentChange::Text(text.into()),
                        },
                    )
                })
                .collect()
        };
        let m = check_directly("* a\n*\nx = 1.\n", edits, super::check)
            .unwrap_err()
            .message;
        assert!(m.starts_with("After"), "{m}");
    }

    /// The check asked directly about edits that change the leading `*`
    /// lines of the token `token` of `src` into `texts`.
    fn asked(src: &str, token: u32, texts: &[&str]) -> Result<(), String> {
        let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
        let edits = |_: &Step| {
            texts
                .iter()
                .enumerate()
                .map(|(index, text)| {
                    Edit::comment(
                        "ABAP-FIX-032",
                        CommentEdit {
                            token: TokenIndex(token),
                            position: TriviaPosition::Leading,
                            index,
                            change: CommentChange::Text(text.clone()),
                        },
                    )
                })
                .collect()
        };
        check_directly(src, edits, super::check).map_err(|v| v.message)
    }

    #[test]
    fn accepts_a_run_in_front_of_a_period() {
        // The lines lead the period (token 3); `format` puts the period in
        // front of them, where they lead the next statement.
        assert_eq!(asked("x = 1\n* note\n.\ny = 2.\n", 3, &["\" note"]), Ok(()));
        assert_eq!(asked("x = 1\n* a\n* b\n.\n", 3, &["\" a", "\" b"]), Ok(()));
        // Any other token inside a statement still leads no run.
        let m = asked("x = 1\n* note\n+ 2.\n", 3, &["\" note"]).unwrap_err();
        assert!(m.starts_with("Pattern"), "{m}");
    }

    #[test]
    fn rejects_a_run_with_a_control_character() {
        for c in ['\t', '\r', '\u{b}', '\u{c}', '\u{1}'] {
            let src = format!("* abc{c}def\nx = 1.\n");
            let new = format!("\" abc{c}def");
            let m = asked(&src, 0, &[&new]).unwrap_err();
            assert!(m.starts_with("Pattern"), "{c:?}: {m}");
        }
    }

    #[test]
    fn code_like_by_each_condition() {
        for (l, n) in [
            ("* \"lv_x = 1.", 1),
            ("*    lo_contract_exp->assert_equals( lo_contract_act ).", 2),
            ("* a = b", 2),
            ("* total += 1", 2),
            ("* x ?= y", 2),
            ("* a && b", 2),
            ("* =", 2),
            // The start and the end of K count as blanks next to `=`.
            ("* = b", 2),
            ("* a =", 2),
            ("* a\t= b", 2),
            ("* zcl_x=>run", 2),
            ("* call run( ) here", 3),
            ("* call run()", 3),
            ("* call run(", 3),
            ("* the value 'X' is set", 4),
            ("* don't touch, it's fine", 4),
            ("* use `abc` here", 4),
            ("* a |template| here", 4),
            ("* (see below", 5),
            ("* see the note (below)", 5),
            ("* see the note (below).", 5),
            ("* DATA lv_x TYPE i", 6),
            ("* data lv_x type i", 6),
            ("* IF.", 6),
            ("* endloop", 6),
            ("* data(lv_x) TYPE i", 6),
            ("* FINAL(x) TYPE i", 6),
            ("* FIELD-SYMBOL(<x>) TYPE i", 6),
            ("* TODO: rework.", 7),
            ("* LV_X.", 7),
            ("* ZCL_X-COMP, the field,", 7),
            // Unicode: upper-case letters, digits of Nd and No.
            ("* ÄÖ_1.", 7),
            ("* ٣٤.", 7),
            ("* ²³:", 7),
            // No upper-case letter is needed.
            ("* 10:", 7),
            ("* --,", 7),
            ("* 1_-.", 7),
            ("* ä = b", 2),
            ("* über( x", 3),
        ] {
            assert_eq!(code_like(l), Some(n), "{l}");
        }
    }

    #[test]
    fn text_is_not_code_like() {
        for l in [
            "* compute the total",
            "**** heading ****",
            "* Data of the header",
            "* If the total is zero, stop",
            "* a=b without blanks",
            "* a <= b",
            "* a == b",
            "* a >= b, a =< b",
            "* a =: b",
            "* go -> there",
            "* ->x",
            "* x=>",
            "* -> x",
            // One character, or a trailing character only.
            "* 1.",
            "* -:",
            "* 10 is the count",
            "* see run(x) now",
            "* one 'quote only",
            "* TODO rework this",
            "* X.",
            "* Ab: text.",
            "* ends with a dot.",
            "*",
            "*****",
        ] {
            assert_eq!(code_like(l), None, "{l}");
        }
    }

    #[test]
    fn generated_lines() {
        for l in [
            "*\"  IMPORTING",
            "*&---------------------------------------------------------------------*",
            "* <SIGNATURE>---",
            "* | text",
            "* |",
            "* +-----+",
        ] {
            assert!(generated(l), "{l}");
        }
        for l in ["* |x", "*  | text", "* compute", "**&"] {
            assert!(!generated(l), "{l}");
        }
    }

    #[test]
    fn after_texts_follow_the_defaults() {
        let t = |run: &[&str]| after_texts(run).unwrap();
        assert_eq!(t(&["* compute the total"]), ["\" compute the total"]);
        assert_eq!(t(&["**** heading ****"]), ["\" heading ----"]);
        assert_eq!(t(&["*"]), ["\""]);
        assert_eq!(t(&["*****"]), ["\" ----"]);
        assert_eq!(t(&["*text"]), ["\" text"]);
        assert_eq!(
            t(&["*   first", "*     indented", "*", "*   last"]),
            ["\" first", "\"   indented", "\"", "\" last"]
        );
        assert_eq!(t(&["* ** x **"]), ["\" ** x --"]);
        assert_eq!(t(&["*** x"]), ["\" x"]);
        assert!(after_texts(&["*\tx"]).is_err());
    }
}
