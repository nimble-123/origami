//! ABAP-FIX-041: `to_upper( )`, `to_lower( )` and `translate( )` instead of
//! `TRANSLATE` (docs/REWRITES.md).

use super::blocks::Blocks;
use super::e5::{Locals, Ty};
use super::terms::Terms;
use super::text_statements::{operand, operand_type, plain_up_to_tail};
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;

const ID: &str = "ABAP-FIX-041";

/// What the statement asks for after the operand.
enum Form {
    /// `TO UPPER CASE` (`true`) or `TO LOWER CASE`.
    Case { upper: bool },
    /// `USING mask`: the characters of the first and second place of the
    /// pairs, and whether a pair starts with a blank.
    Mask {
        from: Vec<char>,
        to: Vec<char>,
        blank: bool,
    },
}

impl Form {
    /// The word the rule writes, which the class must not have as a
    /// component (condition 5).
    fn function(&self) -> &'static str {
        match self {
            Form::Case { upper: true } => "to_upper",
            Form::Case { upper: false } => "to_lower",
            Form::Mask { .. } => "translate",
        }
    }
}

/// A statement that has the shape of conditions 1 to 3 and 6.
struct Shape {
    k: usize,
    v: usize,
    /// The number of tokens of the statement from `TRANSLATE` up to the
    /// token in front of the tail.
    end: usize,
    form: Form,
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
        .filter(|s| {
            let word = s.form.function();
            match operand_type(&locals, &blocks, &terms, s.k, s.v, word) {
                None => false,
                Some(ty) => match &s.form {
                    Form::Mask { blank: true, .. } => ty == Ty::String,
                    _ => true,
                },
            }
        })
        .map(|s| edit(step, &terms, &s))
        .collect()
}

/// Conditions 1 to 3 and 6.
fn shape(step: &Step, terms: &Terms, k: usize) -> Option<Shape> {
    let stmt = &step.statements[k];
    // 1
    if terms.keyword(stmt).as_deref() != Some("TRANSLATE") {
        return None;
    }
    // 2
    let v = operand(terms, stmt)?;
    let a = v + 1;
    let (end, form) = if a + 2 < stmt.end
        && terms.free_is(a, "TO")
        && (terms.free_is(a + 1, "UPPER") || terms.free_is(a + 1, "LOWER"))
        && terms.free_is(a + 2, "CASE")
    {
        (
            a + 3,
            Form::Case {
                upper: terms.free_is(a + 1, "UPPER"),
            },
        )
    } else if a + 1 < stmt.end
        && terms.free_is(a, "USING")
        && matches!(terms.kind(a + 1), CHAR_LITERAL | STRING_LITERAL)
    {
        (a + 2, mask(terms.text(a + 1))?)
    } else {
        return None;
    };
    // 3
    plain_up_to_tail(terms, stmt, end).then_some(Shape { k, v, end, form })
}

/// Condition 6 for the literal `text`: the pairs of the mask.
fn mask(text: &str) -> Option<Form> {
    let delimiter = text.chars().next()?;
    let inner = text.strip_prefix(delimiter)?.strip_suffix(delimiter)?;
    let doubled = format!("{delimiter}{delimiter}");
    let m: Vec<char> = inner
        .replace(&doubled, &delimiter.to_string())
        .chars()
        .collect();
    // a character beyond the Basic Multilingual Plane counts twice in ABAP
    if m.iter().any(|&c| c as u32 > 0xFFFF) || m.len() < 2 {
        return None;
    }
    let pairs: Vec<(char, char)> = m.as_chunks::<2>().0.iter().map(|&[a, b]| (a, b)).collect();
    let mut firsts: Vec<char> = pairs.iter().map(|p| p.0).collect();
    firsts.sort_unstable();
    if firsts.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    Some(Form::Mask {
        from: pairs.iter().map(|p| p.0).collect(),
        to: pairs.iter().map(|p| p.1).collect(),
        blank: pairs.iter().any(|p| p.0 == ' '),
    })
}

/// A string literal of `chars`, a backquote written twice.
fn literal(chars: &[char]) -> String {
    let inner: String = chars
        .iter()
        .flat_map(|&c| if c == '`' { vec!['`', '`'] } else { vec![c] })
        .collect();
    format!("`{inner}`")
}

fn edit(step: &Step, terms: &Terms, s: &Shape) -> Edit {
    let k = step.statements[s.k].start;
    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let v_text = terms.text(s.v);
    let mut with = vec![
        Item::Kept {
            token: at(s.v),
            glued: step.tokens()[k].glued,
        },
        new("=", false),
        new(s.form.function(), false),
        new("(", true),
    ];
    match &s.form {
        Form::Case { .. } => with.push(new(v_text, false)),
        Form::Mask { from, to, .. } => {
            let (from, to) = (literal(from), literal(to));
            for text in ["val", "=", v_text, "from", "=", &from, "to", "=", &to] {
                with.push(new(text, false));
            }
        }
    }
    with.push(new(")", false));
    Edit {
        rule: ID,
        anchor: at(k),
        range: k..s.end,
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

    fn none(before: &str) {
        none_as_is(&form(before));
    }

    fn none_as_is(before: &str) {
        testing::case_at(ID, edits, RELEASE, before, before, &[]);
    }

    fn one(before: &str, after: &str, edit: &str) {
        testing::case_at(ID, edits, RELEASE, before, after, &[edit]);
    }

    const UPPER: &str = "TRANSLATE lv_t TO UPPER CASE → lv_t += +to_upper +( +lv_t +)";

    /// `TRANSLATE lv_t <addition>` behind `decl`, and its rewrite `call`.
    fn rewritten(decl: &str, addition: &str, call: &str, edit: &str) {
        one(
            &form(&format!("  {decl}\n  TRANSLATE lv_t {addition}.\n")),
            &form(&format!("  {decl}\n  lv_t = {call}.\n")),
            edit,
        );
    }

    fn mask(m: &str, from: &str, to: &str) {
        let using = format!("USING {m}");
        rewritten(
            "DATA lv_t TYPE string.",
            &using,
            &format!("translate( val = lv_t from = {from} to = {to} )"),
            &format!(
                "TRANSLATE lv_t USING {m} → lv_t += +translate +( +val += +lv_t +from += +{from} +to += +{to} +)"
            ),
        );
    }

    fn left_mask(decl: &str, m: &str) {
        none(&format!("  {decl}\n  TRANSLATE lv_t USING {m}.\n"));
    }

    #[test]
    fn the_examples_of_the_specification() {
        rewritten(
            "DATA lv_t TYPE string.",
            "TO UPPER CASE",
            "to_upper( lv_t )",
            UPPER,
        );
        rewritten(
            "DATA lv_t TYPE string.",
            "TO LOWER CASE",
            "to_lower( lv_t )",
            "TRANSLATE lv_t TO LOWER CASE → lv_t += +to_lower +( +lv_t +)",
        );
        rewritten(
            "DATA lv_t TYPE c LENGTH 30.",
            "USING '/_-_'",
            "translate( val = lv_t from = `/-` to = `__` )",
            "TRANSLATE lv_t USING '/_-_' → lv_t += +translate +( +val += +lv_t +from += +`/-` +to += +`__` +)",
        );
        mask("'a1b2c'", "`ab`", "`12`");
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        left_mask("DATA lv_t TYPE c LENGTH 10.", "' X'");
        left_mask("DATA lv_t TYPE string.", "'abac'");
        left_mask(
            "DATA lv_t TYPE string.\n  CONSTANTS lc_mask TYPE string VALUE `ab`.",
            "lc_mask",
        );
        none(
            "  DATA lv_a TYPE string.\n  DATA lv_b TYPE string.\n  TRANSLATE: lv_a TO UPPER CASE, lv_b TO LOWER CASE.\n",
        );
    }

    #[test]
    fn the_case_forms() {
        for decl in [
            "DATA lv_t TYPE string.",
            "DATA lv_t TYPE c LENGTH 10.",
            "DATA lv_t.",
            "DATA(lv_t) = `a`.",
            "DATA(lv_t) = 'a'.",
        ] {
            rewritten(decl, "TO UPPER CASE", "to_upper( lv_t )", UPPER);
        }
        rewritten(
            "DATA lv_t TYPE string.",
            "to lower case",
            "to_lower( lv_t )",
            "TRANSLATE lv_t to lower case → lv_t += +to_lower +( +lv_t +)",
        );
        for s in [
            "TRANSLATE lv_t TO UPPER.",
            "TRANSLATE lv_t TO CASE.",
            "TRANSLATE lv_t TO MIXED CASE.",
            "TRANSLATE lv_t UPPER CASE.",
            "TRANSLATE lv_t TO UPPER CASE lv_u.",
            "TRANSLATE lv_t TO UPPER CASE ##X NO-GAPS.",
            "TRANSLATE lv_t.",
            "TRANSLATE lv_t USING.",
            "TRANSLATE lv_t USING 'ab' 'cd'.",
            "TRANSLATE lv_t USING 'ab'(001).",
            "TRANSLATE lv_t USING `ab` ##X `cd`.",
            "TRANSLATE lv_t USING |ab|.",
            "TRANSLATE lv_t USING lv_u.",
            "TRANSLATE lv_t USING 'ab' lv_u.",
            "TRANSLATE lv_t FROM CODE PAGE lv_u.",
            "TRANSLATE lv_t+2(3) TO UPPER CASE.",
            "TRANSLATE lv_t-comp TO UPPER CASE.",
            "TRANSLATE lo->lv_t TO UPPER CASE.",
            "TRANSLATE <lv_t> TO UPPER CASE.",
            "TRANSLATE ##X lv_t TO LOWER CASE.",
            "TRANSLATE: lv_t TO UPPER CASE.",
            "TRANSLATE lv_t TO UPPER CASE, lv_u TO UPPER CASE.",
            "translate = 1.",
            "##X TRANSLATE lv_t TO UPPER CASE.",
            "my_macro TRANSLATE lv_t TO UPPER CASE.",
        ] {
            none(&format!("  DATA lv_t TYPE string.\n  {s}\n"));
        }
        // a tail, and comments
        rewritten(
            "DATA lv_t TYPE string.",
            "TO UPPER CASE ##NEEDED",
            "to_upper( lv_t ) ##NEEDED",
            UPPER,
        );
        one(
            &form("  DATA lv_t TYPE string.\n  \" up\n  TRANSLATE lv_t TO UPPER CASE.\n"),
            &form("  DATA lv_t TYPE string.\n  \" up\n  lv_t = to_upper( lv_t ).\n"),
            UPPER,
        );
        one(
            &form("  DATA lv_t TYPE string.\n  TRANSLATE lv_t TO UPPER CASE. \" up\n"),
            &form("  DATA lv_t TYPE string.\n  lv_t = to_upper( lv_t ). \" up\n"),
            UPPER,
        );
        for s in [
            "TRANSLATE \" a\n    lv_t TO UPPER CASE.",
            "TRANSLATE lv_t \" a\n    TO UPPER CASE.",
            "TRANSLATE lv_t TO\n    \" a\n    UPPER CASE.",
            "TRANSLATE lv_t TO UPPER CASE \" a\n    .",
            "TRANSLATE lv_t USING 'ab' \" a\n    .",
        ] {
            none(&format!("  DATA lv_t TYPE string.\n  {s}\n"));
        }
        none(
            "  DATA lv_t TYPE string.\n  DEFINE m.\n    TRANSLATE lv_t TO UPPER CASE.\n  END-OF-DEFINITION.\n",
        );
    }

    #[test]
    fn the_pairs_of_a_mask() {
        // an odd last character is ignored, as the statement ignores it
        mask("'abc'", "`a`", "`b`");
        mask("'a1b2c'", "`ab`", "`12`");
        mask("`a1b2`", "`ab`", "`12`");
        // letter case counts
        mask("'aXAY'", "`aA`", "`XY`");
        // a quote in a text field literal, a backquote in a string literal
        mask("'a''b'", "`a`", "`'`");
        mask("`a``b`", "`a`", "````");
        mask("'`a'", "````", "`a`");
        mask("`a'`", "`a`", "`'`");
        // a blank as the second of a pair, and trailing blanks, which count
        mask("'a '", "`a`", "` `");
        mask("'a1  '", "`a `", "`1 `");
        // a blank as the first of a pair on a string
        mask("' X'", "` `", "`X`");
        // the pairs in order
        mask("'/_-_'", "`/-`", "`__`");
        mask("'ab'", "`a`", "`b`");
    }

    #[test]
    fn masks_that_are_left() {
        for m in [
            "''", "'a'", "``", "`a`", // the first of two pairs
            "'abac'", "'abcdae'", "'abab'", "`aabbaa`",
            // beyond the Basic Multilingual Plane
            "'😀a'", "'a😀'", "`ab😀`",
        ] {
            left_mask("DATA lv_t TYPE string.", m);
        }
        // a blank as the first of a pair on a text field, and an inline one
        for decl in [
            "DATA lv_t TYPE c LENGTH 10.",
            "DATA lv_t.",
            "DATA(lv_t) = 'abc'.",
        ] {
            left_mask(decl, "' X'");
            left_mask(decl, "'ab cd'");
        }
        // a blank as the second of a pair, and the others, are rewritten there
        rewritten(
            "DATA lv_t TYPE c LENGTH 10.",
            "USING 'a '",
            "translate( val = lv_t from = `a` to = ` ` )",
            "TRANSLATE lv_t USING 'a ' → lv_t += +translate +( +val += +lv_t +from += +`a` +to += +` ` +)",
        );
        rewritten(
            "DATA(lv_t) = `abc`.",
            "USING ' X'",
            "translate( val = lv_t from = ` ` to = `X` )",
            "TRANSLATE lv_t USING ' X' → lv_t += +translate +( +val += +lv_t +from += +` ` +to += +`X` +)",
        );
        // a parameter that is generic in its length is a text field
        let form = |body: &str| format!("FORM f CHANGING lv_t TYPE csequence.\n{body}ENDFORM.\n");
        none_as_is(&form("  TRANSLATE lv_t USING ' X'.\n"));
        one(
            &form("  TRANSLATE lv_t USING 'aX'.\n"),
            &form("  lv_t = translate( val = lv_t from = `a` to = `X` ).\n"),
            "TRANSLATE lv_t USING 'aX' → lv_t += +translate +( +val += +lv_t +from += +`a` +to += +`X` +)",
        );
        let string = |body: &str| format!("FORM f CHANGING lv_t TYPE string.\n{body}ENDFORM.\n");
        one(
            &string("  TRANSLATE lv_t USING ' X'.\n"),
            &string("  lv_t = translate( val = lv_t from = ` ` to = `X` ).\n"),
            "TRANSLATE lv_t USING ' X' → lv_t += +translate +( +val += +lv_t +from += +` ` +to += +`X` +)",
        );
    }

    #[test]
    fn the_type_of_the_operand() {
        for decl in [
            "DATA lv_t TYPE n LENGTH 5.",
            "DATA lv_t TYPE char10.",
            "DATA lv_t TYPE ty_struc.",
            "DATA lv_t TYPE i.",
            "DATA(lv_t) = 1.",
        ] {
            none(&format!("  {decl}\n  TRANSLATE lv_t TO UPPER CASE.\n"));
            none(&format!("  {decl}\n  TRANSLATE lv_t USING 'ab'.\n"));
        }
        none("  TRANSLATE mv_text TO UPPER CASE.\n");
        none("  TRANSLATE <lv_text> TO UPPER CASE.\n");
        none_as_is("DATA lv_t TYPE string.\nTRANSLATE lv_t TO UPPER CASE.\n");
        // a parameter
        let with = |p: &str, body: &str| format!("FORM f CHANGING {p}.\n{body}ENDFORM.\n");
        for p in [
            "lv_t TYPE string",
            "lv_t TYPE c",
            "VALUE(lv_t) TYPE csequence",
        ] {
            one(
                &with(p, "  TRANSLATE lv_t TO UPPER CASE.\n"),
                &with(p, "  lv_t = to_upper( lv_t ).\n"),
                UPPER,
            );
        }
        none_as_is(&with("lv_t TYPE i", "  TRANSLATE lv_t TO UPPER CASE.\n"));
    }

    #[test]
    fn the_class_of_a_method() {
        let body = |t: &str| format!("    DATA lv_t TYPE string.\n    TRANSLATE lv_t {t}.\n");
        let upper = body("TO UPPER CASE");
        let after = "    DATA lv_t TYPE string.\n    lv_t = to_upper( lv_t ).\n";
        one(&class("", &upper), &class("", after), UPPER);
        // only the function the rule writes is asked for
        one(
            &class("    METHODS to_lower.\n", &upper),
            &class("    METHODS to_lower.\n", after),
            UPPER,
        );
        one(
            &class("    METHODS translate.\n", &upper),
            &class("    METHODS translate.\n", after),
            UPPER,
        );
        none_as_is(&class("    METHODS to_upper.\n", &upper));
        none_as_is(&class("    DATA TO_UPPER TYPE i.\n", &upper));
        none_as_is(&class("    ALIASES to_upper FOR zif~x.\n", &upper));
        let lower = body("TO LOWER CASE");
        none_as_is(&class("    METHODS to_lower.\n", &lower));
        let using = body("USING 'ab'");
        none_as_is(&class("    METHODS translate.\n", &using));
        one(
            &class("    METHODS to_upper.\n", &using),
            &class(
                "    METHODS to_upper.\n",
                "    DATA lv_t TYPE string.\n    lv_t = translate( val = lv_t from = `a` to = `b` ).\n",
            ),
            "TRANSLATE lv_t USING 'ab' → lv_t += +translate +( +val += +lv_t +from += +`a` +to += +`b` +)",
        );
        // inheriting, no definition
        none_as_is(
            &class("", &upper).replace("lcl DEFINITION", "lcl DEFINITION INHERITING FROM lcl_a"),
        );
        none_as_is(&format!(
            "CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{upper}  ENDMETHOD.\nENDCLASS.\n"
        ));
    }

    #[test]
    fn the_minimum_release() {
        let before = form("  DATA lv_t TYPE string.\n  TRANSLATE lv_t TO UPPER CASE.\n");
        testing::registered_at(ID, Some(Release::new(7, 1)), &before, &before);
        testing::registered_at(ID, None, &before, &before);
        testing::registered_at(
            ID,
            Some(Release::new(7, 2)),
            &before,
            &form("  DATA lv_t TYPE string.\n  lv_t = to_upper( lv_t ).\n"),
        );
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-003 frees the chain of one, not a chain of two
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-041"],
            RELEASE,
            &form("  DATA lv_t TYPE string.\n  TRANSLATE: lv_t TO UPPER CASE.\n"),
            &form("  DATA lv_t TYPE string.\n  lv_t = to_upper( lv_t ).\n"),
        );
        let chain = form(
            "  DATA lv_t TYPE string.\n  TRANSLATE: lv_t TO UPPER CASE, lv_t TO LOWER CASE.\n",
        );
        testing::together(&["ABAP-FIX-003", "ABAP-FIX-041"], RELEASE, &chain, &chain);
    }
}
