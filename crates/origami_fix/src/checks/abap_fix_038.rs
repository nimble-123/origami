//! ABAP-FIX-038: known CDS names in CamelCase.
//!
//! The check reads the old word itself, splits it into its parts, looks
//! each up in ABAP Cleaner's name tables with a hash of its own, and
//! compares the edit's new word with the word it builds ("Run-time check
//! (F.3)"); it never takes a part or a spelling from the rule. The tables
//! are the committed files, which `build.rs` converts into sorted 64-bit
//! values (feature `cds-names`).

use super::terms::{fail, glued, kind, text};
use crate::{Edit, Item, Transition, Violation};
use origami_abap::kinds::{PRAGMA, SELECTOR, WORD};
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;

/// The field table: the values of `data/abap_cleaner_field_names.txt`,
/// 8 bytes each in little-endian order, sorted (see `build.rs`).
static FIELDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/abap_cleaner_field_names.bin"));
/// The view table, as [`FIELDS`].
static VIEWS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/abap_cleaner_view_names.bin"));

/// Bit 31 of the case bits: the name is approved.
const APPROVED: u32 = 1 << 31;

/// The `i`-th value of `table`.
fn value(table: &[u8], i: usize) -> u64 {
    let mut b = [0; 8];
    b.copy_from_slice(&table[i * 8..i * 8 + 8]);
    u64::from_le_bytes(b)
}

/// The case bits of the entry of `table` whose upper 32 bits are `hash`.
fn entry(table: &[u8], hash: u32) -> Option<u32> {
    let (mut lo, mut hi) = (0, table.len() / 8);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let v = value(table, mid);
        match ((v >> 32) as u32).cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => return Some(v as u32),
        }
    }
    None
}

/// h(P): Java's `String.hashCode` of `p` with `a` to `z` in upper case, as
/// an unsigned 32-bit number.
fn hash(p: &str) -> u32 {
    p.bytes().fold(0u32, |h, b| {
        h.wrapping_mul(31)
            .wrapping_add(u32::from(b.to_ascii_uppercase()))
    })
}

/// S(P) when `p` is known in `table` ("Data"): its i-th character in upper
/// case where bit i−1 of the case bits is set, in lower case where not;
/// `None` when no entry has h(P), or the entry's case bits (approval
/// cleared) are not 2^n plus a sum of lower powers, n the length of `p`.
fn spelling(table: &[u8], p: &str) -> Option<String> {
    let n = p.len();
    if !(1..=30).contains(&n) || !p.is_ascii() {
        return None;
    }
    let bits = entry(table, hash(p))? & !APPROVED;
    if bits >> n != 1 {
        return None;
    }
    Some(
        p.bytes()
            .enumerate()
            .map(|(i, b)| {
                if bits >> i & 1 == 1 {
                    b.to_ascii_uppercase() as char
                } else {
                    b.to_ascii_lowercase() as char
                }
            })
            .collect(),
    )
}

/// A sure match: S holds `xY` (a lower-case letter directly followed by an
/// upper-case letter) or `XYz`/`1Yz` (an upper-case letter or digit, an
/// upper-case letter, a lower-case letter, adjacent).
fn sure(s: &str) -> bool {
    let b = s.as_bytes();
    let pair = b
        .windows(2)
        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase());
    let triple = b.windows(3).any(|w| {
        (w[0].is_ascii_uppercase() || w[0].is_ascii_digit())
            && w[1].is_ascii_uppercase()
            && w[2].is_ascii_lowercase()
    });
    pair || triple
}

/// Condition 2: a name part.
fn name_part(p: &str) -> bool {
    let ok = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'/';
    (1..=30).contains(&p.len())
        && p.bytes().all(ok)
        && p.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'/')
}

/// Condition 3: the spelling of part `p` when it is taken; `head` for the
/// first part of the word.
fn taken(p: &str, head: bool) -> Option<String> {
    if !name_part(p) {
        return None;
    }
    let letters = || p.bytes().filter(u8::is_ascii_alphabetic);
    let one_case =
        letters().all(|b| b.is_ascii_lowercase()) || letters().all(|b| b.is_ascii_uppercase());
    if !one_case {
        return None;
    }
    let (table, min) = if head { (VIEWS, 1) } else { (FIELDS, 11) };
    spelling(table, p).filter(|s| sure(s) && s.len() >= min)
}

/// The new text of word `w` ("After"), or `None` when no part is taken.
fn after(w: &str) -> Option<String> {
    let lower = w.bytes().any(|b| b.is_ascii_lowercase());
    let mut any = false;
    let parts: Vec<String> = w
        .split('-')
        .enumerate()
        .map(|(k, p)| match taken(p, k == 0) {
            Some(s) => {
                any = true;
                s
            }
            None if lower => p.to_string(),
            None => p.to_ascii_lowercase(),
        })
        .collect();
    any.then(|| parts.join("-"))
}

pub fn check(t: &Transition, edit: &Edit) -> Result<(), Violation> {
    let step = t.before;
    let a = edit.anchor.0 as usize;
    if edit.range != (a..a + 1) {
        return Err(fail(format!(
            "After: the edit names the anchor alone, not {:?}",
            edit.range
        )));
    }
    let w = text(step, a);
    // Condition 1.
    if kind(step, a) != WORD {
        return Err(fail(format!("Pattern 1: `{w}` is no `WORD`")));
    }
    let s = step
        .statement_of(TokenIndex(a as u32))
        .ok_or_else(|| fail("the anchor is in no statement"))?;
    let r = step.statements[s].clone();
    // The statement's first token, and (the stricter reading) its first
    // token that is no pragma.
    let lead = r.clone().find(|&i| kind(step, i) != PRAGMA);
    if (a == r.start || Some(a) == lead)
        && keyword_position(&step.text, step.tokens(), a, r.end - 1)
    {
        return Err(fail(format!(
            "Pattern 1: `{w}` is the first token of its statement in keyword position"
        )));
    }
    // The stricter reading: behind a selector also when not glued to it,
    // and behind a `WORD` that ends in one (the lexer reads `lo-> x` as the
    // `WORD` `lo->` and `x`, as `lo->(name)` in "Dynamic access").
    let behind = a > 0
        && match kind(step, a - 1) {
            SELECTOR => true,
            WORD => ["->", "=>", "~"]
                .iter()
                .any(|s| text(step, a - 1).ends_with(s)),
            _ => false,
        };
    if behind {
        return Err(fail(format!(
            "Pattern 1: `{w}` is glued to the selector `{}` in front of it, or stands behind it",
            text(step, a - 1)
        )));
    }
    // N and W: the same text when letters are compared without regard to
    // case (every other character equal).
    if let [Item::New { text: n, .. }] = edit.with.as_slice()
        && !n.eq_ignore_ascii_case(w)
    {
        return Err(fail(format!(
            "After: `{w}` becomes `{n}`, which differs in more than letter case"
        )));
    }
    // Conditions 2 to 4 and After.
    let want = after(w).ok_or_else(|| {
        fail(format!(
            "Pattern 4: no part of `{w}` is a known name with a sure spelling"
        ))
    })?;
    let with = [Item::New {
        text: want.clone(),
        glued: glued(step, a),
    }];
    if edit.with != with {
        return Err(fail(format!(
            "After: `{w}` must become one new `WORD` `{want}` with its glue, the edit writes {:?}",
            edit.with
        )));
    }
    // The output (the generic checks put the text there): a word.
    let out = t
        .output(edit)
        .ok_or_else(|| fail("the edit is missing from the output"))?;
    if t.after.tokens()[out.start].kind != WORD {
        return Err(fail(format!("`{want}` is no `WORD` in the output")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FIELDS, VIEWS, after, hash, spelling, sure, taken, value};

    const FIELD_TEXT: &str = include_str!("../../data/abap_cleaner_field_names.txt");
    const VIEW_TEXT: &str = include_str!("../../data/abap_cleaner_view_names.txt");

    /// The values of a committed file, read here, apart from `build.rs`.
    fn read(text: &str) -> (String, Vec<u64>) {
        let mut lines = text.lines();
        let notice = lines.next().unwrap().to_string();
        let values = lines
            .map(|l| u64::from_str_radix(l.trim_end_matches('\r'), 16).unwrap())
            .collect();
        (notice, values)
    }

    #[test]
    fn the_tables_are_the_committed_resources_with_their_notices() {
        for (text, table, resource, count) in [
            (FIELD_TEXT, FIELDS, "camel_case_field_names.txt", 219_442),
            (VIEW_TEXT, VIEWS, "camel_case_view_names.txt", 159_191),
        ] {
            let (notice, mut values) = read(text);
            assert!(notice.starts_with('#'), "{notice}");
            for part in [
                "https://github.com/SAP/abap-cleaner",
                "v1.29.2",
                resource,
                "SPDX-License-Identifier: Apache-2.0",
                "2023 SAP SE or an SAP affiliate company and ABAP cleaner contributors",
                "three header lines",
                &format!("(24, 28, {count}) replaced"),
            ] {
                assert!(notice.contains(part), "{part}");
            }
            assert_eq!(values.len(), count);
            // What build.rs wrote: the same values, sorted, 8 bytes each.
            values.sort_unstable();
            assert_eq!(table.len(), count * 8);
            assert!((0..count).all(|i| value(table, i) == values[i]));
            // The hashes are unique, the length bit between 1 and 30.
            assert!(values.windows(2).all(|w| w[0] >> 32 < w[1] >> 32));
            for v in &values {
                let n = (*v as u32 & 0x7fff_ffff).ilog2();
                assert!((1..=30).contains(&n), "{v:x}");
            }
        }
    }

    #[test]
    fn the_hash_is_javas_hash_code_of_the_upper_case_name() {
        // Of the upper-case name: "A".hashCode() = 65, "AB".hashCode() =
        // 65·31 + 66.
        assert_eq!(hash("a"), 65);
        assert_eq!(hash("ab"), 65 * 31 + 66);
        assert_eq!(hash("COUNTRYNAME"), hash("countryname"));
        assert_eq!(hash("CountryName"), hash("countryname"));
        // Modulo 2^32, as an unsigned number.
        assert_eq!(hash("countrytextname"), {
            let mut h: i32 = 0;
            for c in "COUNTRYTEXTNAME".bytes() {
                h = h.wrapping_mul(31).wrapping_add(i32::from(c));
            }
            h as u32
        });
    }

    #[test]
    fn known_names_and_their_spellings() {
        let f = |p: &str| spelling(FIELDS, p);
        let v = |p: &str| spelling(VIEWS, p);
        assert_eq!(f("countryname").as_deref(), Some("CountryName"));
        assert_eq!(f("COUNTRYNAME").as_deref(), Some("CountryName"));
        assert_eq!(f("currencycode").as_deref(), Some("CurrencyCode"));
        assert_eq!(f("emailaddress").as_deref(), Some("EmailAddress"));
        assert_eq!(f("errormessage").as_deref(), Some("ErrorMessage"));
        assert_eq!(f("price").as_deref(), Some("Price"));
        assert_eq!(v("i_countrytext").as_deref(), Some("I_CountryText"));
        assert_eq!(v("/dmo/i_agencytp").as_deref(), Some("/DMO/I_AgencyTP"));
        assert_eq!(v("/dmo/i_carrier").as_deref(), Some("/DMO/I_Carrier"));
        assert_eq!(v("i_country").as_deref(), Some("I_Country"));
        // A name of another length with the same hash is no match; nor is
        // an unknown name.
        assert_eq!(f("countrynam"), None);
        assert_eq!(f("zz_not_a_known_name"), None);
        // A view name is not looked up in the field table and vice versa.
        assert_eq!(f("i_countrytext"), None);
        assert_eq!(v("countryname"), None);
    }

    #[test]
    fn sure_matches() {
        // `AgencyID` is sure (`yI`); the section excludes it for its length.
        for s in [
            "CountryName",
            "I_CountryText",
            "/DMO/I_AgencyTP",
            "IDs",
            "a1Xy",
            "AgencyID",
        ] {
            assert!(sure(s), "{s}");
        }
        for s in [
            "Price",
            "I_Country",
            "/DMO/I_Carrier",
            "ID",
            "X_Y",
            "a1X",
            "Ab_Cd",
        ] {
            assert!(!sure(s), "{s}");
        }
    }

    #[test]
    fn taken_parts() {
        assert_eq!(taken("countryname", false).as_deref(), Some("CountryName"));
        assert_eq!(
            taken("i_countrytext", true).as_deref(),
            Some("I_CountryText")
        );
        // Field names: only as components, 11 characters or more, sure.
        assert_eq!(taken("countryname", true), None);
        assert_eq!(taken("price", false), None);
        assert_eq!(taken("description", false), None);
        // `CurrencyCode` has 12 characters, `AgencyID` 8.
        assert_eq!(
            taken("currencycode", false).as_deref(),
            Some("CurrencyCode")
        );
        assert_eq!(taken("agencyid", false), None);
        // View names: only sure ones.
        assert_eq!(taken("i_country", true), None);
        assert_eq!(taken("/dmo/i_carrier", true), None);
        // Mixed case and no name parts.
        assert_eq!(taken("CountryNAME", false), None);
        assert_eq!(taken("countryName", false), None);
        assert_eq!(taken("<ls_x>", true), None);
        assert_eq!(taken("%element", false), None);
        assert_eq!(taken("countryname+2", false), None);
        assert_eq!(taken("", false), None);
    }

    #[test]
    fn after_builds_the_new_word() {
        let a = |w: &str| after(w);
        assert_eq!(
            a("i_countrytext-countryname").as_deref(),
            Some("I_CountryText-CountryName")
        );
        assert_eq!(
            a("booking-currencycode").as_deref(),
            Some("booking-CurrencyCode")
        );
        assert_eq!(
            a("LS_STRUC-COUNTRYNAME").as_deref(),
            Some("ls_struc-CountryName")
        );
        // A part in mixed case stays as it is, also when another is taken.
        assert_eq!(
            a("Ls_Struc-COUNTRYNAME").as_deref(),
            Some("Ls_Struc-CountryName")
        );
        assert_eq!(a("LS_X-countryname").as_deref(), Some("LS_X-CountryName"));
        assert_eq!(a("/dmo/i_agencytp").as_deref(), Some("/DMO/I_AgencyTP"));
        assert_eq!(
            a("<ls_x>-countryname").as_deref(),
            Some("<ls_x>-CountryName")
        );
        assert_eq!(
            a("ls_x-countryname-currencycode").as_deref(),
            Some("ls_x-CountryName-CurrencyCode")
        );
        for w in [
            "ls_struc-price",
            "ls_struc-CountryNAME",
            "countryname",
            "/dmo/i_carrier",
            "i_country",
            "ls_x-countryname+2",
            "-",
            "TEXT-a01",
        ] {
            assert_eq!(a(w), None, "{w}");
        }
    }
}
