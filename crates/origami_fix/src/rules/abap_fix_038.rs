//! ABAP-FIX-038: known CDS names in CamelCase (docs/REWRITES.md).
//!
//! The tables are the two files `build.rs` writes into `OUT_DIR` (section
//! "ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side", "Size"): 64-bit
//! values in little-endian byte order, sorted, the upper 32 bits the hash of
//! a name in upper case and the lower 32 bits its case bits.

use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-038";

static FIELD_NAMES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/abap_cleaner_field_names.bin"));
static VIEW_NAMES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/abap_cleaner_view_names.bin"));

/// A component is taken only with a spelling of at least this many
/// characters (ABAP Cleaner's `MinLengthOfSureMatch`).
const MIN_COMPONENT: usize = 11;

/// The longest name part ("Pattern", condition 2).
const MAX_PART: usize = 30;

pub fn edits(step: &Step) -> Vec<Edit> {
    let tokens = step.tokens();
    let mut out = Vec::new();
    for stmt in &step.statements {
        let first_plain = stmt.clone().find(|&i| tokens[i].kind != PRAGMA);
        for i in stmt.clone() {
            if tokens[i].kind != WORD {
                continue;
            }
            let text = step.token_text(TokenIndex(i as u32));
            // Cheap exit: a taken part has a letter, and only a word of
            // 1 to 30 characters per part can be taken.
            if !text.bytes().any(|b| b.is_ascii_alphabetic()) {
                continue;
            }
            let Some(new) = spelled(text) else {
                continue;
            };
            let first = i == stmt.start || Some(i) == first_plain;
            if first && keyword_position(&step.text, tokens, i, stmt.end - 1) {
                continue;
            }
            if i > stmt.start && behind_selector(step, i) {
                continue;
            }
            out.push(Edit {
                rule: ID,
                anchor: TokenIndex(i as u32),
                range: i..i + 1,
                with: vec![Item::New {
                    text: new,
                    glued: tokens[i].glued,
                }],
            });
        }
    }
    out
}

/// Condition 1: the token in front of token `i` is a selector, or a `WORD`
/// that ends in one (`lo_obj->` before a blank).
fn behind_selector(step: &Step, i: usize) -> bool {
    let tokens = step.tokens();
    let before = &tokens[i - 1];
    before.kind == SELECTOR
        || (before.kind == WORD && {
            let t = step.token_text(TokenIndex(i as u32 - 1));
            t.ends_with("->") || t.ends_with("=>") || t.ends_with('~')
        })
}

/// "After": the text of the word `text` with each taken part replaced by its
/// spelling, and, when the word holds no lower-case letter, every other part
/// in lower case; `None` when no part is taken (conditions 2 to 4).
fn spelled(text: &str) -> Option<String> {
    let shouting = !text.bytes().any(|b| b.is_ascii_lowercase());
    let mut any = false;
    let mut out = String::with_capacity(text.len());
    for (k, part) in text.split('-').enumerate() {
        if k > 0 {
            out.push('-');
        }
        match taken(part, k == 0) {
            Some(spelling) => {
                any = true;
                out.push_str(&spelling);
            }
            None if shouting => out.push_str(&part.to_ascii_lowercase()),
            None => out.push_str(part),
        }
    }
    any.then_some(out)
}

/// Conditions 2 and 3: the spelling of `part` when it is taken. The head
/// (`head`) is taken from the view table, a component from the field table.
fn taken(part: &str, head: bool) -> Option<String> {
    if !name_part(part) {
        return None;
    }
    let has_lower = part.bytes().any(|b| b.is_ascii_lowercase());
    let has_upper = part.bytes().any(|b| b.is_ascii_uppercase());
    if has_lower && has_upper {
        return None;
    }
    if !head && part.len() < MIN_COMPONENT {
        return None;
    }
    let spelling = spelling(if head { VIEW_NAMES } else { FIELD_NAMES }, part)?;
    sure_match(spelling.as_bytes()).then_some(spelling)
}

/// Condition 2: not empty, 1 to 30 characters, each an ASCII letter, a
/// digit, `_` or `/`, the first a letter, `_` or `/`.
fn name_part(part: &str) -> bool {
    let b = part.as_bytes();
    (1..=MAX_PART).contains(&b.len())
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'/')
        && !b[0].is_ascii_digit()
}

/// Java's `String.hashCode` of `part` in upper case, as an unsigned number.
fn hash(part: &str) -> u32 {
    part.bytes().fold(0u32, |h, b| {
        h.wrapping_mul(31)
            .wrapping_add(u32::from(b.to_ascii_uppercase()))
    })
}

/// The spelling S(P) of `part` when it is known in `table`: the entry with
/// its hash, and case bits (approval bit 31 cleared) that are the length bit
/// `n` and bits below it.
fn spelling(table: &[u8], part: &str) -> Option<String> {
    let n = part.len();
    let h = u64::from(hash(part));
    let count = table.len() / 8;
    let value = |k: usize| u64::from_le_bytes(table[k * 8..k * 8 + 8].try_into().expect("8 bytes"));
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if value(mid) >> 32 < h {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo == count || value(lo) >> 32 != h {
        return None;
    }
    let bits = value(lo) as u32 & 0x7fff_ffff;
    if bits >> n != 1 {
        return None;
    }
    Some(
        part.bytes()
            .enumerate()
            .map(|(k, c)| {
                if bits >> k & 1 == 1 {
                    c.to_ascii_uppercase() as char
                } else {
                    c.to_ascii_lowercase() as char
                }
            })
            .collect(),
    )
}

/// A sure match ("Data"): a lower-case letter directly followed by an
/// upper-case letter, or an upper-case letter or digit followed by an
/// upper-case and a lower-case letter.
fn sure_match(s: &[u8]) -> bool {
    s.windows(2)
        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
        || s.windows(3).any(|w| {
            (w[0].is_ascii_uppercase() || w[0].is_ascii_digit())
                && w[1].is_ascii_uppercase()
                && w[2].is_ascii_lowercase()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    #[test]
    fn the_hash_is_javas_string_hash_of_the_upper_case_name() {
        // "ABC".hashCode() = 64578
        assert_eq!(hash("abc"), 64578);
        assert_eq!(hash("ABC"), 64578);
        // the hash wraps modulo 2^32
        assert_eq!(hash("COUNTRYNAME"), {
            let mut h = 0u32;
            for c in "COUNTRYNAME".chars() {
                h = h.wrapping_mul(31).wrapping_add(c as u32);
            }
            h
        });
    }

    #[test]
    fn sure_matches() {
        assert!(sure_match(b"CountryName"));
        assert!(sure_match(b"I_CountryText"));
        assert!(sure_match(b"/DMO/I_AgencyTP"));
        assert!(sure_match(b"IDs"));
        assert!(sure_match(b"1Xy"));
        assert!(sure_match(b"AgencyID"));
        assert!(!sure_match(b"Country"));
        assert!(!sure_match(b"I_Country"));
        assert!(!sure_match(b"/DMO/I_Carrier"));
        assert!(!sure_match(b"_Xy"));
        assert!(!sure_match(b"ID"));
        assert!(!sure_match(b""));
    }

    #[test]
    fn name_parts() {
        assert!(name_part("countryname"));
        assert!(name_part("/dmo/i_agencytp"));
        assert!(name_part("_x"));
        assert!(name_part("a1"));
        assert!(name_part(&"a".repeat(30)));
        assert!(!name_part(&"a".repeat(31)));
        assert!(!name_part(""));
        assert!(!name_part("<ls_x>"));
        assert!(!name_part("%element"));
        assert!(!name_part("1"));
        assert!(!name_part("2(3)"));
        assert!(!name_part("ünder"));
        assert!(!name_part("a+2"));
    }

    #[test]
    fn spellings_from_the_tables() {
        assert_eq!(
            spelling(FIELD_NAMES, "countryname").as_deref(),
            Some("CountryName")
        );
        assert_eq!(
            spelling(FIELD_NAMES, "COUNTRYNAME").as_deref(),
            Some("CountryName")
        );
        assert_eq!(
            spelling(VIEW_NAMES, "i_countrytext").as_deref(),
            Some("I_CountryText")
        );
        assert_eq!(
            spelling(VIEW_NAMES, "/dmo/i_agencytp").as_deref(),
            Some("/DMO/I_AgencyTP")
        );
        // a name of another table, a name in neither
        assert_eq!(spelling(VIEW_NAMES, "countryname"), None);
        assert_eq!(spelling(FIELD_NAMES, "xyzzy_unknown_name"), None);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "DATA lv_name TYPE i_countrytext-countryname.\n",
            "DATA lv_name TYPE I_CountryText-CountryName.\n",
            &["i_countrytext-countryname → +I_CountryText-CountryName"],
        );
        case(
            "SELECT FROM i_countrytext FIELDS country, countryname INTO TABLE @lt_c.\n",
            "SELECT FROM I_CountryText FIELDS country, countryname INTO TABLE @lt_c.\n",
            &["i_countrytext → +I_CountryText"],
        );
        case(
            "IF booking-currencycode IS INITIAL.\nENDIF.\n",
            "IF booking-CurrencyCode IS INITIAL.\nENDIF.\n",
            &["booking-currencycode → +booking-CurrencyCode"],
        );
        case(
            "READ ENTITIES OF /dmo/i_agencytp IN LOCAL MODE\n  ENTITY agency ALL FIELDS WITH VALUE #( ) RESULT DATA(lt_a).\n",
            "READ ENTITIES OF /DMO/I_AgencyTP IN LOCAL MODE\n  ENTITY agency ALL FIELDS WITH VALUE #( ) RESULT DATA(lt_a).\n",
            &["/dmo/i_agencytp → +/DMO/I_AgencyTP"],
        );
        case(
            "lv_x = |{ agency-emailaddress }|.\n",
            "lv_x = |{ agency-EmailAddress }|.\n",
            &["agency-emailaddress → +agency-EmailAddress"],
        );
        case(
            "LV_NAME = LS_STRUC-COUNTRYNAME.\n",
            "LV_NAME = ls_struc-CountryName.\n",
            &["LS_STRUC-COUNTRYNAME → +ls_struc-CountryName"],
        );
    }

    #[test]
    fn upper_case_words_give_the_same_token_in_one_run() {
        // the parts that are not taken are written in lower case, so that
        // a run on its own output changes nothing (F.8)
        case(
            "lv_x = LS_X-COUNTRYNAME.\n",
            "lv_x = ls_x-CountryName.\n",
            &["LS_X-COUNTRYNAME → +ls_x-CountryName"],
        );
        // a word with a lower-case letter keeps the parts that are not taken
        case(
            "lv_x = LS_X-countryname.\n",
            "lv_x = LS_X-CountryName.\n",
            &["LS_X-countryname → +LS_X-CountryName"],
        );
        case(
            "lv_x = <LS_X>-COUNTRYNAME.\n",
            "lv_x = <ls_x>-CountryName.\n",
            &["<LS_X>-COUNTRYNAME → +<ls_x>-CountryName"],
        );
        case(
            "lv_x = I_COUNTRYTEXT-COUNTRYNAME.\n",
            "lv_x = I_CountryText-CountryName.\n",
            &["I_COUNTRYTEXT-COUNTRYNAME → +I_CountryText-CountryName"],
        );
    }

    #[test]
    fn several_parts_and_several_words() {
        case(
            "lv_x = i_countrytext-countryname.\nlv_y = ls_a-countryname && ls_b-currencycode.\n",
            "lv_x = I_CountryText-CountryName.\nlv_y = ls_a-CountryName && ls_b-CurrencyCode.\n",
            &[
                "i_countrytext-countryname → +I_CountryText-CountryName",
                "ls_a-countryname → +ls_a-CountryName",
                "ls_b-currencycode → +ls_b-CurrencyCode",
            ],
        );
        case(
            "lv_x = ls_a-countryname-currencycode.\n",
            "lv_x = ls_a-CountryName-CurrencyCode.\n",
            &["ls_a-countryname-currencycode → +ls_a-CountryName-CurrencyCode"],
        );
        // a part in mixed case stays, another part of the word is taken
        case(
            "lv_x = ls_a-CountryNAME-currencycode.\n",
            "lv_x = ls_a-CountryNAME-CurrencyCode.\n",
            &["ls_a-CountryNAME-currencycode → +ls_a-CountryNAME-CurrencyCode"],
        );
    }

    #[test]
    fn the_glued_flag_and_the_surroundings_are_kept() {
        case(
            "lv_x = ls_a-countryname( ).\n",
            "lv_x = ls_a-CountryName( ).\n",
            &["ls_a-countryname → +ls_a-CountryName"],
        );
        case(
            "lv_x = lt_a[ 1 ]-countryname.\n",
            "lv_x = lt_a[ 1 ]-CountryName.\n",
            &["-countryname → +-CountryName"],
        );
        // a component behind a bracket or a dynamic access: the word starts
        // with `-`, and nothing selects it
        case(
            "lv_name = lo->(lv_name)-countryname.\n",
            "lv_name = lo->(lv_name)-CountryName.\n",
            &["-countryname → +-CountryName"],
        );
        case(
            "lv_x = <ls_a>-countryname. \" a comment\n",
            "lv_x = <ls_a>-CountryName. \" a comment\n",
            &["<ls_a>-countryname → +<ls_a>-CountryName"],
        );
        case(
            "lv_x = ls_a-countryname \" first\n  && ls_a-currencycode.\n",
            "lv_x = ls_a-CountryName \" first\n  && ls_a-CurrencyCode.\n",
            &[
                "ls_a-countryname → +ls_a-CountryName",
                "ls_a-currencycode → +ls_a-CurrencyCode",
            ],
        );
    }

    #[test]
    fn a_view_name_is_taken_wherever_it_is_the_first_part_of_a_word() {
        case(
            "lt_c = VALUE #( FOR r IN i_countrytext ( r ) ).\n",
            "lt_c = VALUE #( FOR r IN I_CountryText ( r ) ).\n",
            &["i_countrytext → +I_CountryText"],
        );
        case(
            "DATA lt_c TYPE TABLE OF i_countrytext.\n",
            "DATA lt_c TYPE TABLE OF I_CountryText.\n",
            &["i_countrytext → +I_CountryText"],
        );
        case(
            "SELECT * FROM i_countrytext WHERE language = @sy-langu INTO TABLE @lt_c.\n",
            "SELECT * FROM I_CountryText WHERE language = @sy-langu INTO TABLE @lt_c.\n",
            &["i_countrytext → +I_CountryText"],
        );
    }

    #[test]
    fn nothing_changes_where_the_specification_leaves_the_name() {
        // shorter than 11 characters
        none("lv_name = ls_struc-price.\n");
        none("lv_name = ls_struc-currency.\n");
        // a part in mixed case
        none("lv_name = ls_struc-CountryNAME.\n");
        none("lv_name = ls_struc-countryName.\n");
        // behind a selector, glued or not
        none("lv_name = lo_obj->countryname.\n");
        none("lv_name = zcl_c=>countryname.\n");
        none("lv_name = lo_obj-> countryname.\n");
        none("lv_name = lo_obj ->countryname.\n");
        none("lv_name = lo_obj=> countryname.\n");
        none("SELECT a~countryname FROM t AS a INTO TABLE @lt_c.\n");
        none("SELECT a~ countryname FROM t AS a INTO TABLE @lt_c.\n");
        none("lv_name = lo_obj->get( )->countryname.\n");
        // a literal, a comment
        none("lv_name = 'countryname'.\n");
        none("lv_name = `ls_struc-countryname`.\n");
        none("lv_name = |ls_struc-countryname|.\n");
        none("* lv_name = ls_struc-countryname.\nlv_name = 1.\n");
        none("lv_name = 1. \" lv_name = ls_struc-countryname.\n");
        // a pragma
        none("lv_name = 1 ##NEEDED.\n");
        // no sure match: no change, the name is no taken head
        none("SELECT FROM /dmo/i_carrier FIELDS carrid INTO TABLE @lt_c.\n");
        none("METHODS m IMPORTING i_country TYPE i.\n");
        // a head that is a field name, not a view name
        none("SELECT FROM t FIELDS countryname INTO TABLE @lt_c.\n");
        none("SORT lt_c BY countryname.\n");
        none("lt_c = VALUE #( ( countryname = 'DE' ) ).\n");
        // parts that are no name parts
        none("lv_name = lt_c-countryname+2(3).\n");
        none("lv_name = TEXT-001.\n");
        none("lv_name = lv_a-1.\n");
    }

    #[test]
    fn a_part_that_is_not_a_name_part_does_not_stop_the_others() {
        case(
            "lv_x = <ls_a>-countryname.\n",
            "lv_x = <ls_a>-CountryName.\n",
            &["<ls_a>-countryname → +<ls_a>-CountryName"],
        );
        case(
            "lv_name = %element-countryname.\n",
            "lv_name = %element-CountryName.\n",
            &["%element-countryname → +%element-CountryName"],
        );
        // the part of 31 characters is no name part, even when it were known
        none("lv_x = ls_a-countrynamecountrynamecountry.\n");
    }

    #[test]
    fn a_name_in_keyword_position_is_left() {
        // the first token of a statement in keyword position, also behind
        // pragmas
        none("i_countrytext lv_x.\n");
        none("##NEEDED i_countrytext lv_x.\n");
        none("##NEEDED ##NO_TEXT i_countrytext lv_x.\n");
        // directly in front of the period
        none("i_countrytext.\n");
        none("##NEEDED i_countrytext.\n");
        // a first token in name position is a candidate
        case(
            "i_countrytext-countryname = 1.\n",
            "I_CountryText-CountryName = 1.\n",
            &["i_countrytext-countryname → +I_CountryText-CountryName"],
        );
        case(
            "##NEEDED i_countrytext-countryname = 1.\n",
            "##NEEDED I_CountryText-CountryName = 1.\n",
            &["i_countrytext-countryname → +I_CountryText-CountryName"],
        );
        // a word that is not the first token is a candidate, also behind a
        // pragma that follows the first word
        case(
            "CLEAR ##NEEDED i_countrytext.\n",
            "CLEAR ##NEEDED I_CountryText.\n",
            &["i_countrytext → +I_CountryText"],
        );
        // a macro call: its first word is in keyword position, its operand
        // is not
        case(
            "my_macro i_countrytext.\n",
            "my_macro I_CountryText.\n",
            &["i_countrytext → +I_CountryText"],
        );
    }

    #[test]
    fn a_selector_in_front_with_a_comment_between_still_counts() {
        none("lv_name = lo_obj->\n  countryname.\n");
    }

    #[test]
    fn verbatim_regions_are_not_read() {
        none("DEFINE m.\n  lv = ls-countryname.\nEND-OF-DEFINITION.\n");
        none("EXEC SQL.\n  select countryname from i_countrytext\nENDEXEC.\n");
    }

    #[test]
    fn the_rewrite_is_stable() {
        for src in [
            "lv_x = ls_a-countryname.\n",
            "lv_x = LS_A-COUNTRYNAME.\n",
            "lv_x = LS_A-countryname.\n",
            "SELECT FROM i_countrytext FIELDS country INTO TABLE @lt_c.\n",
        ] {
            let rule = crate::rule(ID).expect("registered");
            let once = crate::rewrite(src, &[rule], None);
            let text = once.text.expect("changed");
            let again = crate::rewrite(&text, &[rule], None);
            assert_eq!(again.text, None, "second run on {text:?}");
        }
    }
}
