//! ABAP-FIX-039: typos in comments (docs/REWRITES.md).

use super::abap_fix_032::{blank, code_like, generated};
use crate::{CommentChange, CommentEdit, Edit, Step};
use origami_abap::kinds::{OPAQUE, PRAGMA, WORD};
use origami_abap::structure::keyword_position;
use origami_syntax::{CommentSyntax, TokenIndex, TriviaKind, TriviaPosition};
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_general_category::{GeneralCategory, get_general_category};

const ID: &str = "ABAP-FIX-039";

/// The typos and their corrections of ABAP Cleaner 1.29.2, one pair per line
/// (a typo, a tab, its correction); lines that start with `#` are notes.
const DATA: &str = include_str!("../../data/abap_cleaner_typos.tsv");

/// Pairs of the data file that are no typos: a British spelling, and
/// correct German (`Ressource`) and French (`ressource`, `ressources`)
/// words (#273).
const EXCLUDED: &[&str] = &["colour", "ressource", "ressources"];

/// The words of condition 8: with a blank or the start of the content in
/// front of them and a blank or its end behind them, a comment continues a
/// commented-out statement.
const STATEMENT_WORDS: &[&str] = &[
    "TYPE", "LIKE", "VALUE", "TO", "INTO", "FROM", "WHERE", "AND", "OR", "EQ", "NE", "IS",
];

/// The table: the pairs of the data file, without the excluded ones, and for
/// each pair whose typo and correction have two or more characters and no
/// blank the pair of both with their first letter in upper case, unless the
/// typo so formed is already a key or the two are equal.
fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let pairs: Vec<(&str, &str)> = DATA
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .filter_map(|l| l.split_once('\t'))
            .filter(|(typo, _)| !EXCLUDED.contains(typo))
            .collect();
        let mut table: HashMap<String, String> = pairs
            .iter()
            .map(|(typo, fix)| (typo.to_string(), fix.to_string()))
            .collect();
        for (typo, fix) in pairs {
            let long = |s: &str| s.chars().count() >= 2 && !s.contains(' ');
            if !long(typo) || !long(fix) {
                continue;
            }
            let (typo, fix) = (capitalized(typo), capitalized(fix));
            if typo != fix && !table.contains_key(&typo) {
                table.insert(typo, fix);
            }
        }
        table
    })
}

/// `s` with its first letter in upper case.
fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Whether a word starts at `c` (and runs through such characters): a
/// letter (Lu, Ll, Lt, Lm, Lo), a decimal digit (Nd), `-`, `_` or `/`.
fn word_char(c: char) -> bool {
    matches!(c, '-' | '_' | '/')
        || matches!(
            get_general_category(c),
            GeneralCategory::UppercaseLetter
                | GeneralCategory::LowercaseLetter
                | GeneralCategory::TitlecaseLetter
                | GeneralCategory::ModifierLetter
                | GeneralCategory::OtherLetter
                | GeneralCategory::DecimalNumber
        )
}

/// `text` with every word that is a key of the table replaced by its
/// correction. The first character of a comment (`*` or `"`) is no part of a
/// word, so `text` is passed without it.
fn corrected(text: &str) -> String {
    let table = table();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = String::with_capacity(text.len());
    let mut k = 0;
    while k < chars.len() {
        let (start, c) = chars[k];
        if !word_char(c) {
            out.push(c);
            k += 1;
            continue;
        }
        // the word runs through word characters and `'`
        let mut run = k + 1;
        while run < chars.len() && (word_char(chars[run].1) || chars[run].1 == '\'') {
            run += 1;
        }
        // exactly one `'` at its end is not part of the word
        let last = if chars[run - 1].1 == '\'' {
            run - 1
        } else {
            run
        };
        let end = chars.get(last).map_or(text.len(), |&(i, _)| i);
        let word = &text[start..end];
        out.push_str(table.get(word).map_or(word, String::as_str));
        k = last;
    }
    out
}

/// Condition 8: one of the words of [`STATEMENT_WORDS`], in upper case,
/// between blanks, the start or the end of `k`.
fn continues_a_statement(k: &str) -> bool {
    k.split(blank).any(|w| STATEMENT_WORDS.contains(&w))
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let tokens = step.tokens();
    let end = tokens.len();

    // Condition 4: the comments that lead a statement whose first token that
    // is no pragma is `MESSAGE` in keyword position, from the statement's
    // first token to `MESSAGE`, and those that trail a pragma in front of it.
    let mut leads_message = vec![false; end + 1];
    let mut trails_pragma_of_message = vec![false; end + 1];
    for stmt in &step.statements {
        let Some(m) = (stmt.start..stmt.end).find(|&i| tokens[i].kind != PRAGMA) else {
            continue;
        };
        if tokens[m].kind == WORD
            && tokens[m].text(&step.text).eq_ignore_ascii_case("MESSAGE")
            && keyword_position(&step.text, tokens, m, stmt.end)
        {
            leads_message[stmt.start..=m].fill(true);
            trails_pragma_of_message[stmt.start..m].fill(true);
        }
    }

    let mut out = Vec::new();
    let mut counter: Option<(u32, TriviaPosition, usize)> = None;
    for c in step.stream.trivia.iter().filter(|c| c.is_comment()) {
        let index = match counter {
            Some((t, p, n)) if t == c.anchor.0 && p == c.position => n,
            _ => 0,
        };
        counter = Some((c.anchor.0, c.position, index + 1));
        let token = c.anchor.0 as usize;
        let TriviaKind::Comment { syntax, .. } = c.kind else {
            continue;
        };
        if !matches!(syntax, CommentSyntax::AbapStar | CommentSyntax::AbapQuote) {
            continue;
        }
        // a comment attached to a token of a verbatim region
        if tokens.get(token).is_some_and(|t| t.kind == OPAQUE) {
            continue;
        }
        let text = c.text(&step.text);
        // 5, first: it is the cheapest test, and no other condition adds a
        // word
        let first = text.chars().next().map_or(0, char::len_utf8);
        let new = format!("{}{}", &text[..first], corrected(&text[first..]));
        if new == text {
            continue;
        }
        // 1
        if text.chars().any(|ch| ch.is_control() && ch != '\t') {
            continue;
        }
        // 2
        if text.starts_with("\"!") || text.starts_with("\"#") || generated(text) {
            continue;
        }
        // 3
        let k = if text.starts_with('*') {
            text.trim_start_matches('*')
        } else {
            &text[1..]
        }
        .trim_matches(blank);
        if code_like(k) || continues_a_statement(k) {
            continue;
        }
        // 4
        let left = match c.position {
            TriviaPosition::Leading => leads_message[token],
            TriviaPosition::Trailing => trails_pragma_of_message[token],
        };
        if left {
            continue;
        }
        out.push(Edit::comment(
            ID,
            CommentEdit {
                token: TokenIndex(token as u32),
                position: c.position,
                index,
                change: CommentChange::Text(new),
            },
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{ID, corrected, edits, table};
    use crate::rules::testing;
    use crate::{Release, Step};

    /// `before` is rewritten to `after` with the rule's check, and a second
    /// run makes no edit (F.8).
    #[track_caller]
    fn case(before: &str, after: &str) {
        testing::registered(ID, before, after);
        let again = Step::new(after.to_string()).expect("the rewritten source is valid");
        assert!(edits(&again).is_empty(), "second run on {after:?}");
    }

    #[track_caller]
    fn none(before: &str) {
        testing::registered(ID, before, before);
        let step = Step::new(before.to_string()).expect("the source is valid");
        assert!(edits(&step).is_empty(), "an edit in {before:?}");
    }

    #[test]
    fn the_table() {
        let t = table();
        // 617 pairs, the ones of `colour`, `ressource` and `ressources`
        // excluded, and 600 more with the first letter in upper case, 597
        // of them after the exclusion
        assert_eq!(t.len(), 614 + 597);
        assert_eq!(t.get("adress").map(String::as_str), Some("address"));
        assert_eq!(t.get("Adress").map(String::as_str), Some("Address"));
        assert_eq!(t.get("atleast").map(String::as_str), Some("at least"));
        assert_eq!(t.get("Doesnt").map(String::as_str), Some("Doesn't"));
        // read as written
        assert!(!t.contains_key("ADRESS"));
        // British spellings are no typos
        assert!(!t.contains_key("colour") && !t.contains_key("Colour"));
        // correct German and French words are no typos (#273)
        for k in ["ressource", "Ressource", "ressources", "Ressources"] {
            assert!(!t.contains_key(k), "{k}");
        }
        // a correction that changes only the letter case has no upper-case pair
        assert_eq!(t.get("french").map(String::as_str), Some("French"));
        assert!(!t.contains_key("French"));
        // no correction is a key, whole or word by word
        for fix in t.values() {
            assert!(!t.contains_key(fix), "{fix}");
            for word in fix.split(' ') {
                assert!(!t.contains_key(word), "{fix}");
            }
        }
        assert!(t.keys().all(|k| !k.contains(' ')));
    }

    #[test]
    fn words() {
        for (before, after) in [
            ("the adress is seperate", "the address is separate"),
            (
                "Adress, adress; (adress) /adress",
                "Address, address; (address) /adress",
            ),
            // `-`, `_`, `/` and digits are part of a word
            (
                "lv_adress /dmo/adress ls_x-adress adress-1 1adress",
                "lv_adress /dmo/adress ls_x-adress adress-1 1adress",
            ),
            // one `'` at its end is not part of a word
            ("the adress' name", "the address' name"),
            ("the adress'' name", "the adress'' name"),
            ("an 'adress' here", "an 'address' here"),
            ("it doesnt work, dont it", "it doesn't work, dont it"),
            ("doesnt doesnt'", "doesn't doesn't'"),
            // a letter case that is no key
            ("ADRESS aDress AdRess", "ADRESS aDress AdRess"),
            // Unicode letters belong to a word, other characters separate
            (
                "ädress adressä adress\u{a0}adress adress\u{301}",
                "ädress adressä address\u{a0}address address\u{301}",
            ),
            ("adress\u{ff0c}adress", "address\u{ff0c}address"),
            // the corrections with a blank
            ("fetch atleast one", "fetch at least one"),
        ] {
            assert_eq!(corrected(before), after, "{before:?}");
        }
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "\" the adress is seperate\nx = 1.\n",
            "\" the address is separate\nx = 1.\n",
        );
        case(
            "* Fetch xml contents atleast for 1 time\nx = 1.\n",
            "* Fetch xml contents at least for 1 time\nx = 1.\n",
        );
        case(
            "lv_name = lv_name. \" recieved the lenght\n",
            "lv_name = lv_name. \" received the length\n",
        );
        case(
            "TRY.\n    x = 1.\n  CATCH cx_static_check. \" cx_x doesnt exist on 740sp05\nENDTRY.\n",
            "TRY.\n    x = 1.\n  CATCH cx_static_check. \" cx_x doesn't exist on 740sp05\nENDTRY.\n",
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("\" lv_x = adress.\nx = 1.\n");
        none("*   adress TYPE string,\nx = 1.\n");
        none("\"! the adress is seperate\nx = 1.\n");
        none("\" the behaviour of the module\nx = 1.\n");
        none("lv_name = 'the adress is seperate'.\n");
        none("\" the adress for the message\nMESSAGE e001(zz).\n");
        none("\" lv_adress, ADRESS\nx = 1.\n");
    }

    #[test]
    fn colour_is_no_typo() {
        none("\" the colour of it\nx = 1.\n");
        none("\" Die Ressource ist gesperrt\nx = 1.\n");
        none("\" les ressources\nx = 1.\n");
        none("\" Colour\nx = 1.\n");
    }

    #[test]
    fn leaves_pseudo_comments_doc_and_generated_lines() {
        none("x = 1. \"#EC NEEDED adress\n");
        none("x = 1. \"#AU Risk_Level adress\n");
        none("\"#anything adress\nx = 1.\n");
        none("*\" adress\nx = 1.\n");
        none("*& adress\nx = 1.\n");
        none("* <SIGNATURE> adress\nx = 1.\n");
        none("* | adress\nx = 1.\n");
        none("* +- adress\nx = 1.\n");
        none("* |\nx = 1.\n");
    }

    #[test]
    fn code_like_comments_are_left() {
        for text in [
            "\" lv_x = adress.",
            "* lo->adress( ).",
            "\" call adress( x )",
            "\" 'adress' is it",
            "\" (adress",
            "\" adress)",
            "\" DATA adress",
            "\" CLASS adress.",
            "\" \"adress",
        ] {
            none(&format!("{text}\nx = 1.\n"));
        }
        // the words of condition 8, in upper case, between blanks or tabs
        for text in [
            "\" adress TYPE string",
            "\" adress LIKE x",
            "\" VALUE adress",
            "\" adress TO b",
            "\" adress INTO b",
            "\" adress FROM b",
            "\" adress WHERE b",
            "\" adress AND b",
            "\" adress OR b",
            "\" adress EQ b",
            "\" adress NE b",
            "\" adress IS b",
            "\" adress\tTYPE\tstring",
            "\" TYPE\tadress",
            "* adress TYPE",
            "* IS adress",
        ] {
            none(&format!("{text}\nx = 1.\n"));
        }
        // lower case, a part of a word and a word with punctuation behind it
        for (text, new) in [
            ("\" adress type string", "\" address type string"),
            ("\" adress TYPES", "\" address TYPES"),
            ("\" adress TYPE,", "\" address TYPE,"),
            ("\" adress TYPEX", "\" address TYPEX"),
            ("\" adress ISX", "\" address ISX"),
            ("\" adress To", "\" address To"),
        ] {
            case(&format!("{text}\nx = 1.\n"), &format!("{new}\nx = 1.\n"));
        }
    }

    #[test]
    fn a_tab_is_a_blank() {
        case("\"\tadress\ttext\nx = 1.\n", "\"\taddress\ttext\nx = 1.\n");
        // `=` with a tab on both sides is an operator
        none("\" a\t=\tadress\nx = 1.\n");
        none("*\t=\tadress\nx = 1.\n");
    }

    #[test]
    fn control_characters_other_than_a_tab_leave_the_comment() {
        for c in ['\r', '\u{b}', '\u{c}', '\u{1}', '\u{85}'] {
            none(&format!("\" the adress{c}here\nx = 1.\n"));
        }
    }

    #[test]
    fn comment_lines_in_front_of_message_are_left() {
        none("\" the adress\nMESSAGE e001(zz).\n");
        none("* the adress\nMESSAGE e001(zz).\n");
        none("\" the adress\nmessage e001(zz).\n");
        none("\" the adress\nMESSAGE: e001(zz), e002(zz).\n");
        // several lines, all of them lead the token
        none("\" the adress\n\" the seperate\nMESSAGE e001(zz).\n");
        // a comment that trails the statement, and one in front of another
        case(
            "MESSAGE e001(zz). \" the adress\n",
            "MESSAGE e001(zz). \" the address\n",
        );
        case(
            "\" the adress\nx = 1.\nMESSAGE e001(zz).\n",
            "\" the address\nx = 1.\nMESSAGE e001(zz).\n",
        );
        // not a MESSAGE statement
        case(
            "\" the adress\nmessage( 'x' ).\n",
            "\" the address\nmessage( 'x' ).\n",
        );
        case(
            "\" the adress\nmessage = 1.\n",
            "\" the address\nmessage = 1.\n",
        );
        // a comment inside the statement
        case(
            "MESSAGE e001(zz)\n  \" the adress\n  WITH 1.\n",
            "MESSAGE e001(zz)\n  \" the address\n  WITH 1.\n",
        );
    }

    #[test]
    fn pragmas_in_front_of_message() {
        // a comment that leads the first token, or stands between the
        // pragmas and MESSAGE, whether a line of its own or at the end of one
        none("\" the adress\n##NEEDED MESSAGE e001(zz).\n");
        none("##NEEDED\n\" the adress\nMESSAGE e001(zz).\n");
        none("##NEEDED \" the adress\nMESSAGE e001(zz).\n");
        none("##NEEDED ##NO_TEXT\n\" the adress\n\" the seperate\nMESSAGE e001(zz).\n");
        none("##NEEDED \" the adress\n##NO_TEXT MESSAGE e001(zz).\n");
        // the previous statement's comment, and one behind MESSAGE
        case(
            "x = 1. \" the adress\n##NEEDED MESSAGE e001(zz).\n",
            "x = 1. \" the address\n##NEEDED MESSAGE e001(zz).\n",
        );
        case(
            "##NEEDED MESSAGE e001(zz) \" the adress\n  WITH 1.\n",
            "##NEEDED MESSAGE e001(zz) \" the address\n  WITH 1.\n",
        );
    }

    #[test]
    fn a_comment_at_the_end_of_the_file() {
        case("x = 1.\n* the adress\n", "x = 1.\n* the address\n");
        case("x = 1.\n\" the adress\n", "x = 1.\n\" the address\n");
    }

    #[test]
    fn several_comments_one_edit_each() {
        case(
            "\" the adress\n* the seperate\n\" is fine\n* recieve it\nx = 1. \" the lenght\ny = 2.\n",
            "\" the address\n* the separate\n\" is fine\n* receive it\nx = 1. \" the length\ny = 2.\n",
        );
        // the index counts every comment of its side
        case(
            "\" fine\n\" the adress\n\"! doc adress\n\" the seperate\nx = 1.\n",
            "\" fine\n\" the address\n\"! doc adress\n\" the separate\nx = 1.\n",
        );
    }

    #[test]
    fn comments_inside_a_statement() {
        case(
            "x = 1 +\n  \" the adress\n  2.\n",
            "x = 1 +\n  \" the address\n  2.\n",
        );
        case(
            "CALL FUNCTION 'X' \" the adress\n  EXPORTING a = 1.\n",
            "CALL FUNCTION 'X' \" the address\n  EXPORTING a = 1.\n",
        );
    }

    #[test]
    fn a_comment_of_a_verbatim_region_is_no_comment() {
        none(
            "DEFINE m.\n  \" the adress\n* the adress\n  x = 1. \" the adress\nEND-OF-DEFINITION.\n",
        );
        none("EXEC SQL.\n  -- the adress\n  \" the adress\nENDEXEC.\n");
        case(
            "\" the adress\nDEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\n",
            "\" the address\nDEFINE m.\n  x = 1.\nEND-OF-DEFINITION.\n",
        );
    }

    #[test]
    fn a_literal_is_no_comment() {
        none("lv_name = 'the adress is seperate'.\n");
        none("lv_name = |the adress is seperate|.\n");
        none("lv_name = `the adress is seperate`.\n");
    }

    #[test]
    fn interaction_with_the_rules_before_it() {
        // ABAP-FIX-032 turns the `*` line into a `"` line, of the same content
        testing::together(
            &["ABAP-FIX-032", ID],
            None,
            "* the adress\nx = 1.\n",
            "\" the address\nx = 1.\n",
        );
        testing::together(
            &["ABAP-FIX-034", ID],
            Some(Release::new(7, 54)),
            "x = 'abc'. \"#EC NOTEXT\ny = 'a'. \" the adress\n",
            "x = 'abc' ##NO_TEXT.\ny = 'a'. \" the address\n",
        );
        // ABAP-FIX-022 removes a lone period: its comments lead MESSAGE
        testing::together(
            &["ABAP-FIX-022", ID],
            None,
            "\" the adress\n.\nMESSAGE e001(zz).\n",
            "\" the adress\nMESSAGE e001(zz).\n",
        );
    }
}
