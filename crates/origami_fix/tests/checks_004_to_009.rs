//! The F.3 checks of ABAP-FIX-004, 005, 007, 008 and 009 against
//! docs/REWRITES.md, through the real pipeline (see `checks.rs`): each must
//! accept every rewrite of the specification and reject every excluded
//! form, wrong report and wrong result (W005, statement unchanged).

mod common;

use common::{Plan, accepted, edit, find, ix, kept, new, rejected, rejected_for, run, run_at};
use origami_abap::kinds::{COMMA, LBRACKET, LPAREN, PERIOD, PRAGMA, RBRACKET, RPAREN, WORD};
use origami_fix::{Edit, Item, Step};
use std::ops::Range;

fn text(step: &Step, i: usize) -> String {
    step.token_text(ix(i)).to_ascii_uppercase()
}

fn glued(step: &Step, i: usize) -> bool {
    step.tokens()[i].glued
}

/// The first token after `from` that is a pragma, a period or a comma.
fn stop(step: &Step, from: usize) -> usize {
    (from..step.tokens().len())
        .find(|&k| matches!(step.tokens()[k].kind, PRAGMA | PERIOD | COMMA))
        .expect("a period")
}

// ---- ABAP-FIX-004 -------------------------------------------------------------

const R4: &str = "ABAP-FIX-004";

/// `MOVE S TO D` at `m`, with `TO` at `to` and D up to `z`, as `D = S`.
fn move_edit(step: &Step, m: usize, to: usize, z: usize) -> Edit {
    let mut with: Vec<Item> = (to + 1..z)
        .map(|k| {
            kept(
                k,
                if k == to + 1 {
                    glued(step, m)
                } else {
                    glued(step, k)
                },
            )
        })
        .collect();
    with.push(new(if text(step, to) == "?TO" { "?=" } else { "=" }, false));
    with.extend((m + 1..to).map(|k| kept(k, k != m + 1 && glued(step, k))));
    edit(R4, m, m..z, with)
}

/// The first `MOVE` with the `nth` `TO` or `?TO` after it; D up to the next
/// pragma, period or comma.
fn move_to(nth: usize) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let n = step.tokens().len();
        let m = (0..n)
            .find(|&k| text(step, k).starts_with("MOVE"))
            .expect("MOVE");
        let to = (m + 1..n)
            .filter(|&k| matches!(text(step, k).as_str(), "TO" | "?TO"))
            .nth(nth)
            .expect("TO");
        vec![move_edit(step, m, to, stop(step, to + 1))]
    }
}

#[test]
fn fix_004_examples_pass() {
    let cases = [
        ("MOVE 1 TO ev_result.\n", "ev_result = 1.\n"),
        ("MOVE lo_source ?TO lo_dest.\n", "lo_dest ?= lo_source.\n"),
        (
            "MOVE get_next_date( iv_year = iv_year ) TO ls_result-date.\n",
            "ls_result-date = get_next_date( iv_year = iv_year ).\n",
        ),
        ("MOVE '12' TO ev_start+4(2).\n", "ev_start+4(2) = '12'.\n"),
        (
            "MOVE 'Payload'(111) TO lo_toolbar->text.\n",
            "lo_toolbar->text = 'Payload'(111).\n",
        ),
        ("MOVE a ##NEEDED TO b.\n", "b = a ##NEEDED.\n"),
        (
            "\" status of the view\nMOVE <vim_total_struc> TO zadf_v_config. \" whole line\n",
            "\" status of the view\nzadf_v_config = <vim_total_struc>. \" whole line\n",
        ),
        // A pragma after D stays; targets named like keywords; a
        // statement over two lines; offsets that are not numbers; `->*`,
        // `=>`, a field symbol.
        ("MOVE a TO b ##NEEDED.\n", "b = a ##NEEDED.\n"),
        ("MOVE a TO group.\n", "group = a.\n"),
        ("MOVE a TO\n  b .\n", "b = a .\n"),
        (
            "MOVE a TO lv_x+lv_off(lv_len).\n",
            "lv_x+lv_off(lv_len) = a.\n",
        ),
        ("MOVE a TO lv_x(*).\n", "lv_x(*) = a.\n"),
        (
            "MOVE zcl_c=>c_max TO lr_ref->*.\n",
            "lr_ref->* = zcl_c=>c_max.\n",
        ),
        ("MOVE a TO <ls_x>-comp.\n", "<ls_x>-comp = a.\n"),
        ("move a ?to b.\n", "b ?= a.\n"),
        // A comment after `TO` goes to the last token of S; Z is not glued.
        ("MOVE a TO \" c\n  b .\n", "b = a \" c\n  .\n"),
        // A comment line in front of `TO` leads D.
        ("MOVE a\n  \" c\n  TO b.\n", "  \" c\nb = a.\n"),
    ];
    for (src, expected) in cases {
        accepted(&run(R4, src, move_to(0)), expected);
    }
    // `to` inside a call bracket is not at depth 0.
    accepted(
        &run(R4, "MOVE m( to = 1 ) TO b.\n", move_to(1)),
        "b = m( to = 1 ).\n",
    );
}

#[test]
fn fix_004_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        ("MOVE: a TO b, c TO d.\n", 0),
        ("MOVE a TO: b, c.\n", 0),
        ("MOVE EXACT a TO b.\n", 0),
        ("MOVE a TO b PERCENTAGE 50.\n", 0),
        ("MOVE a TO lt_tab[ 1 ]-comp.\n", 0),
        ("MOVE a TO lo_obj->get( )->attr.\n", 0),
        ("MOVE a TO DATA(b).\n", 0),
        ("MOVE to TO b.\n", 1),
        ("MOVE a TO to.\n", 0),
        ("MOVE-CORRESPONDING a TO b.\n", 0),
        // A pragma in front of `MOVE` makes it not the first token.
        ("##NEEDED MOVE a TO b.\n", 0),
        // The target is a literal, or a number: its head is no name.
        ("MOVE a TO 'b'.\n", 0),
        ("MOVE a TO 1.\n", 0),
        ("MOVE a TO -1.\n", 0),
        // A glued bracket holds only words and literals: no inner bracket.
        ("MOVE a TO x(a(b)).\n", 0),
        // The `TO` in the plain bracket is at depth 1, so the first is T;
        // what follows it is no data object.
        ("MOVE a TO b + ( c TO d ).\n", 0),
    ];
    for (src, nth) in cases {
        rejected(&run(R4, src, move_to(nth)), R4);
    }
    // A pragma between `TO` and the target, taken as the target's start.
    rejected(
        &run(R4, "MOVE a TO ##P b.\n", |s| {
            let (m, to) = (find(s, "MOVE", 0), find(s, "TO", 0));
            vec![move_edit(s, m, to, find(s, ".", 0))]
        }),
        R4,
    );
}

#[test]
fn fix_004_rejects_wrong_reports_and_results() {
    let src = "MOVE lo->a TO b ##NEEDED.\n";
    let at = |s: &Step| (find(s, "MOVE", 0), find(s, "TO", 0), find(s, "##NEEDED", 0));
    let cases: [Plan; 5] = [
        // `?=` for `TO`.
        Box::new(move |s| {
            let (m, to, z) = at(s);
            let mut e = move_edit(s, m, to, z);
            e.with[1] = new("?=", false);
            vec![e]
        }),
        // S and D in the order of the input: `a = b`.
        Box::new(move |s| {
            let (m, to, z) = at(s);
            let mut with: Vec<Item> = (m + 1..to).map(|k| Item::keep(s, k)).collect();
            with[0] = kept(m + 1, false);
            with.push(new("=", false));
            with.extend((to + 1..z).map(|k| Item::keep(s, k)));
            vec![edit(R4, m, m..z, with)]
        }),
        // A token of S removed: `b = lo`.
        Box::new(move |s| {
            let (m, to, z) = at(s);
            let mut e = move_edit(s, m, to, z);
            e.with.truncate(3);
            vec![e]
        }),
        // A range too wide: the pragma after D in it, kept.
        Box::new(move |s| {
            let (m, to, z) = at(s);
            let mut e = move_edit(s, m, to, z);
            e.range.end = z + 1;
            e.with.push(Item::keep(s, z));
            vec![e]
        }),
        // `TO` kept and moved instead of `=`.
        Box::new(move |s| {
            let (m, to, z) = at(s);
            let mut e = move_edit(s, m, to, z);
            e.with[1] = kept(to, false);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R4, src, plan), R4);
    }
    // The first token of S glued to `=`: `b ='a'`.
    rejected(
        &run(R4, "MOVE 'a' TO b.\n", |s| {
            let (m, to) = (find(s, "MOVE", 0), find(s, "TO", 0));
            let mut e = move_edit(s, m, to, to + 2);
            e.with[2] = kept(m + 1, true);
            vec![e]
        }),
        R4,
    );
    // A range too narrow: D cut after its head.
    rejected(
        &run(R4, "MOVE a TO lo->b.\n", |s| {
            let (m, to) = (find(s, "MOVE", 0), find(s, "TO", 0));
            vec![move_edit(s, m, to, to + 2)]
        }),
        R4,
    );
}

/// A chain element with the comma after it (`None` for the last).
type Element = (Range<usize>, Option<usize>);

/// The elements of the chain `K: e1, e2, …` of the first statement, after
/// its colon: the token ranges between the commas outside brackets, each
/// with the comma after it.
fn chain_elements(step: &Step) -> (usize, Vec<Element>) {
    let r = step.statements[0].clone();
    let k = r.start;
    let period = r.end - 1;
    let mut from = k + 2;
    let mut depth = 0;
    let mut out = Vec::new();
    for c in k + 2..period {
        match step.tokens()[c].kind {
            LPAREN | LBRACKET => depth += 1,
            RPAREN | RBRACKET => depth -= 1,
            COMMA if depth == 0 => {
                out.push((from..c, Some(c)));
                from = c + 1;
            }
            _ => {}
        }
    }
    out.push((from..period, None));
    (k, out)
}

/// `MOVE: S1 TO D1, S2 TO D2, …` (the first statement) as `D1 = S1. D2 =
/// S2. …` (section "Chains"), each T the first `TO` or `?TO` of its
/// element.
fn move_chain(step: &Step) -> Vec<Edit> {
    let (m, elements) = chain_elements(step);
    let mut with = Vec::new();
    let mut end = m;
    for (n, (e, comma)) in elements.into_iter().enumerate() {
        let to = e
            .clone()
            .find(|&k| matches!(text(step, k).as_str(), "TO" | "?TO"))
            .expect("TO");
        with.extend((to + 1..e.end).map(|k| {
            kept(
                k,
                if k == to + 1 {
                    n == 0 && glued(step, m)
                } else {
                    glued(step, k)
                },
            )
        }));
        with.push(new(if text(step, to) == "?TO" { "?=" } else { "=" }, false));
        with.extend((e.start..to).map(|k| kept(k, k != e.start && glued(step, k))));
        if let Some(c) = comma {
            with.push(Item::converted(step, c));
        }
        end = e.end;
    }
    vec![edit(R4, m, m..end, with)]
}

#[test]
fn fix_004_chains_pass() {
    let cases = [
        ("MOVE: a TO b, c TO d.\n", "b = a. d = c.\n"),
        (
            "MOVE: view_action TO maint_mode, \" mode\n      corr_number TO corr_nbr.\n",
            "maint_mode = view_action. \" mode\n      corr_nbr = corr_number.\n",
        ),
        // Three elements, `?TO`, calls, offsets, components; a comment line
        // in front of `MOVE` and one behind the period; lower case; no
        // blanks around the colon and the commas.
        (
            "MOVE: a ?TO b, get( x ) TO c-d, 'x' TO e+1(2).\n",
            "b ?= a. c-d = get( x ). e+1(2) = 'x'.\n",
        ),
        (
            "\" copy\nMOVE: a TO b, c TO d. \" end\n",
            "\" copy\nb = a. d = c. \" end\n",
        ),
        ("move: a to b, c to d.\n", "b = a. d = c.\n"),
        ("MOVE:a TO b,c TO d.\n", "b = a. d = c.\n"),
    ];
    for (src, expected) in cases {
        accepted(&run(R4, src, move_chain), expected);
    }
}

#[test]
fn fix_004_rejects_chains_the_specification_does_not_rewrite() {
    for src in [
        // A chain of one is ABAP-FIX-003's; the colon after `EXACT`;
        // another colon.
        "MOVE: a TO b.\n",
        "MOVE EXACT: a TO b, c TO d.\n",
        "MOVE: a TO b, c TO d: e.\n",
        // An element that fails conditions 3 to 5.
        "MOVE: EXACT a TO b, c TO d.\n",
        "MOVE: a TO b, c TO lt_tab[ 1 ]-x.\n",
        "MOVE: a TO b, c TO d PERCENTAGE 5.\n",
        "MOVE: to TO b, c TO d.\n",
        "MOVE: a TO b, TO d.\n",
        "MOVE: a TO DATA(b), c TO d.\n",
        // A pragma; a comment line in front of an element; a comment inside
        // an element.
        "MOVE: a TO b ##NEEDED, c TO d.\n",
        "MOVE: a TO b,\n  \" c\n  c TO d.\n",
        "MOVE: a TO b, c \" c\n  TO d .\n",
        // A comma inside a bracket.
        "MOVE: m( a = 1, b = 2 ) TO b, c TO d.\n",
    ] {
        rejected_for(&run(R4, src, move_chain), R4, "Chains");
    }
    // The colon after `TO`: `MOVE a TO: b, c.` as `b = a. c = a.`.
    rejected(
        &run(R4, "MOVE a TO: b, c.\n", |s| {
            let (m, to) = (find(s, "MOVE", 0), find(s, "TO", 0));
            let with = vec![
                kept(to + 2, false),
                new("=", false),
                kept(m + 1, false),
                Item::converted(s, to + 3),
                kept(to + 4, false),
                new("=", false),
                new("a", false),
            ];
            vec![edit(R4, m, m..to + 5, with)]
        }),
        R4,
    );
}

#[test]
fn fix_004_rejects_wrong_chain_reports() {
    let src = "MOVE: a TO b, c TO d, e TO f.\n";
    let at = |s: &Step, t: &str, nth: usize| find(s, t, nth);
    let cases: [Plan; 6] = [
        // Partial: the last element left as written behind its comma.
        Box::new(move |s| {
            let mut e = move_chain(s).remove(0);
            let c = at(s, ",", 1);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with.truncate(p);
            e.range.end = c;
            vec![e]
        }),
        // A comma kept as a comma.
        Box::new(move |s| {
            let mut e = move_chain(s).remove(0);
            let c = at(s, ",", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with[p] = Item::keep(s, c);
            vec![e]
        }),
        // A new period in the place of a comma.
        Box::new(move |s| {
            let mut e = move_chain(s).remove(0);
            let c = at(s, ",", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with[p] = new(".", true);
            vec![e]
        }),
        // The first item of a later element glued.
        Box::new(move |s| {
            let mut e = move_chain(s).remove(0);
            let d = at(s, "d", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(d)).unwrap();
            e.with[p] = kept(d, true);
            vec![e]
        }),
        // One edit per element: the commas stay (`b = a, d = c, f = e.`).
        Box::new(move |s| {
            let (m, c1, c2) = (at(s, "MOVE", 0), at(s, ",", 0), at(s, ",", 1));
            let element = |from: usize, to: usize, end: usize, anchor: usize| {
                let with = vec![kept(to + 1, false), new("=", false), kept(from, false)];
                edit(R4, anchor, anchor..end, with)
            };
            vec![
                element(m + 2, m + 3, c1, m),
                element(c1 + 1, c1 + 2, c2, c1 + 1),
                element(c2 + 1, c2 + 2, c2 + 4, c2 + 1),
            ]
        }),
        // Anchored at the colon.
        Box::new(move |s| {
            let mut e = move_chain(s).remove(0);
            e.anchor = ix(1);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run(R4, src, plan), R4);
    }
}

// ---- ABAP-FIX-005 -------------------------------------------------------------

const R5: &str = "ABAP-FIX-005";

/// The statement at `k` with J, the `nth` word `j` after it, in the form
/// `long` or not: A is k + 1 .. J, B up to the next pragma, period or comma.
fn calc_edit(step: &Step, k: usize, j: usize, long: bool) -> Edit {
    let (word, z) = (text(step, k), stop(step, j + 1));
    let (assign, op) = match word.as_str() {
        "ADD" => ("+=", "+"),
        "SUBTRACT" => ("-=", "-"),
        "MULTIPLY" => ("*=", "*"),
        _ => ("/=", "/"),
    };
    let (a, b) = (k + 1..j, j + 1..z);
    let (d, s) = if matches!(word.as_str(), "ADD" | "SUBTRACT") {
        (b, a)
    } else {
        (a, b)
    };
    let mut with: Vec<Item> = d
        .clone()
        .map(|i| {
            kept(
                i,
                if i == d.start {
                    glued(step, k)
                } else {
                    glued(step, i)
                },
            )
        })
        .collect();
    if long {
        with.push(new("=", false));
        with.extend(
            d.clone()
                .map(|i| new(step.token_text(ix(i)), i != d.start && glued(step, i))),
        );
        with.push(new(op, false));
    } else {
        with.push(new(assign, false));
    }
    with.extend(s.clone().map(|i| kept(i, i != s.start && glued(step, i))));
    edit(R5, k, k..z, with)
}

/// Every statement whose first token is `ADD`, `SUBTRACT`, `MULTIPLY` or
/// `DIVIDE`, with the next token `j` (letter case included) after it.
fn calc(j: &'static str, long: bool) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        step.statements
            .iter()
            .filter(|r| {
                matches!(
                    text(step, r.start).as_str(),
                    "ADD" | "SUBTRACT" | "MULTIPLY" | "DIVIDE"
                )
            })
            .map(|r| {
                let j = (r.start + 1..r.end)
                    .find(|&i| step.token_text(ix(i)) == j)
                    .expect("J");
                calc_edit(step, r.start, j, long)
            })
            .collect()
    }
}

#[test]
fn fix_005_examples_pass_from_7_54() {
    let cases = [
        (
            "ADD 1 TO ls_struc-component.\n",
            "TO",
            "ls_struc-component += 1.\n",
        ),
        (
            "SUBTRACT lo_typedesc->length FROM lv_length.\n",
            "FROM",
            "lv_length -= lo_typedesc->length.\n",
        ),
        ("MULTIPLY iv_value BY 2.\n", "BY", "iv_value *= 2.\n"),
        (
            "DIVIDE lv_value BY zcl_c=>factor.\n",
            "BY",
            "lv_value /= zcl_c=>factor.\n",
        ),
        ("ADD 1 TO lv_date+4(2).\n", "TO", "lv_date+4(2) += 1.\n"),
        (
            "SUBTRACT 255 FROM bytes_remain. \" Solix has length 255\n",
            "FROM",
            "bytes_remain -= 255. \" Solix has length 255\n",
        ),
        // Literals, field symbols, `->`, a pragma after the last operand,
        // targets named like keywords, several statements on one line.
        ("ADD '0.1' TO <fs>-x.\n", "TO", "<fs>-x += '0.1'.\n"),
        (
            "ADD -1 TO sy-subrc ##NEEDED.\n",
            "TO",
            "sy-subrc += -1 ##NEEDED.\n",
        ),
        ("ADD 1 TO index.\n", "TO", "index += 1.\n"),
        ("MULTIPLY by BY 2.\n", "BY", "by *= 2.\n"),
        ("ADD 1 TO a. ADD 2 TO b.\n", "TO", "a += 1. b += 2.\n"),
        ("add 1 to lo->x.\n", "to", "lo->x += 1.\n"),
        // A comment line in front of J leads the next kept token.
        (
            "MULTIPLY a\n  \" c\n  BY 2.\n",
            "BY",
            "a *=\n  \" c\n  2.\n",
        ),
    ];
    for release in ["7.54", "7.58", "8.16"] {
        for (src, j, expected) in cases {
            accepted(&run_at(R5, src, Some(release), calc(j, false)), expected);
        }
    }
}

#[test]
fn fix_005_examples_pass_below_7_54_and_without_a_release() {
    let cases = [
        (
            "ADD 1 TO lv_date+4(2).\n",
            "TO",
            "lv_date+4(2) = lv_date+4(2) + 1.\n",
        ),
        (
            "MULTIPLY iv_value BY 2.\n",
            "BY",
            "iv_value = iv_value * 2.\n",
        ),
        (
            "SUBTRACT lo->length FROM lv_length.\n",
            "FROM",
            "lv_length = lv_length - lo->length.\n",
        ),
        (
            "DIVIDE lv_value BY zcl_c=>factor.\n",
            "BY",
            "lv_value = lv_value / zcl_c=>factor.\n",
        ),
        ("ADD 1 TO lo->x-y.\n", "TO", "lo->x-y = lo->x-y + 1.\n"),
    ];
    for release in [None, Some("7.53"), Some("7.02")] {
        for (src, j, expected) in cases {
            accepted(&run_at(R5, src, release, calc(j, true)), expected);
        }
    }
}

#[test]
fn fix_005_rejects_the_form_of_the_other_release() {
    let src = "ADD 1 TO x.\n";
    for release in ["7.54", "7.58"] {
        rejected(&run_at(R5, src, Some(release), calc("TO", true)), R5);
    }
    for release in [None, Some("7.53")] {
        rejected(&run_at(R5, src, release, calc("TO", false)), R5);
    }
}

#[test]
fn fix_005_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        ("ADD: retcode TO rc, 1 TO count.\n", "TO"),
        ("ADD 10 TO: a, b.\n", "TO"),
        ("ADD n1 THEN n2 UNTIL nz GIVING m.\n", "THEN"),
        ("ADD n1 THEN n2 UNTIL nz TO m.\n", "TO"),
        ("ADD a + b TO c.\n", "TO"),
        ("ADD get( ) TO c.\n", "TO"),
        ("DIVIDE a BY get( ).\n", "BY"),
        ("ADD a TO lt_tab[ 1 ]-x.\n", "TO"),
        ("ADD 1 ##NEEDED TO x.\n", "TO"),
        // The wrong word J for the keyword.
        ("SUBTRACT 1 TO x.\n", "TO"),
        ("ADD 1 BY x.\n", "BY"),
        // A target that is no data object with a word as its head.
        ("ADD 1 TO 'x'.\n", "TO"),
        ("MULTIPLY 'x' BY 2.\n", "BY"),
        ("MULTIPLY 2 BY x.\n", "BY"),
        ("ADD 1 TO 2.\n", "TO"),
        ("SUBTRACT 1 FROM +x.\n", "FROM"),
        // A glued bracket with an inner bracket or a pragma, in the target
        // or the source.
        ("ADD 1 TO x(a(b)).\n", "TO"),
        ("ADD x(a(b)) TO y.\n", "TO"),
        ("ADD x(##P) TO y.\n", "TO"),
        ("ADD 1 TO DATA(x).\n", "TO"),
        // Something after the second operand.
        ("ADD 1 TO x PERCENTAGE 5.\n", "TO"),
    ];
    for (src, j) in cases {
        rejected(&run_at(R5, src, Some("7.58"), calc(j, false)), R5);
    }
    // Not the four statements: the rule takes the keyword for `ADD`.
    for src in ["ADD-CORRESPONDING a TO b.\n", "##P ADD 1 TO x.\n"] {
        rejected(
            &run_at(R5, src, Some("7.58"), |s| {
                let j = find(s, "TO", 0);
                let k = (0..j).rfind(|&k| s.tokens()[k].kind != PRAGMA).unwrap();
                let k = (0..=k).find(|&i| s.tokens()[i].kind == WORD).unwrap();
                let mut e = calc_edit(s, k, j, false);
                e.with[1] = new("+=", false);
                vec![e]
            }),
            R5,
        );
    }
}

#[test]
fn fix_005_rejects_wrong_reports_and_results() {
    let at = |s: &Step| (find(s, "MULTIPLY", 0), find(s, "BY", 0));
    let src = "MULTIPLY lv_date+4(2) BY 2 ##NEEDED.\n";
    let cases: [(Option<&str>, Plan); 7] = [
        // The wrong operator.
        (
            Some("7.54"),
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, false);
                e.with[4] = new("+=", false);
                vec![e]
            }),
        ),
        // Target and source swapped: `2 *= lv_date+4(2)`.
        (
            Some("7.54"),
            Box::new(move |s| {
                let (k, j) = at(s);
                let z = find(s, "##NEEDED", 0);
                let mut with = vec![kept(j + 1, false), new("*=", false)];
                with.extend((k + 1..j).map(|i| kept(i, i != k + 1 && glued(s, i))));
                vec![edit(R5, k, k..z, with)]
            }),
        ),
        // A range too wide: the pragma kept in it.
        (
            Some("7.54"),
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, false);
                e.range.end += 1;
                e.with.push(Item::keep(s, e.range.end - 1));
                vec![e]
            }),
        ),
        // A token of the target removed.
        (
            Some("7.54"),
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, false);
                e.with.remove(3);
                e.with.remove(2);
                e.with.remove(1);
                vec![e]
            }),
        ),
        // The long form: a copy with the wrong glue (`lv_date+4 (2)`).
        (
            None,
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, true);
                e.with[6] = new("(", false);
                vec![e]
            }),
        ),
        // The long form without the copy.
        (
            None,
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, true);
                e.with.drain(5..9);
                vec![e]
            }),
        ),
        // The long form with the copy in another letter case.
        (
            None,
            Box::new(move |s| {
                let (k, j) = at(s);
                let mut e = calc_edit(s, k, j, true);
                e.with[5] = new("LV_DATE+4", false);
                vec![e]
            }),
        ),
    ];
    for (release, plan) in cases {
        rejected(&run_at(R5, src, release, plan), R5);
    }
}

/// `K: A1 J B1, A2 J B2, …` (the first statement) as each element's
/// "After" in the form `long` or not, each comma kept as a period (section
/// "Chains"); J the first `TO`, `FROM` or `BY` of each element.
fn calc_chain(long: bool) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let (k, elements) = chain_elements(step);
        let word = text(step, k);
        let (assign, op) = match word.as_str() {
            "ADD" => ("+=", "+"),
            "SUBTRACT" => ("-=", "-"),
            "MULTIPLY" => ("*=", "*"),
            _ => ("/=", "/"),
        };
        let mut with = Vec::new();
        let mut end = k;
        for (n, (e, comma)) in elements.into_iter().enumerate() {
            let j = e
                .clone()
                .find(|&i| matches!(text(step, i).as_str(), "TO" | "FROM" | "BY"))
                .expect("J");
            let (a, b) = (e.start..j, j + 1..e.end);
            let (d, s) = if matches!(word.as_str(), "ADD" | "SUBTRACT") {
                (b, a)
            } else {
                (a, b)
            };
            with.extend(d.clone().map(|i| {
                kept(
                    i,
                    if i == d.start {
                        n == 0 && glued(step, k)
                    } else {
                        glued(step, i)
                    },
                )
            }));
            if long {
                with.push(new("=", false));
                with.extend(
                    d.clone()
                        .map(|i| new(step.token_text(ix(i)), i != d.start && glued(step, i))),
                );
                with.push(new(op, false));
            } else {
                with.push(new(assign, false));
            }
            with.extend(s.clone().map(|i| kept(i, i != s.start && glued(step, i))));
            if let Some(c) = comma {
                with.push(Item::converted(step, c));
            }
            end = e.end;
        }
        vec![edit(R5, k, k..end, with)]
    }
}

#[test]
fn fix_005_chains_pass() {
    let cases = [
        (
            "ADD: retcode TO rc, 1 TO count.\n",
            "rc += retcode. count += 1.\n",
            "rc = rc + retcode. count = count + 1.\n",
        ),
        (
            "SUBTRACT: a FROM b, 1 FROM c-d.\n",
            "b -= a. c-d -= 1.\n",
            "b = b - a. c-d = c-d - 1.\n",
        ),
        (
            "MULTIPLY: a BY 2, lv_x+1(2) BY b, c BY d.\n",
            "a *= 2. lv_x+1(2) *= b. c *= d.\n",
            "a = a * 2. lv_x+1(2) = lv_x+1(2) * b. c = c * d.\n",
        ),
        (
            "DIVIDE: a BY zcl=>c, lo->b BY 2. \" end\n",
            "a /= zcl=>c. lo->b /= 2. \" end\n",
            "a = a / zcl=>c. lo->b = lo->b / 2. \" end\n",
        ),
        (
            "\" more\nADD: 1 TO a, \" one\n  2 TO b.\n",
            "\" more\na += 1. \" one\n  b += 2.\n",
            "\" more\na = a + 1. \" one\n  b = b + 2.\n",
        ),
    ];
    for (src, short, long) in cases {
        for release in ["7.54", "7.58"] {
            accepted(&run_at(R5, src, Some(release), calc_chain(false)), short);
        }
        for release in [None, Some("7.53")] {
            accepted(&run_at(R5, src, release, calc_chain(true)), long);
        }
        // The form of the other release.
        rejected(&run_at(R5, src, Some("7.54"), calc_chain(true)), R5);
        rejected(&run_at(R5, src, None, calc_chain(false)), R5);
    }
}

#[test]
fn fix_005_rejects_chains_the_specification_does_not_rewrite() {
    for src in [
        // A chain of one; another colon.
        "ADD: 1 TO a.\n",
        "ADD: 1 TO a, 2 TO b: c.\n",
        // An element that fails conditions 3 and 4.
        "ADD: a + b TO c, 1 TO d.\n",
        "ADD: 1 TO a, get( ) TO d.\n",
        "ADD: 1 TO a, 2 TO lt_tab[ 1 ]-x.\n",
        "ADD: 1 TO a, 2 TO 3.\n",
        "SUBTRACT: 1 TO a, 2 FROM b.\n",
        "ADD: 1 TO a, 2 TO b PERCENTAGE 5.\n",
        "ADD: 1 TO a, TO b.\n",
        // A pragma; comments inside.
        "ADD: 1 TO a ##NEEDED, 2 TO b.\n",
        "ADD: 1 TO a,\n  \" c\n  2 TO b.\n",
        "ADD: 1 \" c\n  TO a , 2 TO b.\n",
        // A comma inside a bracket.
        "ADD: x(a, b) TO c, 1 TO d.\n",
    ] {
        rejected_for(
            &run_at(R5, src, Some("7.58"), calc_chain(false)),
            R5,
            "Chains",
        );
    }
    // The colon after `TO`: `ADD 10 TO: a, b.` as `a += 10. b += 10.`.
    rejected(
        &run_at(R5, "ADD 10 TO: a, b.\n", Some("7.58"), |s| {
            let (k, to) = (find(s, "ADD", 0), find(s, "TO", 0));
            let with = vec![
                kept(to + 2, false),
                new("+=", false),
                kept(k + 1, false),
                Item::converted(s, to + 3),
                kept(to + 4, false),
                new("+=", false),
                new("10", false),
            ];
            vec![edit(R5, k, k..to + 5, with)]
        }),
        R5,
    );
}

#[test]
fn fix_005_rejects_wrong_chain_reports() {
    let src = "ADD: 1 TO a, 2 TO b, 3 TO c.\n";
    let cases: [Plan; 4] = [
        // Partial: the last element left behind its comma.
        Box::new(|s| {
            let mut e = calc_chain(false)(s).remove(0);
            let c = find(s, ",", 1);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with.truncate(p);
            e.range.end = c;
            vec![e]
        }),
        // A comma kept as a comma.
        Box::new(|s| {
            let mut e = calc_chain(false)(s).remove(0);
            let c = find(s, ",", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(c)).unwrap();
            e.with[p] = Item::keep(s, c);
            vec![e]
        }),
        // The operator of another keyword in one element.
        Box::new(|s| {
            let mut e = calc_chain(false)(s).remove(0);
            let p = e
                .with
                .iter()
                .rposition(|x| matches!(x, Item::New { .. }))
                .unwrap();
            e.with[p] = new("-=", false);
            vec![e]
        }),
        // The first item of a later element glued.
        Box::new(|s| {
            let mut e = calc_chain(false)(s).remove(0);
            let b = find(s, "b", 0);
            let p = e.with.iter().position(|x| x.kept() == Some(b)).unwrap();
            e.with[p] = kept(b, true);
            vec![e]
        }),
    ];
    for plan in cases {
        rejected(&run_at(R5, src, Some("7.58"), plan), R5);
    }
}

// ---- ABAP-FIX-007 -------------------------------------------------------------

const R7: &str = "ABAP-FIX-007";

/// The `(` that are not glued, and the `)` that closes the one at `l`.
fn plain(step: &Step) -> Vec<usize> {
    (0..step.tokens().len())
        .filter(|&i| step.tokens()[i].kind == LPAREN && !glued(step, i))
        .collect()
}

fn closer(step: &Step, l: usize) -> usize {
    let mut depth = 0;
    for k in l.. {
        match step.tokens()[k].kind {
            LPAREN => depth += 1,
            RPAREN => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    unreachable!()
}

/// Removes the pairs of the unglued `(` at `nths` (counted from 0): two
/// edits each.
fn unbracket(nths: &'static [usize]) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let all = plain(step);
        nths.iter()
            .flat_map(|&n| {
                let l = all[n];
                let m = closer(step, l);
                [
                    edit(R7, l, l..l + 1, Vec::new()),
                    edit(R7, m, m..m + 1, Vec::new()),
                ]
            })
            .collect()
    }
}

#[test]
fn fix_007_examples_pass() {
    let cases: [(&str, &[usize], &str); 17] = [
        (
            "IF ( sy-subrc <> 0 ).\nENDIF.\n",
            &[0],
            "IF sy-subrc <> 0.\nENDIF.\n",
        ),
        (
            "ELSEIF ( a = b AND c = d ).\n",
            &[0],
            "ELSEIF a = b AND c = d.\n",
        ),
        (
            "IF ( response IS NOT INITIAL AND ( status = 200 OR status = 201 ) ).\nENDIF.\n",
            &[0],
            "IF response IS NOT INITIAL AND ( status = 200 OR status = 201 ).\nENDIF.\n",
        ),
        (
            "IF ( lo_obj->is_valid( ) ).\nENDIF.\n",
            &[0],
            "IF lo_obj->is_valid( ).\nENDIF.\n",
        ),
        (
            "DELETE result WHERE ( status GE 200 AND status LT 300 ).\n",
            &[0],
            "DELETE result WHERE status GE 200 AND status LT 300.\n",
        ),
        (
            "LOOP AT itab INTO wa WHERE ( a = 1 ) GROUP BY wa-b INTO DATA(group).\nENDLOOP.\n",
            &[0],
            "LOOP AT itab INTO wa WHERE a = 1 GROUP BY wa-b INTO DATA(group).\nENDLOOP.\n",
        ),
        (
            "SELECT id FROM t WHERE ( id >= 1 AND id <= 4 ) INTO TABLE @it.\n",
            &[0],
            "SELECT id FROM t WHERE id >= 1 AND id <= 4 INTO TABLE @it.\n",
        ),
        (
            "x = COND #( WHEN ( a = b ) THEN 1 ELSE 2 ).\n",
            &[0],
            "x = COND #( WHEN a = b THEN 1 ELSE 2 ).\n",
        ),
        (
            "x = xsdbool( ( a < b ) ).\n",
            &[0],
            "x = xsdbool( a < b ).\n",
        ),
        (
            "IF ( a = xsdbool( ( b < c ) ) ).\nENDIF.\n",
            &[0, 1],
            "IF a = xsdbool( b < c ).\nENDIF.\n",
        ),
        (
            "IF ( \" still needed?\n             a = b ).\nENDIF.\n",
            &[0],
            "IF \" still needed?\n             a = b.\nENDIF.\n",
        ),
        // A pragma after the brackets; other openers.
        (
            "IF ( a = b ) ##NEEDED.\nENDIF.\n",
            &[0],
            "IF a = b ##NEEDED.\nENDIF.\n",
        ),
        ("CHECK ( a = b ).\n", &[0], "CHECK a = b.\n"),
        (
            "ASSERT ID g CONDITION ( a = b ).\n",
            &[0],
            "ASSERT ID g CONDITION a = b.\n",
        ),
        (
            "WAIT UNTIL ( a = b ) UP TO 5 SECONDS.\n",
            &[0],
            "WAIT UNTIL a = b UP TO 5 SECONDS.\n",
        ),
        (
            "SELECT a FROM t GROUP BY a HAVING ( a > 1 ) INTO TABLE @lt.\n",
            &[0],
            "SELECT a FROM t GROUP BY a HAVING a > 1 INTO TABLE @lt.\n",
        ),
        // A comment in front of the `)` leads the period, which is not
        // glued.
        (
            "IF ( a = b\n     \" c\n   ) .\nENDIF.\n",
            &[0],
            "IF a = b\n     \" c\n   .\nENDIF.\n",
        ),
    ];
    for (src, nths, expected) in cases {
        accepted(&run(R7, src, unbracket(nths)), expected);
    }
}

#[test]
fn fix_007_rejects_what_the_specification_does_not_rewrite() {
    let cases: [(&str, usize); 17] = [
        // The specification's "Not rewritten" and excluded forms.
        ("IF ( a = b ) AND ( c = d ).\nENDIF.\n", 0),
        ("IF ( a = b ) AND ( c = d ).\nENDIF.\n", 1),
        ("IF a = b AND ( c = d OR e = f ).\nENDIF.\n", 0),
        ("IF ( a + b ) = c.\nENDIF.\n", 0),
        ("IF NOT ( a = b ).\nENDIF.\n", 0),
        ("IF ( ( a = b ) ).\nENDIF.\n", 0),
        ("IF ( ( a = b ) ).\nENDIF.\n", 1),
        ("LOOP AT itab INTO wa WHERE ( lv_cond ).\nENDLOOP.\n", 0),
        ("x = VALUE #( FOR w IN itab WHERE ( a = 1 ) ( w ) ).\n", 0),
        ("x = FILTER #( t WHERE ( a = 1 ) ).\n", 0),
        (
            "SELECT * FROM t WHERE a IN ( SELECT b FROM u WHERE ( c = 1 ) ) INTO TABLE @lt.\n",
            1,
        ),
        ("CHECK: ( a = b ).\n", 0),
        // Out of scope: a macro call, `WHEN` of `CASE`.
        ("zmacro ( a = b ).\n", 0),
        ("CASE x.\n  WHEN ( a ).\nENDCASE.\n", 0),
        // No region: a method call argument, an assignment.
        ("lo->m( ( a = b ) ).\n", 0),
        ("x = ( a + b ).\n", 0),
        // The region goes on after the `)`: a pragma, then an operand.
        ("IF ( a = b ) ##P OR c = d.\nENDIF.\n", 0),
    ];
    for (src, nth) in cases {
        let plan = move |s: &Step| {
            let l = plain(s)[nth];
            let m = closer(s, l);
            vec![
                edit(R7, l, l..l + 1, Vec::new()),
                edit(R7, m, m..m + 1, Vec::new()),
            ]
        };
        rejected(&run(R7, src, plan), R7);
    }
}

#[test]
fn fix_007_rejects_wrong_reports_and_results() {
    let src = "IF ( a = b AND ( c = d ) ).\nENDIF.\n";
    let cases: [Plan; 4] = [
        // One edit from L to M, C kept.
        Box::new(|s| {
            let l = plain(s)[0];
            let m = closer(s, l);
            let with = (l + 1..m).map(|k| Item::keep(s, k)).collect();
            vec![edit(R7, l, l..m + 1, with)]
        }),
        // The outer `(` with the inner `)`: the brackets stay balanced.
        Box::new(|s| {
            let l = plain(s)[0];
            let m = closer(s, plain(s)[1]);
            vec![
                edit(R7, l, l..l + 1, Vec::new()),
                edit(R7, m, m..m + 1, Vec::new()),
            ]
        }),
        // A range of two tokens: L and the token after it, kept.
        Box::new(|s| {
            let l = plain(s)[0];
            let m = closer(s, l);
            vec![
                edit(R7, l, l..l + 2, vec![kept(l + 1, false)]),
                edit(R7, m, m..m + 1, Vec::new()),
            ]
        }),
        // The anchor of M's edit is the token before it.
        Box::new(|s| {
            let l = plain(s)[0];
            let m = closer(s, l);
            vec![
                edit(R7, l, l..l + 1, Vec::new()),
                edit(R7, m - 1, m - 1..m + 1, vec![kept(m - 1, false)]),
            ]
        }),
    ];
    for plan in cases {
        rejected(&run(R7, src, plan), R7);
    }
}

// ---- ABAP-FIX-008 -------------------------------------------------------------

const R8: &str = "ABAP-FIX-008";

/// Removes the `EXPORTING` (any case) at `nths`, counted from 0.
fn exporting(nths: &'static [usize]) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let all: Vec<usize> = (0..step.tokens().len())
            .filter(|&i| text(step, i) == "EXPORTING")
            .collect();
        nths.iter()
            .map(|&n| edit(R8, all[n], all[n]..all[n] + 1, Vec::new()))
            .collect()
    }
}

#[test]
fn fix_008_examples_pass() {
    let cases: [(&str, &[usize], &str); 14] = [
        (
            "lo_obj->m( EXPORTING a = 1 ).\n",
            &[0],
            "lo_obj->m( a = 1 ).\n",
        ),
        (
            "x = get( EXPORTING a = get( EXPORTING b = 1 ) ).\n",
            &[0, 1],
            "x = get( a = get( b = 1 ) ).\n",
        ),
        (
            "CALL METHOD lo_obj->m( EXPORTING a = 1 ).\n",
            &[0],
            "CALL METHOD lo_obj->m( a = 1 ).\n",
        ),
        (
            "lo_obj->m( EXPORTING a = n( IMPORTING b = c ) ).\n",
            &[0],
            "lo_obj->m( a = n( IMPORTING b = c ) ).\n",
        ),
        (
            "lo_obj->m(\n  EXPORTING\n    iv_a = 1\n    iv_b = 2 ).\n",
            &[0],
            "lo_obj->m(\n\n    iv_a = 1\n    iv_b = 2 ).\n",
        ),
        // Static calls, chained calls, a call after `NEW`, the statements
        // of condition 1, a comment after and before `EXPORTING`.
        (
            "zcl_x=>m( EXPORTING a = 1 ).\n",
            &[0],
            "zcl_x=>m( a = 1 ).\n",
        ),
        (
            "x = NEW cl_x( )->m( EXPORTING a = 1 ).\n",
            &[0],
            "x = NEW cl_x( )->m( a = 1 ).\n",
        ),
        (
            "IF lo->m( EXPORTING a = 1 ) = 2.\nENDIF.\n",
            &[0],
            "IF lo->m( a = 1 ) = 2.\nENDIF.\n",
        ),
        (
            "CASE lo->m( EXPORTING a = 1 ).\nENDCASE.\n",
            &[0],
            "CASE lo->m( a = 1 ).\nENDCASE.\n",
        ),
        (
            "MESSAGE lo->m( EXPORTING a = 1 ) TYPE 'I'.\n",
            &[0],
            "MESSAGE lo->m( a = 1 ) TYPE 'I'.\n",
        ),
        (
            "WRITE lo->m( EXPORTING a = 1 ).\n",
            &[0],
            "WRITE lo->m( a = 1 ).\n",
        ),
        (
            "lo->m( EXPORTING \" c\n  a = 1 ).\n",
            &[0],
            "lo->m( \" c\n  a = 1 ).\n",
        ),
        (
            "lo->m(\n  \" c\n  EXPORTING a = 1 ).\n",
            &[0],
            "lo->m(\n  \" c\n  a = 1 ).\n",
        ),
        // An addition in a nested call does not count.
        (
            "lo->m( EXPORTING a = VALUE #( b = n( CHANGING c = d ) ) ).\n",
            &[0],
            "lo->m( a = VALUE #( b = n( CHANGING c = d ) ) ).\n",
        ),
    ];
    for (src, nths, expected) in cases {
        accepted(&run(R8, src, exporting(nths)), expected);
    }
}

#[test]
fn fix_008_rejects_what_the_specification_does_not_rewrite() {
    let cases = [
        // The specification's "Not rewritten" and excluded forms.
        "lo_obj->m( EXPORTING a = 1 IMPORTING b = c ).\n",
        "lo_obj->m( EXPORTING a = 1 CHANGING b = c ).\n",
        "lo_obj->m( EXPORTING a = 1 RECEIVING b = c ).\n",
        "lo_obj->m( EXPORTING a = 1 EXCEPTIONS b = 1 ).\n",
        "lo_obj->m( EXPORTING a = 1 EXPORTING b = 2 ).\n",
        "CALL METHOD lo_obj->m EXPORTING a = 1.\n",
        "CALL FUNCTION 'Z' EXPORTING a = 1.\n",
        "CREATE OBJECT lo EXPORTING a = 1.\n",
        "RAISE EXCEPTION TYPE cx_x EXPORTING a = 1.\n",
        "lo_obj = NEW cl_x( EXPORTING a = 1 ).\n",
        "RAISE EXCEPTION NEW cx_x( EXPORTING a = 1 ).\n",
        "x = VALUE #( EXPORTING a = 1 ).\n",
        "x = CONV #( EXPORTING a = 1 ).\n",
        // The constructor word is H's previous neighbour, pragmas skipped.
        "x = NEW ##P cl_x( EXPORTING a = 1 ).\n",
        "lo_obj->m(EXPORTING a = 1 ).\n",
        "lo_obj->m( ##PRAGMA EXPORTING a = 1 ).\n",
        "lo_obj->m( EXPORTING ##PRAGMA a = 1 ).\n",
        "lo_obj->m( EXPORTING importing = 1 ).\n",
        // The specification's example `lo_obj->m( EXPORTING exporting = 1 )`
        // ("Examples": rewritten) contradicts condition 5: the parameter
        // `exporting` is another free `EXPORTING` in the bracket. The check
        // takes the stricter reading.
        "lo_obj->m( EXPORTING exporting = 1 ).\n",
        "my_macro lo_obj->m( EXPORTING a = 1 ).\n",
        // Out of scope: a statement not in the list, a pragma first, and
        // `NEW` as the first word, in keyword position (condition 1; the
        // "Why" names `NEW cl_x( )->m( EXPORTING … )` as rewritten, which
        // holds where the call is not the statement's start).
        "CONCATENATE lo->m( EXPORTING a = 1 ) b INTO c.\n",
        "NEW cl_x( )->m( EXPORTING a = 1 ).\n",
        "##P lo->m( EXPORTING a = 1 ).\n",
        // No parameter name and `=` after it.
        "lo->m( EXPORTING a ).\n",
        "lo->m( EXPORTING 'a' = 1 ).\n",
        // An addition inside a plain bracket of the call counts.
        "lo->m( EXPORTING a = ( b ) IMPORTING c = d ).\n",
    ];
    for src in cases {
        rejected(&run(R8, src, exporting(&[0])), R8);
    }
}

#[test]
fn fix_008_rejects_wrong_reports_and_results() {
    let src = "lo->m( EXPORTING a = 1 ).\n";
    let e = |s: &Step| find(s, "EXPORTING", 0);
    let cases: [Plan; 3] = [
        // `EXPORTING` and the parameter name, the name kept.
        Box::new(move |s| vec![edit(R8, e(s), e(s)..e(s) + 2, vec![kept(e(s) + 1, false)])]),
        // `EXPORTING` replaced instead of removed.
        Box::new(move |s| {
            vec![edit(
                R8,
                e(s),
                e(s)..e(s) + 1,
                vec![new("exporting", false)],
            )]
        }),
        // The bracket removed with it, a new one written.
        Box::new(move |s| vec![edit(R8, e(s), e(s) - 1..e(s) + 1, vec![new("(", true)])]),
    ];
    for plan in cases {
        rejected(&run(R8, src, plan), R8);
    }
}

// ---- ABAP-FIX-009 -------------------------------------------------------------

const R9: &str = "ABAP-FIX-009";

/// Runs of candidates: the `nth` word with `!` and the length of its run.
type Runs = &'static [(usize, usize)];

/// The words that start with `!`.
fn escaped(step: &Step) -> Vec<usize> {
    (0..step.tokens().len())
        .filter(|&i| step.token_text(ix(i)).starts_with('!'))
        .collect()
}

/// For each run, given as the `nth` word with `!` and its length, one edit
/// with the names without `!`.
fn unescape(runs: Runs) -> impl Fn(&Step) -> Vec<Edit> {
    move |step| {
        let all = escaped(step);
        runs.iter()
            .map(|&(n, len)| {
                let w = all[n];
                let with = (w..w + len)
                    .map(|k| new(&step.token_text(ix(k))[1..], glued(step, k)))
                    .collect();
                edit(R9, w, w..w + len, with)
            })
            .collect()
    }
}

#[test]
fn fix_009_examples_pass() {
    let cases: [(&str, Runs, &str); 8] = [
        (
            "METHODS m IMPORTING !iv_a TYPE i !iv_b LIKE iv_a OPTIONAL !text TYPE string.\n",
            &[(0, 1), (1, 1)],
            "METHODS m IMPORTING iv_a TYPE i iv_b LIKE iv_a OPTIONAL !text TYPE string.\n",
        ),
        (
            "METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING !e_row !e_column !sender.\n",
            &[(0, 2)],
            "METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING e_row e_column !sender.\n",
        ),
        (
            "METHODS: a IMPORTING !iv_a TYPE i, b IMPORTING !iv_b TYPE i.\n",
            &[(0, 1), (1, 1)],
            "METHODS: a IMPORTING iv_a TYPE i, b IMPORTING iv_b TYPE i.\n",
        ),
        (
            "CLASS-METHODS m IMPORTING !iv_a ##NEEDED TYPE i.\n",
            &[(0, 1)],
            "CLASS-METHODS m IMPORTING iv_a ##NEEDED TYPE i.\n",
        ),
        // A pragma in front of the lead word; letter case; `RETURNING`.
        (
            "##NEEDED METHODS m EXPORTING !Ev_X type i.\n",
            &[(0, 1)],
            "##NEEDED METHODS m EXPORTING Ev_X type i.\n",
        ),
        (
            "METHODS m RETURNING VALUE(rv) TYPE i CHANGING !cv_a TYPE i.\n",
            &[(0, 1)],
            "METHODS m RETURNING VALUE(rv) TYPE i CHANGING cv_a TYPE i.\n",
        ),
        // A run of one keeps its comments; a run of two may carry a
        // comment in front of its first and after its last candidate.
        (
            "METHODS m IMPORTING \" c\n  !iv_a \" d\n  TYPE i.\n",
            &[(0, 1)],
            "METHODS m IMPORTING \" c\n  iv_a \" d\n  TYPE i.\n",
        ),
        (
            "METHODS h FOR EVENT e OF c IMPORTING\n  \" c\n  !e_row !e_column \" d\n  !sender.\n",
            &[(0, 2)],
            "METHODS h FOR EVENT e OF c IMPORTING\n  \" c\n  e_row e_column \" d\n  !sender.\n",
        ),
    ];
    for (src, runs, expected) in cases {
        accepted(&run(R9, src, unescape(runs)), expected);
    }
}

#[test]
fn fix_009_rejects_what_the_specification_does_not_rewrite() {
    let cases: [(&str, (usize, usize)); 15] = [
        // The specification's "Not rewritten" and excluded forms.
        ("METHODS m EXPORTING VALUE(!ev_c) TYPE i.\n", (0, 1)),
        ("METHODS m EXPORTING REFERENCE(!ev_c) TYPE i.\n", (0, 1)),
        ("METHODS m IMPORTING !table_line TYPE i.\n", (0, 1)),
        ("METHODS m IMPORTING !CLASS_constructor TYPE i.\n", (0, 1)),
        ("METHODS !m_x IMPORTING iv_a TYPE i.\n", (0, 1)),
        ("EVENTS e EXPORTING VALUE(!ev_p) TYPE i.\n", (0, 1)),
        (
            "METHODS m FOR MODIFY IMPORTING !it_entities FOR CREATE travel.\n",
            (0, 1),
        ),
        ("METHODS m IMPORTING !textid TYPE i.\n", (0, 1)),
        ("FORM f USING !p_a TYPE i.\nENDFORM.\n", (0, 1)),
        ("DATA !lv_a TYPE i.\n", (0, 1)),
        ("CLASS-EVENTS e EXPORTING VALUE(!ev_p) TYPE i.\n", (0, 1)),
        // A comment between the candidates of a run.
        (
            "METHODS h FOR EVENT e OF c IMPORTING !e_row \" c\n  !e_column !sender.\n",
            (0, 2),
        ),
        (
            "METHODS h FOR EVENT e OF c IMPORTING !e_row\n  \" c\n  !e_column !sender.\n",
            (0, 2),
        ),
        // `FOR` and `EVENT` not one after the other, or in another chain
        // element.
        ("METHODS h FOR ##P EVENT e OF c IMPORTING !e_row.\n", (0, 1)),
        (
            "METHODS: h FOR EVENT e OF c IMPORTING x, k IMPORTING !e_row.\n",
            (0, 1),
        ),
    ];
    for (src, run_) in cases {
        let plan = move |s: &Step| {
            let w = escaped(s)[run_.0];
            let with = (w..w + run_.1)
                .map(|k| new(&s.token_text(ix(k))[1..], glued(s, k)))
                .collect();
            vec![edit(R9, w, w..w + run_.1, with)]
        };
        rejected(&run(R9, src, plan), R9);
    }
}

#[test]
fn fix_009_rejects_wrong_reports_and_results() {
    let src = "METHODS h FOR EVENT e OF c IMPORTING !e_row !e_column.\n";
    let cases: [Plan; 5] = [
        // A run cut: its first candidate alone, or its second alone.
        Box::new(unescape(&[(0, 1)])),
        Box::new(unescape(&[(1, 1)])),
        // The `!` kept, or the name in another letter case.
        Box::new(|s| {
            let w = escaped(s)[0];
            let with = vec![new("!e_row", false), new("e_column", false)];
            vec![edit(R9, w, w..w + 2, with)]
        }),
        Box::new(|s| {
            let w = escaped(s)[0];
            let with = vec![new("E_ROW", false), new("e_column", false)];
            vec![edit(R9, w, w..w + 2, with)]
        }),
        // The names in the wrong order.
        Box::new(|s| {
            let w = escaped(s)[0];
            let with = vec![new("e_column", false), new("e_row", false)];
            vec![edit(R9, w, w..w + 2, with)]
        }),
    ];
    for plan in cases {
        rejected(&run(R9, src, plan), R9);
    }
    // A range too wide: `TYPE` kept in it.
    rejected(
        &run(R9, "METHODS m IMPORTING !iv_a TYPE i.\n", |s| {
            let w = escaped(s)[0];
            vec![edit(
                R9,
                w,
                w..w + 2,
                vec![new("iv_a", false), Item::keep(s, w + 1)],
            )]
        }),
        R9,
    );
    // The token kept, so that the text stays `!iv_a`.
    rejected(
        &run(R9, "METHODS m IMPORTING !iv_a TYPE i.\n", |s| {
            let w = escaped(s)[0];
            vec![edit(R9, w, w..w + 1, vec![kept(w, false)])]
        }),
        R9,
    );
}
