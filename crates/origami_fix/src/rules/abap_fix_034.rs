//! ABAP-FIX-034: pragma instead of pseudo comment (docs/REWRITES.md).

use super::terms::Terms;
use crate::{CommentChange, CommentEdit, Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::{TokenIndex, TriviaPosition};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const ID: &str = "ABAP-FIX-034";

/// The pairs of the system, `pseudo comment TAB pragma` per line.
const PAIRS: &str = include_str!("../../data/abap_slin_pragmas.tsv");

/// The pragma of each pseudo comment that has exactly one.
fn pragmas() -> &'static BTreeMap<&'static str, &'static str> {
    static MAP: OnceLock<BTreeMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut all: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for line in PAIRS.lines().filter(|l| !l.starts_with('#')) {
            if let Some((id, pragma)) = line.split_once('\t') {
                let list = all.entry(id.trim()).or_default();
                let pragma = pragma.trim();
                if !list.contains(&pragma) {
                    list.push(pragma);
                }
            }
        }
        all.into_iter()
            .filter_map(|(id, list)| match list[..] {
                [one] => Some((id, one)),
                _ => None,
            })
            .collect()
    })
}

/// The ID and the text R of a pseudo comment `"#EC ID R` (condition 2).
fn parse(comment: &str) -> Option<(&str, &str)> {
    let rest = comment
        .get(..4)
        .filter(|p| p.eq_ignore_ascii_case("\"#EC"))?;
    let _ = rest;
    let rest = comment[4..].strip_prefix(' ')?;
    let end = rest
        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .unwrap_or(rest.len());
    let (id, tail) = rest.split_at(end);
    if id.is_empty() {
        return None;
    }
    if tail.is_empty() {
        return Some((id, ""));
    }
    let r = tail.strip_prefix(' ')?;
    (!r.starts_with([' ', '\t'])).then_some((id, r))
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let pairs = pragmas();
    let mut out = Vec::new();
    for (p, _) in step.tokens().iter().enumerate() {
        if !matches!(terms.kind(p), PERIOD | COMMA) {
            continue;
        }
        let at = TokenIndex(p as u32);
        let Some(c) = step.comments(at, TriviaPosition::Trailing).next() else {
            continue;
        };
        let Some((id, r)) = parse(c.text(&step.text)) else {
            continue;
        };
        // 3
        let Some(&pragma) = pairs.get(id) else {
            continue;
        };
        let Some(s) = step.statement_of(at) else {
            continue;
        };
        let stmt = &step.statements[s];
        // 1
        if terms.kind(p) == COMMA {
            let colon = (stmt.start..p).any(|i| terms.kind(i) == COLON);
            if !colon || !terms.at_depth_0(stmt.start..stmt.end).contains(&p) {
                continue;
            }
        }
        // 4
        let from = (stmt.start..p)
            .rev()
            .find(|&i| matches!(terms.kind(i), PERIOD | COMMA | COLON))
            .map_or(stmt.start, |i| i + 1);
        let present = (from..p).any(|i| {
            terms.kind(i) == PRAGMA && {
                let t = terms.text(i);
                let code = t.trim_start_matches('#');
                let code = code.split('[').next().unwrap_or(code);
                code.eq_ignore_ascii_case(pragma)
            }
        });
        if present {
            continue;
        }
        out.push(Edit {
            rule: ID,
            anchor: at,
            range: p..p + 1,
            with: vec![
                Item::New {
                    text: format!("##{pragma}"),
                    glued: false,
                },
                Item::Kept {
                    token: at,
                    glued: true,
                },
            ],
        });
        let change = if r.is_empty() || r == "." {
            CommentChange::Remove
        } else {
            CommentChange::Text(format!("\" {r}"))
        };
        out.push(Edit::comment(
            ID,
            CommentEdit {
                token: at,
                position: TriviaPosition::Trailing,
                index: 0,
                change,
            },
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::Release;
    use crate::rules::testing;

    const NEW: Option<Release> = Some(Release::new(7, 54));

    #[track_caller]
    fn case(before: &str, after: &str) {
        testing::registered_at(ID, NEW, before, after);
    }

    #[track_caller]
    fn none(before: &str) {
        testing::registered_at(ID, NEW, before, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "DATA: a TYPE string, \"#EC NEEDED\n      b TYPE string.\n",
            "DATA: a TYPE string ##NEEDED,\n      b TYPE string.\n",
        );
        case(
            "lv_x = 'abc'. \"#EC NOTEXT some text\n",
            "lv_x = 'abc' ##NO_TEXT. \" some text\n",
        );
        case(
            "DATA d TYPE string. \"#EC NEEDED .\n",
            "DATA d TYPE string ##NEEDED.\n",
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("DATA: \"#EC NEEDED\n  c TYPE string.\n");
        none("SELECT carrid, \"#EC NEEDED\n       connid FROM spfli INTO TABLE @lt.\n");
        none("lv_x = 'abc'. \"#EC NOTEXT  some text\n");
        none("DATA e TYPE string ##needed. \"#EC NEEDED\n");
        none("CALL METHOD lo_x->m \"#EC CI_SUBRC\n  EXPORTING a = 1.\n");
        none("zcl_x=>m( 'a' ). \"#EC LIT_INCOMP\n");
    }

    #[test]
    fn the_ids() {
        // an ID of a shared pragma becomes that pragma
        case("x = 1. \"#EC CURS_PERF\n", "x = 1 ##CURSOR_LOST.\n");
        case("x = 1. \"#EC FB_RC\n", "x = 1 ##FM_SUBRC_OK.\n");
        // Code Inspector, the star, a lower-case ID, no ID, a test-class pseudo comment
        none("x = 1. \"#EC CI_SUBRC\n");
        none("x = 1. \"#EC *\n");
        none("x = 1. \"#EC needed\n");
        none("x = 1. \"#EC\n");
        none("x = 1. \"#EC NOSUCHID\n");
        none("x = 1. \"#AU Risk_Level Harmless\n");
        // the prefix in any letter case
        case("x = 1. \"#ec NEEDED\n", "x = 1 ##NEEDED.\n");
        // no pseudo comment behind a token that is no period or comma
        none("x = 1 \"#EC NEEDED\n  + 2.\n");
        none("DATA: \"#EC NEEDED\n  a TYPE i.\n");
    }

    #[test]
    fn commas() {
        // an element of a chain
        case(
            "DATA: a TYPE i, \"#EC NEEDED\n      b TYPE i.\n",
            "DATA: a TYPE i ##NEEDED,\n      b TYPE i.\n",
        );
        // a comma of a column list, a comma inside a bracket
        none("SELECT a, \"#EC NEEDED\n b FROM t INTO TABLE @lt.\n");
        none("DATA: a TYPE f VALUE f( 1, \"#EC NEEDED\n 2 ), b TYPE i.\n");
    }

    #[test]
    fn the_text_behind_the_id() {
        case("x = 1. \"#EC NEEDED text\n", "x = 1 ##NEEDED. \" text\n");
        none("x = 1. \"#EC NEEDED \t text\n");
        case("x = 1. \"#EC NEEDED  \n", "x = 1 ##NEEDED.  \n");
    }

    #[test]
    fn a_pragma_with_the_same_code() {
        none("DATA e TYPE string ##NEEDED. \"#EC NEEDED\n");
        none("DATA e TYPE string ##needed. \"#EC NEEDED\n");
        none("x = 1 ##NO_TEXT[x]. \"#EC NOTEXT\n");
        // another pragma, another part of the chain
        case(
            "DATA: a TYPE i ##NEEDED, b TYPE i. \"#EC NEEDED\n",
            "DATA: a TYPE i ##NEEDED, b TYPE i ##NEEDED.\n",
        );
        case(
            "x = 1 ##NO_TEXT. \"#EC NEEDED\n",
            "x = 1 ##NO_TEXT ##NEEDED.\n",
        );
    }

    #[test]
    fn the_release() {
        // below 7.02, or without a release, the rule does not run
        testing::registered_at(
            ID,
            Some(Release::new(7, 1)),
            "x = 1. \"#EC NEEDED\n",
            "x = 1. \"#EC NEEDED\n",
        );
        testing::registered_at(ID, None, "x = 1. \"#EC NEEDED\n", "x = 1. \"#EC NEEDED\n");
        testing::registered_at(
            ID,
            Some(Release::new(7, 2)),
            "x = 1. \"#EC NEEDED\n",
            "x = 1 ##NEEDED.\n",
        );
    }

    #[test]
    fn the_list_has_136_ids_with_one_pragma() {
        assert_eq!(pragmas().len(), 136);
        assert_eq!(pragmas()["NEEDED"], "NEEDED");
        assert_eq!(pragmas()["NOTEXT"], "NO_TEXT");
        assert!(!pragmas().contains_key("LIT_INCOMP"));
        assert_eq!(pragmas()["CURS_PERF"], "CURSOR_LOST");
    }

    #[test]
    fn pseudo_comments_are_read() {
        assert_eq!(parse("\"#EC NEEDED"), Some(("NEEDED", "")));
        assert_eq!(parse("\"#ec NEEDED"), Some(("NEEDED", "")));
        assert_eq!(
            parse("\"#EC NOTEXT some text"),
            Some(("NOTEXT", "some text"))
        );
        assert_eq!(parse("\"#EC NEEDED ."), Some(("NEEDED", ".")));
        assert_eq!(parse("\"#EC NOTEXT  some text"), None);
        assert_eq!(parse("\"#EC needed"), None);
        assert_eq!(parse("\"#ECNEEDED"), None);
        assert_eq!(parse("\"#EC"), None);
        assert_eq!(parse("\" text"), None);
    }
}
