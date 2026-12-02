//! The F.3 check of ABAP-FIX-039 against docs/REWRITES.md, through the real
//! pipeline (see `checks.rs`): it must accept every correction of the
//! specification and reject every excluded comment, wrong report and wrong
//! text (W005, nothing rewritten). The rule does not exist yet; the edits
//! are given here comment by comment, apart from the check.

mod common;

use common::{accepted, find, ix, rejected, rejected_by, rejected_for, run};
use origami_fix::{CommentChange, CommentEdit, Edit, Rewritten, Step};
use origami_syntax::{Code, TokenIndex, TriviaPosition};

const R39: &str = "ABAP-FIX-039";
const LEAD: TriviaPosition = TriviaPosition::Leading;
const TRAIL: TriviaPosition = TriviaPosition::Trailing;

/// The comment whose text is `text`: its token, side and index.
fn comment(step: &Step, text: &str) -> (TokenIndex, TriviaPosition, usize) {
    for t in 0..=step.tokens().len() {
        for side in [LEAD, TRAIL] {
            if let Some(k) = step
                .comments(ix(t), side)
                .position(|c| c.text(&step.text) == text)
            {
                return (ix(t), side, k);
            }
        }
    }
    panic!("no comment `{text}`")
}

fn comment_edit(at: (TokenIndex, TriviaPosition, usize), change: CommentChange) -> Edit {
    let (token, position, index) = at;
    Edit::comment(
        R39,
        CommentEdit {
            token,
            position,
            index,
            change,
        },
    )
}

/// Each comment `old` changed to `new`.
fn changes(pairs: &[(&str, &str)]) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(o, n)| (o.to_string(), n.to_string()))
        .collect();
    move |step| {
        pairs
            .iter()
            .map(|(old, new)| comment_edit(comment(step, old), CommentChange::Text(new.clone())))
            .collect()
    }
}

fn ok(src: &str, pairs: &[(&str, &str)], expected: &str) {
    accepted(&run(R39, src, changes(pairs)), expected);
}

fn no(src: &str, pairs: &[(&str, &str)], why: &str) {
    rejected_for(&run(R39, src, changes(pairs)), R39, why);
}

/// W005 for the comments in front of the end of the file, by F.3 for the
/// reason `what`, and nothing rewritten.
fn rejected_at_end(r: &Rewritten, what: &str) {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!(d.code, Code::W005);
    let m = &d.message;
    assert!(
        m.contains(R39) && m.contains("F.3") && m.contains(what),
        "{m}"
    );
}

/// `comment` in front of `x = 1.`, with `new` in its place.
fn line(comment: &str, new: &str) -> (String, String) {
    (format!("{comment}\nx = 1.\n"), format!("{new}\nx = 1.\n"))
}

#[test]
fn the_examples_pass() {
    ok(
        "\" the adress is seperate\nx = 1.\n",
        &[("\" the adress is seperate", "\" the address is separate")],
        "\" the address is separate\nx = 1.\n",
    );
    ok(
        "* Fetch xml contents atleast for 1 time\nx = 1.\n",
        &[(
            "* Fetch xml contents atleast for 1 time",
            "* Fetch xml contents at least for 1 time",
        )],
        "* Fetch xml contents at least for 1 time\nx = 1.\n",
    );
    ok(
        "lv_name = lv_name. \" recieved the lenght\n",
        &[("\" recieved the lenght", "\" received the length")],
        "lv_name = lv_name. \" received the length\n",
    );
    ok(
        "TRY.\n    x = 1.\n  CATCH cx_static_check. \" cx_x doesnt exist on 740sp05\nENDTRY.\n",
        &[(
            "\" cx_x doesnt exist on 740sp05",
            "\" cx_x doesn't exist on 740sp05",
        )],
        "TRY.\n    x = 1.\n  CATCH cx_static_check. \" cx_x doesn't exist on 740sp05\nENDTRY.\n",
    );
}

#[test]
fn accepts_every_comment_and_word_the_specification_corrects() {
    for (old, new) in [
        // Upper-case pairs at the start of a sentence, and both forms.
        ("\" Adress and adress", "\" Address and address"),
        // A correction that changes only the letter case.
        ("\" in french", "\" in French"),
        // Typos with `'` and `-`, and corrections with a blank.
        ("\" it doen't work", "\" it doesn't work"),
        ("\" the file is non-existant", "\" the file is non-existent"),
        ("\" doesnot matter", "\" does not matter"),
        // A `'` at the end of a word is no part of it; text around a word
        // stays as it is.
        ("\" the adress' end", "\" the address' end"),
        (
            "\" the (adress), adress! adress?",
            "\" the (address), address! address?",
        ),
        // Characters that are no letters or decimal digits separate words.
        ("\" adress² and adress½", "\" address² and address½"),
        // A tab is no control character of condition 1, and stays.
        ("\"\tthe adress", "\"\tthe address"),
        ("\" the\tadress", "\" the\taddress"),
        // Every occurrence, also several keys in one comment.
        (
            "\" adress adress seperate lenght",
            "\" address address separate length",
        ),
        // `*` lines with any run of `*`, also without a blank.
        ("*the adress", "*the address"),
        ("**** adress ****", "**** address ****"),
        // `""`-like near misses of the code-like test: a single quote, an
        // upper-case word inside another, a lower-case `type`.
        ("\" the adress isn't set", "\" the address isn't set"),
        ("\" the TYPEs of adress", "\" the TYPEs of address"),
        ("\" the type of adress", "\" the type of address"),
    ] {
        let (src, expected) = line(old, new);
        ok(&src, &[(old, new)], &expected);
    }
}

#[test]
fn accepts_comments_in_every_place() {
    // End-of-line comments behind any token, and comment lines inside a
    // statement.
    ok(
        "lv_x = 1 + \" the adress\n  2.\n",
        &[("\" the adress", "\" the address")],
        "lv_x = 1 + \" the address\n  2.\n",
    );
    ok(
        "lv_x = 1 +\n\" the adress\n  2.\n",
        &[("\" the adress", "\" the address")],
        "lv_x = 1 +\n\" the address\n  2.\n",
    );
    ok(
        "lv_x = 1 +\n* the adress\n  2.\n",
        &[("* the adress", "* the address")],
        "lv_x = 1 +\n* the address\n  2.\n",
    );
    // Comments in front of the end of the file.
    ok(
        "x = 1.\n\" the adress\n",
        &[("\" the adress", "\" the address")],
        "x = 1.\n\" the address\n",
    );
    // Several comments in one step, each its own edit; one comment of a
    // statement left as it is.
    ok(
        "\" the adress\n\" no typo here\nx = 1. \" seperate\n",
        &[
            ("\" the adress", "\" the address"),
            ("\" seperate", "\" separate"),
        ],
        "\" the address\n\" no typo here\nx = 1. \" separate\n",
    );
    // Around `MESSAGE`: an end-of-line comment behind it, a comment line
    // inside it, and a comment line in front of a method `message( )`.
    ok(
        "MESSAGE e001(zz). \" the adress\n",
        &[("\" the adress", "\" the address")],
        "MESSAGE e001(zz). \" the address\n",
    );
    ok(
        "MESSAGE\n\" the adress\n  e001(zz).\n",
        &[("\" the adress", "\" the address")],
        "MESSAGE\n\" the address\n  e001(zz).\n",
    );
    ok(
        "\" the adress\nmessage( ).\n",
        &[("\" the adress", "\" the address")],
        "\" the address\nmessage( ).\n",
    );
    ok(
        "\" the adress\nx = 1.\nMESSAGE e001(zz).\n",
        &[("\" the adress", "\" the address")],
        "\" the address\nx = 1.\nMESSAGE e001(zz).\n",
    );
}

#[test]
fn rejects_the_not_rewritten_examples() {
    no(
        "\" lv_x = adress.\nx = 1.\n",
        &[("\" lv_x = adress.", "\" lv_x = address.")],
        "Pattern 3",
    );
    no(
        "*   adress TYPE string,\nx = 1.\n",
        &[("*   adress TYPE string,", "*   address TYPE string,")],
        "condition 8",
    );
    no(
        "\"! the adress is seperate\nx = 1.\n",
        &[("\"! the adress is seperate", "\"! the address is separate")],
        "Pattern 2",
    );
    no(
        "\" the behaviour of the module\nx = 1.\n",
        &[(
            "\" the behaviour of the module",
            "\" the behavior of the module",
        )],
        "Pattern 5",
    );
    no(
        "\" the adress for the message\nMESSAGE e001(zz).\n",
        &[(
            "\" the adress for the message",
            "\" the address for the message",
        )],
        "Pattern 4",
    );
    no(
        "\" lv_adress, ADRESS\nx = 1.\n",
        &[("\" lv_adress, ADRESS", "\" lv_address, ADDRESS")],
        "Pattern 5",
    );
    // A literal: no comment, so only a token edit could change it.
    let r = run(
        R39,
        "lv_name = 'the adress is seperate'.\n",
        |step: &Step| {
            let l = find(step, "'the adress is seperate'", 0);
            vec![common::edit(
                R39,
                l,
                l..l + 1,
                vec![common::new("'the address is separate'", false)],
            )]
        },
    );
    rejected_for(&r, R39, "comment edits only");
}

#[test]
fn rejects_comments_that_tools_read() {
    for (old, new) in [
        // ABAP Doc, pseudo comments, any other `"#`.
        ("\"! the adress", "\"! the address"),
        ("\"!the adress", "\"!the address"),
        ("\"#EC NEEDED adress", "\"#EC NEEDED address"),
        ("\"#AU Risk_Level adress", "\"#AU Risk_Level address"),
        ("\"#the adress", "\"#the address"),
        // Generated lines.
        ("*\" the adress", "*\" the address"),
        ("*& the adress", "*& the address"),
        ("* <SIGNATURE> adress", "* <SIGNATURE> address"),
        ("* | the adress", "* | the address"),
        ("* +- adress", "* +- address"),
    ] {
        let (src, _) = line(old, new);
        no(&src, &[(old, new)], "Pattern 2");
    }
}

#[test]
fn rejects_code_like_comments_by_each_condition() {
    for (old, new, n) in [
        ("\" \"the adress", "\" \"the address", 1),
        ("\"\" the adress", "\"\" the address", 1),
        ("\" adress = 1", "\" address = 1", 2),
        ("\" lo_x->adress", "\" lo_x->address", 2),
        ("\" adress += 1", "\" address += 1", 2),
        ("\" call adress( ) now", "\" call address( ) now", 3),
        ("\" the 'adress'", "\" the 'address'", 4),
        ("\" the |adress|", "\" the |address|", 4),
        ("\" the `adress`", "\" the `address`", 4),
        ("\" (the adress", "\" (the address", 5),
        ("\" the adress (here)", "\" the address (here)", 5),
        (
            "\" DATA adress TYPE string",
            "\" DATA address TYPE string",
            6,
        ),
        ("\" clear adress", "\" clear address", 6),
        ("\" data(adress) here", "\" data(address) here", 6),
        ("* LV_X adress.", "* LV_X address.", 7),
        ("\" TODO: adress,", "\" TODO: address,", 7),
        ("\" adress TYPE string", "\" address TYPE string", 8),
        ("\" adress LIKE x", "\" address LIKE x", 8),
        ("\" VALUE adress", "\" VALUE address", 8),
        ("\" put it TO adress", "\" put it TO address", 8),
        ("\" INTO adress", "\" INTO address", 8),
        ("\" FROM adress", "\" FROM address", 8),
        ("\" adress WHERE", "\" address WHERE", 8),
        ("\" adress AND x", "\" address AND x", 8),
        ("\" adress OR x", "\" address OR x", 8),
        ("\" adress EQ x", "\" address EQ x", 8),
        ("\" adress NE x", "\" address NE x", 8),
        ("\" adress IS x", "\" address IS x", 8),
        ("\" adress\tIS\tx", "\" address\tIS\tx", 8),
    ] {
        let (src, _) = line(old, new);
        no(&src, &[(old, new)], &format!("condition {n}"));
    }
    // The same test for an end-of-line comment: K after the first `"`.
    no(
        "x = 1. \" adress = 1\n",
        &[("\" adress = 1", "\" address = 1")],
        "condition 2",
    );
}

#[test]
fn rejects_comment_lines_in_front_of_message() {
    // Any comment line in front of it, the first or a later one, `*` or
    // `"`, also in a block.
    no(
        "\" the adress\n\" more text\nMESSAGE e001(zz).\n",
        &[("\" the adress", "\" the address")],
        "Pattern 4",
    );
    no(
        "* the adress\nmessage e001(zz).\n",
        &[("* the adress", "* the address")],
        "Pattern 4",
    );
    no(
        "IF x = 1.\n  \" the adress\n  MESSAGE e001(zz).\nENDIF.\n",
        &[("\" the adress", "\" the address")],
        "Pattern 4",
    );
    // The stricter reading: in front of pragmas that stand in front of
    // `MESSAGE`, or between them and `MESSAGE`.
    no(
        "\" the adress\n##NO_TEXT MESSAGE e001(zz).\n",
        &[("\" the adress", "\" the address")],
        "Pattern 4",
    );
    no(
        "##NO_TEXT\n\" the adress\nMESSAGE e001(zz).\n",
        &[("\" the adress", "\" the address")],
        "Pattern 4",
    );
}

#[test]
fn rejects_comments_with_a_control_character() {
    for c in ['\u{b}', '\u{c}', '\u{1}', '\u{7f}'] {
        let old = format!("\" the adress{c}x");
        let new = format!("\" the address{c}x");
        let src = format!("{old}\nx = 1.\n");
        let r = run(R39, &src, changes(&[(&old, &new)]));
        rejected_for(&r, R39, "Pattern 1");
    }
}

#[test]
fn rejects_comments_without_a_key() {
    for (old, new) in [
        // In an identifier or in another letter case.
        ("\" lv_adress", "\" lv_address"),
        ("\" /dmo/adress", "\" /dmo/address"),
        ("\" ls_x-adress", "\" ls_x-address"),
        ("\" ADRESS", "\" ADDRESS"),
        ("\" aDRESS", "\" aDDRESS"),
        // Glued to a decimal digit or a letter.
        ("\" adress1", "\" address1"),
        ("\" xadress", "\" xaddress"),
        // British spellings, also `colour`, which the list holds (the
        // stricter reading); typos without a correction.
        ("\" the behaviour", "\" the behavior"),
        ("\" the colour", "\" the color"),
        ("\" Colour", "\" Color"),
        ("\" activ", "\" active"),
        // No typo at all.
        ("\" the address", "\" the address"),
    ] {
        let (src, _) = line(old, new);
        no(&src, &[(old, new)], "Pattern 5");
    }
}

#[test]
fn rejects_wrong_texts() {
    for (old, new) in [
        // A correction that is not the list's.
        ("\" the adress", "\" the adresse"),
        ("\" the adress", "\" the Address"),
        ("\" Adress", "\" address"),
        ("\" in french", "\" in french."),
        ("\" atleast once", "\" at-least once"),
        // Not every key corrected, or one occurrence left.
        ("\" the adress is seperate", "\" the address is seperate"),
        ("\" adress adress", "\" address adress"),
        // A change outside the corrected words.
        ("\" the adress", "\" The address"),
        ("\" the adress", "\" the address."),
        ("\" the adress", "\"  the address"),
        ("\" the\tadress", "\" the address"),
        // The text unchanged.
        ("\" the adress", "\" the adress"),
        // The comment's syntax changed.
        ("\" the adress", "* the address"),
        ("* the adress", "\" the address"),
    ] {
        let (src, _) = line(old, new);
        no(&src, &[(old, new)], "After");
    }
    // In front of the end of the file.
    let r = run(
        R39,
        "x = 1.\n\" the adress\n",
        changes(&[("\" the adress", "\" the adres")]),
    );
    rejected_at_end(&r, "After");
}

#[test]
fn rejects_other_kinds_of_edit() {
    // A removal, an added comment line, a token edit.
    rejected_for(
        &run(R39, "\" the adress\nx = 1.\n", |step: &Step| {
            vec![comment_edit(
                comment(step, "\" the adress"),
                CommentChange::Remove,
            )]
        }),
        R39,
        "After",
    );
    rejected_for(
        &run(R39, "x = 1.\n", |_: &Step| {
            vec![comment_edit(
                (ix(0), LEAD, 0),
                CommentChange::Add("\" the address".into()),
            )]
        }),
        R39,
        "After",
    );
    let r = run(R39, "\" the adress\nx = adress.\n", |step: &Step| {
        let a = find(step, "adress", 0);
        vec![common::edit(
            R39,
            a,
            a..a + 1,
            vec![common::new("address", false)],
        )]
    });
    rejected(&r, R39);
    // A comment edit of a comment that does not exist: the generic
    // checker or the check, never accepted.
    let r = run(R39, "x = 1. \" the adress\n", |_: &Step| {
        vec![comment_edit(
            (ix(0), TRAIL, 0),
            CommentChange::Text("\" the address".into()),
        )]
    });
    assert_eq!(r.text, None, "rewritten although no comment trails `x`");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Code::W005);
}

#[test]
fn a_rejected_comment_keeps_the_statement() {
    // One bad comment edit of a statement takes the good one with it; the
    // statement goes to the formatter as written.
    let r = run(
        R39,
        "\" the adress\nx = 1. \" lv_x = adress.\n",
        changes(&[
            ("\" the adress", "\" the address"),
            ("\" lv_x = adress.", "\" lv_x = address."),
        ]),
    );
    rejected_by(&r, R39, "F.3");
}
