//! ABAP-FIX-043: warning for parameters a method never uses (W006).
//!
//! The finding's token is P's name in the declaration D; from it the check
//! finds D, the class c and the method implementation M, and verifies
//! conditions 1 to 8 of the pattern (043.1 to 043.8) and the finding's name
//! and message (043.finding).

use super::context::elements;
use super::e5::first;
use super::e5::{self, Section};
use super::terms::{free, glued, kind, text, word_in};
use super::warnings::{self, class_of, marked, marking_tokens, method_name};
use crate::{Finding, Step, Violation};
use origami_abap::kinds::{LPAREN, PRAGMA, RPAREN, WORD};
use std::ops::Range;

/// The words that open a section of parameters (condition 3).
const SECTIONS: &[&str] = &["IMPORTING", "EXPORTING", "CHANGING", "RETURNING"];

pub fn check(step: &Step, finding: &Finding) -> Result<(), Violation> {
    let t = finding.token.0 as usize;
    let fail = |condition: &'static str, why: String| Err(Violation::new(condition, why));
    let s = step
        .statement_of(finding.token)
        .ok_or_else(|| Violation::new("043.2", "the token lies in no statement"))?;
    let file = e5::file(step);

    // Condition 2, the place of the token: an element of a `METHODS` or
    // `CLASS-METHODS` statement in the block of `CLASS c DEFINITION`.
    if !matches!(file.lead(s), Some("METHODS" | "CLASS-METHODS")) {
        return fail(
            "043.2",
            format!(
                "the token `{}` lies in no `METHODS` or `CLASS-METHODS` statement",
                text(step, t)
            ),
        );
    }
    let Some(e) = elements(step, &step.statements[s])
        .into_iter()
        .find(|e| e.contains(&t) && kind(step, e.start) == WORD)
    else {
        return fail(
            "043.2",
            format!(
                "the token `{}` lies in no element of the statement that starts with a name",
                text(step, t)
            ),
        );
    };
    let m = e5::key(text(step, e.start));
    let Some(c) = file.parent(s).and_then(|d| class_of(step, d, "DEFINITION")) else {
        return fail(
            "043.2",
            "the declaration lies in no block of `CLASS c DEFINITION`".into(),
        );
    };

    // Condition 1.
    let facts = warnings::facts(step, &file);
    let [o] = facts.methods(&c, &m)[..] else {
        return fail(
            "043.1",
            format!(
                "the file holds {} implementations of `{m}` in `CLASS {c} IMPLEMENTATION`, not one",
                facts.methods(&c, &m).len()
            ),
        );
    };
    let p = file.procedure(step, o);
    // Reading: M lies in `CLASS c IMPLEMENTATION` as E5 reads it, a statement
    // of exactly these four tokens.
    if p.class.as_ref().map(|(_, k)| k.as_str()) != Some(c.as_str()) {
        return fail(
            "043.1",
            format!("`METHOD {m}` lies in no block of the statement `CLASS {c} IMPLEMENTATION.`"),
        );
    }
    if method_name(step, o).contains('~') {
        return fail("043.1", format!("`METHOD {m}` is an interface method"));
    }

    // Condition 2: D is E5's one declaration of M.
    match &p.declaration {
        Some((ds, de)) if *ds == s && *de == e => {}
        Some((ds, _)) => {
            return fail(
                "043.2",
                format!(
                    "the declaration of `{m}` is the element at token {}, not this one",
                    step.statements[*ds].start
                ),
            );
        }
        None => {
            return fail(
                "043.2",
                format!(
                    "no single declaration of `{m}`: {}",
                    p.signature.as_ref().err().map_or("", String::as_str)
                ),
            );
        }
    }
    if let Some(k) = e.clone().find(|&k| free(step, k, &["REDEFINITION"])) {
        return fail("043.2", format!("D holds `{}`", text(step, k)));
    }
    // Reading: `FOR` free and the word `EVENT` directly behind it.
    if e.clone()
        .any(|k| free(step, k, &["FOR"]) && k + 1 < e.end && word_in(step, k + 1, &["EVENT"]))
    {
        return fail("043.2", "D holds `FOR EVENT`: an event handler".into());
    }

    // Condition 3.
    let (section, by_value) = parameter(step, &e, t)?;
    // Reading: E5's signature must be known and list the token as a
    // parameter of the same section and passing, so that both readings of
    // the signature agree.
    let parameters = p
        .signature
        .as_ref()
        .map_err(|why| Violation::new("043.3", format!("E5 knows no signature of `{m}`: {why}")))?;
    let Some(known) = parameters.iter().find(|x| x.token == t) else {
        return fail(
            "043.3",
            format!("E5 reads no parameter `{}` in D", text(step, t)),
        );
    };
    if known.section != section || known.by_value != by_value {
        return fail(
            "043.3",
            format!(
                "E5 reads `{}` as {:?}{}, the signature as {section:?}{}",
                text(step, t),
                known.section,
                if known.by_value { " by value" } else { "" },
                if by_value { " by value" } else { "" }
            ),
        );
    }

    // Condition 4.
    let verb = match section {
        Section::Importing => "is never used",
        Section::Changing => "is never used or changed",
        Section::Exporting if !by_value => "is never assigned or cleared",
        _ => {
            return fail(
                "043.4",
                format!(
                    "`{}` is a {section:?} parameter{}: not in scope",
                    text(step, t),
                    if by_value { " passed by value" } else { "" }
                ),
            );
        }
    };

    // Condition 5.
    if let Some(why) = marked(step, &marking_tokens(step, s, &e)) {
        return fail("043.5", format!("D is marked as needed by {why}"));
    }

    // Condition 6.
    let body = facts.body(step, &file, o);
    if let Err(why) = &body.analysable {
        return fail("043.6", format!("`METHOD {m}` is not analysable: {why}"));
    }

    // Condition 7.
    if body.empty {
        return fail(
            "043.7",
            format!("the body of `METHOD {m}` has no executable statement"),
        );
    }

    // Condition 8.
    let name = text(step, t);
    let name = name.strip_prefix('!').unwrap_or(name);
    if let Some(k) = body.mention(step, name, &(0..0)) {
        return fail(
            "043.8",
            format!("`{}` at token {k} mentions `{name}`", text(step, k)),
        );
    }

    // The finding.
    let upper = name.to_ascii_uppercase();
    let method = text(step, first(step, o) + 1).to_ascii_uppercase();
    let message = format!("ABAP-FIX-043: parameter `{upper}` {verb} in method `{method}`");
    if finding.name != upper || finding.message != message {
        return fail(
            "043.finding",
            format!(
                "the finding must name `{upper}` with the message \"{message}\", not `{}` with \"{}\"",
                finding.name, finding.message
            ),
        );
    }
    Ok(())
}

/// Condition 3 for the token `t` in the element `e` of D: the section of
/// the parameter whose name `t` is, and whether it is written `VALUE(P)`.
fn parameter(step: &Step, e: &Range<usize>, t: usize) -> Result<(Section, bool), Violation> {
    let fail = |why: String| Err(Violation::new("043.3", why));
    // The signature: up to the first free `RAISING` or `EXCEPTIONS`.
    let end = e
        .clone()
        .find(|&k| free(step, k, &["RAISING", "EXCEPTIONS"]))
        .unwrap_or(e.end);
    // Reading: "follow each other" means with no token but pragmas between.
    let words: Vec<usize> = (e.start..end)
        .filter(|&k| kind(step, k) != PRAGMA)
        .collect();
    if let Some(w) = words
        .windows(2)
        .find(|w| w.iter().all(|&k| word_in(step, k, &["TYPE", "LIKE"])))
    {
        return fail(format!(
            "the words `{}` and `{}` follow each other in the signature: a parameter named `type` or `like`",
            text(step, w[0]),
            text(step, w[1])
        ));
    }
    if !(e.start + 1..end).contains(&t) {
        return fail(format!(
            "the token `{}` lies outside the parameters of the signature",
            text(step, t)
        ));
    }
    let typed = |k: usize| k < end && free(step, k, &["TYPE", "LIKE"]);
    // A candidate: a word directly in front of a free `TYPE` or `LIKE`, or
    // the word inside a glued `VALUE( )` or `REFERENCE( )` directly in front
    // of one; `Some(true)` for `VALUE( )`.
    let candidate = |k: usize| -> Option<bool> {
        if kind(step, k) != WORD {
            return None;
        }
        if k >= e.start + 2
            && word_in(step, k - 2, &["VALUE", "REFERENCE"])
            && kind(step, k - 1) == LPAREN
            && glued(step, k - 1)
            && k + 1 < end
            && kind(step, k + 1) == RPAREN
            && typed(k + 2)
        {
            return Some(word_in(step, k - 2, &["VALUE"]));
        }
        typed(k + 1).then_some(false)
    };
    let Some(by_value) = candidate(t) else {
        return fail(format!(
            "`{}` is no parameter name: no free `TYPE` or `LIKE` follows it",
            text(step, t)
        ));
    };
    let Some(w) = (e.start + 1..t)
        .rev()
        .find(|&k| free(step, k, SECTIONS) && candidate(k).is_none())
    else {
        return fail(format!(
            "no `IMPORTING`, `EXPORTING`, `CHANGING` or `RETURNING` stands in front of `{}`",
            text(step, t)
        ));
    };
    let section = match text(step, w).to_ascii_uppercase().as_str() {
        "IMPORTING" => Section::Importing,
        "EXPORTING" => Section::Exporting,
        "CHANGING" => Section::Changing,
        _ => Section::Returning,
    };
    Ok((section, by_value))
}
