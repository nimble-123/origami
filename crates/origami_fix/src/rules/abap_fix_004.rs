//! ABAP-FIX-004: assignment instead of `MOVE … TO` (docs/REWRITES.md).

use super::shared::{chain_elements, only_chain_comments};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-004";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(step, &terms, stmt))
        .collect()
}

fn edit(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("MOVE") {
        return None;
    }
    let m = stmt.start;
    let period = stmt.end - 1;
    // a verbatim token never belongs to a rewritten statement
    if stmt.clone().any(|i| terms.kind(i) == OPAQUE) {
        return None;
    }
    // "Chains"
    if terms.kind(m + 1) == COLON {
        return chain(step, terms, stmt);
    }
    // 2
    if stmt.clone().any(|i| matches!(terms.kind(i), COLON | COMMA)) {
        return None;
    }
    // 3 to 5
    let (t, d_end) = parts(terms, m + 1..period)?;
    // 6
    if terms.has_trailing_comment(m) {
        return None;
    }
    let (last_s, trailing_t) = (
        terms.has_trailing_comment(t - 1),
        terms.has_trailing_comment(t),
    );
    if trailing_t && last_s {
        return None;
    }
    if terms.glued(d_end) && (last_s || trailing_t) {
        return None;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(m as u32),
        range: m..d_end,
        with: assignment(step, terms, m + 1..t, t, terms.glued(m)),
    })
}

/// Conditions 3 to 5 for the tokens `range` in the place of those between
/// `MOVE` and the period: the position of `TO` and the end of the target.
fn parts(terms: &Terms, range: Range<usize>) -> Option<(usize, usize)> {
    // 3
    let mut ts = terms
        .at_depth_0(range.clone())
        .into_iter()
        .filter(|&i| terms.free_is(i, "TO") || terms.free_is(i, "?TO"));
    let t = ts.next()?;
    if ts.next().is_some() {
        return None;
    }
    // 4
    let first = (range.start..t).find(|&i| terms.kind(i) != PRAGMA)?;
    if terms.free_is(first, "EXACT") {
        return None;
    }
    // 5
    let d_start = t + 1;
    if d_start >= range.end || !terms.is_name(d_start) {
        return None;
    }
    let d_end = terms.data_object(d_start)?;
    if d_end > range.end || !(d_end..range.end).all(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    Some((t, d_end))
}

/// The sequence of one assignment: the target after `TO` at `t`, `=` or
/// `?=`, the source `s`. The first item takes `first_glued`.
fn assignment(
    step: &Step,
    terms: &Terms,
    s: Range<usize>,
    t: usize,
    first_glued: bool,
) -> Vec<Item> {
    let d_end = terms.data_object(t + 1).unwrap_or(t + 1);
    let at = |i: usize| TokenIndex(i as u32);
    let kept = |i: usize, glued: bool| Item::Kept {
        token: at(i),
        glued,
    };
    let mut with = Vec::new();
    with.push(kept(t + 1, first_glued));
    with.extend((t + 2..d_end).map(|i| Item::keep(step, i)));
    with.push(Item::New {
        text: if terms.text(t).starts_with('?') {
            "?="
        } else {
            "="
        }
        .to_string(),
        glued: false,
    });
    with.push(kept(s.start, false));
    with.extend((s.start + 1..s.end).map(|i| Item::keep(step, i)));
    with
}

/// "Chains (E2)": `MOVE: e1, e2, … en.`
fn chain(step: &Step, terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    let m = stmt.start;
    let elements = chain_elements(terms, stmt)?;
    if !only_chain_comments(terms, stmt) || stmt.clone().any(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    let mut with = Vec::new();
    let mut last = m;
    for (n, e) in elements.iter().enumerate() {
        let (t, d_end) = parts(terms, e.clone())?;
        with.extend(assignment(
            step,
            terms,
            e.start..t,
            t,
            n == 0 && terms.glued(m),
        ));
        if n + 1 < elements.len() {
            with.push(Item::converted(step, e.end));
        }
        last = d_end;
    }
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(m as u32),
        range: m..last,
        with,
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

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "MOVE 1 TO ev_result.\n",
            "ev_result = 1.\n",
            &["MOVE 1 TO ev_result → ev_result += 1"],
        );
        case(
            "MOVE lo_source ?TO lo_dest.\n",
            "lo_dest ?= lo_source.\n",
            &["MOVE lo_source ?TO lo_dest → lo_dest +?= lo_source"],
        );
        case(
            "MOVE get_next_date( iv_year = iv_year ) TO ls_result-date.\n",
            "ls_result-date = get_next_date( iv_year = iv_year ).\n",
            &[
                "MOVE get_next_date ( iv_year = iv_year ) TO ls_result-date → ls_result-date += get_next_date ( iv_year = iv_year )",
            ],
        );
        case(
            "MOVE '12' TO ev_start+4(2).\n",
            "ev_start+4(2) = '12'.\n",
            &["MOVE '12' TO ev_start+4 ( 2 ) → ev_start+4 ( 2 ) += '12'"],
        );
        case(
            "MOVE 'Payload'(111) TO lo_toolbar->text.\n",
            "lo_toolbar->text = 'Payload'(111).\n",
            &[
                "MOVE 'Payload' ( 111 ) TO lo_toolbar -> text → lo_toolbar -> text += 'Payload' ( 111 )",
            ],
        );
        case(
            "MOVE a ##NEEDED TO b.\n",
            "b = a ##NEEDED.\n",
            &["MOVE a ##NEEDED TO b → b += a ##NEEDED"],
        );
        case(
            "\" status of the view\nMOVE <vim_total_struc> TO zadf_v_config. \" whole line\n",
            "\" status of the view\nzadf_v_config = <vim_total_struc>. \" whole line\n",
            &["MOVE <vim_total_struc> TO zadf_v_config → zadf_v_config += <vim_total_struc>"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("MOVE EXACT a TO b.\n");
        none("MOVE a TO b PERCENTAGE 50.\n");
        none("MOVE a TO lt_tab[ 1 ]-comp.\n");
        none("MOVE to TO b.\n");
        none("MOVE a \" source\n  TO b.\n");
        none("MOVE-CORRESPONDING a TO b.\n");
    }

    #[test]
    fn the_excluded_forms() {
        // chains
        none("MOVE a TO: b, c.\n");
        none("MOVE EXACT: a TO b, c TO d.\n");
        // MOVE EXACT in any case, and after a pragma
        none("move exact a to b.\n");
        none("MOVE ##P EXACT a TO b.\n");
        // a call in the target, a pragma in front of the target, a inline declaration
        none("MOVE a TO lo_obj->get( )->attr.\n");
        none("MOVE a TO ##P b.\n");
        none("MOVE a TO DATA(b).\n");
        none("MOVE a TO FINAL(b).\n");
        // a target that is not a data object, nothing behind the target but pragmas
        none("MOVE a TO b + c.\n");
        none("MOVE a TO 'lit'.\n");
        // the target is a name: no number, no sign
        none("MOVE a TO 1.\n");
        none("MOVE a TO -1.\n");
        none("MOVE a TO +1.\n");
        none("MOVE a TO |text|.\n");
        none("MOVE a TO.\n");
        none("MOVE TO b.\n");
        none("MOVE ##P TO b.\n");
        // a variable named to
        none("MOVE a TO to.\n");
        // TO inside a nested or a plain bracket does not count, a second one at depth 0 does
        none("MOVE a TO b TO c.\n");
        case(
            "MOVE ( a TO c ) TO b.\n",
            "b = ( a TO c ).\n",
            &["MOVE ( a TO c ) TO b → b += ( a TO c )"],
        );
        case(
            "MOVE get( to = 1 ) TO b.\n",
            "b = get( to = 1 ).\n",
            &["MOVE get ( to = 1 ) TO b → b += get ( to = 1 )"],
        );
        // not the first token, not in keyword position
        none("##P MOVE a TO b.\n");
        none("move = a TO b.\n");
        none("MOVE( a ).\n");
        // MOVE as a macro argument or in another statement
        none("my_macro MOVE a TO b.\n");
        none("IF a = b. MOVE-CORRESPONDING c TO d. ENDIF.\n");
        none("DEFINE m.\n  MOVE &1 TO &2.\nEND-OF-DEFINITION.\n");
    }

    #[test]
    fn data_objects_as_target_and_source() {
        for (target, shown) in [
            ("ls_struc-comp", "ls_struc-comp"),
            ("<ls_line>-comp", "<ls_line>-comp"),
            ("sy-subrc", "sy-subrc"),
            ("zcl_c=>c_max", "zcl_c => c_max"),
            ("lo_obj->attr-comp", "lo_obj -> attr-comp"),
            ("lr_ref->*", "lr_ref -> *"),
            ("lo_obj->if_x~attr", "lo_obj -> if_x ~ attr"),
            ("lv_x+lv_off(lv_len)", "lv_x+lv_off ( lv_len )"),
            ("lv_x(*)", "lv_x ( * )"),
            ("group", "group"),
        ] {
            case(
                &format!("MOVE a TO {target}.\n"),
                &format!("{target} = a.\n"),
                &[&format!("MOVE a TO {shown} → {shown} += a")],
            );
        }
        // sources of every kind
        for (source, shown) in [
            ("lines( lt_tab )", "lines ( lt_tab )"),
            ("lt_tab[ 1 ]-comp", "lt_tab [ 1 ] -comp"),
            ("|text { a }|", "|text { a }|"),
            ("|text|", "|text|"),
            ("a + b", "a + b"),
            ("`str`", "`str`"),
            ("VALUE #( )", "VALUE # ( )"),
            ("-1", "-1"),
        ] {
            case(
                &format!("MOVE {source} TO b.\n"),
                &format!("b = {source}.\n"),
                &[&format!("MOVE {shown} TO b → b += {shown}")],
            );
        }
    }

    #[test]
    fn layout_and_case() {
        case("move a to b.\n", "b = a.\n", &["move a to b → b += a"]);
        case("MOVE a TO\n  b .\n", "b = a .\n", &["MOVE a TO b → b += a"]);
        // the glued flag of MOVE goes to the target
        case(
            "a = 1.MOVE b TO c.\n",
            "a = 1.c = b.\n",
            &["MOVE b TO c → c += b"],
        );
    }

    #[test]
    fn pragmas() {
        // a pragma in the source moves with it, after the target stays
        case(
            "MOVE a TO b ##NEEDED.\n",
            "b = a ##NEEDED.\n",
            &["MOVE a TO b → b += a"],
        );
        case(
            "MOVE a ##P1 TO b ##P2.\n",
            "b = a ##P1 ##P2.\n",
            &["MOVE a ##P1 TO b → b += a ##P1"],
        );
        case(
            "MOVE ##P a TO b.\n",
            "b = ##P a.\n",
            &["MOVE ##P a TO b → b += ##P a"],
        );
    }

    #[test]
    fn comments() {
        // a comment on the source and on the target
        case(
            "MOVE a TO b. \" c\n",
            "b = a. \" c\n",
            &["MOVE a TO b → b += a"],
        );
        // the leading comments of MOVE, TO and the target lead the target
        case(
            "\" m\nMOVE a\n  \" t\n  TO\n  \" d\n  b.\n",
            "\" m\n  \" t\n  \" d\nb = a.\n",
            &["MOVE a TO b → b += a"],
        );
    }

    #[test]
    fn comments_the_edit_cannot_place() {
        // MOVE has a trailing comment
        none("MOVE \" c\n  a TO b.\n");
        // two end-of-line comments would meet on the source
        none("MOVE a \" one\n  TO \" two\n  b.\n");
        // the period is glued
        none("MOVE a \" c\n  TO b.\n");
        none("MOVE a TO \" c\n  b.\n");
    }

    #[test]
    fn a_comment_that_can_be_placed() {
        case(
            "MOVE a TO \" c\n  b \" d\n  .\n",
            "b \" d\n= a \" c\n  .\n",
            &["MOVE a TO b → b += a"],
        );
        case(
            "MOVE a \" c\n  TO b \" d\n  .\n",
            "b \" d\n= a \" c\n  .\n",
            &["MOVE a TO b → b += a"],
        );
    }

    #[test]
    fn several_statements() {
        case(
            "MOVE 1 TO a.\nMOVE: 2 TO b, 3 TO c.\nMOVE EXACT 4 TO d.\nMOVE 5 TO e.\n",
            "a = 1.\nb = 2. c = 3.\nMOVE EXACT 4 TO d.\ne = 5.\n",
            &[
                "MOVE 1 TO a → a += 1",
                "MOVE : 2 TO b , 3 TO c → b += 2 +. c += 3",
                "MOVE 5 TO e → e += 5",
            ],
        );
    }

    #[test]
    fn chains() {
        case(
            "MOVE: a TO b, c TO d.\n",
            "b = a. d = c.\n",
            &["MOVE : a TO b , c TO d → b += a +. d += c"],
        );
        case(
            "MOVE: a ?TO b, c TO d, e TO f.\n",
            "b ?= a. d = c. f = e.\n",
            &["MOVE : a ?TO b , c TO d , e TO f → b +?= a +. d += c +. f += e"],
        );
        // the glued flag of MOVE goes to the first target only
        case(
            "x = 1.MOVE: a TO b, c TO d.\n",
            "x = 1.b = a. d = c.\n",
            &["MOVE : a TO b , c TO d → b += a +. d += c"],
        );
        // comments: leading MOVE, behind a comma and behind the period
        case(
            "\" m\nMOVE: a TO b, \" one\n  c TO d. \" end\n",
            "\" m\nb = a. \" one\n  d = c. \" end\n",
            &["MOVE : a TO b , c TO d → b += a +. d += c"],
        );
    }

    #[test]
    fn chains_left_as_written() {
        // a chain of one belongs to ABAP-FIX-003
        none("MOVE: a TO b.\n");
        // the colon does not directly follow MOVE
        none("MOVE a TO: b, c.\n");
        none("MOVE EXACT: a TO b, c TO d.\n");
        // an element that fails conditions 3 to 5
        none("MOVE: a TO b, EXACT c TO d.\n");
        none("MOVE: a TO b, c TO lt[ 1 ]-x.\n");
        none("MOVE: a TO b, c.\n");
        none("MOVE: a TO b, to TO d.\n");
        none("MOVE: a TO b PERCENTAGE 50, c TO d.\n");
        // an empty element, a second colon, a comma inside a bracket
        none("MOVE: a TO b, , c TO d.\n");
        none("MOVE: a TO b, : c TO d.\n");
        none("MOVE: f( a, b ) TO d, c TO e.\n");
        none("MOVE: f( a TO b ) TO d.\n");
        // pragmas, comments the edit cannot place
        none("MOVE: a TO b ##NEEDED, c TO d.\n");
        none("MOVE: a \" c\n  TO b, c TO d.\n");
        none("MOVE: a TO b, c TO d \" c\n  .\n");
        none("MOVE: \" c\n  a TO b, c TO d.\n");
        none("MOVE: a TO b,\n  \" two\n  c TO d.\n");
    }

    #[test]
    fn a_chain_of_one_is_left_to_abap_fix_003() {
        none("MOVE: a TO b.\n");
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 runs first: the chain of one loses its colon
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-004"],
            None,
            "MOVE: a TO b.\n",
            "b = a.\n",
        );
        // the statement is in name position now, so ABAP-FIX-001 finds the
        // operator in the second pass
        testing::together(
            &["ABAP-FIX-001", "ABAP-FIX-004"],
            None,
            "MOVE xsdbool( a EQ b ) TO c.\n",
            "c = xsdbool( a = b ).\n",
        );
        // ABAP-FIX-008 rewrites the source independently
        testing::together(
            &["ABAP-FIX-004", "ABAP-FIX-008"],
            None,
            "MOVE lo->m( EXPORTING a = 1 ) TO b.\n",
            "b = lo->m( a = 1 ).\n",
        );
        // ABAP-FIX-007 finds the brackets of an xsdbool( ) in the source
        testing::together(
            &["ABAP-FIX-004", "ABAP-FIX-007"],
            None,
            "MOVE xsdbool( ( a < b ) ) TO c.\n",
            "c = xsdbool( a < b ).\n",
        );
    }
}
