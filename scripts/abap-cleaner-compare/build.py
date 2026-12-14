#!/usr/bin/env python3
"""Builds site/abap-cleaner.html: origami next to ABAP Cleaner's layout rules.

Needs a built origami (cargo build --release -p abap-origami), a JDK, and
ABAP Cleaner's plugin jars, for example from the VS Code extension:

    ABAP_CLEANER_PLUGINS=~/.vscode/extensions/saposs.abap-cleaner-<v>-<os>/binary/abapcleaner.app/Contents/Eclipse/plugins \\
      python3 scripts/abap-cleaner-compare/build.py [--scan]

--scan first runs every ABAP Cleaner rule alone over the test corpus
(cargo xtask corpus fetch) and rewrites rules.tsv; this takes about half an
hour. Without it, the committed rules.tsv is used.
"""

import html
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "site" / "abap-cleaner.html"
ORIGAMI = ROOT / "target" / "release" / "origami"
STYLE = "https://github.com/nimble-123/origami/blob/main/docs/STYLE.md"
REWRITES = "https://github.com/nimble-123/origami/blob/main/docs/REWRITES.md"
ADR = "https://github.com/nimble-123/origami/blob/main/docs/adr/0001-rewrite-mode.md"

# ---- examples -----------------------------------------------------------

# (input file, name, one line for the example list, the explanation)
EXAMPLES = [
    ("01-calls.abap", "Method calls", "parameters aligned behind the bracket",
     "Both hang the parameters behind the opening bracket, pad the parameter "
     "keywords to the longest one and align the <code>=</code> signs across "
     "all of them. A call with two or more parameters puts each on its own "
     "line, and one with two or more keywords each keyword, even when the "
     "call would fit on one line."),
    ("02-long-lines.abap", "Lines longer than the limit",
     "origami breaks them, ABAP Cleaner keeps the long IF",
     "origami breaks every statement that does not fit into the line width: "
     "before <code>AND</code> and <code>OR</code>, and before each SQL clause. "
     "ABAP Cleaner's layout rules align lines that are already broken and "
     "break this <code>SELECT</code> before <code>WHERE</code> and "
     "<code>INTO</code>, but they leave the long <code>IF</code> as it is."),
    ("03-own-breaks.abap", "Your own line breaks", "origami joins what fits on one line",
     "origami does not keep line breaks: whatever fits goes on one line, so "
     "two authors always get the same result. ABAP Cleaner keeps some of the "
     "author's breaks, here the one after <code>=</code>."),
    ("04-declarations.abap", "Declarations", "TYPE and VALUE aligned, chains split",
     "Both align <code>TYPE</code> and <code>VALUE</code> across consecutive "
     "<code>DATA</code> statements and put each item of a chain on its own "
     "line."),
    ("05-signatures.abap", "Method signatures", "origami starts the table below the name",
     "Both align the section keywords, names and types in a table. origami "
     "always starts the table on the line below the method name; ABAP Cleaner "
     "keeps the first keyword where the input has it, here behind the name."),
    ("06-comments-blank-lines.abap", "Comments and blank lines", "at most one blank line",
     "Both keep the spaces in front of an end-of-line comment, add a space "
     "after <code>\"</code> when a letter or digit follows, and keep at most "
     "one blank line."),
    ("07-call-function.abap", "CALL FUNCTION", "parameter groups aligned",
     "Both put each parameter group on its own line, indented by two, and "
     "align the keywords and <code>=</code> signs across the groups."),
    ("08-letter-case.abap", "Letter case", "keywords upper, identifiers lower",
     "Both write keywords in upper case and identifiers without a lower-case "
     "letter in lower case; an identifier in mixed case keeps it. Literals and "
     "comments are never changed, and both add a blank line after the "
     "declarations."),
    ("09-cds-view.asddls", "CDS view entity", "aliases aligned, one clause a line",
     "Both put each clause of the header and each element on its own line, "
     "align the <code>as</code> aliases and add blank lines between the "
     "sections."),
    ("10-aligned-statements.abap", "Aligned statements, COND and SELECT lists",
     "aligned blocks, signature table",
     "Both tools align consecutive <code>ALIASES</code>, "
     "<code>REDEFINITION</code> and <code>FOR TESTING</code> declarations, "
     "assignments to the same structure, ABAP Doc parameters, the branches of "
     "<code>COND</code> and a <code>SELECT</code> list with aliases, indent "
     "the SQL clauses by two, align the method signature in a table and add "
     "blank lines between the sections and declaration groups."),
    ("11-constructors.abap", "Constructor expressions, SORT and CATCH",
     "REDUCE laid out by origami only",
     "Both put each component of a <code>VALUE</code> or <code>NEW</code> "
     "expression and of a table expression on its own line once there are "
     "two, each table row on its own line, the rows of a <code>FOR</code> "
     "below the iteration, and each sort field and exception class on its "
     "own line. ABAP Cleaner leaves <code>REDUCE</code> as written; origami "
     "puts <code>INIT</code>, <code>FOR</code> and <code>NEXT</code> below "
     "each other."),
]

# The four places where the two layouts differ (#differences): the example,
# the step's title and two lines, the description of its picture, and the
# statement it shows (the first line that starts with these words, up to
# the period; None shows the whole output).
STEPS = [
    ("02-long-lines.abap", "Breaks ABAP lines longer than the limit",
     "origami breaks every statement that does not fit the line width: before "
     "AND and OR, and before each SQL clause. ABAP Cleaner's layout rules "
     "leave the long IF as it is.",
     "An IF with five conditions: ABAP Cleaner keeps it on one line, origami "
     "breaks it before each AND", "IF"),
    ("03-own-breaks.abap", "Joins the ABAP lines you broke",
     "Whatever fits goes on one line, so two authors get the same result. "
     "ABAP Cleaner keeps some of the author's breaks, here the one after the "
     "equals sign.",
     "An assignment split over two lines by its author: ABAP Cleaner keeps "
     "the break, origami joins it into one line", "lv_count ="),
    ("05-signatures.abap", "Starts an ABAP signature's table on the next line",
     "origami always puts IMPORTING below the method name. ABAP Cleaner keeps "
     "the first keyword where the input has it.",
     "A method signature: ABAP Cleaner starts IMPORTING behind the name, "
     "origami on the next line", "METHODS calculate"),
    ("11-constructors.abap", "Lays out ABAP REDUCE expressions",
     "origami puts INIT, FOR and NEXT below each other. ABAP Cleaner leaves "
     "REDUCE as written.",
     "A REDUCE expression: ABAP Cleaner leaves it as written, origami puts "
     "INIT, FOR and NEXT below each other", "lv_total = REDUCE"),
]

# The setup of the comparison. The corpus split is the one the profile was
# checked on (README); main() checks its sum against rules.tsv.
WIDTH = 120
CORPUS = {"abap": 1964, "cds": 144}

# ---- the page's words -------------------------------------------------------
# Every sentence of site/abap-cleaner.html outside the code, the rule table
# and the examples' texts above (EXAMPLES, STEPS). {name} is filled from the
# data: total (all ABAP Cleaner rules), code (those that change code),
# layout (the others), profile (the rules of the layout-only profile),
# examples, same (examples with the same output), the six status counts
# yes, own, no, fixed, planned, unplanned, cleaner and origami (versions),
# width, abap and cds (the corpus split), corpus (its total).
COPY = {
    "title": "origami and ABAP Cleaner: the same ABAP code, formatted by both",
    "description": "ABAP Cleaner's {profile} layout rules and origami on the same ABAP and CDS files, "
                   "with each of ABAP Cleaner's {total} rules set beside origami's.",
    "og_description": "Side by side on {examples} examples, and all {total} ABAP Cleaner rules matched to "
                      "origami's rules or to origami fix.",
    # P1 hero
    "h1": "origami and ABAP Cleaner on the same code",
    "lead": "The same ABAP and CDS files, formatted by ABAP Cleaner's {profile} layout rules and by origami, "
            "and each of its {total} rules set beside origami's.",
    "primary": "Install origami",
    "secondary": "See the rule table",
    "proof": "ABAP Cleaner {cleaner} and origami {origami} at line width {width}, on {abap:,} ABAP and {cds:,} CDS files.",
    "hero_label": "ABAP Cleaner's rules next to origami's: rule names, origami rule IDs and how origami handles each",
    "hero_window": "ABAP Cleaner rules",
    "hero_cols": ("Rule", "origami", "Status"),
    "tally_title": "The {layout} layout rules",
    "tally_yes": "laid out the same way",
    "tally_own": "by origami's own layout",
    "tally_no": "with no counterpart",
    # P2 examples
    "examples_h2": "The same code, formatted twice",
    "examples_p": "Since 0.4, origami's default style follows ABAP Cleaner's layout. What still differs comes from "
                  "one choice: origami breaks every line that is too long and ignores your own line breaks.",
    "examples_link": "Read the style rules",
    "examples_label": "The {examples} examples, and the chosen one before and after both tools",
    "examples_pick": "Example",
    "examples_window": "examples",
    "examples_side": ("All", "Same", "Differs"),
    "examples_code_label": "{title}: the code before, and as each tool formats it",
    "pane_before": "Before",
    "pane_cleaner": "ABAP Cleaner, layout rules",
    "pane_origami": "origami",
    # P3 differences (the steps are in STEPS)
    "differences_h2": "Where origami's layout differs from ABAP Cleaner's",
    # P4 rules
    "rules_h2": "All {total} ABAP Cleaner rules",
    "rules_p": "{code} of them change code, comments or names; origami fix has rules for {fixed}. "
               "The other {layout} only change layout.",
    "rules_tabs_label": "ABAP Cleaner's rules by what origami does with them",
    "rules_yes": "origami lays out these {yes} the same way. Each rule ID links to its rule in STYLE.md.",
    "rules_own": "origami covers these {own} with layout rules of its own. The examples above show the results.",
    "rules_no_one": "One layout rule has no counterpart in origami. The note beside it in the table says why.",
    "rules_no": "{no} layout rules have no counterpart in origami. The notes beside them in the table say why.",
    "rules_fixed": "origami fix has {fixed} of the {code} rules that change code. It is opt-in and experimental, "
                   "and each rewrite is checked as it runs.",
    "rules_planned": "These {planned} are planned for origami fix.",
    "rules_unplanned": "These {unplanned} need what origami does not know, such as types, other objects or word "
                       "lists, or are out of scope.",
    "link_style": "Read the style rules",
    "link_rewrites": "Read the rewrite rules",
    "link_adr": "Read the decision",
    "rules_cols": ("ABAP Cleaner rule · origami", "Files changed"),
    "rules_none": "No rule of its own.",
    "rules_note": "Files changed: each rule ran alone over the {corpus} files of the test corpus; the count is the "
                  "files where more than whitespace and letter case changed, a dash where none did.",
    # P5 close and footer
    "close_h2": "Layout and rewrites in one binary",
    "close_p": "Free under MIT or Apache-2.0, for macOS, Linux and Windows.",
    "footnote": "ABAP Cleaner is SAP's open-source tool under Apache-2.0 and a separate project.",
    "legal": "2026. Product names and logos are trademarks of their owners.",
}

# ---- origami's answer to each ABAP Cleaner rule ----------------------------
# Status: "yes" (origami does the same), "own" (origami covers it with its
# own layout), "no" (layout rule without an origami counterpart). The other
# rules change code, comments or names, which formatting never does; FIX
# below gives each of them one of the three statuses of
# docs/adr/0001-rewrite-mode.md.

MAP = {
    "EMPTY_LINES_WITHIN_METHODS": ("yes", ["ABAP-BLANK-001", "ABAP-BLANK-002"],
        "At most one blank line in a row; one after the declarations at the start of a method."),
    "EMPTY_LINES_OUTSIDE_METHODS": ("yes", ["ABAP-BLANK-002"],
        "One blank line between methods, two between classes and interfaces."),
    "EMPTY_LINES_IN_CLASS_DEFINITION": ("yes", ["ABAP-BLANK-002"],
        "Above sections, between declaration kinds and around multi-line declarations."),
    "ONE_COMMAND_PER_LINE": ("yes", ["ABAP-STMT-001"], ""),
    "SPACES_IN_EMPTY_BRACKETS": ("no", [],
        "Tokens that touch in the input stay together, because in ABAP a space can change the meaning."),
    "CLOSING_BRACKETS_POSITION": ("yes", ["ABAP-CALL-001", "ABAP-VALUE-001"], ""),
    "SPACE_BEFORE_PERIOD": ("yes", ["ABAP-SPACE-001"],
        "Also before commas in SQL lists; a lone period or comma moves up across comment lines."),
    "SPACE_AROUND_COMMENT_SIGN": ("yes", ["ABAP-COMMENT-002", "ABAP-COMMENT-003"],
        "The space after \" is added only in front of a letter or digit."),
    "NEEDLESS_SPACES": ("yes", ["ABAP-COMMENT-002"],
        "Single spaces between tokens; the spaces in front of end-of-line comments are kept."),
    "UPPER_AND_LOWER_CASE": ("yes", ["ABAP-CASE-001", "ABAP-CASE-002"],
        "Keywords in upper case; identifiers without lower-case letters in lower case, mixed case kept."),
    "INSET": ("yes", ["ABAP-BLOCK-001", "ABAP-CLASS-001"], ""),
    "ALIGN_ABAP_DOC": ("yes", ["ABAP-DOC-001"],
        "Only the blanks after the tag and before | change; not aligned if a line would exceed the width."),
    "ALIGN_METHODS_DECLARATION": ("yes", ["ABAP-METHODS-001"],
        "Every signature with a section is a table below the method name, whatever the input; RAP handler parts and RESULT / LINK get a row each."),
    "ALIGN_METHODS_FOR_TESTING": ("yes", ["ABAP-ALIGN-005"],
        "Not aligned if a line would exceed the width."),
    "ALIGN_METHODS_REDEFINITION": ("yes", ["ABAP-ALIGN-006"],
        "Not aligned if a line would exceed the width."),
    "ALIGN_ALIASES_FOR": ("yes", ["ABAP-ALIGN-007"],
        "Not aligned if a line would exceed the width."),
    "ALIGN_DECLARATIONS": ("yes", ["ABAP-DECL-001", "ABAP-ALIGN-003", "ABAP-ALIGN-008", "ABAP-DECL-002"],
        "TYPE, VALUE and READ-ONLY columns; LENGTH and DECIMALS stay part of the type."),
    "ALIGN_ASSIGNMENTS": ("yes", ["ABAP-ALIGN-004"],
        "Not across a chain; not aligned if a line would exceed the width."),
    "ALIGN_WITH_SECOND_WORD": ("own", ["ABAP-INDENT-001"],
        "Continuation lines use a fixed indent of one level."),
    "ALIGN_CLEAR_FREE_AND_SORT": ("yes", ["ABAP-ALIGN-009"], ""),
    "ALIGN_SELECT_CLAUSES": ("own", ["ABAP-SQL-001", "ABAP-INDENT-001"],
        "Each clause starts its own line, one level deeper, when the statement does not fit."),
    "ALIGN_SELECT_FROM": ("own", ["ABAP-SQL-001"],
        "A JOIN starts its own clause line; ON conditions are not aligned."),
    "ALIGN_SELECT_LISTS": ("own", ["ABAP-SQL-003"],
        "Lists with complex fields one field per line, AS aligned; simple lists on one line if they fit (not derived from the rest of the file)."),
    "ALIGN_PARAMETERS": ("yes", ["ABAP-CALL-001", "ABAP-CALL-002", "ABAP-ALIGN-001", "ABAP-ALIGN-002", "ABAP-VALUE-001", "ABAP-VALUE-002", "ABAP-ALIGN-010"],
        "A table row too wide for its column breaks into its components instead of moving left."),
    "ALIGN_LOGICAL_EXPRESSIONS": ("yes", ["ABAP-COND-001"],
        "One condition per line from three conditions on or when it does not fit, whatever the input; ABAP SQL conditions are not aligned."),
    "LOGICAL_OPERATOR_POSITION": ("yes", ["ABAP-COND-001"], "AND and OR always start the line."),
    "ALIGN_COND_EXPRESSIONS": ("yes", ["ABAP-COND-002"],
        "A COND with one WHEN and an ELSE is always broken; one without ELSE is joined onto one line when it fits."),
    "ALIGN_FORM_DECLARATION": ("own", ["ABAP-FORM-001"],
        "Each section on its own line, parameters one level deeper."),
    "ALIGN_PERFORM": ("own", [], "A long PERFORM breaks before a section keyword that does not fit."),
    "DDL_SPACES_AROUND_SIGNS": ("own", ["CDS-SPACE-001"],
        "Runs of spaces shrink to one; no space is added or removed next to a sign."),
    "DDL_SPACES_AROUND_BRACKETS": ("own", ["CDS-SPACE-001"],
        "Runs of spaces shrink to one; no space is added or removed next to a bracket."),
    "DDL_ALIGN_ENTITY_PARAMETERS": ("own", ["CDS-HEAD-001"],
        "View parameters go one level deeper; they are not aligned in columns."),
    "DDL_ALIGN_SOURCE_PARAMETERS": ("yes", ["CDS-ALIGN-002"], "Spaces next to the brackets are kept as written."),
    "DDL_ALIGN_FUNCTION_PARAMETERS": ("yes", ["CDS-ALIGN-003"], ""),
    "DDL_ALIGN_LOGICAL_EXPRESSIONS": ("own", ["CDS-HEAD-001", "DCL-GRANT-001"],
        "A long condition breaks before and / or; operands are not aligned in columns."),
    "DDL_ALIGN_FIELD_LISTS": ("yes", ["CDS-ALIGN-004"],
        "After a define view name list, as select from starts its own line."),
    "DDL_ALIGN_DATA_SOURCES": ("own", ["CDS-HEAD-001", "CDS-ALIGN-001"],
        "Associations align as and on; joins are not aligned."),
    "DDL_ALIGN_SELECT_LIST": ("yes", ["CDS-KEY-001", "CDS-ALIGN-001"],
        "A case element is not padded."),
    "DDL_EMPTY_LINES_BETWEEN": ("yes", ["CDS-BLANK-002"], ""),
    "DDL_EMPTY_LINES_WITHIN": ("own", ["CDS-BLANK-002"],
        "After the key elements, before the associations and around multi-line elements; not around multi-line parameters, joins or associations."),
    "DDL_POSITION_DEFINE": ("yes", ["CDS-UNIT-001"], ""),
    "DDL_POSITION_SELECT": ("yes", ["CDS-HEAD-001"], ""),
    "DDL_POSITION_JOIN": ("yes", ["CDS-HEAD-001"], ""),
    "DDL_POSITION_ASSOCIATION": ("yes", ["CDS-HEAD-001"], ""),
    "DDL_POSITION_BRACES": ("yes", ["CDS-UNIT-001", "CDS-BLOCK-001"], ""),
    "DDL_POSITION_CLAUSES": ("yes", ["CDS-CLAUSE-001"],
        "No blank line is added before UNION or INTERSECT."),
    "DDL_ANNO_LAYOUT": ("own", ["CDS-ANNO-001"],
        "A value goes on one line when it fits, otherwise one item per line as in JSON; not aligned in columns."),
}

# The rules that change code, comments or names, as classified in
# docs/adr/0001-rewrite-mode.md ("Classification"): "fixed" (a rule of
# `origami fix` exists), "planned", "unplanned" (not planned, with the ADR's
# reason). Written by hand; check it when the ADR or REWRITES.md changes.
PLANNED = """
COMPARISON_OPERATOR NOT_IS MOVE_TO ADD_TO_ETC CALCULATION_ASSIGNMENT CREATE_OBJECT
RAISE_TYPE CALL_METHOD DESCRIBE_TABLE EQUALS_SIGN_CHAIN STRING_TEMPLATE VALUE_STATEMENT
CHECK_IN_LOOP CHECK_OUTSIDE_LOOP EXIT_OUTSIDE_LOOP IF_BLOCK_AT_LOOP_END IF_BLOCK_AT_METHOD_END
CHAIN_OF_ONE DECLARATION_CHAIN ESCAPE_CHAR_FOR_PARAMS EMPTY_SECTIONS IMPLICIT_TYPE
NEEDLESS_CLEAR CLASS_DEFINITION EMPTY_COMMAND NEEDLESS_PARENTHESES EXPORTING_KEYWORD
RECEIVING_KEYWORD COMMENT_TYPE END_OF_COMMENT PSEUDO_COMMENT
ASSERT_PARAMETER_ORDER DDL_ANNO_NESTING
CAMEL_CASE_NAME TYPO UNUSED_PARAMETERS UNUSED_VARIABLES
""".split()

FIX = {
    "COMPARISON_OPERATOR": ("fixed", ["ABAP-FIX-001"],
        "EQ, NE, LT, GT, LE, GE and the obsolete forms become symbols, in logical expressions only."),
    "NOT_IS": ("fixed", ["ABAP-FIX-002"],
        "NOT a IS INITIAL becomes a IS NOT INITIAL; also BOUND, ASSIGNED, SUPPLIED, REQUESTED, NULL and INSTANCE OF."),
    "CHAIN_OF_ONE": ("fixed", ["ABAP-FIX-003"],
        "The colon of a chain with one element is removed; longer chains are left."),
    "MOVE_TO": ("fixed", ["ABAP-FIX-004"],
        "MOVE a TO b becomes b = a, a chain MOVE: a TO b, c TO d becomes one assignment per element; MOVE EXACT and a comment in the way are left."),
    "ADD_TO_ETC": ("fixed", ["ABAP-FIX-005"],
        "ADD, SUBTRACT, MULTIPLY and DIVIDE, chains included, become x += 1 from release 7.54, x = x + 1 below it."),
    "CALCULATION_ASSIGNMENT": ("fixed", ["ABAP-FIX-006"],
        "a = a + b becomes a += b from release 7.54, where it means the same: not a = a + b - c, not a call as the rest, not a = b + a."),
    "NEEDLESS_PARENTHESES": ("fixed", ["ABAP-FIX-007"],
        "The brackets around a whole logical expression are removed."),
    "EXPORTING_KEYWORD": ("fixed", ["ABAP-FIX-008"],
        "EXPORTING is omitted in a call that only passes inputs."),
    "ESCAPE_CHAR_FOR_PARAMS": ("fixed", ["ABAP-FIX-009"],
        "The ! is removed before parameter names with an underscore; it is never added."),
    "CREATE_OBJECT": ("fixed", ["ABAP-FIX-010"],
        "CREATE OBJECT becomes NEW from release 7.40, for a local variable that nothing else reads, outside loops and TRY."),
    "RAISE_TYPE": ("fixed", ["ABAP-FIX-011"],
        "RAISE EXCEPTION TYPE x becomes RAISE EXCEPTION NEW x( ) from release 7.52; MESSAGE forms are left."),
    "CALL_METHOD": ("fixed", ["ABAP-FIX-012"],
        "CALL METHOD becomes a functional call; EXPORTING is left to ABAP-FIX-008 in the next pass."),
    "RECEIVING_KEYWORD": ("fixed", ["ABAP-FIX-013"],
        "RECEIVING becomes an assignment, for a local variable or an inline declaration outside TRY."),
    "DESCRIBE_TABLE": ("fixed", ["ABAP-FIX-014"],
        "DESCRIBE TABLE ... LINES becomes lines( ) in procedures of a file that does not read sy-tfill or sy-tleng."),
    "IMPLICIT_TYPE": ("fixed", ["ABAP-FIX-015"],
        "The implicit type, length and decimals of DATA, CONSTANTS, STATICS, CLASS-DATA and TYPES are written out."),
    "CLASS_DEFINITION": ("fixed", ["ABAP-FIX-016"],
        "The additions of CLASS ... DEFINITION are put in the documented order; the line breaks are a matter for formatting."),
    "ASSERT_PARAMETER_ORDER": ("fixed", ["ABAP-FIX-017"],
        "The expectation is put in front of the actual value in cl_abap_unit_assert calls, where the order of evaluation cannot matter."),
    "ASSERT_EQUALS_BOOLEAN": ("fixed", ["ABAP-FIX-018"],
        "Proof basis: released SAP class. Rests on the behaviour of CL_ABAP_UNIT_ASSERT, documented or tested on a system; assert_equals( exp = abap_true ) becomes assert_true( ) and abap_false assert_false( ), only with a named data object as act."),
    "ASSERT_EQUALS_SUBRC": ("fixed", ["ABAP-FIX-019"],
        "Proof basis: released SAP class. Rests on the behaviour of CL_ABAP_UNIT_ASSERT, documented or tested on a system; assert_equals( act = sy-subrc ) becomes assert_subrc( ), only with a number as exp."),
    "STRING_TEMPLATE": ("fixed", ["ABAP-FIX-020"],
        "A concatenation with && becomes a string template when it holds a text literal and a data object; calls and text-only runs are left."),
    "VALUE_STATEMENT": ("fixed", ["ABAP-FIX-021"],
        "Component values that every row of VALUE has move in front of the rows; literals and data objects, no method calls."),
    "EMPTY_COMMAND": ("fixed", ["ABAP-FIX-022"],
        "Statements of nothing but periods, colons and commas are removed; one with a comment is left."),
    "EMPTY_SECTIONS": ("fixed", ["ABAP-FIX-023"],
        "Empty visibility sections are removed from a class that has other statements; global classes that are not final or that inherit, and sections with comments, are left."),
    "NEEDLESS_CLEAR": ("fixed", ["ABAP-FIX-024"],
        "CLEAR of a local variable at the start of a procedure is removed, element by element in a chain; no comment is written at the end of a procedure."),
    "DECLARATION_CHAIN": ("fixed", ["ABAP-FIX-025"],
        "A chain of declarations (DATA, TYPES, METHODS and so on) becomes one statement per element; chains with a structure, other statements and chains with the colon after more than the keyword are left."),
    "EQUALS_SIGN_CHAIN": ("fixed", ["ABAP-FIX-026"],
        "a = b = c becomes b = c and a = b, for destinations that are data objects."),
    "CHECK_IN_LOOP": ("fixed", ["ABAP-FIX-027"],
        "CHECK in a loop becomes IF NOT ... CONTINUE; chains of two or more, CHECK in a CLEANUP block and CHECK SELECT-OPTIONS are left."),
    "CHECK_OUTSIDE_LOOP": ("fixed", ["ABAP-FIX-028"],
        "CHECK in a procedure becomes IF NOT ... RETURN, except at the start of the procedure and in files with a macro definition."),
    "EXIT_OUTSIDE_LOOP": ("fixed", ["ABAP-FIX-029"],
        "EXIT outside loops in a procedure becomes RETURN; event blocks are left."),
    "IF_BLOCK_AT_LOOP_END": ("fixed", ["ABAP-FIX-030"],
        "A long IF block at the end of a LOOP, DO or WHILE becomes IF NOT ... CONTINUE in front of its statements; the size counts statements, not lines."),
    "IF_BLOCK_AT_METHOD_END": ("fixed", ["ABAP-FIX-031"],
        "A long IF block at the end of a method, form or function becomes IF NOT ... RETURN in front of its statements; the size counts statements, not lines."),
    "COMMENT_TYPE": ("fixed", ["ABAP-FIX-032"],
        "Runs of * comment lines that are text become \" lines; a run with a line that looks like code or is generated by the Workbench is left."),
    "END_OF_COMMENT": ("fixed", ["ABAP-FIX-033"],
        "An end-of comment behind a closer that only repeats its opener is removed; the distance counts statements."),
    "PSEUDO_COMMENT": ("fixed", ["ABAP-FIX-034"],
        "\"#EC IDs of the system's list become pragmas from release 7.02, behind a period or a comma of a chain element; Code Inspector pseudo comments are left."),
    "CAMEL_CASE_NAME": ("fixed", ["ABAP-FIX-038"],
        "Known CDS view and field names become CamelCase (letter case only), from ABAP Cleaner's tables: a view name only with a spelling that cannot be ABAP style, a field name only behind a - and of 11 or more characters; names behind -> => ~ and parts in mixed case are left. Not in the playground."),
    "TYPO": ("fixed", ["ABAP-FIX-039"],
        "Frequent typos in comments of text are corrected, with the word list of ABAP Cleaner; comments that look like code, ABAP Doc, pseudo comments and lines in front of MESSAGE are left, and British spellings are not changed."),
    "CONDENSE": ("fixed", ["ABAP-FIX-040"],
        "CONDENSE becomes v = condense( v ) from release 7.02, for a variable or parameter of type string or c that the procedure declares; other types and attributes are left."),
    "TRANSLATE": ("fixed", ["ABAP-FIX-041"],
        "TRANSLATE ... TO UPPER or LOWER CASE and USING a literal mask become to_upper( ), to_lower( ) and translate( ) from release 7.02, for the same operands; chains, a character that starts two pairs and a blank to replace on a text field are left."),
    "SELF_REFERENCE_ME": ("fixed", ["ABAP-FIX-042"],
        "me-> is removed in front of an attribute or a method call in a method whose signature the file shows, where no local name hides the member; after IF, as an argument and in a WHERE it stays."),
    "UNUSED_PARAMETERS": ("fixed", ["ABAP-FIX-043"],
        "A warning (W006), no TODO comment: a parameter that the body of a method never mentions, in methods whose signature the file shows; interface methods, redefinitions, event handlers, RETURNING, EXPORTING VALUE( ), empty methods and methods with a dynamic specification or a statement origami does not recognize are left."),
    "UNUSED_VARIABLES": ("fixed", ["ABAP-FIX-044"],
        "A warning (W007), nothing deleted or commented out: DATA, CONSTANTS, STATICS and FIELD-SYMBOLS of a procedure that its body never mentions; data that is only written, inline declarations and event blocks are left."),
    "DDL_ANNO_NESTING": ("fixed", ["CDS-FIX-001"],
        "Annotations from the third level on become one structured annotation, in DDLS and DDLX files; the order of the annotations is kept."),
    "READ_TABLE": ("unplanned", [],
        "sy-subrc against an exception: the behaviour changes."),
    "FINAL_VARIABLE": ("unplanned", [],
        "Macros, dynamic access, passing to CHANGING parameters of other objects."),
    "LOCAL_DECLARATION_ORDER": ("unplanned", [],
        "Moving a declaration changes from where a local name hides an attribute."),
    "ASSERT_CLASS": ("unplanned", [],
        "Replaces ASSERT by a project's own class, with different behaviour."),
    "ABAP_DOC_LANG": ("unplanned", [],
        "Whether lang=\"en\" names the original language is not in the file; removing it loses documented information or hides a syntax check warning."),
    "ABAP_DOC_PARAMETERS": ("unplanned", [],
        "Adds empty parameter documentation, whose validity is not documented, and deletes entries, which changes syntax check warnings."),
    "PRAGMA_POSITION": ("unplanned", [],
        "Its default moves only wrongly placed pragmas, which have no effect, so the move gives them one."),
    "DDL_TYPO": ("unplanned", [], "Changes prose in CDS sources, and the fix engine has no edit of CDS comments."),
    "DDL_CAMEL_CASE_NAME": ("unplanned", [], "Needs a maintained list of released SAP names."),
    "CAMEL_CASE_IN_CDS_TEST": ("unplanned", [], "Needs a maintained list of released SAP names."),
    "CDS_TEST_CLASS_LINES": ("unplanned", [], "Concerns generated test classes only."),
}
FIX.update({r: ("planned", [], "") for r in PLANNED if r not in FIX})

# The status words, as the tabs and chips of the page write them.
STATUS = {
    "yes": "Same",
    "own": "Own layout",
    "no": "No counterpart",
    "fixed": "In origami fix",
    "planned": "Planned",
    "unplanned": "Not planned",
}
CHANGES_CODE = ("fixed", "planned", "unplanned")

# ---- tools ----------------------------------------------------------------


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, text=True, capture_output=True, **kw)


def plugins():
    p = os.environ.get("ABAP_CLEANER_PLUGINS")
    if not p:
        sys.exit("set ABAP_CLEANER_PLUGINS to the plugins folder of ABAP Cleaner (see the docstring)")
    return os.path.expanduser(p)


def compile_java(tmp):
    cls = tmp / "classes"
    run(["javac", "-cp", f"{plugins()}/*", "-d", str(cls), str(HERE / "Compare.java")])
    return f"{cls}:{plugins()}/*"


def cleaner_version():
    jars = sorted(Path(plugins()).glob("com.sap.adt.abapcleaner_*.jar"))
    return jars[-1].stem.split("_", 1)[1] if jars else "?"


def scan(cp, tmp):
    files = []
    for ext in ("*.abap", "*.asddls", "*.asdcls"):
        files += [p for p in (ROOT / "corpus" / "repos").rglob(ext) if ".git" not in p.parts]
    lst = tmp / "files.txt"
    lst.write_text("".join(f"{p}\n" for p in sorted(files)))
    print(f"scanning {len(files)} files, one rule at a time …", file=sys.stderr)
    subprocess.run(["java", "-Xmx6g", "-cp", cp, "Compare", "scan", str(lst), str(HERE / "rules.tsv")], check=True)


def format_both(cp, tmp, name):
    src = HERE / "examples" / name
    before = src.read_text()
    o = tmp / name
    shutil.copy(src, o)
    run([str(ORIGAMI), "--no-config", str(o)])
    c = tmp / ("cleaner-" + name)
    run(["java", "-cp", cp, "Compare", "format", str(src), str(c)])
    return before, c.read_text(), o.read_text()


# ---- HTML -------------------------------------------------------------------
# The page is built in the website's design system (site/assets, the kit of
# the tasteskill skill) with the same head, nav, footer, fonts and colours as
# site/index.html. Its own CSS is site/compare.css, its one script
# site/compare.js (the example picker on a phone). The site's
# Content-Security-Policy allows no inline style or script: no style=""
# attribute, no <style>, no <script> in the markup below.

SITE = "https://nimble-123.github.io/origami/"
REPO = "https://github.com/nimble-123/origami"
DOCS = f"{REPO}/blob/main/docs"
HOW = f"{REPO}/tree/main/scripts/abap-cleaner-compare"

SYNTAX = re.compile(
    r"""(^\*.*|".*|//.*)|('(?:[^']|'')*'?|`(?:[^`]|``)*`?|\|(?:[^|\\]|\\.)*\|?)|\b(\d+)\b|\b([A-Z][A-Z-]*[A-Z])\b"""
)


def brackets(s):
    """Each [ and ] in a span of its own: the design system marks a [bracketed
    text] in one text node as a forgotten placeholder."""
    return re.sub(r"[\[\]]", lambda m: f'<span class="p">{m[0]}</span>', s)


def paint(line):
    """Same highlighting as site/app.js."""
    out, pos = [], 0
    for m in SYNTAX.finditer(line):
        out.append(html.escape(line[pos:m.start()]))
        cls = "com" if m[1] else "str" if m[2] else "num-lit" if m[3] else "kw"
        out.append(f'<span class="{cls}">{html.escape(m[0])}</span>')
        pos = m.end()
    out.append(html.escape(line[pos:]))
    return brackets("".join(out))


def code(text):
    """One row a line: its number, then the line, which wraps under its own start when the pane is
    narrower than the line (an editor's soft wrap: a wrapped line keeps one number)."""
    return "".join(f'<span class="ln"><span class="gut">{n}</span><span class="src">{paint(l)}</span></span>'
                   for n, l in enumerate(text.rstrip("\n").split("\n"), 1))


def block(label, text, cls=""):
    return (f'<div class="cmp-block{" " + cls if cls else ""}"><p class="cmp-block__label">{label}</p>'
            f'<pre class="cmp-code"><code>{code(text)}</code></pre></div>')


def statement(text, start):
    """The statement that begins with `start`, up to its period."""
    lines = text.rstrip("\n").split("\n")
    i = next(n for n, l in enumerate(lines) if l.lstrip().startswith(start))
    j = next(n for n in range(i, len(lines)) if lines[n].rstrip().endswith("."))
    return "\n".join(lines[i:j + 1])


def same(c, o):
    return c.rstrip() == o.rstrip()


def rewrite_anchors():
    """GitHub's anchors of the rule headings in docs/REWRITES.md."""
    anchors = {}
    for h in re.findall(r"^### ((?:ABAP|CDS)-FIX-\d+: .*)$", (ROOT / "docs" / "REWRITES.md").read_text(), re.M):
        slug = re.sub(r"[^\w\- ]", "", h.lower()).replace(" ", "-")
        anchors.setdefault(h.split(":")[0], slug)
    return anchors


REWRITE_ANCHORS = rewrite_anchors()


def rule_links(ids):
    def link(i):
        if i.startswith(("ABAP-FIX-", "CDS-FIX-")):
            return f'<a href="{REWRITES}#{REWRITE_ANCHORS[i]}">{i}</a>'
        return f'<a href="{STYLE}#{i.lower()}">{i}</a>'
    return ", ".join(link(i) for i in ids)


def short_ids(ids):
    """ABAP-BLANK-001, 002: an ID that shares the previous one's prefix shows only its number."""
    out, prev = [], None
    for i in ids:
        head, _, num = i.rpartition("-")
        out.append(num if head == prev else i)
        prev = head
    return ", ".join(out)


def classify(rows):
    """Every ABAP Cleaner rule with origami's answer, in the order of rules.tsv."""
    rules = []
    for group, rid, name, _layout, text in rows:
        if rid not in MAP and rid not in FIX:
            sys.exit(f"{rid}: neither in MAP nor in FIX (docs/adr/0001-rewrite-mode.md)")
        status, ids, note = MAP[rid] if rid in MAP else FIX[rid]
        rules.append(dict(id=rid, name=name, files=int(text), status=status, ids=ids, note=note))
    counts = {k: sum(r["status"] == k for r in rules) for k in STATUS}
    return rules, counts


def n_rules(n):
    return f"{n} rule" if n == 1 else f"{n} rules"


def arrow():
    return ('<svg class="m-arrow" viewBox="0 0 12 12" aria-hidden="true"><path class="m-arrow__stem" d="M1 6h8"/>'
            '<path class="m-arrow__head" d="M4.5 2.5 8 6l-3.5 3.5"/></svg>')


NOT_TAB = ' tabindex="-1"'
T = {}   # COPY with its {names} filled in, set by page()

DOTS = '<span class="ui-dots" aria-hidden="true"><i></i><i></i><i></i></span>'


def head(c):
    return f"""<!doctype html>
<html lang="en" data-type="software" data-radius="sharp" data-ground="sand" data-buttons="solid" data-motion>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'none'">
<title>{T["title"]}</title>
<meta name="description" content="{T["description"]}">
<meta property="og:type" content="website">
<meta property="og:title" content="{T["title"]}">
<meta property="og:description" content="{T["og_description"]}">
<meta property="og:url" content="{SITE}abap-cleaner.html">
<meta property="og:image" content="{SITE}assets/social-preview.png">
<meta property="og:image:width" content="1280">
<meta property="og:image:height" content="640">
<meta name="twitter:card" content="summary_large_image">
<link rel="canonical" href="{SITE}abap-cleaner.html">
<link rel="icon" href="assets/favicon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="assets/apple-touch-icon.png">
<meta name="theme-color" content="#0a0d14">
<meta name="site-kind" content="software">
<meta name="page-type" content="software">
<link rel="preload" href="fonts/host-grotesk-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="preload" href="fonts/jetbrains-mono-latin.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="assets/system.css">
<link rel="stylesheet" href="assets/ui/cards.css">
<link rel="stylesheet" href="assets/motion/motion.css">
<link rel="stylesheet" href="assets/backgrounds/backgrounds.css">
<link rel="stylesheet" href="assets/layout/layout.css">
<link rel="stylesheet" href="assets/icons/icon.css">
<link rel="stylesheet" href="assets/ui/base.css">
<link rel="stylesheet" href="assets/ui/window/fragment.css">
<!-- the fonts, the dealt palette and the code colours (shared with index.html), then this page's own CSS -->
<link rel="stylesheet" href="style.css">
<link rel="stylesheet" href="compare.css">
<script src="head.js"></script>
<script src="assets/backgrounds/backgrounds.js"></script>
<link rel="modulepreload" href="assets/moments/moments.js">
<link rel="modulepreload" href="assets/moments/lib.js">
<link rel="modulepreload" href="assets/moments/pinned-chapters/moment.js">
</head>
<body>
<!-- Generated by scripts/abap-cleaner-compare/build.py from its examples, rules.tsv and its MAP and FIX
     tables; do not edit.
     type: software (site-kind software), a formatter for ABAP and CDS; main action: Install origami
     deal (page 2): hero collage, nav nav-centre, close close-type, footer footer-dark, buttons solid,
     mark: the client's crane, radius sharp, data-ground sand (unused by the frames: the rule list's and the
     differences' frames are dark, on the surface token with a hairline, each window one step lighter),
     palette blue-black-cornflower, type host
     effect: painterly-landscape in the hero's frame, a dusk-blue palette (the one lit picture);
     moment: pinned-chapters (#differences) -->
"""


NAV = """
<header class="nav nav--centre">
  <div class="wrap nav__bar">
    <a class="skip-link" href="#top">Skip to content</a>
    <a class="nav__logo" href="./"><img class="nav__lockup" src="assets/logo-lockup-dark.svg" alt="origami" width="111" height="24"></a>
    <nav class="nav__links" aria-label="Main">
      <div class="nav__item"><a class="nav__link" href="./#playground">Playground</a></div>
      <div class="nav__item"><a class="nav__link" href="./#features">Features</a></div>
      <div class="nav__item"><a class="nav__link" href="./#speed">Speed</a></div>
      <div class="nav__item"><a class="nav__link" href="abap-cleaner.html" aria-current="page">Comparison</a></div>
      <div class="nav__item"><a class="nav__link" href="./#faq">Questions</a></div>
    </nav>
    <div class="nav__actions">
      <a class="nav__link" href="https://github.com/nimble-123/origami">GitHub</a>
      <a class="btn btn--primary" href="./#install">Install origami</a>
    </div>
    <button class="nav__toggle" type="button" aria-expanded="false" aria-label="Open the menu">
      <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d="M2 5h14M2 13h14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>
    </button>
  </div>
</header>
"""


def chip(status):
    return f'<span class="ui-win__st cmp-st cmp-st--{status}">{STATUS[status]}</span>'


def hero(c, rules):
    rows = "\n".join(
        f'                <li class="ui-win__row"><span class="ui-win__who">{html.escape(r["name"])}</span>'
        f'<span class="ui-win__sub">{short_ids(r["ids"]) or "–"}</span>{chip(r["status"])}</li>'
        for r in rules[:14])
    k = c["counts"]
    return f"""
<main id="top">
  <!-- P1 hero collage: the rule table as an app window on the lit frame (the page's one effect behind it),
       and the result for the layout rules in a small card whose three rows arrive one by one (the hero's loop) -->
  <section class="hero hero--collage" data-enter aria-labelledby="hero-h">
    <div class="wrap"><div class="hero-text grid hero__grid">
      <div class="hero__text span-5">
        <h1 id="hero-h">{T["h1"]}</h1>
        <p class="hero__lead">{T["lead"]}</p>
        <div class="btn-row"><a class="btn btn--primary" href="./#install">{T["primary"]}{arrow()}</a><a class="btn btn--secondary" href="#rules">{T["secondary"]}</a></div>
        <p class="hero__proof">{T["proof"]}</p>
      </div>
      <div class="hero__art span-6 start-7" data-fx="painterly-landscape" data-fx-seed="12" data-fx-palette='{{"bg":"#3d506a","accent":"#8eadcf"}}' data-fx-params='{{"blur":1,"brush":0.35,"slope":0,"hillY":0.3,"horizon":0.55,"calm":0.2,"calmX":0.5,"calmY":0.3,"drift":0,"grain":0}}' data-ui-pause-host role="img" aria-label="{T["hero_label"]}">
        <div class="ly-piece ly-piece--main">
          <div class="ui ui-panel ui-win cmp-ui cmp-hwin" data-ui="window" data-ui-still data-open="none">
            <div class="ui-win__bar">{DOTS}<span class="ui-win__crumb">{T["hero_window"]} <i>·</i> <b>{c['total']}</b></span></div>
            <div class="ui-win__body">
              <div class="ui-win__main">
                <div class="ui-win__cols">{"".join(f"<span>{w}</span>" for w in T["hero_cols"])}</div>
                <ul class="ui-win__rows">
{rows}
                </ul>
              </div>
            </div>
          </div>
        </div>
        <div class="ly-piece ly-piece--note ly-float cmp-tally" data-ly-steps="700">
          <p class="ly-float__title">{T["tally_title"]}</p>
          <p class="cmp-tally__row" data-step><span><b>{k['yes']}</b> {T["tally_yes"]}</span>{chip('yes')}</p>
          <p class="cmp-tally__row" data-step><span><b>{k['own']}</b> {T["tally_own"]}</span>{chip('own')}</p>
          <p class="cmp-tally__row" data-step><span><b>{k['no']}</b> {T["tally_no"]}</span>{chip('no')}</p>
        </div>
      </div>
    </div></div>
  </section>
"""


def examples_section(examples, c):
    rows, panels, options = [], [], []
    for n, ((name, title, sub, text), (before, cl, o)) in enumerate(zip(EXAMPLES, examples)):
        slug = name.split(".")[0][3:]
        on = n == 0
        st = "same" if same(cl, o) else "diff"
        rows.append(
            f'                <button class="ui ui-win__row" type="button" role="tab" id="ex-tab-{slug}" aria-controls="ex-{slug}" '
            f'aria-selected="{str(on).lower()}"{"" if on else NOT_TAB}>'
            f'<span class="ui-avatar" data-tone="{n % 5 + 1}" aria-hidden="true">{n + 1:02}</span>'
            f'<span class="ui-win__who">{title}</span><span class="ui-win__sub">{sub}</span>'
            f'<span class="ui-win__st cmp-st cmp-st--{st}">{T["examples_side"][1] if st == "same" else T["examples_side"][2]}</span></button>')
        panels.append(f"""
        <div class="cmp-ex" id="ex-{slug}" role="tabpanel" aria-labelledby="ex-tab-{slug}"{"" if on else " hidden"}>
          <div class="cmp-ex__head"><p class="cmp-ex__title">{title}</p><p>{text}</p></div>
          <div class="cmp-ex__code" tabindex="0" role="region" aria-label="{html.escape(T["examples_code_label"].format(title=title))}">
            {block(T["pane_before"], before, "cmp-block--before")}
            {block(T["pane_cleaner"], cl)}
            {block(T["pane_origami"], o, "cmp-block--ours")}
          </div>
        </div>""")
        options.append(f'<option value="ex-tab-{slug}"{" selected" if on else ""}>{title}</option>')
    k = c["same"]
    rows_html = "\n".join(rows)
    return f"""
  <!-- P2 app-frame: the examples as the list (a tab each, click only) beside the open example: the input, then
       ABAP Cleaner's layout rules and origami on it, run by build.py -->
  <section class="section" id="examples" aria-labelledby="examples-h">
    <div class="wrap">
      <div class="grid cmp-head">
        <h2 class="span-5" id="examples-h">{T["examples_h2"]}</h2>
        <div class="span-6 start-7 stack-4">
          <p class="t-lead">{T["examples_p"]}</p>
          <a class="link" href="{STYLE}">{T["examples_link"]}</a>
        </div>
      </div>
      <label class="cmp-pick"><span>{T["examples_pick"]}</span><select id="ex-pick">{"".join(options)}</select></label>
      <div class="ui ui-app app fill cmp-ui cmp-app" data-visual role="group" aria-label="{T["examples_label"]}">
        <div class="app__pane app__pane--list">
          <div class="ui ui-panel ui-win cmp-list" data-ui="window" data-ui-still data-open="none">
            <div class="ui-win__bar">{DOTS}<span class="ui-win__crumb">{T["examples_window"]} <i>/</i> <b>{T["examples_side"][0]} {c['examples']}</b></span></div>
            <div class="ui-win__body">
              <div class="ui-win__side" aria-hidden="true">
                <span class="ui-win__nav is-on">{T["examples_side"][0]}<em>{c['examples']}</em></span>
                <span class="ui-win__nav">{T["examples_side"][1]}<em>{k}</em></span>
                <span class="ui-win__nav">{T["examples_side"][2]}<em>{c['examples'] - k}</em></span>
              </div>
              <div class="ui-win__main">
                <div class="ui-win__rows" role="tablist" aria-label="Examples" aria-orientation="vertical">
{rows_html}
                </div>
              </div>
            </div>
          </div>
        </div>
        <div class="app__pane app__pane--open">{"".join(panels)}
        </div>
      </div>
    </div>
  </section>
"""


def differences_section(examples):
    by_name = {name: out for (name, *_), out in zip(EXAMPLES, examples)}
    steps = []
    for name, title, text, label, start in STEPS:
        _before, cl, o = by_name[name]
        if start:
            cl, o = statement(cl, start), statement(o, start)
        steps.append(f"""
        <li class="mo-pc__step">
          <h3>{title}</h3>
          <p>{html.escape(text)}</p>
          <figure class="mo-pc__visual mo-pc__visual--lit">
            <div class="ui ui-panel cmp-ui cmp-vis" role="img" aria-label="{html.escape(label)}">
              <div class="cmp-vis__bar">{DOTS}<span>{name}</span></div>
              {block(T["pane_cleaner"], cl)}
              {block(T["pane_origami"], o, "cmp-block--ours")}
            </div>
          </figure>
        </li>""")
    return f"""
  <!-- P3 pinned-chapters (the dealt moment): one difference a step; the frame changes to that step's pair of
       outputs while its two lines open. Two screens live; static rows below 1024 and under reduced motion -->
  <section class="section cmp-h2" id="differences" data-moment="pinned-chapters" aria-labelledby="differences-h">
    <div class="wrap mo-pc__grid">
      <div class="mo-pc__text">
        <h2 id="differences-h">{T["differences_h2"]}</h2>
        <ol class="mo-pc__steps">{"".join(steps)}
        </ol>
      </div>
      <div class="mo-pc__visuals frame"></div>
    </div>
  </section>
"""


def rules_section(rules, c):
    k = c["counts"]
    text = {
        "yes": (T["rules_yes"], STYLE, T["link_style"]),
        "own": (T["rules_own"], STYLE, T["link_style"]),
        "no": (T["rules_no_one"] if k["no"] == 1 else T["rules_no"], None, None),
        "fixed": (T["rules_fixed"], REWRITES, T["link_rewrites"]),
        "planned": (T["rules_planned"], ADR, T["link_adr"]),
        "unplanned": (T["rules_unplanned"], ADR, T["link_adr"]),
    }
    shown = [s for s in STATUS if k[s]]
    tabs, panels, screens = [], [], []
    for n, s in enumerate(shown):
        on = n == 0
        words, href, link = text[s]
        tabs.append(f'<button class="tab" type="button" role="tab" id="tab-{s}" aria-selected="{str(on).lower()}" '
                    f'aria-controls="rules-{s} screen-{s}"{"" if on else NOT_TAB}>{STATUS[s]} <span class="tab__n">{k[s]}</span></button>')
        a = f'<a class="link" href="{href}">{link}</a>' if href else ""
        panels.append(f'<div class="cmp-panel" id="rules-{s}" role="tabpanel" aria-labelledby="tab-{s}"{"" if on else " hidden"}>'
                      f'<p>{words}</p>{a}</div>')
        items = []
        for r in (r for r in rules if r["status"] == s):
            how = rule_links(r["ids"])
            note = html.escape(r["note"])
            line = f"{how}. {note}" if how and note else how or note or T["rules_none"]
            files = f'{r["files"]:,}' if r["files"] else "–"
            items.append(f'<li class="ui ui-rule cmp-rule"><span class="cmp-rule__name">{html.escape(r["name"])}</span>'
                         f'<span class="cmp-rule__n">{files}</span><p class="cmp-rule__how">{line}</p></li>')
        screens.append(f"""
            <div class="at-corner cmp-screen" id="screen-{s}"{"" if on else " hidden"}>
              <div class="ui ui-panel cmp-ui cmp-rules">
                <div class="cmp-rules__bar">{DOTS}<span class="cmp-rules__title">{STATUS[s]} <i>·</i> <b>{n_rules(k[s])}</b></span></div>
                <div class="cmp-rules__cols" aria-hidden="true"><span>{T["rules_cols"][0]}</span><span>{T["rules_cols"][1]}</span></div>
                <ul class="cmp-rules__list" tabindex="0" aria-label="{STATUS[s]}: {n_rules(k[s])}">
                  {"".join(items)}
                </ul>
              </div>
            </div>""")
    return f"""
  <!-- P4 tabs-tour: one tab a status, its sentence and link on the left, its rules in the frame (each with
       origami's rule IDs, the note and the corpus count); the list scrolls inside its window -->
  <section class="section" id="rules" aria-labelledby="rules-h">
    <div class="wrap">
      <div class="grid fill cmp-rules-grid">
        <div class="span-5 cmp-rules-text">
          <div class="section-head">
            <h2 id="rules-h">{T["rules_h2"]}</h2>
            <p>{T["rules_p"]}</p>
          </div>
          <div class="tabs cmp-tabs" role="tablist" aria-label="{T["rules_tabs_label"]}">
            {"".join(tabs)}
          </div>
          <div class="cmp-panels">
            {"".join(panels)}
          </div>
          <p class="cmp-note">{T["rules_note"]}</p>
        </div>
        <div class="frame frame--split frame--fill span-6 start-7 cmp-rules-frame">
          <div class="stage stage--fade-b">{"".join(screens)}
          </div>
        </div>
      </div>
    </div>
  </section>
</main>
"""


def footer():
    return f"""
<!-- P5 footer.closing: close-type on footer-dark, a step darker than the page (as index.html) -->
<footer class="footer closing footer--dark" id="contact" aria-labelledby="close-h">
  <div class="wrap">
    <div class="closing__cta close--type">
      <div class="section-head">
        <h2 id="close-h">{T["close_h2"]}</h2>
        <p class="muted">{T["close_p"]}</p>
      </div>
      <a class="btn btn--primary btn--xl btn--wide" href="./#install">{T["primary"]}{arrow()}</a>
    </div>
    <div class="closing__links">
      <div class="grid">
        <div class="span-4 stack-4">
          <a class="footer__mark" href="./"><img class="footer__lockup" src="assets/logo-lockup-dark.svg" alt="origami" width="148" height="32" loading="lazy"></a>
        </div>
        <div class="span-2 start-6 footer__col"><h3>Product</h3><ul><li><a href="./#playground">Playground</a></li><li><a href="./#features">Features</a></li><li><a href="./#speed">Speed</a></li><li><a href="./#install">Install</a></li><li><a href="./#faq">Questions</a></li></ul></div>
        <div class="span-2 footer__col"><h3>Docs</h3><ul><li><a href="{DOCS}/STYLE.md">Style rules</a></li><li><a href="{DOCS}/CLI.md">Command line</a></li><li><a href="{DOCS}/REWRITES.md">Rewrite rules</a></li><li><a href="{DOCS}/ci.md">CI guide</a></li><li><a href="{DOCS}/adoption.md">Adoption guide</a></li><li><a href="{DOCS}/benchmark.md">Benchmarks</a></li></ul></div>
        <div class="span-3 footer__col"><h3>Project</h3><ul><li><a href="{REPO}">Source on GitHub</a></li><li><a href="{REPO}/blob/main/CHANGELOG.md">Changelog</a></li><li><a href="{REPO}/releases">Releases</a></li><li><a href="abap-cleaner.html">Comparison with ABAP Cleaner</a></li><li><a href="{HOW}">Comparison method</a></li></ul></div>
      </div>
      <p class="footnote">{T["footnote"]}</p>
      <div class="footer__legal">
        <p><a href="./">origami</a> {T["legal"]}</p>
      </div>
    </div>
  </div>
</footer>

<!-- the design system (nav, tabs, the hero's ground and entrance, the moment, the hover layer), then the
     example picker for a phone -->
<script type="module" src="assets/system.js"></script>
<script type="module" src="assets/motion/motion.js"></script>
<script type="module" src="assets/layout/layout.js"></script>
<script type="module" src="compare.js"></script>
</body>
</html>
"""


def page(examples, rows, cleaner, origami, profile_count, corpus):
    rules, counts = classify(rows)
    total = len(rules)
    code_ = sum(counts[s] for s in CHANGES_CODE)
    c = dict(counts=counts, total=total, code=code_, layout=total - code_, profile=profile_count,
             examples=len(EXAMPLES), same=sum(same(cl, o) for _b, cl, o in examples),
             cleaner=cleaner, origami=origami, corpus=f"{corpus:,}")
    words = dict(counts, total=total, code=code_, layout=total - code_, profile=profile_count,
                 examples=c["examples"], same=c["same"], cleaner=cleaner, origami=origami,
                 width=WIDTH, corpus=f"{corpus:,}", **CORPUS)
    global T
    keep = type("Keep", (dict,), {"__missing__": lambda self, k: "{" + k + "}"})(words)   # {title} is filled later
    T = {k: v.format_map(keep) if isinstance(v, str) else v for k, v in COPY.items()}
    return (head(c) + NAV + hero(c, rules) + examples_section(examples, c) + differences_section(examples)
            + rules_section(rules, c) + footer())


def main():
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        cp = compile_java(tmp)
        if "--scan" in sys.argv:
            scan(cp, tmp)
        lines = (HERE / "rules.tsv").read_text().splitlines()
        corpus = int(lines[0].split("\t")[1])
        if corpus != sum(CORPUS.values()):
            sys.exit(f"rules.tsv counts {corpus} files, CORPUS {sum(CORPUS.values())}: update CORPUS")
        rows = [l.split("\t") for l in lines[2:]]
        examples = [format_both(cp, tmp, name) for name, *_ in EXAMPLES]
        profile_count = len(run(["java", "-cp", cp, "Compare", "profile"]).stdout.split())
    version = run([str(ORIGAMI), "--version"]).stdout
    origami = re.search(r"\d+\.\d+\.\d+\S*", version)[0]
    OUT.write_text(page(examples, rows, cleaner_version(), origami, profile_count, corpus))
    print(f"wrote {OUT.relative_to(ROOT)}", file=sys.stderr)


if __name__ == "__main__":
    main()
