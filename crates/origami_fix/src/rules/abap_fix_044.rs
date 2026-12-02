//! ABAP-FIX-044: warning for local data a procedure never uses
//! (docs/REWRITES.md). A warning rule: it reports findings and changes
//! nothing.

use super::blocks::Blocks;
use super::e5::{Entry, Locals};
use super::structure_level::{StructureLevels, is_pair};
use super::terms::Terms;
use super::unused::Warnings;
use crate::{Finding, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::collections::HashMap;

const ID: &str = "ABAP-FIX-044";

pub fn findings(step: &Step) -> Vec<Finding> {
    let terms = Terms::new(step);
    let blocks = Blocks::new(step, &terms);
    let warnings = Warnings::new(step, &terms, &blocks);
    let openers = warnings.procedures();
    if openers.is_empty() {
        return Vec::new();
    }
    let locals = Locals::new(step, &terms, &blocks);
    let levels = StructureLevels::new(step);
    let mut out = Vec::new();
    for opener in openers {
        // 1. the procedure is analysable
        let body = warnings.body(opener);
        if !body.analysable {
            continue;
        }
        let p = locals.procedure(opener);
        // 3. the names of the entries, of any kind
        let mut count: HashMap<&str, usize> = HashMap::new();
        for e in &p.entries {
            *count.entry(e.name.as_str()).or_insert(0) += 1;
        }
        for e in &p.entries {
            // 2. a local declaration at level 0
            let Some(kind) = declaration(step, &terms, &blocks, &levels, e) else {
                continue;
            };
            if count.get(e.name.as_str()) != Some(&1) {
                continue;
            }
            // 4. not marked as needed; a group counts as a whole
            let Some(first) = warnings.first_element(e.stmt) else {
                continue;
            };
            let first_statement = &step.statements[e.stmt];
            if warnings.marked_needed(&[
                first_statement.start..first,
                e.extent.start..e.extent.end + 1,
            ]) {
                continue;
            }
            // 5. no token of the body outside the extent mentions the name
            let text = terms.text(e.token);
            let text = text.strip_prefix('!').unwrap_or(text);
            if body.mentions(text, Some(&e.extent)) {
                continue;
            }
            let name = text.to_ascii_uppercase();
            out.push(Finding {
                rule: ID,
                token: TokenIndex(e.token as u32),
                message: format!("{ID}: {kind} `{name}` is never used"),
                name,
            });
        }
    }
    out
}

/// The word that names the kind of the declaration E5 reads as the entry
/// `e` ("variable", "constant", "field symbol", "static variable"), when
/// `e` is a local declaration of condition 2.
fn declaration(
    step: &Step,
    terms: &Terms,
    blocks: &Blocks,
    levels: &StructureLevels,
    e: &Entry,
) -> Option<&'static str> {
    if !e.declaration || levels.level(e.stmt) != 0 {
        return None;
    }
    let kind = match blocks.lead(e.stmt)? {
        "DATA" => "variable",
        "CONSTANTS" => "constant",
        "STATICS" => "static variable",
        "FIELD-SYMBOLS" => "field symbol",
        _ => return None,
    };
    // a group: closed, and not `BEGIN OF COMMON PART` or an enumeration
    let begin = e.extent.start;
    if is_pair(step, begin, "BEGIN") {
        let of = (begin + 1..e.extent.end).find(|&i| terms.kind(i) != PRAGMA)?;
        let name = (of + 1..e.extent.end).find(|&i| terms.kind(i) != PRAGMA)?;
        let next = (name + 1..e.extent.end).find(|&i| terms.kind(i) != PRAGMA);
        let word =
            |i: usize, w: &str| terms.kind(i) == WORD && terms.text(i).eq_ignore_ascii_case(w);
        if (word(name, "COMMON") && next.is_some_and(|n| word(n, "PART"))) || word(name, "ENUM") {
            return None;
        }
        // closed: the extent reaches an `END OF`
        if !(begin..e.extent.end).any(|i| is_pair(step, i, "END")) {
            return None;
        }
    }
    Some(kind)
}

#[cfg(test)]
mod tests {
    use crate::rules::testing::{warns, warns_not};

    const ID: &str = "ABAP-FIX-044";

    /// A method without dynamic access that holds `body`.
    fn method(body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m IMPORTING iv_p TYPE i.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn variable(name: &str) -> String {
        format!("ABAP-FIX-044: variable `{name}` is never used")
    }

    fn found(body: &str, expected: &[&str]) {
        warns(ID, &method(body), expected);
    }

    fn silent(body: &str) {
        warns_not(ID, &method(body));
    }

    #[test]
    fn the_examples_of_the_specification() {
        found(
            "    DATA lv_count TYPE i.\n",
            &["ABAP-FIX-044: variable `LV_COUNT` is never used"],
        );
        found(
            "    CONSTANTS lc_max TYPE i VALUE 10.\n",
            &["ABAP-FIX-044: constant `LC_MAX` is never used"],
        );
        found(
            "    FIELD-SYMBOLS <ls_line> TYPE ty_line.\n",
            &["ABAP-FIX-044: field symbol `<LS_LINE>` is never used"],
        );
        found(
            "    DATA: BEGIN OF ls_pair,\n            a TYPE i,\n          END OF ls_pair.\n",
            &["ABAP-FIX-044: variable `LS_PAIR` is never used"],
        );
        found(
            "    STATICS ls_count TYPE i.\n",
            &["ABAP-FIX-044: static variable `LS_COUNT` is never used"],
        );
    }

    #[test]
    fn the_examples_that_are_not_reported() {
        // assigned, never read: left out
        silent("    DATA lv_total TYPE i.\n    lv_total = 1.\n");
        // an inline declaration: left out
        silent("    DATA(lv_msg) = get( ).\n");
        silent("    FINAL(lv_msg) = get( ).\n");
        silent("    ASSIGN lt_tab[ 1 ] TO FIELD-SYMBOL(<ls_line>).\n");
        // marked as needed
        silent("    DATA lv_flag TYPE abap_bool ##NEEDED.\n");
        // a literal mentions the name
        silent("    DATA lv_name TYPE string.\n    WRITE '@KERNEL lv_name.set(\"x\");'.\n");
    }

    #[test]
    fn a_used_name_is_not_reported() {
        silent("    DATA lv_a TYPE i.\n    WRITE lv_a.\n");
        silent("    DATA lv_a TYPE i.\n    lv_b = lv_a + 1.\n");
        silent("    DATA ls_a TYPE ty.\n    WRITE ls_a-comp.\n");
        silent("    DATA lv_a TYPE i.\n    WRITE lv_a+2(3).\n");
        silent("    DATA lv_a TYPE i.\n    WRITE lv_b+lv_a(3).\n");
        silent("    DATA lv_a TYPE i.\n    WRITE |{ lv_a }|.\n");
        silent("    FIELD-SYMBOLS <fs> TYPE i.\n    ASSIGN lv_x TO <fs>.\n");
        silent("    FIELD-SYMBOLS <fs> TYPE i.\n    WRITE <fs>-comp.\n");
    }

    #[test]
    fn the_name_of_a_parameter_or_component_is_a_mention() {
        silent("    DATA iv_a TYPE i.\n    m( iv_a = 1 ).\n");
        silent("    DATA comp TYPE i.\n    WRITE ls_s-comp.\n");
        silent("    DATA lv_a TYPE i.\n    WRITE 'x LV_A y'.\n");
        // a longer or a shorter name is none
        found(
            "    DATA lv_a TYPE i.\n    WRITE lv_a2.\n    WRITE xlv_a.\n    WRITE lv_a_.\n",
            &[&variable("LV_A")],
        );
        // a comment is none
        found(
            "    DATA lv_a TYPE i.\n    \" lv_a\n    WRITE 1. \" lv_a\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn the_declaration_does_not_mention_itself_but_another_declaration_does() {
        found("    DATA lv_a TYPE i VALUE 1.\n", &[&variable("LV_A")]);
        found("    DATA lv_a LIKE lv_a.\n", &[&variable("LV_A")]);
        silent("    DATA lv_a TYPE i.\n    DATA lv_b LIKE lv_a.\n    WRITE lv_b.\n");
        found(
            "    DATA lv_a TYPE i.\n    DATA lv_b LIKE lv_a.\n",
            &[&variable("LV_B")],
        );
        silent(
            "    CONSTANTS lc_a TYPE i VALUE 1.\n    CONSTANTS lc_b TYPE i VALUE lc_a.\n    WRITE lc_b.\n",
        );
    }

    #[test]
    fn the_names_are_in_upper_case_without_the_bang() {
        found("    DATA !lv_Mix TYPE i.\n", &[&variable("LV_MIX")]);
        found("    DATA lv_text(30) TYPE c.\n", &[&variable("LV_TEXT")]);
        silent("    DATA !lv_a TYPE i.\n    WRITE lv_a.\n");
    }

    #[test]
    fn chain_elements_are_read_one_by_one() {
        found(
            "    DATA: lv_a TYPE i,\n          lv_b TYPE i,\n          lv_c TYPE i.\n    WRITE lv_b.\n",
            &[&variable("LV_A"), &variable("LV_C")],
        );
        found(
            "    DATA lv_a TYPE i.\n    CONSTANTS: lc_a TYPE i VALUE 1, lc_b TYPE i VALUE 2.\n    WRITE lc_b.\n    WRITE lv_a.\n",
            &["ABAP-FIX-044: constant `LC_A` is never used"],
        );
        found(
            "    FIELD-SYMBOLS: <a> TYPE i, <b> TYPE i.\n    WRITE <b>.\n",
            &["ABAP-FIX-044: field symbol `<A>` is never used"],
        );
    }

    #[test]
    fn a_group_is_one_declaration() {
        // the components and the END OF do not count as uses
        found(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i,\n            b TYPE i,\n          END OF ls_s.\n",
            &[&variable("LS_S")],
        );
        found(
            "    DATA BEGIN OF ls_s.\n    DATA a TYPE i.\n    DATA END OF ls_s.\n",
            &[&variable("LS_S")],
        );
        // nested groups
        found(
            "    DATA: BEGIN OF ls_s,\n            BEGIN OF ls_t,\n              a TYPE i,\n            END OF ls_t,\n          END OF ls_s.\n",
            &[&variable("LS_S")],
        );
        // a use outside the group
        silent(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i,\n          END OF ls_s.\n    WRITE ls_s-a.\n",
        );
        // a component named like the structure
        found(
            "    DATA: BEGIN OF ls_s,\n            ls_s TYPE i,\n          END OF ls_s.\n",
            &[&variable("LS_S")],
        );
        // the components are no declarations of their own
        silent(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i,\n          END OF ls_s.\n    WRITE ls_s.\n",
        );
        // `BEGIN OF COMMON PART` and an enumeration are not taken
        silent(
            "    DATA BEGIN OF COMMON PART c.\n    DATA a TYPE i.\n    DATA END OF COMMON PART.\n",
        );
        silent(
            "    CONSTANTS: BEGIN OF ENUM ty_e,\n            a,\n            b,\n          END OF ENUM ty_e.\n",
        );
        // constants as a group
        found(
            "    CONSTANTS: BEGIN OF gc_s,\n            a TYPE i VALUE 1,\n          END OF gc_s.\n",
            &["ABAP-FIX-044: constant `GC_S` is never used"],
        );
    }

    #[test]
    fn a_begin_of_inside_an_element_moves_the_level_of_the_elements_behind_it() {
        // the first element holds the `BEGIN OF` after other words: the
        // components are at level 1, as the statement is read as a whole
        found(
            "    DATA:\n      v <> x BEGIN OF ls_s,\n        a TYPE i,\n      END OF ls_s.\n",
            &[&variable("V")],
        );
        found(
            "    CONSTANTS:\n      FOR TESTING BEGIN OF lc_s,\n        v1 TYPE i VALUE 1,\n      END OF lc_s.\n",
            &["ABAP-FIX-044: constant `FOR` is never used"],
        );
    }

    #[test]
    fn a_group_is_marked_as_needed_by_any_token_of_it() {
        silent(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i ##NEEDED,\n          END OF ls_s.\n",
        );
        silent(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i, \"#EC NEEDED\n          END OF ls_s.\n",
        );
        silent(
            "    DATA ##NEEDED: BEGIN OF ls_s,\n            a TYPE i,\n          END OF ls_s.\n",
        );
        silent(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i,\n          END OF ls_s ##NEEDED.\n",
        );
        // a pragma behind the group is none
        found(
            "    DATA: BEGIN OF ls_s,\n            a TYPE i,\n          END OF ls_s.\n    DATA lv_b TYPE i ##NEEDED.\n",
            &[&variable("LS_S")],
        );
    }

    #[test]
    fn marked_as_needed() {
        silent("    DATA lv_a TYPE i ##NEEDED.\n");
        silent("    DATA lv_a TYPE i ##needed.\n");
        silent("    ##NEEDED DATA lv_a TYPE i.\n");
        silent("    DATA lv_a TYPE i. \"#EC NEEDED\n");
        silent("    DATA lv_a TYPE i. \"#ec needed\n");
        silent("    \"#EC NEEDED\n    DATA lv_a TYPE i.\n");
        silent("    CONSTANTS lc_a TYPE i VALUE 1 ##NEEDED.\n");
        // another pragma or pseudo comment is none
        found("    DATA lv_a TYPE i ##NO_TEXT.\n", &[&variable("LV_A")]);
        found("    DATA lv_a TYPE i. \"#EC NOTEXT\n", &[&variable("LV_A")]);
        // a chain: the shared part counts for every element, an element only for itself
        found(
            "    DATA: lv_a TYPE i, lv_b TYPE i, \"#EC NEEDED\n          lv_c TYPE i.\n",
            &[&variable("LV_A"), &variable("LV_C")],
        );
        silent("    DATA ##NEEDED: lv_a TYPE i, lv_b TYPE i.\n");
        // the comment behind the period belongs to the last element
        found(
            "    DATA: lv_a TYPE i, lv_b TYPE i. \"#EC NEEDED\n    DATA lv_c TYPE i ##NEEDED.\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn a_name_declared_twice_or_shared_is_left() {
        // twice in one procedure
        silent("    DATA lv_a TYPE i.\n    DATA lv_a TYPE i.\n");
        // an inline declaration of the same name
        silent("    DATA lv_a TYPE i.\n    DATA(lv_a) = 1.\n");
        // an expression name
        silent(
            "    DATA lv_a TYPE i.\n    lt = VALUE #( FOR lv_a = 1 UNTIL lv_a > 3 ( lv_a ) ).\n",
        );
        // a type
        silent("    DATA lv_a TYPE i.\n    TYPES lv_a TYPE i.\n");
        // a parameter of the method
        silent("    DATA iv_p TYPE i.\n");
        // a parameter of a simple FORM
        warns_not(
            ID,
            "FORM f USING p_a TYPE i.\n  DATA p_a TYPE i.\nENDFORM.\n",
        );
        // the same name in another procedure is no obstacle
        warns(
            ID,
            "FORM a.\n  DATA lv_x TYPE i.\nENDFORM.\nFORM b.\n  DATA lv_x TYPE i.\n  WRITE lv_x.\nENDFORM.\n",
            &[&variable("LV_X")],
        );
    }

    #[test]
    fn types_and_ranges_are_not_data() {
        silent("    TYPES ty_a TYPE i.\n");
        silent("    RANGES r_a FOR lv_x.\n");
        silent("    TYPES: BEGIN OF ty_s,\n a TYPE i,\n END OF ty_s.\n");
    }

    #[test]
    fn declarations_in_nested_blocks_are_local_data_too() {
        found(
            "    IF iv_p = 1.\n      DATA lv_a TYPE i.\n    ENDIF.\n",
            &[&variable("LV_A")],
        );
        found(
            "    LOOP AT lt ASSIGNING FIELD-SYMBOL(<ls>).\n      DATA lv_a TYPE i.\n    ENDLOOP.\n",
            &[&variable("LV_A")],
        );
        silent("    IF iv_p = 1.\n      DATA lv_a TYPE i.\n    ENDIF.\n    WRITE lv_a.\n");
    }

    #[test]
    fn forms_and_function_modules_are_procedures() {
        warns(
            ID,
            "FORM f.\n  DATA lv_a TYPE i.\n  CONSTANTS lc_b TYPE i VALUE 1.\nENDFORM.\n",
            &[
                &variable("LV_A"),
                "ABAP-FIX-044: constant `LC_B` is never used",
            ],
        );
        warns(
            ID,
            "FUNCTION z.\n  DATA lv_a TYPE i.\nENDFUNCTION.\n",
            &[&variable("LV_A")],
        );
        // a parameter of a FORM stands in the opener and is no declaration
        warns_not(ID, "FORM f USING p_a TYPE i.\n  WRITE 1.\nENDFORM.\n");
        // a plain FORM and its parameters
        warns(
            ID,
            "FORM f USING p_a TYPE i.\n  DATA lv_a TYPE i.\n  WRITE p_a.\nENDFORM.\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn global_data_and_event_blocks_are_not_procedures() {
        // global data of a program
        warns_not(ID, "DATA gv_a TYPE i.\nSTART-OF-SELECTION.\n  WRITE 1.\n");
        // data of an event block
        warns_not(ID, "START-OF-SELECTION.\n  DATA lv_a TYPE i.\n  WRITE 1.\n");
        warns_not(
            ID,
            "AT SELECTION-SCREEN.\n  DATA lv_a TYPE i.\n  WRITE 1.\n",
        );
        // attributes of a class
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    DATA mv_a TYPE i.\n    CLASS-DATA gv_b TYPE i.\n    CONSTANTS gc_c TYPE i VALUE 1.\nENDCLASS.\n",
        );
        // a module
        warns_not(
            ID,
            "MODULE m INPUT.\n  DATA lv_a TYPE i.\n  WRITE 1.\nENDMODULE.\n",
        );
    }

    #[test]
    fn a_name_in_the_text_of_another_procedure_is_no_use() {
        warns(
            ID,
            "FORM a.\n  DATA lv_x TYPE i.\nENDFORM.\nFORM b.\n  WRITE lv_x.\nENDFORM.\n",
            &[&variable("LV_X")],
        );
    }

    #[test]
    fn what_makes_a_procedure_not_analysable() {
        for body in [
            "    my_macro lv_x.\n",
            "    INCLUDE zinc.\n",
            "    TEST-SEAM s.\n      lv_x = 1.\n    END-TEST-SEAM.\n",
            "    ENHANCEMENT-POINT ep SPOTS sp.\n",
            "    ASSIGN ('LV_A') TO FIELD-SYMBOL(<ls>).\n",
            "    ASSIGN (lv_name) TO FIELD-SYMBOL(<ls>).\n",
            "    CALL METHOD (lv_class)=>(lv_meth).\n",
            "    lv_x = lo->(lv_attr).\n",
            "    SELECT * FROM t INTO TABLE lt WHERE (lv_cond).\n",
            "    ASSIGN lv_b INCREMENT 1 TO <fs> CASTING.\n",
            "    FOO BAR BAZ.\n",
        ] {
            let src = format!(
                "DEFINE my_macro.\n  WRITE &1.\nEND-OF-DEFINITION.\nFORM f.\n  DATA lv_a TYPE i.\n{body}ENDFORM.\n"
            );
            warns_not(ID, &src);
        }
        // the control: a plain statement instead
        warns(
            ID,
            "DEFINE my_macro.\n  WRITE &1.\nEND-OF-DEFINITION.\nFORM f.\n  DATA lv_a TYPE i.\n  lv_x = 1.\nENDFORM.\n",
            &[&variable("LV_A")],
        );
        // a procedure that cannot be analysed leaves the others alone
        warns(
            ID,
            "FORM a.\n  DATA lv_a TYPE i.\n  ASSIGN (lv_n) TO <fs>.\nENDFORM.\nFORM b.\n  DATA lv_b TYPE i.\nENDFORM.\n",
            &[&variable("LV_B")],
        );
    }

    #[test]
    fn a_pragma_in_an_opener_leaves_the_procedure() {
        warns_not(ID, "##X FORM f.\n  DATA lv_a TYPE i.\nENDFORM.\n");
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m ##X.\n    DATA lv_a TYPE i.\n  ENDMETHOD.\nENDCLASS.\n",
        );
        warns_not(ID, "FUNCTION z ##X.\n  DATA lv_a TYPE i.\nENDFUNCTION.\n");
        // an AMDP method is no plain opener
        warns_not(
            ID,
            "CLASS lcl DEFINITION.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m BY DATABASE PROCEDURE FOR HDB LANGUAGE SQLSCRIPT.\n    DATA lv_a TYPE i.\n  ENDMETHOD.\nENDCLASS.\n",
        );
    }

    #[test]
    fn a_dynamic_specification_is_the_form_without_blanks() {
        // with a blank behind the bracket it is a call or a bracket
        warns(
            ID,
            "FORM f.\n  DATA lv_a TYPE i.\n  lv_x = m( 1 ).\n  IF ( lv_x = 1 ).\n  ENDIF.\nENDFORM.\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn interface_methods_are_procedures() {
        warns(
            ID,
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    INTERFACES lif.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD lif~m.\n    DATA lv_a TYPE i.\n  ENDMETHOD.\nENDCLASS.\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn a_stale_comment_of_abap_cleaner_changes_nothing() {
        found(
            "    \" TODO: variable is never used (ABAP cleaner)\n    DATA lv_a TYPE i.\n",
            &[&variable("LV_A")],
        );
    }

    #[test]
    fn a_file_without_a_procedure_or_with_a_structural_error_reports_nothing() {
        warns_not(ID, "WRITE 1.\n");
        let broken = "FORM f.\n  DATA lv_a TYPE i.\n";
        let rule = crate::warning_rule(ID).unwrap();
        let r = crate::rewrite_and_warn(broken, &[], &[rule], None);
        assert_eq!(r, crate::Rewritten::default());
    }

    /// One method with thousands of declarations: E5 and the mention index
    /// are built once, so the time grows with the length of the method.
    #[test]
    fn a_large_procedure_takes_linear_time() {
        use crate::Step;
        fn source(n: usize) -> String {
            let mut src = String::from("FORM f.\n");
            for i in 0..n {
                src.push_str(&format!("  DATA lv_{i} TYPE i.\n"));
                if i % 2 == 0 {
                    src.push_str(&format!("  WRITE lv_{i}.\n"));
                }
            }
            src.push_str("ENDFORM.\n");
            src
        }
        fn time(n: usize) -> (std::time::Duration, usize) {
            let step = Step::new(source(n)).unwrap();
            let start = std::time::Instant::now();
            let found = super::findings(&step).len();
            (start.elapsed(), found)
        }
        let (small, _) = time(2_500);
        let (large, found) = time(10_000);
        assert_eq!(found, 5_000);
        eprintln!("2,500 declarations {small:?}, 10,000 declarations {large:?}");
        // four times the length: well below sixteen times the time
        assert!(
            large < small * 10 + std::time::Duration::from_millis(100),
            "{small:?} for 2,500 and {large:?} for 10,000 declarations"
        );
        // the same with one `BEGIN OF` group of thousands of components
        let mut src = String::from("FORM f.\n  DATA: BEGIN OF ls_s,\n");
        for i in 0..10_000 {
            src.push_str(&format!("    c{i} TYPE i,\n"));
        }
        src.push_str("  END OF ls_s.\nENDFORM.\n");
        let step = Step::new(src).unwrap();
        assert_eq!(super::findings(&step).len(), 1);
    }
}
