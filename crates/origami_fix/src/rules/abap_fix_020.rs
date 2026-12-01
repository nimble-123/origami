//! ABAP-FIX-020: string template instead of a concatenation with `&&`
//! (docs/REWRITES.md).

use super::shared::{commute, expression_statement, variable_name};
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-020";

/// Words that start a constructor expression or an operator: as the head of
/// a "data object" they would swallow the `#` or the type behind them.
const CONSTRUCTORS: &[&str] = &[
    "NEW",
    "VALUE",
    "CONV",
    "CORRESPONDING",
    "CAST",
    "REF",
    "EXACT",
    "REDUCE",
    "FILTER",
    "COND",
    "SWITCH",
];

/// The longest template a rewrite may write ("condition 8").
const MAX_TEMPLATE: usize = 120;

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut edits: Vec<Edit> = Vec::new();
    for stmt in &step.statements {
        if !in_scope(&terms, stmt) {
            continue;
        }
        let mut own: Vec<Edit> = Vec::new();
        for chain in chains(&terms, stmt) {
            for e in chain_edits(step, &terms, &chain) {
                // the ranges of one step must not touch
                if own.last().is_none_or(|l| l.range.end < e.range.start) {
                    own.push(e);
                }
            }
        }
        edits.extend(own);
    }
    edits
}

/// Condition 1.
fn in_scope(terms: &Terms, stmt: &Range<usize>) -> bool {
    if !expression_statement(terms, stmt) {
        return false;
    }
    match terms.keyword(stmt).as_deref() {
        Some("DELETE" | "MODIFY") => false,
        Some("INSERT") => {
            let level = terms.at_depth_0(stmt.clone());
            level.iter().any(|&i| {
                terms.free_is(i, "INTO")
                    && level.contains(&(i + 1))
                    && terms.free_is(i + 1, "TABLE")
            })
        }
        _ => true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A character or string literal.
    Literal,
    /// A `TEMPLATE_FULL`, or a template with embedded expressions.
    Template,
    /// A data object.
    Data,
}

#[derive(Debug, Clone)]
struct Operand {
    range: Range<usize>,
    kind: Kind,
}

/// One piece of the text a run writes.
#[derive(Debug, Clone)]
enum Piece {
    Text(String),
    Expr(Range<usize>),
}

struct Chain {
    operands: Vec<Operand>,
}

/// The operand that starts at token `i`, `period` the end of the statement.
fn operand(terms: &Terms, i: usize, period: usize) -> Option<Operand> {
    let k = terms.kind(i);
    let next_glued_paren = i + 1 < period && terms.kind(i + 1) == LPAREN && terms.glued(i + 1);
    match k {
        CHAR_LITERAL | STRING_LITERAL if !next_glued_paren => Some(Operand {
            range: i..i + 1,
            kind: Kind::Literal,
        }),
        TEMPLATE_FULL => Some(Operand {
            range: i..i + 1,
            kind: Kind::Template,
        }),
        TEMPLATE_HEAD => {
            let close = terms.matching_close(i)?;
            (terms.kind(close) == TEMPLATE_TAIL && close < period).then_some(Operand {
                range: i..close + 1,
                kind: Kind::Template,
            })
        }
        WORD | CHAR_LITERAL | STRING_LITERAL => {
            if k == WORD
                && (terms.reserved(i)
                    || CONSTRUCTORS
                        .iter()
                        .any(|w| variable_name(terms.text(i)).eq_ignore_ascii_case(w))
                    || matches!(terms.text(i), "&&" | "&"))
            {
                return None;
            }
            let end = terms.data_object(i)?;
            let complete =
                end >= period || !terms.glued(end) || matches!(terms.kind(end), PERIOD | COMMA);
            (end <= period && complete).then_some(Operand {
                range: i..end,
                kind: Kind::Data,
            })
        }
        _ => None,
    }
}

fn is_concat(terms: &Terms, i: usize) -> bool {
    terms.free_is(i, "&&") && !terms.glued(i)
}

/// The chains of the statement ("Terms" of this rule), none of them inside a
/// template.
fn chains(terms: &Terms, stmt: &Range<usize>) -> Vec<Chain> {
    let period = stmt.end - 1;
    let mut out: Vec<Chain> = Vec::new();
    let mut template_depth = 0i32;
    let mut resume = stmt.start;
    for i in stmt.start..period {
        let inside = template_depth > 0;
        match terms.kind(i) {
            TEMPLATE_HEAD => template_depth += 1,
            TEMPLATE_TAIL => template_depth -= 1,
            _ => {}
        }
        if inside || i < resume || terms.glued(i) {
            continue;
        }
        if i > stmt.start && matches!(terms.text(i - 1), "&&" | "&") && terms.kind(i - 1) == WORD {
            continue;
        }
        let Some(first) = operand(terms, i, period) else {
            continue;
        };
        let mut operands = vec![first];
        loop {
            let end = operands.last().map_or(i, |o| o.range.end);
            if !(end < period && is_concat(terms, end)) {
                break;
            }
            match operand(terms, end + 1, period) {
                Some(o) => operands.push(o),
                None => {
                    // a concatenation with another operand is no chain
                    operands.clear();
                    break;
                }
            }
        }
        let Some(last) = operands.last() else {
            continue;
        };
        let end = last.range.end;
        let touches_literal_operator =
            end < period && terms.kind(end) == WORD && matches!(terms.text(end), "&&" | "&");
        if operands.len() >= 2 && !touches_literal_operator {
            resume = end;
            out.push(Chain { operands });
        }
    }
    out
}

/// The text of a literal operand, escaped; `None` when it holds a character
/// below U+0020.
fn literal_text(terms: &Terms, i: usize) -> Option<String> {
    let t = terms.text(i);
    let delimiter = t.chars().next()?;
    let inner = t.get(1..t.len() - 1)?;
    if inner.chars().any(|c| c < ' ') {
        return None;
    }
    let doubled = format!("{delimiter}{delimiter}");
    let mut text = inner.replace(&doubled, &delimiter.to_string());
    if terms.kind(i) == CHAR_LITERAL {
        text.truncate(text.trim_end_matches(' ').len());
    }
    Some(escape(&text))
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '|' | '{' | '}') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The text of a template part: its token text without the first and the
/// last character.
fn part_text(terms: &Terms, i: usize) -> String {
    let t = terms.text(i);
    t.get(1..t.len() - 1).unwrap_or("").to_string()
}

/// Whether a text consists of blanks and the escape sequences `\n`, `\r` and
/// `\t`, with at least one of them.
fn control_only(text: &str) -> bool {
    let mut escapes = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' => {}
            '\\' if matches!(chars.next(), Some('n' | 'r' | 't')) => escapes += 1,
            _ => return false,
        }
    }
    escapes > 0
}

/// The pieces of an operand, `None` when an embedded expression is no data
/// object or a literal holds a control character (condition 4).
fn pieces(terms: &Terms, o: &Operand) -> Option<Vec<Piece>> {
    match o.kind {
        Kind::Literal => Some(vec![Piece::Text(literal_text(terms, o.range.start)?)]),
        Kind::Data => Some(vec![Piece::Expr(o.range.clone())]),
        Kind::Template => {
            let mut out = vec![Piece::Text(part_text(terms, o.range.start))];
            if terms.kind(o.range.start) == TEMPLATE_FULL {
                return Some(out);
            }
            let mut depth = 0;
            let mut expr_start = o.range.start + 1;
            for j in o.range.start + 1..o.range.end {
                match terms.kind(j) {
                    TEMPLATE_HEAD => depth += 1,
                    TEMPLATE_TAIL if depth > 0 => depth -= 1,
                    TEMPLATE_MIDDLE | TEMPLATE_TAIL if depth == 0 => {
                        let expr = expr_start..j;
                        if expr.is_empty() || terms.data_object(expr.start) != Some(expr.end) {
                            return None;
                        }
                        out.push(Piece::Expr(expr));
                        out.push(Piece::Text(part_text(terms, j)));
                        expr_start = j + 1;
                    }
                    _ => {}
                }
            }
            Some(out)
        }
    }
}

fn first_text(pieces: &[Piece]) -> Option<&str> {
    match pieces.first() {
        Some(Piece::Text(t)) => Some(t),
        _ => None,
    }
}

fn last_text(pieces: &[Piece]) -> Option<&str> {
    match pieces.last() {
        Some(Piece::Text(t)) => Some(t),
        _ => None,
    }
}

fn chain_edits(step: &Step, terms: &Terms, chain: &Chain) -> Vec<Edit> {
    let ops = &chain.operands;
    // 3 (the first part), 4
    if ops.iter().all(|o| o.kind == Kind::Data) {
        return Vec::new();
    }
    let Some(all): Option<Vec<Vec<Piece>>> = ops.iter().map(|o| pieces(terms, o)).collect() else {
        return Vec::new();
    };
    // 5
    let mut objects: Vec<Range<usize>> = Vec::new();
    for (o, p) in ops.iter().zip(&all) {
        match o.kind {
            Kind::Literal => objects.push(o.range.clone()),
            Kind::Template if terms.kind(o.range.start) == TEMPLATE_FULL => {
                objects.push(o.range.clone());
            }
            _ => objects.extend(p.iter().filter_map(|x| match x {
                Piece::Expr(r) => Some(r.clone()),
                Piece::Text(_) => None,
            })),
        }
    }
    for a in 0..objects.len() {
        for b in a + 1..objects.len() {
            if !commute(terms, &objects[a], &objects[b]) {
                return Vec::new();
            }
        }
    }
    // the runs
    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    for k in 1..ops.len() {
        let apart = ops[k - 1].kind != Kind::Data
            && ops[k].kind != Kind::Data
            && (last_text(&all[k - 1]).is_some_and(control_only)
                || first_text(&all[k]).is_some_and(control_only));
        if apart {
            runs.push(start..k);
            start = k;
        }
    }
    runs.push(start..ops.len());
    // A run of one operand would be written as it is: no edit (F.8).
    let embedding: Vec<Range<usize>> = runs
        .into_iter()
        .filter(|r| {
            r.len() > 1
                && all[r.clone()]
                    .iter()
                    .flatten()
                    .any(|p| matches!(p, Piece::Expr(_)))
        })
        .collect();
    // 3
    if embedding.is_empty() {
        return Vec::new();
    }
    let mut edits = Vec::new();
    for run in &embedding {
        let first = ops[run.start].range.start;
        let last = ops[run.end - 1].range.end - 1;
        // 7
        let start_text = matches!(
            terms.kind(first),
            CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_HEAD
        );
        let end_text = matches!(
            terms.kind(last),
            CHAR_LITERAL | STRING_LITERAL | TEMPLATE_FULL | TEMPLATE_TAIL
        );
        if (first..=last).any(|i| {
            terms.kind(i) == PRAGMA
                || (terms.has_leading_comment(i) && !(i == first && start_text))
                || (terms.has_trailing_comment(i) && !(i == last && end_text))
        }) {
            return Vec::new();
        }
        // the template: joined texts and embedded expressions
        let mut texts: Vec<String> = vec![String::new()];
        let mut exprs: Vec<Range<usize>> = Vec::new();
        for p in all[run.clone()].iter().flatten() {
            match p {
                Piece::Text(t) => texts.last_mut().expect("a text").push_str(t),
                Piece::Expr(r) => {
                    exprs.push(r.clone());
                    texts.push(String::new());
                }
            }
        }
        let at = |i: usize| TokenIndex(i as u32);
        let mut with = vec![Item::New {
            text: format!("|{}{{", texts[0]),
            glued: terms.glued(first),
        }];
        for (k, r) in exprs.iter().enumerate() {
            with.push(Item::Kept {
                token: at(r.start),
                glued: false,
            });
            with.extend((r.start + 1..r.end).map(|i| Item::keep(step, i)));
            let closer = if k + 1 == exprs.len() { '|' } else { '{' };
            with.push(Item::New {
                text: format!("}}{}{closer}", texts[k + 1]),
                glued: false,
            });
        }
        // 8: the length of the template, in characters
        let width: usize = with
            .iter()
            .map(|x| match x {
                Item::New { text, .. } => text.chars().count(),
                // a rule of this kind keeps no comma: nothing is converted
                Item::Kept { token, .. } | Item::Converted { token, .. } => {
                    terms.text(token.0 as usize).chars().count()
                }
                Item::Comment(_) => 0,
            })
            .sum::<usize>()
            + with.iter().skip(1).filter(|x| !x.glued()).count();
        if width > MAX_TEMPLATE {
            return Vec::new();
        }
        edits.push(Edit {
            rule: ID,
            anchor: at(first),
            range: first..last + 1,
            with,
        });
    }
    edits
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
            "lv_x = 'a  ' && lv_b && `c `.\n",
            "lv_x = |a{ lv_b }c |.\n",
            &["'a  ' && lv_b && `c ` → +|a{ lv_b +}c |"],
        );
        case(
            "lv_x = |{ lv_a }-| && lv_b.\n",
            "lv_x = |{ lv_a }-{ lv_b }|.\n",
            &["|{ lv_a }-| && lv_b → +|{ lv_a +}-{ lv_b +}|"],
        );
        case(
            "lv_x = lv_a && |\\n| && 'b'.\n",
            "lv_x = |{ lv_a }\\n| && 'b'.\n",
            &["lv_a && |\\n| → +|{ lv_a +}\\n|"],
        );
        case(
            "lv_text = 'Name: ' && ` ` && lv_name.\n",
            "lv_text = |Name: { lv_name }|.\n",
            &["'Name: ' && ` ` && lv_name → +|Name: { lv_name +}|"],
        );
        case(
            "lv_url = mv_base && `/items/` && lv_id && '?x=1'.\n",
            "lv_url = |{ mv_base }/items/{ lv_id }?x=1|.\n",
            &["mv_base && `/items/` && lv_id && '?x=1' → +|{ mv_base +}/items/{ lv_id +}?x=1|"],
        );
        case(
            "lv_key = ls_key-bukrs && '|' && ls_key-belnr.\n",
            "lv_key = |{ ls_key-bukrs }\\|{ ls_key-belnr }|.\n",
            &["ls_key-bukrs && '|' && ls_key-belnr → +|{ ls_key-bukrs +}\\|{ ls_key-belnr +}|"],
        );
        case(
            "rv_html = rv_html && |<td>{ lv_cell }</td>|.\n",
            "rv_html = |{ rv_html }<td>{ lv_cell }</td>|.\n",
            &["rv_html && |<td>{ lv_cell }</td>| → +|{ rv_html +}<td>{ lv_cell +}</td>|"],
        );
        case(
            "lv_x = 'a\\b{c}' && <ls_line>-name && 'Total'(001).\n",
            "lv_x = |a\\\\b\\{c\\}{ <ls_line>-name }{ 'Total'(001) }|.\n",
            &[
                "'a\\b{c}' && <ls_line>-name && 'Total' ( 001 ) → +|a\\\\b\\{c\\}{ <ls_line>-name +}{ 'Total' ( 001 ) +}|",
            ],
        );
        case(
            "lv_x = `first ` && lv_a\n  && `second ` && lv_b.\n",
            "lv_x = |first { lv_a }second {\n  lv_b }|.\n",
            &["`first ` && lv_a && `second ` && lv_b → +|first { lv_a +}second { lv_b +}|"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("lv_x = lv_a && lv_b.\n");
        none("lv_x = 'x' && lo_obj->get( ).\n");
        none("lv_x = <ls_a>-x && ':' && <ls_b>-y.\n");
        none("lv_x = 'a' & 'b' && lv_c.\n");
        none("lv_x = `abc` && `def`.\n");
        none("SELECT carrid && '_' && carrname AS name FROM scarr INTO TABLE @DATA(lt_names).\n");
    }

    #[test]
    fn the_excluded_forms() {
        // a pragma, a statement that is no expression statement
        none("##NEEDED lv_x = 'a' && lv_b.\n");
        none("DATA lv_x TYPE string VALUE 'a' && lv_b.\n");
        none("DELETE lt WHERE a = 'x' && lv_b.\n");
        none("MODIFY lt FROM ls WHERE a = 'x' && lv_b.\n");
        none("my_macro lv_x = 'a' && lv_b.\n");
        none("lv_x = 'a' && lv_b, lv_y = 1.\n");
        none("lv_x: = 'a' && lv_b.\n");
        // a call, a table expression, a constructor expression
        none("lv_x = 'a' && lv_b && lo->get( ).\n");
        none("lv_x = 'a' && lt[ 1 ]-x.\n");
        none("lv_x = 'a' && COND #( WHEN a = 1 THEN 'x' ELSE 'y' ).\n");
        none("lv_x = 'a' && lv_b && VALUE #( ).\n");
        // the operator words by their text alone, in any letter case
        none("lv_x = 'a' && value-x.\n");
        none("lv_x = 'a' && REF->x.\n");
        none("lv_x = value && 'a'.\n");
        none("lv_x = 'a' && conv.\n");
        // an embedded expression that is no data object
        none("lv_x = 'a' && |{ lv_a WIDTH = 5 }|.\n");
        none("lv_x = 'a' && |{ get( ) }|.\n");
        none("lv_x = 'a' && |{ lv_a && 'b' }|.\n");
        // a literal with a tab
        none("lv_x = 'a\tb' && lv_b.\n");
        // data objects that do not commute
        none("lv_x = lv_date+0(4) && '-' && lv_date+4(2).\n");
        none("lv_x = lr_a->x && '-' && lr_b->y.\n");
        // a longer chain with another operand at its end or start
        none("lv_x = 'a' && lv_b && lo->get( ) && 'c'.\n");
        none("lv_x = lo->get( ) && 'a' && lv_b.\n");
    }

    #[test]
    fn the_statements_in_scope() {
        for (before, after) in [
            (
                "IF lv_a && 'x' = lv_b.\nENDIF.\n",
                "IF |{ lv_a }x| = lv_b.\nENDIF.\n",
            ),
            ("CHECK lv_a && 'x' = lv_b.\n", "CHECK |{ lv_a }x| = lv_b.\n"),
            ("APPEND lv_a && 'x' TO lt.\n", "APPEND |{ lv_a }x| TO lt.\n"),
            ("WRITE lv_a && 'x'.\n", "WRITE |{ lv_a }x|.\n"),
            ("RETURN lv_a && 'x'.\n", "RETURN |{ lv_a }x|.\n"),
            (
                "lo->m( iv = lv_a && 'x' ).\n",
                "lo->m( iv = |{ lv_a }x| ).\n",
            ),
            (
                "INSERT lv_a && 'x' INTO TABLE lt.\n",
                "INSERT |{ lv_a }x| INTO TABLE lt.\n",
            ),
            (
                "MESSAGE lv_a && 'x' TYPE 'I'.\n",
                "MESSAGE |{ lv_a }x| TYPE 'I'.\n",
            ),
        ] {
            testing::registered("ABAP-FIX-020", before, after);
        }
        none("INSERT lv_a && 'x' INTO lt INDEX 1.\n");
        none("SELECT SINGLE a FROM t WHERE b = lv_a && 'x' INTO @DATA(lv).\n");
    }

    #[test]
    fn chains_inside_a_template_and_next_to_the_literal_operator() {
        none("lv_x = |{ lv_a }| && |{ lv_b && 'x' }|.\n");
        case(
            "lv_x = |a{ lv_b }c| && lv_d.\n",
            "lv_x = |a{ lv_b }c{ lv_d }|.\n",
            &["|a{ lv_b }c| && lv_d → +|a{ lv_b +}c{ lv_d +}|"],
        );
        case(
            "lv_x = lv_a && 'x' && lv_c.\n",
            "lv_x = |{ lv_a }x{ lv_c }|.\n",
            &["lv_a && 'x' && lv_c → +|{ lv_a +}x{ lv_c +}|"],
        );
        none("lv_x = lv_a && 'x' & 'y'.\n");
        none("lv_x = 'y' & lv_a && 'x'.\n");
    }

    #[test]
    fn runs_and_control_characters() {
        // templates of control characters keep their neighbours apart
        case(
            "lv_x = lv_a && |\\n| && lv_b.\n",
            "lv_x = |{ lv_a }\\n{ lv_b }|.\n",
            &["lv_a && |\\n| && lv_b → +|{ lv_a +}\\n{ lv_b +}|"],
        );
        // the neighbour of a template of control characters is a text
        case(
            "lv_x = lv_a && |\\n| && 'b' && lv_c.\n",
            "lv_x = |{ lv_a }\\n| && |b{ lv_c }|.\n",
            &[
                "lv_a && |\\n| → +|{ lv_a +}\\n|",
                "'b' && lv_c → +|b{ lv_c +}|",
            ],
        );
        none("lv_x = 'a' && |\\n| && 'b'.\n");
        case(
            "lv_x = lv_a && 'x' && |\\n\\t| && lv_b && 'y'.\n",
            "lv_x = |{ lv_a }x| && |\\n\\t{ lv_b }y|.\n",
            &[
                "lv_a && 'x' → +|{ lv_a +}x|",
                "|\\n\\t| && lv_b && 'y' → +|\\n\\t{ lv_b +}y|",
            ],
        );
        // a blank text is no control-only text
        case(
            "lv_x = lv_a && ` ` && lv_b.\n",
            "lv_x = |{ lv_a } { lv_b }|.\n",
            &["lv_a && ` ` && lv_b → +|{ lv_a +} { lv_b +}|"],
        );
        // escapes of a literal are no control characters
        case(
            "lv_x = lv_a && '\\n'.\n",
            "lv_x = |{ lv_a }\\\\n|.\n",
            &["lv_a && '\\n' → +|{ lv_a +}\\\\n|"],
        );
    }

    #[test]
    fn the_text_of_a_literal() {
        case(
            "lv_x = lv_a && 'it''s'.\n",
            "lv_x = |{ lv_a }it's|.\n",
            &["lv_a && 'it''s' → +|{ lv_a +}it's|"],
        );
        case(
            "lv_x = lv_a && `a``b`.\n",
            "lv_x = |{ lv_a }a`b|.\n",
            &["lv_a && `a``b` → +|{ lv_a +}a`b|"],
        );
        // trailing blanks of a character literal go, those of a string stay
        case(
            "lv_x = lv_a && 'b   '.\n",
            "lv_x = |{ lv_a }b|.\n",
            &["lv_a && 'b   ' → +|{ lv_a +}b|"],
        );
        case(
            "lv_x = lv_a && `b   `.\n",
            "lv_x = |{ lv_a }b   |.\n",
            &["lv_a && `b   ` → +|{ lv_a +}b   |"],
        );
        case(
            "lv_x = lv_a && ' '.\n",
            "lv_x = |{ lv_a }|.\n",
            &["lv_a && ' ' → +|{ lv_a +}|"],
        );
        case(
            "lv_x = lv_a && '|{}\\'.\n",
            "lv_x = |{ lv_a }\\|\\{\\}\\\\|.\n",
            &["lv_a && '|{}\\' → +|{ lv_a +}\\|\\{\\}\\\\|"],
        );
    }

    #[test]
    fn comments() {
        // a comment that leads the first or trails the last text of a run
        case(
            "\" the key\nlv_x = lv_a && `a`. \" end\n",
            "\" the key\nlv_x = |{ lv_a }a|. \" end\n",
            &["lv_a && `a` → +|{ lv_a +}a|"],
        );
        case(
            "lv_x = \" first\n  `a` && lv_b.\n",
            "lv_x = \" first\n  |a{ lv_b }|.\n",
            &["`a` && lv_b → +|a{ lv_b +}|"],
        );
        // inside a run, on a data object at its start or end
        none("lv_x = lv_a \" c\n  && 'x'.\n");
        none("lv_x = lv_a && \" c\n  'x'.\n");
        none("lv_x =\n* c\n  lv_a && 'x'.\n");
        none("lv_x = 'x' && lv_a \" c\n.\n");
    }

    #[test]
    fn the_length_of_a_template() {
        let long = "x".repeat(110);
        case(
            &format!("lv_x = lv_a && '{long}'.\n"),
            &format!("lv_x = |{{ lv_a }}{long}|.\n"),
            &[&format!("lv_a && '{long}' → +|{{ lv_a +}}{long}|")],
        );
        let longer = "x".repeat(111);
        none(&format!("lv_x = lv_a && '{longer}'.\n"));
        // the whole chain stays when one template is too long
        none(&format!(
            "lv_x = lv_a && 'x' && |\\n| && lv_b && '{longer}'.\n"
        ));
    }

    #[test]
    fn interaction_with_the_other_rules() {
        testing::together(
            &["ABAP-FIX-001", "ABAP-FIX-020"],
            None,
            "IF lv_a && 'x' EQ lv_b.\nENDIF.\n",
            "IF |{ lv_a }x| = lv_b.\nENDIF.\n",
        );
        // a second pass joins nothing more
        testing::together(
            &["ABAP-FIX-020"],
            None,
            "lv_x = lv_a && 'x'.\n",
            "lv_x = |{ lv_a }x|.\n",
        );
    }
}
