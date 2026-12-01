//! ABAP-FIX-033: no end-of comments that repeat the opener.

use super::context::Blocks;
use super::terms::{fail, kind, lead_word, text};
use crate::{CommentChange, Edit, Transition, Violation};
use origami_abap::kinds::{PERIOD, PRAGMA};
use origami_syntax::{Placement, TriviaKind, TriviaPosition};

/// The closers whose blocks condition 4 does not limit.
const UNLIMITED: &[&str] = &[
    "ENDMETHOD",
    "ENDFUNCTION",
    "ENDFORM",
    "ENDMODULE",
    "ENDCLASS",
    "ENDINTERFACE",
];

/// The most statements that may stand between the opener and the closer
/// of a limited block (condition 4).
const LIMIT: usize = 20;

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit
        .comment_edit()
        .ok_or_else(|| fail("After: ABAP-FIX-033 makes comment edits only, not token edits"))?;
    if c.change != CommentChange::Remove {
        return Err(fail(
            "After: the end-of comment is removed, not changed or added",
        ));
    }
    if c.position != TriviaPosition::Trailing || c.index != 0 {
        return Err(fail(
            "Pattern 2: the comment is no end-of-line comment behind a token",
        ));
    }
    let s = step
        .statement_of(c.token)
        .ok_or_else(|| fail("Pattern 2: the comment trails no token of a statement"))?;
    let range = step.statements[s].clone();
    let p = c.token.0 as usize;
    if p + 1 != range.end || kind(step, p) != PERIOD {
        return Err(fail(
            "Pattern 2: the comment does not trail the period of its statement",
        ));
    }
    let comment = step
        .comments(c.token, TriviaPosition::Trailing)
        .next()
        .ok_or_else(|| fail("Pattern 2: no comment trails the period"))?;
    if !matches!(
        comment.kind,
        TriviaKind::Comment {
            placement: Placement::EndOfLine,
            ..
        }
    ) {
        return Err(fail("Pattern 2: the comment is no end-of-line comment"));
    }
    // Pattern 1.
    let lead = lead_word(step, &range).unwrap_or_default();
    if !lead.starts_with("END") {
        return Err(fail(format!(
            "Pattern 1: the statement's lead word `{lead}` does not start with `END`"
        )));
    }
    let blocks = Blocks::of(step)?;
    let o = blocks
        .opener(s)
        .ok_or_else(|| fail("Pattern 1: the structural pass pairs the statement with no opener"))?;
    // Pattern 2.
    let raw = comment.text(&step.text);
    let up = raw.to_ascii_uppercase();
    if ["\"!", "\"#", "\"\""].iter().any(|x| up.starts_with(x)) {
        return Err(fail(format!(
            "Pattern 2: `{raw}` is ABAP Doc, a pseudo comment or a `\"\"` comment"
        )));
    }
    // Pattern 3.
    let words: Vec<&str> = step.statements[o]
        .clone()
        .filter(|&i| !matches!(kind(step, i), PERIOD | PRAGMA))
        .map(|i| text(step, i))
        .collect();
    if !repeats(raw, &words) {
        return Err(fail(format!(
            "Pattern 3: `{raw}` does not repeat the tokens of the opener `{}`",
            words.join(" ")
        )));
    }
    // Pattern 4.
    let between = s - o - 1;
    if !UNLIMITED.contains(&lead.as_str()) && between > LIMIT {
        return Err(fail(format!(
            "Pattern 4: {between} statements stand between the opener and `{lead}`, more than {LIMIT}"
        )));
    }
    // The output: the comment is gone.
    match t.comment(edit) {
        Some((Some(_), None)) => Ok(()),
        _ => Err(fail("After: the comment still stands in the output")),
    }
}

/// Whether comment `raw` repeats the opener whose tokens without period and
/// pragmas are `words` (condition 3): c, the text without its `"`, without
/// blanks at both ends, without a trailing `.` to `....` and without any
/// blank, equals the texts of `words[i..=j]` joined, for i = 0 or 1, in any
/// letter case. The section removes the dots and the blanks in an order
/// that matters for `x. .`; the comment must repeat the opener read either
/// way.
fn repeats(raw: &str, words: &[&str]) -> bool {
    let body = raw.strip_prefix('"').unwrap_or(raw).trim_matches(' ');
    let no_blanks = |s: &str| s.replace(' ', "");
    let as_written = no_blanks(strip_dots(body));
    let blanks_first = no_blanks(body);
    let blanks_first = strip_dots(&blanks_first).to_string();
    [as_written, blanks_first].iter().all(|c| {
        !c.is_empty()
            && (0..2.min(words.len())).any(|i| {
                let mut joined = String::new();
                words[i..].iter().any(|w| {
                    joined.push_str(w);
                    joined.eq_ignore_ascii_case(c)
                })
            })
    })
}

/// `s` without a trailing `.`, `..`, `...` or `....`.
fn strip_dots(s: &str) -> &str {
    let dots = s.len() - s.trim_end_matches('.').len();
    &s[..s.len() - dots.min(4)]
}

#[cfg(test)]
mod tests {
    use super::{repeats, strip_dots};

    fn opener(o: &[&'static str]) -> Vec<&'static str> {
        o.to_vec()
    }

    #[test]
    fn the_longest_dot_suffix_goes_and_five_dots_leave_one() {
        for (s, rest) in [
            ("x", "x"),
            ("x.", "x"),
            ("x..", "x"),
            ("x...", "x"),
            ("x....", "x"),
            ("x.....", "x."),
            ("x......", "x.."),
            ("....", ""),
            (".....", "."),
        ] {
            assert_eq!(strip_dots(s), rest, "{s}");
        }
    }

    #[test]
    fn repeats_from_the_first_or_second_token() {
        let w = opener(&["IF", "<lft_tab>", "IS", "ASSIGNED"]);
        for c in [
            "\" IF <lft_tab> IS ASSIGNED.",
            "\" <lft_tab> IS ASSIGNED",
            "\"if <LFT_TAB> is assigned...",
            "\" IF <lft_tab>",
            "\"IF",
            "\" IF<lft_tab>ISASSIGNED",
            "\" IF <lft_tab>....",
        ] {
            assert!(repeats(c, &w), "{c}");
        }
        for c in [
            "\" IS ASSIGNED",
            "\" IF <lft_tab> IS ASSIGNED AND more",
            "\"",
            "\" ...",
            "\" IF <lft_tab>.....",
            "\" IF <lft",
        ] {
            assert!(!repeats(c, &w), "{c}");
        }
        let w = opener(&["FORM", "set_requests"]);
        assert!(repeats("\"set_requests", &w));
        let w = opener(&["IF", "x", "=", "'a b'"]);
        // Blanks inside a literal are part of its token.
        assert!(!repeats("\" IF x = 'a b'", &w));
        assert!(repeats("\" IF x =", &w));
        // `x. .`: the dots go before the blanks in one reading, after them
        // in the other; only a comment both readings take is taken.
        let w = opener(&["IF", "x"]);
        assert!(!repeats("\" IF x. .", &w));
        assert!(repeats("\" IF x ...", &w));
    }
}
