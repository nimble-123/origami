//! The keys of ABAP-FIX-018 and ABAP-FIX-019 ("Differences from ABAP Cleaner
//! 1.29.2" in docs/REWRITES.md), for `fix-compare`.
//!
//! As in the sibling modules, each key tests its own condition on the
//! statement as written (`i`), on origami's output (`o`) and on ABAP
//! Cleaner's (`c`); the conditions of the two rules are read anew from the
//! tokens, the rules are not called. Where several conditions fail in one
//! statement, the key of the first in the order of the conditions gets it.

use super::p2::{File, lead, same, strings, tail_start};
use super::p3::{is_constant, is_data_object, list};
use super::*;

/// The largest value of type `i`.
const MAX_I: u64 = 2_147_483_647;

/// The lead words of the statements that declare a name (condition 9 of
/// ABAP-FIX-018).
const DECLARING: &[&str] = &[
    "DATA",
    "CLASS-DATA",
    "CONSTANTS",
    "STATICS",
    "TYPES",
    "RANGES",
    "TABLES",
    "NODES",
    "PARAMETERS",
    "SELECT-OPTIONS",
    "ALIASES",
    "METHODS",
    "CLASS-METHODS",
    "EVENTS",
    "CLASS-EVENTS",
    "FORM",
];

/// A call `cl_abap_unit_assert=>assert_equals( [EXPORTING] p1 = a1 … )` as
/// the whole statement (conditions 1 to 3).
struct Call {
    exporting: bool,
    /// The names and the values of the parameters.
    params: Vec<(usize, Range<usize>)>,
}

impl Call {
    fn param(&self, s: &Stmt, name: &str) -> Option<&(usize, Range<usize>)> {
        self.params.iter().find(|p| bare(s.t(p.0)) == name)
    }
}

/// A parameter name without the `!` in front of it.
fn bare(t: &str) -> &str {
    t.strip_prefix('!').unwrap_or(t)
}

fn call(i: &Stmt) -> Option<Call> {
    if i.has(COLON) || i.has(COMMA) || i.n() < 6 || i.kind(0) != WORD {
        return None;
    }
    let open = 3;
    let tail = tail_start(i);
    if i.t(0) != "CL_ABAP_UNIT_ASSERT"
        || i.kind(1) != SELECTOR
        || i.t(1) != "=>"
        || !i.glued(1)
        || i.kind(2) != WORD
        || i.t(2) != "ASSERT_EQUALS"
        || !i.glued(2)
        || i.kind(open) != LPAREN
        || !i.glued(open)
        || open + 1 >= tail
        || i.close_of(open) != Some(tail - 1)
    {
        return None;
    }
    let exporting = i.free_is(open + 1, "EXPORTING");
    let first = open + 1 + usize::from(exporting);
    let params = list(i, first..tail - 1)?;
    if i.at_depth_0(first..tail - 1).into_iter().any(|k| {
        [
            "EXPORTING",
            "IMPORTING",
            "CHANGING",
            "RECEIVING",
            "EXCEPTIONS",
        ]
        .iter()
        .any(|w| i.free_is(k, w))
    }) {
        return None;
    }
    let mut names: Vec<&str> = params.iter().map(|p| bare(i.t(p.0))).collect();
    names.sort_unstable();
    if names.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    Some(Call { exporting, params })
}

/// Condition 4: a name outside `exp`, `act`, `msg`, `level` and `quit`, or
/// no `exp` or no `act`.
fn other_parameter(i: &Stmt, call: &Call) -> bool {
    call.params
        .iter()
        .any(|p| !matches!(bare(i.t(p.0)), "EXP" | "ACT" | "MSG" | "LEVEL" | "QUIT"))
}

/// Whether the statement's output is a call of `method` and nothing else
/// than the tokens of the input but for the method and the removed ones.
fn writes(s: &Stmt, method: &str) -> bool {
    s.n() > 3 && s.t(0) == "CL_ABAP_UNIT_ASSERT" && s.t(1) == "=>" && s.t(2) == method
}

/// Condition 7 of ABAP-FIX-018, condition 8 of ABAP-FIX-019: a comment leads
/// or trails a token that the edit removes, M included.
fn comment_on(i: &Stmt, removed: &[usize]) -> bool {
    std::iter::once(2)
        .chain(removed.iter().copied())
        .any(|k| i.leading[k] || i.trailing[k])
}

/// Condition 8 of ABAP-FIX-018, condition 9 of ABAP-FIX-019: a statement of
/// the file starts with `CLASS` and `cl_abap_unit_assert`; pragmas and one
/// colon in between are skipped.
fn local_class(f: &File) -> bool {
    f.stmts.iter().any(|s| {
        let mut words = (0..s.n()).filter(|&k| s.kind(k) != PRAGMA);
        let Some(class) = words.next() else {
            return false;
        };
        if s.kind(class) != WORD || s.t(class) != "CLASS" {
            return false;
        }
        let mut name = words.next();
        if name.is_some_and(|k| s.kind(k) == COLON) {
            name = words.next();
        }
        name.is_some_and(|k| s.kind(k) == WORD && s.t(k) == "CL_ABAP_UNIT_ASSERT")
    })
}

/// Condition 9 of ABAP-FIX-018: a statement of the file declares `abap_true`
/// or `abap_false`, or the file holds a `DEFINE` statement.
fn abap_constant(f: &File) -> bool {
    f.stmts.iter().any(|s| {
        let lead = lead(s).map(|l| l.1);
        if lead == Some("DEFINE") {
            return true;
        }
        let declaring = lead.is_some_and(|l| DECLARING.contains(&l));
        (0..s.n()).any(|k| {
            if s.kind(k) != WORD || !matches!(bare(s.t(k)), "ABAP_TRUE" | "ABAP_FALSE") {
                return false;
            }
            let inline = k >= 2
                && s.kind(k - 2) == WORD
                && matches!(s.t(k - 2), "DATA" | "FINAL")
                && s.kind(k - 1) == LPAREN
                && s.glued(k - 1)
                && s.glued(k)
                && k + 1 < s.n()
                && s.kind(k + 1) == RPAREN
                && s.glued(k + 1);
            let after_value =
                k > 0 && s.kind(k - 1) == WORD && matches!(s.t(k - 1), "VALUE" | "DEFAULT");
            inline || (declaring && !after_value)
        })
    })
}

pub(super) fn classify_018(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let Some(call) = call(i) else {
        return UNEXPLAINED;
    };
    let (Some(exp), Some(act)) = (call.param(i, "EXP"), call.param(i, "ACT")) else {
        return UNEXPLAINED;
    };
    // ABAP Cleaner rewrote a call that origami left
    let value = &exp.1;
    if value.len() != 1 || !matches!(i.t(value.start), "ABAP_TRUE" | "ABAP_FALSE") {
        return UNEXPLAINED;
    }
    let new = if i.t(value.start) == "ABAP_TRUE" {
        "ASSERT_TRUE"
    } else {
        "ASSERT_FALSE"
    };
    if o.plain() != i.plain() || !writes(c, new) {
        return UNEXPLAINED;
    }
    // 4: `parameter`
    if other_parameter(i, &call) {
        return "parameter";
    }
    // 6: the value of `act`
    let v = &act.1;
    if !is_data_object(i, v) {
        return "act-expression";
    }
    if !is_name(i, v.start) {
        return "act-literal";
    }
    let head = i.t(v.start);
    if head.starts_with('<')
        || v.clone().any(|k| {
            (i.kind(k) == SELECTOR
                && i.t(k) == "->"
                && k + 1 < v.end
                && i.t(k + 1).starts_with('*'))
                || (i.kind(k) == WORD && i.t(k).contains('+'))
        })
        || i.kind(v.end - 1) == RPAREN
    {
        return "act-generic";
    }
    if matches!(head.split(['-', '+']).next(), Some("SY" | "SYST")) {
        return "act-system-field";
    }
    // 7: `comment`
    let mut removed: Vec<usize> = (exp.0..value.end).collect();
    if call.params.len() == 2 && !call.exporting {
        removed.extend(act.0..v.start);
    }
    if comment_on(i, &removed) {
        return "comment";
    }
    // 8, 9
    if local_class(f) {
        return "local-class";
    }
    if abap_constant(f) {
        return "abap-constant";
    }
    UNEXPLAINED
}

pub(super) fn classify_019(i: &Stmt, o: &Stmt, c: &Stmt, f: &File) -> &'static str {
    let Some(call) = call(i) else {
        return UNEXPLAINED;
    };
    let (Some(exp), Some(act)) = (call.param(i, "EXP"), call.param(i, "ACT")) else {
        return UNEXPLAINED;
    };
    if act.1.len() != 1 || i.t(act.1.start) != "SY-SUBRC" {
        return UNEXPLAINED;
    }
    let number = exp.1.len() == 1
        && i.kind(exp.1.start) == WORD
        && i.t(exp.1.start).bytes().all(|b| b.is_ascii_digit())
        && i.t(exp.1.start)
            .trim_start_matches('0')
            .parse::<u64>()
            .map_or(i.t(exp.1.start).trim_start_matches('0').is_empty(), |n| {
                n <= MAX_I
            });
    let zero = number && i.t(exp.1.start) == "0";
    // `exporting`: both rewrote the call, ABAP Cleaner left an `EXPORTING`
    // without a parameter
    if call.exporting && zero && call.params.len() == 2 && writes(o, "ASSERT_SUBRC") {
        let mut with = strings(o, 0..o.n());
        with.insert(4, "EXPORTING".to_string());
        if writes(c, "ASSERT_SUBRC") && same(c.plain(), &with) {
            return "exporting";
        }
        return UNEXPLAINED;
    }
    if o.plain() != i.plain() || !writes(c, "ASSERT_SUBRC") {
        return UNEXPLAINED;
    }
    // 4: `parameter`
    if other_parameter(i, &call) {
        return "parameter";
    }
    // 6: `exp-not-number`
    if !number {
        return "exp-not-number";
    }
    // 7: `side-effect`
    for name in ["MSG", "LEVEL", "QUIT"] {
        if let Some(p) = call.param(i, name)
            && !(is_constant(i, &p.1) || is_data_object(i, &p.1))
        {
            return "side-effect";
        }
    }
    // 8: `comment`
    let mut removed: Vec<usize> = (act.0..act.1.end).collect();
    if zero {
        removed.extend(exp.0..exp.1.end);
    }
    if call.exporting && call.params.len() - 1 - usize::from(zero) == 0 {
        removed.push(3 + 1);
    }
    if comment_on(i, &removed) {
        return "comment";
    }
    // 9
    if local_class(f) {
        return "local-class";
    }
    UNEXPLAINED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fix_classify::p2::Ctx;
    use crate::fix_compare::statements;

    /// The key of the statement `k` of the file `src` that origami left as
    /// it is (`o` is `src`'s) and ABAP Cleaner rewrote to `c`.
    fn key(id: &str, src: &str, k: usize, o: Option<&str>, c: &str) -> &'static str {
        let stmts = statements(src).expect("a source that parses");
        // `k` counts from the end: the call is the last statement
        let k = stmts.len() - 1 - k;
        let ctx = Ctx::new(src, &stmts).expect("a structure");
        let file = File {
            stmts: &stmts,
            k,
            ctx: &ctx,
            origami: &[],
            cleaner: &[],
        };
        let c = Stmt::merge(&statements(c).expect("a source that parses"));
        let o = match o {
            Some(o) => Stmt::merge(&statements(o).expect("a source that parses")),
            None => stmts[k].clone(),
        };
        match id {
            "ABAP-FIX-018" => classify_018(&stmts[k], &o, &c, &file),
            _ => classify_019(&stmts[k], &o, &c, &file),
        }
    }

    fn k18(call: &str, c: &str) -> &'static str {
        key("ABAP-FIX-018", call, 0, None, c)
    }

    fn k19(call: &str, c: &str) -> &'static str {
        key("ABAP-FIX-019", call, 0, None, c)
    }

    #[test]
    fn keys_of_abap_fix_018() {
        let t = "cl_abap_unit_assert=>assert_true( lv ).";
        let call = |act: &str| {
            format!("cl_abap_unit_assert=>assert_equals( exp = abap_true act = {act} ).")
        };
        assert_eq!(
            k18(
                &call("lo->is_valid( )"),
                "cl_abap_unit_assert=>assert_true( lo->is_valid( ) )."
            ),
            "act-expression"
        );
        assert_eq!(
            k18(
                &call("lt_t[ 1 ]-f"),
                "cl_abap_unit_assert=>assert_true( lt_t[ 1 ]-f )."
            ),
            "act-expression"
        );
        assert_eq!(
            k18(&call("<lv>"), "cl_abap_unit_assert=>assert_true( <lv> )."),
            "act-generic"
        );
        assert_eq!(
            k18(&call("lr->*"), "cl_abap_unit_assert=>assert_true( lr->* )."),
            "act-generic"
        );
        assert_eq!(
            k18(
                &call("lv+1(1)"),
                "cl_abap_unit_assert=>assert_true( lv+1(1) )."
            ),
            "act-generic"
        );
        assert_eq!(
            k18(&call("lv(1)"), "cl_abap_unit_assert=>assert_true( lv(1) )."),
            "act-generic"
        );
        assert_eq!(
            k18(&call("'X'"), "cl_abap_unit_assert=>assert_true( 'X' )."),
            "act-literal"
        );
        assert_eq!(
            k18(
                &call("sy-batch"),
                "cl_abap_unit_assert=>assert_true( sy-batch )."
            ),
            "act-system-field"
        );
        // origami would have rewritten this one
        assert_eq!(k18(&call("lv"), t), UNEXPLAINED);
        assert_eq!(
            k18(
                "cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv tol = 1 ).",
                "cl_abap_unit_assert=>assert_true( act = lv tol = 1 )."
            ),
            "parameter"
        );
        assert_eq!(
            k18(
                "cl_abap_unit_assert=>assert_equals( exp = abap_false act = lv ).",
                "cl_abap_unit_assert=>assert_true( lv )."
            ),
            UNEXPLAINED
        );
        // comments on removed tokens
        assert_eq!(
            k18(
                "cl_abap_unit_assert=>assert_equals(\n* c\n  exp = abap_true act = lv ).",
                "cl_abap_unit_assert=>assert_true( lv )."
            ),
            "comment"
        );
        assert_eq!(
            k18(
                "cl_abap_unit_assert=>assert_equals( exp = abap_true \" c\n  act = lv ).",
                "cl_abap_unit_assert=>assert_true( lv )."
            ),
            "comment"
        );
        // a comment on a token that stays is no difference of this kind
        assert_eq!(
            k18(
                "cl_abap_unit_assert=>assert_equals( act = lv \" c\n  exp = abap_true ).",
                "cl_abap_unit_assert=>assert_true( lv )."
            ),
            UNEXPLAINED
        );
    }

    #[test]
    fn the_file_keys_of_abap_fix_018() {
        let call = "cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv ).";
        let c = "cl_abap_unit_assert=>assert_true( lv ).";
        let with = |before: &str| format!("{before}\n{call}");
        let at = |before: &str| key("ABAP-FIX-018", &with(before), 0, None, c);
        assert_eq!(
            at("CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS."),
            "local-class"
        );
        assert_eq!(
            at("CLASS: cl_abap_unit_assert DEFINITION DEFERRED."),
            "local-class"
        );
        assert_eq!(at("CONSTANTS abap_true TYPE c VALUE '-'."), "abap-constant");
        assert_eq!(
            at("DATA: BEGIN OF abap_false, a TYPE i, END OF abap_false."),
            "abap-constant"
        );
        assert_eq!(at("DATA(abap_true) = 1."), "abap-constant");
        assert_eq!(
            at("DEFINE m.\n  WRITE &1.\nEND-OF-DEFINITION."),
            "abap-constant"
        );
        // a use is no declaration
        assert_eq!(at("DATA lv TYPE abap_bool VALUE abap_true."), UNEXPLAINED);
        assert_eq!(
            at("METHODS m IMPORTING iv TYPE abap_bool DEFAULT abap_false."),
            UNEXPLAINED
        );
    }

    #[test]
    fn keys_of_abap_fix_019() {
        let call = |rest: &str| format!("cl_abap_unit_assert=>assert_equals( {rest} ).");
        let sub = |rest: &str| format!("cl_abap_unit_assert=>assert_subrc( {rest} ).");
        assert_eq!(
            k19(&call("act = sy-subrc exp = lc_rc"), &sub("exp = lc_rc")),
            "exp-not-number"
        );
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = sy-subrc"),
                &sub("exp = sy-subrc")
            ),
            "exp-not-number"
        );
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = 3000000000"),
                &sub("exp = 3000000000")
            ),
            "exp-not-number"
        );
        assert_eq!(
            k19(&call("act = sy-subrc exp = -4"), &sub("exp = -4")),
            "exp-not-number"
        );
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = 2147483647"),
                &sub("exp = 2147483647")
            ),
            UNEXPLAINED
        );
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = 0 msg = get_text( )"),
                &sub("msg = get_text( )")
            ),
            "side-effect"
        );
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = 0 level = lo->l( )"),
                &sub("level = lo->l( )")
            ),
            "side-effect"
        );
        assert_eq!(
            k19(&call("act = sy-subrc exp = 0 tol = 1"), &sub("tol = 1")),
            "parameter"
        );
        assert_eq!(
            k19(&call("act = sy-subrc exp = 0 symsg = x"), &sub("symsg = x")),
            "parameter"
        );
        assert_eq!(
            k19(
                "cl_abap_unit_assert=>assert_equals(\n* c\n  act = sy-subrc exp = 0 ).",
                "cl_abap_unit_assert=>assert_subrc( )."
            ),
            "comment"
        );
        // a comment on a token that stays
        assert_eq!(
            k19(
                "cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 \" c\n  ).",
                "cl_abap_unit_assert=>assert_subrc( exp = 4 )."
            ),
            UNEXPLAINED
        );
        // origami would have rewritten this one
        assert_eq!(
            k19(
                &call("act = sy-subrc exp = 0"),
                "cl_abap_unit_assert=>assert_subrc( )."
            ),
            UNEXPLAINED
        );
        // `exporting`: both rewrote, ABAP Cleaner kept an EXPORTING
        let i = call("EXPORTING act = sy-subrc exp = 0");
        assert_eq!(
            key(
                "ABAP-FIX-019",
                &i,
                0,
                Some("cl_abap_unit_assert=>assert_subrc( )."),
                "cl_abap_unit_assert=>assert_subrc( EXPORTING )."
            ),
            "exporting"
        );
        // a local class
        let src = format!(
            "CLASS cl_abap_unit_assert DEFINITION.\nENDCLASS.\n{}",
            call("act = sy-subrc exp = 4")
        );
        assert_eq!(
            key("ABAP-FIX-019", &src, 0, None, &sub("exp = 4")),
            "local-class"
        );
    }
}
