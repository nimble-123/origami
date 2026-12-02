//! The comparison of ABAP-FIX-038 with ABAP Cleaner's `CAMEL_CASE_NAME`, by
//! name part, keeping letter case (docs/REWRITES.md, "ABAP-FIX-038:
//! Known CDS names in CamelCase", "Differences from ABAP Cleaner 1.29.2",
//! and "ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side"). The rule changes
//! the letter case of words only, which the comparison of `fix-compare` for
//! the other rules removes (`norm`), so it cannot see it.
//!
//! The input and the two outputs are read as they are written (not
//! formatted, which would lower words without a lower-case letter and so
//! change parts that neither rule takes): their tokens are paired by
//! position, and each `WORD` is split at `-` into parts. The unit counted is
//! a part that a tool changes: for ABAP Cleaner any part whose letters
//! differ from the input, for origami a part that is in mixed case in the
//! output (every part the rule takes is, its spelling has a lower-case and an
//! upper-case letter; the other parts of a word in upper case that the rule
//! writes in lower case are no change of a name, the formatter would lower
//! them as well). A part that only ABAP Cleaner changes gets the first key
//! whose condition it meets; a part that only origami changes is
//! `no-context`; a part both change, but differently, is unexplained.
//!
//! The keys test their own conditions from the specification's definitions
//! over the committed tables, which are read from the files in
//! `crates/origami_fix/data/`, not from the rule's: the rule's code and its
//! check are not called.

use crate::fix_compare::UNEXPLAINED;
use crate::fix_compare_comments::{Difference, Outcome, comments};
use crate::root;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The two tables: the hash of a name in upper case (the upper 32 bits of
/// an entry) to its case bits (the lower 32 bits).
struct Tables {
    fields: HashMap<u32, u32>,
    views: HashMap<u32, u32>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        fields: load("abap_cleaner_field_names.txt"),
        views: load("abap_cleaner_view_names.txt"),
    })
}

fn load(file: &str) -> HashMap<u32, u32> {
    let path = root().join("crates/origami_fix/data").join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let v = u64::from_str_radix(l, 16).unwrap_or_else(|e| panic!("{file}: `{l}`: {e}"));
            ((v >> 32) as u32, v as u32)
        })
        .collect()
}

/// Java's `String.hashCode` of the part in upper case.
fn java_hash(part: &str) -> u32 {
    part.chars().fold(0u32, |h, c| {
        h.wrapping_mul(31)
            .wrapping_add(c.to_ascii_uppercase() as u32)
    })
}

/// The spelling of `part` when `table` knows it ("Data": the hash, and case
/// bits without the approval bit that are the length bit and the bits
/// below it).
fn spelling(table: &HashMap<u32, u32>, part: &str) -> Option<String> {
    let n = part.chars().count();
    if !(1..=30).contains(&n) || !part.is_ascii() {
        return None;
    }
    let bits = table.get(&java_hash(part))? & 0x7fff_ffff;
    if bits >> n != 1 {
        return None;
    }
    Some(
        part.chars()
            .enumerate()
            .map(|(i, c)| {
                if bits >> i & 1 == 1 {
                    c.to_ascii_uppercase()
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect(),
    )
}

/// A sure match ("Data"): a lower-case letter followed by an upper-case
/// letter, or an upper-case letter or digit followed by an upper-case and a
/// lower-case letter.
fn sure_match(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    c.windows(2)
        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
        || c.windows(3).any(|w| {
            (w[0].is_ascii_uppercase() || w[0].is_ascii_digit())
                && w[1].is_ascii_uppercase()
                && w[2].is_ascii_lowercase()
        })
}

fn mixed(part: &str) -> bool {
    part.chars().any(|c| c.is_ascii_lowercase()) && part.chars().any(|c| c.is_ascii_uppercase())
}

/// The key of a part that only ABAP Cleaner changes: `part` of the input,
/// the `p`-th of its word, becomes `new`.
fn key(part: &str, p: usize, new: &str) -> &'static str {
    let t = tables();
    if mixed(part) {
        return "deviation";
    }
    let field = spelling(&t.fields, part).filter(|s| s == new);
    if p == 0 {
        match spelling(&t.views, part).filter(|s| s == new) {
            Some(s) if !sure_match(&s) => "view-not-sure",
            Some(_) => UNEXPLAINED,
            None if field.is_some() => "head-field",
            None => UNEXPLAINED,
        }
    } else {
        match field {
            Some(s) if part.len() < 11 || !sure_match(&s) => "short",
            _ => UNEXPLAINED,
        }
    }
}

/// The line of byte `at` of `text`, from 1.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// The runs of letters, digits, `_` and `/` of a comment, which hold the
/// names of a commented-out row.
fn runs(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '/'))
        .filter(|r| !r.is_empty())
        .collect()
}

fn problem(why: &str) -> Outcome {
    Outcome {
        diffs: vec![(UNEXPLAINED, 0, "(file)".into(), why.into(), String::new())],
        ..Outcome::default()
    }
}

/// Compares the input with the output of origami's rule and that of ABAP
/// Cleaner, all three as written.
pub(crate) fn compare(input: &str, ours: &str, theirs: &str) -> Outcome {
    let (Some((ci, si)), Some((co, so)), Some((cc, sc))) =
        (comments(input), comments(ours), comments(theirs))
    else {
        return problem("(not readable)");
    };
    let (ti, to, tc) = (si.tokens(), so.tokens(), sc.tokens());
    if ti.len() != to.len() || ti.len() != tc.len() {
        return problem(&format!(
            "{} / {} / {} tokens",
            ti.len(),
            to.len(),
            tc.len()
        ));
    }
    let mut out = Outcome::default();
    let mut diff = |key, line, i: &str, o: &str, c: &str| {
        let d: Difference = (key, line, i.into(), o.into(), c.into());
        out.diffs.push(d);
    };
    let mut units = (0, 0, 0);
    for k in 0..ti.len() {
        let text = |s: &origami_fix::Step, k: usize| {
            s.token_text(origami_syntax::TokenIndex(k as u32))
                .to_string()
        };
        let (wi, wo, wc) = (text(&si, k), text(&so, k), text(&sc, k));
        let line = line_of(input, ti[k].start as usize);
        if ti[k].kind != origami_abap::kinds::WORD {
            if wi != wo || wi != wc || ti[k].kind != to[k].kind || ti[k].kind != tc[k].kind {
                diff(UNEXPLAINED, line, &wi, &wo, &wc);
            }
            continue;
        }
        if !wi.eq_ignore_ascii_case(&wo) || !wi.eq_ignore_ascii_case(&wc) {
            diff(UNEXPLAINED, line, &wi, &wo, &wc);
            continue;
        }
        let (pi, po, pc): (Vec<&str>, Vec<&str>, Vec<&str>) = (
            wi.split('-').collect(),
            wo.split('-').collect(),
            wc.split('-').collect(),
        );
        for p in 0..pi.len() {
            let (b, o, c) = (pi[p], po[p], pc[p]);
            // origami changes a name part when it writes it in mixed case
            let theirs_changed = c != b;
            let ours_changed = o != b && mixed(o);
            units.0 += usize::from(theirs_changed);
            units.1 += usize::from(ours_changed);
            match (ours_changed, theirs_changed) {
                (true, true) if o == c => units.2 += 1,
                (true, true) => diff(UNEXPLAINED, line, &wi, &wo, &wc),
                (true, false) => diff("no-context", line, &wi, &wo, &wc),
                (false, true) => diff(key(b, p, c), line, &wi, &wo, &wc),
                (false, false) => {}
            }
            // a part that is not a change of a name stays as written or
            // is in lower case, never another letter case
            if !ours_changed && o != b && o != b.to_ascii_lowercase() {
                diff(UNEXPLAINED, line, &wi, &wo, &wc);
            }
        }
    }
    // ABAP Cleaner also changes names in commented-out rows (`ProcessComments`)
    if ci.len() != co.len() || ci.len() != cc.len() {
        return problem("different numbers of comments");
    }
    for ((i, o), c) in ci.iter().zip(&co).zip(&cc) {
        if o.text != i.text {
            diff(UNEXPLAINED, i.line, &i.text, &o.text, &c.text);
        }
        if c.text == i.text {
            continue;
        }
        let (ri, rc) = (runs(&i.text), runs(&c.text));
        if ri.len() != rc.len() || !i.text.eq_ignore_ascii_case(&c.text) {
            diff(UNEXPLAINED, i.line, &i.text, &o.text, &c.text);
            continue;
        }
        for (a, b) in ri.iter().zip(&rc) {
            if a != b {
                units.0 += 1;
                diff("comment", i.line, a, a, b);
            }
        }
    }
    out.cleaner = units.0;
    out.origami = units.1;
    out.same = units.2;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(input: &str, ours: &str, theirs: &str) -> Vec<&'static str> {
        compare(input, ours, theirs)
            .diffs
            .iter()
            .map(|d| d.0)
            .collect()
    }

    #[test]
    fn the_lookup_reads_the_committed_tables() {
        let t = tables();
        assert_eq!(
            spelling(&t.fields, "countryname").as_deref(),
            Some("CountryName")
        );
        assert_eq!(
            spelling(&t.views, "/DMO/I_AGENCYTP").as_deref(),
            Some("/DMO/I_AgencyTP")
        );
        assert_eq!(spelling(&t.views, "countryname"), None);
        assert!(sure_match("I_CountryText"));
        assert!(!sure_match("/DMO/I_Carrier"));
    }

    #[test]
    fn parts_that_both_change_are_the_same() {
        let src = "lv = ls_x-countryname.\n";
        let o = compare(src, "lv = ls_x-CountryName.\n", "lv = ls_x-CountryName.\n");
        assert_eq!((o.cleaner, o.origami, o.same), (1, 1, 1));
        assert!(o.diffs.is_empty());
    }

    #[test]
    fn the_lowered_parts_of_a_word_in_upper_case_are_no_change() {
        let src = "lv = LS_X-COUNTRYNAME.\n";
        let o = compare(src, "lv = ls_x-CountryName.\n", "lv = LS_X-CountryName.\n");
        assert_eq!((o.cleaner, o.origami, o.same), (1, 1, 1));
        assert!(o.diffs.is_empty(), "{:?}", o.diffs);
    }

    #[test]
    fn a_part_that_only_one_tool_changes_has_its_key() {
        // a field name as the head
        assert_eq!(
            keys(
                "SORT lt BY countryname.\n",
                "SORT lt BY countryname.\n",
                "SORT lt BY CountryName.\n"
            ),
            ["head-field"]
        );
        // a component shorter than 11 characters
        assert_eq!(
            keys(
                "lv = ls_x-price.\n",
                "lv = ls_x-price.\n",
                "lv = ls_x-Price.\n"
            )
            .len(),
            1
        );
        // a part in mixed case
        assert_eq!(
            keys(
                "lv = ls_x-CountryNAME.\n",
                "lv = ls_x-CountryNAME.\n",
                "lv = ls_x-CountryName.\n"
            ),
            ["deviation"]
        );
        // a name only origami changes
        assert_eq!(
            keys(
                "lv = ls_x-countryname.\n",
                "lv = ls_x-CountryName.\n",
                "lv = ls_x-countryname.\n"
            ),
            ["no-context"]
        );
        // both change, differently
        assert_eq!(
            keys(
                "lv = ls_x-countryname.\n",
                "lv = ls_x-CountryName.\n",
                "lv = ls_x-COUNTRYName.\n"
            ),
            [UNEXPLAINED]
        );
    }

    #[test]
    fn a_change_in_a_comment_is_a_comment_key() {
        assert_eq!(
            keys(
                "lv = 1. \" ( countryname = 1 )\n",
                "lv = 1. \" ( countryname = 1 )\n",
                "lv = 1. \" ( CountryName = 1 )\n"
            ),
            ["comment"]
        );
        // origami changes no comment
        assert_eq!(
            keys("lv = 1. \" a\n", "lv = 1. \" b\n", "lv = 1. \" a\n"),
            [UNEXPLAINED]
        );
    }
}
