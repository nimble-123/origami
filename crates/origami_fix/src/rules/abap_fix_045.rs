//! ABAP-FIX-045: `ASSIGN itab[ … ]` instead of `READ TABLE … ASSIGNING`
//! (docs/REWRITES.md).

use super::blocks::Blocks;
use super::shared::{contains_ci, contains_word};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-045";

/// The line of the table: a free key or an index.
enum Line {
    /// `WITH KEY c1 = v1 c2 = v2 …`: each pair as the range from `c` to the
    /// end of `v`.
    Key(Vec<Range<usize>>),
    /// `INDEX i`: the range of `i`.
    Index(Range<usize>),
}

/// A statement that has the shape of conditions 1 to 4.
struct Shape {
    k: usize,
    table: Range<usize>,
    line: Line,
    /// The field symbol: `<fs>` or `FIELD-SYMBOL(<fs>)`.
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
    shapes
        .into_iter()
        .filter(|s| in_a_safe_method(step, &terms, &blocks, s.k))
        .map(|s| edit(step, &s))
        .collect()
}

/// Conditions 1 to 4.
fn shape(terms: &Terms, k: usize, stmt: &Range<usize>) -> Option<Shape> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("READ")
        || stmt.len() < 6
        || !terms.free_is(stmt.start + 1, "TABLE")
    {
        return None;
    }
    // 2
    let period = stmt.end - 1;
    if terms.kind(period) != PERIOD
        || stmt
            .clone()
            .any(|i| matches!(terms.kind(i), COLON | COMMA | OPAQUE | PRAGMA))
    {
        return None;
    }
    let r = stmt.start;
    if (r..period)
        .any(|i| terms.has_trailing_comment(i) || (i != r && terms.has_leading_comment(i)))
        || terms.has_leading_comment(period)
    {
        return None;
    }
    // 3: the table
    let t = r + 2;
    let t_end = plain_operand(terms, t, period).filter(|_| terms.is_name(t))?;
    // 4: the line and the field symbol, in either order
    let mut i = t_end;
    let mut line = None;
    let mut target = None;
    while i < period {
        if line.is_none() && terms.free_is(i, "WITH") && terms.free_is(i + 1, "KEY") {
            let mut pairs = Vec::new();
            let mut j = i + 2;
            while j + 2 < period
                && terms.is_name(j)
                && !terms.free_is(j, "ASSIGNING")
                && terms.kind(j + 1) == WORD
                && terms.text(j + 1) == "="
            {
                let c_end = plain_operand(terms, j, period)?;
                if c_end != j + 1 {
                    return None;
                }
                let v_end = plain_operand(terms, j + 2, period)?;
                pairs.push(j..v_end);
                j = v_end;
            }
            if pairs.is_empty() {
                return None;
            }
            line = Some(Line::Key(pairs));
            i = j;
        } else if line.is_none() && terms.free_is(i, "INDEX") {
            let end = plain_operand(terms, i + 1, period)?;
            line = Some(Line::Index(i + 1..end));
            i = end;
        } else if target.is_none() && terms.free_is(i, "ASSIGNING") {
            let end = field_symbol(terms, i + 1, period)?;
            target = Some(i + 1..end);
            i = end;
        } else {
            return None;
        }
    }
    Some(Shape {
        k,
        table: t..t_end,
        line: line?,
        target: target?,
    })
}

/// The end of the operand at `i`: a data object ("Terms") without brackets,
/// a literal or a number, that ends before `limit`.
fn plain_operand(terms: &Terms, i: usize, limit: usize) -> Option<usize> {
    if i >= limit || !matches!(terms.kind(i), WORD | CHAR_LITERAL | STRING_LITERAL) {
        return None;
    }
    if terms.kind(i) == WORD && terms.reserved(i) {
        return None;
    }
    let end = terms.data_object(i)?;
    (end <= limit
        && (i..end).all(|k| {
            matches!(
                terms.kind(k),
                WORD | SELECTOR | CHAR_LITERAL | STRING_LITERAL
            )
        }))
    .then_some(end)
}

/// The end of the field symbol at `i`: `<fs>`, or `FIELD-SYMBOL(<fs>)`.
fn field_symbol(terms: &Terms, i: usize, limit: usize) -> Option<usize> {
    let is_fs = |k: usize| {
        terms.kind(k) == WORD && {
            let x = terms.text(k);
            x.len() > 2 && x.starts_with('<') && x.ends_with('>')
        }
    };
    if i < limit && is_fs(i) && (i + 1 == limit || !terms.glued(i + 1)) {
        return Some(i + 1);
    }
    (i + 3 < limit
        && terms.kind(i) == WORD
        && terms.text(i).eq_ignore_ascii_case("FIELD-SYMBOL")
        && terms.kind(i + 1) == LPAREN
        && is_fs(i + 2)
        && terms.kind(i + 3) == RPAREN
        && (i + 1..=i + 3).all(|k| terms.glued(k))
        && (i + 4 == limit || !terms.glued(i + 4)))
    .then_some(i + 4)
}

/// Condition 6: whether the file reads `sy-tfill` or `sy-tleng` in any way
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

/// Conditions 5, 7 and 8.
fn in_a_safe_method(step: &Step, terms: &Terms, blocks: &Blocks, k: usize) -> bool {
    // 5
    let Some(procedure) = blocks.procedure(k) else {
        return false;
    };
    if blocks.lead(procedure) != Some("METHOD") {
        return false;
    }
    let end = blocks
        .closer(procedure)
        .unwrap_or(step.statements.len() - 1);
    // 7
    if (k..=end).any(|j| blocks.lead(j) == Some("INCLUDE")) {
        return false;
    }
    // 8
    let first = step.statements[procedure].start;
    let last = step.statements[end].end;
    (first..last).all(|i| !is_subrc(terms, i) || compared_with_zero(terms, i))
}

/// A `WORD` `sy-subrc` or `syst-subrc` (any letter case).
fn is_subrc(terms: &Terms, i: usize) -> bool {
    terms.kind(i) == WORD
        && (terms.text(i).eq_ignore_ascii_case("sy-subrc")
            || terms.text(i).eq_ignore_ascii_case("syst-subrc"))
}

/// Condition 8: `sy-subrc` at `i` is compared with `0`: `S op 0` or
/// `0 op S` with `op` one of `=`, `<>`, `EQ`, `NE`, or `S IS INITIAL`,
/// `S IS NOT INITIAL`.
fn compared_with_zero(terms: &Terms, i: usize) -> bool {
    let n = terms.len();
    let op = |k: usize| {
        terms.kind(k) == WORD
            && ["=", "<>", "EQ", "NE"]
                .iter()
                .any(|o| terms.text(k).eq_ignore_ascii_case(o))
    };
    let zero = |k: usize| terms.kind(k) == WORD && terms.text(k) == "0";
    let word = |k: usize, w: &str| terms.kind(k) == WORD && terms.text(k).eq_ignore_ascii_case(w);
    let after = |k: usize| i + k < n;
    (after(2) && op(i + 1) && zero(i + 2))
        || (i >= 2 && op(i - 1) && zero(i - 2))
        || (after(2) && word(i + 1, "IS") && word(i + 2, "INITIAL"))
        || (after(3) && word(i + 1, "IS") && word(i + 2, "NOT") && word(i + 3, "INITIAL"))
}

fn edit(step: &Step, s: &Shape) -> Edit {
    let r = step.statements[s.k].start;
    let at = |i: usize| TokenIndex(i as u32);
    let new = |text: &str, glued: bool| Item::New {
        text: text.to_string(),
        glued,
    };
    let kept_from = |range: &Range<usize>| -> Vec<Item> {
        range
            .clone()
            .map(|i| Item::Kept {
                token: at(i),
                glued: i != range.start && step.tokens()[i].glued,
            })
            .collect()
    };
    let mut with = vec![new("ASSIGN", step.tokens()[r].glued)];
    with.extend(kept_from(&s.table));
    with.push(new("[", true));
    match &s.line {
        Line::Key(pairs) => {
            for p in pairs {
                with.extend(kept_from(p));
            }
        }
        Line::Index(i) => with.extend(kept_from(i)),
    }
    with.push(new("]", false));
    with.push(new("TO", false));
    with.extend(kept_from(&s.target));
    let period = step.statements[s.k].end - 1;
    Edit {
        rule: ID,
        anchor: at(r),
        range: r..period,
        with,
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::Release;
    use crate::rules::testing;

    const R740: Option<Release> = Some(Release::new(7, 40));

    /// `body` in a method of a local class.
    fn method(body: &str) -> String {
        format!(
            "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\nENDCLASS.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
        )
    }

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case_at(ID, edits, R740, &method(before), &method(after), expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, &method(before));
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "    READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id.\n    IF sy-subrc = 0.\n    ENDIF.\n",
            "    ASSIGN lt_items[ id = lv_id ] TO <ls_item>.\n    IF sy-subrc = 0.\n    ENDIF.\n",
            &[
                "READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id → +ASSIGN lt_items +[ id = lv_id +] +TO <ls_item>",
            ],
        );
        case(
            "    READ TABLE lt_items ASSIGNING FIELD-SYMBOL(<ls_first>) INDEX 1.\n",
            "    ASSIGN lt_items[ 1 ] TO FIELD-SYMBOL(<ls_first>).\n",
            &[
                "READ TABLE lt_items ASSIGNING FIELD-SYMBOL ( <ls_first> ) INDEX 1 → +ASSIGN lt_items +[ 1 +] +TO FIELD-SYMBOL ( <ls_first> )",
            ],
        );
        case(
            "    READ TABLE mt_items WITH KEY id = iv_id kind = 'A' ASSIGNING <ls_item>.\n",
            "    ASSIGN mt_items[ id = iv_id kind = 'A' ] TO <ls_item>.\n",
            &[
                "READ TABLE mt_items WITH KEY id = iv_id kind = 'A' ASSIGNING <ls_item> → +ASSIGN mt_items +[ id = iv_id kind = 'A' +] +TO <ls_item>",
            ],
        );
        case(
            "    read table me->mt_items index lv_index assigning <ls_item>.\n",
            "    ASSIGN me->mt_items[ lv_index ] TO <ls_item>.\n",
            &[
                "read table me -> mt_items index lv_index assigning <ls_item> → +ASSIGN me -> mt_items +[ lv_index +] +TO <ls_item>",
            ],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("    READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id BINARY SEARCH.\n");
        none("    READ TABLE lt_items INTO ls_item WITH KEY id = lv_id.\n");
        none("    READ TABLE lt_items REFERENCE INTO lr_item INDEX 1.\n");
        none("    READ TABLE lt_items TRANSPORTING NO FIELDS WITH KEY id = lv_id.\n");
        none("    READ TABLE lt_items FROM ls_key ASSIGNING <ls_item>.\n");
        none("    READ TABLE lt_items WITH KEY lv_id ASSIGNING <ls_item>.\n");
        none("    READ TABLE lt_items WITH KEY = lv_id ASSIGNING <ls_item>.\n");
        none(
            "    READ TABLE lt_items WITH KEY primary_key COMPONENTS id = lv_id ASSIGNING <ls_item>.\n",
        );
        none("    READ TABLE lt_items WITH TABLE KEY id = lv_id ASSIGNING <ls_item>.\n");
        none("    READ TABLE get_items( ) WITH KEY id = lv_id ASSIGNING <ls_item>.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> CASTING INDEX 1.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> INDEX 1 ELSE UNASSIGN.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> INDEX 1 USING KEY sec.\n");
        none("    READ TABLE lt_items \" the items\n      ASSIGNING <ls_item> INDEX 1.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> INDEX 1 ##WARN_OK.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> INDEX lv_i + 1.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = to_upper( lv_id ).\n");
        none("    READ TABLE lt_items[] ASSIGNING <ls_item> INDEX 1.\n");
        none("    READ TABLE: lt_items ASSIGNING <ls_item> INDEX 1.\n");
        none("    READ TABLE lt_items ASSIGNING <ls_item>.\n");
        none("    READ TABLE lt_items INDEX 1.\n");
        none("    READ REPORT lv_prog INTO lt_source.\n");
    }

    #[test]
    fn system_fields() {
        // sy-tfill anywhere in the file
        testing::none(
            ID,
            edits,
            &method("    READ TABLE lt_items ASSIGNING <ls> INDEX 1.\n    lv_x = sy-tfill.\n"),
        );
        // sy-subrc compared with anything but 0, or passed on
        none("    READ TABLE lt_items ASSIGNING <ls> INDEX 1.\n    IF sy-subrc = 4.\n    ENDIF.\n");
        none("    READ TABLE lt_items ASSIGNING <ls> INDEX 1.\n    lv_rc = sy-subrc.\n");
        none("    READ TABLE lt_items ASSIGNING <ls> INDEX 1.\n    CHECK sy-subrc < 8.\n");
        // compared with 0 in every form
        for check in [
            "IF sy-subrc = 0.\n    ENDIF.",
            "IF sy-subrc <> 0.\n    ENDIF.",
            "IF 0 EQ sy-subrc.\n    ENDIF.",
            "CHECK sy-subrc NE 0.",
            "IF sy-subrc IS INITIAL.\n    ENDIF.",
            "IF sy-subrc IS NOT INITIAL.\n    ENDIF.",
            "CHECK syst-subrc = 0.",
        ] {
            case(
                &format!("    READ TABLE lt_x ASSIGNING <ls> INDEX 1.\n    {check}\n"),
                &format!("    ASSIGN lt_x[ 1 ] TO <ls>.\n    {check}\n"),
                &["READ TABLE lt_x ASSIGNING <ls> INDEX 1 → +ASSIGN lt_x +[ 1 +] +TO <ls>"],
            );
        }
    }

    #[test]
    fn methods_only() {
        let stmt = "  READ TABLE lt_x ASSIGNING <ls> INDEX 1.\n";
        testing::none(ID, edits, &format!("FORM f.\n{stmt}ENDFORM.\n"));
        testing::none(ID, edits, &format!("FUNCTION z_f.\n{stmt}ENDFUNCTION.\n"));
        testing::none(ID, edits, &format!("START-OF-SELECTION.\n{stmt}"));
        none("    READ TABLE lt_x ASSIGNING <ls> INDEX 1.\n    INCLUDE zinc.\n");
    }

    #[test]
    fn comments() {
        case(
            "    \" the first\n    READ TABLE lt_x ASSIGNING <ls> INDEX 1. \" one\n",
            "    \" the first\n    ASSIGN lt_x[ 1 ] TO <ls>. \" one\n",
            &["READ TABLE lt_x ASSIGNING <ls> INDEX 1 → +ASSIGN lt_x +[ 1 +] +TO <ls>"],
        );
        none("    READ TABLE lt_x ASSIGNING <ls> INDEX 1\n    \" c\n    .\n");
    }

    #[test]
    fn the_release() {
        let src = method("    READ TABLE lt_x ASSIGNING <ls> INDEX 1.\n");
        let rule = crate::rule(ID).unwrap();
        assert_eq!(rule.min_release, R740);
        assert!(!rule.runs_at(Some(Release::new(7, 31))));
        assert!(rule.runs_at(R740));
        let _ = src;
    }
}
