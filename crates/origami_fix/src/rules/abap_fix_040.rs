//! ABAP-FIX-040: `condense( )` instead of `CONDENSE` for a text of known
//! type (docs/REWRITES.md).

use super::blocks::Blocks;
use super::e5::Locals;
use super::terms::Terms;
use super::text_statements::{operand, operand_type, plain_up_to_tail};
use crate::{Edit, Item, Step};
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-040";

/// A statement that has the shape of conditions 1 to 3.
struct Shape {
    k: usize,
    /// The operand V, and whether `NO-GAPS` follows it.
    v: usize,
    no_gaps: bool,
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let shapes: Vec<Shape> = (0..step.statements.len())
        .filter_map(|k| shape(step, &terms, k))
        .collect();
    if shapes.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    let locals = Locals::new(step, &terms, &blocks);
    shapes
        .into_iter()
        .filter(|s| operand_type(&locals, &blocks, &terms, s.k, s.v, "condense").is_some())
        .map(|s| edit(step, &s))
        .collect()
}

/// Conditions 1 to 3.
fn shape(step: &Step, terms: &Terms, k: usize) -> Option<Shape> {
    let stmt = &step.statements[k];
    // 1
    if terms.keyword(stmt).as_deref() != Some("CONDENSE") {
        return None;
    }
    // 2
    let v = operand(terms, stmt)?;
    let no_gaps = terms.free_is(v + 1, "NO-GAPS");
    let end = v + 1 + usize::from(no_gaps);
    // 3
    plain_up_to_tail(terms, stmt, end).then_some(Shape { k, v, no_gaps })
}

fn edit(step: &Step, s: &Shape) -> Edit {
    let k = step.statements[s.k].start;
    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let v_text = step.token_text(at(s.v));
    let mut with = vec![
        Item::Kept {
            token: at(s.v),
            glued: step.tokens()[k].glued,
        },
        new("=", false),
        new("condense", false),
        new("(", true),
    ];
    if s.no_gaps {
        for text in ["val", "=", v_text, "from", "=", "` `", "to", "=", "``"] {
            with.push(new(text, false));
        }
    } else {
        with.push(new(v_text, false));
    }
    with.push(new(")", false));
    Edit {
        rule: ID,
        anchor: at(k),
        range: k..s.v + 1 + usize::from(s.no_gaps),
        with,
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::Release;
    use crate::rules::testing;

    const RELEASE: Option<Release> = Some(Release::new(7, 58));

    /// `body` in a form.
    fn form(body: &str) -> String {
        format!("FORM f.\n{body}ENDFORM.\n")
    }

    /// `body` in the method `m` of a class that the file defines; `def` is
    /// added to its definition.
    fn class(def: &str, body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\n{def}ENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(ID, edits, RELEASE, &form(before), &form(after), expected);
    }

    fn none(before: &str) {
        let before = form(before);
        testing::case_at(ID, edits, RELEASE, &before, &before, &[]);
    }

    /// `before` as a whole file.
    fn none_as_is(before: &str) {
        testing::case_at(ID, edits, RELEASE, before, before, &[]);
    }

    fn one(before: &str, after: &str) {
        testing::case_at(ID, edits, RELEASE, before, after, ONE);
    }

    const ONE: &[&str] = &["CONDENSE lv_t → lv_t += +condense +( +lv_t +)"];

    /// `CONDENSE lv_t` behind `decl`, and its rewrite.
    fn typed(decl: &str) -> (String, String) {
        (
            format!("  {decl}\n  CONDENSE lv_t.\n"),
            format!("  {decl}\n  lv_t = condense( lv_t ).\n"),
        )
    }

    fn rewritten(decl: &str) {
        let (before, after) = typed(decl);
        case(&before, &after, ONE);
    }

    fn left(decl: &str) {
        let (before, _) = typed(decl);
        none(&before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "  DATA lv_text TYPE string.\n  CONDENSE lv_text.\n",
            "  DATA lv_text TYPE string.\n  lv_text = condense( lv_text ).\n",
            &["CONDENSE lv_text → lv_text += +condense +( +lv_text +)"],
        );
        case(
            "  DATA lv_c TYPE c LENGTH 10.\n  CONDENSE lv_c NO-GAPS.\n",
            "  DATA lv_c TYPE c LENGTH 10.\n  lv_c = condense( val = lv_c from = ` ` to = `` ).\n",
            &[
                "CONDENSE lv_c NO-GAPS → lv_c += +condense +( +val += +lv_c +from += +` ` +to += +`` +)",
            ],
        );
        case(
            "  DATA(lv_s) = |{ lv_a } { lv_b }|.\n  CONDENSE lv_s.\n",
            "  DATA(lv_s) = |{ lv_a } { lv_b }|.\n  lv_s = condense( lv_s ).\n",
            &["CONDENSE lv_s → lv_s += +condense +( +lv_s +)"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("  DATA lv_n TYPE n LENGTH 5.\n  CONDENSE lv_n.\n");
        none("  DATA ls_s TYPE ty_struc.\n  CONDENSE ls_s.\n");
        none("  CONDENSE mv_text.\n");
        none("  CONDENSE <lv_text>.\n");
    }

    #[test]
    fn the_known_types() {
        rewritten("DATA lv_t TYPE string.");
        rewritten("DATA lv_t TYPE STRING.");
        rewritten("DATA lv_t TYPE c LENGTH 10.");
        rewritten("DATA lv_t TYPE c.");
        rewritten("DATA lv_t.");
        rewritten("DATA lv_t(10).");
        rewritten("DATA lv_t(10) TYPE c.");
        rewritten("DATA lv_t LENGTH 10.");
        rewritten("DATA lv_t TYPE string VALUE `a b`.");
        rewritten("DATA lv_t TYPE c LENGTH 5 VALUE 'a'.");
        rewritten("DATA lv_t(5) VALUE 'a'.");
        rewritten("DATA lv_t TYPE string READ-ONLY.");
        rewritten("STATICS lv_t TYPE string.");
        rewritten("DATA: lv_a TYPE i, lv_t TYPE string.");
        rewritten("DATA : lv_t TYPE string.");
        rewritten("DATA lv_a TYPE string.\n  DATA lv_t LIKE lv_a.");
        rewritten(
            "DATA lv_a LIKE lv_b.\n  DATA lv_b TYPE string.\n  DATA lv_c TYPE string.\n  DATA lv_t LIKE lv_c.",
        );
    }

    #[test]
    fn the_unknown_types() {
        left("DATA lv_t TYPE char10.");
        left("DATA lv_t TYPE n LENGTH 5.");
        left("DATA lv_t TYPE numc5.");
        left("DATA lv_t TYPE d.");
        left("DATA lv_t TYPE t.");
        left("DATA lv_t TYPE i.");
        left("DATA lv_t TYPE ty_struc.");
        left("DATA lv_t TYPE REF TO string.");
        left("DATA lv_t TYPE STANDARD TABLE OF string.");
        left("DATA lv_t TYPE string ##NEEDED.");
        left("DATA lv_t(10) TYPE string.");
        left("DATA lv_t TYPE c LENGTH 5 DECIMALS 2.");
        left("DATA lv_t LIKE sy-uname.");
        left("DATA lv_t LIKE ls_s-comp.");
        left("DATA lv_t LIKE gv_global.");
        left("DATA lv_t LIKE lv_t.");
        left("CONSTANTS lv_t TYPE string VALUE `a`.");
        left("TYPES lv_t TYPE string.");
        // a LIKE in the same chain statement, of a later declaration, of a
        // name of two entries, of a component and of another type
        left("DATA: lv_a TYPE string, lv_t LIKE lv_a.");
        left("DATA lv_t LIKE lv_a.\n  DATA lv_a TYPE string.");
        left("DATA lv_a TYPE string.\n  DATA(lv_a) = `x`.\n  DATA lv_t LIKE lv_a.");
        left("DATA lv_a TYPE i.\n  DATA lv_t LIKE lv_a.");
        left("DATA lv_a TYPE string.\n  DATA lv_t LIKE lv_a-x.");
        // components of a structure
        none(
            "  DATA: BEGIN OF ls_s,\n          lv_t TYPE string,\n        END OF ls_s.\n  CONDENSE lv_t.\n",
        );
        none(
            "  DATA: BEGIN OF lv_t,\n          a TYPE string,\n        END OF lv_t.\n  CONDENSE lv_t.\n",
        );
    }

    #[test]
    fn inline_declarations() {
        rewritten("DATA(lv_t) = `abc`.");
        rewritten("DATA(lv_t) = 'abc'.");
        rewritten("DATA(lv_t) = |abc|.");
        rewritten("DATA(lv_t) = |a{ lv_x }c|.");
        rewritten("DATA(lv_t) = lv_a && lv_b.");
        rewritten("DATA(lv_t) = 'abc' && lv_b.");
        rewritten("DATA(lv_t) = `abc` ##NEEDED.");
        rewritten("FINAL(lv_t) = `abc`.");
        rewritten("DATA(lv_a) = `abc`.\n  DATA lv_t LIKE lv_a.");
        left("DATA(lv_t) = 1.");
        left("DATA(lv_t) = lv_a.");
        left("DATA(lv_t) = lines( lt_x ).");
        left("DATA(lv_t) = 'abc'(001).");
        left("DATA(lv_t) = get( ).");
        left("DATA(lv_t) = COND string( WHEN a = b THEN `x` ).");
        left("DATA(lv_t) = `abc`.\n  DATA(lv_t) = `abc`.");
        // not the first token of its statement
        left("SELECT SINGLE a FROM t INTO @DATA(lv_t).");
        left("##NEEDED DATA(lv_t) = `abc`.");
    }

    #[test]
    fn inline_declarations_need_a_known_signature_and_a_readable_procedure() {
        let decl = "  DATA(lv_t) = `abc`.\n  CONDENSE lv_t.\n";
        let after = "  DATA(lv_t) = `abc`.\n  lv_t = condense( lv_t ).\n";
        // a function module
        none_as_is(&format!("FUNCTION z_f.\n{decl}ENDFUNCTION.\n"));
        // a form whose parameter part is not simple
        let with = |parameters: &str, body: &str| {
            let space = if parameters.is_empty() { "" } else { " " };
            format!("FORM f{space}{parameters}.\n{body}ENDFORM.\n")
        };
        for parameters in [
            "USING p TYPE STANDARD TABLE",
            "CHANGING p TYPE string q TYPE i ##X RAISING cx",
            "USING p CHANGING q USING r",
            "CHANGING q USING r",
            "USING",
            "USING p TYPE",
            "USING p DEFAULT 1",
            "USING data TYPE string",
            "USING p TYPE REF TO",
            "USING TO",
        ] {
            none_as_is(&with(parameters, decl));
        }
        // a simple one
        for parameters in [
            "",
            "USING p",
            "USING VALUE(p) TYPE i",
            "USING p TYPE i q LIKE p",
            "USING p STRUCTURE s CHANGING c TYPE REF TO x",
            "TABLES t USING p CHANGING c RAISING cx",
            "TABLES t STRUCTURE s",
            "USING p TYPE ty_x-y",
        ] {
            one(&with(parameters, decl), &with(parameters, after));
        }
        // a name `data` or `final` somewhere in the file: `DATA(x)` may be
        // an offset and length access
        for hidden in [
            "DATA data TYPE i.",
            "DATA: a TYPE i, FINAL TYPE i.",
            "DATA: BEGIN OF s, data TYPE i, END OF s.",
        ] {
            none_as_is(&format!("{hidden}\nFORM f.\n{decl}ENDFORM.\n"));
            none_as_is(&format!("FORM f.\n  {hidden}\n{decl}ENDFORM.\n"));
        }
        none_as_is(&format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING data TYPE i.\nENDCLASS.\nFORM f.\n{decl}ENDFORM.\n"
        ));
        none_as_is(&format!(
            "FORM g USING data TYPE i.\nENDFORM.\nFORM f.\n{decl}ENDFORM.\n"
        ));
        // a word `data` after TYPE is a type, no name
        one(
            &format!("FORM g USING p TYPE data.\nENDFORM.\nFORM f.\n{decl}ENDFORM.\n"),
            &format!("FORM g USING p TYPE data.\nENDFORM.\nFORM f.\n{after}ENDFORM.\n"),
        );
        // a method that has no known signature
        let redefinition = format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m REDEFINITION.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{decl}  ENDMETHOD.\nENDCLASS.\n"
        );
        none_as_is(&redefinition);
        // a declared variable needs no signature
        one(
            "FUNCTION z_f.\n  DATA lv_t TYPE string.\n  CONDENSE lv_t.\nENDFUNCTION.\n",
            "FUNCTION z_f.\n  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\nENDFUNCTION.\n",
        );
    }

    #[test]
    fn parameters() {
        let before = "  CONDENSE lv_t.\n";
        let after = "  lv_t = condense( lv_t ).\n";
        for p in [
            "FORM f USING lv_t TYPE string.",
            "FORM f CHANGING lv_t TYPE string.",
            "FORM f CHANGING lv_t TYPE c.",
            "FORM f CHANGING lv_t TYPE csequence.",
            "FORM f CHANGING VALUE(lv_t) TYPE string.",
            "FORM f USING VALUE(lv_t) TYPE csequence.",
        ] {
            let src = |b: &str| format!("{p}\n{b}ENDFORM.\n");
            one(&src(before), &src(after));
        }
        for p in [
            "FORM f CHANGING lv_t TYPE i.",
            "FORM f CHANGING lv_t.",
            "FORM f CHANGING lv_t LIKE gv_x.",
            "FORM f CHANGING lv_t STRUCTURE s.",
            "FORM f CHANGING lv_t TYPE REF TO string.",
            "FORM f CHANGING lv_t TYPE ty_x.",
            "FORM f CHANGING lv_t TYPE string DEFAULT 'a'.",
            "FORM f CHANGING lv_t TYPE char10.",
        ] {
            none_as_is(&format!("{p}\n{before}ENDFORM.\n"));
        }
        // a parameter and a local of the same name: no entry resolves
        none_as_is(
            "FORM f CHANGING lv_t TYPE string.\n  DATA lv_t TYPE string.\n  CONDENSE lv_t.\nENDFORM.\n",
        );
        // a parameter of a method defined in the file
        let method = |p: &str, body: &str| {
            format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m {p}.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        for p in [
            "CHANGING lv_t TYPE string",
            "CHANGING lv_t TYPE c",
            "CHANGING cv_a TYPE i lv_t TYPE csequence",
            "EXPORTING VALUE(lv_t) TYPE string",
            "CHANGING VALUE(lv_t) TYPE string OPTIONAL",
            "CHANGING lv_t TYPE string DEFAULT `a`",
            "RETURNING VALUE(lv_t) TYPE string",
        ] {
            one(&method(p, before), &method(p, after));
        }
        for p in [
            "CHANGING lv_t TYPE i",
            "CHANGING lv_t LIKE gv_x",
            "CHANGING lv_t TYPE ty_x",
            "CHANGING lv_t TYPE REF TO string",
        ] {
            none_as_is(&method(p, before));
        }
    }

    #[test]
    fn resolution_needs_a_declaration_in_front() {
        // a declaration behind the statement
        none("  CONDENSE lv_t.\n  DATA lv_t TYPE string.\n");
        // two entries of the name: an inline declaration or a helper field
        none("  DATA lv_t TYPE string.\n  DATA(lv_t) = `a`.\n  CONDENSE lv_t.\n");
        none(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n  lt_x = VALUE #( FOR lv_t IN lt_y ( lv_t ) ).\n",
        );
        none(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n  x = REDUCE #( INIT lv_t = 0 FOR w IN t NEXT lv_t = lv_t + w ).\n",
        );
        none(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n  x = COND #( LET lv_t = 1 IN WHEN a = b THEN lv_t ).\n",
        );
        none(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n  LOOP AT lt_x INTO DATA(lv_t).\n  ENDLOOP.\n",
        );
        // a type of the name does not matter
        case(
            "  TYPES lv_t TYPE i.\n  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n",
            "  TYPES lv_t TYPE i.\n  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\n",
            ONE,
        );
        // a declaration in an IF block in front of the statement
        case(
            "  IF a = b.\n    DATA lv_t TYPE string.\n  ENDIF.\n  CONDENSE lv_t.\n",
            "  IF a = b.\n    DATA lv_t TYPE string.\n  ENDIF.\n  lv_t = condense( lv_t ).\n",
            ONE,
        );
        // the same name in another procedure does not count
        one(
            "FORM g.\n  DATA lv_t TYPE i.\nENDFORM.\nFORM f.\n  DATA lv_t TYPE string.\n  CONDENSE lv_t.\nENDFORM.\n",
            "FORM g.\n  DATA lv_t TYPE i.\nENDFORM.\nFORM f.\n  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\nENDFORM.\n",
        );
        // outside a procedure, global data, the data of another procedure
        none_as_is("DATA lv_t TYPE string.\nCONDENSE lv_t.\n");
        none_as_is("DATA lv_t TYPE string.\nFORM f.\n  CONDENSE lv_t.\nENDFORM.\n");
        none_as_is(
            "FORM g.\n  DATA lv_t TYPE string.\nENDFORM.\nFORM f.\n  CONDENSE lv_t.\nENDFORM.\n",
        );
    }

    #[test]
    fn the_shape_of_the_statement() {
        // the letter case of the words, the letter case of the operand kept
        case(
            "  DATA Lv_T TYPE string.\n  condense Lv_T no-gaps.\n",
            "  DATA Lv_T TYPE string.\n  Lv_T = condense( val = Lv_T from = ` ` to = `` ).\n",
            &[
                "condense Lv_T no-gaps → Lv_T += +condense +( +val += +Lv_T +from += +` ` +to += +`` +)",
            ],
        );
        // a tail
        case(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t ##NEEDED.\n",
            "  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ) ##NEEDED.\n",
            ONE,
        );
        case(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t NO-GAPS ##A ##B.\n",
            "  DATA lv_t TYPE string.\n  lv_t = condense( val = lv_t from = ` ` to = `` ) ##A ##B.\n",
            &[
                "CONDENSE lv_t NO-GAPS → lv_t += +condense +( +val += +lv_t +from += +` ` +to += +`` +)",
            ],
        );
        // two statements
        case(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n  CONDENSE lv_t NO-GAPS.\n",
            "  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\n  lv_t = condense( val = lv_t from = ` ` to = `` ).\n",
            &[
                "CONDENSE lv_t → lv_t += +condense +( +lv_t +)",
                "CONDENSE lv_t NO-GAPS → lv_t += +condense +( +val += +lv_t +from += +` ` +to += +`` +)",
            ],
        );
        // not the shape
        for s in [
            "CONDENSE.",
            "CONDENSE lv_t lv_u.",
            "CONDENSE lv_t NO-GAPS lv_u.",
            "CONDENSE lv_t NO-GAPS NO-GAPS.",
            "CONDENSE lv_t+2(3).",
            "CONDENSE lv_t-comp.",
            "CONDENSE lv_t(3).",
            "CONDENSE lv_t[ 1 ].",
            "CONDENSE lo->lv_t.",
            "CONDENSE lv_t->*.",
            "CONDENSE lv_t=>x.",
            "CONDENSE 'abc'.",
            "CONDENSE `abc`.",
            "CONDENSE 12.",
            "CONDENSE (lv_t).",
            "CONDENSE get( ).",
            "CONDENSE lv_t ##X NO-GAPS.",
            "CONDENSE ##X lv_t.",
            "CONDENSE: lv_t.",
            "CONDENSE: lv_t, lv_u.",
            "CONDENSE lv_t INTO lv_u.",
            "lv_t = CONDENSE.",
            "lv_t = condense( lv_t ).",
            "CONDENSE = 1.",
            "##X CONDENSE lv_t.",
            "my_macro CONDENSE lv_t.",
        ] {
            none(&format!("  DATA lv_t TYPE string.\n  {s}\n"));
        }
        none("  DATA lv_t TYPE string.\n  DEFINE m.\n    CONDENSE lv_t.\n  END-OF-DEFINITION.\n");
    }

    #[test]
    fn comments() {
        // a comment line in front leads the operand
        case(
            "  DATA lv_t TYPE string.\n  \" tidy up\n  CONDENSE lv_t.\n",
            "  DATA lv_t TYPE string.\n  \" tidy up\n  lv_t = condense( lv_t ).\n",
            ONE,
        );
        case(
            "  DATA lv_t TYPE string.\n  \" tidy up\n  CONDENSE lv_t NO-GAPS.\n",
            "  DATA lv_t TYPE string.\n  \" tidy up\n  lv_t = condense( val = lv_t from = ` ` to = `` ).\n",
            &[
                "CONDENSE lv_t NO-GAPS → lv_t += +condense +( +val += +lv_t +from += +` ` +to += +`` +)",
            ],
        );
        // a comment behind the period
        case(
            "  DATA lv_t TYPE string.\n  CONDENSE lv_t. \" tidy up\n",
            "  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ). \" tidy up\n",
            ONE,
        );
        // comments inside
        for s in [
            "CONDENSE \" a\n    lv_t.",
            "CONDENSE lv_t \" a\n    .",
            "CONDENSE lv_t \" a\n    NO-GAPS.",
            "CONDENSE lv_t\n    \" a\n    NO-GAPS.",
            "CONDENSE\n    \" a\n    lv_t.",
            "CONDENSE lv_t NO-GAPS \" a\n    .",
        ] {
            none(&format!("  DATA lv_t TYPE string.\n  {s}\n"));
        }
    }

    #[test]
    fn the_class_of_a_method() {
        let body = "    DATA lv_t TYPE string.\n    CONDENSE lv_t.\n";
        let after = "    DATA lv_t TYPE string.\n    lv_t = condense( lv_t ).\n";
        one(&class("", body), &class("", after));
        // another letter case of the class name
        one(
            &class("", body).replace("lcl IMPLEMENTATION", "LCL Implementation"),
            &class("", after).replace("lcl IMPLEMENTATION", "LCL Implementation"),
        );
        // a method, an attribute or an alias that is called condense
        for def in [
            "    METHODS condense.\n",
            "    CLASS-METHODS CONDENSE RETURNING VALUE(r) TYPE string.\n",
            "    DATA condense TYPE i.\n",
            "    ALIASES condense FOR zif~x.\n",
            "    METHODS: a, condense.\n",
            "  PROTECTED SECTION.\n    DATA condense TYPE i.\n",
        ] {
            none_as_is(&class(def, body));
        }
        // other words, and `condense` outside the definition
        one(
            &class(
                "    METHODS condenser.\n    DATA mv_condense TYPE i.\n",
                body,
            ),
            &class(
                "    METHODS condenser.\n    DATA mv_condense TYPE i.\n",
                after,
            ),
        );
        // `DEFINITION` is the third token of the statement
        none_as_is(&class("", body).replace("CLASS lcl DEFINITION.", "CLASS lcl x( ) DEFINITION."));
        // inheriting
        none_as_is(
            &class("", body).replace("lcl DEFINITION", "lcl DEFINITION INHERITING FROM lcl_a"),
        );
        // no definition, only a deferred one, a definition of another name
        let implementation =
            format!("CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n");
        none_as_is(&implementation);
        none_as_is(&format!("CLASS lcl DEFINITION DEFERRED.\n{implementation}"));
        none_as_is(&format!(
            "CLASS lcl_x DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\n{implementation}"
        ));
        // a pragma in the statement of the implementation
        none_as_is(
            &class("", body).replace("CLASS lcl IMPLEMENTATION.", "CLASS lcl IMPLEMENTATION ##X."),
        );
        // the deferred definition next to the real one
        one(
            &format!("CLASS lcl DEFINITION DEFERRED.\n{}", class("", body)),
            &format!("CLASS lcl DEFINITION DEFERRED.\n{}", class("", after)),
        );
        // a form next to a class with a method `condense` does not care
        one(
            &format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS condense.\nENDCLASS.\nFORM f.\n{body}ENDFORM.\n"
            ),
            &format!(
                "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS condense.\nENDCLASS.\nFORM f.\n{after}ENDFORM.\n"
            ),
        );
        // a test class
        let before = format!(
            "CLASS ltc DEFINITION FOR TESTING.\n  PUBLIC SECTION.\n    METHODS m FOR TESTING.\nENDCLASS.\nCLASS ltc IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        );
        one(
            &before,
            &before.replace("CONDENSE lv_t.", "lv_t = condense( lv_t )."),
        );
    }

    #[test]
    fn it_relies_on_presence_only() {
        let decl = "  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n";
        let after = "  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\n";
        // a macro, an include, a test seam: nothing is asked of absence
        one(
            &format!("DEFINE m.\n  x = &1.\nEND-OF-DEFINITION.\nFORM f.\n{decl}ENDFORM.\n"),
            &format!("DEFINE m.\n  x = &1.\nEND-OF-DEFINITION.\nFORM f.\n{after}ENDFORM.\n"),
        );
        one(
            &format!("INCLUDE zinc.\nFORM f.\n{decl}ENDFORM.\n"),
            &format!("INCLUDE zinc.\nFORM f.\n{after}ENDFORM.\n"),
        );
        one(
            &format!("FORM f.\n  TEST-SEAM s.\n  END-TEST-SEAM.\n{decl}ENDFORM.\n"),
            &format!("FORM f.\n  TEST-SEAM s.\n  END-TEST-SEAM.\n{after}ENDFORM.\n"),
        );
    }

    #[test]
    fn the_minimum_release() {
        let before = form("  DATA lv_t TYPE string.\n  CONDENSE lv_t.\n");
        testing::registered_at(ID, Some(Release::new(7, 1)), &before, &before);
        testing::registered_at(ID, None, &before, &before);
        testing::registered_at(
            ID,
            Some(Release::new(7, 2)),
            &before,
            &form("  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\n"),
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 frees the chain of one first
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-040"],
            RELEASE,
            &form("  DATA lv_t TYPE string.\n  CONDENSE: lv_t.\n"),
            &form("  DATA lv_t TYPE string.\n  lv_t = condense( lv_t ).\n"),
        );
    }
}
