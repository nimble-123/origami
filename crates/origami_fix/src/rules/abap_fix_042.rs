//! ABAP-FIX-042: no `me->` where no local name hides the member
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::e5::Locals;
use super::shared::variable_name;
use super::structure_level::lead_at;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_abap::structure::keyword_position;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-042";

/// The words in front of `me` (condition 4).
const OPERATORS: &[&str] = &[
    "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE", "?=",
    "+=", "-=", "*=", "/=", "&&=",
];

/// The lead words of the statements condition 5 leaves.
const SQL_AND_TABLES: &[&str] = &[
    "SELECT", "WITH", "OPEN", "FETCH", "UPDATE", "INSERT", "MODIFY", "DELETE", "LOOP", "READ",
];

/// An anchor that has the shape of conditions 1, 4 and 5: statement `k`,
/// the token of `me`; the member N is three tokens on.
struct Anchor {
    k: usize,
    m: usize,
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut anchors = Vec::new();
    for k in 0..step.statements.len() {
        anchors.extend(statement_anchors(step, &terms, k));
    }
    if anchors.is_empty() {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    let locals = Locals::new(step, &terms, &blocks);
    anchors
        .into_iter()
        .filter(|a| {
            // 2
            let Some(opener) = blocks.procedure(a.k) else {
                return false;
            };
            if blocks.lead(opener) != Some("METHOD") {
                return false;
            }
            let p = locals.procedure(opener);
            // 3
            p.closed && p.signature_known && !p.has_name(variable_name(terms.text(a.m + 2)))
        })
        .map(|a| edit(step, &a))
        .collect()
}

/// The anchors of statement `k` that satisfy conditions 1, 4 and 5.
fn statement_anchors(step: &Step, terms: &Terms, k: usize) -> Vec<Anchor> {
    let stmt = &step.statements[k];
    let first = stmt.clone().find(|&i| terms.kind(i) != PRAGMA);
    let mut out = Vec::new();
    for m in stmt.clone() {
        // 1
        if terms.kind(m) != WORD
            || !terms.text(m).eq_ignore_ascii_case("me")
            || (m > stmt.start && terms.glued(m) && terms.kind(m - 1) == SELECTOR)
            || m + 2 >= stmt.end
            || terms.kind(m + 1) != SELECTOR
            || terms.text(m + 1) != "->"
            || !terms.glued(m + 1)
            || terms.kind(m + 2) != WORD
            || !terms.glued(m + 2)
        {
            continue;
        }
        // 4. As the first token, N must stand in name position: followed by
        // `=`, a glued `(`, `[` or selector ("Why the conditions"), else the
        // statement would start with a keyword.
        let operand = (Some(m) == first
            && !keyword_position(&step.text, step.tokens(), m + 2, stmt.end - 1))
            || (m > stmt.start && OPERATORS.iter().any(|op| terms.free_is(m - 1, op)));
        if operand {
            out.push(Anchor { k, m });
        }
    }
    if out.is_empty() || !allows_statement(step, terms, k) {
        return Vec::new();
    }
    out
}

/// Condition 5.
fn allows_statement(step: &Step, terms: &Terms, k: usize) -> bool {
    let stmt = &step.statements[k];
    if stmt
        .clone()
        .any(|i| terms.free_is(i, "WHERE") || terms.free_is(i, "ON") || terms.free_is(i, "HAVING"))
    {
        return false;
    }
    let listed = |w: &str| SQL_AND_TABLES.contains(&w);
    if terms.keyword(stmt).is_some_and(|w| listed(&w)) {
        return false;
    }
    !lead_at(step, stmt).is_some_and(|i| listed(&terms.text(i).to_ascii_uppercase()))
}

fn edit(step: &Step, a: &Anchor) -> Edit {
    let at = |i: usize| TokenIndex(i as u32);
    Edit {
        rule: ID,
        anchor: at(a.m),
        range: a.m..a.m + 3,
        with: vec![Item::Kept {
            token: at(a.m + 2),
            glued: step.tokens()[a.m].glued,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    const DEF: &str = "METHODS m IMPORTING iv_text TYPE string.";

    /// The method `m`, declared by `def`, with `body`, in a class that the
    /// file defines.
    fn class_of(def: &str, body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    {def}\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn method(body: &str) -> String {
        class_of(DEF, body)
    }

    /// The note of the edit of the member `name`.
    fn edit(name: &str) -> String {
        format!("me -> {name} → {name}")
    }

    /// `before` and `after` are the bodies of the method; the edits are the
    /// ones of the members `names`.
    fn me(before: &str, after: &str, names: &[&str]) {
        let expected: Vec<String> = names.iter().map(|n| edit(n)).collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        testing::case(ID, edits, &method(before), &method(after), &expected);
    }

    fn left(body: &str) {
        left_as_is(&method(body));
    }

    fn left_as_is(src: &str) {
        testing::none(ID, edits, src);
    }

    #[test]
    fn the_examples_of_the_specification() {
        me(
            "    me->mv_text = iv_text.\n",
            "    mv_text = iv_text.\n",
            &["mv_text"],
        );
        me(
            "    IF lv_count > me->mv_max.\n    ENDIF.\n",
            "    IF lv_count > mv_max.\n    ENDIF.\n",
            &["mv_max"],
        );
        me("    me->log( ).\n", "    log( ).\n", &["log"]);
        me(
            "    me->mv_count = me->mv_count + 1.\n",
            "    mv_count = mv_count + 1.\n",
            &["mv_count", "mv_count"],
        );
        me(
            "    lv_x = me->get( )->mv_y.\n",
            "    lv_x = get( )->mv_y.\n",
            &["get"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        // a parameter of the name
        left_as_is(
            &class_of(
                "METHODS constructor IMPORTING name TYPE string.",
                "    me->name = name.\n",
            )
            .replace("METHOD m.", "METHOD constructor."),
        );
        // a local of the name, after IF, in the WHERE of a LOOP
        left("    DATA mv_text TYPE string.\n    mv_text = me->mv_text.\n");
        left("    IF me->mv_flag = abap_true.\n    ENDIF.\n");
        left("    LOOP AT mt_rows INTO DATA(ls_row) WHERE id = me->mv_id.\n    ENDLOOP.\n");
        // an interface defined elsewhere
        left_as_is(
            "CLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n    me->mv_text = `a`.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        left_as_is(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES zif_x.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n    me->mv_text = `a`.\n  ENDMETHOD.\nENDCLASS.\n",
        );
    }

    #[test]
    fn the_member_may_be_followed_by_anything() {
        me(
            "    ms_s-comp = me->ms_s-comp.\n",
            "    ms_s-comp = ms_s-comp.\n",
            &["ms_s-comp"],
        );
        me(
            "    x = me->mv_x+2(3).\n",
            "    x = mv_x+2(3).\n",
            &["mv_x+2"],
        );
        me(
            "    x = me->if_x~attr.\n",
            "    x = if_x~attr.\n",
            &["if_x"],
        );
        me(
            "    x = me->mt_t[ 1 ]-a.\n",
            "    x = mt_t[ 1 ]-a.\n",
            &["mt_t"],
        );
        me(
            "    me->mo_obj->run( ).\n",
            "    mo_obj->run( ).\n",
            &["mo_obj"],
        );
        me("    me->run( 1 ).\n", "    run( 1 ).\n", &["run"]);
        me(
            "    x = me->get( iv = 1 ).\n",
            "    x = get( iv = 1 ).\n",
            &["get"],
        );
        testing::case(
            ID,
            edits,
            &method("    ME->MV_X = 1.\n"),
            &method("    MV_X = 1.\n"),
            &["ME -> MV_X → MV_X"],
        );
        me(
            "    me->mv_x = 1 ##NEEDED.\n",
            "    mv_x = 1 ##NEEDED.\n",
            &["mv_x"],
        );
        // a local next to the member whose offset reads it
        left("    DATA mv_x TYPE string.\n    x = me->mv_x+2(3).\n");
        // a name of the offset is not the member's
        me(
            "    DATA lv_o TYPE i.\n    x = me->mv_x+lv_o(3).\n",
            "    DATA lv_o TYPE i.\n    x = mv_x+lv_o(3).\n",
            &["mv_x+lv_o"],
        );
    }

    #[test]
    fn what_is_not_the_self_reference() {
        left("    lo->me->mv_x = 1.\n");
        left("    x = lo->me->mv_x.\n");
        left("    x = me.\n");
        left("    x = me->(lv_name).\n");
        left("    x = you->mv_x.\n");
        left("    x = me=>mv_x.\n");
        left("    x = zcl_c=>me->mv_x.\n");
        left("    x = mv_me->mv_x.\n");
    }

    #[test]
    fn only_a_method_of_a_known_signature() {
        // a form and a function module
        left_as_is("FORM f.\n  me->mv_x = 1.\nENDFORM.\n");
        left_as_is("FUNCTION z_f.\n  me->mv_x = 1.\nENDFUNCTION.\n");
        left_as_is("me->mv_x = 1.\n");
        // the signature is in the file
        let body = "    me->mv_x = 1.\n";
        let after = "    mv_x = 1.\n";
        for def in [
            "METHODS m.",
            "METHODS m IMPORTING a TYPE i EXPORTING b TYPE i RETURNING VALUE(c) TYPE i.",
            "CLASS-METHODS m.",
            "METHODS: a, m, b.",
            "METHODS !m.",
            "METHODS m FOR TESTING.",
            "METHODS m FOR TESTING RAISING cx_x.",
            "METHODS m FOR EVENT clicked OF lcl_b IMPORTING sender.",
            "METHODS m ABSTRACT.",
            "METHODS m FINAL.",
        ] {
            testing::case(
                ID,
                edits,
                &class_of(def, body),
                &class_of(def, after),
                &[&edit("mv_x")],
            );
        }
        // the signature is not known
        for def in [
            "METHODS m REDEFINITION.",
            "METHODS m FOR READ IMPORTING keys FOR READ x RESULT result.",
            "METHODS m FOR ACTION x~y IMPORTING k FOR ACTION x~y.",
            "METHODS m. METHODS m.",
            "METHODS: m, m.",
            "METHODS other.",
        ] {
            left_as_is(&class_of(def, body));
        }
        // no definition, a deferred definition, two definitions
        let implementation =
            format!("CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n");
        left_as_is(&implementation);
        left_as_is(&format!("CLASS lcl DEFINITION DEFERRED.\n{implementation}"));
        left_as_is(&format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\nCLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\n{implementation}"
        ));
        // the method of another class, a pragma in the opener
        left_as_is(&format!(
            "CLASS lcl_x DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\n{implementation}"
        ));
        left_as_is(&method(body).replace("METHOD m.", "METHOD m ##X."));
        left_as_is(
            &method(body).replace("CLASS lcl IMPLEMENTATION.", "CLASS lcl IMPLEMENTATION ##X."),
        );
        // `DEFINITION` is the third token of the statement
        left_as_is(&method(body).replace(
            "CLASS lcl DEFINITION.",
            "CLASS lcl perimental_features( ) DEFINITION.",
        ));
        // the deferred definition next to the real one is no matter
        testing::case(
            ID,
            edits,
            &format!("CLASS lcl DEFINITION DEFERRED.\n{}", method(body)),
            &format!("CLASS lcl DEFINITION DEFERRED.\n{}", method(after)),
            &[&edit("mv_x")],
        );
        // a method of an interface the file defines
        let interface = |body: &str| {
            format!(
                "INTERFACE zif_x.\n  METHODS run.\nENDINTERFACE.\nCLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES zif_x.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD zif_x~run.\n{body}  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        testing::case(
            ID,
            edits,
            &interface(body),
            &interface(after),
            &[&edit("mv_x")],
        );
        left_as_is(&interface(body).replace("METHODS run.", "METHODS other."));
        left_as_is(&interface(body).replace("METHOD zif_x~run.", "METHOD zif_y~run."));
        left_as_is(&format!(
            "{}{}",
            interface(body),
            interface(body).replace("CLASS lcl", "CLASS lcl2")
        ));
    }

    #[test]
    fn a_local_name_hides_the_member() {
        for local in [
            "DATA mv_x TYPE i.",
            "DATA mv_x.",
            "DATA: a TYPE i, mv_x TYPE i.",
            "DATA MV_X TYPE i.",
            "DATA: BEGIN OF mv_x, a TYPE i, END OF mv_x.",
            "STATICS mv_x TYPE i.",
            "CONSTANTS mv_x TYPE i VALUE 1.",
            "FIELD-SYMBOLS <mv_x> TYPE i.\n    DATA mv_x TYPE i.",
            "TYPES mv_x TYPE i.",
            "RANGES mv_x FOR iv_text.",
            "DATA(mv_x) = 1.",
            "FINAL(mv_x) = 1.",
            "lt_t = VALUE #( FOR mv_x IN lt_u ( mv_x ) ).",
            "lt_t = VALUE #( FOR GROUPS mv_x OF ls IN lt_u GROUP BY ls-a ( mv_x ) ).",
            "lt_t = VALUE #( FOR GROUPS g OF mv_x IN lt_u GROUP BY ls-a ( g ) ).",
            "x = REDUCE i( INIT mv_x = 0 FOR w IN t NEXT mv_x = mv_x + w ).",
            "x = REDUCE i( INIT a = 0 mv_x = 1 FOR w IN t NEXT a = a + w ).",
            "x = COND #( LET mv_x = 1 IN WHEN a = b THEN mv_x ).",
            "x = COND #( LET a = 1 mv_x = 2 IN WHEN a = b THEN mv_x ).",
            "LOOP AT lt_t INTO DATA(mv_x).\n    ENDLOOP.",
            "LOOP AT lt_t ASSIGNING FIELD-SYMBOL(<mv_x>).\n    ENDLOOP.\n    DATA mv_x TYPE i.",
            "SELECT SINGLE a FROM t INTO @DATA(mv_x).",
            "READ TABLE lt_t INTO DATA(ls) INDEX 1.\n    lt_u = VALUE #( FOR ls_t INDEX INTO mv_x IN lt_t ( ls_t ) ).",
        ] {
            left(&format!("    {local}\n    me->mv_x = 1.\n"));
        }
        // the declaration behind the statement, and in the same statement
        left("    me->mv_x = 1.\n    DATA mv_x TYPE i.\n");
        left("    DATA(mv_x) = me->mv_x.\n");
        left("    DATA(mv_x) = 1.\n    me->mv_x = 2.\n");
        left("    IF a = b.\n      DATA mv_x TYPE i.\n    ENDIF.\n    me->mv_x = 2.\n");
        // a parameter of the method, a returning parameter, a handler's
        for def in [
            "METHODS m IMPORTING mv_x TYPE i.",
            "METHODS m IMPORTING VALUE(mv_x) TYPE i.",
            "METHODS m EXPORTING ev_a TYPE i mv_x TYPE i.",
            "METHODS m CHANGING mv_x TYPE i.",
            "METHODS m RETURNING VALUE(mv_x) TYPE i.",
            "METHODS m IMPORTING MV_X TYPE i.",
            "METHODS m IMPORTING a LIKE gv mv_x TYPE i.",
            "METHODS m FOR EVENT clicked OF lcl_b IMPORTING mv_x.",
            "METHODS m FOR EVENT clicked OF lcl_b IMPORTING a mv_x.",
            "METHODS m IMPORTING !mv_x TYPE i.",
            "METHODS m IMPORTING REFERENCE(mv_x) TYPE i.",
        ] {
            left_as_is(&class_of(def, "    me->mv_x = 1.\n"));
        }
        // the names of other methods, of other procedures and types of the
        // class do not hide
        me(
            "    DATA mv_y TYPE i.\n    me->mv_x = mv_y.\n",
            "    DATA mv_y TYPE i.\n    mv_x = mv_y.\n",
            &["mv_x"],
        );
        testing::case(
            ID,
            edits,
            &format!(
                "{}FORM f.\n  DATA mv_x TYPE i.\nENDFORM.\n",
                method("    me->mv_x = 1.\n")
            ),
            &format!(
                "{}FORM f.\n  DATA mv_x TYPE i.\nENDFORM.\n",
                method("    mv_x = 1.\n")
            ),
            &[&edit("mv_x")],
        );
        testing::case(
            ID,
            edits,
            &format!(
                "{}{}",
                method("    DATA mv_x TYPE i.\n"),
                method("    me->mv_x = 1.\n").replace("lcl", "lcl2")
            ),
            &format!(
                "{}{}",
                method("    DATA mv_x TYPE i.\n"),
                method("    mv_x = 1.\n").replace("lcl", "lcl2")
            ),
            &[&edit("mv_x")],
        );
        // a different member of a parameter's name is no hiding
        me(
            "    me->mv_x = iv_text.\n",
            "    mv_x = iv_text.\n",
            &["mv_x"],
        );
        // a word that only looks like a helper name
        me(
            "    x = VALUE #( a = 1 ).\n    me->mv_a = 1.\n",
            "    x = VALUE #( a = 1 ).\n    mv_a = 1.\n",
            &["mv_a"],
        );
    }

    #[test]
    fn the_position_of_the_member() {
        // the first token, after a pragma too, and after the operators
        me(
            "    ##NEEDED me->mv_x = 1.\n",
            "    ##NEEDED mv_x = 1.\n",
            &["mv_x"],
        );
        for op in [
            "=", "<>", "<", ">", "<=", ">=", "><", "=<", "=>", "EQ", "NE", "LT", "GT", "LE", "GE",
            "eq",
        ] {
            me(
                &format!("    IF a {op} me->mv_x.\n    ENDIF.\n"),
                &format!("    IF a {op} mv_x.\n    ENDIF.\n"),
                &["mv_x"],
            );
        }
        for op in ["?=", "+=", "-=", "*=", "/=", "&&="] {
            me(
                &format!("    a {op} me->mv_x.\n"),
                &format!("    a {op} mv_x.\n"),
                &["mv_x"],
            );
        }
        me(
            "    IF me->mv_a = me->mv_b AND me->mv_c <> me->mv_d.\n    ENDIF.\n",
            "    IF me->mv_a = mv_b AND me->mv_c <> mv_d.\n    ENDIF.\n",
            &["mv_b", "mv_d"],
        );
        me(
            "    me->mv_a = me->mv_b.\n",
            "    mv_a = mv_b.\n",
            &["mv_a", "mv_b"],
        );
        me(
            "    a = me->mv_x.\n    b = me->mv_y.\n",
            "    a = mv_x.\n    b = mv_y.\n",
            &["mv_x", "mv_y"],
        );
        // the other positions
        for s in [
            "IF me->mv_x = 1.\n    ENDIF.",
            "IF NOT me->mv_x = 1.\n    ENDIF.",
            "IF a = 1 AND me->mv_x = 1.\n    ENDIF.",
            "a = b + me->mv_x.",
            "a = b && me->mv_x.",
            "a = ( me->mv_x ).",
            "a = lines( me->mt_x ).",
            "do_it( me->mv_x ).",
            "a = |{ me->mv_x }|.",
            "a = |text { me->mv_x } text|.",
            "a = VALUE #( ( me->mv_x ) ).",
            "a = COND #( WHEN b = 1 THEN me->mv_x ).",
            "a = b ##X me->mv_x.",
            "a = ##X me->mv_x.",
            "a = ASSIGNING me->mv_x.",
            "MOVE me->mv_x TO a.",
            "APPEND me->mv_x TO lt_t.",
            "CHECK me->mv_x = 1.",
            "RETURN me->mv_x.",
            "WRITE me->mv_x.",
            "CALL METHOD me->run.",
            "a = b TO me->mv_x.",
            "ASSIGN me->mv_x TO <fs>.",
            "SET HANDLER me->on_x FOR ALL INSTANCES.",
            "CREATE OBJECT me->mo_x.",
        ] {
            left(&format!("    {s}\n"));
        }
        left("    y = b + me->mv_x + me->mv_y.\n");
        // as the first token, N must be in name position afterwards: a
        // lone `me->endif.` would start a statement with a keyword
        left("    me->endif.\n");
        left("    me->mv_x.\n");
        left("    me->mv_x ##X.\n");
        left("    me->mv_x lv_y.\n");
        me("    me->endif( ).\n", "    endif( ).\n", &["endif"]);
        me("    me->endif = 1.\n", "    endif = 1.\n", &["endif"]);
        me("    me->if[ 1 ] = 1.\n", "    if[ 1 ] = 1.\n", &["if"]);
        me("    me->mo->run( ).\n", "    mo->run( ).\n", &["mo"]);
        // after an assignment operator inside a call, a constructor or a
        // table expression
        me(
            "    do_it( iv = me->mv_x ).\n",
            "    do_it( iv = mv_x ).\n",
            &["mv_x"],
        );
        me(
            "    a = VALUE #( b = me->mv_x ).\n",
            "    a = VALUE #( b = mv_x ).\n",
            &["mv_x"],
        );
        me(
            "    a = lt_t[ id = me->mv_x ].\n",
            "    a = lt_t[ id = mv_x ].\n",
            &["mv_x"],
        );
    }

    #[test]
    fn sql_and_tables_are_left() {
        for s in [
            "LOOP AT mt_rows INTO DATA(ls_row) WHERE id = me->mv_id.\n    ENDLOOP.",
            "DELETE mt_rows WHERE id = me->mv_id.",
            "DELETE TABLE mt_rows WITH TABLE KEY id = me->mv_id.",
            "MODIFY mt_rows FROM ls_row TRANSPORTING a WHERE id = me->mv_id.",
            "READ TABLE mt_rows WITH KEY id = me->mv_id INTO ls_row.",
            "READ TABLE mt_rows WITH TABLE KEY id = me->mv_id INTO ls_row.",
            "SELECT SINGLE a FROM t INTO @DATA(lv_a) WHERE b = me->mv_b.",
            "SELECT a FROM t INTO TABLE @DATA(lt_a) WHERE b = me->mv_b.",
            "SELECT a FROM t INNER JOIN u ON t~k = u~k INTO TABLE @DATA(lt_a) WHERE b = me->mv_b.",
            "SELECT a, COUNT( * ) AS n FROM t GROUP BY a HAVING a = me->mv_a INTO TABLE @DATA(lt_a).",
            "WITH +a AS ( SELECT b FROM t ) SELECT b FROM +a WHERE b = me->mv_b INTO TABLE @DATA(lt_b).",
            "OPEN CURSOR c FOR SELECT a FROM t WHERE b = me->mv_b.",
            "UPDATE t SET a = me->mv_a WHERE b = 1.",
            "UPDATE t SET a = me->mv_a.",
            "##P SELECT SINGLE a FROM t INTO @DATA(lv_a) WHERE b = me->mv_b.",
            "##P READ TABLE mt_rows WITH KEY id = me->mv_id INTO ls_row.",
            "##P DELETE TABLE mt_rows WITH TABLE KEY id = me->mv_id.",
        ] {
            left(&format!("    {s}\n"));
        }
        // a WHERE, ON or HAVING anywhere in the statement
        left("    x = FILTER #( lt_t WHERE id = me->mv_id ).\n");
        left("    me->mv_x = lines( FILTER #( lt_t WHERE id = 1 ) ).\n");
        // other statements that hold a plain assignment are not left
        me("    x = me->mv_x.\n", "    x = mv_x.\n", &["mv_x"]);
        me(
            "    DATA(lv_x) = me->mv_x.\n",
            "    DATA(lv_x) = mv_x.\n",
            &["mv_x"],
        );
        left("    x = REDUCE i( INIT s = 0 FOR w IN lt_t NEXT s = s + w ) + me->mv_x.\n");
    }

    #[test]
    fn a_closed_procedure() {
        let body = "    me->mv_x = 1.\n";
        let after = "    mv_x = 1.\n";
        let rewritten = |prefix: &str, suffix: &str, method_prefix: &str| {
            testing::case(
                ID,
                edits,
                &format!(
                    "{prefix}{}{suffix}",
                    method(&format!("{method_prefix}{body}"))
                ),
                &format!(
                    "{prefix}{}{suffix}",
                    method(&format!("{method_prefix}{after}"))
                ),
                &[&edit("mv_x")],
            );
        };
        // nothing special, and what is no macro or include
        rewritten("", "", "");
        rewritten(
            "",
            "",
            "    DATA BEGIN OF ls_s.\n    INCLUDE TYPE ty_x.\n    DATA END OF ls_s.\n",
        );
        rewritten(
            "",
            "",
            "    DATA: BEGIN OF ls_s,\n            INCLUDE TYPE ty_x,\n          END OF ls_s.\n",
        );
        rewritten(
            "",
            "",
            "    DATA: BEGIN OF ls_s,\n            INCLUDE STRUCTURE zstruc,\n          END OF ls_s.\n",
        );
        // a macro in the file, in front of the class or behind it
        let define = "DEFINE m.\n  x = &1.\nEND-OF-DEFINITION.\n";
        left_as_is(&format!("{define}{}", method(body)));
        left_as_is(&format!("{}{define}", method(body)));
        // an include
        left_as_is(&format!("INCLUDE zinc.\n{}", method(body)));
        left_as_is(&format!("{}INCLUDE zinc.\n", method(body)));
        left_as_is(&format!("INCLUDE: zinc.\n{}", method(body)));
        left_as_is(&format!("{}INCLUDE zinc IF FOUND.\n", method(body)));
        // a test seam and the enhancements in the procedure
        for s in [
            "TEST-SEAM s.\n    END-TEST-SEAM.\n",
            "ENHANCEMENT-POINT ep SPOTS zes.\n",
            "ENHANCEMENT-SECTION ep SPOTS zes.\n    END-ENHANCEMENT-SECTION.\n",
            "ENHANCEMENT 1 zimpl.\n    ENDENHANCEMENT.\n",
        ] {
            left_as_is(&method(&format!("    {s}{body}")));
            left_as_is(&method(&format!("{body}    {s}")));
        }
        // in another procedure they do not matter
        testing::case(
            ID,
            edits,
            &format!(
                "FORM g.\n  TEST-SEAM s.\n  END-TEST-SEAM.\nENDFORM.\n{}",
                method(body)
            ),
            &format!(
                "FORM g.\n  TEST-SEAM s.\n  END-TEST-SEAM.\nENDFORM.\n{}",
                method(after)
            ),
            &[&edit("mv_x")],
        );
        // a name `data` or `final`: `DATA(x)` may be an offset and length
        // access, so a declaration the tokens show may be none
        left_as_is(&format!("DATA data TYPE i.\n{}", method(body)));
        left("    DATA final TYPE i.\n    me->mv_x = 1.\n");
        left("    DATA: a TYPE i, FINAL TYPE i.\n    me->mv_x = 1.\n");
        left("    lt_t = VALUE #( FOR data IN lt_u ( data ) ).\n    me->mv_x = 1.\n");
        left_as_is(&class_of("DATA data TYPE i.", body));
        left_as_is(&class_of("CLASS-DATA final TYPE i.", body));
        left_as_is(&class_of("CONSTANTS data TYPE i VALUE 1.", body));
        left_as_is(&class_of("METHODS m IMPORTING data TYPE i.", body));
        left_as_is(&class_of(
            "METHODS m. METHODS n IMPORTING VALUE(final) TYPE i.",
            body,
        ));
        left_as_is(&format!(
            "FORM g USING data TYPE i.\nENDFORM.\n{}",
            method(body)
        ));
        left_as_is(&format!("FORM data.\nENDFORM.\n{}", method(body)));
        // a type or a component that is named so, and a word after TYPE
        testing::case(
            ID,
            edits,
            &format!("FORM g USING p TYPE data.\nENDFORM.\n{}", method(body)),
            &format!("FORM g USING p TYPE data.\nENDFORM.\n{}", method(after)),
            &[&edit("mv_x")],
        );
        testing::case(
            ID,
            edits,
            &format!("{}FORM g USING p LIKE final.\nENDFORM.\n", method(body)),
            &format!("{}FORM g USING p LIKE final.\nENDFORM.\n", method(after)),
            &[&edit("mv_x")],
        );
        // a declaration the procedure cannot be read from
        left("    DATA: a TYPE i, , b TYPE i.\n    me->mv_x = 1.\n");
        left("    DATA: a TYPE i, .\n    me->mv_x = 1.\n");
        left("    DATA ##NEEDED a TYPE i.\n    me->mv_x = 1.\n");
        left("    FIELD-SYMBOLS a TYPE i.\n    me->mv_x = 1.\n");
    }

    #[test]
    fn comments_and_the_tail() {
        me(
            "    \" the text\n    me->mv_x = 1.\n",
            "    \" the text\n    mv_x = 1.\n",
            &["mv_x"],
        );
        me(
            "    a = 1.\n    \" the text\n    b = me->mv_x. \" the end\n",
            "    a = 1.\n    \" the text\n    b = mv_x. \" the end\n",
            &["mv_x"],
        );
        me(
            "    b = \" the text\n      me->mv_x.\n",
            "    b = \" the text\n      mv_x.\n",
            &["mv_x"],
        );
        me(
            "    me->mv_x = me->mv_y + 1 ##NEEDED.\n",
            "    mv_x = mv_y + 1 ##NEEDED.\n",
            &["mv_x", "mv_y"],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-012 runs first, in the same pass
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-042"],
            None,
            &method("    CALL METHOD me->run.\n"),
            &method("    run( ).\n"),
        );
        testing::together(
            &["ABAP-FIX-012", "ABAP-FIX-042"],
            None,
            &method("    CALL METHOD me->run EXPORTING iv = 1.\n"),
            &method("    run( EXPORTING iv = 1 ).\n"),
        );
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-042"],
            None,
            &method("    me->mv_x = me->mv_y + 1.\n"),
            &method("    mv_x = mv_y + 1.\n"),
        );
    }
}
