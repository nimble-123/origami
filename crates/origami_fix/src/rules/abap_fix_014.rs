//! ABAP-FIX-014: `lines( )` instead of `DESCRIBE TABLE … LINES`
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::shared::{contains_ci, contains_word, inline_declaration};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-014";

/// A statement that has the shape of conditions 1 to 5.
struct Shape {
    k: usize,
    /// The table T and the target L, as token ranges.
    table: Range<usize>,
    target: Range<usize>,
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let shapes: Vec<Shape> = (0..step.statements.len())
        .filter_map(|k| shape(&terms, k, &step.statements[k]))
        .collect();
    if shapes.is_empty() || reads_system_fields(step, &terms) {
        return Vec::new();
    }
    let blocks = Blocks::new(step, &terms);
    let classes = Classes::new(step, &terms, &blocks);
    shapes
        .into_iter()
        .filter(|s| in_a_safe_procedure(step, &blocks, &classes, s.k))
        .map(|s| edit(step, &s))
        .collect()
}

/// Conditions 1 to 5.
fn shape(terms: &Terms, k: usize, stmt: &Range<usize>) -> Option<Shape> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("DESCRIBE")
        || stmt.len() < 6
        || !terms.free_is(stmt.start + 1, "TABLE")
    {
        return None;
    }
    // 2; a verbatim token never belongs to a rewritten statement
    if stmt
        .clone()
        .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE))
    {
        return None;
    }
    // 3
    let period = stmt.end - 1;
    let t = stmt.start + 2;
    let mut t_end = terms.data_object(t)?;
    if t_end + 1 < period
        && terms.kind(t_end) == LBRACKET
        && terms.glued(t_end)
        && terms.kind(t_end + 1) == RBRACKET
        && terms.glued(t_end + 1)
    {
        t_end += 2;
    }
    if t_end >= period || !terms.free_is(t_end, "LINES") {
        return None;
    }
    let l = t_end + 1;
    let l_end = match inline_declaration(terms, l, period) {
        Some(end) => end,
        None if l < period && terms.is_name(l) => terms.data_object(l)?,
        None => return None,
    };
    if !(l_end..period).all(|i| terms.kind(i) == PRAGMA) {
        return None;
    }
    // 4
    let head = terms.text(l).to_ascii_lowercase();
    if head.starts_with("sy-") || head.starts_with("syst-") {
        return None;
    }
    // 5
    let d = stmt.start;
    if (d..l_end).any(|i| {
        terms.kind(i) == PRAGMA
            || terms.has_trailing_comment(i)
            || (i != d && terms.has_leading_comment(i))
    }) {
        return None;
    }
    Some(Shape {
        k,
        table: t..t_end,
        target: l..l_end,
    })
}

/// Condition 7: whether the file reads `sy-tfill` or `sy-tleng` in any way
/// the tokens show.
fn reads_system_fields(step: &Step, terms: &Terms) -> bool {
    (0..step.tokens().len()).any(|i| {
        let text = terms.text(i);
        contains_ci(text, "-tfill")
            || contains_ci(text, "-tleng")
            || (terms.kind(i) == WORD
                && (text.eq_ignore_ascii_case("sy") || text.eq_ignore_ascii_case("syst")))
            || (terms.kind(i) == OPAQUE
                && (contains_word(text, "sy") || contains_word(text, "syst")))
    })
}

/// The class implementations of the file that condition 6 reads, with
/// whether the definition of the same name is in the file, inherits from no
/// class and has no token `lines`.
struct Classes {
    implementations: Vec<(usize, bool)>,
}

impl Classes {
    fn new(step: &Step, terms: &Terms, blocks: &Blocks) -> Classes {
        // the definitions: name and whether they are safe
        let mut definitions: Vec<(String, bool)> = Vec::new();
        let mut implementations: Vec<(usize, String)> = Vec::new();
        for k in 0..step.statements.len() {
            let stmt = &step.statements[k];
            let Some(closer) = blocks.closer(k).filter(|_| blocks.lead(k) == Some("CLASS")) else {
                continue;
            };
            let Some(name) = (stmt.start + 1..stmt.end).find(|&i| terms.kind(i) != PRAGMA) else {
                continue;
            };
            let name = terms.text(name).to_ascii_lowercase();
            let free = |w: &str| stmt.clone().any(|j| terms.free_is(j, w));
            if free("DEFINITION") {
                let has_lines = step.statements[k..=closer].iter().any(|s| {
                    s.clone().any(|j| {
                        terms.kind(j) == WORD && terms.text(j).eq_ignore_ascii_case("lines")
                    })
                });
                definitions.push((name, !free("INHERITING") && !has_lines));
            } else if free("IMPLEMENTATION") {
                implementations.push((k, name));
            }
        }
        Classes {
            implementations: implementations
                .into_iter()
                .map(|(k, name)| {
                    let mut own = definitions.iter().filter(|(d, _)| *d == name).peekable();
                    (k, own.peek().is_some() && own.all(|(_, ok)| *ok))
                })
                .collect(),
        }
    }

    /// Whether the class implementation at statement `k` has a safe
    /// definition in the file.
    fn safe(&self, k: usize) -> bool {
        self.implementations.iter().any(|&(i, safe)| i == k && safe)
    }
}

/// Conditions 6 and 8.
fn in_a_safe_procedure(step: &Step, blocks: &Blocks, classes: &Classes, k: usize) -> bool {
    // 6
    let Some(procedure) = blocks.procedure(k) else {
        return false;
    };
    if blocks.lead(procedure) == Some("METHOD") {
        let implementation = blocks
            .enclosing(procedure)
            .find(|&b| blocks.lead(b) == Some("CLASS"));
        if !implementation.is_some_and(|b| classes.safe(b)) {
            return false;
        }
    }
    // 8
    let end = blocks
        .closer(procedure)
        .unwrap_or(step.statements.len() - 1);
    !(k..=end).any(|j| blocks.lead(j) == Some("INCLUDE"))
}

fn edit(step: &Step, s: &Shape) -> Edit {
    let d = step.statements[s.k].start;
    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let mut with = vec![Item::Kept {
        token: at(s.target.start),
        glued: step.tokens()[d].glued,
    }];
    with.extend((s.target.start + 1..s.target.end).map(|i| Item::keep(step, i)));
    with.push(new("=", false));
    with.push(new("lines", false));
    with.push(new("(", true));
    with.push(Item::Kept {
        token: at(s.table.start),
        glued: false,
    });
    with.extend((s.table.start + 1..s.table.end).map(|i| Item::keep(step, i)));
    with.push(new(")", false));
    Edit {
        rule: ID,
        anchor: at(d),
        range: d..s.target.end,
        with,
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    /// `body` in a form.
    fn form(body: &str) -> String {
        format!("FORM f.\n{body}ENDFORM.\n")
    }

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, &form(before), &form(after), expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, &form(before));
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "  DESCRIBE TABLE lt_items LINES lv_count.\n",
            "  lv_count = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
        case(
            "  DESCRIBE TABLE <lt_any> LINES DATA(lv_lines).\n",
            "  DATA(lv_lines) = lines( <lt_any> ).\n",
            &[
                "DESCRIBE TABLE <lt_any> LINES DATA ( lv_lines ) → DATA ( lv_lines ) += +lines +( <lt_any> +)",
            ],
        );
        case(
            "  DESCRIBE TABLE lt_items[] LINES ls_stat-count.\n",
            "  ls_stat-count = lines( lt_items[] ).\n",
            &[
                "DESCRIBE TABLE lt_items [ ] LINES ls_stat-count → ls_stat-count += +lines +( lt_items [ ] +)",
            ],
        );
        case(
            "  DESCRIBE TABLE lt_items LINES lv_count ##NEEDED.\n",
            "  lv_count = lines( lt_items ) ##NEEDED.\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("  DESCRIBE TABLE lt_items KIND lv_kind LINES lv_count.\n");
        none("  DESCRIBE TABLE lt_items LINES sy-dbcnt.\n");
        none("  DESCRIBE TABLE lt_items \" all items\n    LINES lv_count.\n");
        testing::none(
            ID,
            edits,
            &form("  DESCRIBE TABLE lt_items LINES lv_count.\n  lv_width = sy-tleng.\n"),
        );
    }

    #[test]
    fn the_excluded_forms() {
        none("  DESCRIBE TABLE lt_items OCCURS lv_occ.\n");
        none("  DESCRIBE TABLE lt_items.\n");
        none("  DESCRIBE TABLE lt_items LINES.\n");
        none("  DESCRIBE TABLE lt_items LINES lv_a lv_b.\n");
        none("  DESCRIBE TABLE lt_items LINES lv_count KIND lv_kind.\n");
        none("  DESCRIBE TABLE lt_items LINES SYST-DBCNT.\n");
        none("  DESCRIBE TABLE lt_items LINES 1.\n");
        none("  DESCRIBE TABLE lt_items LINES lt_t[ 1 ].\n");
        none("  DESCRIBE TABLE lt_items LINES lo->get( ).\n");
        none("  DESCRIBE TABLE: lt_items LINES lv_count.\n");
        none("  DESCRIBE TABLE lt_items LINES: lv_count.\n");
        none("  DESCRIBE FIELD lv_x LENGTH lv_len.\n");
        none("  DESCRIBE TABLE lt_items ##P LINES lv_count.\n");
        none("  DESCRIBE TABLE lt_items LINES ##P lv_count.\n");
        none("  DESCRIBE TABLE ##P lt_items LINES lv_count.\n");
        none("  describe table lt_items lines sy-tfill.\n");
        none("  DEFINE m.\n    DESCRIBE TABLE &1 LINES &2.\n  END-OF-DEFINITION.\n");
        none("  my_macro DESCRIBE TABLE lt_items LINES lv_count.\n");
    }

    #[test]
    fn the_forms_of_table_and_target() {
        case(
            "  describe table lo->mt_items lines ls_s-count.\n",
            "  ls_s-count = lines( lo->mt_items ).\n",
            &[
                "describe table lo -> mt_items lines ls_s-count → ls_s-count += +lines +( lo -> mt_items +)",
            ],
        );
        case(
            "  DESCRIBE TABLE lt_items LINES FINAL(lv_n).\n",
            "  FINAL(lv_n) = lines( lt_items ).\n",
            &[
                "DESCRIBE TABLE lt_items LINES FINAL ( lv_n ) → FINAL ( lv_n ) += +lines +( lt_items +)",
            ],
        );
        case(
            "  DESCRIBE TABLE lt_items LINES <lv_n>.\n",
            "  <lv_n> = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES <lv_n> → <lv_n> += +lines +( lt_items +)"],
        );
        case(
            "  DESCRIBE TABLE lt_items LINES lo->mv_n.\n",
            "  lo->mv_n = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES lo -> mv_n → lo -> mv_n += +lines +( lt_items +)"],
        );
        // sy- as a name that only starts alike
        case(
            "  DESCRIBE TABLE lt_items LINES sync-count.\n",
            "  sync-count = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES sync-count → sync-count += +lines +( lt_items +)"],
        );
    }

    #[test]
    fn comments() {
        // a comment line in front leads the target
        case(
            "  \" count\n  DESCRIBE TABLE lt_items LINES lv_count.\n",
            "  \" count\n  lv_count = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
        // a comment inside, in front of a later token
        none("  DESCRIBE TABLE lt_items\n    \" count\n    LINES lv_count.\n");
        none("  DESCRIBE TABLE lt_items LINES lv_count \" c\n    .\n");
    }

    #[test]
    fn the_file_must_not_read_the_system_fields() {
        for read in [
            "lv_x = sy-tfill.",
            "lv_x = SY-TLENG.",
            "lv_x = syst-tfill.",
            "lv_x = sy.",
            "lv_x = |{ sy-tfill }|.",
            "ASSIGN ('SY-TFILL') TO <fs>.",
            "lv_x = 'syst-tleng'.",
        ] {
            testing::none(
                ID,
                edits,
                &format!(
                    "FORM g.\n  {read}\nENDFORM.\nFORM f.\n  DESCRIBE TABLE lt_items LINES lv_count.\nENDFORM.\n"
                ),
            );
        }
        // in a macro body, as a word
        testing::none(
            ID,
            edits,
            &form(
                "  DESCRIBE TABLE lt_items LINES lv_count.\n  DEFINE m.\n    x = sy.\n  END-OF-DEFINITION.\n",
            ),
        );
        // another field of sy, and a comment, do not count
        case(
            "  lv_x = sy-subrc.\n  \" sy-tfill\n  DESCRIBE TABLE lt_items LINES lv_count.\n",
            "  lv_x = sy-subrc.\n  \" sy-tfill\n  lv_count = lines( lt_items ).\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
    }

    #[test]
    fn procedures() {
        let stmt = "  DESCRIBE TABLE lt_items LINES lv_count.\n";
        let after = "  lv_count = lines( lt_items ).\n";
        let one = &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"];
        // outside a procedure
        testing::none(ID, edits, stmt.trim_start());
        testing::none(ID, edits, &format!("START-OF-SELECTION.\n{stmt}"));
        // a function module
        testing::case(
            ID,
            edits,
            &format!("FUNCTION z_f.\n{stmt}ENDFUNCTION.\n"),
            &format!("FUNCTION z_f.\n{after}ENDFUNCTION.\n"),
            one,
        );
        // a method of a class defined in the file
        let class = |def: &str, body: &str| {
            format!(
                "CLASS lcl_x DEFINITION.\n{def}ENDCLASS.\nCLASS lcl_x IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
            )
        };
        testing::case(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    METHODS m.\n", stmt),
            &class("  PUBLIC SECTION.\n    METHODS m.\n", after),
            one,
        );
        // another letter case, and the second definition of another class
        testing::case(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    METHODS m.\n", stmt).replace("lcl_x IMPL", "LCL_X IMPL"),
            &class("  PUBLIC SECTION.\n    METHODS m.\n", after)
                .replace("lcl_x IMPL", "LCL_X IMPL"),
            one,
        );
        // inheriting, a component or a method named lines, no definition
        testing::none(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    METHODS m.\n", stmt).replace(
                "lcl_x DEFINITION.",
                "lcl_x DEFINITION INHERITING FROM lcl_y.",
            ),
        );
        testing::none(
            ID,
            edits,
            &class(
                "  PUBLIC SECTION.\n    METHODS m.\n    METHODS lines.\n",
                stmt,
            ),
        );
        testing::none(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    DATA lines TYPE i.\n", stmt),
        );
        testing::none(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    ALIASES LINES FOR if_x~y.\n", stmt),
        );
        testing::none(
            ID,
            edits,
            &format!("CLASS lcl_x IMPLEMENTATION.\n  METHOD m.\n{stmt}  ENDMETHOD.\nENDCLASS.\n"),
        );
        testing::none(
            ID,
            edits,
            &format!(
                "CLASS lcl_x DEFINITION DEFERRED.\nCLASS lcl_x IMPLEMENTATION.\n  METHOD m.\n{stmt}  ENDMETHOD.\nENDCLASS.\n"
            ),
        );
        // a method of another class
        testing::none(
            ID,
            edits,
            &class("  PUBLIC SECTION.\n    METHODS m.\n", stmt)
                .replace("CLASS lcl_x IMPL", "CLASS lcl_z IMPL"),
        );
        // a form next to a class with lines does not care
        testing::case(
            ID,
            edits,
            &format!(
                "CLASS lcl_x DEFINITION.\n  PUBLIC SECTION.\n    METHODS lines.\nENDCLASS.\nFORM f.\n{stmt}ENDFORM.\n"
            ),
            &format!(
                "CLASS lcl_x DEFINITION.\n  PUBLIC SECTION.\n    METHODS lines.\nENDCLASS.\nFORM f.\n{after}ENDFORM.\n"
            ),
            one,
        );
    }

    #[test]
    fn an_include_behind_the_statement() {
        none("  DESCRIBE TABLE lt_items LINES lv_count.\n  INCLUDE zinc.\n");
        // an INCLUDE in front, or in the next procedure, does not count
        testing::case(
            ID,
            edits,
            "FORM a.\n  INCLUDE zinc.\nENDFORM.\nFORM b.\n  DESCRIBE TABLE lt_items LINES lv_count.\nENDFORM.\n",
            "FORM a.\n  INCLUDE zinc.\nENDFORM.\nFORM b.\n  lv_count = lines( lt_items ).\nENDFORM.\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
        testing::case(
            ID,
            edits,
            "FORM b.\n  DESCRIBE TABLE lt_items LINES lv_count.\nENDFORM.\nFORM a.\n  INCLUDE zinc.\nENDFORM.\n",
            "FORM b.\n  lv_count = lines( lt_items ).\nENDFORM.\nFORM a.\n  INCLUDE zinc.\nENDFORM.\n",
            &["DESCRIBE TABLE lt_items LINES lv_count → lv_count += +lines +( lt_items +)"],
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-014"],
            None,
            &form("  DESCRIBE TABLE: lt_items LINES lv_count.\n"),
            &form("  lv_count = lines( lt_items ).\n"),
        );
    }
}
