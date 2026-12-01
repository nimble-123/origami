//! ABAP-FIX-016: additions of `CLASS … DEFINITION` in the documented order
//! (docs/REWRITES.md).

use super::shared::tail_start;
use super::terms::Terms;
use crate::{Edit, Item, Step};
use origami_abap::kinds::*;
use origami_syntax::TokenIndex;
use std::ops::Range;

const ID: &str = "ABAP-FIX-016";

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    step.statements
        .iter()
        .filter_map(|stmt| edit(&terms, stmt))
        .collect()
}

/// One addition: its rank and its tokens.
struct Addition {
    rank: u8,
    tokens: Range<usize>,
}

/// The addition that starts at token `i`, with the tokens of the statement up
/// to `tail` available.
fn addition(terms: &Terms, i: usize, tail: usize) -> Option<Addition> {
    let word = |k: usize, w: &str| k < tail && terms.free_is(k, w) && !terms.glued(k);
    let one_of = |k: usize, ws: &[&str]| ws.iter().any(|w| word(k, w));
    let plain = |k: usize| k < tail && terms.kind(k) == WORD && !terms.glued(k);
    let (rank, len) = if word(i, "PUBLIC") {
        (1, 1)
    } else if word(i, "INHERITING") && word(i + 1, "FROM") && plain(i + 2) {
        (2, 3)
    } else if word(i, "ABSTRACT") {
        (3, 1)
    } else if word(i, "FINAL") {
        (4, 1)
    } else if word(i, "CREATE") && one_of(i + 1, &["PUBLIC", "PROTECTED", "PRIVATE"]) {
        (5, 2)
    } else if word(i, "SHARED") && word(i + 1, "MEMORY") && word(i + 2, "ENABLED") {
        (6, 3)
    } else if word(i, "FOR") && word(i + 1, "TESTING") {
        (7, 2)
    } else if word(i, "RISK")
        && word(i + 1, "LEVEL")
        && one_of(i + 2, &["CRITICAL", "DANGEROUS", "HARMLESS"])
    {
        (8, 3)
    } else if word(i, "DURATION") && one_of(i + 1, &["SHORT", "MEDIUM", "LONG"]) {
        (9, 2)
    } else if word(i, "FOR")
        && (word(i + 1, "BEHAVIOR") || word(i + 1, "EVENTS"))
        && word(i + 2, "OF")
        && plain(i + 3)
    {
        (10, 4)
    } else if word(i, "FRIENDS") || (word(i, "GLOBAL") && word(i + 1, "FRIENDS")) {
        // a list of names up to the tail
        let first = if word(i, "FRIENDS") { i + 1 } else { i + 2 };
        if first >= tail || !(first..tail).all(plain) {
            return None;
        }
        return Some(Addition {
            rank: 11,
            tokens: i..tail,
        });
    } else {
        return None;
    };
    Some(Addition {
        rank,
        tokens: i..i + len,
    })
}

fn edit(terms: &Terms, stmt: &Range<usize>) -> Option<Edit> {
    // 1
    if terms.keyword(stmt).as_deref() != Some("CLASS")
        || stmt.len() < 4
        || terms.kind(stmt.start + 1) != WORD
        || !terms.free_is(stmt.start + 2, "DEFINITION")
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
    let tail = tail_start(terms, stmt);
    let mut additions: Vec<Addition> = Vec::new();
    let mut at = stmt.start + 3;
    while at < tail {
        let a = addition(terms, at, tail)?;
        at = a.tokens.end;
        additions.push(a);
    }
    let mut ranks: Vec<u8> = additions.iter().map(|a| a.rank).collect();
    ranks.sort_unstable();
    if ranks.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    // 4
    let mut order: Vec<usize> = (0..additions.len()).collect();
    order.sort_by_key(|&k| additions[k].rank);
    // order[new index] = old index
    let moved: Vec<usize> = (0..additions.len()).filter(|&k| order[k] != k).collect();
    let (p, q) = (*moved.first()?, *moved.last()?);
    // 5
    let range = additions[p].tokens.start..additions[q].tokens.end;
    if range
        .clone()
        .any(|i| terms.has_leading_comment(i) || terms.has_trailing_comment(i))
    {
        return None;
    }

    let with: Vec<Item> = order[p..=q]
        .iter()
        .flat_map(|&k| additions[k].tokens.clone())
        .map(|i| Item::Kept {
            token: TokenIndex(i as u32),
            glued: terms.glued(i),
        })
        .collect();
    Some(Edit {
        rule: ID,
        anchor: TokenIndex(range.start as u32),
        range,
        with,
    })
}

#[cfg(test)]
mod tests {
    use super::{ID, edits};
    use crate::rules::testing;

    /// The statement or statements `src` with the `ENDCLASS` that a
    /// definition needs.
    fn closed(src: &str) -> String {
        let up = src.to_uppercase();
        let opens = up.lines().any(|l| l.starts_with("CLASS "))
            && (up.contains(" DEFINITION") || up.contains(" IMPLEMENTATION"));
        let blockless = ["DEFERRED", "LOAD", "LOCAL FRIENDS", "DEFINE M"]
            .iter()
            .any(|w| up.contains(w));
        if opens && !blockless {
            format!("{src}ENDCLASS.\n")
        } else {
            src.to_string()
        }
    }

    fn case(before: &str, after: &str, expected: &[&str]) {
        testing::case(ID, edits, &closed(before), &closed(after), expected);
    }

    fn none(before: &str) {
        testing::none(ID, edits, &closed(before));
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "CLASS ltcl_reader DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL.\n",
            "CLASS ltcl_reader DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n",
            &[
                "FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL → FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT",
            ],
        );
        case(
            "CLASS lcl_buffer DEFINITION CREATE PRIVATE FINAL.\n",
            "CLASS lcl_buffer DEFINITION FINAL CREATE PRIVATE.\n",
            &["CREATE PRIVATE FINAL → FINAL CREATE PRIVATE"],
        );
        case(
            "CLASS zcl_reader DEFINITION PUBLIC FINAL INHERITING FROM zcl_base CREATE PUBLIC.\n",
            "CLASS zcl_reader DEFINITION PUBLIC INHERITING FROM zcl_base FINAL CREATE PUBLIC.\n",
            &["FINAL INHERITING FROM zcl_base → INHERITING FROM zcl_base FINAL"],
        );
        case(
            "CLASS lcl_util DEFINITION ABSTRACT INHERITING FROM lcl_base FRIENDS lcl_test.\n",
            "CLASS lcl_util DEFINITION INHERITING FROM lcl_base ABSTRACT FRIENDS lcl_test.\n",
            &["ABSTRACT INHERITING FROM lcl_base → INHERITING FROM lcl_base ABSTRACT"],
        );
        case(
            "CLASS zcl_flights DEFINITION SHARED MEMORY ENABLED FINAL PUBLIC CREATE PRIVATE.\n",
            "CLASS zcl_flights DEFINITION PUBLIC FINAL CREATE PRIVATE SHARED MEMORY ENABLED.\n",
            &[
                "SHARED MEMORY ENABLED FINAL PUBLIC CREATE PRIVATE → PUBLIC FINAL CREATE PRIVATE SHARED MEMORY ENABLED",
            ],
        );
        case(
            "\" buffer of the reader\nCLASS lcl_buffer DEFINITION FINAL INHERITING FROM lcl_base. \" local\n",
            "\" buffer of the reader\nCLASS lcl_buffer DEFINITION INHERITING FROM lcl_base FINAL. \" local\n",
            &["FINAL INHERITING FROM lcl_base → INHERITING FROM lcl_base FINAL"],
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("CLASS ltcl_a DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.\n");
        none("CLASS ltcl_b DEFINITION FOR TESTING \" test double\n  FINAL.\n");
        none("CLASS lcl_c DEFINITION FINAL ##NEEDED INHERITING FROM lcl_x.\n");
        none("CLASS lcl_d DEFINITION DEFERRED.\n");
        none("CLASS zcl_e DEFINITION LOCAL FRIENDS ltcl_e.\n");
        none("CLASS lcl_f DEFINITION FINAL CREATE PRIVATE CREATE PUBLIC.\n");
    }

    #[test]
    fn the_excluded_forms() {
        none("CLASS c DEFINITION LOAD.\n");
        none("CLASS c DEFINITION.\n");
        // a word that is no addition, an addition twice, two forms of one rank
        none("CLASS c DEFINITION FINAL STUFF PUBLIC.\n");
        none("CLASS c DEFINITION FINAL FINAL PUBLIC.\n");
        none("CLASS c DEFINITION FINAL PUBLIC PUBLIC.\n");
        none("CLASS c DEFINITION FOR BEHAVIOR OF b FOR EVENTS OF b FINAL.\n");
        // incomplete additions
        none("CLASS c DEFINITION FINAL INHERITING FROM.\n");
        none("CLASS c DEFINITION FINAL CREATE.\n");
        none("CLASS c DEFINITION FINAL RISK LEVEL.\n");
        none("CLASS c DEFINITION FINAL DURATION FOREVER.\n");
        none("CLASS c DEFINITION FINAL FRIENDS.\n");
        none("CLASS c DEFINITION FINAL GLOBAL.\n");
        // chains, macro bodies, a glued word
        none("CLASS c DEFINITION: FINAL PUBLIC.\n");
        none("DEFINE m.\n  CLASS c DEFINITION FINAL PUBLIC.\nEND-OF-DEFINITION.\n");
        none("CLASS c.\n");
        none("CLASS c IMPLEMENTATION.\n");
        none("class = a.\n");
        none("my_macro CLASS c DEFINITION FINAL PUBLIC.\n");
    }

    #[test]
    fn friends_and_the_range() {
        // friends stay last, with several names, global or not
        case(
            "CLASS c DEFINITION FINAL PUBLIC FRIENDS a b c.\n",
            "CLASS c DEFINITION PUBLIC FINAL FRIENDS a b c.\n",
            &["FINAL PUBLIC → PUBLIC FINAL"],
        );
        case(
            "CLASS c DEFINITION GLOBAL FRIENDS a FINAL.\n",
            "CLASS c DEFINITION GLOBAL FRIENDS a FINAL.\n",
            &[],
        );
        // an addition after friends is a name
        none("CLASS c DEFINITION FRIENDS a FINAL.\n");
        // the range runs from the first to the last that moves
        case(
            "CLASS c DEFINITION PUBLIC ABSTRACT INHERITING FROM b FINAL.\n",
            "CLASS c DEFINITION PUBLIC INHERITING FROM b ABSTRACT FINAL.\n",
            &["ABSTRACT INHERITING FROM b → INHERITING FROM b ABSTRACT"],
        );
        // the one that stays in the middle is part of the range
        case(
            "CLASS c DEFINITION CREATE PRIVATE ABSTRACT FINAL PUBLIC.\n",
            "CLASS c DEFINITION PUBLIC ABSTRACT FINAL CREATE PRIVATE.\n",
            &["CREATE PRIVATE ABSTRACT FINAL PUBLIC → PUBLIC ABSTRACT FINAL CREATE PRIVATE"],
        );
        case(
            "CLASS c DEFINITION FOR EVENTS OF b FINAL.\n",
            "CLASS c DEFINITION FINAL FOR EVENTS OF b.\n",
            &["FOR EVENTS OF b FINAL → FINAL FOR EVENTS OF b"],
        );
        case(
            "CLASS c DEFINITION FOR BEHAVIOR OF b FOR TESTING.\n",
            "CLASS c DEFINITION FOR TESTING FOR BEHAVIOR OF b.\n",
            &["FOR BEHAVIOR OF b FOR TESTING → FOR TESTING FOR BEHAVIOR OF b"],
        );
        // letter case, a pragma in the tail, a comment elsewhere
        case(
            "class c definition final public ##NEEDED.\n",
            "class c definition public final ##NEEDED.\n",
            &["final public → public final"],
        );
        case(
            "CLASS c \" name\n  DEFINITION FINAL PUBLIC. \" end\n",
            "CLASS c \" name\n  DEFINITION PUBLIC FINAL. \" end\n",
            &["FINAL PUBLIC → PUBLIC FINAL"],
        );
    }

    #[test]
    fn comments_in_the_range() {
        none("CLASS c DEFINITION FINAL \" c\n  PUBLIC.\n");
        none("CLASS c DEFINITION FINAL\n  \" c\n  PUBLIC.\n");
        // a comment behind the range stays out
        case(
            "CLASS c DEFINITION FINAL PUBLIC CREATE PRIVATE.\n",
            "CLASS c DEFINITION PUBLIC FINAL CREATE PRIVATE.\n",
            &["FINAL PUBLIC → PUBLIC FINAL"],
        );
        case(
            "CLASS c DEFINITION FINAL PUBLIC \" c\n  CREATE PRIVATE.\n",
            "CLASS c DEFINITION FINAL PUBLIC \" c\n  CREATE PRIVATE.\n",
            &[],
        );
    }

    #[test]
    fn interaction_with_abap_fix_003() {
        testing::together(
            &["ABAP-FIX-003", "ABAP-FIX-016"],
            None,
            "CLASS c DEFINITION: FINAL PUBLIC.\nENDCLASS.\n",
            "CLASS c DEFINITION PUBLIC FINAL.\nENDCLASS.\n",
        );
    }
}
