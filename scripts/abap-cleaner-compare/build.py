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

EXAMPLES = [
    ("01-calls.abap", "Method calls",
     "Both hang the parameters behind the opening bracket, pad the parameter "
     "keywords to the longest one and align the <code>=</code> signs across "
     "all of them. A call with two or more parameters puts each on its own "
     "line, and one with two or more keywords each keyword, even when the "
     "call would fit on one line."),
    ("02-long-lines.abap", "Lines longer than the limit",
     "origami breaks every statement that does not fit into the line width: "
     "before <code>AND</code> and <code>OR</code>, and before each SQL clause. "
     "ABAP Cleaner's layout rules align lines that are already broken, but "
     "they leave a long line as it is."),
    ("03-own-breaks.abap", "Your own line breaks",
     "origami does not keep line breaks: whatever fits goes on one line, so "
     "two authors always get the same result. ABAP Cleaner keeps the author's "
     "breaks and aligns around them."),
    ("04-declarations.abap", "Declarations",
     "Both align <code>TYPE</code> and <code>VALUE</code> across consecutive "
     "<code>DATA</code> statements and put each item of a chain on its own "
     "line."),
    ("05-signatures.abap", "Method signatures",
     "Both align the section keywords, names and types in a table. origami "
     "always starts the table on the line below the method name; ABAP Cleaner "
     "keeps the first keyword where the input has it, here behind the name."),
    ("06-comments-blank-lines.abap", "Comments and blank lines",
     "Both keep the spaces in front of an end-of-line comment, add a space "
     "after <code>\"</code> when a letter or digit follows, and keep at most "
     "one blank line."),
    ("07-call-function.abap", "CALL FUNCTION",
     "Both put each parameter group on its own line, indented by two, and "
     "align the keywords and <code>=</code> signs across the groups."),
    ("08-letter-case.abap", "Letter case",
     "Both write keywords in upper case and identifiers without a lower-case "
     "letter in lower case; an identifier in mixed case keeps it. Literals and "
     "comments are never changed, and both add a blank line after the "
     "declarations."),
    ("09-cds-view.asddls", "CDS view entity",
     "Both put each clause of the header and each element on its own line, "
     "align the <code>as</code> aliases and add blank lines between the "
     "sections."),
    ("10-aligned-statements.abap", "Aligned statements, COND and SELECT lists",
     "Both tools align consecutive <code>ALIASES</code>, "
     "<code>REDEFINITION</code> and <code>FOR TESTING</code> declarations, "
     "assignments to the same structure, ABAP Doc parameters, the branches of "
     "<code>COND</code> and a <code>SELECT</code> list with aliases, indent "
     "the SQL clauses by two, align the method signature in a table and add "
     "blank lines between the sections and declaration groups."),
    ("11-constructors.abap", "Constructor expressions, SORT and CATCH",
     "Both put each component of a <code>VALUE</code> or <code>NEW</code> "
     "expression and of a table expression on its own line once there are "
     "two, each table row on its own line, the rows of a <code>FOR</code> "
     "below the iteration, and each sort field and exception class on its "
     "own line. ABAP Cleaner leaves <code>REDUCE</code> as written; origami "
     "puts <code>INIT</code>, <code>FOR</code> and <code>NEXT</code> below "
     "each other."),
]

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
    "READ_TABLE": ("fixed", ["ABAP-FIX-045"],
        "READ TABLE ... ASSIGNING with a free key (WITH KEY c = v ...) or INDEX becomes ASSIGN itab[ ... ] TO <fs> from release 7.40, in methods, where every read of sy-subrc compares it with 0; INTO, REFERENCE INTO, TRANSPORTING NO FIELDS (line_exists( ), line_index( )), BINARY SEARCH, table keys and files that read sy-tfill or sy-tleng are left."),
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

STATUS = {
    "yes": ("Same", "origami does the same"),
    "own": ("Own layout", "origami covers this with its own layout"),
    "no": ("No", "layout rule origami does not have"),
    "fixed": ("Implemented", "changes code; implemented in <code>origami fix</code>"),
    "planned": ("Planned", "changes code; planned for <code>origami fix</code>"),
    "unplanned": ("Not planned", "changes code, comments or names; not planned"),
}
CHANGES_CODE = ("fixed", "planned", "unplanned")

GROUPS = {
    "EMPTY_LINES": "Empty lines", "SPACES": "Spaces", "DECLARATIONS": "Declarations",
    "SYNTAX": "Syntax", "COMMANDS": "Commands", "PRETTY_PRINTER": "Pretty printer",
    "ALIGNMENT": "Alignment", "DDL_ANNOTATIONS": "CDS annotations",
    "DDL_POSITION": "CDS line breaks", "DDL_SPACES": "CDS spaces",
    "DDL_ALIGNMENT": "CDS alignment", "DDL_EMPTY_LINES": "CDS empty lines",
}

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

SYNTAX = re.compile(
    r"""(^\*.*|".*|//.*)|('(?:[^']|'')*'?|`(?:[^`]|``)*`?|\|(?:[^|\\]|\\.)*\|?)|\b(\d+)\b|\b([A-Z][A-Z-]*[A-Z])\b"""
)


def paint(line):
    """Same highlighting as site/app.js."""
    out, pos = [], 0
    for m in SYNTAX.finditer(line):
        out.append(html.escape(line[pos:m.start()]))
        cls = "com" if m[1] else "str" if m[2] else "num-lit" if m[3] else "kw"
        out.append(f'<span class="{cls}">{html.escape(m[0])}</span>')
        pos = m.end()
    out.append(html.escape(line[pos:]))
    return "".join(out)


def block(label, text, cls=""):
    code = "\n".join(paint(l) for l in text.rstrip("\n").split("\n"))
    return (f'<div class="cmp-pane {cls}"><div class="pane-label">{label}</div>'
            f'<pre class="sheet code-block" tabindex="0"><code>{code}</code></pre></div>')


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
    return " ".join(link(i) for i in ids)


def rules_table(rows):
    counts = {k: 0 for k in STATUS}
    by_group = {}
    for group, rid, name, _layout, text in rows:
        if rid not in MAP and rid not in FIX:
            sys.exit(f"{rid}: neither in MAP nor in FIX (docs/adr/0001-rewrite-mode.md)")
        status, ids, note = MAP[rid] if rid in MAP else FIX[rid]
        counts[status] += 1
        by_group.setdefault(group, []).append((rid, name, int(text), status, ids, note))
    parts = []
    for group, items in by_group.items():
        parts.append(f'<tbody><tr class="group"><th colspan="4" scope="rowgroup">{GROUPS.get(group, group)}</th></tr>')
        for rid, name, text, status, ids, note in items:
            label = STATUS[status][0]
            changed = f'{text:,}' if text else "–"
            parts.append(
                f'<tr><td><span class="rule-name">{html.escape(name)}</span>'
                f'<code class="rule-id">{rid}</code></td>'
                f'<td class="num">{changed}</td>'
                f'<td><span class="tag {status}">{label}</span></td>'
                f'<td>{rule_links(ids)}{" " if ids and note else ""}{html.escape(note)}</td></tr>')
        parts.append("</tbody>")
    return counts, "\n".join(parts)


def page(examples, rows, cleaner, origami, profile_count):
    counts, table = rules_table(rows)
    total = sum(counts.values())
    code = sum(counts[k] for k in CHANGES_CODE)
    layout = total - code
    cmp = []
    for (name, title, text), (before, c, o) in zip(EXAMPLES, examples):
        slug = name.split(".")[0][3:]
        cmp.append(f"""
      <section class="cmp" id="{slug}" aria-labelledby="{slug}-title">
        <h3 id="{slug}-title">{title}</h3>
        <p>{text}</p>
        {block("Before", before, "before")}
        <div class="cmp-pair">
          {block("ABAP Cleaner, layout rules", c)}
          {block("origami", o, "ours")}
        </div>
      </section>""")
    legend = "".join(
        f'<li><span class="tag {k}">{v[0]}</span> {v[1]}: <strong>{counts[k]}</strong></li>' for k, v in STATUS.items())
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'none'">
  <title>origami and ABAP Cleaner</title>
  <meta name="description" content="The same ABAP and CDS code formatted by ABAP Cleaner's layout rules and by origami, and every ABAP Cleaner rule next to origami's rules.">
  <meta name="color-scheme" content="dark">
  <meta name="theme-color" content="#0d0e14">
  <link rel="icon" href="assets/favicon.svg" type="image/svg+xml">
  <link rel="apple-touch-icon" href="assets/apple-touch-icon.png">
  <link rel="preload" href="fonts/inter-latin.woff2" as="font" type="font/woff2" crossorigin>
  <link rel="preload" href="fonts/geist-mono-latin.woff2" as="font" type="font/woff2" crossorigin>
  <link rel="stylesheet" href="style.css">
  <script src="nav.js" defer></script>
</head>
<body class="abap-cleaner">
  <!-- Generated by scripts/abap-cleaner-compare/build.py; do not edit. -->
  <a class="skip" href="#main">Skip to content</a>

  <header class="top">
    <div class="top-in">
      <a class="brand" href="./" aria-label="origami home">
        <img src="assets/logo-small-dark.svg" alt="" width="26" height="26">
        <span>origami</span>
      </a>
      <button class="menu-button" type="button" aria-expanded="false" aria-controls="site-nav">
        <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path class="menu-open" d="M4 8h16M4 16h16"/><path class="menu-close" d="M6 6l12 12M18 6L6 18"/></svg>
        <span>Menu</span>
      </button>
      <nav id="site-nav" aria-label="Sections">
        <a href="#examples">Examples</a>
        <a href="#rules">All rules</a>
        <a href="./#playground">Playground</a>
        <a href="https://github.com/nimble-123/origami">GitHub</a>
        <a class="nav-cta" href="./#install">Install</a>
      </nav>
    </div>
  </header>

  <main id="main">
    <section class="page-head" aria-labelledby="title">
      <h1 id="title">origami and ABAP Cleaner</h1>
      <p class="lede">ABAP Cleaner cleans up code: it replaces obsolete statements, removes unused variables and also lays the code out. origami formats: it lays the code out and never changes it. A separate, opt-in command, <code>origami fix</code>, rewrites code with {counts["fixed"]} rules, each checked when it runs. This page compares the layout: the same code, formatted by ABAP Cleaner's layout rules and by origami. The table at the end lists every ABAP Cleaner rule, also those that change code.</p>
      <dl class="setup">
        <dt>ABAP Cleaner</dt>
        <dd>{cleaner}, default profile reduced to its {profile_count} layout rules with their default options (<a href="https://github.com/nimble-123/origami/tree/main/scripts/abap-cleaner-compare">how</a>). Checked on 2026-11-23 on the 1,964 ABAP and 144 CDS files of the test corpus: these rules change no code and delete no comment; the only reordering is a closing bracket moved in front of a comment or pragma.</dd>
        <dt>origami</dt>
        <dd>{origami}, default settings (style <code>aligned</code>).</dd>
        <dt>Both</dt>
        <dd>Line width 120, keywords in upper case, indent 2.</dd>
      </dl>
    </section>

    <section id="examples" class="band" aria-labelledby="examples-title">
      <div class="section-head">
        <h2 id="examples-title">The same code, twice</h2>
        <p>Each input was run through both tools as it is. Since 0.4, origami's default style follows ABAP Cleaner's layout; the differences that remain come from one choice: origami breaks every line that is too long and ignores the author's line breaks. <code>style = "compact"</code> keeps the layout of origami 0.3.</p>
      </div>
      {"".join(cmp)}
    </section>

    <section id="rules" class="band" aria-labelledby="rules-title">
      <div class="section-head">
        <h2 id="rules-title">Every ABAP Cleaner rule</h2>
        <p>ABAP Cleaner {cleaner} has {total} rules. {code} of them change code, comments or names; formatting never does that, it checks its own output token by token. Of the other {layout}, origami does {counts["yes"]} the same way and covers {counts["own"]} with its own layout; {counts["no"]} have no counterpart.</p>
        <p>For the {code} that change code there is <a href="{REWRITES}">origami fix</a>, a separate command that is opt-in and experimental. It has {counts["fixed"]} of them, plans {counts["planned"]} more and does not plan {counts["unplanned"]}: those need knowledge origami does not have (types, other objects, word lists) or are out of scope. The decision and the classification: <a href="{ADR}">ADR 0001</a>.</p>
      </div>
      <ul class="legend">{legend}</ul>
      <div class="table-wrap" tabindex="0">
        <table class="rules">
          <caption class="sr-only">ABAP Cleaner rules and origami</caption>
          <thead><tr><th scope="col">ABAP Cleaner rule</th><th scope="col" class="num">Files with changed code or comments</th><th scope="col">origami</th><th scope="col">How origami handles it</th></tr></thead>
          {table}
        </table>
      </div>
      <p class="table-note">"Files with changed code or comments": each rule was run alone over the {{corpus}} ABAP and CDS files of the test corpus; the number counts files where more than whitespace and letter case changed. A rule that changes only names (CamelCase) shows –.</p>
    </section>
  </main>

  <footer class="foot">
    <div class="foot-in">
      <div class="foot-brand">
        <a class="brand" href="./" aria-label="origami home"><img src="assets/logo-small-dark.svg" alt="" width="22" height="22"><span>origami</span></a>
        <p>ABAP Cleaner is SAP's open-source tool (Apache-2.0), not part of origami. Generated by <code>scripts/abap-cleaner-compare/build.py</code>.</p>
      </div>
      <nav class="foot-cols" aria-label="Footer">
        <div><h2>origami</h2><a href="./">Home</a><a href="./#playground">Playground</a><a href="./#install">Install</a></div>
        <div><h2>Docs</h2><a href="{STYLE}">Style rules</a><a href="https://github.com/nimble-123/origami/tree/main/scripts/abap-cleaner-compare">How this page is made</a></div>
      </nav>
    </div>
  </footer>
</body>
</html>
"""


def main():
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        cp = compile_java(tmp)
        if "--scan" in sys.argv:
            scan(cp, tmp)
        lines = (HERE / "rules.tsv").read_text().splitlines()
        corpus = f"{int(lines[0].split(chr(9))[1]):,}"
        rows = [l.split("\t") for l in lines[2:]]
        examples = [format_both(cp, tmp, name) for name, *_ in EXAMPLES]
        profile_count = len(run(["java", "-cp", cp, "Compare", "profile"]).stdout.split())
    origami = run([str(ORIGAMI), "--version"]).stdout.strip()
    text = page(examples, rows, cleaner_version(), origami, profile_count).replace("{corpus}", corpus)
    OUT.write_text(text)
    print(f"wrote {OUT.relative_to(ROOT)}", file=sys.stderr)


if __name__ == "__main__":
    main()
