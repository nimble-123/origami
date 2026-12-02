//! ABAP-FIX-010: `NEW` instead of `CREATE OBJECT` (docs/REWRITES.md).

use super::blocks::Blocks;
use super::shared::{contains_word, exporting, tail_start, variable_name};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-010";

/// A statement that has the shape of conditions 1 to 5.
struct Shape {
    /// The statement's index.
    k: usize,
    /// The target O.
    o: usize,
    /// The class K, if there is one.
    class: Option<usize>,
    /// The parameter list P, if there is one.
    parameters: Option<Range<usize>>,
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
    let verbatim: Vec<&str> = (0..step.tokens().len())
        .filter(|&i| terms.kind(i) == OPAQUE)
        .map(|i| terms.text(i))
        .collect();
    shapes
        .into_iter()
        .filter(|s| local_and_unused(step, &terms, &blocks, &verbatim, s))
        .map(|s| edit(step, &terms, &s))
        .collect()
}

/// Conditions 1 to 5.
fn shape(terms: &Terms, k: usize, stmt: &Range<usize>) -> Option<Shape> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("CREATE")
        || stmt.len() < 4
        || !terms.free_is(stmt.start + 1, "OBJECT")
    {
        return None;
    }
    let c = stmt.start;
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let o = c + 2;
    if o >= stmt.end - 1
        || !terms.is_name(o)
        || terms.glued(o)
        || terms.text(o).starts_with('<')
        || terms.text(o).contains(['-', '+'])
        || (terms.kind(o + 1) != PERIOD && terms.glued(o + 1))
    {
        return None;
    }
    // 4
    let tail = tail_start(terms, stmt);
    let mut next = o + 1;
    let mut class = None;
    if terms.free_is(next, "TYPE") {
        let k = next + 1;
        if k >= tail || terms.kind(k) != WORD || (terms.kind(k + 1) != PERIOD && terms.glued(k + 1))
        {
            return None;
        }
        class = Some(k);
        next = k + 1;
    }
    let parameters = exporting(terms, next, tail)?;
    // 5
    let e = parameters.as_ref().map(|(e, _)| *e);
    if [Some(c), Some(c + 1), class, e]
        .into_iter()
        .flatten()
        .any(|i| terms.has_trailing_comment(i))
    {
        return None;
    }
    Some(Shape {
        k,
        o,
        class,
        parameters: parameters.map(|(_, p)| p),
    })
}

/// Conditions 6 to 9.
fn local_and_unused(
    step: &Step,
    terms: &Terms,
    blocks: &Blocks,
    verbatim: &[&str],
    s: &Shape,
) -> bool {
    let stmt = &step.statements[s.k];
    // 6
    let Some(procedure) = blocks.procedure(s.k) else {
        return false;
    };
    let name = variable_name(terms.text(s.o));
    let Some(declaration) = blocks.declaration(s.k, name) else {
        return false;
    };
    // 7
    if blocks.in_loop_or_try(s.k) {
        return false;
    }
    // 8
    let used = |range: Range<usize>| {
        range
            .filter(|&i| i != declaration)
            .any(|i| blocks.is_variable(i, name))
    };
    if used(s.o + 1..stmt.end)
        || (procedure + 1..s.k).any(|j| used(step.statements[j].clone()))
        || verbatim.iter().any(|t| contains_word(t, terms.text(s.o)))
    {
        return false;
    }
    // 9
    !(procedure + 1..s.k).any(|j| {
        let range = step.statements[j].clone();
        blocks.lead(j) == Some("ASSIGN")
            && range
                .into_iter()
                .any(|i| terms.kind(i) == LPAREN && !terms.glued(i))
    })
}

fn edit(step: &Step, terms: &Terms, s: &Shape) -> Edit {
    let c = step.statements[s.k].start;
    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let end = s
        .parameters
        .as_ref()
        .map(|p| p.end)
        .or(s.class.map(|k| k + 1))
        .unwrap_or(s.o + 1);
    let mut with = vec![
        Item::Kept {
            token: at(s.o),
            glued: terms.glued(c),
        },
        new("=", false),
        new("NEW", false),
    ];
    with.push(match s.class {
        Some(k) => Item::Kept {
            token: at(k),
            glued: false,
        },
        None => new("#", false),
    });
    with.push(new("(", true));
    if let Some(p) = &s.parameters {
        with.push(Item::Kept {
            token: at(p.start),
            glued: false,
        });
        with.extend((p.start + 1..p.end).map(|i| Item::keep(step, i)));
    }
    with.push(new(")", false));
    Edit {
        rule: ID,
        anchor: at(c),
        range: c..end,
        with,
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::Release;
    use crate::rules::testing;

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(
            ID,
            edits,
            Some(Release::new(7, 40)),
            before,
            after,
            expected,
        );
    }

    fn none(before: &str) {
        case(before, before, &[]);
    }

    /// `body` in a method of a class, after the declaration of `lo`.
    fn method(body: &str) -> String {
        format!("METHOD m.\n  DATA lo TYPE REF TO lcl_x.\n{body}ENDMETHOD.\n")
    }

    fn rewritten(body: &str, after: &str, expected: &str) {
        case(&method(body), &method(after), &[expected]);
    }

    fn unchanged(body: &str) {
        none(&method(body));
    }

    #[test]
    fn the_examples_of_the_specification() {
        rewritten(
            "  CREATE OBJECT lo.\n",
            "  lo = NEW #( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
        rewritten(
            "  CREATE OBJECT lo TYPE lcl_file_writer.\n",
            "  lo = NEW lcl_file_writer( ).\n",
            "CREATE OBJECT lo TYPE lcl_file_writer → lo += +NEW lcl_file_writer +( +)",
        );
        rewritten(
            "  CREATE OBJECT lo EXPORTING iv_path = lv_path.\n",
            "  lo = NEW #( iv_path = lv_path ).\n",
            "CREATE OBJECT lo EXPORTING iv_path = lv_path → lo += +NEW +# +( iv_path = lv_path +)",
        );
        rewritten(
            "  CREATE OBJECT lo TYPE lcl_file_writer EXPORTING iv_path = lv_path iv_mode = 'A'.\n",
            "  lo = NEW lcl_file_writer( iv_path = lv_path iv_mode = 'A' ).\n",
            "CREATE OBJECT lo TYPE lcl_file_writer EXPORTING iv_path = lv_path iv_mode = 'A' → lo += +NEW lcl_file_writer +( iv_path = lv_path iv_mode = 'A' +)",
        );
        rewritten(
            "  CREATE OBJECT lo EXPORTING it_lengths = lt_lengths ##NEEDED.\n",
            "  lo = NEW #( it_lengths = lt_lengths ) ##NEEDED.\n",
            "CREATE OBJECT lo EXPORTING it_lengths = lt_lengths → lo += +NEW +# +( it_lengths = lt_lengths +)",
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        // an attribute and a statement outside a procedure
        none("CREATE OBJECT mo_log.\n");
        // in a loop
        none(&method(
            "  LOOP AT lt_keys INTO lv_key.\n    CREATE OBJECT lo EXPORTING iv_key = lv_key.\n  ENDLOOP.\n",
        ));
        // used before
        unchanged("  IF lo IS INITIAL.\n    CREATE OBJECT lo.\n  ENDIF.\n");
        // the target as a parameter
        unchanged("  CREATE OBJECT lo EXPORTING io_parent = lo.\n");
        // dynamic, EXCEPTIONS, chains
        unchanged("  CREATE OBJECT lo TYPE (lv_class).\n");
        unchanged("  CREATE OBJECT lo EXCEPTIONS failed = 1.\n");
        unchanged("  CREATE OBJECT: lo, lo2.\n");
    }

    #[test]
    fn conditions_on_the_statement() {
        // condition 1
        rewritten(
            "  create object lo.\n",
            "  lo = NEW #( ).\n",
            "create object lo → lo += +NEW +# +( +)",
        );
        none("CREATE OBJECT.\n");
        unchanged("  CREATE DATA lo.\n");
        unchanged("  CREATE OBJECT-x lo.\n");
        // condition 3: the target
        unchanged("  CREATE OBJECT ls_s-ref.\n");
        unchanged("  CREATE OBJECT lo->ref.\n");
        unchanged("  CREATE OBJECT <lo>.\n");
        unchanged("  CREATE OBJECT lo[].\n");
        // condition 4: forms
        unchanged("  CREATE OBJECT lo TYPE.\n");
        unchanged("  CREATE OBJECT lo TYPE EXPORTING a = 1.\n");
        unchanged("  CREATE OBJECT lo TYPE lcl_x=>y.\n");
        unchanged("  CREATE OBJECT lo EXPORTING.\n");
        unchanged("  CREATE OBJECT lo EXPORTING a.\n");
        unchanged("  CREATE OBJECT lo EXPORTING a = 1 EXCEPTIONS x = 1.\n");
        unchanged("  CREATE OBJECT lo TYPE lcl_x AREA HANDLE lh.\n");
        unchanged("  CREATE OBJECT lo AREA HANDLE lh.\n");
        unchanged("  CREATE OBJECT lo PARAMETER-TABLE lt.\n");
        unchanged("  CREATE OBJECT lo TYPE lcl_x PARAMETER-TABLE lt.\n");
        // a pragma between CREATE and the parameters
        unchanged("  CREATE OBJECT lo ##P EXPORTING a = 1.\n");
        unchanged("  CREATE OBJECT lo EXPORTING ##P a = 1.\n");
        unchanged("  CREATE OBJECT lo TYPE ##P lcl_x.\n");
        unchanged("  CREATE OBJECT ##P lo.\n");
    }

    #[test]
    fn parameters_of_every_shape() {
        rewritten(
            "  CREATE OBJECT lo EXPORTING a = ( 1 + 2 ) b = get( x = 1 ).\n",
            "  lo = NEW #( a = ( 1 + 2 ) b = get( x = 1 ) ).\n",
            "CREATE OBJECT lo EXPORTING a = ( 1 + 2 ) b = get ( x = 1 ) → lo += +NEW +# +( a = ( 1 + 2 ) b = get ( x = 1 ) +)",
        );
        // EXCEPTIONS inside a nested bracket
        rewritten(
            "  CREATE OBJECT lo EXPORTING a = get( EXCEPTIONS = 1 ).\n",
            "  lo = NEW #( a = get( EXCEPTIONS = 1 ) ).\n",
            "CREATE OBJECT lo EXPORTING a = get ( EXCEPTIONS = 1 ) → lo += +NEW +# +( a = get ( EXCEPTIONS = 1 ) +)",
        );
        // several lines
        rewritten(
            "  CREATE OBJECT lo\n    EXPORTING\n      iv_a = 1\n      iv_b = 2.\n",
            "  lo = NEW #(\n\n      iv_a = 1\n      iv_b = 2 ).\n",
            "CREATE OBJECT lo EXPORTING iv_a = 1 iv_b = 2 → lo += +NEW +# +( iv_a = 1 iv_b = 2 +)",
        );
        // a namespace in the class
        rewritten(
            "  CREATE OBJECT lo TYPE /ns/cl_x.\n",
            "  lo = NEW /ns/cl_x( ).\n",
            "CREATE OBJECT lo TYPE /ns/cl_x → lo += +NEW /ns/cl_x +( +)",
        );
    }

    #[test]
    fn the_target_must_be_a_local_variable() {
        // not declared: an attribute, a parameter or a global variable
        none("METHOD m.\n  CREATE OBJECT lo.\nENDMETHOD.\n");
        // STATICS, CONSTANTS and parameters are no local variables
        none("METHOD m.\n  STATICS lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDMETHOD.\n");
        none("METHOD m.\n  FIELD-SYMBOLS <lo> TYPE any.\n  CREATE OBJECT lo.\nENDMETHOD.\n");
        // declared after the statement, or in another procedure
        none("METHOD m.\n  CREATE OBJECT lo.\n  DATA lo TYPE REF TO lcl_x.\nENDMETHOD.\n");
        none(
            "METHOD a.\n  DATA lo TYPE REF TO lcl_x.\nENDMETHOD.\nMETHOD b.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
        );
        // a global DATA outside every procedure
        none("DATA lo TYPE REF TO lcl_x.\nMETHOD m.\n  CREATE OBJECT lo.\nENDMETHOD.\n");
        // a component of a structure
        none(
            "METHOD m.\n  DATA: BEGIN OF lo,\n    x TYPE i,\n  END OF lo.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
        );
        none(
            "METHOD m.\n  DATA BEGIN OF ls.\n  DATA lo TYPE REF TO lcl_x.\n  DATA END OF ls.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
        );
        // an inline declaration is no DATA statement
        none("METHOD m.\n  DATA(lo) = get( ).\n  CREATE OBJECT lo.\nENDMETHOD.\n");
        // forms, functions and function modules
        case(
            "FORM f.\n  DATA lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDFORM.\n",
            "FORM f.\n  DATA lo TYPE REF TO lcl_x.\n  lo = NEW #( ).\nENDFORM.\n",
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
        case(
            "FUNCTION z_f.\n  DATA lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDFUNCTION.\n",
            "FUNCTION z_f.\n  DATA lo TYPE REF TO lcl_x.\n  lo = NEW #( ).\nENDFUNCTION.\n",
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
        // a chain of declarations, with a colon, in any letter case
        case(
            "METHOD m.\n  DATA: lv TYPE i, LO TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
            "METHOD m.\n  DATA: lv TYPE i, LO TYPE REF TO lcl_x.\n  lo = NEW #( ).\nENDMETHOD.\n",
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
        // in an IF block of the procedure
        case(
            "METHOD m.\n  DATA lo TYPE REF TO lcl_x.\n  IF a = 1.\n    CREATE OBJECT lo.\n  ENDIF.\nENDMETHOD.\n",
            "METHOD m.\n  DATA lo TYPE REF TO lcl_x.\n  IF a = 1.\n    lo = NEW #( ).\n  ENDIF.\nENDMETHOD.\n",
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
    }

    #[test]
    fn loops_and_try_blocks() {
        for (open, close) in [
            ("LOOP AT lt INTO ls.", "ENDLOOP."),
            ("DO 3 TIMES.", "ENDDO."),
            ("WHILE a = 1.", "ENDWHILE."),
            ("SELECT * FROM t INTO ls.", "ENDSELECT."),
            ("TRY.", "ENDTRY."),
        ] {
            unchanged(&format!("  {open}\n    CREATE OBJECT lo.\n  {close}\n"));
            // at any depth
            unchanged(&format!(
                "  {open}\n    IF a = 1.\n      CREATE OBJECT lo.\n    ENDIF.\n  {close}\n"
            ));
        }
        // the catch clause lies in the TRY block
        unchanged("  TRY.\n  CATCH cx.\n    CREATE OBJECT lo.\n  ENDTRY.\n");
        // a SELECT that is no loop, a CASE and an IF around it
        rewritten(
            "  SELECT SINGLE * FROM t INTO ls.\n  CREATE OBJECT lo.\n",
            "  SELECT SINGLE * FROM t INTO ls.\n  lo = NEW #( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
        // after the loop
        rewritten(
            "  LOOP AT lt INTO ls.\n  ENDLOOP.\n  CREATE OBJECT lo.\n",
            "  LOOP AT lt INTO ls.\n  ENDLOOP.\n  lo = NEW #( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
    }

    #[test]
    fn the_target_used_before_the_statement() {
        unchanged("  IF lo IS INITIAL.\n  ENDIF.\n  CREATE OBJECT lo.\n");
        unchanged("  lo = lo2.\n  CREATE OBJECT lo.\n");
        unchanged("  lo->m( ).\n  CREATE OBJECT lo.\n");
        unchanged("  CLEAR lo.\n  CREATE OBJECT lo.\n");
        // in any letter case, as a component
        unchanged("  CLEAR LO.\n  CREATE OBJECT lo.\n");
        unchanged("  CLEAR lo-x.\n  CREATE OBJECT lo.\n");
        // a parameter named like the target in the statement itself
        unchanged("  CREATE OBJECT lo EXPORTING lo = 1.\n");
        unchanged("  CREATE OBJECT lo EXPORTING a = lo-b.\n");
        // with an offset, or as the offset of another word (not valid for a
        // reference, but a use by the tokens)
        unchanged("  lv = lo+2(1).\n  CREATE OBJECT lo.\n");
        unchanged("  lv = lv_s+lo.\n  CREATE OBJECT lo.\n");
        unchanged("  CREATE OBJECT lo EXPORTING a = lo+2(1).\n");
        // a target with an offset
        unchanged("  CREATE OBJECT lo+2.\n");
        // a word that only contains the name is another variable
        rewritten(
            "  lo2 = 1.\n  xlo = lo_x.\n  CREATE OBJECT lo.\n",
            "  lo2 = 1.\n  xlo = lo_x.\n  lo = NEW #( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
        // used after the statement
        rewritten(
            "  CREATE OBJECT lo.\n  lo->m( ).\n",
            "  lo = NEW #( ).\n  lo->m( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
        // a use in an earlier procedure does not count
        case(
            "METHOD a.\n  DATA lo TYPE REF TO lcl_x.\n  lo = 1.\nENDMETHOD.\nMETHOD b.\n  DATA lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
            "METHOD a.\n  DATA lo TYPE REF TO lcl_x.\n  lo = 1.\nENDMETHOD.\nMETHOD b.\n  DATA lo TYPE REF TO lcl_x.\n  lo = NEW #( ).\nENDMETHOD.\n",
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
        // a second declaration is a use
        none(
            "METHOD m.\n  DATA lo TYPE REF TO lcl_x.\n  DATA lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDMETHOD.\n",
        );
    }

    #[test]
    fn a_macro_body_that_names_the_target() {
        let src = |name: &str| {
            format!(
                "DEFINE init.\n  CLEAR {name}.\nEND-OF-DEFINITION.\nMETHOD m.\n  DATA lo TYPE REF TO lcl_x.\n  CREATE OBJECT lo.\nENDMETHOD.\n"
            )
        };
        none(&src("lo"));
        none(&src("LO."));
        case(
            &src("lo_other"),
            &src("lo_other").replace("CREATE OBJECT lo.", "lo = NEW #( )."),
            &["CREATE OBJECT lo → lo += +NEW +# +( +)"],
        );
    }

    #[test]
    fn a_dynamic_assign_in_front() {
        unchanged("  ASSIGN (lv_name) TO <fs>.\n  CREATE OBJECT lo.\n");
        unchanged("  ASSIGN lo->(lv_name) TO <fs>.\n  CREATE OBJECT lo.\n");
        // a static ASSIGN, or one behind the statement, does not count
        rewritten(
            "  ASSIGN lv_x TO <fs>.\n  CREATE OBJECT lo.\n",
            "  ASSIGN lv_x TO <fs>.\n  lo = NEW #( ).\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
        rewritten(
            "  CREATE OBJECT lo.\n  ASSIGN (lv_name) TO <fs>.\n",
            "  lo = NEW #( ).\n  ASSIGN (lv_name) TO <fs>.\n",
            "CREATE OBJECT lo → lo += +NEW +# +( +)",
        );
    }

    #[test]
    fn comments_and_pragmas() {
        // a comment line in front, a comment after the target
        rewritten(
            "  \" new reader\n  CREATE OBJECT lo \" the reader\n    TYPE lcl_x.\n",
            "  \" new reader\n  lo \" the reader\n  = NEW lcl_x( ).\n",
            "CREATE OBJECT lo TYPE lcl_x → lo += +NEW lcl_x +( +)",
        );
        // trailing comments of CREATE, OBJECT, the class, EXPORTING
        unchanged("  CREATE \" c\n    OBJECT lo.\n");
        unchanged("  CREATE OBJECT \" c\n    lo.\n");
        unchanged("  CREATE OBJECT lo TYPE lcl_x \" c\n    EXPORTING a = 1.\n");
        unchanged("  CREATE OBJECT lo EXPORTING \" c\n    a = 1.\n");
        // a comment that trailed TYPE trails the target
        rewritten(
            "  CREATE OBJECT lo TYPE \" c\n    lcl_x.\n",
            "  lo \" c\n  = NEW lcl_x( ).\n",
            "CREATE OBJECT lo TYPE lcl_x → lo += +NEW lcl_x +( +)",
        );
        // a comment line that led EXPORTING leads the first parameter
        rewritten(
            "  CREATE OBJECT lo\n    \" parameters\n    EXPORTING a = 1.\n",
            "  lo = NEW #(\n    \" parameters\n    a = 1 ).\n",
            "CREATE OBJECT lo EXPORTING a = 1 → lo += +NEW +# +( a = 1 +)",
        );
    }

    #[test]
    fn below_the_minimum_release_the_rule_does_not_run() {
        let before = method("  CREATE OBJECT lo.\n");
        testing::registered_at(ID, Some(Release::new(7, 31)), &before, &before);
        testing::registered_at(ID, None, &before, &before);
        testing::registered_at(
            ID,
            Some(Release::new(7, 40)),
            &before,
            &method("  lo = NEW #( ).\n"),
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 runs first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-010"],
            Some(Release::new(7, 40)),
            &method("  CREATE OBJECT: lo.\n"),
            &method("  lo = NEW #( ).\n"),
        );
        // ABAP-FIX-008 does not touch the bracket of NEW
        testing::together(
            &["ABAP-FIX-008", "ABAP-FIX-010"],
            Some(Release::new(7, 40)),
            &method("  CREATE OBJECT lo EXPORTING a = 1.\n"),
            &method("  lo = NEW #( a = 1 ).\n"),
        );
    }
}
