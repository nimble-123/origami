//! ABAP-FIX-024: no `CLEAR` of a local variable at the start of a procedure
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::shared::elements;
use super::structure_level::lead_at;
use super::terms::Terms;
use crate::{Edit, Step};
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-024";

/// The lead words of the statements that may stand in front of the `CLEAR`.
const BEFORE: &[&str] = &[
    "DATA",
    "TYPES",
    "CONSTANTS",
    "STATICS",
    "FIELD-SYMBOLS",
    "CLEAR",
];

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let clears: Vec<usize> = (0..step.statements.len())
        .filter(|&k| terms.keyword(&step.statements[k]).as_deref() == Some("CLEAR"))
        .collect();
    if clears.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    clears
        .into_iter()
        .flat_map(|k| edit(step, &terms, &blocks, k))
        .collect()
}

fn edit(step: &Step, terms: &Terms, blocks: &Blocks, k: usize) -> Vec<Edit> {
    let stmt = &step.statements[k];
    let Some(elements) = chain_elements(terms, stmt) else {
        return Vec::new();
    };
    // 1: a verbatim token or a pragma
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), PRAGMA | OPAQUE))
    {
        return Vec::new();
    }
    // 2
    let Some(procedure) = blocks.procedure(k) else {
        return Vec::new();
    };
    if !(procedure + 1..k).all(|j| blocks.lead(j).is_some_and(|w| BEFORE.contains(&w))) {
        return Vec::new();
    }
    // 3
    let needless: Vec<bool> = elements
        .iter()
        .map(|e| is_needless(step, terms, blocks, k, e))
        .collect();
    // 4
    if !needless.iter().any(|&n| n) {
        return Vec::new();
    }
    let at = |i: usize| TokenIndex(i as u32);
    // 5, and the edits
    if needless.iter().all(|&n| n) {
        let comments = stmt.clone().any(|i| {
            (i != stmt.start && terms.has_leading_comment(i)) || terms.has_trailing_comment(i)
        });
        if comments || (terms.has_leading_comment(stmt.start) && stmt.end >= step.tokens().len()) {
            return Vec::new();
        }
        return vec![Edit {
            rule: ID,
            anchor: at(stmt.start),
            range: stmt.clone(),
            with: Vec::new(),
        }];
    }
    let mut out = Vec::new();
    let mut e = 0;
    while e < elements.len() {
        if !needless[e] {
            e += 1;
            continue;
        }
        let run_start = e;
        while e < elements.len() && needless[e] {
            e += 1;
        }
        let first = elements[run_start].start;
        let last = elements[e - 1].end;
        // the commas removed with the run
        let range = if e == elements.len() {
            first - 1..last
        } else {
            first..last + 1
        };
        if range
            .clone()
            .any(|i| terms.has_leading_comment(i) || terms.has_trailing_comment(i))
        {
            return Vec::new();
        }
        // a glued period behind a comment that stays in front of the run
        if e == elements.len()
            && terms.glued(stmt.end - 1)
            && terms.has_trailing_comment(range.start - 1)
        {
            return Vec::new();
        }
        out.push(Edit {
            rule: ID,
            anchor: at(first),
            range,
            with: Vec::new(),
        });
    }
    out
}

/// The elements of the `CLEAR` statement: after the keyword, or after a
/// colon directly behind it; separated by the `COMMA`s at depth 0, none
/// empty. `None` for any other colon or comma.
fn chain_elements(terms: &Terms, stmt: &Range<usize>) -> Option<Vec<Range<usize>>> {
    let period = stmt.end - 1;
    let colon = stmt.clone().any(|i| terms.kind(i) == COLON);
    if colon && terms.kind(stmt.start + 1) != COLON {
        return None;
    }
    if colon && stmt.clone().filter(|&i| terms.kind(i) == COLON).count() != 1 {
        return None;
    }
    let commas = stmt.clone().filter(|&i| terms.kind(i) == COMMA).count();
    if !colon && commas > 0 {
        return None;
    }
    let from = stmt.start + if colon { 2 } else { 1 };
    let mut out = Vec::new();
    let mut start = from;
    for j in terms.at_depth_0(from..period) {
        if terms.kind(j) == COMMA {
            out.push(start..j);
            start = j + 1;
        }
    }
    if out.len() != commas {
        return None;
    }
    out.push(start..period);
    out.iter().all(|e| !e.is_empty()).then_some(out)
}

/// Condition 3 for the element `e` of the `CLEAR` statement `k`.
fn is_needless(step: &Step, terms: &Terms, blocks: &Blocks, k: usize, e: &Range<usize>) -> bool {
    if e.len() != 1 {
        return false;
    }
    let v = e.start;
    let text = terms.text(v);
    if terms.kind(v) != WORD
        || !terms.is_name(v)
        || text.contains(['-', '+'])
        || text.starts_with('<')
    {
        return false;
    }
    let Some(declaration) = blocks.declaration(k, text) else {
        return false;
    };
    if declares_value(step, terms, declaration) {
        return false;
    }
    // a `CLEAR` in front of S names V: `CLEAR v WITH 'A'`, `CLEAR v+2(1)`
    let clears_v = |j: usize| {
        blocks.lead(j) == Some("CLEAR")
            && step.statements[j]
                .clone()
                .any(|i| blocks.is_variable(i, text))
    };
    if blocks
        .procedure_before(k)
        .is_none_or(|mut front| front.any(clears_v))
    {
        return false;
    }
    // the next statement assigns to a component of V
    let Some(next) = step.statements.get(k + 1) else {
        return true;
    };
    let Some(first) = next.clone().find(|&i| terms.kind(i) != PRAGMA) else {
        return true;
    };
    let component = terms.kind(first) == WORD
        && !keyword_position(&step.text, step.tokens(), first, next.end - 1)
        && terms
            .text(first)
            .to_ascii_lowercase()
            .strip_prefix(&text.to_ascii_lowercase())
            .is_some_and(|rest| rest.starts_with('-'));
    !component
}

/// Whether the chain element of the declaration that starts at token
/// `declaration` contains a free `VALUE` other than in `VALUE IS INITIAL`.
fn declares_value(step: &Step, terms: &Terms, declaration: usize) -> bool {
    let Some(s) = step.statement_of(TokenIndex(declaration as u32)) else {
        return true;
    };
    let stmt = &step.statements[s];
    let Some(lead) = lead_at(step, stmt) else {
        return true;
    };
    let element = elements(terms, stmt, lead)
        .into_iter()
        .find(|e| e.start == declaration);
    let Some(element) = element else {
        return true;
    };
    element.clone().any(|i| {
        terms.free_is(i, "VALUE")
            && !(i + 2 < element.end
                && terms.free_is(i + 1, "IS")
                && terms.free_is(i + 2, "INITIAL"))
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, before, after, expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, before);
    }

    /// `body` in a method.
    fn method(body: &str) -> String {
        format!("METHOD m.\n{body}ENDMETHOD.\n")
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            &method("DATA lv_count TYPE i.\nCLEAR lv_count.\nlv_count = lines( lt_items ).\n"),
            &method("DATA lv_count TYPE i.\nlv_count = lines( lt_items ).\n"),
            &["CLEAR lv_count . → "],
        );
        case(
            &method(
                "DATA lv_text TYPE string.\nDATA lv_max TYPE i VALUE 5.\nCLEAR: ev_result, lv_text, lv_max.\n",
            ),
            &method(
                "DATA lv_text TYPE string.\nDATA lv_max TYPE i VALUE 5.\nCLEAR: ev_result, lv_max.\n",
            ),
            &["lv_text , → "],
        );
        case(
            &method(
                "DATA lv_text TYPE string.\nDATA lv_count TYPE i.\nCLEAR: ev_result, lv_text, lv_count.\n",
            ),
            &method("DATA lv_text TYPE string.\nDATA lv_count TYPE i.\nCLEAR: ev_result.\n"),
            &[", lv_text , lv_count → "],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none(&method(
            "DATA ls_line TYPE ty_line.\nCLEAR ls_line.\nls_line-id = 1.\n",
        ));
        none(&method(
            "DATA lv_count TYPE i.\nlv_count = 1.\nCLEAR lv_count.\n",
        ));
        none(&method(
            "DATA lv_flag TYPE abap_bool VALUE abap_true.\nCLEAR lv_flag.\n",
        ));
    }

    #[test]
    fn runs_in_a_chain() {
        let head = "DATA a TYPE i.\nDATA b TYPE i.\nDATA c TYPE i.\n";
        // a run at the start, in the middle, at the end; two runs
        case(
            &method(&format!("{head}CLEAR: a, b, p.\n")),
            &method(&format!("{head}CLEAR: p.\n")),
            &["a , b , → "],
        );
        case(
            &method(&format!("{head}CLEAR: p, a, b, q.\n")),
            &method(&format!("{head}CLEAR: p, q.\n")),
            &["a , b , → "],
        );
        case(
            &method(&format!("{head}CLEAR: p, a, b.\n")),
            &method(&format!("{head}CLEAR: p.\n")),
            &[", a , b → "],
        );
        case(
            &method(&format!("{head}CLEAR: a, p, b, q, c.\n")),
            &method(&format!("{head}CLEAR: p, q.\n")),
            &["a , → ", "b , → ", ", c → "],
        );
        // every element needless: the whole statement
        case(
            &method(&format!("{head}CLEAR: a, b, c.\n")),
            &method(head),
            &["CLEAR : a , b , c . → "],
        );
        case(
            &method(&format!("{head}CLEAR: a.\n")),
            &method(head),
            &["CLEAR : a . → "],
        );
    }

    #[test]
    fn starts_of_procedures() {
        // behind declarations and other CLEARs
        let src = "FORM f.\nDATA a TYPE i.\nTYPES t TYPE i.\nCONSTANTS c TYPE i VALUE 1.\nSTATICS s TYPE i.\nFIELD-SYMBOLS <f> TYPE any.\nCLEAR p.\nCLEAR a.\nENDFORM.\n";
        case(
            src,
            "FORM f.\nDATA a TYPE i.\nTYPES t TYPE i.\nCONSTANTS c TYPE i VALUE 1.\nSTATICS s TYPE i.\nFIELD-SYMBOLS <f> TYPE any.\nCLEAR p.\nENDFORM.\n",
            &["CLEAR a . → "],
        );
        // FUNCTION as well
        case(
            "FUNCTION f.\nDATA a TYPE i.\nCLEAR a.\nENDFUNCTION.\n",
            "FUNCTION f.\nDATA a TYPE i.\nENDFUNCTION.\n",
            &["CLEAR a . → "],
        );
        // VALUE IS INITIAL is the initial value
        case(
            &method("DATA a TYPE i VALUE IS INITIAL.\nCLEAR a.\n"),
            &method("DATA a TYPE i VALUE IS INITIAL.\n"),
            &["CLEAR a . → "],
        );
        // names in any letter case; a declaration in a chain
        case(
            &method("DATA: x TYPE i, LV_Y TYPE i.\nCLEAR lv_y.\nx = 1.\n"),
            &method("DATA: x TYPE i, LV_Y TYPE i.\nx = 1.\n"),
            &["CLEAR lv_y . → "],
        );
        // a component of another variable that only starts with the name
        case(
            &method("DATA ls TYPE t.\nCLEAR ls.\nls2-a = 1.\n"),
            &method("DATA ls TYPE t.\nls2-a = 1.\n"),
            &["CLEAR ls . → "],
        );
    }

    #[test]
    fn the_excluded_forms() {
        // not at the start
        none(&method("DATA a TYPE i.\na = 1.\nCLEAR a.\n"));
        none(&method("DATA a TYPE i.\nASSERT 1 = 1.\nCLEAR a.\n"));
        none(&method("DATA a TYPE i.\nmy_macro.\nCLEAR a.\n"));
        none(&method("DATA(a) = 1.\nCLEAR a.\n"));
        none(&method("DATA a TYPE i.\nIF 1 = 1.\nCLEAR a.\nENDIF.\n"));
        // outside procedures
        none("DATA a TYPE i.\nCLEAR a.\n");
        none("START-OF-SELECTION.\nDATA a TYPE i.\nCLEAR a.\n");
        none("CLASS c IMPLEMENTATION.\nDATA a TYPE i.\nCLEAR a.\nENDCLASS.\n");
        // not a local variable
        none(&method("CLEAR p.\n"));
        none(&method("STATICS s TYPE i.\nCLEAR s.\n"));
        none(&method("CONSTANTS k TYPE i VALUE 1.\nCLEAR k.\n"));
        none(&method("CLEAR a.\nDATA a TYPE i.\n"));
        none(&method(
            "DATA BEGIN OF s.\nDATA a TYPE i.\nDATA END OF s.\nCLEAR s.\n",
        ));
        none(&method(
            "DATA BEGIN OF s.\nDATA a TYPE i.\nDATA END OF s.\nCLEAR a.\n",
        ));
        // a VALUE other than IS INITIAL
        none(&method("DATA a TYPE i VALUE 1.\nCLEAR a.\n"));
        none(&method("DATA a TYPE string VALUE 'x'.\nCLEAR a.\n"));
        none(&method("DATA: a TYPE i, b TYPE i VALUE 1.\nCLEAR b.\n"));
        // components, field symbols, dereferences, WITH
        none(&method("DATA s TYPE t.\nCLEAR s-a.\n"));
        none(&method("FIELD-SYMBOLS <f> TYPE i.\nCLEAR <f>.\n"));
        none(&method("DATA r TYPE REF TO i.\nCLEAR r->*.\n"));
        none(&method("DATA a TYPE i.\nCLEAR a WITH 1.\n"));
        none(&method("DATA a TYPE i.\nCLEAR a WITH NULL.\n"));
        none(&method("DATA a TYPE i.\nCLEAR lo->a.\n"));
        // the next statement assigns to a component of the variable
        none(&method("DATA s TYPE t.\nCLEAR s.\n##NEEDED s-a = 1.\n"));
        none(&method("DATA s TYPE t.\nCLEAR s.\nS-a = 1.\n"));
        // a pragma in the statement
        none(&method("DATA a TYPE i.\nCLEAR a ##NEEDED.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: a, ##NEEDED b.\n"));
        // other colons and commas
        none(&method("DATA a TYPE i.\nCLEAR a: b.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: a, : b.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: a, , b.\n"));
        none(&method("DATA a TYPE i.\nCLEAR a, b.\n"));
        none(&method("DATA a TYPE i.\nCLEAR.\n"));
        // macro bodies
        none("DEFINE m.\n  CLEAR a.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn a_clear_in_front_that_names_the_variable() {
        // `CLEAR … WITH`, of the whole variable or of an offset, leaves it
        // not initial; so does a `CLEAR` of a structure's offset over a
        // component of type `n` (the substring has type `c`)
        none(&method(
            "DATA a TYPE c LENGTH 5.\nCLEAR a WITH 'A'.\nCLEAR a.\n",
        ));
        none(&method(
            "DATA a TYPE c LENGTH 5.\nCLEAR a+2(1) WITH 'A'.\nCLEAR a.\n",
        ));
        none(&method(
            "DATA a TYPE c LENGTH 5.\nCLEAR a WITH NULL.\nCLEAR a.\n",
        ));
        none(&method("DATA s TYPE t.\nCLEAR s+3(4).\nCLEAR s.\n"));
        // the other elements of the chain are still needless
        case(
            &method(
                "DATA a TYPE c LENGTH 5.\nDATA b TYPE i.\nCLEAR a(2) WITH 'A'.\nCLEAR: a, b.\n",
            ),
            &method("DATA a TYPE c LENGTH 5.\nDATA b TYPE i.\nCLEAR a(2) WITH 'A'.\nCLEAR: a.\n"),
            &[", b → "],
        );
        // a plain `CLEAR` in front: the first goes in this pass, the second
        // in the next
        case(
            &method("DATA a TYPE i.\nCLEAR a.\nCLEAR a.\n"),
            &method("DATA a TYPE i.\n"),
            &["CLEAR a . → "],
        );
        // an offset is no variable
        none(&method("DATA a TYPE c LENGTH 5.\nCLEAR a+2.\n"));
    }

    #[test]
    fn the_next_statement_decides_per_variable() {
        // the structure s is assigned to next, the variable a is not
        case(
            &method("DATA s TYPE t.\nDATA a TYPE i.\nCLEAR: s, a.\ns-a = 1.\n"),
            &method("DATA s TYPE t.\nDATA a TYPE i.\nCLEAR: s.\ns-a = 1.\n"),
            &[", a → "],
        );
    }

    #[test]
    fn comments() {
        // comment lines in front of the statement stay in front of what stays
        case(
            &method("DATA a TYPE i.\n\" reset\nCLEAR a.\na = 1.\n"),
            &method("DATA a TYPE i.\n\" reset\na = 1.\n"),
            &["CLEAR a . → "],
        );
        // comments on what would be removed
        none(&method("DATA a TYPE i.\nCLEAR a. \" reset\n"));
        none(&method("DATA a TYPE i.\nCLEAR \" reset\n  a.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: p, \" reset\n  a.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: p,\n  \" reset\n  a.\n"));
        none(&method("DATA a TYPE i.\nCLEAR: a, \" reset\n  p.\n"));
        case(
            &method("DATA a TYPE i.\nCLEAR: a,\n  \" reset\n  p.\n"),
            &method("DATA a TYPE i.\nCLEAR:\n  \" reset\n  p.\n"),
            &["a , → "],
        );
        // a comment on what stays is no obstacle
        case(
            &method("DATA a TYPE i.\nCLEAR: p, \" keep\n  q, a.\n"),
            &method("DATA a TYPE i.\nCLEAR: p, \" keep\n  q.\n"),
            &[", a → "],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 takes the colon of what remains
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-024"],
            None,
            &method("DATA a TYPE i.\nCLEAR: a, p.\n"),
            &method("DATA a TYPE i.\nCLEAR p.\n"),
        );
    }
}
