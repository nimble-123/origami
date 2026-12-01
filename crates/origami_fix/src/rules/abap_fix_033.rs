//! ABAP-FIX-033: no end-of comments that repeat the opener
//! (docs/REWRITES.md).

use super::terms::Terms;
use crate::{CommentChange, CommentEdit, Edit, Step};
use origami_abap::block_pairs::Role;
use origami_abap::kinds::*;
use origami_syntax::{TokenIndex, TriviaPosition};

const ID: &str = "ABAP-FIX-033";

/// The closers without a limit on the distance to their opener.
const UNLIMITED: &[&str] = &[
    "ENDMETHOD",
    "ENDFUNCTION",
    "ENDFORM",
    "ENDMODULE",
    "ENDCLASS",
    "ENDINTERFACE",
];

/// The most statements between opener and closer of the others.
const LIMIT: usize = 20;

/// `b` without a trailing `.`, `..`, `...` or `....`.
fn without_dots(b: &str) -> &str {
    for dots in ["....", "...", "..", "."] {
        if let Some(s) = b.strip_suffix(dots) {
            return s;
        }
    }
    b
}

fn no_blanks(s: &str) -> String {
    s.chars().filter(|c| *c != ' ' && *c != '\t').collect()
}

pub fn edits(step: &Step) -> Vec<Edit> {
    let terms = Terms::new(step);
    let mut out = Vec::new();
    for (s, stmt) in step.statements.iter().enumerate() {
        // 1
        if step.block_role(s) != Some(Role::Closer) {
            continue;
        }
        let Some(lead) = terms.keyword(stmt) else {
            continue;
        };
        if !lead.starts_with("END") {
            continue;
        }
        let Some(o) = step.block_pair(s) else {
            continue;
        };
        // 2
        let period = stmt.end - 1;
        if terms.kind(period) != PERIOD {
            continue;
        }
        let Some(c) = step
            .comments(TokenIndex(period as u32), TriviaPosition::Trailing)
            .next()
        else {
            continue;
        };
        let comment = c.text(&step.text);
        let lower = comment.to_ascii_lowercase();
        if lower.starts_with("\"!") || lower.starts_with("\"#") || lower.starts_with("\"\"") {
            continue;
        }
        // 4
        if !UNLIMITED.contains(&lead.as_str()) && s - o - 1 > LIMIT {
            continue;
        }
        // 3
        let b = comment[1..].trim_matches(|c| c == ' ' || c == '\t');
        let c1 = no_blanks(without_dots(b));
        let c2 = without_dots(&no_blanks(b)).to_string();
        let opener = &step.statements[o];
        let words: Vec<String> = (opener.start..opener.end - 1)
            .filter(|&i| terms.kind(i) != PRAGMA)
            .map(|i| terms.text(i).to_ascii_lowercase())
            .collect();
        let repeats = |c: &str| {
            let c = c.to_ascii_lowercase();
            !c.is_empty()
                && [0usize, 1]
                    .iter()
                    .any(|&i| (i..words.len()).any(|j| words[i..=j].concat() == c))
        };
        if !(repeats(&c1) && repeats(&c2)) {
            continue;
        }
        out.push(Edit::comment(
            ID,
            CommentEdit {
                token: TokenIndex(period as u32),
                position: TriviaPosition::Trailing,
                index: 0,
                change: CommentChange::Remove,
            },
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::rules::testing;

    #[track_caller]
    fn case(before: &str, after: &str) {
        testing::registered(ID, before, after);
    }

    #[track_caller]
    fn none(before: &str) {
        testing::registered(ID, before, before);
    }

    #[test]
    fn the_examples_of_the_specification() {
        case(
            "IF a IS ASSIGNED.\nENDIF. \" IF a IS ASSIGNED.\n",
            "IF a IS ASSIGNED.\nENDIF.\n",
        );
        case(
            "FORM set_requests.\nENDFORM.                    \"set_requests\n",
            "FORM set_requests.\nENDFORM.\n",
        );
        case(
            "CLASS lcl_Adf IMPLEMENTATION.\nENDCLASS.       \"lcl_Adf\n",
            "CLASS lcl_Adf IMPLEMENTATION.\nENDCLASS.\n",
        );
    }

    #[test]
    fn the_not_rewritten_examples_of_the_specification() {
        none("LOOP AT lt_items INTO ls.\nENDLOOP. \" at items\n");
        none("IF a = 1.\nENDIF. \"#EC NEEDED\n");
        none("CLASS lcl_x IMPLEMENTATION.\nENDCLASS. \" lcl_x DEFINITION\n");
        none("IF x.\nENDIF. \" IF x. .\n");
        none("IF x = 'a b'.\nENDIF. \" IF x = 'a b'\n");
    }

    #[test]
    fn the_two_starts_and_the_dots() {
        // with or without the lead word
        case(
            "IF <lft_tab> IS ASSIGNED.\nENDIF. \" <lft_tab> IS ASSIGNED\n",
            "IF <lft_tab> IS ASSIGNED.\nENDIF.\n",
        );
        case("IF a.\nENDIF. \" IF a\n", "IF a.\nENDIF.\n");
        // up to four trailing dots
        for dots in [".", "..", "...", "...."] {
            case(&format!("IF a.\nENDIF. \" IF a{dots}\n"), "IF a.\nENDIF.\n");
        }
        none("IF a.\nENDIF. \" IF a.....\n");
        // letter case of ASCII letters, blanks
        case("IF Abc.\nENDIF. \"  iF   aBC  \n", "IF Abc.\nENDIF.  \n");
        // a part of the opener's tokens from the first or the second
        none("IF a = b.\nENDIF. \" a b\n");
        case("IF a = b.\nENDIF. \" a=b\n", "IF a = b.\nENDIF.\n");
        // other characters must be equal
        none("IF ä.\nENDIF. \" IF Ä\n");
    }

    #[test]
    fn what_else_closes() {
        for (open, close) in [
            ("LOOP AT lt INTO ls", "ENDLOOP"),
            ("DO 2 TIMES", "ENDDO"),
            ("WHILE a = 1", "ENDWHILE"),
            ("TRY", "ENDTRY"),
            ("CASE a", "ENDCASE"),
            ("METHOD m", "ENDMETHOD"),
            ("SELECT * FROM t INTO ls", "ENDSELECT"),
        ] {
            let comment = open.to_string();
            case(
                &format!("{open}.\n{close}. \" {comment}\n"),
                &format!("{open}.\n{close}.\n"),
            );
        }
        // ELSE and others close and open: not a closer
        none("IF a.\nELSE. \" ELSE\nENDIF.\n");
        none("TRY.\nCATCH cx. \" CATCH cx\nENDTRY.\n");
    }

    #[test]
    fn comments_that_tools_read_stay() {
        none("IF a.\nENDIF. \"! IF a\n");
        none("IF a.\nENDIF. \"#ec IF a\n");
        none("IF a.\nENDIF. \"\" IF a\n");
        // a comment line in front of the closer
        none("IF a.\n\" IF a\nENDIF.\n");
    }

    #[test]
    fn the_distance_to_the_opener() {
        let body = |n: usize| (1..=n).map(|k| format!("a{k} = 1.\n")).collect::<String>();
        // 20 statements between: removed; 21: kept
        case(
            &format!("IF a.\n{}ENDIF. \" IF a\n", body(20)),
            &format!("IF a.\n{}ENDIF.\n", body(20)),
        );
        none(&format!("IF a.\n{}ENDIF. \" IF a\n", body(21)));
        // the closers of procedures and classes have no limit
        case(
            &format!("METHOD m.\n{}ENDMETHOD. \" m\n", body(60)),
            &format!("METHOD m.\n{}ENDMETHOD.\n", body(60)),
        );
        case(
            &format!("CLASS c IMPLEMENTATION.\n{}ENDCLASS. \" c\n", body(60)),
            &format!("CLASS c IMPLEMENTATION.\n{}ENDCLASS.\n", body(60)),
        );
        // outside procedures the limit holds too
        none(&format!(
            "LOOP AT t INTO s.\n{}ENDLOOP. \" LOOP AT t INTO s\n",
            body(30)
        ));
    }

    #[test]
    fn interaction_with_the_other_rules() {
        // ABAP-FIX-030 removes the ENDIF and its comment is left with no block
        testing::together(
            &["ABAP-FIX-033", "ABAP-FIX-034"],
            Some(crate::Release::new(7, 54)),
            "IF a.\nENDIF. \"#EC NEEDED\n",
            "IF a.\nENDIF ##NEEDED.\n",
        );
    }
}
