//! ABAP-FIX-013: assignment instead of `RECEIVING` (docs/REWRITES.md).

use super::blocks::Blocks;
use super::shared::{inline_declaration, tail_start, variable_name};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-013";

/// A statement that has the shape of conditions 1 to 5 and 8.
struct Shape {
    k: usize,
    /// The first token F.
    f: usize,
    /// The `(` of B and the `RECEIVING`.
    open: usize,
    receiving: usize,
    /// The receiver X, as a token range.
    x: Range<usize>,
    /// Whether X is an inline declaration.
    inline: bool,
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let shapes: Vec<Shape> = (0..step.statements.len())
        .filter_map(|k| shape(&terms, k, &step.statements[k]))
        .collect();
    if shapes.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    shapes
        .into_iter()
        .filter(|s| allowed_receiver(&terms, &blocks, s))
        .map(|s| edit(step, &s))
        .collect()
}

/// Conditions 1 to 5 and 8.
fn shape(terms: &Terms, k: usize, stmt: &Range<usize>) -> Option<Shape> {
    let f = stmt.start;
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 1
    let tail = tail_start(terms, stmt);
    if terms.kind(f) != WORD
        || f + 1 >= tail
        || !terms.glued(f + 1)
        || !matches!(terms.kind(f + 1), LPAREN | SELECTOR)
    {
        return None;
    }
    let mut j = f + 1;
    let mut open = None;
    while j < tail {
        if terms.nested_open(j) {
            if !terms.glued(j) {
                return None;
            }
            open = Some(j);
            j = terms.skip_nested(j, tail);
        } else {
            if !terms.glued(j)
                && !matches!(terms.kind(j), RPAREN | RBRACKET | RBRACE | TEMPLATE_TAIL)
            {
                return None;
            }
            open = None;
            j += 1;
        }
    }
    let open = open?;
    let close = tail - 1;
    if terms.kind(open) != LPAREN
        || terms.kind(open - 1) != WORD
        || terms.kind(close) != RPAREN
        || terms.matching_close(open) != Some(close)
        || terms.glued(open + 1)
    {
        return None;
    }
    // 3
    let inside = terms.at_depth_0(open + 1..close);
    let mut receivings = inside.iter().filter(|&&i| terms.free_is(i, "RECEIVING"));
    let receiving = *receivings.next()?;
    if receivings.next().is_some() {
        return None;
    }
    // 4
    if inside.iter().any(|&i| terms.free_is(i, "EXCEPTIONS"))
        || (open + 1..receiving).any(|i| inline_declaration(terms, i, receiving).is_some())
    {
        return None;
    }
    // 5
    let r = receiving + 1;
    if r + 2 >= close || terms.kind(r) != WORD || terms.glued(r) || !terms.free_is(r + 1, "=") {
        return None;
    }
    let x_start = r + 2;
    let (x_end, inline) = match inline_declaration(terms, x_start, close) {
        Some(end) => (end, true),
        None if terms.is_name(x_start)
            && !terms.text(x_start).starts_with('<')
            && !terms.text(x_start).contains('+') =>
        {
            (x_start + 1, false)
        }
        None => return None,
    };
    if x_end != close {
        return None;
    }
    // 8
    if (receiving..x_end).any(|i| {
        terms.kind(i) == PRAGMA || terms.has_trailing_comment(i) || terms.has_leading_comment(i)
    }) {
        return None;
    }
    Some(Shape {
        k,
        f,
        open,
        receiving,
        x: x_start..x_end,
        inline,
    })
}

/// Conditions 6 and 7.
fn allowed_receiver(terms: &Terms, blocks: &Blocks, s: &Shape) -> bool {
    // 7
    if blocks.procedure(s.k).is_none() || blocks.in_try(s.k) {
        return false;
    }
    if s.inline {
        return true;
    }
    let name = variable_name(terms.text(s.x.start));
    if blocks.declaration(s.k, name).is_none() {
        return false;
    }
    // 6
    !(s.open + 1..s.receiving).any(|i| blocks.is_variable(i, name) && !terms.free_is(i + 1, "="))
}

fn edit(step: &Step, s: &Shape) -> Edit {
    let at = |i: usize| TokenIndex(i as u32);
    let f = s.f;
    let mut with = vec![Item::Kept {
        token: at(s.x.start),
        glued: step.tokens()[f].glued,
    }];
    with.extend((s.x.start + 1..s.x.end).map(|i| Item::keep(step, i)));
    with.push(Item::New {
        text: "=".to_string(),
        glued: false,
    });
    with.push(Item::New {
        text: step.token_text(at(f)).to_string(),
        glued: false,
    });
    with.extend((f + 1..s.receiving).map(|i| Item::keep(step, i)));
    Edit {
        rule: ID,
        anchor: at(s.receiving),
        range: f..s.x.end,
        with,
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    /// `body` in a method after `DATA lv_count TYPE i.`.
    fn method(body: &str) -> String {
        format!("METHOD m.\n  DATA lv_count TYPE i.\n{body}ENDMETHOD.\n")
    }

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, &method(before), &method(after), expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, &method(before));
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "  lo_obj->count( EXPORTING iv_from = 1 RECEIVING rv_count = lv_count ).\n",
            "  lv_count = lo_obj->count( EXPORTING iv_from = 1 ).\n",
            &[
                "lo_obj -> count ( EXPORTING iv_from = 1 RECEIVING rv_count = lv_count → lv_count += +lo_obj -> count ( EXPORTING iv_from = 1",
            ],
        );
        case(
            "  lo_obj->get_list( IMPORTING et_messages = lt_messages RECEIVING rt_list = DATA(lt_list) ).\n",
            "  DATA(lt_list) = lo_obj->get_list( IMPORTING et_messages = lt_messages ).\n",
            &[
                "lo_obj -> get_list ( IMPORTING et_messages = lt_messages RECEIVING rt_list = DATA ( lt_list ) → DATA ( lt_list ) += +lo_obj -> get_list ( IMPORTING et_messages = lt_messages",
            ],
        );
        case(
            "  /ui2/cl_json=>serialize( EXPORTING data = ls_data RECEIVING r_json = FINAL(lv_json) ).\n",
            "  FINAL(lv_json) = /ui2/cl_json=>serialize( EXPORTING data = ls_data ).\n",
            &[
                "/ui2/cl_json => serialize ( EXPORTING data = ls_data RECEIVING r_json = FINAL ( lv_json ) → FINAL ( lv_json ) += +/ui2/cl_json => serialize ( EXPORTING data = ls_data",
            ],
        );
        case(
            "  \" number of open items\n  lo_obj->get_count( RECEIVING rv_count = lv_count ) ##NEEDED.\n",
            "  \" number of open items\n  lv_count = lo_obj->get_count( ) ##NEEDED.\n",
            &[
                "lo_obj -> get_count ( RECEIVING rv_count = lv_count → lv_count += +lo_obj -> get_count (",
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("  lo_obj->m( RECEIVING r = lv_count EXCEPTIONS failed = 1 ).\n");
        none("  lo_obj->m( IMPORTING e = DATA(lv_e) RECEIVING r = lv_count ).\n");
        none("  lo_obj->m( RECEIVING r = <ls_line>-value ).\n");
        none("  lo_obj->m( IMPORTING e = lv_count RECEIVING r = lv_count ).\n");
        none("  lo_obj->m( RECEIVING r = mv_attribute ).\n");
        none("  lo_obj->m(\n*   iv_mode = 'A'\n    RECEIVING r = lv_count ).\n");
    }

    #[test]
    fn the_forms_of_the_call() {
        case(
            "  m( RECEIVING r = lv_count ).\n",
            "  lv_count = m( ).\n",
            &["m ( RECEIVING r = lv_count → lv_count += +m ("],
        );
        case(
            "  lo->get( )->m( RECEIVING r = lv_count ).\n",
            "  lv_count = lo->get( )->m( ).\n",
            &["lo -> get ( ) -> m ( RECEIVING r = lv_count → lv_count += +lo -> get ( ) -> m ("],
        );
        // F is followed by a glued ( or a selector
        none("  lt_t[ 1 ]->m( RECEIVING r = lv_count ).\n");
        // a component of a local structure
        case(
            "  DATA ls_s TYPE zs.\n  lo->m( RECEIVING r = ls_s-comp ).\n",
            "  DATA ls_s TYPE zs.\n  ls_s-comp = lo->m( ).\n",
            &["lo -> m ( RECEIVING r = ls_s-comp → ls_s-comp += +lo -> m ("],
        );
        // the call is not the whole statement
        none("  lv_count = lo->m( RECEIVING r = lv_count ).\n");
        none("  lo->m( RECEIVING r = lv_count )->n( ).\n");
        none("  lo->m( ) RECEIVING r = lv_count.\n");
        none("  CALL METHOD lo->m( RECEIVING r = lv_count ).\n");
        none("  lo->m( RECEIVING r = lv_count ) + 1.\n");
        none("  lo ->m( RECEIVING r = lv_count ).\n");
        none("  lo->m( RECEIVING r = lv_count, a = 1 ).\n");
        none("  lo->m: ( RECEIVING r = lv_count ).\n");
    }

    #[test]
    fn the_forms_of_the_receiving_part() {
        none("  lo->m( RECEIVING ).\n");
        none("  lo->m( RECEIVING r ).\n");
        none("  lo->m( RECEIVING r = ).\n");
        none("  lo->m( RECEIVING r = lv_count + 1 ).\n");
        none("  lo->m( RECEIVING r = lv_count lv_other ).\n");
        none("  lo->m( RECEIVING r = lv_count->x ).\n");
        none("  lo->m( RECEIVING r = lt_t[ 1 ] ).\n");
        none("  lo->m( RECEIVING r = 1 ).\n");
        none("  lo->m( RECEIVING r = lv_count RECEIVING s = lv_count ).\n");
        // a nested call with its own RECEIVING does not count
        none("  lo->m( a = n( RECEIVING r = lv_count ) ).\n");
        // an inline declaration before RECEIVING, at any depth
        none("  lo->m( a = n( b = DATA(lv_x) ) RECEIVING r = lv_count ).\n");
        none("  lo->m( IMPORTING e = FINAL(lv_x) RECEIVING r = lv_count ).\n");
        // an inline declaration behind the receiver is no other parameter
        none("  lo->m( RECEIVING r = lv_count IMPORTING e = DATA(lv_e) ).\n");
        // EXCEPTIONS at depth 0 only
        case(
            "  lo->m( a = n( EXCEPTIONS = 1 ) RECEIVING r = lv_count ).\n",
            "  lv_count = lo->m( a = n( EXCEPTIONS = 1 ) ).\n",
            &[
                "lo -> m ( a = n ( EXCEPTIONS = 1 ) RECEIVING r = lv_count → lv_count += +lo -> m ( a = n ( EXCEPTIONS = 1 )",
            ],
        );
    }

    #[test]
    fn the_receiver_in_the_other_parameters() {
        // an output that is the receiver, in any letter case and as a
        // component
        none("  lo->m( IMPORTING e = LV_COUNT RECEIVING r = lv_count ).\n");
        none("  lo->m( a = lv_count RECEIVING r = lv_count ).\n");
        none("  DATA ls_s TYPE zs.\n  lo->m( a = ls_s-x RECEIVING r = ls_s-y ).\n");
        // with an offset and a length, or as the offset of another word
        none("  lo->m( IMPORTING e = lv_count+2(1) RECEIVING r = lv_count ).\n");
        none("  lo->m( IMPORTING e = lv_count+2 RECEIVING r = lv_count ).\n");
        none("  lo->m( IMPORTING e = lv_y+lv_count(1) RECEIVING r = lv_count ).\n");
        none("  DATA ls_s TYPE zs.\n  lo->m( IMPORTING e = ls_s-x+1(1) RECEIVING r = ls_s-y ).\n");
        // a formal parameter named like the receiver is no use
        case(
            "  lo->m( lv_count = 1 RECEIVING r = lv_count ).\n",
            "  lv_count = lo->m( lv_count = 1 ).\n",
            &[
                "lo -> m ( lv_count = 1 RECEIVING r = lv_count → lv_count += +lo -> m ( lv_count = 1",
            ],
        );
        // after the receiver nothing counts
        case(
            "  lo->m( RECEIVING r = lv_count ).\n  lv_count = lv_count + 1.\n",
            "  lv_count = lo->m( ).\n  lv_count = lv_count + 1.\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
        // an inline declaration needs no check
        case(
            "  lo->m( a = lt_list RECEIVING r = DATA(lt_list) ).\n",
            "  DATA(lt_list) = lo->m( a = lt_list ).\n",
            &[
                "lo -> m ( a = lt_list RECEIVING r = DATA ( lt_list ) → DATA ( lt_list ) += +lo -> m ( a = lt_list",
            ],
        );
    }

    #[test]
    fn the_receiver_must_be_local() {
        // in a procedure, outside TRY at any depth
        none("  TRY.\n    lo->m( RECEIVING r = lv_count ).\n  CATCH cx.\n  ENDTRY.\n");
        none("  TRY.\n  CATCH cx.\n    lo->m( RECEIVING r = lv_count ).\n  ENDTRY.\n");
        none(
            "  TRY.\n    IF a = 1.\n      lo->m( RECEIVING r = DATA(lv_x) ).\n    ENDIF.\n  CATCH cx.\n  ENDTRY.\n",
        );
        // a loop is no problem
        case(
            "  LOOP AT lt INTO ls.\n    lo->m( RECEIVING r = lv_count ).\n  ENDLOOP.\n",
            "  LOOP AT lt INTO ls.\n    lv_count = lo->m( ).\n  ENDLOOP.\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
        // after the TRY block
        case(
            "  TRY.\n  CATCH cx.\n  ENDTRY.\n  lo->m( RECEIVING r = lv_count ).\n",
            "  TRY.\n  CATCH cx.\n  ENDTRY.\n  lv_count = lo->m( ).\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
        // attributes, parameters, global variables, STATICS
        none("  lo->m( RECEIVING r = mv_attribute ).\n");
        none("  STATICS lv_s TYPE i.\n  lo->m( RECEIVING r = lv_s ).\n");
        // outside a procedure
        testing::none(ID, edits, "lo->m( RECEIVING r = lv_count ).\n");
        testing::none(
            ID,
            edits,
            "DATA lv_count TYPE i.\nlo->m( RECEIVING r = lv_count ).\n",
        );
        testing::none(
            ID,
            edits,
            "START-OF-SELECTION.\n  DATA lv_count TYPE i.\n  lo->m( RECEIVING r = lv_count ).\n",
        );
        // declared in front of the statement, in a form or a function
        testing::case(
            ID,
            edits,
            "FORM f.\n  DATA lv_count TYPE i.\n  lo->m( RECEIVING r = lv_count ).\nENDFORM.\n",
            "FORM f.\n  DATA lv_count TYPE i.\n  lv_count = lo->m( ).\nENDFORM.\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
        // an inline declaration outside a procedure
        testing::none(ID, edits, "lo->m( RECEIVING r = DATA(lv_x) ).\n");
    }

    #[test]
    fn the_parameter_name_and_the_receiver_kinds() {
        none("  lo->m( RECEIVING r = <lv_count> ).\n");
        none("  lo->m( RECEIVING r = lo2->x ).\n");
        none("  lo->m( RECEIVING r = lv_count(2) ).\n");
        // an offset without a length: the method could change `mv_off`
        none("  lo->m( RECEIVING r = lv_count+2 ).\n");
        none("  DATA ls_s TYPE zs.\n  lo->m( RECEIVING r = ls_s-x+mv_off ).\n");
        none("  lo->m( RECEIVING r =lv_count ).\n");
        none("  lo->m( RECEIVING =lv_count ).\n");
    }

    #[test]
    fn comments_and_pragmas() {
        none("  lo->m( RECEIVING \" c\n    r = lv_count ).\n");
        none("  lo->m( RECEIVING r \" c\n    = lv_count ).\n");
        none("  lo->m( RECEIVING r = \" c\n    lv_count ).\n");
        none("  lo->m( RECEIVING r = lv_count \" c\n  ).\n");
        none("  lo->m(\n    \" the receiver\n    RECEIVING r = lv_count ).\n");
        none("  lo->m( RECEIVING ##P r = lv_count ).\n");
        none("  lo->m( RECEIVING r = ##P lv_count ).\n");
        none("  lo->m( RECEIVING r ##P = lv_count ).\n");
        // a comment elsewhere in the bracket stays where it is
        case(
            "  lo->m( a = 1 \" first\n    RECEIVING r = lv_count ).\n",
            "  lv_count = lo->m( a = 1 \" first\n    ).\n",
            &["lo -> m ( a = 1 RECEIVING r = lv_count → lv_count += +lo -> m ( a = 1"],
        );
        // a comment line in front of the statement stays in front of it
        case(
            "  \" count\n  lo->m( RECEIVING r = lv_count ).\n",
            "  \" count\n  lv_count = lo->m( ).\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
        // a pragma at the end stays
        case(
            "  lo->m( RECEIVING r = lv_count ) ##NEEDED.\n",
            "  lv_count = lo->m( ) ##NEEDED.\n",
            &["lo -> m ( RECEIVING r = lv_count → lv_count += +lo -> m ("],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        use crate::Release;
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-013"],
            Some(Release::new(7, 58)),
            &method("  CALL METHOD lo->m EXPORTING a = 1 RECEIVING r = lv_count.\n"),
            &method("  lv_count = lo->m( EXPORTING a = 1 ).\n"),
        );
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-013"],
            Some(Release::new(7, 58)),
            &method("  lo->m( EXPORTING a = 1 RECEIVING r = lv_count ).\n"),
            &method("  lv_count = lo->m( a = 1 ).\n"),
        );
    }
}
