//! The F.3 checks of ABAP-FIX-013, 014 and 015 against docs/REWRITES.md,
//! through the real pipeline (see `checks.rs`): each must accept every
//! rewrite of the specification and reject every excluded form, wrong
//! report and wrong result (W005, statement unchanged).

mod common;

use common::{Plan, accepted, edit, find, ix, kept, new, rejected, rejected_for, run};
use origami_abap::kinds::PRAGMA;
use origami_fix::{Edit, Item, Step};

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

/// `body` as the statements of a method.
fn method(body: &str) -> String {
    format!("METHOD m.\n{body}ENDMETHOD.\n")
}

// ---- ABAP-FIX-013 -------------------------------------------------------------

const R13: &str = "ABAP-FIX-013";

/// The call at `f` with `RECEIVING r = X` at `r` before the `)` in front of
/// the tail, as `X = F…( … )`.
fn receiving_edit(step: &Step, f: usize, r: usize, period: usize) -> Edit {
    let close = tail(step, period) - 1;
    let mut with: Vec<Item> = (r + 3..close)
        .map(|k| {
            kept(
                k,
                if k == r + 3 {
                    glued(step, f)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    with.push(new("=", false));
    with.push(new(step.token_text(ix(f)), false));
    with.extend((f + 1..r).map(|k| Item::keep(step, k)));
    edit(R13, r, f..close, with)
}

/// Every statement with a `RECEIVING`.
fn receiving(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter_map(|s| {
            let r = s.clone().find(|&k| text(step, k) == "RECEIVING")?;
            Some(receiving_edit(step, s.start, r, s.end - 1))
        })
        .collect()
}

#[test]
fn fix_013_examples_pass() {
    let decl = "DATA lv_count TYPE i.\n";
    let cases = [
        (
            "lo_obj->count( EXPORTING iv_from = 1 RECEIVING rv_count = lv_count ).\n",
            "lv_count = lo_obj->count( EXPORTING iv_from = 1 ).\n",
        ),
        (
            "lo_obj->get_list( IMPORTING et_messages = lt_messages RECEIVING rt_list = DATA(lt_list) ).\n",
            "DATA(lt_list) = lo_obj->get_list( IMPORTING et_messages = lt_messages ).\n",
        ),
        (
            "/ui2/cl_json=>serialize( EXPORTING data = ls_data RECEIVING r_json = FINAL(lv_json) ).\n",
            "FINAL(lv_json) = /ui2/cl_json=>serialize( EXPORTING data = ls_data ).\n",
        ),
        (
            "\" number of open items\nlo_obj->get_count( RECEIVING rv_count = lv_count ) ##NEEDED.\n",
            "\" number of open items\nlv_count = lo_obj->get_count( ) ##NEEDED.\n",
        ),
        // A method chain; a call in the parameters; a formal parameter
        // named like the receiver; a loop (only `TRY` matters); lower case.
        (
            "lo->get( )->m( RECEIVING r = lv_count ).\n",
            "lv_count = lo->get( )->m( ).\n",
        ),
        (
            "zcl_c=>m( EXPORTING a = n( 1 ) RECEIVING r = lv_count ).\n",
            "lv_count = zcl_c=>m( EXPORTING a = n( 1 ) ).\n",
        ),
        (
            "lo->m( EXPORTING lv_count = 1 RECEIVING r = lv_count ).\n",
            "lv_count = lo->m( EXPORTING lv_count = 1 ).\n",
        ),
        (
            "DO 2 TIMES.\nlo->m( receiving r = lv_count ).\nENDDO.\n",
            "DO 2 TIMES.\nlv_count = lo->m( ).\nENDDO.\n",
        ),
    ];
    for (body, expected) in cases {
        accepted(
            &run(R13, &method(&format!("{decl}{body}")), receiving),
            &method(&format!("{decl}{expected}")),
        );
    }
    // A component of a local structure, in a form.
    accepted(
        &run(
            R13,
            "FORM f.\nDATA ls_s TYPE ty.\nlo->m( RECEIVING r = ls_s-comp ).\nENDFORM.\n",
            receiving,
        ),
        "FORM f.\nDATA ls_s TYPE ty.\nls_s-comp = lo->m( ).\nENDFORM.\n",
    );
}

#[test]
fn fix_013_rejects_what_the_specification_does_not_rewrite() {
    let decl = "DATA lv_x TYPE i.\n";
    let cases = [
        // The specification's "Not rewritten".
        (
            format!("{decl}lo_obj->m( RECEIVING r = lv_x EXCEPTIONS failed = 1 ).\n"),
            "Pattern 4",
        ),
        (
            format!("{decl}lo_obj->m( IMPORTING e = DATA(lv_e) RECEIVING r = lv_x ).\n"),
            "Pattern 4",
        ),
        (
            "lo_obj->m( RECEIVING r = <ls_line>-value ).\n".to_string(),
            "Pattern 5",
        ),
        (
            format!("{decl}lo_obj->m( IMPORTING e = lv_x RECEIVING r = lv_x ).\n"),
            "Pattern 6",
        ),
        (
            "lo_obj->m( RECEIVING r = mv_attribute ).\n".to_string(),
            "Pattern 7",
        ),
        (
            format!("{decl}lo_obj->m(\n*   iv_mode = 'A'\n    RECEIVING r = lv_x ).\n"),
            "Pattern 8",
        ),
        // Not a call that is the whole statement.
        (
            format!("{decl}lv_y = lo->m( RECEIVING r = lv_x ).\n"),
            "Pattern 1",
        ),
        (
            format!("{decl}CALL METHOD lo->m( RECEIVING r = lv_x ).\n"),
            "Pattern 1",
        ),
        (format!("{decl}m ( RECEIVING r = lv_x ).\n"), "Pattern 1"),
        (format!("{decl}lo->m(RECEIVING r = lv_x ).\n"), "Pattern 1"),
        (
            format!("{decl}##P lo->m( RECEIVING r = lv_x ).\n"),
            "Pattern 1",
        ),
        // Chains.
        (
            format!("{decl}lo->m( EXPORTING a = 1, b = 2 RECEIVING r = lv_x ).\n"),
            "Pattern 2",
        ),
        // Receivers: a selector, a table expression, an offset, another
        // component of the same variable among the outputs.
        (
            format!("{decl}lo->m( RECEIVING r = lo->attr ).\n"),
            "Pattern 5",
        ),
        (
            format!("{decl}lo->m( RECEIVING r = lt_t[ 1 ] ).\n"),
            "Pattern 5",
        ),
        (
            format!("{decl}lo->m( RECEIVING r = lv_x+1(2) ).\n"),
            "Pattern 5",
        ),
        (
            "DATA ls_s TYPE ty.\nlo->m( IMPORTING e = ls_s-a RECEIVING r = ls_s-b ).\n".to_string(),
            "Pattern 6",
        ),
        // The receiver with an offset among the outputs, or as the offset
        // of another word; an offset without a length as the receiver.
        (
            format!("{decl}lo->m( IMPORTING e = lv_x+2(1) RECEIVING r = lv_x ).\n"),
            "Pattern 6",
        ),
        (
            format!("{decl}lo->m( IMPORTING e = lv_y+lv_x(1) RECEIVING r = lv_x ).\n"),
            "Pattern 6",
        ),
        (
            format!("{decl}lo->m( RECEIVING r = lv_x+2 ).\n"),
            "Pattern 5",
        ),
        (
            "DATA ls_s TYPE ty.\nlo->m( RECEIVING r = ls_s-a+mv_off ).\n".to_string(),
            "Pattern 5",
        ),
        (format!("{decl}lo->m( RECEIVING r = 'x' ).\n"), "Pattern 5"),
        // Not local: declared after, by `STATICS`; in `TRY`, also in
        // `CATCH`.
        (
            "lo->m( RECEIVING r = lv_x ).\nDATA lv_x TYPE i.\n".to_string(),
            "Pattern 7",
        ),
        (
            "STATICS lv_x TYPE i.\nlo->m( RECEIVING r = lv_x ).\n".to_string(),
            "Pattern 7",
        ),
        (
            format!("{decl}TRY.\n    lo->m( RECEIVING r = lv_x ).\n  CATCH cx_root.\nENDTRY.\n"),
            "Pattern 7",
        ),
        (
            "TRY.\n  CATCH cx_root.\n    lo->m( RECEIVING r = DATA(lv_x) ).\nENDTRY.\n".to_string(),
            "Pattern 7",
        ),
        // Comments on the moved part.
        (
            format!("{decl}lo->m( RECEIVING \" c\n  r = lv_x ).\n"),
            "Pattern 8",
        ),
        (
            format!("{decl}lo->m( RECEIVING r =\n  \" c\n  lv_x ).\n"),
            "Pattern 8",
        ),
    ];
    for (body, pattern) in &cases {
        let src = method(body);
        let plan = |s: &Step| {
            s.statements
                .iter()
                .filter_map(|st| {
                    let r = st.clone().find(|&k| text(s, k) == "RECEIVING")?;
                    // `##P lo->m( … )`: the rule takes `lo` as F.
                    let f = (st.start..r).find(|&k| s.tokens()[k].kind != PRAGMA)?;
                    Some(receiving_edit(s, f, r, st.end - 1))
                })
                .collect()
        };
        rejected_for(&run(R13, &src, plan), R13, pattern);
    }
    // Outside a procedure.
    rejected_for(
        &run(
            R13,
            "DATA lv_x TYPE i.\nlo->m( RECEIVING r = lv_x ).\n",
            receiving,
        ),
        R13,
        "Pattern 7",
    );
}

#[test]
fn fix_013_rejects_wrong_reports_and_results() {
    let src = method("DATA lv_x TYPE i.\nlo->m( EXPORTING a = 1 RECEIVING r = lv_x ) ##P.\n");
    let at = |s: &Step| {
        let f = find(s, "lo", 0);
        (f, find(s, "RECEIVING", 0), find(s, ".", 2))
    };
    let cases: [Plan; 6] = [
        // F kept instead of written anew.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let mut e = receiving_edit(s, f, r, p);
            e.with[2] = kept(f, false);
            vec![e]
        }),
        // F written in another letter case.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let mut e = receiving_edit(s, f, r, p);
            e.with[2] = new("LO", false);
            vec![e]
        }),
        // `RECEIVING r =` kept in the bracket.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let mut e = receiving_edit(s, f, r, p);
            e.with.extend((r..r + 3).map(|k| Item::keep(s, k)));
            e.with[0] = new("lv_x", false);
            vec![e]
        }),
        // The receiver behind the call: `lo->m( … ) = lv_x`.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let e = receiving_edit(s, f, r, p);
            let mut with: Vec<Item> = e.with[2..].to_vec();
            with[0] = new("lo", false);
            with.push(new("=", false));
            with.push(kept(r + 3, false));
            vec![edit(R13, r, e.range, with)]
        }),
        // An `EXPORTING` parameter dropped.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let mut e = receiving_edit(s, f, r, p);
            let n = e.with.len();
            e.with.truncate(n - 3);
            vec![e]
        }),
        // The `)` of the call taken into the range and kept.
        Box::new(move |s| {
            let (f, r, p) = at(s);
            let mut e = receiving_edit(s, f, r, p);
            e.range.end += 1;
            e.with.push(Item::keep(s, e.range.end - 1));
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R13, &src, plan), R13);
    }
}

// ---- ABAP-FIX-014 -------------------------------------------------------------

const R14: &str = "ABAP-FIX-014";

/// `DESCRIBE TABLE T LINES L` at `d` as `L = lines( T )`.
fn describe_edit(step: &Step, d: usize, period: usize) -> Edit {
    let lines = (d + 2..period)
        .find(|&k| text(step, k) == "LINES")
        .expect("LINES");
    let z = tail(step, period);
    let mut with: Vec<Item> = (lines + 1..z)
        .map(|k| {
            kept(
                k,
                if k == lines + 1 {
                    glued(step, d)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    with.extend([new("=", false), new("lines", false), new("(", true)]);
    with.extend((d + 2..lines).map(|k| kept(k, k != d + 2 && glued(step, k))));
    with.push(new(")", false));
    edit(R14, d, d..z, with)
}

fn describe(step: &Step) -> Vec<Edit> {
    step.statements
        .iter()
        .filter(|r| text(step, r.start) == "DESCRIBE")
        .map(|r| describe_edit(step, r.start, r.end - 1))
        .collect()
}

/// `body` in a method of a local class `lcl` whose definition holds
/// `definition` in its public section.
fn class(definition: &str, body: &str) -> String {
    format!(
        "CLASS lcl DEFINITION.\n  PUBLIC SECTION.\n    METHODS m.\n{definition}ENDCLASS.\n\
         CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{body}  ENDMETHOD.\nENDCLASS.\n"
    )
}

#[test]
fn fix_014_examples_pass() {
    let cases = [
        (
            "DESCRIBE TABLE lt_items LINES lv_count.\n",
            "lv_count = lines( lt_items ).\n",
        ),
        (
            "DESCRIBE TABLE <lt_any> LINES DATA(lv_lines).\n",
            "DATA(lv_lines) = lines( <lt_any> ).\n",
        ),
        (
            "DESCRIBE TABLE lt_items[] LINES ls_stat-count.\n",
            "ls_stat-count = lines( lt_items[] ).\n",
        ),
        (
            "DESCRIBE TABLE lt_items LINES lv_count ##NEEDED.\n",
            "lv_count = lines( lt_items ) ##NEEDED.\n",
        ),
        // An attribute as the table, a comment line in front, lower case.
        (
            "\" count\ndescribe table lo->mt lines lv_count.\n",
            "\" count\nlv_count = lines( lo->mt ).\n",
        ),
    ];
    for (body, expected) in cases {
        accepted(&run(R14, &class("", body), describe), &class("", expected));
        // In a form and a function module no method is called.
        for (open, close) in [
            ("FORM f.\n", "ENDFORM.\n"),
            ("FUNCTION z.\n", "ENDFUNCTION.\n"),
        ] {
            accepted(
                &run(R14, &format!("{open}{body}{close}"), describe),
                &format!("{open}{expected}{close}"),
            );
        }
    }
    // A class with other methods, a definition that is not the block's,
    // an `INCLUDE` in front of the method.
    let src = format!(
        "CLASS lcl DEFINITION DEFERRED.\nCLASS lcl DEFINITION LOCAL FRIENDS ltc.\n{}",
        class(
            "    METHODS count_lines.\n",
            "    DESCRIBE TABLE lt LINES lv.\n"
        )
    );
    accepted(
        &run(R14, &src, describe),
        &src.replace("DESCRIBE TABLE lt LINES lv.", "lv = lines( lt )."),
    );
    let src = format!("INCLUDE zinc.\n{}", method("DESCRIBE TABLE lt LINES lv.\n"));
    let src = src
        .replace("METHOD m.", "FORM f.")
        .replace("ENDMETHOD.", "ENDFORM.");
    accepted(
        &run(R14, &src, describe),
        &src.replace("DESCRIBE TABLE lt LINES lv.", "lv = lines( lt )."),
    );
}

#[test]
fn fix_014_rejects_what_the_specification_does_not_rewrite() {
    let form = |body: &str| format!("FORM f.\n{body}ENDFORM.\n");
    let d = "DESCRIBE TABLE lt_items LINES lv_count.\n";
    let cases = [
        // The specification's "Not rewritten".
        (
            form("DESCRIBE TABLE lt_items KIND lv_kind LINES lv_count.\n"),
            "Pattern 3",
        ),
        (
            form("DESCRIBE TABLE lt_items LINES sy-dbcnt.\n"),
            "Pattern 4",
        ),
        (
            form("DESCRIBE TABLE lt_items \" all items\n  LINES lv_count.\n"),
            "Pattern 5",
        ),
        (form(&format!("{d}lv_width = sy-tleng.\n")), "Pattern 7"),
        // Other forms of the statement.
        (
            form("DESCRIBE TABLE lt_items LINES lv_count OCCURS lv_o.\n"),
            "Pattern 3",
        ),
        (
            form("DESCRIBE TABLE lt_items OCCURS lv_o LINES lv_count.\n"),
            "Pattern 3",
        ),
        (form("DESCRIBE TABLE lt[ 1 ] LINES lv.\n"), "Pattern 3"),
        (form("DESCRIBE TABLE lt LINES lv+1(2) a.\n"), "Pattern 3"),
        (form("DESCRIBE TABLE lt LINES 'x'.\n"), "Pattern 3"),
        (form("DESCRIBE TABLE: lt LINES lv.\n"), "Pattern 2"),
        (form("DESCRIBE FIELD lt LINES lv.\n"), "Pattern 1"),
        (form("##P DESCRIBE TABLE lt LINES lv.\n"), "Pattern 1"),
        (form("DESCRIBE TABLE lt LINES SYST-tfill.\n"), "Pattern 4"),
        // Comments: a comment line inside, one trailing the target.
        (
            form("DESCRIBE TABLE lt\n  \" c\n  LINES lv.\n"),
            "Pattern 5",
        ),
        (form("DESCRIBE TABLE lt LINES lv \" c\n  .\n"), "Pattern 5"),
        // The system fields anywhere in the file.
        (form(&format!("{d}WRITE sy-TFILL.\n")), "Pattern 7"),
        (form(&format!("WRITE syst-tleng.\n{d}")), "Pattern 7"),
        (form(&format!("{d}ls = sy.\n")), "Pattern 7"),
        (
            form(&format!("{d}ASSIGN ('SY-TFILL') TO <fs>.\n")),
            "Pattern 7",
        ),
        (form(&format!("{d}WRITE |{{ sy-tleng }}|.\n")), "Pattern 7"),
        (
            format!("DEFINE m.\n  x = syst.\nEND-OF-DEFINITION.\n{}", form(d)),
            "Pattern 7",
        ),
        (
            format!(
                "{}DEFINE m.\n  x = Sy-Subrc.\nEND-OF-DEFINITION.\n",
                form(d)
            ),
            "Pattern 7",
        ),
        // An `INCLUDE` up to the end of the procedure.
        (form(&format!("{d}INCLUDE zinc.\n")), "Pattern 8"),
        // Outside procedures; a method whose class is defined in another
        // file, inherits or has a `lines`.
        (d.to_string(), "Pattern 6"),
        (format!("MODULE m OUTPUT.\n{d}ENDMODULE.\n"), "Pattern 6"),
        (
            format!("CLASS lcl IMPLEMENTATION.\n  METHOD m.\n{d}  ENDMETHOD.\nENDCLASS.\n"),
            "Pattern 6",
        ),
        (method(d), "Pattern 6"),
        (
            class("", d).replace(
                "lcl DEFINITION.",
                "lcl DEFINITION INHERITING FROM lcl_base.",
            ),
            "Pattern 6",
        ),
        (class("    METHODS lines.\n", d), "Pattern 6"),
        (class("    ALIASES lines FOR if_x~lines.\n", d), "Pattern 6"),
        (class("    DATA LINES TYPE i.\n", d), "Pattern 6"),
        (
            class("", d).replace("CLASS lcl DEFINITION.", "CLASS lcl_other DEFINITION."),
            "Pattern 6",
        ),
        (
            format!(
                "CLASS lcl DEFINITION LOCAL FRIENDS ltc.\nCLASS lcl IMPLEMENTATION.\n  METHOD m.\n{d}  ENDMETHOD.\nENDCLASS.\n"
            ),
            "Pattern 6",
        ),
    ];
    for (src, pattern) in &cases {
        let plan = |s: &Step| {
            s.statements
                .iter()
                .filter_map(|r| {
                    let d = (r.start..r.end).find(|&k| text(s, k) == "DESCRIBE")?;
                    Some(describe_edit(s, d, r.end - 1))
                })
                .collect()
        };
        rejected_for(&run(R14, src, plan), R14, pattern);
    }
}

#[test]
fn fix_014_rejects_wrong_reports_and_results() {
    let src = "FORM f.\nDESCRIBE TABLE lt[] LINES ls-n ##P.\nENDFORM.\n";
    let at = |s: &Step| (find(s, "DESCRIBE", 0), find(s, ".", 1));
    let cases: [Plan; 6] = [
        // `LINES( … )` in upper case.
        Box::new(move |s| {
            let (d, p) = at(s);
            let mut e = describe_edit(s, d, p);
            e.with[2] = new("LINES", false);
            vec![e]
        }),
        // Table and target swapped: `lt[] = lines( ls-n )`.
        Box::new(move |s| {
            let (d, p) = at(s);
            let with = vec![
                kept(d + 2, false),
                kept(d + 3, true),
                kept(d + 4, true),
                new("=", false),
                new("lines", false),
                new("(", true),
                kept(d + 6, false),
                new(")", false),
            ];
            vec![edit(R14, d, d..p - 1, with)]
        }),
        // `[]` dropped.
        Box::new(move |s| {
            let (d, p) = at(s);
            let mut e = describe_edit(s, d, p);
            e.with.drain(5..7);
            vec![e]
        }),
        // `(` not glued.
        Box::new(move |s| {
            let (d, p) = at(s);
            let mut e = describe_edit(s, d, p);
            e.with[3] = new("(", false);
            vec![e]
        }),
        // A range too wide: the pragma in it, kept behind the target.
        Box::new(move |s| {
            let (d, p) = at(s);
            let mut e = describe_edit(s, d, p);
            e.range.end += 1;
            e.with.insert(1, kept(p - 1, false));
            vec![e]
        }),
        // `LINES` kept as the function name.
        Box::new(move |s| {
            let (d, p) = at(s);
            let mut e = describe_edit(s, d, p);
            e.with[2] = kept(find(s, "LINES", 0), false);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R14, src, plan), R14);
    }
}

// ---- ABAP-FIX-015 -------------------------------------------------------------

const R15: &str = "ABAP-FIX-015";

/// One row per item: from the `nth` token `anchor` (letter case included),
/// `len` tokens replaced by `words`, all new, the first with the glue of
/// the anchor.
fn rows(spec: &[(&str, usize, usize, &[&str])]) -> impl Fn(&Step) -> Vec<Edit> + 'static {
    let spec: Vec<(String, usize, usize, Vec<String>)> = spec
        .iter()
        .map(|(a, nth, len, words)| {
            (
                a.to_string(),
                *nth,
                *len,
                words.iter().map(|w| w.to_string()).collect(),
            )
        })
        .collect();
    move |step| {
        spec.iter()
            .map(|(a, nth, len, words)| {
                let k = find(step, a, *nth);
                let with = words
                    .iter()
                    .enumerate()
                    .map(|(i, w)| new(w, i == 0 && glued(step, k)))
                    .collect();
                edit(R15, k, k..k + len, with)
            })
            .collect()
    }
}

#[test]
fn fix_015_examples_pass() {
    type Row = (&'static str, usize, usize, &'static [&'static str]);
    let cases: Vec<(&str, Vec<Row>, &str)> = vec![
        (
            "DATA lv_flag.\n",
            vec![("lv_flag", 0, 1, &["lv_flag", "TYPE", "c", "LENGTH", "1"])],
            "DATA lv_flag TYPE c LENGTH 1.\n",
        ),
        (
            "DATA lv_text(30).\n",
            vec![("lv_text", 0, 4, &["lv_text", "TYPE", "c", "LENGTH", "30"])],
            "DATA lv_text TYPE c LENGTH 30.\n",
        ),
        (
            "DATA lv_num TYPE n.\n",
            vec![("n", 0, 1, &["n", "LENGTH", "1"])],
            "DATA lv_num TYPE n LENGTH 1.\n",
        ),
        (
            "DATA lv_amount TYPE p.\n",
            vec![("p", 0, 1, &["p", "LENGTH", "8", "DECIMALS", "0"])],
            "DATA lv_amount TYPE p LENGTH 8 DECIMALS 0.\n",
        ),
        (
            "DATA lv_rate(5) TYPE p DECIMALS 2.\n",
            vec![("lv_rate", 0, 6, &["lv_rate", "TYPE", "p", "LENGTH", "5"])],
            "DATA lv_rate TYPE p LENGTH 5 DECIMALS 2.\n",
        ),
        (
            "DATA lv_price TYPE p LENGTH 10.\n",
            vec![("10", 0, 1, &["10", "DECIMALS", "0"])],
            "DATA lv_price TYPE p LENGTH 10 DECIMALS 0.\n",
        ),
        (
            "CONSTANTS lc_yes VALUE 'X'.\n",
            vec![("lc_yes", 0, 1, &["lc_yes", "TYPE", "c", "LENGTH", "1"])],
            "CONSTANTS lc_yes TYPE c LENGTH 1 VALUE 'X'.\n",
        ),
        // The specification's chain example with a blank in front of each
        // comma (condition 2; see the test of the example as written).
        (
            "DATA: lv_a , lv_b(3) TYPE x , lv_c TYPE i.\n",
            vec![
                ("lv_a", 0, 1, &["lv_a", "TYPE", "c", "LENGTH", "1"]),
                ("lv_b", 0, 6, &["lv_b", "TYPE", "x", "LENGTH", "3"]),
            ],
            "DATA: lv_a TYPE c LENGTH 1 , lv_b TYPE x LENGTH 3 , lv_c TYPE i.\n",
        ),
        (
            "TYPES ty_code(4).\n",
            vec![("ty_code", 0, 4, &["ty_code", "TYPE", "c", "LENGTH", "4"])],
            "TYPES ty_code TYPE c LENGTH 4.\n",
        ),
        (
            "DATA lv_len(lc_len) ##NEEDED.\n",
            vec![("lv_len", 0, 4, &["lv_len", "TYPE", "c", "LENGTH", "lc_len"])],
            "DATA lv_len TYPE c LENGTH lc_len ##NEEDED.\n",
        ),
        // The other rows and statements; the letter case of the input;
        // a comment behind the element; a component of a structure; after
        // an enumeration.
        (
            "STATICS lv LENGTH 5.\n",
            vec![("lv", 0, 1, &["lv", "TYPE", "c"])],
            "STATICS lv TYPE c LENGTH 5.\n",
        ),
        (
            "CLASS-DATA lv(5) type N.\n",
            vec![("lv", 0, 6, &["lv", "type", "N", "LENGTH", "5"])],
            "CLASS-DATA lv type N LENGTH 5.\n",
        ),
        (
            "DATA lv(5) TYPE p VALUE 1.\n",
            vec![(
                "lv",
                0,
                6,
                &["lv", "TYPE", "p", "LENGTH", "5", "DECIMALS", "0"],
            )],
            "DATA lv TYPE p LENGTH 5 DECIMALS 0 VALUE 1.\n",
        ),
        (
            "DATA lv TYPE X READ-ONLY.\n",
            vec![("X", 0, 1, &["X", "LENGTH", "1"])],
            "DATA lv TYPE X LENGTH 1 READ-ONLY.\n",
        ),
        (
            "DATA lv TYPE p DECIMALS 2.\n",
            vec![("p", 0, 1, &["p", "LENGTH", "8"])],
            "DATA lv TYPE p LENGTH 8 DECIMALS 2.\n",
        ),
        (
            "DATA lv_x \" flag\n  .\n",
            vec![("lv_x", 0, 1, &["lv_x", "TYPE", "c", "LENGTH", "1"])],
            "DATA lv_x TYPE c LENGTH 1 \" flag\n  .\n",
        ),
        (
            "DATA: BEGIN OF ls , a , END OF ls.\n",
            vec![("a", 0, 1, &["a", "TYPE", "c", "LENGTH", "1"])],
            "DATA: BEGIN OF ls , a TYPE c LENGTH 1 , END OF ls.\n",
        ),
        (
            "TYPES BEGIN OF ENUM ty_c.\nTYPES red.\nTYPES END OF ENUM ty_c.\nTYPES ty_x(2).\n",
            vec![("ty_x", 0, 4, &["ty_x", "TYPE", "c", "LENGTH", "2"])],
            "TYPES BEGIN OF ENUM ty_c.\nTYPES red.\nTYPES END OF ENUM ty_c.\nTYPES ty_x TYPE c LENGTH 2.\n",
        ),
        (
            "DATA ##NEEDED lv(0).\n",
            vec![("lv", 0, 4, &["lv", "TYPE", "c", "LENGTH", "0"])],
            "DATA ##NEEDED lv TYPE c LENGTH 0.\n",
        ),
    ];
    for (src, spec, expected) in cases {
        accepted(&run(R15, src, rows(&spec)), expected);
    }
}

#[test]
fn fix_015_rejects_what_the_specification_does_not_rewrite() {
    type Row = (&'static str, usize, usize, &'static [&'static str]);
    let cases: Vec<(&str, Row, &str)> = vec![
        // The specification's "Not rewritten".
        (
            "DATA lv_x LIKE lv_y.\n",
            ("lv_x", 0, 1, &["lv_x", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 3",
        ),
        (
            "DATA lt_lines(72) OCCURS 0.\n",
            ("lt_lines", 0, 4, &["lt_lines", "TYPE", "c", "LENGTH", "72"]),
            "Pattern 3",
        ),
        (
            "DATA lv_i(4) TYPE i.\n",
            ("lv_i", 0, 6, &["lv_i", "TYPE", "i", "LENGTH", "4"]),
            "Pattern 5",
        ),
        (
            "DATA gv_jobno(03) TYPE n.\n",
            ("gv_jobno", 0, 6, &["gv_jobno", "TYPE", "n", "LENGTH", "03"]),
            "Pattern 4",
        ),
        (
            "TYPES: BEGIN OF ENUM ty_color,\n         red,\n         green,\n       END OF ENUM ty_color.\n",
            ("red", 0, 1, &["red", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 1",
        ),
        (
            "DATA lv_x(5) \" width\n  TYPE p.\n",
            (
                "lv_x",
                0,
                6,
                &["lv_x", "TYPE", "p", "LENGTH", "5", "DECIMALS", "0"],
            ),
            "Pattern 6",
        ),
        // Enumerated values over several statements.
        (
            "TYPES BEGIN OF ENUM ty_c.\nTYPES red.\nTYPES END OF ENUM ty_c.\n",
            ("red", 0, 1, &["red", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 1",
        ),
        (
            "TYPES BEGIN OF ENUM ty_c STRUCTURE s.\nTYPES red VALUE IS INITIAL.\n",
            ("red", 0, 1, &["red", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 1",
        ),
        // `BEGIN OF` and `END OF` elements.
        (
            "DATA BEGIN OF ls.\n",
            ("BEGIN", 0, 1, &["BEGIN", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 1",
        ),
        // A length in brackets and `LENGTH`; `DECIMALS` without `TYPE`;
        // other types; `TYPE c LENGTH`; `TYPE p LENGTH … DECIMALS`.
        (
            "DATA lv(5) TYPE c LENGTH 5.\n",
            ("lv", 0, 6, &["lv", "TYPE", "c", "LENGTH", "5"]),
            "Pattern 5",
        ),
        (
            "DATA lv(5) LENGTH 5.\n",
            ("lv", 0, 4, &["lv", "TYPE", "c", "LENGTH", "5"]),
            "Pattern 5",
        ),
        (
            "DATA lv DECIMALS 2.\n",
            ("lv", 0, 1, &["lv", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 5",
        ),
        (
            "DATA lv TYPE string.\n",
            ("string", 0, 1, &["string", "LENGTH", "1"]),
            "Pattern 5",
        ),
        (
            "DATA lv TYPE c LENGTH 5.\n",
            ("c", 0, 1, &["c", "LENGTH", "1"]),
            "Pattern 5",
        ),
        (
            "DATA lv TYPE p LENGTH 5 DECIMALS 2.\n",
            ("5", 0, 1, &["5", "DECIMALS", "0"]),
            "Pattern 5",
        ),
        (
            "DATA lv TYPE p(5).\n",
            ("p", 0, 1, &["p", "LENGTH", "8", "DECIMALS", "0"]),
            "Pattern 5",
        ),
        // A pragma in front of `TYPE`, `LENGTH` or `DECIMALS` hides it
        // from the row, which would add a second one.
        (
            "DATA lv ##P LENGTH 5.\n",
            ("lv", 0, 1, &["lv", "TYPE", "c", "LENGTH", "1"]),
            "adds `LENGTH`",
        ),
        (
            "DATA lv(5) ##P TYPE p.\n",
            ("lv", 0, 4, &["lv", "TYPE", "c", "LENGTH", "5"]),
            "adds `TYPE`",
        ),
        (
            "DATA lv TYPE p ##P LENGTH 5.\n",
            ("p", 0, 1, &["p", "LENGTH", "8", "DECIMALS", "0"]),
            "adds `LENGTH`",
        ),
        (
            "DATA lv TYPE p ##P DECIMALS 2.\n",
            ("p", 0, 1, &["p", "LENGTH", "8", "DECIMALS", "0"]),
            "adds `DECIMALS`",
        ),
        // A name glued to what follows; a number as the name.
        (
            "DATA lv[ 1 ].\n",
            ("lv", 0, 1, &["lv", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 2",
        ),
        (
            "DATA 1.\n",
            ("1", 0, 1, &["1", "TYPE", "c", "LENGTH", "1"]),
            "Pattern 2",
        ),
        // Not a declaration statement of this rule; a colon elsewhere.
        (
            "PARAMETERS p_x.\n",
            ("p_x", 0, 1, &["p_x", "TYPE", "c", "LENGTH", "1"]),
            "lead word",
        ),
        (
            "FIELD-SYMBOLS <fs>.\n",
            ("<fs>", 0, 1, &["<fs>", "TYPE", "c", "LENGTH", "1"]),
            "lead word",
        ),
        (
            "DATA lv:.\n",
            ("lv", 0, 1, &["lv", "TYPE", "c", "LENGTH", "1"]),
            "colon",
        ),
        (
            "lv = DATA(x).\n",
            ("x", 0, 1, &["x", "TYPE", "c", "LENGTH", "1"]),
            "lead word",
        ),
    ];
    for (src, row, pattern) in cases {
        rejected_for(&run(R15, src, rows(&[row])), R15, pattern);
    }
}

#[test]
fn fix_015_rejects_a_free_structure_at_depth_0() {
    type Row = (&'static str, usize, usize, &'static [&'static str]);
    // Condition 3: `STRUCTURE`, as `LIKE` and `OCCURS`; the second is the
    // specification's "Not rewritten" chain.
    let cases: Vec<(&str, Row)> = vec![
        (
            "DATA x STRUCTURE y.\n",
            ("x", 0, 1, &["x", "TYPE", "c", "LENGTH", "1"]),
        ),
        (
            "DATA: BEGIN OF ls,\n        INCLUDE STRUCTURE zs,\n      END OF ls.\n",
            ("INCLUDE", 0, 1, &["INCLUDE", "TYPE", "c", "LENGTH", "1"]),
        ),
    ];
    for (src, row) in cases {
        rejected_for(&run(R15, src, rows(&[row])), R15, "Pattern 3");
    }
    // Without `STRUCTURE` the element is still rewritten.
    accepted(
        &run(
            R15,
            "DATA x.\n",
            rows(&[("x", 0, 1, &["x", "TYPE", "c", "LENGTH", "1"])]),
        ),
        "DATA x TYPE c LENGTH 1.\n",
    );
}

#[test]
fn fix_015_rejects_a_rewritten_type_the_element_has_again() {
    type Row = (&'static str, usize, usize, &'static [&'static str]);
    // The element the stress run found: the row writes the range's `type`
    // anew, and the element has another `TYPE` behind it. Letter case does
    // not matter, on either side.
    let cases: [(&str, Row); 2] = [
        (
            "DATA lv_b(2) type c VALUE 'y' !lv_c TYPE string.\n",
            ("lv_b", 0, 6, &["lv_b", "type", "c", "LENGTH", "2"]),
        ),
        (
            "DATA lv_b(2) TYPE c VALUE 'y' !lv_c TYPE string.\n",
            ("lv_b", 0, 6, &["lv_b", "TYPE", "c", "LENGTH", "2"]),
        ),
    ];
    for (src, row) in cases {
        rejected_for(&run(R15, src, rows(&[row])), R15, "Pattern 5");
    }
    // A `LENGTH` the row adds, in lower case behind a pragma.
    rejected_for(
        &run(
            R15,
            "DATA lv ##P length 5.\n",
            rows(&[("lv", 0, 1, &["lv", "TYPE", "c", "LENGTH", "1"])]),
        ),
        R15,
        "Pattern 5",
    );
    // Without the second `TYPE` the element is rewritten.
    accepted(
        &run(
            R15,
            "DATA lv_b(2) type c VALUE 'y'.\n",
            rows(&[("lv_b", 0, 6, &["lv_b", "type", "c", "LENGTH", "2"])]),
        ),
        "DATA lv_b type c LENGTH 2 VALUE 'y'.\n",
    );
}

#[test]
fn fix_015_chains_pass_with_glued_and_spaced_commas() {
    type Row = (&'static str, usize, usize, &'static [&'static str]);
    let cases: Vec<(&str, Vec<Row>, &str)> = vec![
        // The specification's example as written: a comma glued to N and
        // to t.
        (
            "DATA: lv_a, lv_b(3) TYPE x, lv_c TYPE i.\n",
            vec![
                ("lv_a", 0, 1, &["lv_a", "TYPE", "c", "LENGTH", "1"]),
                ("lv_b", 0, 6, &["lv_b", "TYPE", "x", "LENGTH", "3"]),
            ],
            "DATA: lv_a TYPE c LENGTH 1, lv_b TYPE x LENGTH 3, lv_c TYPE i.\n",
        ),
        // Every row in a chain, each comma glued or spaced.
        (
            "DATA: lv_a, lv_b LENGTH 5 , lv_c(4).\n",
            vec![
                ("lv_a", 0, 1, &["lv_a", "TYPE", "c", "LENGTH", "1"]),
                ("lv_b", 0, 1, &["lv_b", "TYPE", "c"]),
                ("lv_c", 0, 4, &["lv_c", "TYPE", "c", "LENGTH", "4"]),
            ],
            "DATA: lv_a TYPE c LENGTH 1, lv_b TYPE c LENGTH 5 , lv_c TYPE c LENGTH 4.\n",
        ),
        (
            "DATA: lv_a(2) TYPE n, lv_b(3) TYPE p DECIMALS 1 , lv_c(4) TYPE p.\n",
            vec![
                ("lv_a", 0, 6, &["lv_a", "TYPE", "n", "LENGTH", "2"]),
                ("lv_b", 0, 6, &["lv_b", "TYPE", "p", "LENGTH", "3"]),
                (
                    "lv_c",
                    0,
                    6,
                    &["lv_c", "TYPE", "p", "LENGTH", "4", "DECIMALS", "0"],
                ),
            ],
            "DATA: lv_a TYPE n LENGTH 2, lv_b TYPE p LENGTH 3 DECIMALS 1 , lv_c TYPE p LENGTH 4 DECIMALS 0.\n",
        ),
        (
            "DATA: lv_a TYPE x, lv_b TYPE p , lv_c TYPE p DECIMALS 2, lv_d TYPE p LENGTH 6.\n",
            vec![
                ("x", 0, 1, &["x", "LENGTH", "1"]),
                ("p", 0, 1, &["p", "LENGTH", "8", "DECIMALS", "0"]),
                ("p", 1, 1, &["p", "LENGTH", "8"]),
                ("6", 0, 1, &["6", "DECIMALS", "0"]),
            ],
            "DATA: lv_a TYPE x LENGTH 1, lv_b TYPE p LENGTH 8 DECIMALS 0 , lv_c TYPE p LENGTH 8 DECIMALS 2, lv_d TYPE p LENGTH 6 DECIMALS 0.\n",
        ),
        // A comma glued to the `)` of the length and to len.
        (
            "TYPES: ty_a(4), ty_b TYPE p LENGTH 3, ty_c.\n",
            vec![
                ("ty_a", 0, 4, &["ty_a", "TYPE", "c", "LENGTH", "4"]),
                ("3", 0, 1, &["3", "DECIMALS", "0"]),
                ("ty_c", 0, 1, &["ty_c", "TYPE", "c", "LENGTH", "1"]),
            ],
            "TYPES: ty_a TYPE c LENGTH 4, ty_b TYPE p LENGTH 3 DECIMALS 0, ty_c TYPE c LENGTH 1.\n",
        ),
    ];
    for (src, spec, expected) in cases {
        accepted(&run(R15, src, rows(&spec)), expected);
    }
    // A glued token other than a comma after t still fails (after N: the
    // case `DATA lv[ 1 ].` above).
    rejected_for(
        &run(
            R15,
            "DATA: lv_a TYPE x[ 1 ], lv_b.\n",
            rows(&[("x", 0, 1, &["x", "LENGTH", "1"])]),
        ),
        R15,
        "Pattern 5",
    );
}

#[test]
fn fix_015_rejects_wrong_reports_and_results() {
    let src = "DATA lv(5) TYPE p.\n";
    let right: &[&str] = &["lv", "TYPE", "p", "LENGTH", "5", "DECIMALS", "0"];
    let cases: Vec<Plan> = vec![
        // `DECIMALS 0` missing.
        Box::new(rows(&[("lv", 0, 6, &["lv", "TYPE", "p", "LENGTH", "5"])])),
        // The fixed words in another letter case.
        Box::new(rows(&[(
            "lv",
            0,
            6,
            &["lv", "TYPE", "p", "length", "5", "DECIMALS", "0"],
        )])),
        // Another length.
        Box::new(rows(&[(
            "lv",
            0,
            6,
            &["lv", "TYPE", "p", "LENGTH", "8", "DECIMALS", "0"],
        )])),
        // `DECIMALS 0` behind the range: a range too narrow.
        Box::new(rows(&[("lv", 0, 5, &["lv", "TYPE", "LENGTH", "5", "p"])])),
        // N kept instead of written anew.
        Box::new(move |s: &Step| {
            let mut e = rows(&[("lv", 0, 6, right)])(s);
            e[0].with[0] = kept(1, false);
            e
        }),
        // The anchor at `TYPE`.
        Box::new(move |s: &Step| {
            let mut e = rows(&[("lv", 0, 6, right)])(s);
            e[0].anchor = ix(find(s, "TYPE", 0));
            e
        }),
    ];
    for plan in cases {
        rejected(&run(R15, src, plan), R15);
    }
}
