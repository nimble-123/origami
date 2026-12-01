//! ABAP-FIX-034: pragma instead of pseudo comment.
//!
//! The rule reports an edit unit: the created pragma in front of the
//! `PERIOD` or `COMMA` P, and the comment edit of the pseudo comment behind
//! P. The check judges each half alone, and each half also requires the
//! other one in the output, so that neither stands without its partner.

use super::context::min_release;
use super::terms::{Statement, fail, kind, text};
use crate::{CommentChange, Edit, Item, Release, Transition, Violation};
use origami_abap::kinds::{COLON, COMMA, PERIOD, PRAGMA};
use origami_syntax::{Placement, TokenIndex, TriviaKind, TriviaPosition};

/// The pairs of pseudo comment and pragma, read by the check itself from the
/// committed list (docs/REWRITES.md, ABAP-FIX-034).
const PAIRS: &str = include_str!("../../data/abap_slin_pragmas.tsv");

/// The rows of [`PAIRS`]: pseudo comment and pragma; lines starting with
/// `#` are comments.
fn rows() -> impl Iterator<Item = (&'static str, &'static str)> {
    PAIRS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let mut f = l.split('\t');
            match (f.next(), f.next(), f.next()) {
                (Some(id), Some(pragma), None) => Some((id, pragma)),
                _ => None,
            }
        })
}

/// The pragma of pseudo comment `id` when the list has exactly one row for
/// it (condition 3).
fn pragma_of(id: &str) -> Option<&'static str> {
    let mut found = rows().filter(|(i, _)| *i == id).map(|(_, p)| p);
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// A pseudo comment as condition 2 reads it: its ID and the text R after
/// it (empty when there is none).
fn parse(raw: &str) -> Result<(&str, &str), Violation> {
    let head = raw.get(..4).unwrap_or("");
    if !head.eq_ignore_ascii_case("\"#EC") {
        return Err(fail(format!(
            "Pattern 2: `{raw}` is no `\"#EC` pseudo comment"
        )));
    }
    let rest = raw[4..]
        .strip_prefix(' ')
        .ok_or_else(|| fail(format!("Pattern 2: no blank follows `\"#EC` in `{raw}`")))?;
    let end = rest
        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .unwrap_or(rest.len());
    let id = &rest[..end];
    if id.is_empty() {
        return Err(fail(format!(
            "Pattern 2: `{raw}` has no ID of upper-case letters, digits and `_` after one blank"
        )));
    }
    let tail = &rest[end..];
    if tail.is_empty() {
        return Ok((id, ""));
    }
    let r = tail.strip_prefix(' ').ok_or_else(|| {
        fail(format!(
            "Pattern 2: the ID of `{raw}` is followed by neither the end nor a blank"
        ))
    })?;
    // `" ` + R keeps the blanks in front of R in one reading and drops them
    // in another; such a comment is left to neither.
    if r.starts_with([' ', '\t']) {
        return Err(fail(format!(
            "Pattern 2: more than one blank follows the ID of `{raw}`; the text that stays is not settled"
        )));
    }
    Ok((id, r))
}

/// The code of a pragma token: its text after `##`, up to a `[`.
fn code(pragma: &str) -> &str {
    let c = pragma.strip_prefix("##").unwrap_or(pragma);
    c.split('[').next().unwrap_or(c)
}

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    min_release(t, Release::new(7, 2))?;
    let p = match edit.comment_edit() {
        Some(c) => {
            if c.position != TriviaPosition::Trailing || c.index != 0 {
                return Err(fail(
                    "Pattern 1: the comment is no end-of-line comment behind a token",
                ));
            }
            c.token.0 as usize
        }
        None => edit.range.start,
    };
    if p >= step.tokens().len() {
        return Err(fail("Pattern 1: the comment trails no token"));
    }
    // Pattern 1: a period, or a comma that ends an element of a chain.
    match kind(step, p) {
        PERIOD => {}
        COMMA => {
            let st = Statement::of(step, p)
                .ok_or_else(|| fail("Pattern 1: the comma is in no statement"))?;
            let chained = (st.range().start..p).any(|k| kind(step, k) == COLON);
            if !chained || st.in_bracket(p) {
                return Err(fail(
                    "Pattern 1: the comma ends no element of a chain (no colon in front of it, or inside a bracket)",
                ));
            }
        }
        _ => {
            return Err(fail(format!(
                "Pattern 1: the pseudo comment trails `{}`, not a period or a comma",
                text(step, p)
            )));
        }
    }
    let at = TokenIndex(p as u32);
    let comment = step
        .comments(at, TriviaPosition::Trailing)
        .next()
        .ok_or_else(|| fail("Pattern 1: no comment trails the period or comma"))?;
    if !matches!(
        comment.kind,
        TriviaKind::Comment {
            placement: Placement::EndOfLine,
            ..
        }
    ) {
        return Err(fail("Pattern 1: the comment is no end-of-line comment"));
    }
    // Patterns 2 and 3.
    let raw = comment.text(&step.text);
    let (id, r) = parse(raw)?;
    let pragma = pragma_of(id).ok_or_else(|| {
        fail(format!(
            "Pattern 3: `{id}` has not exactly one pragma in abap_slin_pragmas.tsv"
        ))
    })?;
    // Pattern 4: the part of the statement that P ends.
    let from = (0..p)
        .rev()
        .find(|&k| matches!(kind(step, k), PERIOD | COMMA | COLON))
        .map_or(0, |k| k + 1);
    if let Some(k) = (from..p)
        .find(|&k| kind(step, k) == PRAGMA && code(text(step, k)).eq_ignore_ascii_case(pragma))
    {
        return Err(fail(format!(
            "Pattern 4: the pragma `{}` already stands in the part the period or comma ends",
            text(step, k)
        )));
    }
    // After.
    let want_pragma = format!("##{}", pragma.to_ascii_uppercase());
    let want_comment = (!(r.is_empty() || r == ".")).then(|| format!("\" {r}"));
    match edit.comment_edit() {
        Some(c) => {
            let ok = match (&c.change, &want_comment) {
                (CommentChange::Remove, None) => true,
                (CommentChange::Text(x), Some(w)) => x == w,
                _ => false,
            };
            if !ok {
                return Err(fail(format!(
                    "After: `{raw}` must be {}; the edit makes {:?}",
                    want_comment
                        .as_deref()
                        .map_or("removed".to_string(), |w| format!("changed to `{w}`")),
                    c.change
                )));
            }
        }
        None => {
            let expected = [
                Item::New {
                    text: want_pragma.clone(),
                    glued: false,
                },
                Item::Kept {
                    token: at,
                    glued: true,
                },
            ];
            if edit.anchor != at || edit.range != (p..p + 1) || edit.with != expected {
                return Err(fail(format!(
                    "After: `{want_pragma}` must be created directly in front of `{}`; the edit at {} replaces {:?} by {:?}",
                    text(step, p),
                    edit.anchor.0,
                    edit.range,
                    edit.with
                )));
            }
        }
    }
    // The output holds both halves of the unit.
    let out_p = t
        .after_index(at)
        .ok_or_else(|| fail("After: the period or comma is missing in the output"))?;
    let made = (out_p.0 as usize)
        .checked_sub(1)
        .map(|k| TokenIndex(k as u32))
        .filter(|&k| t.after.token(k).kind == PRAGMA && t.after.token_text(k) == want_pragma);
    let Some(made) = made else {
        return Err(fail(format!(
            "After: `{want_pragma}` does not stand directly in front of the period or comma"
        )));
    };
    if t.created_pragma(edit).map(|(k, _)| k) != Some(made) {
        return Err(fail(
            "After: the pragma in front of the period or comma is not created with the pseudo comment",
        ));
    }
    let found = t
        .after
        .comments(out_p, TriviaPosition::Trailing)
        .next()
        .map(|c| c.text(&t.after.text));
    if found != want_comment.as_deref() {
        return Err(fail(format!(
            "After: behind the period or comma stands {found:?}, not {want_comment:?}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::terms::check_directly_at;
    use super::{code, parse, pragma_of, rows};
    use crate::{CommentChange, CommentEdit, Edit, Item, Release, Step};
    use origami_syntax::{TokenIndex, TriviaPosition};
    use std::collections::BTreeSet;

    /// The pragma edit at token `p` with `with`, and the comment edit
    /// `change` of the comment behind `p`.
    fn edits(p: usize, with: Vec<Item>, change: Option<CommentChange>) -> Vec<Edit> {
        let at = TokenIndex(p as u32);
        let mut all = vec![Edit {
            rule: "ABAP-FIX-034",
            anchor: at,
            range: p..p + 1,
            with,
        }];
        if let Some(change) = change {
            all.push(Edit::comment(
                "ABAP-FIX-034",
                CommentEdit {
                    token: at,
                    position: TriviaPosition::Trailing,
                    index: 0,
                    change,
                },
            ));
        }
        all
    }

    fn pragma(p: usize, glued: bool) -> Vec<Item> {
        vec![
            Item::New {
                text: "##NEEDED".into(),
                glued,
            },
            Item::Kept {
                token: TokenIndex(p as u32),
                glued: true,
            },
        ]
    }

    /// The check's message for `edits` on `src`, asked directly: the
    /// generic checks reject these first, so the pipeline never asks it.
    fn directly(src: &str, edits: impl Fn(&Step) -> Vec<Edit>) -> String {
        check_directly_at(src, Some(Release::new(7, 54)), edits, super::check)
            .unwrap_err()
            .message
    }

    #[test]
    fn rejects_what_the_generic_checks_reject_first() {
        let period = |s: &Step| s.tokens().len() - 1;
        // The pseudo comment left in place next to the new pragma.
        let m = directly("x = 1. \"#EC NEEDED\n", |s| {
            edits(period(s), pragma(period(s), false), None)
        });
        assert!(
            m.starts_with("After") && m.contains("behind the period"),
            "{m}"
        );
        // The pragma glued to the token in front of it.
        let m = directly("x = 1. \"#EC NEEDED\n", |s| {
            edits(
                period(s),
                pragma(period(s), true),
                Some(CommentChange::Remove),
            )
        });
        assert!(m.starts_with("After"), "{m}");
        // The pragma in front of the period, the pseudo comment behind the
        // comma.
        let m = directly(
            "DATA: a TYPE string, \"#EC NEEDED\n      b TYPE string.\n",
            |s| edits(period(s), pragma(period(s), false), None),
        );
        assert!(m.starts_with("Pattern 1"), "{m}");
        // The pragma behind a word, in mid-statement.
        let m = directly("x = a \"#EC NEEDED\n  && b.\n", |s| {
            let a = TokenIndex(2);
            assert_eq!(s.token_text(a), "a");
            edits(
                2,
                vec![
                    Item::Kept {
                        token: a,
                        glued: false,
                    },
                    Item::New {
                        text: "##NEEDED".into(),
                        glued: false,
                    },
                ],
                Some(CommentChange::Remove),
            )
        });
        assert!(m.starts_with("Pattern 1"), "{m}");
    }

    #[test]
    fn the_list_has_the_pairs_the_section_counts() {
        assert_eq!(rows().count(), 138);
        let ids: BTreeSet<&str> = rows().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), 137);
        let single = ids.iter().filter(|id| pragma_of(id).is_some()).count();
        assert_eq!(single, 136);
        assert_eq!(pragma_of("LIT_INCOMP"), None);
        assert_eq!(pragma_of("NOTEXT"), Some("NO_TEXT"));
        assert_eq!(pragma_of("NEEDED"), Some("NEEDED"));
        assert_eq!(pragma_of("CURS_PERF"), Some("CURSOR_LOST"));
        assert_eq!(pragma_of("ENHOK"), None);
        assert!(ids.iter().all(|id| !id.starts_with("CI_")));
    }

    #[test]
    fn parse_reads_id_and_rest() {
        assert_eq!(parse("\"#EC NEEDED").unwrap(), ("NEEDED", ""));
        assert_eq!(parse("\"#ec NEEDED").unwrap(), ("NEEDED", ""));
        assert_eq!(
            parse("\"#EC NOTEXT some text").unwrap(),
            ("NOTEXT", "some text")
        );
        assert_eq!(parse("\"#EC NOTEXT .").unwrap(), ("NOTEXT", "."));
        // `#EC` in any letter case; R as written, inner blanks kept.
        assert_eq!(parse("\"#Ec NEEDED").unwrap(), ("NEEDED", ""));
        assert_eq!(parse("\"#EC NOTEXT a  b").unwrap(), ("NOTEXT", "a  b"));
        for bad in [
            "\"#EC  NEEDED",
            "\"#ECNEEDED",
            "\"#EC needed",
            "\"#EC NEEDED.",
            "\"#EC NEEDED  text",
            "\"#EC *",
            "\" NEEDED",
            "\"#AU R",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn code_drops_the_parameters() {
        assert_eq!(code("##NEEDED"), "NEEDED");
        assert_eq!(code("##SHADOW[x]"), "SHADOW");
    }
}
