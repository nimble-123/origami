//! The F.3 checks of ABAP-FIX-006, 010, 011 and 012 against
//! docs/REWRITES.md, through the real pipeline (see `checks.rs`): each must
//! accept every rewrite of the specification and reject every excluded
//! form, wrong report and wrong result (W005, statement unchanged).

mod common;

use common::{
    Plan, accepted, edit, find, ix, kept, new, rejected, rejected_by, rejected_for, run, run_at,
};
use origami_abap::kinds::{LPAREN, PRAGMA, SELECTOR};
use origami_fix::{Edit, Item, Rewritten, Step};
use origami_syntax::Code;

fn text(step: &Step, i: usize) -> String {
    step.token_text(ix(i)).to_ascii_uppercase()
}

fn glued(step: &Step, i: usize) -> bool {
    step.tokens()[i].glued
}

/// The first token of the pragmas in front of the period at `period`.
fn tail(step: &Step, period: usize) -> usize {
    (0..period)
        .rev()
        .take_while(|&k| step.tokens()[k].kind == PRAGMA)
        .last()
        .unwrap_or(period)
}

/// The statements whose first token is `word`, as (first, period).
fn starting(step: &Step, word: &str) -> Vec<(usize, usize)> {
    step.statements
        .iter()
        .filter(|r| text(step, r.start) == word)
        .map(|r| (r.start, r.end - 1))
        .collect()
}

/// W005 by any invariant, and nothing rewritten: for wrong results that
/// the generic checks already catch.
fn rejected_any(r: &Rewritten) {
    assert_eq!(r.text, None, "rewritten although rejected");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, Code::W005);
}

/// `body` as the statements of a method.
fn method(body: &str) -> String {
    format!("METHOD m.\n{body}ENDMETHOD.\n")
}

// ---- ABAP-FIX-006 -------------------------------------------------------------

const R6: &str = "ABAP-FIX-006";

/// In every statement with a `=` or `?=`: the first of them, the copy and
/// the first unglued `+`, `-`, `*`, `/` or `&&` after it, replaced by
/// `op=`.
fn calc(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter_map(|r| {
            let e = r
                .clone()
                .find(|&k| matches!(text(step, k).as_str(), "=" | "?="))?;
            let o = (e + 1..r.end).find(|&k| {
                !glued(step, k) && matches!(text(step, k).as_str(), "+" | "-" | "*" | "/" | "&&")
            })?;
            let op = step.token_text(ix(o));
            Some(edit(R6, e, e..o + 1, vec![new(&format!("{op}="), false)]))
        })
        .collect()
}

#[test]
fn fix_006_examples_pass_from_7_54() {
    let cases = [
        (
            "lv_length = lv_length - lo_typedesc->length.\n",
            "lv_length -= lo_typedesc->length.\n",
        ),
        (
            "<ls_line>-x = <ls_line>-x / zcl_c=>factor.\n",
            "<ls_line>-x /= zcl_c=>factor.\n",
        ),
        ("lv_date+4(2) = lv_date+4(2) - 1.\n", "lv_date+4(2) -= 1.\n"),
        (
            "date_to = date_to - date_to+6(2).\n",
            "date_to -= date_to+6(2).\n",
        ),
        (
            "lv_count = lv_count + lines( lt_tab ) * 2.\n",
            "lv_count += lines( lt_tab ) * 2.\n",
        ),
        (
            "rv_time = rv_time - iv_days * lc_seconds_per_day.\n",
            "rv_time -= iv_days * lc_seconds_per_day.\n",
        ),
        (
            "lv_value = lv_value * lv_base ** 2.\n",
            "lv_value *= lv_base ** 2.\n",
        ),
        (
            "lv_offset = lv_offset + ( lv_len - 1 ).\n",
            "lv_offset += ( lv_len - 1 ).\n",
        ),
        ("lv_x = lv_x - -1.\n", "lv_x -= -1.\n"),
        (
            "lv_total = lv_total + 1 ##NEEDED.\n",
            "lv_total += 1 ##NEEDED.\n",
        ),
        (
            "lv_sum = lv_sum \" running total\n          + lv_item.\n",
            "lv_sum \" running total\n+= lv_item.\n",
        ),
        // The precedence table and "Same in both".
        ("a = a + b * c.\n", "a += b * c.\n"),
        ("a = a - b MOD c.\n", "a -= b MOD c.\n"),
        ("a = a * b ** c ** d.\n", "a *= b ** c ** d.\n"),
        ("a = a - ( b - c ).\n", "a -= ( b - c ).\n"),
        ("A = a + 1.\n", "A += 1.\n"),
        ("group = group + 1.\n", "group += 1.\n"),
        ("lr_ref->* = lr_ref->* + 1.\n", "lr_ref->* += 1.\n"),
        ("x(*) = x(*) + 1.\n", "x(*) += 1.\n"),
        ("a = a + 'Total'(001).\n", "a += 'Total'(001).\n"),
        ("a = a + '#'.\n", "a += '#'.\n"),
        ("a = a + 1. b = b * 2.\n", "a += 1. b *= 2.\n"),
    ];
    for release in ["7.54", "7.58", "8.16"] {
        for (src, expected) in cases {
            accepted(&run_at(R6, src, Some(release), calc), expected);
        }
    }
}

#[test]
fn fix_006_rejects_below_7_54_and_without_a_release() {
    for release in [None, Some("7.53"), Some("7.40")] {
        rejected(&run_at(R6, "a = a + 1.\n", release, calc), R6);
    }
}

#[test]
fn fix_006_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        "a = a + b - c.\n",
        "a = a * b / c.\n",
        "a = a + - b.\n",
        "a = a + COND #( WHEN b = 1 THEN 2 ELSE 3 ).\n",
        "a = a + lo->get( ).\n",
        "a = a * ( -1 ).\n",
        "len = len - offset.\n",
        "a = b + a.\n",
        "lt_tab[ 1 ]-x = lt_tab[ 1 ]-x + 1.\n",
        "a = a && b.\n",
        // The precedence table's "no", and the additive rest.
        "a = a - b - c.\n",
        "a = a + b + c.\n",
        "a = a * b + c.\n",
        "a = a / b * c.\n",
        "a = a * b DIV c.\n",
        // `#` anywhere in R.
        "a = a + b * CONV #( c ).\n",
        // One call, function, table expression or constructor expression;
        // one operand in brackets.
        "a = a + lines( lt_tab ).\n",
        "a = a + lt_tab[ 1 ].\n",
        "a = a + CONV i( b ).\n",
        "a = a * ( ( b + c ) ).\n",
        // The target: a call, an inline declaration, `?=`, a number.
        "lo->get( )->x = lo->get( )->x + 1.\n",
        "DATA(a) = a + 1.\n",
        "a ?= a + 1.\n",
        "1 = 1 + 1.\n",
        // Condition 4.
        "a = b * a.\n",
        "a = - a * b.\n",
        "a = ab + 1.\n",
        "lo->x = lo->y + 1.\n",
        // Pragmas between the target and the operator, or in front.
        "a ##P = a + 1.\n",
        "##P a = a + 1.\n",
        // Chains.
        "a = a +: 1, 2.\n",
        // R empty, or glued to the operator.
        "a = a + ##P.\n",
        "a = a +( b + c ).\n",
    ];
    for src in cases {
        rejected(&run_at(R6, src, Some("7.58"), calc), R6);
    }
    // A pragma between `=` and the copy or between the copy and the
    // operator lies in every range the rule could report, and no sequence
    // keeps it next to a token it stood next to: the generic check rejects
    // it first (F.4); see the unit test in `abap_fix_006.rs` for the check.
    for src in ["a = ##P a + 1.\n", "a = a ##P + 1.\n"] {
        rejected_by(&run_at(R6, src, Some("7.58"), calc), R6, "F.4");
    }
}

#[test]
fn fix_006_rejects_wrong_reports_and_results() {
    let src = "lv_x = lv_x - 1 ##NEEDED.\n";
    let at = |s: &Step| (find(s, "=", 0), find(s, "-", 0));
    let cases: [Plan; 5] = [
        // The wrong operator.
        Box::new(move |s| {
            let (e, o) = at(s);
            vec![edit(R6, e, e..o + 1, vec![new("+=", false)])]
        }),
        // The operator without `=`.
        Box::new(move |s| {
            let (e, o) = at(s);
            vec![edit(R6, e, e..o + 1, vec![new("-", false)])]
        }),
        // A range too wide: the first token of R kept in it.
        Box::new(move |s| {
            let (e, o) = at(s);
            vec![edit(
                R6,
                e,
                e..o + 2,
                vec![new("-=", false), kept(o + 1, false)],
            )]
        }),
        // A range too narrow: the operator left.
        Box::new(move |s| {
            let (e, o) = at(s);
            vec![edit(R6, e, e..o, vec![new("-=", false)])]
        }),
        // The copy kept.
        Box::new(move |s| {
            let (e, o) = at(s);
            vec![edit(
                R6,
                e,
                e..o + 1,
                vec![kept(e + 1, false), new("-=", false)],
            )]
        }),
    ];
    for plan in cases {
        rejected(&run_at(R6, src, Some("7.54"), plan), R6);
    }
    // A glued `-=` merges with the target: the generic check rejects it.
    rejected_any(&run_at(R6, src, Some("7.54"), move |s| {
        let (e, o) = at(s);
        vec![edit(R6, e, e..o + 1, vec![new("-=", true)])]
    }));
}

// ---- ABAP-FIX-010 -------------------------------------------------------------

const R10: &str = "ABAP-FIX-010";

/// `CREATE OBJECT O [TYPE K] [EXPORTING P]` at `c` as `O = NEW K|#( P )`,
/// read from the words alone.
fn create_edit(step: &Step, c: usize, period: usize) -> Edit {
    let o = c + 2;
    let mut k = o + 1;
    let class = (text(step, k) == "TYPE").then(|| {
        k += 2;
        k - 1
    });
    let exporting = (text(step, k) == "EXPORTING").then_some(k);
    let z = tail(step, period);
    let mut with = vec![
        kept(o, glued(step, c)),
        new("=", false),
        new("NEW", false),
        class.map_or_else(|| new("#", false), |k| kept(k, false)),
        new("(", true),
    ];
    if let Some(e) = exporting {
        with.extend((e + 1..z).map(|i| kept(i, i != e + 1 && glued(step, i))));
    }
    with.push(new(")", false));
    let end = if exporting.is_some() {
        z
    } else {
        class.unwrap_or(o) + 1
    };
    edit(R10, c, c..end, with)
}

fn create(step: &Step) -> Vec<Edit> {
    starting(step, "CREATE")
        .into_iter()
        .map(|(c, p)| create_edit(step, c, p))
        .collect()
}

#[test]
fn fix_010_examples_pass_from_7_40() {
    let cases = [
        (
            "DATA lo_reader TYPE REF TO lcl_reader.\nCREATE OBJECT lo_reader.\n",
            "DATA lo_reader TYPE REF TO lcl_reader.\nlo_reader = NEW #( ).\n",
        ),
        (
            "DATA lo_writer TYPE REF TO lcl_file_writer.\n\
             CREATE OBJECT lo_writer TYPE lcl_file_writer EXPORTING iv_path = lv_path iv_mode = 'A'.\n",
            "DATA lo_writer TYPE REF TO lcl_file_writer.\n\
             lo_writer = NEW lcl_file_writer( iv_path = lv_path iv_mode = 'A' ).\n",
        ),
        (
            "DATA lo_huffman TYPE REF TO lcl_huffman.\n\
             CREATE OBJECT lo_huffman EXPORTING it_lengths = lt_lengths ##NEEDED.\n",
            "DATA lo_huffman TYPE REF TO lcl_huffman.\n\
             lo_huffman = NEW #( it_lengths = lt_lengths ) ##NEEDED.\n",
        ),
        (
            "DATA lo TYPE REF TO lcl.\nCREATE OBJECT lo TYPE lcl_sub.\n",
            "DATA lo TYPE REF TO lcl.\nlo = NEW lcl_sub( ).\n",
        ),
        // A chain of declarations; other statements in front that do not
        // name the target; a static `ASSIGN`; a comment after the target;
        // a comment line in front of the statement; parameters over lines.
        (
            "DATA: lv_a TYPE i, lo_x TYPE REF TO lcl.\n\
             ASSIGN lv_a TO <fs>.\n\
             IF lv_a = 1.\nENDIF.\n\
             \" make it\n\
             CREATE OBJECT lo_x \" target\n  EXPORTING a = 1\n    b = lv_a.\n",
            "DATA: lv_a TYPE i, lo_x TYPE REF TO lcl.\n\
             ASSIGN lv_a TO <fs>.\n\
             IF lv_a = 1.\nENDIF.\n\
             \" make it\n\
             lo_x \" target\n= NEW #( a = 1\n    b = lv_a ).\n",
        ),
        // A dynamic component is no dynamic name: its `(` is glued.
        (
            "DATA lo_x TYPE REF TO lcl.\nASSIGN lo->(lv_name) TO <fs>.\nCREATE OBJECT lo_x.\n",
            "DATA lo_x TYPE REF TO lcl.\nASSIGN lo->(lv_name) TO <fs>.\nlo_x = NEW #( ).\n",
        ),
        // A target named like the start of another word.
        (
            "DATA lo_x TYPE REF TO lcl.\nCREATE OBJECT lo_x.\n",
            "DATA lo_x TYPE REF TO lcl.\nlo_x = NEW #( ).\n",
        ),
    ];
    for release in ["7.40", "7.58"] {
        for (body, expected) in cases {
            accepted(
                &run_at(R10, &method(body), Some(release), create),
                &method(expected),
            );
        }
    }
    // In a form and a function module; a macro body with `lo_xy` only.
    for (open, close) in [("FORM f.", "ENDFORM."), ("FUNCTION z_f.", "ENDFUNCTION.")] {
        let src = format!(
            "DEFINE mac.\n  CLEAR lo_xy.\nEND-OF-DEFINITION.\n{open}\nDATA lo_x TYPE REF TO lcl.\nCREATE OBJECT lo_x.\n{close}\n"
        );
        let expected = src.replace("CREATE OBJECT lo_x.", "lo_x = NEW #( ).");
        accepted(&run_at(R10, &src, Some("7.40"), create), &expected);
    }
}

#[test]
fn fix_010_rejects_what_the_specification_does_not_rewrite() {
    let decl = "DATA lo_x TYPE REF TO lcl.\n";
    let cases: Vec<(String, &str)> = vec![
        // The specification's "Not rewritten".
        ("CREATE OBJECT mo_log.\n".to_string(), "Pattern 6"),
        ("DATA lo_item TYPE REF TO lcl.\nLOOP AT lt_keys INTO lv_key.\n  CREATE OBJECT lo_item EXPORTING iv_key = lv_key.\nENDLOOP.\n".to_string(), "Pattern 7"),
        ("DATA lo_item TYPE REF TO lcl.\nIF lo_item IS INITIAL.\n  CREATE OBJECT lo_item.\nENDIF.\n".to_string(), "Pattern 8"),
        ("DATA lo_node TYPE REF TO lcl.\nCREATE OBJECT lo_node EXPORTING io_parent = lo_node.\n".to_string(), "Pattern 8"),
        (format!("{decl}CREATE OBJECT lo_x TYPE (lv_class).\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x EXCEPTIONS failed = 1.\n"), "Pattern 4"),
        // Other loops and `TRY`, also in its `CATCH`.
        (format!("{decl}DO 3 TIMES.\n  CREATE OBJECT lo_x.\nENDDO.\n"), "Pattern 7"),
        (format!("{decl}WHILE a = 1.\n  CREATE OBJECT lo_x.\nENDWHILE.\n"), "Pattern 7"),
        (format!("{decl}SELECT * FROM t INTO ls.\n  CREATE OBJECT lo_x.\nENDSELECT.\n"), "Pattern 7"),
        (format!("{decl}TRY.\n    CREATE OBJECT lo_x.\n  CATCH cx_root.\nENDTRY.\n"), "Pattern 7"),
        (format!("{decl}TRY.\n  CATCH cx_root.\n    CREATE OBJECT lo_x.\nENDTRY.\n"), "Pattern 7"),
        // Not a local variable: declared after, by `STATICS`, inside a
        // structure, at structure level 1, in a chain element that does not
        // start with it.
        ("CREATE OBJECT lo_x.\nDATA lo_x TYPE REF TO lcl.\n".to_string(), "Pattern 6"),
        ("STATICS lo_x TYPE REF TO lcl.\nCREATE OBJECT lo_x.\n".to_string(), "Pattern 6"),
        ("DATA: BEGIN OF ls, lo_x TYPE REF TO lcl, END OF ls.\nCREATE OBJECT lo_x.\n".to_string(), "Pattern 6"),
        ("DATA BEGIN OF ls.\nDATA lo_x TYPE REF TO lcl.\nDATA END OF ls.\nCREATE OBJECT lo_x.\n".to_string(), "Pattern 6"),
        ("DATA ##NEEDED lo_x TYPE REF TO lcl.\nCREATE OBJECT lo_x.\n".to_string(), "Pattern 6"),
        // Used before: in a statement, as a component, inline.
        (format!("{decl}CLEAR lo_x.\nCREATE OBJECT lo_x.\n"), "Pattern 8"),
        (format!("{decl}lv = lo_x->a.\nCREATE OBJECT lo_x.\n"), "Pattern 8"),
        (format!("{decl}GET REFERENCE OF lo_x INTO lr.\nCREATE OBJECT lo_x.\n"), "Pattern 8"),
        // The target passed in the parameters, as a component.
        (format!("{decl}CREATE OBJECT lo_x EXPORTING a = lo_x-b.\n"), "Pattern 8"),
        // With an offset and a length, or as the offset of another word.
        (format!("{decl}lv = lo_x+2(1).\nCREATE OBJECT lo_x.\n"), "Pattern 8"),
        (format!("{decl}lv = lv_s+lo_x.\nCREATE OBJECT lo_x.\n"), "Pattern 8"),
        (format!("{decl}CREATE OBJECT lo_x EXPORTING a = lo_x+2(1).\n"), "Pattern 8"),
        // A dynamic `ASSIGN` in front.
        (format!("{decl}ASSIGN (lv_name) TO <fs>.\nCREATE OBJECT lo_x.\n"), "Pattern 9"),
        // Additions `NEW` has not; a pragma in front of the parameters.
        (format!("{decl}CREATE OBJECT lo_x AREA HANDLE lo_h.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x TYPE lcl FOR TESTING.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x PARAMETER-TABLE lt_par.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x 'Excel.Application'.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x ##P EXPORTING a = 1.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x EXPORTING a = 1 EXCEPTIONS b = 2.\n"), "Pattern 4"),
        (format!("{decl}CREATE OBJECT lo_x EXPORTING 'a' = 1.\n"), "Pattern 4"),
        // A target that is a field symbol, a component or a selector.
        ("FIELD-SYMBOLS <lo_x> TYPE REF TO lcl.\nCREATE OBJECT <lo_x>.\n".to_string(), "Pattern 3"),
        (format!("{decl}CREATE OBJECT lo_x-ref.\n"), "Pattern 3"),
        (format!("{decl}CREATE OBJECT me->lo_x.\n"), "Pattern 3"),
        (format!("{decl}CREATE OBJECT lo_x+2.\n"), "Pattern 3"),
        // A pragma in front of `CREATE`.
        (format!("{decl}##P CREATE OBJECT lo_x.\n"), "Pattern 1"),
    ];
    for (body, pattern) in &cases {
        let src = method(body);
        let plan = |s: &Step| {
            starting(s, "CREATE")
                .into_iter()
                .map(|(c, p)| create_edit(s, c, p))
                .chain(
                    // `##P CREATE …`: the rule takes `CREATE` as C.
                    s.statements
                        .iter()
                        .filter(|r| s.tokens()[r.start].kind == PRAGMA)
                        .map(|r| {
                            let mut e = create_edit(s, r.start + 1, r.end - 1);
                            e.with[0] = kept(r.start + 3, false);
                            e
                        }),
                )
                .collect()
        };
        rejected_for(&run_at(R10, &src, Some("7.58"), plan), R10, pattern);
    }
    // Outside a procedure, and in another method than the declaration; a
    // macro body of the file names the target.
    let body = "DATA lo_x TYPE REF TO lcl.\nCREATE OBJECT lo_x.\n";
    for (src, pattern) in [
        (body.to_string(), "Pattern 6"),
        (
            format!(
                "{}{}",
                method("DATA lo_x TYPE REF TO lcl.\n"),
                method("CREATE OBJECT lo_x.\n")
            ),
            "Pattern 6",
        ),
        (
            format!(
                "DEFINE mac.\n  CLEAR lo_x.\nEND-OF-DEFINITION.\n{}",
                method(body)
            ),
            "Pattern 8",
        ),
        (
            format!(
                "{}DEFINE mac.\n  WRITE: / LO_X-a.\nEND-OF-DEFINITION.\n",
                method(body)
            ),
            "Pattern 8",
        ),
    ] {
        rejected_for(&run_at(R10, &src, Some("7.58"), create), R10, pattern);
    }
    // A chain of one.
    let src = method("DATA lo_a TYPE REF TO lcl.\nCREATE OBJECT: lo_a.\n");
    rejected_for(
        &run_at(R10, &src, Some("7.58"), |s| {
            let c = find(s, "CREATE", 0);
            let o = c + 3;
            vec![edit(
                R10,
                c,
                c..o + 1,
                vec![
                    kept(o, false),
                    new("=", false),
                    new("NEW", false),
                    new("#", false),
                    new("(", true),
                    new(")", false),
                ],
            )]
        }),
        R10,
        "Pattern 2",
    );
}

#[test]
fn fix_010_rejects_below_7_40_and_without_a_release() {
    let src = method("DATA lo TYPE REF TO lcl.\nCREATE OBJECT lo.\n");
    for release in [None, Some("7.31"), Some("7.02")] {
        rejected(&run_at(R10, &src, release, create), R10);
    }
}

#[test]
fn fix_010_rejects_wrong_reports_and_results() {
    let src = method(
        "DATA lo TYPE REF TO lcl.\nCREATE OBJECT lo TYPE lcl_sub EXPORTING a = 1 b = 2 ##NEEDED.\n",
    );
    let at = |s: &Step| (find(s, "CREATE", 0), find(s, ".", 2));
    let cases: [Plan; 8] = [
        // `#` instead of the class.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            e.with[3] = new("#", false);
            vec![e]
        }),
        // `EXPORTING` kept in the bracket.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            let x = find(s, "EXPORTING", 0);
            e.with.insert(5, kept(x, false));
            e.with[6] = kept(x + 1, false);
            vec![e]
        }),
        // The parameters in another order.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            let n = e.with.len();
            e.with[5..n - 1].rotate_left(3);
            vec![e]
        }),
        // A parameter token removed.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            let n = e.with.len();
            e.with.remove(n - 2);
            vec![e]
        }),
        // The pragma kept inside the bracket: a range too wide.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            let z = find(s, "##NEEDED", 0);
            e.range.end = z + 1;
            let n = e.with.len();
            e.with.insert(n - 1, kept(z, false));
            vec![e]
        }),
        // A range too narrow: the last parameter left behind the `)`.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            e.range.end -= 1;
            let n = e.with.len();
            e.with.remove(n - 2);
            vec![e]
        }),
        // `(` not glued: `NEW lcl_sub ( … )`.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            e.with[4] = new("(", false);
            vec![e]
        }),
        // `new` in lower case.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = create_edit(s, c, p);
            e.with[2] = new("new", false);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run_at(R10, &src, Some("7.58"), plan), R10);
    }
}

// ---- ABAP-FIX-011 -------------------------------------------------------------

const R11: &str = "ABAP-FIX-011";

/// `TYPE X [EXPORTING P]` at `ty` as `NEW X( P )`, read from the words.
fn raise_edit(step: &Step, ty: usize, period: usize) -> Edit {
    let x = ty + 1;
    let z = tail(step, period);
    let exporting = (text(step, x + 1) == "EXPORTING").then_some(x + 1);
    let mut with = vec![new("NEW", glued(step, ty)), kept(x, false), new("(", true)];
    if let Some(e) = exporting {
        with.extend((e + 1..z).map(|i| kept(i, i != e + 1 && glued(step, i))));
    }
    with.push(new(")", false));
    let end = if exporting.is_some() { z } else { x + 1 };
    edit(R11, ty, ty..end, with)
}

fn raise(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter_map(|r| {
            let ty = r.clone().find(|&k| text(step, k) == "TYPE")?;
            Some(raise_edit(step, ty, r.end - 1))
        })
        .collect()
}

#[test]
fn fix_011_examples_pass_from_7_52() {
    let cases = [
        (
            "RAISE EXCEPTION TYPE zcx_error.\n",
            "RAISE EXCEPTION NEW zcx_error( ).\n",
        ),
        (
            "RAISE EXCEPTION TYPE zcx_error EXPORTING textid = zcx_error=>not_found previous = lx_root.\n",
            "RAISE EXCEPTION NEW zcx_error( textid = zcx_error=>not_found previous = lx_root ).\n",
        ),
        (
            "RAISE RESUMABLE EXCEPTION TYPE zcx_warning.\n",
            "RAISE RESUMABLE EXCEPTION NEW zcx_warning( ).\n",
        ),
        (
            "RAISE SHORTDUMP TYPE cx_demo_t100 EXPORTING textid = cx_demo_t100=>demo.\n",
            "RAISE SHORTDUMP NEW cx_demo_t100( textid = cx_demo_t100=>demo ).\n",
        ),
        (
            "RAISE EXCEPTION \" no handler expected\n          TYPE zcx_error.\n",
            "RAISE EXCEPTION \" no handler expected\n          NEW zcx_error( ).\n",
        ),
        // A namespace, a pragma at the end, a comment line in front of
        // `TYPE`, lower case, a call in the parameters.
        (
            "RAISE EXCEPTION TYPE /ns/cx_a ##NEEDED.\n",
            "RAISE EXCEPTION NEW /ns/cx_a( ) ##NEEDED.\n",
        ),
        (
            "RAISE EXCEPTION\n  \" why\n  TYPE cx_a.\n",
            "RAISE EXCEPTION\n  \" why\n  NEW cx_a( ).\n",
        ),
        (
            "raise exception type cx_a exporting a = get( b = 1 ).\n",
            "raise exception NEW cx_a( a = get( b = 1 ) ).\n",
        ),
    ];
    for release in ["7.52", "7.58"] {
        for (src, expected) in cases {
            accepted(&run_at(R11, src, Some(release), raise), expected);
        }
    }
}

#[test]
fn fix_011_rejects_below_7_52_and_without_a_release() {
    for release in [None, Some("7.51"), Some("7.40")] {
        rejected(
            &run_at(R11, "RAISE EXCEPTION TYPE cx_a.\n", release, raise),
            R11,
        );
    }
}

#[test]
fn fix_011_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        "RAISE EXCEPTION TYPE zcx_error MESSAGE e001(zz) WITH lv_a.\n",
        "RAISE EXCEPTION TYPE zcx_error USING MESSAGE.\n",
        "RAISE EXCEPTION TYPE cx_a EXPORTING a = 1 EXCEPTIONS b = 2.\n",
        "RAISE EXCEPTION TYPE cx_a EXPORTING 'a' = 1.\n",
        "RAISE EXCEPTION TYPE cx_a ##P EXPORTING a = 1.\n",
        "RAISE EXCEPTION TYPE cx_a EXPORTING.\n",
        // Chains.
        "RAISE EXCEPTION TYPE cx_a EXPORTING a =: 1, 2.\n",
        // Not `RAISE EXCEPTION`, `RAISE RESUMABLE EXCEPTION` or `RAISE
        // SHORTDUMP` in front of `TYPE`.
        "RAISE RESUMABLE TYPE cx_a.\n",
        "RAISE TYPE cx_a.\n",
        "RAISE EXCEPTION RESUMABLE TYPE cx_a.\n",
        "MESSAGE e001(zz) RAISING EXCEPTION TYPE cx_a.\n",
        "##P RAISE EXCEPTION TYPE cx_a.\n",
        "raise( exception TYPE cx_a ).\n",
        // The class: glued, followed by a glued token, missing.
        "RAISE EXCEPTION TYPE (lv_class).\n",
        "RAISE EXCEPTION TYPE cx_a=>b.\n",
    ];
    for src in cases {
        rejected(&run_at(R11, src, Some("7.58"), raise), R11);
    }
    // A pragma in front of the class, kept where it was.
    rejected(
        &run_at(R11, "RAISE EXCEPTION TYPE ##P cx_a.\n", Some("7.58"), |s| {
            let ty = find(s, "TYPE", 0);
            vec![edit(
                R11,
                ty,
                ty..ty + 2,
                vec![new("NEW", false), kept(ty + 1, false)],
            )]
        }),
        R11,
    );
}

#[test]
fn fix_011_rejects_wrong_reports_and_results() {
    let src = "RAISE EXCEPTION TYPE cx_a EXPORTING a = 1 b = 2.\n";
    let at = |s: &Step| (find(s, "TYPE", 0), find(s, ".", 0));
    let cases: [Plan; 5] = [
        // `TYPE` kept in front of `NEW`.
        Box::new(move |s| {
            let (ty, p) = at(s);
            let mut e = raise_edit(s, ty, p);
            e.with.insert(0, kept(ty, false));
            e.with[1] = new("NEW", false);
            vec![e]
        }),
        // `EXPORTING` kept.
        Box::new(move |s| {
            let (ty, p) = at(s);
            let mut e = raise_edit(s, ty, p);
            e.with.insert(3, kept(ty + 2, false));
            e.with[4] = kept(ty + 3, false);
            vec![e]
        }),
        // The last parameter left behind the `)`.
        Box::new(move |s| {
            let (ty, p) = at(s);
            let mut e = raise_edit(s, ty, p);
            e.range.end -= 1;
            let n = e.with.len();
            e.with.remove(n - 2);
            vec![e]
        }),
        // The `)` glued.
        Box::new(move |s| {
            let (ty, p) = at(s);
            let mut e = raise_edit(s, ty, p);
            let n = e.with.len();
            e.with[n - 1] = new(")", true);
            vec![e]
        }),
        // Two parameters swapped.
        Box::new(move |s| {
            let (ty, p) = at(s);
            let mut e = raise_edit(s, ty, p);
            e.with[3..9].rotate_left(3);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run_at(R11, src, Some("7.58"), plan), R11);
    }
}

// ---- ABAP-FIX-012 -------------------------------------------------------------

const R12: &str = "ABAP-FIX-012";

/// `CALL METHOD D …` at `c`: `CALL METHOD` removed before a bracket (form
/// A), `D( P )` otherwise (form B).
fn call_edit(step: &Step, c: usize, period: usize) -> Edit {
    let h = c + 2;
    let mut d = h + 1;
    while step.tokens()[d].kind == SELECTOR {
        d += 2;
    }
    if step.tokens()[d].kind == LPAREN {
        return edit(R12, c, c..c + 2, Vec::new());
    }
    let z = tail(step, period);
    let mut with: Vec<Item> = (h..d)
        .map(|k| {
            kept(
                k,
                if k == h {
                    glued(step, c)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    with.push(new("(", true));
    with.extend((d..z).map(|k| kept(k, k != d && glued(step, k))));
    with.push(new(")", false));
    edit(R12, c, c..z.max(d), with)
}

fn call(step: &Step) -> Vec<Edit> {
    starting(step, "CALL")
        .into_iter()
        .map(|(c, p)| call_edit(step, c, p))
        .collect()
}

#[test]
fn fix_012_examples_pass() {
    let cases = [
        ("CALL METHOD lo_obj->refresh.\n", "lo_obj->refresh( ).\n"),
        (
            "CALL METHOD zcl_util=>log EXPORTING iv_text = lv_text.\n",
            "zcl_util=>log( EXPORTING iv_text = lv_text ).\n",
        ),
        (
            "CALL METHOD lo_obj->read EXPORTING iv_key = lv_key IMPORTING es_data = ls_data\n          EXCEPTIONS not_found = 1 OTHERS = 2.\n",
            "lo_obj->read( EXPORTING iv_key = lv_key IMPORTING es_data = ls_data\n          EXCEPTIONS not_found = 1 OTHERS = 2 ).\n",
        ),
        (
            "CALL METHOD super->constructor EXPORTING previous = previous.\n",
            "super->constructor( EXPORTING previous = previous ).\n",
        ),
        (
            "CALL METHOD lo_obj->get_next( ).\n",
            "lo_obj->get_next( ).\n",
        ),
        (
            "CALL METHOD lo_obj->m EXPORTING iv_a = 1 ##NO_TEXT.\n",
            "lo_obj->m( EXPORTING iv_a = 1 ) ##NO_TEXT.\n",
        ),
        // A name with an underscore; an interface method; `RECEIVING`,
        // `CHANGING`; a comment line in front; a chained call in form A.
        ("CALL METHOD do_it.\n", "do_it( ).\n"),
        (
            "CALL METHOD lo->if_x~m CHANGING c = lv RECEIVING r = lv_r.\n",
            "lo->if_x~m( CHANGING c = lv RECEIVING r = lv_r ).\n",
        ),
        (
            "\" refresh\nCALL METHOD lo->m.\n",
            "\" refresh\nlo->m( ).\n",
        ),
        (
            "CALL METHOD lo->get( )->m( a = 1 ).\n",
            "lo->get( )->m( a = 1 ).\n",
        ),
        ("call method zcl_c=>m( ).\n", "zcl_c=>m( ).\n"),
    ];
    for (src, expected) in cases {
        accepted(&run(R12, src, call), expected);
    }
}

#[test]
fn fix_012_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        "CALL METHOD lo_obj->(lv_method) EXPORTING iv_a = 1.\n",
        "CALL METHOD (lv_class)=>run.\n",
        "CALL METHOD lo_obj->m PARAMETER-TABLE lt_par.\n",
        "CALL METHOD init.\n",
        "CALL METHOD lo_obj->m EXCEPTION-TABLE lt_exc.\n",
        "CALL METHOD OF lo_ole 'Open'.\n",
        "CALL METHOD lt_tab[ 1 ]->m.\n",
        "CALL METHOD zcl_c=>(lv_name).\n",
        "CALL METHOD m( ).\n",
        // A pragma between `CALL` and the parameters.
        "CALL METHOD lo->m ##P EXPORTING a = 1.\n",
        // A bracket that is no call bracket.
        "CALL METHOD lo->m(a).\n",
        // Chains.
        "CALL METHOD lo_a->m EXPORTING a = 1, b = 2.\n",
        // Not `CALL METHOD`.
        "CALL FUNCTION 'Z_F'.\n",
    ];
    for src in cases {
        rejected(&run(R12, src, call), R12);
    }
    // A pragma in front of `CALL` makes it not the first token.
    rejected(
        &run(R12, "##P CALL METHOD lo->m.\n", |s| {
            vec![call_edit(s, 1, find(s, ".", 0))]
        }),
        R12,
    );
    // A chain of two (the colon unglued, so that removing `METHOD` leaves
    // its glue as it was).
    rejected(
        &run(R12, "CALL METHOD : lo_a->m, lo_b->m.\n", |_| {
            vec![edit(R12, 0, 0..2, Vec::new())]
        }),
        R12,
    );
}

#[test]
fn fix_012_rejects_wrong_reports_and_results() {
    let src = "CALL METHOD lo->m EXPORTING a = 1 ##P.\n";
    let at = |s: &Step| (find(s, "CALL", 0), find(s, ".", 0));
    let cases: [Plan; 4] = [
        // Form A for form B: only `CALL METHOD` removed.
        Box::new(|_| vec![edit(R12, 0, 0..2, Vec::new())]),
        // `EXPORTING` removed as well.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = call_edit(s, c, p);
            e.with.remove(4);
            e.with[4] = kept(6, false);
            vec![e]
        }),
        // The pragma inside the bracket.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = call_edit(s, c, p);
            e.range.end += 1;
            let n = e.with.len();
            e.with.insert(n - 1, kept(p - 1, false));
            vec![e]
        }),
        // The `(` not glued.
        Box::new(move |s| {
            let (c, p) = at(s);
            let mut e = call_edit(s, c, p);
            e.with[3] = new("(", false);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R12, src, plan), R12);
    }
    // Form B for form A: a second bracket.
    rejected(
        &run(R12, "CALL METHOD lo->m( ).\n", |s| {
            let p = find(s, ".", 0);
            let mut with: Vec<Item> = (2..p).map(|k| Item::keep(s, k)).collect();
            with[0] = kept(2, false);
            with.extend([new("(", true), new(")", false)]);
            vec![edit(R12, 0, 0..p, with)]
        }),
        R12,
    );
    // `METHOD` kept: the statement opens a method, a structural error.
    rejected_any(&run(R12, src, move |s| {
        let (c, p) = at(s);
        let mut e = call_edit(s, c, p);
        e.with.insert(0, kept(c + 1, false));
        vec![e]
    }));
    // `CALL METHOD` read as F.4 by the generic check: a comment trailing
    // `METHOD` would leave the statement.
    rejected_by(
        &run(R12, "CALL METHOD \" c\n  lo->m( ).\n", call),
        R12,
        "F.4",
    );
}
