//! ABAP-FIX-044: warning for local data a procedure never uses (W007).
//!
//! The finding's token is the name of the local declaration E; from it the
//! check finds the procedure S and E's entry in E5, and verifies conditions
//! 1 to 5 of the pattern (044.1 to 044.5) and the finding's name and
//! message (044.finding).

use super::context::of_after;
use super::e5::{self, Source};
use super::terms::{neighbours, text, word_in};
use super::warnings::{self, marked, marking_tokens};
use crate::{Finding, Step, Violation};

pub fn check(step: &Step, finding: &Finding) -> Result<(), Violation> {
    let t = finding.token.0 as usize;
    let fail = |condition: &'static str, why: String| Err(Violation::new(condition, why));
    let s = step
        .statement_of(finding.token)
        .ok_or_else(|| Violation::new("044.1", "the token lies in no statement"))?;
    let file = e5::file(step);

    // Condition 1.
    let Some(o) = file.procedure_of(s) else {
        return fail(
            "044.1",
            format!(
                "the token `{}` lies in the body of no `METHOD`, `FORM` or `FUNCTION`",
                text(step, t)
            ),
        );
    };
    let facts = warnings::facts(step, &file);
    let body = facts.body(step, &file, o);
    let p = file.procedure(step, o);
    if let Err(why) = &body.analysable {
        return fail(
            "044.1",
            format!("the `{}` is not analysable: {why}", p.lead),
        );
    }

    // Condition 2: E5's entry of a declaration element at level 0.
    let Some(e) = p.entries.iter().find(|x| x.token == t) else {
        return fail(
            "044.2",
            format!(
                "the token `{}` is the name of no local declaration",
                text(step, t)
            ),
        );
    };
    let what = match e.source {
        Source::Data => "variable",
        Source::Constants => "constant",
        Source::FieldSymbols => "field symbol",
        Source::Statics => "static variable",
        other => {
            return fail(
                "044.2",
                format!(
                    "`{}` is declared by {other:?}, not by `DATA`, `CONSTANTS`, `STATICS` or `FIELD-SYMBOLS`",
                    text(step, t)
                ),
            );
        }
    };
    if of_after(step, e.element.start, "BEGIN")
        && word_in(step, t, &["COMMON"])
        && neighbours(step, t)
            .1
            .is_some_and(|n| word_in(step, n, &["PART"]))
    {
        return fail("044.2", "a `BEGIN OF COMMON PART` is not taken".into());
    }

    // Condition 3. Reading: every other entry of E5 with the name counts,
    // of every kind, parameters included.
    if let Some(other) = p.named(&e.name).find(|x| x.token != t) {
        return fail(
            "044.3",
            format!(
                "`{}` at token {} declares the name as well ({:?})",
                text(step, other.token),
                other.token,
                other.kind
            ),
        );
    }

    // Condition 4: the element, or every element of the extent.
    if let Some(why) = marked(step, &marking_tokens(step, e.statement, &e.extent)) {
        return fail("044.4", format!("E is marked as needed by {why}"));
    }

    // Condition 5.
    let name = text(step, t);
    let name = name.strip_prefix('!').unwrap_or(name);
    if let Some(k) = body.mention(step, name, &e.extent) {
        return fail(
            "044.5",
            format!("`{}` at token {k} mentions `{name}`", text(step, k)),
        );
    }

    // The finding.
    let upper = name.to_ascii_uppercase();
    let message = format!("ABAP-FIX-044: {what} `{upper}` is never used");
    if finding.name != upper || finding.message != message {
        return fail(
            "044.finding",
            format!(
                "the finding must name `{upper}` with the message \"{message}\", not `{}` with \"{}\"",
                finding.name, finding.message
            ),
        );
    }
    Ok(())
}
