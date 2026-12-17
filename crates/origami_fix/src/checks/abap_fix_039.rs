//! ABAP-FIX-039: typos in comments.
//!
//! The check reads the words of the comment's old text itself, looks each
//! up in the table built from the committed list, and compares the edit's
//! new text with the text it builds; it never takes a position from the
//! rule.

use super::abap_fix_032::{content_code_like, generated};
use super::terms::{fail, kind, lead_word, name_word};
use crate::{CommentChange, Edit, Transition, Violation};
use origami_abap::kinds::{OPAQUE, PRAGMA};
use origami_syntax::{CommentSyntax, TriviaKind, TriviaPosition};
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_general_category::{GeneralCategory, get_general_category};

/// The typos and their corrections, read by the check itself from the
/// committed list (docs/REWRITES.md, ABAP-FIX-039, "Data").
const TYPOS: &str = include_str!("../../data/abap_cleaner_typos.tsv");

/// Keys of the list that are British spellings, not typos: the section
/// excludes British English, but the list holds `colour` to `color`. Until
/// the document settles it, the check takes the stricter reading and
/// accepts no such correction. The same holds for the correct German and
/// French words the list holds as typos (`Ressource`, `ressources`, #273).
const BRITISH: &[&str] = &[
    "colour",
    "Colour",
    "ressource",
    "Ressource",
    "ressources",
    "Ressources",
];

/// The upper-case words of condition 8.
const CONTINUATIONS: &[&str] = &[
    "TYPE", "LIKE", "VALUE", "TO", "INTO", "FROM", "WHERE", "AND", "OR", "EQ", "NE", "IS",
];

/// The pairs of the list, in its order; lines starting with `#` are
/// comments. A line without exactly one tab or with an empty side is no
/// pair.
fn pairs() -> impl Iterator<Item = (&'static str, &'static str)> {
    TYPOS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| {
            let mut f = l.split('\t');
            match (f.next(), f.next(), f.next()) {
                (Some(typo), Some(fix), None) if !typo.is_empty() && !fix.is_empty() => {
                    Some((typo, fix))
                }
                _ => None,
            }
        })
}

/// `s` with its first character in upper case.
fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The table ("Data"): the pairs of the list, and for each pair whose typo
/// and correction have two or more characters and no blank, both with
/// their first letter in upper case, unless that typo is already a key or
/// equals that correction.
fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = HashMap::new();
        for (typo, fix) in pairs() {
            t.entry(typo.to_string()).or_insert_with(|| fix.to_string());
        }
        for (typo, fix) in pairs() {
            let long = |s: &str| s.chars().count() >= 2 && !s.contains(' ');
            if !(long(typo) && long(fix)) {
                continue;
            }
            let (typo, fix) = (upper_first(typo), upper_first(fix));
            if typo != fix && !t.contains_key(&typo) {
                t.insert(typo, fix);
            }
        }
        t
    })
}

/// A character that starts a word ("Words"): a letter (Lu, Ll, Lt, Lm,
/// Lo), a decimal digit (Nd), `-`, `_` or `/`.
fn starts_word(c: char) -> bool {
    use GeneralCategory::*;
    matches!(c, '-' | '_' | '/')
        || matches!(
            get_general_category(c),
            UppercaseLetter
                | LowercaseLetter
                | TitlecaseLetter
                | ModifierLetter
                | OtherLetter
                | DecimalNumber
        )
}

/// The words of `text` as byte ranges ("Words"): each starts at a character
/// of [`starts_word`] and runs while the characters are such characters or
/// `'`; one `'` at its end is not part of it.
fn words(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !starts_word(c) {
            continue;
        }
        let mut end = at + c.len_utf8();
        while let Some(&(k, n)) = chars.peek() {
            if !(starts_word(n) || n == '\'') {
                break;
            }
            end = k + n.len_utf8();
            chars.next();
        }
        // A `'` at the end is not part of the word; it starts none either.
        if text[..end].ends_with('\'') {
            end -= 1;
        }
        out.push(at..end);
    }
    out
}

/// `text` with every word that is a key of the table replaced by its
/// correction, every other character unchanged; `None` when no word is a
/// key. A key of [`BRITISH`] counts as none.
fn corrected(text: &str) -> Option<String> {
    let t = table();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let mut any = false;
    for w in words(text) {
        let word = &text[w.clone()];
        if BRITISH.contains(&word) {
            continue;
        }
        if let Some(fix) = t.get(word) {
            out.push_str(&text[from..w.start]);
            out.push_str(fix);
            from = w.end;
            any = true;
        }
    }
    out.push_str(&text[from..]);
    any.then_some(out)
}

/// A blank of condition 3: a space or a tab.
fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// The content K of a comment (condition 3): its text after its leading run
/// of `*`, or after its first `"`, without blanks and tabs at both ends.
fn content(text: &str) -> &str {
    let rest = match text.strip_prefix('"') {
        Some(r) => r,
        None => text.trim_start_matches('*'),
    };
    rest.trim_matches(blank)
}

/// The condition by which content `k` is code-like (conditions 1 to 7 of
/// ABAP-FIX-032, or 8), or `None`.
fn code_like(k: &str) -> Option<u8> {
    if let Some(n) = content_code_like(k) {
        return Some(n);
    }
    // 8. Split at blanks, every part has a blank or an end of K on both
    // sides.
    k.split(blank)
        .any(|w| CONTINUATIONS.contains(&w))
        .then_some(8)
}

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let c = edit
        .comment_edit()
        .ok_or_else(|| fail("After: ABAP-FIX-039 makes comment edits only, not token edits"))?;
    let CommentChange::Text(new) = &c.change else {
        return Err(fail(
            "After: the comment's text is changed, not the comment removed or added",
        ));
    };
    let comment = step
        .comments(c.token, c.position)
        .nth(c.index)
        .ok_or_else(|| fail("Pattern: the comment does not exist"))?;
    let old = comment.text(&step.text);
    // Only ABAP comments of the kinds `*` and `"`: ABAP Doc, pseudo
    // comments and CDS comments are no comments of this rule.
    let syntax = match comment.kind {
        TriviaKind::Comment { syntax, .. } => syntax,
        _ => return Err(fail("Pattern: the trivia is no comment")),
    };
    if !matches!(syntax, CommentSyntax::AbapStar | CommentSyntax::AbapQuote) {
        return Err(fail(format!(
            "Pattern 2: `{old}` is no `*` or `\"` comment ({syntax:?})"
        )));
    }
    // Pattern 1.
    let eof = c.token == step.stream.eof_anchor();
    if !eof && kind(step, c.token.0 as usize) == OPAQUE {
        return Err(fail(
            "Pattern 1: the comment is attached to a verbatim region",
        ));
    }
    if old.chars().any(|ch| ch.is_control() && ch != '\t') {
        return Err(fail(format!(
            "Pattern 1: `{}` holds a control character other than a tab",
            old.escape_debug()
        )));
    }
    // Pattern 2.
    if old.starts_with("\"!") || old.starts_with("\"#") {
        return Err(fail(format!(
            "Pattern 2: `{old}` is ABAP Doc or a pseudo comment"
        )));
    }
    if generated(old) {
        return Err(fail(format!("Pattern 2: `{old}` is a generated line")));
    }
    // Pattern 3.
    let k = content(old);
    if let Some(n) = code_like(k) {
        return Err(fail(format!(
            "Pattern 3: `{old}` is code-like (condition {n})"
        )));
    }
    // Pattern 4: a comment in front of `MESSAGE` (or in front of the
    // pragmas that come before it).
    if !eof && c.position == TriviaPosition::Leading {
        let i = c.token.0 as usize;
        if let Some(s) = step.statement_of(c.token) {
            let r = step.statements[s].clone();
            let lead = r.clone().find(|&p| kind(step, p) != PRAGMA);
            let message = lead.is_some_and(|p| {
                !name_word(step, p) && lead_word(step, &r).as_deref() == Some("MESSAGE")
            });
            if message && lead.is_some_and(|p| i <= p) {
                return Err(fail(format!(
                    "Pattern 4: `{old}` is a comment line in front of `MESSAGE`"
                )));
            }
        }
    }
    // Pattern 5 and After.
    let want = corrected(old).ok_or_else(|| {
        fail(format!(
            "Pattern 5: no word of `{old}` is a typo of the table"
        ))
    })?;
    if *new != want {
        return Err(fail(format!(
            "After: `{old}` must become `{want}`, the edit writes `{new}`"
        )));
    }
    // The output holds the corrected comment.
    match t.comment(edit) {
        Some((Some(_), Some(out))) if out.text(&t.after.text) == want => Ok(()),
        _ => Err(fail(format!(
            "After: the output does not hold the comment `{want}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::{TYPOS, code_like, content, corrected, pairs, table, words};
    use std::collections::HashSet;

    fn read(text: &str) -> Vec<&str> {
        words(text).into_iter().map(|w| &text[w]).collect()
    }

    #[test]
    fn the_list_is_the_committed_resource_with_its_notice() {
        let mut lines = TYPOS.lines();
        let notice = lines.next().unwrap();
        assert!(notice.starts_with('#'), "{notice}");
        for part in [
            "https://github.com/SAP/abap-cleaner",
            "v1.29.2",
            "frequent_typos_english.txt",
            "SPDX-License-Identifier: Apache-2.0",
            "2023 SAP SE or an SAP affiliate company and ABAP cleaner contributors",
            "without a correction left out",
        ] {
            assert!(notice.contains(part), "{part}");
        }
        // Every other line is a pair: a typo, one tab, a correction.
        let rest: Vec<&str> = lines.collect();
        assert_eq!(rest.len(), 617);
        assert_eq!(pairs().count(), 617);
        for l in &rest {
            assert!(!l.starts_with('#'), "{l}");
            assert_eq!(l.matches('\t').count(), 1, "{l}");
            assert!(l.is_ascii(), "{l}");
        }
    }

    #[test]
    fn the_table_has_what_the_section_counts() {
        let typos: Vec<&str> = pairs().map(|p| p.0).collect();
        let unique: HashSet<&str> = typos.iter().copied().collect();
        assert_eq!(unique.len(), 617, "a typo is listed twice");
        assert!(
            typos
                .iter()
                .all(|t| t.starts_with(|c: char| c.is_ascii_lowercase())),
            "a typo does not start with a lower-case letter"
        );
        let blank: Vec<_> = pairs().filter(|p| p.1.contains(' ')).collect();
        assert_eq!(blank, [("atleast", "at least"), ("doesnot", "does not")]);
        let marks: Vec<&str> = typos
            .iter()
            .copied()
            .filter(|t| t.contains(['\'', '-']))
            .collect();
        assert_eq!(
            marks,
            ["doen't", "does'nt", "dont't", "havn't", "non-existant"]
        );
        let case_only = pairs()
            .filter(|(t, f)| t != f && t.eq_ignore_ascii_case(f))
            .count();
        assert_eq!(case_only, 15);
        let t = table();
        assert_eq!(t.len(), 1217);
        assert_eq!(t.len() - 617, 600);
        assert_eq!(t.get("adress").map(String::as_str), Some("address"));
        assert_eq!(t.get("Adress").map(String::as_str), Some("Address"));
        assert_eq!(t.get("french").map(String::as_str), Some("French"));
        assert_eq!(t.get("doesnt").map(String::as_str), Some("doesn't"));
        assert_eq!(t.get("Doesnt").map(String::as_str), Some("Doesn't"));
        // Not formed: an upper-case pair equal on both sides, one with a
        // blank; a word is looked up in its letter case.
        for k in ["French", "Monday", "Atleast", "Doesnot", "ADRESS", "aDRESS"] {
            assert!(!t.contains_key(k), "{k}");
        }
    }

    #[test]
    fn no_correction_is_a_key_whole_or_word_by_word() {
        // Stability (F.8) rests on this.
        let t = table();
        for (key, fix) in t {
            assert!(!t.contains_key(fix), "{key} -> {fix}");
            for w in read(fix) {
                assert!(!t.contains_key(w), "{key} -> {fix}: {w}");
            }
        }
    }

    #[test]
    fn every_key_reads_as_one_word() {
        for key in table().keys() {
            assert_eq!(read(key), [key.as_str()], "{key}");
        }
    }

    #[test]
    fn words_as_text_reader_reads_them() {
        assert_eq!(
            read("\" the adress is seperate"),
            ["the", "adress", "is", "seperate"]
        );
        assert_eq!(
            read("* lv_adress, /dmo/adress ls_x-adress"),
            ["lv_adress", "/dmo/adress", "ls_x-adress"]
        );
        // `'` inside a word, but not at its start, and one at its end not.
        assert_eq!(read("\" doesn't 'quoted' x''"), ["doesn't", "quoted", "x'"]);
        // Letters and decimal digits of Unicode; `²` (No) and `Ⅻ` (Nl)
        // separate words, `٣` (Nd) and `ʰ` (Lm) do not.
        assert_eq!(
            read("adress² adress٣ Ⅻadress xʰy"),
            ["adress", "adress٣", "adress", "xʰy"]
        );
        // A combining mark (Mn) is no letter.
        assert_eq!(read("adre\u{301}ss"), ["adre", "ss"]);
        assert_eq!(read("--x__ - ' ''"), ["--x__", "-"]);
    }

    #[test]
    fn corrected_replaces_whole_keys_only() {
        let c = |s: &str| corrected(s);
        assert_eq!(
            c("\" the adress is seperate").as_deref(),
            Some("\" the address is separate")
        );
        assert_eq!(
            c("* Fetch xml contents atleast for 1 time").as_deref(),
            Some("* Fetch xml contents at least for 1 time")
        );
        assert_eq!(
            c("\" cx_x doesnt exist on 740sp05").as_deref(),
            Some("\" cx_x doesn't exist on 740sp05")
        );
        assert_eq!(
            c("\" Adress, adress; adress").as_deref(),
            Some("\" Address, address; address")
        );
        // A `'` at the end is not part of the word.
        assert_eq!(c("\" 'adress'").as_deref(), Some("\" 'address'"));
        assert_eq!(c("\" lv_adress, ADRESS"), None);
        assert_eq!(c("\" the behaviour of the module"), None);
        // The stricter reading of `colour`: a key of the table, but a
        // British spelling, so not corrected.
        for k in super::BRITISH {
            assert!(table().contains_key(*k), "{k}");
        }
        assert_eq!(c("\" the colour"), None);
        assert_eq!(c("\" Die Ressource ist gesperrt"), None);
        assert_eq!(
            c("\" the Colour adress").as_deref(),
            Some("\" the Colour address")
        );
    }

    #[test]
    fn content_and_condition_8() {
        assert_eq!(content("*   adress TYPE string,"), "adress TYPE string,");
        assert_eq!(content("\"\t x \t"), "x");
        assert_eq!(content("\" * x"), "* x");
        assert_eq!(content("**** x ****"), "x ****");
        for k in [
            "adress TYPE string,",
            "TYPE x",
            "x LIKE",
            "IS",
            "a\tAND\tb",
            "x FROM y",
        ] {
            assert_eq!(code_like(k), Some(8), "{k}");
        }
        for k in [
            "type of the adress",
            "the TYPEs",
            "x (TO) y",
            "TO-DO list",
            "x IS, y",
            "Is it",
        ] {
            assert_eq!(code_like(k), None, "{k}");
        }
        assert_eq!(code_like("lv_x = adress."), Some(2));
    }
}
