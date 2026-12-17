# origami rewrite rules

`origami fix` rewrites ABAP code, and CDS annotations (section "CDS"),
with rules that change tokens, not only layout, and then formats the result like `origami format`. The decision and
its limits are recorded in [ADR 0001](adr/0001-rewrite-mode.md). This
document specifies each rule exactly enough that the rule and its checker
can be written independently of each other.

* **Opt-in.** Every rule is off until its ID is listed in `origami.toml`.
  Without a list, `origami fix` rewrites nothing and only formats.
* **Rewrite, then format.** The rules run first, a checker verifies their
  edits, and the formatter then works on the rewritten tokens. Its
  self-check ([INVARIANTS.md](INVARIANTS.md)) compares its output with the
  rewritten tokens, not with the input.
* **Experimental.** The behaviour of a rule may change in a minor version,
  until it meets the criteria of "Stability of the rules" (none does yet).
* **Scope of the proof.** Each rule is checked against its specification at
  run time, and its output on the test corpus is compared with ABAP Cleaner
  and parsed by abaplint. Equivalence is shown against these two tools, not
  against the ABAP compiler. ABAP-FIX-018 and 019 rest, besides, on
  properties of a released SAP class, documented or tested on a system
  (section "Rules that rest on a released SAP class").

Implemented in `crates/origami_fix`: the rules in `src/rules/`, their
checks, written apart from them, in `src/checks/`. This document is the
specification both are written from.

## Configuration

```toml
[fix]
rules = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003", "ABAP-FIX-004", "ABAP-FIX-005", "ABAP-FIX-006", "ABAP-FIX-007", "ABAP-FIX-008", "ABAP-FIX-009",
         "ABAP-FIX-010", "ABAP-FIX-011", "ABAP-FIX-012", "ABAP-FIX-013", "ABAP-FIX-014", "ABAP-FIX-015",
         "ABAP-FIX-016", "ABAP-FIX-017", "ABAP-FIX-018", "ABAP-FIX-019", "ABAP-FIX-020", "ABAP-FIX-021", "ABAP-FIX-022",
         "ABAP-FIX-023", "ABAP-FIX-024", "ABAP-FIX-025", "ABAP-FIX-026",
         "ABAP-FIX-027", "ABAP-FIX-028", "ABAP-FIX-029", "ABAP-FIX-030", "ABAP-FIX-031",
         "ABAP-FIX-032", "ABAP-FIX-033", "ABAP-FIX-034", "ABAP-FIX-038", "ABAP-FIX-039",
         "ABAP-FIX-040", "ABAP-FIX-041", "ABAP-FIX-042", "ABAP-FIX-043", "ABAP-FIX-044",
         "ABAP-FIX-045", "CDS-FIX-001"]
abap_release = "7.54"
```

or, with a preset:

```toml
[fix]
rules = "all"                         # every rule
rules = ["all", "-ABAP-FIX-005"]      # every rule but one
abap_release = "7.58"                 # ABAP Cleaner: --release 758
```

* `rules` is a list of rule IDs. The first version has no per-rule options.
* An entry of the list can also be a **preset**, which stands for a set of
  rules, and the whole value can be one preset as a string
  (`rules = "all"`). An entry `-ID` takes that rule out again, wherever it
  stands in the list; it is applied after all presets and IDs. The presets:
  * `all`: every rule of this document that the build has, the warning
    rules included. A release that adds a rule adds it to `all`.
  * `cleaner-default`: the rules whose ABAP Cleaner rule (section
    "Verification") is active in ABAP Cleaner's default profile (1.29.2).
    Each of them is today, so it holds the same rules as `all`; it differs
    once a rule is added whose ABAP Cleaner rule is off by default.
  A name that is neither a rule ID nor a preset is E020, after `-` too.
* `origami fix --list-rules` prints every rule of the build with its title,
  language, kind (rewrite or warning), minimum `abap_release` and status
  (section "Stability of the rules"), and the presets;
  `origami fix --list-rules --json` prints the same as JSON, with the IDs of
  each preset and the corresponding ABAP Cleaner rule. A test compares the
  list with the headings of this document.
  `ABAP-FIX-…` rules run on ABAP files, `CDS-FIX-…` rules on CDS files
  (section "CDS sources (E4)"); one list holds both, and a rule never runs
  on a file of the other family.
* An ID that is not specified in this document is a configuration error
  (E020), and so is a value that is not a list of strings. A rule listed
  twice runs once.
* The order of the list does not matter: the rules always run in the order
  of their IDs (F.7).
* `abap_release` does not concern the CDS rules.
* `abap_release` is the ABAP release the code must compile against, as a
  string in one of two spellings: `"7.54"`, as in ABAP Cleaner's list of
  releases and in SAP's release notes, or `"754"`, as in ABAP Cleaner's
  `--release` and in the release ADT reports for a system. The major
  release is 7, 8 or 9, the minor release has two digits (`"7.02"`,
  `"7.40"`, `"7.58"`, `"8.16"`). Releases compare by their number, as
  ABAP Cleaner 1.29.2 compares them (`Rule.isCleanupAllowedFor`): 7.02 <
  7.40 < 7.58 < 8.16. Any other value, `"7.5"` and `"latest"` included, is
  E020, and so is a value that is not a string. Without the setting, no
  release is known.
* A rule may have a **minimum release**, stated in its section. It runs
  only when `abap_release` is set and at least that release. A rule listed
  in `rules` that does not run for this reason is reported once per
  configuration file, as W102 (a warning: the run goes on, exit 0, 5 with
  `--strict`), not silently left out. Of the rules of this document,
  ABAP-FIX-006 (7.54), ABAP-FIX-010 and ABAP-FIX-045 (7.40), ABAP-FIX-011 (7.52),
  ABAP-FIX-034, ABAP-FIX-040 and ABAP-FIX-041 (7.02) have one; the others have
  none. ABAP-FIX-020 and ABAP-FIX-021 write string
  templates and the short form of `VALUE`, but only where the input
  already uses `&&` (which came with string templates) or `VALUE`.
  ABAP-FIX-018 and ABAP-FIX-019 have none; they rest on a released SAP
  class (section "Rules that rest on a released SAP class") and are
  implemented, tested on SAP_BASIS 816 SP 1. ABAP-FIX-038 has none and is
  built only with the feature `cds-names` (the `origami` command has it,
  the playground does not).
  ABAP-FIX-022 to 026 have no minimum release; they need engine stage E2
  (section "Edits"). ABAP-FIX-027 to 031 have none either; 027, 028, 030
  and 031 need engine stage E2b. ABAP-FIX-032 and 033 have none, and they
  and ABAP-FIX-034 need engine stage E3, and so does ABAP-FIX-039, which has
  no minimum release. ABAP-FIX-035 to 037 are not planned (their
  sections).
  ABAP-FIX-040 and 041 have the minimum release 7.02, ABAP-FIX-042 none;
  all three need engine stage E5 (section "Local declarations (E5)").
* A rule may also depend on the release in what it writes (for example
  `ADD 1 TO x` as `x += 1` from 7.54 and as `x = x + 1` below). The rule
  and its check read the configured release; such a rule states the
  difference in its "After".
* ABAP-FIX-043 and ABAP-FIX-044 are warning rules: listed in `rules`, they
  report W006 and W007 and change nothing (section "Warnings without a
  change"). They have no minimum release.
* An unknown key in `[fix]` is W101, as for every other section.
  `origami format` does not read `[fix]`.

`abap_release` and ABAP Cleaner's `--release` name the same releases:

| `abap_release` | ABAP Cleaner `--release` |
|---|---|
| `"7.02"` or `"702"` | `702` |
| `"7.40"` or `"740"` | `740` |
| `"7.54"` or `"754"` | `754` |
| `"7.58"` or `"758"` | `758` |
| `"8.16"` or `"816"` | `816` |

Any release of that form works the same way; the table shows the minimum
releases of the rules and the newest ones.

### Stability of the rules

Every rule is **experimental** today: its output may change in a minor
version, and `--list-rules` shows the status `experimental`. A rule becomes
**stable** when all of these hold, and the pull request that says so changes
its status in `crates/origami_fix/src/catalog.rs` and in the changelog:

1. It has been part of at least three minor releases without a change to
   what it writes, other than fixes that make it rewrite less or that make
   it match this document.
2. On the test corpus (`cargo xtask fix-compare`) every statement in which
   its output differs from ABAP Cleaner's belongs to a difference its
   section documents (no "unexplained" row), and abaplint parses every file
   it rewrote.
3. Neither the corpus nor `cargo xtask stress` produces a W005 for it, and
   its fixtures cover each precondition of its section.
4. No bug report against it is open, and its section has no open question.

A stable rule changes its output only to fix a bug; such a change is listed
in the changelog with the rule's ID, as a change of formatted output is.
A rule that turns out to need a change in what it writes goes back to
experimental for that release.

## Terms

The rules work on the tokens of `crates/origami_abap/src/lexer.rs`. Comments
are not tokens; each is attached to a token (INVARIANTS.md, section 3).
Pragmas are tokens of kind `PRAGMA`. A token is **glued** when no
whitespace, line break or comment separates it from the token before it.
Word texts are compared without regard to letter case.

* **Statement.** The tokens from the token after the previous period (or
  the start of the file) up to and including the next period, as found by
  the structural pass (`crates/origami_abap/src/structure.rs`). A chain is
  one statement. The comments of a statement are the comments attached to
  its tokens.
* **Keyword position.** The first token of a statement is in keyword
  position when it is a `WORD` and the second token is neither a glued `(`,
  `[` or selector nor one of the words `=` `?=` `+=` `-=` `*=` `/=` `&&=`
  (the test `keyword_position` in `structure.rs`). Otherwise it is in name
  position: the statement is an assignment or a method call.
* **Name word.** A `WORD` that is glued to the token before it (`eq` in
  `lo->eq`, `t~eq`), or that is followed by a glued `(`, `[` or selector
  (`eq( )`, `eq[ 1 ]`, `ne->x`). A name word is never read as a keyword or
  operator. A **free word** is a `WORD` that is not a name word.
* **Reserved words.** The free words in these sets:
  * operators: `=` `<>` `<` `>` `<=` `>=` `><` `=<` `=>` `EQ` `NE` `LT`
    `GT` `LE` `GE` `?=` `+=` `-=` `*=` `/=` `&&=` `+` `-` `*` `/` `**`
    `DIV` `MOD` `&&` `&` `BIT-AND` `BIT-OR` `BIT-XOR` `BIT-NOT`;
  * logical words: `AND` `OR` `EQUIV` `NOT` `IS` `IN` `BETWEEN` `LIKE`
    `ESCAPE` `EXISTS` `CASE`;
  * openers: `IF` `ELSEIF` `WHILE` `CHECK` `ASSERT` `CONDITION` `UNTIL`
    `WHERE` `ON` `HAVING` `WHEN`;
  * enders: `THEN` `ELSE` `NEXT` `FOR` `LET` `VARY` `UP` `GROUP` `ORDER`
    `INTO` `APPENDING` `UNION` `INTERSECT` `EXCEPT` `INNER` `LEFT` `RIGHT`
    `CROSS` `JOIN` `FIELDS` `OFFSET` `BYPASSING` `CONNECTION` `PACKAGE`
    `%_HINTS`.

  The comparison operators `CO` `CN` `CA` `NA` `CS` `NS` `CP` `NP`, their
  `BYTE-` forms and `O` `Z` `M` are not reserved: they are plausible names
  (`o`, `m`), and a name in an operator position is caught by the other
  neighbour (see "Operand end, operand start"). `ALL`, `ANY` and `SOME` are
  not reserved either; in ABAP SQL they start an operand.
* **Operand end.** A `)`, a `]`, a character or string literal, a
  `TEMPLATE_FULL` or `TEMPLATE_TAIL`, a name word, or a free word that is
  not reserved.
* **Operand start.** A `(` that is not glued, a character or string
  literal, a `TEMPLATE_FULL` or `TEMPLATE_HEAD`, an `@`, a name word, or a
  free word that is not reserved.
* **Neighbours.** The previous and next token of a token, skipping `PRAGMA`
  tokens. Where a rule says "the previous token", "the token before" or
  "the token after", it means the adjacent token, pragmas included.
* **Brackets.** `(`/`)`, `[`/`]`, and a string template, where
  `TEMPLATE_HEAD` opens, `TEMPLATE_MIDDLE` closes and opens again, and
  `TEMPLATE_TAIL` closes. A bracket is **nested** when it is
  * a `(` glued to the token before it (a call, a constructor expression
    such as `COND #(`, `DATA(`, an offset and length `+30(*)`),
  * a `[` (table expressions, SQL path filters),
  * a `(` that is not glued and whose next token is the free word `SELECT`
    (a subquery), or
  * the embedded expressions of a string template.

  Any other `(` is a **plain** bracket: logical and arithmetic brackets,
  SQL value lists after `IN`.
* **Depth.** Counted from a given token, over plain brackets only; the
  tokens inside a nested bracket are skipped as a whole, including the
  bracket tokens.
* **Data object.** A token sequence that names a data object, or is a
  literal, without a call and without an expression: a head, then any number
  of selector pairs, then at most one glued bracket.
  * The head is a `WORD`, a character literal or a string literal. The word
    `DATA` or `FINAL` followed by a glued `(` is not a head (an inline
    declaration). A head is a **name** when it is a `WORD` whose text does
    not start with a digit or a sign (the lexer reads numbers as words: `1`
    and `-1` are data objects, but not names).
  * A selector pair is a `SELECTOR` glued to the token before it and a
    `WORD` glued to the selector (`lo_obj->attr`, `zcl_c=>c_max`,
    `lr_ref->*`, `lo_obj->if_x~attr`).
  * A glued bracket is a `(` glued to the token before it, at least one
    token, and a `)`, every one of these tokens glued to the token before
    it, and every token between the two brackets a `WORD` or a literal (no
    bracket, no pragma): an offset and length (`lv_date+4(2)`,
    `lv_x+lv_off(lv_len)`, `lv_x(*)`) or a text symbol (`'Total'(001)`).

  Data objects: `lv_count`, `ls_struc-comp`, `<ls_line>-comp`, `sy-subrc`,
  `1`, `-1`, `'X'`, `zcl_c=>c_max`, `lo_obj->attr-comp`. Not data objects:
  `get( )` (a blank follows the `(`: a call), `lt_tab[ 1 ]`, `VALUE #( )`,
  `a + b`, `|text|`, `DATA(lv_x)`. Every part after the head is glued, so a
  data object is read forward from its head and ends at the first token
  that does not continue it; it never contains a comment or a pragma.
* **Inline declaration.** The `WORD` `DATA` or `FINAL`, a glued `(`, a glued
  `WORD` and a glued `)`: `DATA(lv_x)`, `FINAL(lv_x)`.
* **Variable name.** The variable name of a `WORD` is its text up to the
  first `-` or `+`, or its whole text if it has neither: `ls_s` for
  `ls_s-comp`, `lv_x` for `lv_x+2`. The lexer keeps an offset in the word
  and gives the length a glued bracket of its own: `lv_x+2(3)` is the
  `WORD` `lv_x+2`, `(`, `3`, `)`; `lv_x(3)` is `lv_x`, `(`, `3`, `)`;
  `<fs>+2(1)` and `ls_s-comp+2(1)` start with the `WORD`s `<fs>+2` and
  `ls_s-comp+2`. Variable names are compared without regard to letter case.
  A name (see "Data object") says that a word is not a number; its variable
  name says which data object it starts from.
* **Names.** A `WORD` names a variable name N when its own variable name is
  N, or when the variable name of the text after one of its `+` is N (an
  offset given by a variable): `lv_x`, `lv_x-comp`, `lv_x+2`, `lv_y+lv_x`
  and `ls_s-comp+lv_x` all name `lv_x`. A length given by a variable is a
  `WORD` of its own inside the glued bracket. Where a rule asks whether a
  variable is used, it asks which `WORD`s name the variable name of its
  target.
* **Tail.** The `PRAGMA` tokens directly in front of a statement's period;
  there may be none. A rule that rewrites up to the end of a statement
  leaves the tail and the period where they are.
* **Call bracket.** A `(` glued to a `WORD` and followed by a token that is
  not glued, with the `)` that closes it: the bracket of `m( … )`, unlike
  the offset and length of `x+2(3)` or the dynamic name of `o->(name)`.
* **Blocks, procedures, loops.** The structural pass pairs each statement
  that opens a block with the statement that closes it
  (`crates/origami_abap/src/block_pairs.rs`): `IF` with `ENDIF`, `LOOP`
  with `ENDLOOP`, a `SELECT` or `WITH` that opens a loop with `ENDSELECT` or
  `ENDWITH`, and so on. A statement **lies in** a block when it stands
  between the two. A **procedure** is a block whose opener has the lead
  word (section ABAP-FIX-003, "Structure level") `METHOD`, `FORM` or
  `FUNCTION`. A **loop** is a block whose opener has the lead word `LOOP`,
  `DO`, `WHILE`, `SELECT`, `WITH` or `PROVIDE`.
* **Local variable.** A `WORD` V is a local variable for a statement S that
  lies in a procedure when a statement of that procedure in front of S
  declares it: a statement whose lead word is `DATA`, whose structure level
  (section ABAP-FIX-003) is 0, that contains no `BEGIN OF` and no `END OF`,
  and one of whose chain elements starts with a `WORD` whose text equals
  V's variable name. A **chain element** of a declaration is the token
  sequence after its lead word, or after a colon directly behind the lead
  word, up to the next `COMMA` at depth 0 or the period. Parameters,
  attributes, global variables and `STATICS` are not local variables;
  neither is a component declared between `DATA BEGIN OF` and `DATA END OF`.
* **Constant.** A character literal or string literal that is not followed
  by a glued `(` (`'Total'(001)` is a text symbol, a data object), a
  `TEMPLATE_FULL`, or a `WORD` whose text starts with a digit, or with `-`
  followed by a digit (`1`, `-1`). Nothing changes the value of a constant,
  and evaluating it has no side effect and cannot fail.
* **Fallible.** A data object (see "Data object") is fallible when its head
  starts with `<` (a field symbol, which can be unassigned), when it contains
  the selector `->` (a reference, which can be initial), when any of its
  `WORD`s contains `+`, the head or a word after a selector
  (`lv_x+2`, `zcl_c=>attr+2`), or when its head is a name and it ends in a
  glued bracket (an offset or length, which can lie outside the data object
  at run time). Reading a data object that is not fallible has no side
  effect and cannot fail.
* **Commute.** Two operands commute when one of them is a constant; when
  both are data objects and at most one of them is fallible; or when both
  are data objects whose heads start with `<` and have the same variable
  name and neither contains a selector, a `+` or a glued bracket
  (`<ls_line>-a` and `<ls_line>-b`: both fail or neither does, in the same
  way). Two operands that commute give the same values and the same failure
  in either order of evaluation.
* **Assignment list.** A token range read as `n1 = v1 n2 = v2 …`. Its
  **names** are the `WORD`s of the range that stand at depth 0 within the
  range (see "Depth"), are not glued and are followed by a free `WORD` `=`
  at depth 0. The range starts with a name, and the **value** of each name
  is the tokens after its `=` up to the next name or the end of the range,
  at least one token. A name with its `=` and its value is an
  **assignment**. A range that does not start with a name, or in which a
  value is empty, is no assignment list.
* **Expression statement.** A statement whose first token is a `WORD` in
  name position (an assignment or a method call), or a `WORD` in keyword
  position with one of the words `APPEND` `ASSERT` `CALL` `CASE` `CHECK`
  `COLLECT` `CREATE` `DELETE` `ELSEIF` `FIND` `IF` `INSERT` `LOOP`
  `MESSAGE` `MODIFY` `RAISE` `READ` `REPLACE` `RETURN` `SPLIT` `WHEN`
  `WHILE` `WRITE`. A statement whose first token is a pragma (`##NEEDED
  lv_x = 'a' && lv_b.`) is no expression statement. Macro calls are not expression statements
  either: their first word is the macro's name, and their arguments are
  text that the macro body places.

### Logical regions

ABAP-FIX-001 and ABAP-FIX-002 change tokens only inside a logical region:
a token range in which a logical expression stands. Regions exist only in
statements **in scope**: statements whose first token is in name position,
or in keyword position with one of the words `IF` `ELSEIF` `WHILE` `CHECK`
`ASSERT` `WAIT` `LOOP` `DELETE` `MODIFY` `SELECT` `WITH` `OPEN` `UPDATE`
`RETURN` `APPEND` `INSERT` `CALL` `RAISE` `READ`. A statement whose first
token is not a `WORD` is out of scope. Every other statement is out of scope
too: declarations, `SUBMIT`, `SELECT-OPTIONS`, `PARAMETERS`,
`RANGES`, `SET PARAMETER`, `PROVIDE`, `WHEN`, macro calls, and statements no
grammar knows.

A region starts at the token after its opener:

| Opener | Where | Region starts |
|---|---|---|
| first token `IF`, `ELSEIF`, `WHILE`, `CHECK`, `ASSERT` | statement | at the second token. Exception: when the second token of an `ASSERT` statement is the free word `ID`, the region starts after the first free `CONDITION` at depth 0, and without such a `CONDITION` the statement has no region |
| first token `WAIT` | statement | after the first free `UNTIL` at depth 0 |
| free `WHERE` at depth 0 | statements starting with `LOOP`, `DELETE`, `MODIFY`, `SELECT`, `WITH`, `OPEN`, `UPDATE` | after `WHERE` |
| free `WHERE` whose innermost enclosing bracket is nested | every statement in scope (`FOR … WHERE ( … )`, `FILTER #( … WHERE … )`, subqueries) | after `WHERE` |
| free `ON`, `HAVING` | statements starting with `SELECT`, `WITH`, `OPEN` | after the word |
| free `WHEN`, not the first token | every statement in scope (`COND`, `SWITCH`, SQL `CASE`) | after `WHEN` |
| free `WHILE`, `UNTIL` whose innermost enclosing bracket is nested | every statement in scope (`FOR` iterations) | after the word |
| `xsdbool` or `boolc`, not glued to the token before it and followed by a glued `(` | every statement in scope | at the first token inside the bracket |

The openers named by a statement's first token count only when that token
is in keyword position. A `WHERE`, `WHILE` or `UNTIL` in a plain bracket
inside a nested one opens no region. When regions overlap, a token belongs
to the innermost one, the one that starts last.

A region ends before the first of these tokens, read from its start with
nested brackets skipped: the period; a token that closes a bracket opened
before the region start (the `)` of `xsdbool( … )`, a `TEMPLATE_TAIL`); at
depth 0, a free opener or ender. Commas and colons do not end a region, so
`CHECK: a EQ b, c NE d.` is one region. The tokens inside nested brackets
never belong to the region; an opener inside them starts a region of its
own.

A word that is reserved but used as a name (a variable `group`, a column
`where`) can end a region early or start one where there is none. An early
end only leaves tokens unchanged. A region where there is none would need
more to go wrong: ABAP-FIX-001 also needs an operand on both sides of the
operator, and a reserved word never counts as an operand; ABAP-FIX-002
needs the complete `NOT … IS` predicate pattern.

### Negated conditions

ABAP-FIX-027, 028, 030 and 031 write the negation **N(c)** of a condition
c: the tokens of an `IF` or `CHECK` statement after its first token, up to
and without the period. c holds no `PRAGMA`, `COLON` or `COMMA` (the rules
leave such statements). N(c) is a token operation, read on c alone.

The **operator words** of c are its free words (section "Terms") at depth
0 that are one of `AND` `OR` `EQUIV` `NOT` `IS` `IN` `BETWEEN`, or a
comparison operator of the table below. c is **one relational expression**
when no operator word is `OR` or `EQUIV` and there are no more `AND`s than
`BETWEEN`s (the `AND` of `BETWEEN … AND`). The first line that applies
gives N(c):

| # | c | N(c) |
|---|---|---|
| 1 | one data object (section "Terms"), such as `sel` | none: the rule does not apply |
| 2 | not one relational expression | `NOT ( c )`: the new tokens `NOT` and `(` in front, `)` behind, none glued |
| 3 | starts with the operator word `NOT` | c without that `NOT` |
| 4 | one operator word, a comparison operator, with tokens of c in front of it and after it | c with that operator replaced by its complement |
| 5 | operator words `IS`, or `IS` `NOT` with `NOT` the token directly after `IS` | c with a new `NOT` after `IS`, or without that `NOT` |
| 6 | operator words `IN`, or `NOT` `IN` with `NOT` the token directly in front of `IN` | c with a new `NOT` in front of `IN`, or without that `NOT` |
| 7 | operator words `BETWEEN` `AND`, or `NOT` `BETWEEN` `AND` with `NOT` the token directly in front of `BETWEEN` | c with a new `NOT` in front of `BETWEEN`, or without that `NOT` |
| 8 | any other | `NOT c`: the new token `NOT` in front, not glued |

Complements (line 4), written as new tokens in upper case:

| Operator | Complement |
|---|---|
| `=` `EQ` | `<>` |
| `<>` `NE` `><` | `=` |
| `<` `LT` | `>=` |
| `>=` `GE` `=>` | `<` |
| `>` `GT` | `<=` |
| `<=` `LE` `=<` | `>` |
| `CO` / `CN`, `CA` / `NA`, `CS` / `NS`, `CP` / `NP` | each other |

In lines 5 to 7, the operator words of c are exactly the ones the line
names, in that order, and "directly after" and "directly in front of" mean
the adjacent token of c: `a IS NOT INITIAL` and `a NOT IN r` match, and so
does `a NOT BETWEEN 1 AND 5`.

Kept: every token of c that the line does not name, with its comments and
its `glued` flag. Removed: the `NOT` of lines 3, 5, 6 and 7, the operator
of line 4. New: the complement of line 4 takes the `glued` flag of the
operator it replaces; every other new token (`NOT`,
`(`, `)`) is not glued. Every new word is written in upper case.

**Why these lines.** Topic `ABENLOGEXP_NOT`: "`NOT` negates a logical
expression", and "The operator `NOT` binds stronger than `AND`, `OR`, and
`EQUIV`". So a `NOT` in front of c negates c only when c is one relational
expression (lines 3 and 8); for any other c the brackets of line 2 are
needed, and topic `ABENLOGEXP_BRACKET` allows a complete logical
expression in brackets. ABAP logic has two values (topic `ABENLOGEXP`: the
result "is a truth value, which means it can be true or false"), so the
negation of a negation is the expression itself (line 3). Line 4: topic
`ABENLOGEXP_ANY_OPERAND` defines each size comparison as true exactly when
the values compare so, after the comparison rules (`ABENLOGEXP_RULES`) have
brought both operands to one comparison type, and lists the equivalent
spellings; the obsolete `><`, `=<` and `=>` are replaced by `<>`, `<=` and
`>=` (`ABENOBSOLETE_LOGEXP_OP`). The complement of each comparison is the comparison
that is true exactly when it is false. Topic `ABENLOGEXP_STRINGS`: `CN` is
true exactly when `CO` is false, and so for `NA`/`CA`, `NS`/`CS` and
`NP`/`CP`; it also sets `sy-fdpos` for the pair the same way ("`sy-fdpos`
is set in the same way as for `CO`"), so a statement after the rewrite that
reads `sy-fdpos` reads the same value. Line 5: topics `ABENLOGEXP_INITIAL`,
`ABENLOGEXP_BOUND`, `ABENLOGEXP_ASSIGNED`, `ABENLOGEXP_SUPPLIED` and
`ABENLOGEXP_INSTANCE_OF`: "With the addition `NOT`, the expression is true
if" the predicate does not hold. Line 6: topic `ABENLOGEXP_SELECT_OPTION`,
`operand [NOT] IN range_tab`, true when the conditions of the ranges table
are not met "if the addition `NOT` is specified". Line 7: topic
`ABENLOGEXP_BETWEEN` defines `operand [NOT] BETWEEN operand1 AND operand2`
as `[NOT] ( operand >= operand1 AND operand <= operand2 )`. Line 8 takes
everything else that is one relational expression: a predicative method
call or predicate function (`ABENPREDICATIVE_METHOD_CALLS`, whose example
is `IF NOT cl_demo_sap_gui=>check( ).`), a bracket, the comparisons for
byte strings and bit patterns (`BYTE-CO` …, `O`, `Z`, `M`), which are not
operator words, and a comparison whose operator line 4 does not take. Line
1: a data object alone is the obsolete short form of `IN` for a selection
table (`ABENLOGEXP_IN_SHORT_FORM`), not a relational expression the
others can negate.

A word that is an operator word by its text but a name in c (a variable
`eq`) only adds an operator word: c is then no longer matched by lines 3
to 7, and line 2 or 8 negates it as a whole, which is correct for any c.
A real operator word is never missed: operator words are free words, and
a free word at depth 0 is found by its text.

**What ABAP Cleaner 1.29.2 does instead.** `LogicalExpression.negate`
(lines 283 to 398) and `ABAP.negateComparisonOperator` (lines 743 to 818)
negate with the option `NegationStyle` (`NegationStyle.java`; default
"if multiple inner negations can be avoided", `AVOID_INNER_NEGATIONS`) and
`ConvertAbapFalseAndAbapTrue` (on). Its comparison complements, `IS`, `IN`,
`BETWEEN` and the leading `NOT` agree with lines 3 to 8 (it writes `<>`
for `EQ` as well). Three differences, keys of the rules that use N(c):

* `de-morgan`: for an `AND` or `OR` at depth 0 ABAP Cleaner applies De
  Morgan's laws and negates each part (`a <> 1 AND b <> 2` becomes `a = 1
  OR b = 2`) when that removes inner negations; origami writes `NOT ( … )`
  (line 2). Both are correct; De Morgan's laws hold in two-valued logic,
  but origami's line 2 needs no rewriting of the parts and no reasoning
  about precedence. `fix-compare` assigns the key when origami wrote `NOT (
  … )` for the condition and ABAP Cleaner negated the parts, the `AND`s and
  `OR`s inside being the other way round; when `abap-bool` holds as well,
  `de-morgan` wins.
* `abap-bool`: ABAP Cleaner negates `x = abap_true` as `x = abap_false` and
  the other way round, "assuming abap_undefined is never used" (the
  option's text). That holds only when x has no third value, which the
  tokens cannot show (x is often of type `abap_bool`, a `c LENGTH 1` that
  can hold any character). origami writes `x <> abap_true` (line 4).
  `fix-compare` assigns the key when the two conditions are equal after each
  comparison with `abap_false` is mapped to the comparison with `abap_true`
  that means the same (`x = abap_false` as `x <> abap_true`); a condition
  to which the `de-morgan` test applies gets that key first.
* `byte`: ABAP Cleaner also swaps `BYTE-CO` with `BYTE-CN`, `BYTE-CA` with
  `BYTE-NA` and `BYTE-CS` with `BYTE-NS`; origami writes `NOT` in front
  (line 8), which needs no claim about these operators.

### Local declarations (E5)

Engine stage **E5** reads, for one procedure (section "Terms", "Blocks"),
which names are declared in it and what the tokens state about each.
ABAP-FIX-040, 041 and 042 need it; a rule that asks whether a parameter is
used (ABAP-FIX-043) can use it as well. E5 changes no token. It is a
function of a step's input and a procedure P, and it is built at most once
per step input and procedure on each side: the rule builds it once per
rule call for each procedure it looks at, and the check memoizes it per
step input (keyed by the step's text) and, for that input, per P's opener,
and the facts of the class that condition 5 of ABAP-FIX-040 and 041 reads
per class, so that the checks of a file with n edits do not build it n
times. Nothing in E5 depends on an edit. The older term "Local variable"
(section "Terms") stays as it is for ABAP-FIX-010, 013 and 024; E5 is a
separate, wider reading.

E5 yields facts of two kinds, and a rule must say which it relies on:

* **Presence**: "the name N used in statement S is the entry e, with this
  type". This holds in every file that compiles, even when parts of P are
  not visible in the file, because a second declaration of the same name
  in P is a syntax error (topic `ABENNAMING_CONVENTIONS`: "Within a context,
  the names of the same objects must be unique"; `ABENDATA_INLINE`: "An
  inline declaration for a variable can only be made once within a context
  and the variable must not have been declared there using `DATA`";
  `ABAPLET`: helper fields "are in the same namespace as the data objects
  or field symbols of the current procedure"). A macro, an include or an
  enhancement that declared N again would make the file not compile. One
  case is not covered: where a data object `data` exists, `DATA(x) = …` is
  an offset and length access, not a declaration ("Closed", item 4), so
  E5 gives an inline declaration a type only where it rules that out
  ("Type").
* **Absence**: "no name N is declared in P", "N is not used in P". This
  needs P to be **closed** (below), since a declaration or use that the file
  does not show would falsify it.

**Statements of P.** The statements that lie in P. Verbatim tokens (macro
bodies, `EXEC SQL`, AMDP bodies) are not read.

**Entries.** Each entry has a name (compared without regard to letter
case, a leading `!` removed), a kind, the statement that declares it (for
a parameter: P's opener) and a type (below). E5 reads these entries:

1. *Declaration statements.* For each statement of P whose lead word is
   `DATA`, `STATICS`, `CONSTANTS`, `FIELD-SYMBOLS`, `TYPES` or `RANGES`, its
   chain elements (section "Terms", "Local variable"). Their structure level
   (ABAP-FIX-003) is counted within P, element by element: the level of an
   element is the number of `BEGIN OF` minus the number of `END OF`
   (ABAP-FIX-003, "Structure level") in the elements in front of it, in
   its own statement and in the statements of P in front of it that this
   item reads, from 0 at P's opener. In `DATA: BEGIN OF s, a TYPE i, END OF
   s.` the element `BEGIN OF s` stands at level 0, and `a TYPE i` and `END
   OF s` at level 1. An element below level 0 (one behind an `END OF`
   whose `BEGIN OF` is not in P) makes P not readable (see "Closed"). An
   element at level 0 that starts with `BEGIN OF` gives an entry for the
   `WORD` after `OF` (when none follows `OF`, P is not readable), of type
   unknown; elements at level 1 or more (components, `INCLUDE TYPE`,
   `INCLUDE STRUCTURE`) and elements that start with `END OF` give none.
   Any other element at level 0 gives an entry for its first token, which
   must be a `WORD` (for `FIELD-SYMBOLS` one whose text starts with `<`);
   otherwise P is not readable (see "Closed"). Kinds: *variable*
   (`DATA`, `RANGES`), *static* (`STATICS`), *constant* (`CONSTANTS`),
   *field symbol* (`FIELD-SYMBOLS`), *type* (`TYPES`).
2. *Inline declarations.* Every inline declaration (section "Terms") in a
   statement of P gives a *variable* for its `WORD`, whatever stands in
   front of it (`@DATA(x)` in ABAP SQL included); the `WORD`
   `FIELD-SYMBOL`, a glued `(`, a glued `WORD` that starts with `<` and a
   glued `)` give a *field symbol*.
3. *Expression names.* In a statement of P: each `WORD` directly after a
   free `FOR` or `GROUPS`, or after the free words `INDEX INTO`; the `WORD`
   directly after the `OF` of `FOR GROUPS g OF`; and each name (section
   "Terms", "Assignment list") of the assignment list that starts directly
   after a free `LET` or `INIT` and ends before the next free `IN`, `FOR`
   or `NEXT` at the same depth. Read as a name of that list is every `WORD`
   at depth 0 after the `LET` or `INIT` that is not glued and is directly
   followed by the free word `=`, up to that `IN`, `FOR` or `NEXT`, or
   without one up to the end of the bracket that encloses the `LET` or
   `INIT` (the period outside brackets), also where these tokens do not
   form an assignment list. Kind *expression name*. These are the local
   helper fields of `FOR`, `LET` and `REDUCE … INIT` (`ABAPLET`,
   `ABENFOR_CONDITIONAL`: "The variables declared in `FOR` expressions are
   local"). The reading is wider than ABAP's (`SET HANDLER h FOR lo` gives an
   entry for an existing `lo`, `FOR ALL ENTRIES` one for `ALL`); an extra
   entry only ever makes a rule leave a statement.
4. *Parameters*, when P's signature is known (below). Kind *parameter*.

The **data-object entries** are those of the kinds variable, static,
constant, field symbol, expression name and parameter; types are in a
namespace of their own.

**Signature.** P's signature is **known** in these cases, and unknown in
every other:

* P's opener is `METHOD m.` with m one `WORD`; P lies in the block of a
  statement `CLASS c IMPLEMENTATION.`; the file holds exactly one statement
  `CLASS c DEFINITION` that opens a block (the structural pass pairs it
  with `ENDCLASS`: not `DEFERRED`, not `LOAD`, not `LOCAL FRIENDS`); and in
  that block exactly one chain element of a `METHODS` or `CLASS-METHODS`
  statement starts with a `WORD` whose text, a leading `!` removed, is m.
* P's opener is `METHOD i~m.`; the file holds exactly one statement
  `INTERFACE i` that opens a block, and in it exactly one such element m.
* P's opener is a `FORM` statement whose parameter part is **simple**: after
  the form name, only the section words `TABLES`, `USING` and `CHANGING`,
  each followed by parameters of the forms `p`, `VALUE(p)`, `p TYPE t`, `p
  LIKE t`, `p STRUCTURE t`, `VALUE(p) TYPE t` or `p TYPE REF TO t` (t one
  `WORD`), and at the end optionally `RAISING` with any tokens. The
  sections stand in the order `TABLES`, `USING`, `CHANGING`, each at most
  once and each with at least one parameter; the form name is one `WORD`,
  and no `PRAGMA` stands in front of `RAISING` (or of the period, without
  `RAISING`); a p is a name (section "Terms", "Data object") that is none
  of the words `TABLE` `WITH` `KEY` `TYPE` `LIKE` `STRUCTURE` `REF` `TO`
  `LINE` `OF` `OPTIONAL` `DEFAULT` `LENGTH` `DECIMALS` `VALUE` `REFERENCE`.

`METHOD m.` and `METHOD i~m.` mean exactly these tokens (`METHOD`, m and
the period; `METHOD`, i, the `SELECTOR` `~`, m and the period), and `CLASS
c IMPLEMENTATION.` exactly its four tokens: a `PRAGMA` in the opener, or in
the statement `CLASS c IMPLEMENTATION.` of a `METHOD m.`, makes the
signature unknown.

The element of a method is not read when it holds the free word
`REDEFINITION`, or a free `FOR` whose next token is not the `WORD`
`TESTING` or `EVENT` (the handler methods of RAP have implicit parameters
such as `failed` and `reported` that their element does not list); the
signature is then unknown. Function modules never have a known signature:
their interface stands in comment lines (`*"`), not in tokens.

The **parameter names** of a method element are, in its sections after the
free words `IMPORTING`, `EXPORTING`, `CHANGING` and `RETURNING` (each up to
the next of these words, `RAISING`, `EXCEPTIONS` or the element's end):
the `WORD` inside `VALUE( )` or `REFERENCE( )`; each other `WORD` at depth
0 that is directly followed by the free word `TYPE` or `LIKE`; and in an
element with `FOR EVENT`, each `WORD` of its `IMPORTING` section. Topic
`ABAPMETHODS_PARAMETERS` requires every parameter of a method to be typed,
except those of an event handler, which `ABAPMETHODS_EVENT_HANDLER` lists
after `IMPORTING` without typing. The parameter names of a simple `FORM`
are the p of its parameters.

**Type.** Each entry has one of the types `string`, `c`, `csequence` or
**unknown**. Only these, as the tokens state them:

* A variable, static or constant from a declaration element: take the
  tokens after its first token, skip a glued length bracket (`x(10)`), and
  cut at the first free `VALUE` or `READ-ONLY` at depth 0; call the rest R.
  * R empty, or R the free word `LENGTH` and one token: `c` (topic
    `ABAPTYPES_IMPLICIT`: "If `TYPE abap_type` is not specified, the type
    is set implicitly to the standard type `c`"; `ABAPDATA`: the same
    syntax forms as `TYPES`, see ABAP-FIX-015).
  * Without a length bracket: R `TYPE string`: `string`.
  * R `TYPE c`, or `TYPE c LENGTH` and one token: `c`.
  * R `LIKE y`, y one `WORD` without `-`, where P has exactly one
    data-object entry named y in total (counted over all kinds and the
    whole of P), and that entry is of the kind variable, static, constant
    or parameter and is a parameter or declared in a statement in front of
    this one (an element in front of it in the same chain statement does
    not count: in `DATA: a TYPE string, b LIKE a.` b's type is unknown):
    the type of that entry.
  * Anything else, `BEGIN OF` included: unknown.
* A variable of an inline declaration that is the first token of its
  statement, followed by the free word `=`, where the rest up to the tail
  is: exactly one string literal, `string`; exactly one character literal
  not followed by a glued `(`, `c`; one string template (a
  `TEMPLATE_FULL`, or a `TEMPLATE_HEAD` up to its `TEMPLATE_TAIL`),
  `string`; or tokens with a free `&&` at depth 0, `string`. Any other
  inline declaration: unknown. An inline declaration has one of these
  types only when P is readable ("Closed", item 4) and P's signature is
  known; otherwise its type is unknown, since a data object `data` the
  tokens of P do not show (a parameter of a function module, of a
  redefinition, of a `FORM` whose parameter part is not simple) would make
  `DATA(x) = …` an offset and length access.
* A parameter whose name is followed by the free word `TYPE` (for
  `VALUE(p)` and `REFERENCE(p)`: whose `)` is) and then the `WORD`
  `string`, `c` or `csequence`: that type. Any other parameter: unknown.
* Field symbols, expression names and types: unknown.

`string`, `c` and `csequence` are the built-in types of these names:
"User-defined data types must not have the name of a built-in ABAP type.
This applies to type definitions in the ABAP language and in the ABAP
Dictionary" (`ABENNAMING_CONVENTIONS`). An inline declaration takes the
type of its right side: a data object of complete type gives its type
(`ABAPMOVE`), a text string literal is of type `string` and a text field
literal of type `c` (`ABENTEXT_STRING_LITERAL_GLOSRY`,
`ABENTEXT_FIELD_LITERAL_GLOSRY`), and for a string expression "The data
type of the declared variable `var` is `string`"
(`ABENEQUALS_STRING_EXPR`). A parameter typed `c` is generic in its length
and `csequence` stands for `c` or `string` (`ABENBUILT_IN_TYPES_GENERIC`);
E5 keeps that distinction and the rules state what they accept.

**Resolution (presence).** The name N used in a statement S of P resolves
to entry e when e is the only data-object entry of P named N, and e is a
parameter or its declaring statement stands in front of S. Topic
`ABENLIFETIME_AND_VISIBILITY`: "Local declarations, however, hide global
declarations with the same name", and "In a statement of an ABAP program
only previous declarations are visible"; `ABENDATA_INLINE`: an inline
declaration "is visible statically in the program as of `DATA(var)`". A
name with two or more data-object entries resolves to none (such a P does
not compile, or holds expression names that E5 does not tell apart).

**Closed (absence).** P is closed when none of these holds:

1. The file holds a `DEFINE` statement. A macro body is verbatim, and its
   call can declare and use names (`ABENMACRO_INCLUDE`: "If a macro is
   listed as the first word in an ABAP statement instead of a valid ABAP
   keyword, then its content is included in the source code at this
   position").
2. The file holds an `INCLUDE` statement whose second token is not the free
   word `TYPE` or `STRUCTURE`: it inserts statements, and macros, of
   another file.
3. P holds a statement with the lead word `TEST-SEAM`,
   `ENHANCEMENT-POINT`, `ENHANCEMENT-SECTION` or `ENHANCEMENT`: code from
   test classes or enhancement implementations is inserted there.
4. P is not readable: a declaration element of "Entries", item 1, does not
   start with the token it needs or stands below level 0; or a data-object
   entry of P, a chain element of a `DATA`, `CLASS-DATA`, `STATICS` or
   `CONSTANTS` statement of the file, or a parameter name of the file is
   named `data` or `final`. Then `DATA(x)` can be an offset and length
   access, not a declaration (topic `ABENDATA_INLINE`: "If a data object
   called `data` already exists in the current context, `DATA(var)` is
   interpreted as a substring access"). The parameter names of the file
   are: for each chain element of each `METHODS` or `CLASS-METHODS`
   statement, its parameter names as "Signature" reads them, whether or not
   a signature is known through it, where an element with a free `FOR` and
   no `WORD` `TESTING` counts as one with `FOR EVENT` (so every `WORD` of
   the `IMPORTING` section of a RAP handler counts as well); and for each
   `FORM` statement, simple or not, each of its `WORD`s `data` and `final`
   (the form name included) that does not directly follow a free `TYPE`,
   `LIKE`, `STRUCTURE`, `TO` or `OF`.

What a closed P still cannot show, and what every rule that relies on
absence assumes, as ABAP-FIX-010 does: no macro of a type pool or of the
table `TRMAC` is called in P (`ABENMACRO_INCLUDE` names these two places
besides the program itself; in global classes macros stand "in a dedicated
include program", abapGit's `.clas.macros.abap`, which the corpus does not
have); no implicit enhancement implementation is inserted at P's start or
end; and no attribute named `data` or `final` is inherited from a class of
another file (the syntax check warns about that case, `ABENDATA_INLINE`).

**Dynamic access.** For rules that rely on "N is not used": P has dynamic
access when it holds a `(` that is not a call bracket (section "Terms"),
encloses exactly one token, a `WORD` or a literal, and is either not
glued to the token before it or glued to a `SELECTOR`: `ASSIGN (name) TO`,
`ASSIGN lo->(name)`, `CALL METHOD (name)`, `WHERE (cond)`, `IMPORT (tab)`.
Such a name can reach any data object of P (`ABENCLASS_COMPONENTS_ADDRESSING`,
dynamic access; `ABAPLET`: a helper field "can be addressed dynamically in
the entire current context"). The lexer reads `lo->(name)` as the `WORD`
`lo->` and a glued `(`, so a `(` glued to a `WORD` whose text ends in
`->`, `=>` or `~` counts as glued to a `SELECTOR`.

**Occurrences.** For rules that rely on "N is not used": the occurrences of
an entry are the `WORD`s of P outside its declaring element whose text, a
leading `!` removed and cut at the first `-` or `+`, equals the entry's
name, and that are not glued to a `SELECTOR` in front of them (`x` in
`lo->x`, `if~x`, `c=>x` is a component). The reading is wide: a keyword
with the name's text counts as an occurrence.

ABAP-FIX-040 and 041 rely on presence only; ABAP-FIX-042 relies on
absence and needs P closed and its signature known.

### The source the rules see

`format` puts a period or comma that stands behind an end-of-line comment in
front of it ([STYLE.md](STYLE.md), ABAP-SPACE-001). The comment then trails
the period, and is attached to another token than before. (A period or
comma behind comment lines stays where it is.) A rule that reads
comments would decide one way on the input and another way on its own
output, and `fix` would need a second run (F.8). `fix` therefore makes
these moves in the source before the first rule runs:

* It moves exactly the periods and commas that `format`, run on the input
  with the same options, moves in front of comments. One that `format`
  leaves where it is stays for the rules too: in a statement without
  grammar (W003) or left as written (W001), one with an end-of-line comment
  of its own, and every one behind comment lines.
* A blank stays in front of the moved period or comma. Gluing it is left to
  `format`, so an edit may still put a comment in front of it (section
  "Comments of removed and moved tokens").
* No token and no comment changes, and nothing else moves. A line that held
  only the moved period or comma goes.

"Input" in the rest of this document means this source. Positions in
diagnostics refer to the file as written. When no rule makes an edit, the
output is that of `format` on the file as written.

```abap
" as written                            " as the rules see it
super->constructor( ) "#EC NOTEXT       super->constructor( ) . "#EC NOTEXT
  .
```

### Edits

A rule reports each change as an **edit**: its rule ID, its anchor token
(where its pattern starts), a **range** and a **sequence**.

Removed statements and periods in a sequence (the bullets "Removed
statement" and "Split" below, and what refers to them in this section and
in "Fix invariants") are engine stage **E2**. ABAP-FIX-022 to 026 and the
chain forms of ABAP-FIX-004 and 005 need them; the other rules do not use
them. Added statements and the re-closing of a block (the bullets "Added
statements" and "Re-closing a block") are engine stage **E2b**;
ABAP-FIX-027, 028, 030 and 031 need them.
Comment and pragma edits ("Comment and pragma edits (E3)" below) are
engine stage **E3**.

* The **range** is one or more consecutive tokens of one statement. It
  never holds a verbatim token, and it holds the period only when it is a
  removed statement (below). An edit **names** the tokens of its range;
  every other token stays as it is.
* The **sequence** is what stands in the place of the range in the output,
  in order. Each item is either a **kept** token, a token of the range with
  its kind and text unchanged byte for byte, which appears at most once, or
  a **new** token, whose text the rule gives. Each item has its `glued`
  flag. A token of the range that the sequence does not keep is
  **removed**. Kept tokens may stand in another order than in the input, so
  an operand of any length, with its brackets, comments and pragmas, moves
  as a run of kept tokens.
* A kept token keeps its comments ("Comments of removed and moved tokens").
  A token that changes its place without its comments (the `NOT` of
  ABAP-FIX-002) is removed and written anew, a new token with the same
  text.
* A new token, written where the sequence puts it, is exactly one token
  with the given text and `glued` flag: it does not merge with the token
  before or after it, and it does not open a literal or comment that runs
  on. A part of a string template (`|…|`, `|…{`, `}…{`, `}…|`) is one
  token and may be new; the rule on brackets below keeps the template
  closed. A new token is no comma, colon or pragma (except a created
  pragma of E3), and no verbatim
  region; it is a period only in a split or an added statement (below). A
  comma or colon may be removed or kept, and a comma may be kept as a
  period (below).
* **Removed statement.** An edit may name a whole statement, from its first
  token to its period, with an empty sequence: the statement is removed
  from the output. Such a statement holds no `PRAGMA` (an edit never
  removes one), and it opens or closes no block (section "Terms",
  "Blocks"), except the closer of a re-closed block (E2b, below). The edits
  of other statements may stand directly in front of or after it. The
  token that stays behind it keeps its `glued` flag (F.2), now towards the
  token that stays in front of it: a glued token is written directly
  behind that token, and behind a comment or as the first token of the
  file it cannot be glued, so the edit fails F.2.
* **Split.** A sequence may hold periods: a new token with the text `.`,
  or a `COMMA` of the range kept as a period, a **converted comma**, the
  only kept token whose text changes (to `.`, kind `PERIOD`); it keeps its
  comments, its place in the sequence and its `glued` flag. Each such
  period ends an **output statement**, and the tokens after it start the
  next one; the statement's own period stays its last token. An output
  statement is never empty: each period of a sequence stands, in the
  output, after a token of its output statement that is no period, colon
  or comma, and at least one token that is no period follows it before the
  next period. A statement that opens or closes a block is never split.
  New tokens that copy kept tokens (as in ABAP-FIX-005) repeat the part a
  chain shares in front of its colon.
* **Added statements (E2b).** An edit may name a whole statement, its
  period included, with a sequence that keeps that period: the tokens in
  front of the kept period form the statement's first output statement, and
  after it the sequence holds one or more **added statements**, each made
  of new tokens only and ended by a new period (`RETURN.`, `CONTINUE.`,
  `ENDIF.`). A comment that trails the kept period so stays behind the
  first output statement. New tokens may be the words of block statements,
  `IF` and `ENDIF`: within one group, every block a new token opens is
  closed by a new closer of the same group, in the nesting the structural
  pass expects (an added `IF … .` and `ENDIF.` around an added `RETURN.`),
  with the one exception of the next bullet.
* **Re-closing a block (E2b).** An edit of a statement that opens a block
  (an `IF`) may add, as the last of its added statements, a closer of that
  block (`ENDIF.`), when an edit of the same rule in the same step removes
  the closer the structural pass pairs with that opener (a removed
  statement). The opener then closes in its own group, and the statements
  that stood between the opener and the removed closer stay as they are,
  in their order, but no longer inside that block. Between the opener and
  the removed closer stands no statement that belongs to the block itself
  (`ELSE`, `ELSEIF`). The opener and the removed closer form one **edit
  unit**. The generic checker takes the pairing from the structural pass
  over the step's input (`block_pairs.rs`), and verifies that both edits
  belong to one rule and step, that the closer's edit is a removed
  statement, and that the opener's added statements end with a closer of
  the opener's kind; the structural pass over the step's output then pairs
  the opener with that new closer. Several edit units may nest (an `IF`
  block at the end of another, both re-closed in one step): their removed
  closers then follow each other.
* The **statement groups**: each input statement corresponds to a group of
  consecutive output statements, none for a removed statement, otherwise
  one plus one for each period its edits add (a new period, a converted
  comma, or the period of an added statement). The groups stand in the
  order of the input statements. Kept tokens move only inside the group of
  their statement. What stays excluded: joining statements (a range never
  holds tokens of two statements), moving a token into the group of
  another statement, changing the order of the groups, a new comma or colon
  (no chain is created), a split or removal of a block's opener or closer
  other than by added statements and re-closing (E2b), the removal of an
  opener with its closer, and any change to the opener or closer of a
  procedure, a class, a loop or a `TRY`. Since the groups keep their order
  and no procedure's opener or closer changes, no statement moves into
  another procedure.
* Brackets introduced or removed leave the brackets of the statement, and of
  each output statement of a split, balanced: `(`/`)`, `[`/`]`, `{`/`}` and
  string templates, where a new `|…{`, `}…{` or `}…|` counts as a bracket
  ("Terms"). Removing both brackets of a pair, or inserting both, keeps the
  balance.
* Who verifies what of a new token: the generic checker compares its text
  and `glued` flag with the sequence (F.2) and rejects a comma, colon,
  pragma or verbatim token, and a period outside a split (F.4 to F.6), but
  does not compare its kind. That a new template part lexes as the part the
  rule means (`TEMPLATE_HEAD`, `TEMPLATE_MIDDLE`, `TEMPLATE_TAIL` or
  `TEMPLATE_FULL`) is verified by the rule's check (ABAP-FIX-020). That
  brackets and templates stay balanced is verified by the structural pass
  over the rewritten source of the step ("What happens on a violation", 3).
* The ranges of the edits a rule reports in one step neither overlap nor
  touch: at least one token no edit names stands between two of them,
  unless they lie in different statements (two removed statements may
  follow each other). Two changes close together are one edit.
* The **position** of an edit in the output is its first new token or
  converted comma; without one, its first item; with an empty sequence (a
  removed statement or removed tokens), the token after its range, which
  for a removed statement is the first token that stays after it.
  `--review` puts the edit's note below the line of its position. An edit
  unit (E2b) gets one note, at the position of the opener's edit.
* Line breaks, blanks and blank lines are not tokens. Where a statement is
  removed or split, the output keeps the trivia in front of the tokens
  that stay, and `format` settles the layout (one statement per line,
  ABAP-BLANK-001 for blank lines). Added statements (E2b) have no trivia of
  their own: `format` puts each on its own line, indented by its block, and
  adds no blank line (ABAP-BLANK-001 keeps blank lines as written; ABAP
  Cleaner's `EnsureEmptyLineAfterEndIf` adds one, a difference of layout
  only). The statements of a re-closed block move one level out only by
  their indentation.

Not in E2b: the removal of a block's opener together with its closer, a
new block written around kept statements of other groups (`IF … .` in
front of one statement and `ENDIF.` behind another), and moving statements
into a block. No rule of this document needs them.

#### Comment and pragma edits (E3)

Engine stage **E3** lets a rule change comments, and pragmas in two
narrow ways. ABAP-FIX-032, 033, 034 and 037 need it; ADR 0001 counts such
changes as rewrite rules, and INVARIANTS.md 1.3 stays a rule of `format`
alone (`format` compares its output with the rewritten source, comments
included). Today an edit changes no comment and creates or removes no
pragma (F.4); E3 makes four exceptions, each named by the edit that makes
it.

A comment is identified by the token it is attached to (for comments in
front of the end of the file: the end of the file), whether it leads or
trails that token, and its index among those comments. A **comment edit**
names one comment and says one of:

* **Change** (a): the comment gets a new text, given whole, one line,
  without line break. It keeps its token, its side, its index and its
  placement (own line or end of line). An end-of-line comment starts with
  `"` before and after. A comment line may change between `*` and `"`
  (its first character): that is the change of syntax E3 allows. The new
  text does not start with `"!`, `"#EC` or `"#AU`, and is no `*"` or `*&`
  line, unless the old text starts the same way: no rule makes a comment
  that tools read.
* **Remove** (b): the comment is removed. An end-of-line comment leaves
  its line; a comment line leaves the file with its line.
* **Add** (c): a new comment line with a given text is inserted among the
  comments that lead a token, at a given index; it starts with `"`, not
  with `"!`, `"#` or `*`. No rule of this document adds a comment; the
  kind is specified so that a later rule does not need a new stage.

A **pragma edit** is a token edit (section "Edits" above) of one of two
kinds:

* **Created pragma** (d): a range of one `PERIOD` or `COMMA`, its
  sequence a new token of kind `PRAGMA` (not glued) and the kept `PERIOD`
  or `COMMA` (glued). It is allowed only together with a comment edit of
  the same rule and step that removes or changes the end-of-line comment
  trailing that `PERIOD` or `COMMA`, and that comment is a pseudo comment
  (`"#EC …`). The two form one **edit unit**. Only ABAP-FIX-034 makes
  them.
* **Moved pragma** (e): a range from a `PRAGMA` to the `PERIOD` in front
  of which it is moved, holding no `COMMA`, `COLON` or other `PERIOD`; its
  sequence the other tokens of the range in their order, then the kept
  `PRAGMA`, then the kept `PERIOD`. A pragma that carries a comment is not
  moved, so no comment changes its place. Only ABAP-FIX-037 makes it.

What the generic checker verifies, besides F.1 to F.6 for every token
edit: all tokens of the output equal the input's outside the token edits,
pragma edits included; every comment that no comment edit names is
identical in text, syntax, token, side, index among the comments that stay
and placement; a changed comment has exactly the new text, its token, its
side and its placement, and a `*` or `"` as its first character as the
change allows; a removed comment is absent and the comments around it keep
their order; an added comment stands at its index with its text; a created
pragma has its edit unit, and the pseudo comment of that unit is removed
or changed; a moved pragma stays in its statement and between the same
`COMMA`, `COLON` or `PERIOD` tokens as before. Whether a text is the right
one (the pragma of a pseudo comment, a comment the opener repeats) is the
rule's F.3 check.

The **position** of a comment edit, for `--review`, is the comment's line;
for a removed comment, the line of the token it was attached to. An edit
unit of a created pragma gets one note, at the pragma.

What `format` does afterwards, and why the results are stable (F.8): a
`*` comment line stays in column 1 (GEN-COMMENT-001); a `"` comment line
is indented like the statement it leads, and a `"` comment whose text
starts with a letter or digit gets one blank after the `"`
(ABAP-COMMENT-003), so the rules write `" ` followed by the text
themselves; an end-of-line comment follows its token with one blank; a
pragma directly in front of a period or comma stays glued to it
(ABAP-SPACE-001). None of this makes a comment that a rule of this
document would change again.

A rule whose output depends on `abap_release` reads the configured release;
so does its check.

For example, the first three rules in these terms: ABAP-FIX-001 replaces the
range T by a new token, ABAP-FIX-002 the range from N to `IS` by the
operand, `IS` and a new `NOT`, ABAP-FIX-003 the range of the colon and the
token after it by that token, unglued.

### Comments of removed and moved tokens

An edit changes no comment. Every comment stays in the edit's statement,
with its text, syntax and placement; a comment never changes between end of
line and own line, as in `format` ([STYLE.md](STYLE.md), ABAP-SPACE-001).
Comments are attached to tokens; where they go after an edit:

* A token outside every range keeps its comments.
* A kept token keeps its comments, leading and trailing, wherever the
  sequence puts it: a moved operand takes the comments inside it and at its
  ends along.
* Comments that led a removed token lead the next token that stays: the
  next kept token of the range in the order of the input, or else the token
  after the range. When the removed token is the first of the range and the
  sequence is not empty, they lead the edit's first item instead, a new one
  too (a comment line in front of `MOVE a TO b.` stays in front of
  `b = a.`).
* Comments that trailed a removed token trail the previous token that
  stays: the previous kept token of the range in the order of the input, or
  else the token before the range. When the removed token is the last of
  the range and the sequence is not empty, they trail the edit's last item
  instead. If no token of the statement stays before the removed token
  (the range starts at the statement's first token and keeps none in front
  of it), the edit is not made: the comment would leave its statement.
* Comments that end on the same token keep their order in the input: those
  of a removed token in front of the token's own leading comments and
  after its own trailing comment.
* A token cannot carry two end-of-line comments. If two would trail one
  token, the edit is not made. A rule leaves such a statement itself
  (condition 7 of ABAP-FIX-002, condition 5 of ABAP-FIX-003); if it does
  not, the checker rejects the edit (F.4).
* A token after an end-of-line comment or a comment line is not glued. A
  sequence that glues such a token is not made (F.2): a rule that moves a
  comment in front of a glued period, for example, leaves the statement.
* A removed statement (E2): the comments that lead its first token lead
  the first token of the file that stays after it, in front of that
  token's own leading comments; a comment line in front of the statement
  so stays where it was. Any other comment attached to a removed statement
  (an end-of-line comment, a comment inside it) cannot keep its place, and
  the edit is not made; so is an edit after which no token of the file
  stays behind the removed statement while it has leading comments.
* A split (E2): a converted comma keeps its comments, so an end-of-line
  comment behind the comma of a chain stays behind the period that ends
  the element. When an output statement other than the first of its group
  begins with new tokens (the repeated part of a chain), the comments that
  lead its first kept token lead the first of those new tokens instead: a
  comment line between two elements of a chain stays in front of the
  statement made of the second element. Comments of a removed colon or
  comma follow the rules above.
* Added statements (E2b) carry no comments. Re-closing (E2b): the removed
  closer is a removed statement and follows its rule, so comment lines in
  front of it lead the token after it, and an end-of-line comment behind
  it makes the edit fail; the rules that re-close leave such statements.

For the first rules this gives: the comments of T stay with the new token
of ABAP-FIX-001. Those that led the `NOT` of ABAP-FIX-002 or the colon of
ABAP-FIX-003, the first token of their range, lead the first token of the
operand or the token after the colon; those that trailed it trail the token
before it.

Comment edits (E3) change, remove or add exactly the comments they name;
every other comment follows the rules above. A comment removed by a
comment edit is gone, not moved, and a comment on a token that a pragma
edit moves follows "Moved pragma" above.

**Pragmas** are tokens. Outside pragma edits (E3), an edit never creates a pragma (no new token is
one), never removes one (every pragma of a range is kept) and never changes
one (a kept token is unchanged). A pragma in a range moves with the tokens
it belongs to: in the output, the token directly before it in the input
still stands directly before it, or the token directly after it in the
input still stands directly after it (`MOVE a ##NO_TEXT TO b.` may become
`b = a ##NO_TEXT.`).

## Fix invariants

These hold for every `origami fix` run. The checker verifies F.1 to F.6 on
every run; F.7 to F.10 are properties of the pipeline. The generic part of
the checker (F.1, F.2, F.4 to F.6) knows the edit model of "Edits" but no
rule; it derives the output each statement must have from the edits as
reported, and never calls the code that applied them. The tests named
here: `fix.rs` (`crates/origami_core/tests/`) tests each invariant with
test-only rules, and `fix_sequences.rs` edits that insert, remove and move
token sequences, faulty ones, and `abap_release`; `checks.rs` and
`passes.rs` (`crates/origami_fix/tests/`) test each rule's F.3 check
against this document and the repeated pass; `fix_rules.rs`
(`crates/origami_core/tests/`) runs the fixtures in `fix_rules/<ID>/` and
`fix_rules/all/`: expected output, no W005, idempotence.

| # | Rule | Test |
|---|---|---|
| F.1 | A rule reports each edit with its rule ID, its anchor token (the operator for ABAP-FIX-001, the `NOT` for ABAP-FIX-002, the colon for ABAP-FIX-003), which lies in the edit's range, and its range and sequence. | `fix.rs` |
| F.2 | With the ranges of the edits left out of both, the input and output token sequences are identical: same number, kinds, texts byte for byte and `glued` flags, and the same comments attached to the same tokens in the same position. In the place of each range the output holds exactly the edit's sequence: each kept token, a token of the range kept at most once, with its kind and text and the `glued` flag of the sequence (a converted comma: kind `PERIOD` and text `.` in the place of the comma, E2), and each new token as one token with exactly the text and `glued` flag of the sequence; a removed statement (E2) holds nothing. The ranges of one step neither overlap nor touch. A statement without an edit is identical as a whole. | `fix.rs`, `fix_sequences.rs` |
| F.3 | Each edit satisfies the preconditions of exactly one enabled rule at its anchor, and its range and sequence are exactly the rule's "after" for that anchor. The checker derives the "after" from this document, not from the rule's code. Its check sees the input, the output, the edit, where each input token went and where the sequence stands; F.2 already holds there, so the check reads the "after" from the edit and the output agrees with it. | `fix.rs`, `checks.rs` |
| F.4 | No comment and no pragma is lost, duplicated, changed, created or moved out of the group of its statement, except as a comment edit or pragma edit (E3) names it; the other exception are the leading comments of a removed statement, which lead the next token that stays (E2). Within a group, the comments no comment edit names keep their order, text, syntax and placement, and each ends on the token that "Comments of removed and moved tokens" names; a named comment is changed, removed or added exactly as its edit says; no token carries two end-of-line comments. A pragma is created only by a created pragma, in an edit unit with the pseudo comment it replaces, and none is removed; a moved pragma keeps a neighbour it had, or is a moved pragma of E3. | `fix.rs`, `fix_sequences.rs`, `fix_comments.rs` |
| F.5 | A verbatim region (an `OPAQUE` token: AMDP body, `EXEC SQL`, macro body) is never in a range, no new token is one, and it is unchanged byte for byte. | `fix.rs`, `fix_sequences.rs` |
| F.6 | A range lies in one statement; it holds the period only as a removed statement, with an empty sequence, or with a sequence that keeps the period and adds statements behind it (E2b). No new token is a comma or colon. Each period of a sequence, new or a converted comma, ends a non-empty output statement. The statements of the rewritten file form, in the order of the input, one group per input statement: none for a removed statement, one plus the number of periods its edits add for any other (with no E2 edit, one to one). No statement that opens or closes a block is removed or split, except that an opener may get added statements and re-close its block in the same step as its closer is removed (E2b); every block that new tokens open is closed in the same group, or is such a re-closed block. No rule specified here joins statements. | `fix.rs`, `fix_sequences.rs`, `fix_statements.rs`, `fix_blocks.rs` |
| F.7 | The rules run in the order of their IDs, each on the output of the one before. The checker checks each step against the input of that step. The pass over the rules is repeated until a pass makes no edit, at most four times, because a rule can make room for an earlier one (`CHECK a AND: NOT b IS INITIAL.`: ABAP-FIX-003 removes the colon, then ABAP-FIX-002 matches). | `fix.rs`, `passes.rs` |
| F.8 | `fix` is idempotent: run on its own output, no rule makes an edit. The rules see each period and comma where `format` puts it (section "The source the rules see"). | `fix.rs`, `fix_rules.rs`, `passes.rs` |
| F.9 | A file with a structural error (E001 to E005) is neither rewritten nor formatted. | `fix.rs` |
| F.10 | After the rewrite, the formatter's self-check holds as in INVARIANTS.md, with the rewritten tokens in the place of the input. | `fix.rs` |

### What happens on a violation

The unit of fallback is the **statement** of the input as defined above, a
chain included, with its group of output statements (E2): a statement that
was removed comes back, one that was split is restored as one. An edit unit
of E2b, a block's opener and the closer removed with it, is one unit: when
an edit of either fails, the edits of both are discarded, and W005 is
reported once, at the opener. Comment edits (E3) belong to the statement of the token their comment
is attached to; comments in front of the end of the file form a unit of
their own. A created pragma and its pseudo comment are one unit, as are
the opener and the closer above.

1. If any edit in a statement fails F.2 to F.6, in any step, all edits of
   all rules in that statement are discarded. The statement goes to the
   formatter with its input tokens and comments and is formatted as usual.
2. origami reports **W005** once for each such statement: warning, exit 0
   (5 with `--strict`), scope file, the run continues. The message names
   the rule whose step failed. The other statements of the file keep their
   edits.
3. When the rewritten source of a step does not lex, fails the structural
   pass (an unbalanced bracket, for example) or its statements do not form
   the groups of F.6, the edits of each statement of that step are applied alone;
   each statement whose edits fail so (a new token that is a period or
   opens a literal) is discarded as in 1.
4. A difference the checker cannot attribute to one statement (an anchor
   outside the source, a failure that only the edits of several statements
   together cause) discards all edits of the file, which is then formatted
   only. W005 is reported once for the file.

W005 is listed in [CLI.md](CLI.md) and defined in
`crates/origami_syntax/src/diagnostic.rs`.

### Rules that rest on a released SAP class

Most rules of this document are proven from the tokens alone (ADR 0001,
"Which rules are admitted"). A rule with the **proof basis "released SAP
class"** replaces the call of one method of a released SAP class by the
call of another, and that the two calls behave alike rests on that class.
ADR 0001 admits such rules as a marked category ("Rules that rest on a
released SAP class" there). For each of them this document:

* names the class and lists every property of it that the rewrite relies
  on, each marked **documented** (with the documentation it is quoted
  from) or **undocumented** (seen only in the class's signature or source
  on a system);
* restricts the pattern so that the rewrite relies on nothing else;
* gives, for every undocumented property, a test to be run on a system,
  with its expected result; the rule ships only when the results are
  recorded below and agree.

The rule and its check are still written from this document alone, and the
three proofs of ADR 0001 still apply: the check proves the rewrite against
this specification, abaplint that the output parses, the comparison with
ABAP Cleaner that both tools agree. None of them proves the properties of
the class; the tests do, for the release they ran on.

Such a rule says so in its first line ("**Proof basis: released SAP
class**"), and every list of rules marks it the same way (the comparison
page, the configuration reference). It is never switched on by a preset.

ABAP-FIX-018 and ABAP-FIX-019 rest on `CL_ABAP_UNIT_ASSERT`.

#### `CL_ABAP_UNIT_ASSERT`

The class belongs to `SAP_BASIS` (application component `BC-DWB-TOO-UT`);
its API state is "released", Clean Core level A (SAP's API release state
repository, `SAP/abap-atc-cr-cv-s4hc`, as served by the documentation
server of `.mcp.json`). Where its behaviour is documented:

* the ABAP keyword documentation, topic `ABAPMETHODS_TESTING`, names the
  class and the methods `ASSERT_EQUALS`, `ASSERT_BOUND`, `ASSERT_NOT_BOUND`,
  `ASSERT_INITIAL`, `ASSERT_NOT_INITIAL`, `ASSERT_SUBRC` and `FAIL`, but no
  parameter;
* SAP Help, ABAP platform, "Methods of Class CL_ABAP_UNIT_ASSERT" (2025 FPS02,
  `help.sap.com/docs/ABAP_PLATFORM_NEW/ba879a6e2ea04d9bb94c7ccd7cdac446/49268dc67b6716b4e10000000a42189d.html`),
  describes the methods in a sentence each and the parameters `MSG`,
  `LEVEL`, `QUIT`, `ACT` and `EXP`; it does not list `ASSERT_TRUE` and
  `ASSERT_FALSE`;
* SAP's ABAP cheat sheets (SAP-samples, "ABAP Unit Tests") list
  `ASSERT_TRUE` ("Checks whether boolean is true") and `ASSERT_FALSE`, and
  refer to the F2 help in ADT for the parameters. They are samples, not
  documentation.

Neither the signature nor the source of the class was at hand for this
specification. What is said below about them comes from open-abap's
reimplementation of the class (`corpus/repos/open-abap/src/unit/
cl_abap_unit_assert.clas.abap`, which follows SAP's names and parameters)
and from ABAP Cleaner's comments, and R1 and the tests are to confirm it.

| # | Property | Status and source |
|---|---|---|
| U1 | The name `cl_abap_unit_assert` in the file names this global class. | Language: a local class of the same name would hide it. The rules exclude a file that defines one; another include of the same program is not seen. |
| U2 | Every method has the optional input parameters `MSG`, `LEVEL` and `QUIT` "with the same meaning", with the same types and the same defaults in the four methods: `LEVEL` defaults to `if_abap_unit_constant=>severity-medium`, `QUIT` to `if_abap_unit_constant=>quit-test`. | The same meaning is documented: SAP Help, "Methods of Class CL_ABAP_UNIT_ASSERT", "Method Parameters". The types and defaults are R1's ("Results"). The page names other defaults ("CRITICAL" and "METHOD"), which R1 contradicts for SAP_BASIS 816; the rules rely only on the defaults being the same in the four methods. |
| U3 | `ASSERT_EQUALS` "Checks … if two objects are the same", with `EXP` and `ACT` of type "Any", both passed by value; it reports a failure exactly when they differ. | Documented in substance, same page; what "the same" means for two values of one elementary type is taken to be equality. The pass by value is R1's. `TOL` and `IGNORE_HASH_SEQUENCE` are not on the page (it names only `RTOL` of `ASSERT_EQUALS_FLOAT`); R1 shows both as optional parameters of `ASSERT_EQUALS` that the three other methods lack. `ASSERT_EQUALS` has no preferred parameter (R1). |
| U4 | `ASSERT_SUBRC` checks the value `sy-subrc` had in front of the call against `EXP` and reports a failure exactly when they differ; `ACT` may be left out. `EXP` is typed `SYSUBRC` and defaults to 0, `ACT` is typed `SYSUBRC`, defaults to `sy-subrc` and is the preferred parameter. The method also has the optional `SYMSG`. | Documented: "Requires a specific value of the return value sy-subrc" (same page), "only used for checking the return value" (`ABAPMETHODS_TESTING`), and SAP's own RAP examples call `assert_subrc( exp = 4 )` and `assert_subrc( exp = 0 )` directly after `COMMIT ENTITIES` (SAP Help, ABAP platform, "Test Scenario Create + Validation"). Undocumented, and confirmed by R1 and T3 to T5 ("Results"): the defaults, the typing, the preferred parameter, `SYMSG`. The same page says that "All assert methods have the non-optional import parameter ACT", which these examples contradict. |
| U5 | `ASSERT_TRUE` and `ASSERT_FALSE` have `ACT`, non-optional, passed by value, typed completely as `ABAP_BOOL`, the optional `MSG`, `LEVEL` and `QUIT`, no other input parameter and no preferred parameter. They report a failure exactly when `ACT` is not `abap_true`, respectively not `abap_false`. | Undocumented; confirmed by R1 and T6 to T11 ("Results"). |
| U6 | `ASSERT_EQUALS` called with `act = sy-subrc` sees the value `sy-subrc` had in front of the call. | Undocumented, and the documentation points the other way: "Each method call sets the system field `sy-subrc` to 0 in the moment the method is called" (`ABAPCALL_METHOD_STATIC_SHORT`), and the passing of system fields is warned against "especially for the `ASSERT` methods of the class `CL_ABAP_UNIT_ASSERT`" (`ABAPMETHODS_TESTING`). Confirmed by T1 and T2 ("Results"). |

**R1: read the signatures.** In ADT on the target system, open
`CL_ABAP_UNIT_ASSERT` and record, for `ASSERT_EQUALS`, `ASSERT_TRUE`,
`ASSERT_FALSE` and `ASSERT_SUBRC`, each parameter with `VALUE` or
reference, its typing, `OPTIONAL` or `DEFAULT`, the `PREFERRED PARAMETER`
and the `RETURNING` parameter; and the condition with which `ASSERT_TRUE`
and `ASSERT_FALSE` decide that an assertion fails. Expected, as open-abap
declares it: `ASSERT_EQUALS` with `ACT` and `EXP` `TYPE any`; `ASSERT_TRUE`
and `ASSERT_FALSE` with `ACT TYPE abap_bool`; `ASSERT_SUBRC` with `EXP TYPE
sysubrc DEFAULT 0` (open-abap: `TYPE i`), `ACT … DEFAULT sy-subrc`,
`PREFERRED PARAMETER act`; each with `MSG`, `LEVEL` and `QUIT` and
`RETURNING VALUE(assertion_failed) TYPE abap_bool`; the conditions `act <>
abap_true` and `act <> abap_false`.

**T1 to T11: run on a system.** One local test class, in any program or
in the test include of a class. Each test method makes one assertion; run
the class with ABAP Unit and record which methods fail. The expected
result is the one under which the rules are correct.

```abap
CLASS ltc_origami_fix_018_019 DEFINITION FINAL FOR TESTING
  DURATION SHORT RISK LEVEL HARMLESS.
  PRIVATE SECTION.
    TYPES ty_ints TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA mt_empty TYPE ty_ints.
    METHODS t01_equals_sees_4       FOR TESTING. " expected: passes
    METHODS t02_equals_exp_0        FOR TESTING. " expected: fails
    METHODS t03_subrc_exp_4         FOR TESTING. " expected: passes
    METHODS t04_subrc_default_on_4  FOR TESTING. " expected: fails
    METHODS t05_subrc_default_on_0  FOR TESTING. " expected: passes
    METHODS t06_true_undefined      FOR TESTING. " expected: fails
    METHODS t07_false_undefined     FOR TESTING. " expected: fails
    METHODS t08_true_lower_x        FOR TESTING. " expected: fails
    METHODS t09_true_x              FOR TESTING. " expected: passes
    METHODS t10_false_space         FOR TESTING. " expected: passes
ENDCLASS.

CLASS ltc_origami_fix_018_019 IMPLEMENTATION.
  METHOD t01_equals_sees_4.
    READ TABLE mt_empty INDEX 1 TRANSPORTING NO FIELDS. " sy-subrc = 4
    cl_abap_unit_assert=>assert_equals( exp = 4 act = sy-subrc ).
  ENDMETHOD.

  METHOD t02_equals_exp_0.
    READ TABLE mt_empty INDEX 1 TRANSPORTING NO FIELDS. " sy-subrc = 4
    cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).
  ENDMETHOD.

  METHOD t03_subrc_exp_4.
    READ TABLE mt_empty INDEX 1 TRANSPORTING NO FIELDS. " sy-subrc = 4
    cl_abap_unit_assert=>assert_subrc( exp = 4 ).
  ENDMETHOD.

  METHOD t04_subrc_default_on_4.
    READ TABLE mt_empty INDEX 1 TRANSPORTING NO FIELDS. " sy-subrc = 4
    cl_abap_unit_assert=>assert_subrc( ).
  ENDMETHOD.

  METHOD t05_subrc_default_on_0.
    DATA(lt_one) = VALUE ty_ints( ( 1 ) ).
    READ TABLE lt_one INDEX 1 TRANSPORTING NO FIELDS.  " sy-subrc = 0
    cl_abap_unit_assert=>assert_subrc( ).
  ENDMETHOD.

  METHOD t06_true_undefined.
    DATA lv_flag TYPE abap_bool VALUE '-'.             " abap_undefined
    cl_abap_unit_assert=>assert_true( lv_flag ).
  ENDMETHOD.

  METHOD t07_false_undefined.
    DATA lv_flag TYPE abap_bool VALUE '-'.
    cl_abap_unit_assert=>assert_false( lv_flag ).
  ENDMETHOD.

  METHOD t08_true_lower_x.
    DATA lv_flag TYPE abap_bool VALUE 'x'.
    cl_abap_unit_assert=>assert_true( lv_flag ).
  ENDMETHOD.

  METHOD t09_true_x.
    DATA lv_flag TYPE abap_bool VALUE 'X'.
    cl_abap_unit_assert=>assert_true( lv_flag ).
  ENDMETHOD.

  METHOD t10_false_space.
    DATA lv_flag TYPE abap_bool VALUE ' '.
    cl_abap_unit_assert=>assert_false( lv_flag ).
  ENDMETHOD.
ENDCLASS.
```

T1 and T2 decide U6: if T1 fails and T2 passes, `assert_equals` saw 0, and
ABAP-FIX-019 is not safe. T3 to T5 decide U4, T6 to T10 U5. T6 to T8 are
the cases where `assert_equals( exp = abap_true … )` and `assert_true( … )`
would differ if `ASSERT_TRUE` tested anything else than `act = abap_true`
(`IS NOT INITIAL`, for example, would pass T6 and T8).

**T11: activation.** Add this method to the class (with `METHODS
t11_typing.` in the definition), activate, record the message, and remove
it again:

```abap
  METHOD t11_typing.
    DATA lv_text TYPE string VALUE `X`.
    cl_abap_unit_assert=>assert_true( lv_text ).
  ENDMETHOD.
```

Expected: a syntax error, `LV_TEXT` not type-compatible with `ACT`. It
confirms that `ACT` is typed completely, so that a data object of another
type than `c LENGTH 1` makes the output of ABAP-FIX-018 fail the syntax
check instead of changing what the test checks.

**Results.** T1 to T10 run on 2026-12-02 on SAP_BASIS 816, support
package 1. The methods that failed: `t02_equals_exp_0`,
`t04_subrc_default_on_4`, `t06_true_undefined`, `t07_false_undefined` and
`t08_true_lower_x`; the other five passed. That is the expected result for
each of the ten, so U4 (T3 to T5), U5 as far as the condition goes (T6 to
T10) and U6 (T1, T2) hold on that release. T11, run the same day: the
class does not activate, with the syntax error that the type `STRING` of
`LV_TEXT` is not compatible with the type `C(1)` of `ACT`; `ACT` of
`ASSERT_TRUE` is typed completely (U5).

R1, read the same day on the same system (the class's public section):

| Method | Input parameters | Preferred | Returning |
|---|---|---|---|
| `ASSERT_EQUALS` | `VALUE(act) TYPE any`, `VALUE(exp) TYPE any`, `ignore_hash_sequence TYPE abap_bool DEFAULT abap_false`, `tol TYPE f OPTIONAL`, `msg`, `level`, `quit` | none | `VALUE(assertion_failed) TYPE abap_bool` |
| `ASSERT_TRUE`, `ASSERT_FALSE` | `VALUE(act) TYPE abap_bool`, `msg`, `level`, `quit` | none | the same |
| `ASSERT_SUBRC` | `VALUE(exp) TYPE sysubrc DEFAULT 0`, `VALUE(act) TYPE sysubrc DEFAULT sy-subrc`, `msg`, `level`, `quit`, `symsg TYPE symsg OPTIONAL` | `act` | the same |

In all four, `msg` is `TYPE csequence OPTIONAL`, `level` is `TYPE int1
DEFAULT if_abap_unit_constant=>severity-medium` and `quit` is `TYPE int1
DEFAULT if_abap_unit_constant=>quit-test`. This is what R1 expected, with
two additions: `ASSERT_EQUALS` has `ignore_hash_sequence` next to `tol`,
and `ASSERT_SUBRC` has `symsg`. Neither `tol` nor `ignore_hash_sequence`
exists on the three other methods, so a call that passes one of them has
no counterpart there. With this, R1 and T1 to T11 are all run.

## ABAP

### ABAP-FIX-001: Comparison operators as symbols

ABAP Cleaner rule: `COMPARISON_OPERATOR` ("Use consistent set of comparison
operators"). Direction fixed: to symbols. No option.

**Pattern.** An anchor token T is rewritten when all of these hold:

1. T is a free `WORD` whose text is one of `EQ` `NE` `LT` `GT` `LE` `GE`
   (any letter case) or one of the obsolete forms `><` `=<` `=>`.
2. T is not glued, and the token after T is not glued.
3. T belongs to a logical region (section "Logical regions"); in
   particular its statement is in scope and T is not inside a nested
   bracket of that region.
4. The previous neighbour of T is an operand end, and the next neighbour of
   T is an operand start.

**After.** T is replaced by one `WORD` with the text from this table; kind,
`glued` flag, position and the comments attached to T stay:

| Before | After |
|---|---|
| `EQ` | `=` |
| `NE`, `><` | `<>` |
| `LT` | `<` |
| `GT` | `>` |
| `LE`, `=<` | `<=` |
| `GE`, `=>` | `>=` |

The edit names T only. Comments and pragmas around T stay where they are:
`IF a EQ " note` becomes `IF a = " note`, and `IF a EQ ##PRAGMA b` keeps the
pragma.

**Why the conditions.** In a logical expression a comparison operator
stands between two operands. A name `eq` stands where an operand stands,
so at least one of its neighbours is an operator, a keyword, a bracket or a
period. Condition 4 therefore rejects every name. Conditions 3 and the
scope list keep T out of statements in which `EQ` is not a comparison: the
`OPTION eq` of `SELECT-OPTIONS`, `SUBMIT … WITH p EQ x`, the key of
`READ TABLE … WITH KEY`, the arguments of a macro call, and the arguments of
a method call `m( a EQ b )`, where `=` would turn the comparison into a
parameter.

**Excluded, and why:**

* Statements out of scope (list above). `SUBMIT … WITH sel EQ x` and
  `SELECT-OPTIONS … OPTION eq` use the words as selection options, not as
  comparisons; a macro call passes them as text to a body origami does not
  read; `PROVIDE … WHERE` is rare and obsolete.
* The key of `READ TABLE … WITH KEY`: `READ` is in scope for the
  expressions it may contain, but no opener starts a region in its key,
  which is a list of components, not a logical expression.
* Macro bodies: verbatim (F.5).
* An operand spelled like an operator or another reserved word (`IF eq EQ
  1`, `IF a EQ ne`, `IF group EQ 1`): condition 4. The left operand `eq`
  cannot be told from an operator without parsing the whole expression;
  leaving such a statement as written is the safe side.
* An operator glued to its operand (`IF a EQ'x'`): condition 2. ABAP
  requires blanks around operators; origami does not rely on the cases the
  compiler accepts without them.
* A right operand starting with a sign token (`IF a EQ - 1`): `-` is
  reserved.

Literals are never candidates: `'EQ'` in `r-option = 'EQ'` or
`SIGN 'I' OPTION 'EQ'` is a `CHAR_LITERAL`. So is the text of a string
template; only its embedded expressions are tokens.

**Examples.**

```abap
before: IF a EQ b OR c ne d.
after:  IF a = b OR c <> d.

before: LOOP AT lt_items INTO ls_item WHERE amount GE lv_min.
after:  LOOP AT lt_items INTO ls_item WHERE amount >= lv_min.

before: SELECT * FROM t AS a INNER JOIN u AS b ON a~k EQ b~k
          WHERE a~f NE @lv_f INTO TABLE @DATA(lt_rows).
after:  SELECT * FROM t AS a INNER JOIN u AS b ON a~k = b~k
          WHERE a~f <> @lv_f INTO TABLE @DATA(lt_rows).

before: CHECK: sy-subrc EQ 0, lv_count LT 10.
after:  CHECK: sy-subrc = 0, lv_count < 10.

before: rv_ok = xsdbool( lines( lt_items ) GT 0 ).
after:  rv_ok = xsdbool( lines( lt_items ) > 0 ).

before: lv_x = COND #( WHEN lo->eq EQ 1 THEN 2 ).
after:  lv_x = COND #( WHEN lo->eq = 1 THEN 2 ).

before: IF a >< b AND b => c OR c =< d.
after:  IF a <> b AND b >= c OR c <= d.
```

Not rewritten:

```abap
IF eq EQ 1.                          " left operand named eq: condition 4
DATA ne TYPE i.                      " out of scope
SELECT-OPTIONS s_date FOR sy-datum DEFAULT sy-datum OPTION eq SIGN i.
                                     " out of scope: a selection option
SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.
                                     " out of scope
READ TABLE lt_items INTO ls_item WITH KEY id EQ 1.
                                     " no region: a key, not a condition
lo_obj->check( a EQ b ).             " method call bracket: no region
SELECT * FROM t INTO TABLE @lt_rows UP TO lt ROWS.
                                     " no region; lt is a name
```

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone;
see "Verification"):

* `bool-eq`: ABAP Cleaner leaves `EQ`, and only `EQ`, inside `xsdbool( … )`,
  `boolc( … )` and the `WHERE ( … )` of a `FOR … IN` iteration in `VALUE`
  and `REDUCE`, where `=` could be read as a parameter assignment. It
  replaces `NE`, `GE` and the others there. origami replaces `EQ` there too:
  these brackets hold a logical expression, so `=` is a comparison. The
  corpus has three such places (`xsdbool( sy-subrc EQ 0 )` twice,
  `xsdbool( retry EQ abap_true )`).
* `reserved-name`: ABAP Cleaner replaces the operator when the left
  operand is named like an operator or reserved word (`IF eq EQ 1`,
  `IF group EQ 1`, `IF a EQ case`); origami leaves these. Both leave
  `IF a EQ ne` and `IF lt LT gt`.
* `glued-or-sign`: ABAP Cleaner replaces `EQ'x'` and `EQ - 1`; origami
  leaves them.
* `read-key`: ABAP Cleaner rewrites the key of `READ TABLE … WITH KEY a EQ
  1`; abaplint 2.120.121 does not parse that input. origami leaves it.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies (`DEFINE …
  END-OF-DEFINITION`); origami never changes a verbatim region.
* `obsolete-in-class`: ABAP Cleaner replaces the obsolete forms `><` `=<`
  `=>` only outside classes. In classes they are a syntax error, so the
  difference only shows in code that does not compile.
* Same in both: no change in `SUBMIT`, in `SELECT-OPTIONS … OPTION`, in macro
  calls, in `PROVIDE … WHERE`, in literals, and in `… UP TO lt ROWS`.

### ABAP-FIX-002: `IS NOT` instead of `NOT … IS`

ABAP Cleaner rule: `NOT_IS` ("Prefer IS NOT to NOT IS"). No option.

**Pattern.** An anchor token N (the `NOT`) is rewritten when all of these
hold:

1. N is a free word `NOT` in a logical region, not glued, and the token
   after N is not glued.
2. N is a logical `NOT`: it is the first token of its region, or its
   previous token is a free word `AND`, `OR`, `EQUIV` or `NOT`, a plain
   `(` of the region, or a `COLON` that is the first token of the region
   (`CHECK: NOT a IS INITIAL.`). (`NOT` after an operand or after `IS`
   belongs to `NOT IN`, `NOT BETWEEN`, `NOT LIKE` or `IS NOT`.) The colon
   case keeps `fix` idempotent (F.8): ABAP-FIX-003 removes that colon, and
   without the case this rule would match only in the next run.
3. The operand X is the token sequence from the token after N up to, not
   including, the first free word `IS` at depth 0 after N inside the region.
   The search ends at a token that closes a bracket opened before N.
   There is such an `IS`, it is not glued, and the token after it is not
   glued.
4. X is not empty and does not start with a plain `(`.
5. At depth 0, X contains no free word that is a comparison operator (`=`
   `<>` `<` `>` `<=` `>=` `><` `=<` `=>` `EQ` `NE` `LT` `GT` `LE` `GE`), an
   assignment operator (`?=` `+=` …), a logical word (`AND` … `CASE`), an
   opener or an ender. Arithmetic operators are allowed. At any depth, X
   contains no period, comma, colon or pragma.
6. After `IS` follows a free word `INITIAL`, `BOUND`, `ASSIGNED`, `SUPPLIED`,
   `REQUESTED` or `NULL`, or the free words `INSTANCE OF`. Call this word
   (`INSTANCE` for `INSTANCE OF`) P.
7. If N has a trailing comment, the token before N has none (section
   "Comments of removed and moved tokens").

**After.** `NOT X IS P` becomes `X IS NOT P`: N is taken out of its place
and put directly after `IS`, in front of P. N keeps its text (`not` stays
`not`; letter case is a matter for `format`). Every token keeps its
`glued` flag; all of N, the first token of X, `IS` and P are unglued before
and after. The edit names N, the tokens of X and `IS`: its sequence keeps
the tokens of X and `IS` and ends with a new token with N's text, since N
moves without its comments (section "Edits"). The tokens of X and P do not
change.

Comments: those that led N now lead the first token of X; those that
trailed N now trail the token before N. Comments attached to `IS` and to P
stay with them, so N stands after the comments that trail `IS` and before
the comments that lead P.

**Why the conditions.** `NOT` binds more strongly than `AND`, `OR` and
`EQUIV` and applies to the relational expression after it. With condition
5, `X IS P` is that whole relational expression, so `NOT ( X IS P )` and
`X IS NOT P` are the same condition. Arithmetic in X (`a + b`, `a && b`)
binds more strongly than `IS` and does not matter. `IS NULL` occurs only in
ABAP SQL, where `IS NULL` never yields "unknown", so the rewrite holds
there too.

**Excluded, and why:**

* `NOT ( … )`: condition 4. Removing the brackets is a different rule
  (`NEEDLESS_PARENTHESES`).
* `NOT a IS NOT INITIAL`: condition 6. Its rewrite would remove a double
  negation, which is a different change.
* `NOT a IN r`, `NOT a BETWEEN b AND c`, `NOT a = b`, `NOT a EQ b`: these
  are comparisons, not predicate expressions. Their rewrites (`a NOT IN r`,
  `a <> b`) are other relations; they are not part of this rule.
* An operand containing a reserved word at depth 0 (`NOT and IS INITIAL`)
  or a pragma: condition 5.
* `NOT` inside a method call bracket (`m( NOT a IS INITIAL )`): not a region.
* A trailing comment on `NOT` when the token before it has one too:
  condition 7.

**Examples.**

```abap
before: IF NOT lo_object IS BOUND.
after:  IF lo_object IS NOT BOUND.

before: IF lv_a = 1 AND NOT lt_items[ 1 ]-id IS INITIAL OR lv_b = 2.
after:  IF lv_a = 1 AND lt_items[ 1 ]-id IS NOT INITIAL OR lv_b = 2.

before: ASSERT NOT <ls_data> IS ASSIGNED.
after:  ASSERT <ls_data> IS NOT ASSIGNED.

before: LOOP AT lt_results ASSIGNING <ls_result> WHERE NOT obj_type IS INITIAL.
after:  LOOP AT lt_results ASSIGNING <ls_result> WHERE obj_type IS NOT INITIAL.

before: rv_bool = boolc( NOT lo_x IS INSTANCE OF cl_any ).
after:  rv_bool = boolc( lo_x IS NOT INSTANCE OF cl_any ).

before: SELECT * FROM t WHERE NOT f IS NULL INTO TABLE @lt_rows.
after:  SELECT * FROM t WHERE f IS NOT NULL INTO TABLE @lt_rows.

before: IF NOT " still needed?
           a IS INITIAL.
after:  IF " still needed?
           a IS NOT INITIAL.
```

Not rewritten:

```abap
IF NOT ( a IS INITIAL ).             " condition 4
IF NOT a IS NOT INITIAL.             " condition 6
IF NOT a IN lt_range.                " a comparison, not a predicate
IF NOT a = b.                        " a comparison, not a predicate
IF a NOT IN lt_range.                " NOT after an operand: condition 2
```

In `NOT NOT a IS INITIAL` only the inner `NOT` matches (the outer one's
operand would start with `NOT`), giving `NOT a IS NOT INITIAL`; a second run
leaves that (condition 6). abaplint 2.120.121 does not parse `NOT NOT`.

**Differences from ABAP Cleaner 1.29.2:**

* `not-case`: ABAP Cleaner writes the moved `NOT` in upper case (`IF not a
  is initial.` becomes `IF a is NOT initial.`); origami keeps the token's
  text.
* `realign`: ABAP Cleaner re-aligns the condition after the change. That is
  layout; `format` does it after the rewrite.
* `reserved-name`: an operand or column named like a reserved word ends the
  logical region in front of it (section "Logical regions"), so origami
  leaves every `NOT` of the region from there on; ABAP Cleaner rewrites
  them. In `LOOP AT … WHERE NOT package IS INITIAL AND NOT path IS INITIAL`,
  the column `package` is the ender `PACKAGE`: origami changes neither
  `NOT`, ABAP Cleaner both. Leaving tokens unchanged is the safe side. The
  corpus has one such statement.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies (`DEFINE …
  END-OF-DEFINITION`); origami never changes a verbatim region (F.5). The
  corpus has one such statement.
* Otherwise the same forms, as observed: the predicates `INITIAL`, `BOUND`,
  `ASSIGNED`, `SUPPLIED`, `REQUESTED`, `INSTANCE OF` and, in ABAP SQL,
  `NULL` and `INITIAL`; after `IF`, `ELSEIF`, `WHILE`, `CHECK`, `ASSERT`,
  `WHERE`, `WHEN`, in `xsdbool( )`, `boolc( )`, behind `AND`, `OR`, `EQUIV`
  and `(`; operands with method calls, table expressions, offsets
  (`+30(*)`), selectors and arithmetic; the inner `NOT` of `NOT NOT`; a
  trailing comment of `NOT` moved behind the token before it. Not changed by
  either: `NOT ( … )`, `NOT … IS NOT`, `NOT … IN`, `NOT … BETWEEN`,
  `NOT a = b`.

### ABAP-FIX-003: Chain of one without the colon

ABAP Cleaner rule: `CHAIN_OF_ONE` ("Simplify a chain with one element"). No
option; ABAP Cleaner's three options (declarations in class definitions,
declarations elsewhere, other statements) are all on by default, and so is
this rule everywhere.

**Pattern.** An anchor token C (the colon) is rewritten when all of these
hold:

1. C is the only `COLON` token of its statement, and the statement contains
   no `COMMA` token at any depth. (Commas inside literals and string
   templates are part of those tokens.)
2. C is not the first token of the statement, and at least one token stands
   between C and the period.
3. Neither the token before C nor the token after C is a `PRAGMA`.
4. If the token after C (call it A) is glued to C, A is a `WORD`, a
   character or string literal, a `TEMPLATE_FULL` or a `TEMPLATE_HEAD`.
5. If C has a trailing comment, the token before C has none.
6. The structure level of the statement (below) is 0, and the statement is
   neither of these:
   * its first token is the word `TYPES`, its second is C, and a `BEGIN OF`
     starts at its third, and the next statement of the file has the lead
     word `INCLUDE`;
   * its first token is the word `TYPES`, its second is C, and an `END OF`
     starts at its third, and the previous statement of the file has the
     lead word `INCLUDE`.

   A pragma in front of `TYPES` makes it not the first token
   (`##NEEDED TYPES: BEGIN OF t.` is rewritten in front of an `INCLUDE`).

**Structure level.** Condition 6 is the only one that reads other
statements: all statements in front of the statement, and the one directly
before and after it, in the order of the file and as they are in the input
of the step. Comments are not statements and are not read.

* The **lead word** of a statement is its first token that is not a
  `PRAGMA`, if that token is a `WORD` in keyword position (see "Keyword
  position", with this token in the place of the first token). Otherwise the
  statement has no lead word: an assignment, a method call, a statement that
  starts with a verbatim token (the `END-OF-DEFINITION` statement that holds
  a macro body).
* A **declaration** is a statement whose lead word is `TYPES`, `DATA`,
  `CONSTANTS`, `STATICS`, `CLASS-DATA`, `FIELD-SYMBOLS` or `RANGES`.
* A **`BEGIN OF`** is a `WORD` `BEGIN` whose next token, pragmas skipped, is
  the `WORD` `OF`; an **`END OF`** likewise with `END`. Neither may be inside
  a bracket. Glue and letter case do not matter (`types:begin of` counts),
  nor what follows `OF` (`BEGIN OF ENUM`, `BEGIN OF MESH`, `BEGIN OF COMMON
  PART`, `BEGIN OF s OCCURS 10` count once each).
* The **balance** of a declaration is its number of `BEGIN OF` minus its
  number of `END OF`, at any position in the statement, chained or not:
  `TYPES BEGIN OF t.` has 1, `TYPES: a TYPE i, END OF t.` has -1, `DATA:
  BEGIN OF s, a TYPE i, END OF s.` has 0. Every statement that is not a
  declaration has balance 0, whatever its words: `INCLUDE TYPE`, `INCLUDE
  STRUCTURE`, `SELECTION-SCREEN BEGIN OF BLOCK`, `AT END OF`, macro calls,
  statements no grammar knows, and the statement that holds a macro body,
  whose verbatim token is not read.
* The **structure level** of a statement is the sum of the balances of all
  statements in front of it in the file; its own balance does not count. In
  `TYPES BEGIN OF t. TYPES a TYPE i. TYPES END OF t. TYPES u TYPE t.`, the
  first statement has the level of the statements before it, usually 0, the
  second and third have level 1, and the fourth has 0 again. Nesting adds
  up (level 2 inside an inner structure). The level has no bound, and
  nothing resets it, neither `ENDCLASS` nor `ENDMETHOD` nor `ENDFORM`. A
  `BEGIN OF` whose `END OF` never comes leaves every later statement of the
  file above 0, and an `END OF` without an earlier `BEGIN OF` leaves every
  later statement below 0, unless later declarations balance it.

No rule adds or removes a `BEGIN`, `END`, `OF`, `INCLUDE` or declaration
keyword, so the levels are the same in every step and pass (F.7).

**After.** C is removed. A is no longer glued (a blank separates it from the
token before C). No other token changes. The edit names C and A; its
sequence is A alone, kept and unglued.

Comments: those that led C now lead A, in front of A's own leading
comments; those that trailed C now trail the token before C, with their
placement unchanged. A comment that trailed the keyword already (`DATA " c`
followed by `: …` on the next line) is not touched.

**Why the conditions.** A chain `prefix: e1, e2.` stands for the statements
`prefix e1. prefix e2.` With one element, the statement it stands for has
the same tokens without the colon, wherever the colon is (`DATA: a`,
`CALL METHOD o->m: EXPORTING …`, `x := 1`, `x = : 1`). This holds for every
statement, known or not, macro calls included, because chains are resolved
before the statement is read. Condition 1 counts commas at any depth because
origami does not decide which commas belong to the chain (ABAP SQL lists
such as `SELECT a, b` use commas too). Condition 3 keeps a pragma in its
position: in front of or after the colon it may be in a position that the
statement without the colon does not allow. Condition 4 keeps
`o->m:( 1 )` as written: without the colon it would be `o->m ( 1 )`, which
is not a method call.

Condition 6 is not needed for the meaning: `TYPES BEGIN OF t. INCLUDE TYPE
x. TYPES END OF t.` is the regular form of the same statements. It makes
origami leave what ABAP Cleaner 1.29.2 leaves (source at tag `v1.29.2`).
`ChainOfOneRule` asks its base class to skip declarations inside a `BEGIN
OF` block (`skipDeclarationsInsideBeginOf`). `RuleForCommands.executeOn`
then runs the rule only on a statement whose running sum of the
`blockLevelDiff` of all statements before it is 0, and `Command` sets that
difference for the statements that start with a declaration keyword to the
number of `BEGIN OF` minus the number of `END OF`. `ChainOfOneRule` itself
also leaves `TYPES: BEGIN OF` in front of an `INCLUDE` and `TYPES: END OF`
after one, for the layout its pretty printer would give them. The level is
therefore a running count over the whole file, not a pairing of `BEGIN OF`
with `END OF`, and it skips every kind of statement, not only declarations.
The two readings differ only in a file whose `BEGIN OF` and `END OF` do not
balance, such as an include that holds one half of a structure; there an
unclosed `BEGIN OF` leaves every later colon of the file in place. That the
exception for `INCLUDE` holds for `TYPES` only, so that `DATA: BEGIN OF s.`
in front of `INCLUDE STRUCTURE` is rewritten, is ABAP Cleaner's too.

**Excluded, and why:**

* Chains of two or more elements, and chains with an empty element
  (`DATA: a TYPE i, .`): condition 1. Splitting a chain is a different rule
  (`DECLARATION_CHAIN`).
* An empty chain (`CLEAR a:.`): condition 2.
* A pragma directly in front of or after the colon (`DATA ##NEEDED: a TYPE
  i.`, `DATA: ##NEEDED a TYPE i.`): condition 3. A pragma at the end
  (`DATA: a TYPE i ##NEEDED.`) does not prevent the rewrite.
* A bracket glued to the colon (`o->m:( 1 ).`): condition 4.
* A trailing comment on the colon when the token before the colon has one
  too: condition 5.
* Every statement whose structure level is not 0: condition 6. These are
  the statements inside a structure declared over several statements, its
  `END OF` statement included, whatever they are (`TYPES: comp TYPE i.`,
  `TYPES: END OF t.`, `DATA: END OF s.`), and every statement after a
  `BEGIN OF` that is never closed or after an `END OF` that was never
  opened. The statement that opens a structure has the level of the
  statements in front of it and is rewritten, unless the next exclusion
  applies.
* `TYPES: BEGIN OF t.` when the next statement is an `INCLUDE` (`INCLUDE
  TYPE`, `INCLUDE STRUCTURE`, and a program `INCLUDE` as well), and `TYPES:
  END OF t.` when the previous statement is one: condition 6. The other
  declarations are rewritten in front of an `INCLUDE` (`DATA: BEGIN OF s.`).
* Chains inside macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DATA: lv_count TYPE i.
after:  DATA lv_count TYPE i.

before: CLASS-METHODS: get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.
after:  CLASS-METHODS get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.

before: TYPES: BEGIN OF ty_s.
        TYPES: comp TYPE i.
        TYPES: END OF ty_s.
        TYPES: ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.
after:  TYPES BEGIN OF ty_s.
        TYPES: comp TYPE i.
        TYPES: END OF ty_s.
        TYPES ty_t TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.

before: DATA: BEGIN OF status_ztab.  "state vector
          INCLUDE STRUCTURE vimstatus.
        DATA: END OF status_ztab.
after:  DATA BEGIN OF status_ztab.   "state vector
          INCLUDE STRUCTURE vimstatus.
        DATA: END OF status_ztab.

before: WRITE:/10 lv_text.
after:  WRITE /10 lv_text.

before: lv_result := 1.
after:  lv_result = 1.

before: CONSTANTS: lc_max TYPE i VALUE 10 ##NO_TEXT.
after:  CONSTANTS lc_max TYPE i VALUE 10 ##NO_TEXT.

before: DATA: " comment on declaration
          lo_item TYPE REF TO cl_item.
after:  DATA " comment on declaration
          lo_item TYPE REF TO cl_item.
```

Not rewritten:

```abap
DATA: lv_a TYPE i, lv_b TYPE i.      " two elements
DATA: lv_a TYPE i, .                 " an empty element
DATA ##NEEDED: lv_a TYPE i.          " pragma in front of the colon
lo_obj->meth:( 1 ).                  " bracket glued to the colon
SELECT: a, b FROM t INTO TABLE @lt.  " commas
TYPES: BEGIN OF ty_s.                " TYPES, and the next statement is an INCLUDE
  INCLUDE TYPE ty_base.
TYPES: comp TYPE i.                  " level 1
TYPES: END OF ty_s.                  " level 1
```

**Differences from ABAP Cleaner 1.29.2:**

* `colon-comment`: ABAP Cleaner moves the comments that stand after the
  colon to comment lines in front of the statement: an end-of-line comment
  after the colon, or after the keyword when the colon starts the next line
  (`DATA: " c` becomes `" c` and `DATA …` below), and comment lines between
  the colon and the element, ABAP Doc included (`METHODS:`, `"! text`,
  `m …` becomes `"! text` and `METHODS m …` below). It does the same with
  a pseudo comment (`DATA: "#EC NEEDED`). origami keeps every comment
  where it is (section "Comments of removed and moved tokens"), so a pseudo
  comment stays at the end of the statement's line. The corpus has twelve
  such chains, two with an end-of-line comment and ten with comment lines.
* `pragma-colon`: ABAP Cleaner removes the colon next to a pragma (`DATA
  ##NEEDED: g` becomes `DATA ##NEEDED g`); origami leaves these. The corpus
  has none.
* `glued-bracket`: ABAP Cleaner turns `o->m:( 1 )` into `o->m ( 1 )`;
  origami leaves it. abaplint parses neither.
* `structure-statement`: a macro body that opens or closes a structure.
  ABAP Cleaner reads the statements of a macro body and counts their `BEGIN
  OF` and `END OF` into the structure level of the statements after the
  macro; origami does not read a verbatim region, and the statement that
  holds the body has balance 0. After `DEFINE m. DATA: BEGIN OF &1.
  END-OF-DEFINITION.`, ABAP Cleaner keeps the colon of every later chain of
  one in the file and origami removes it. The key is assigned when ABAP
  Cleaner kept a colon that origami removed and a macro body in front of
  the statement holds a `BEGIN OF` or `END OF` outside comments. Expected
  on the corpus: 0 (its one macro body with "Begin of" has it in a
  comment). Before condition 6 this key counted 66 statements, which
  condition 6 now leaves as ABAP Cleaner does (see "Same in both").
* `macro-body`: ABAP Cleaner rewrites inside macro bodies (`DEFINE …
  END-OF-DEFINITION`); origami never changes a verbatim region (F.5). The
  corpus has one such statement.
* Same in both: every kind of statement, including `METHODS`, `INTERFACES`,
  `ALIASES`, `EVENTS`, `SET HANDLER`, `CALL METHOD`, `WRITE`, `CLEAR`,
  `PERFORM`, `CHECK`, `SELECT-OPTIONS`, `PARAMETERS`, `RANGES`, `TABLES`,
  `INCLUDE`, `MESSAGE` and `METHOD`; chains of one in and around
  structures declared over several statements (condition 6), which on the
  corpus are 66 left as written (45 `END OF` and one component at level 1,
  20 `TYPES: BEGIN OF` in front of an `INCLUDE TYPE`) and 37 rewritten (36
  `DATA: BEGIN OF` in front of an `INCLUDE STRUCTURE` in generated `*T00`
  includes, one `TYPES: BEGIN OF` in front of a `TYPES` component, whose
  comment lines after the colon are a `colon-comment`); a colon away from
  the keyword (`CALL METHOD o->m: …`, `x = : 1`, `x := 1`); a colon glued
  on both sides (`DATA:j`); a chain with an empty element left as written.

### ABAP-FIX-004: Assignment instead of `MOVE … TO`

ABAP Cleaner rule: `MOVE_TO` ("Replace obsolete MOVE ... TO with ="). Its
one option, `ProcessChains` ("Unchain MOVE: chains", on by default), is
followed for chains whose colon directly follows `MOVE` (section "Chains"
below, engine stage E2); other chains stay as written. A chain of one loses
its colon through ABAP-FIX-003 first. Minimum release: none; the output does not
depend on the release.

**Pattern.** An anchor token M (the `MOVE`) is rewritten when all of these
hold:

1. M is the first token of its statement, the `WORD` `MOVE` in keyword
   position. A pragma in front of `MOVE` makes it not the first token.
2. The statement contains no `COLON` and no `COMMA` token (for chains,
   see section "Chains" below).
3. Exactly one token of the statement is a free `WORD` `TO` or `?TO` at
   depth 0. Call it T.
4. The tokens between M and T, the source S, contain at least one token
   that is not a `PRAGMA`, and the first token of S that is not a `PRAGMA`
   is not the free word `EXACT`.
5. The tokens after T up to the period are one data object D, whose head is
   a name, followed by nothing but `PRAGMA` tokens. Call the token after D
   Z (a pragma or the period).
6. M has no trailing comment. If T has a trailing comment, the last token of
   S has none. If Z is glued, neither the last token of S nor T has a
   trailing comment.

**After.** The edit names the range from M to the last token of D. Its
sequence is, in this order:

1. the tokens of D, kept, the first with M's `glued` flag, the others with
   their own;
2. a new `WORD` `=`, or `?=` when T is `?TO`, not glued;
3. the tokens of S, kept, the first not glued, the others with their own
   flags.

M and T are removed. Z and everything after it stay where they are.

Comments (section "Comments of removed and moved tokens"): the tokens of D
and of S take their comments along. Comments that led M lead the first
token of D, the edit's first item; comments that led T lead the first token
of D too, the next kept token in the order of the input, after those of M
and in front of D's own; comments that trailed T trail the last token of S,
the previous kept token. Pragmas in S move with S and keep both neighbours
they had inside it: `MOVE a ##NEEDED TO b.` becomes `b = a ##NEEDED.` Pragmas
after D stay: `MOVE a TO b ##NEEDED.` becomes `b = a ##NEEDED.` too.

**Chains (E2).** A chain whose colon directly follows M, `MOVE: e1, e2, …
en.` with n ≥ 2, is rewritten when all of these hold: the statement has no
other `COLON`, and every `COMMA` of it stands at depth 0, outside every
bracket (a comma inside a plain or a nested bracket leaves the chain as
written); the **elements**
e1 … en are the tokens after the colon, separated by the commas, each of
them not empty; conditions 3 to 5 hold for each element with the element in
the place of the tokens between M and the period; no comment is attached to
a token of the statement except comments that lead M and comments that trail
a comma or the period; and no `PRAGMA` stands in the statement. One edit
names the range from M to the last token of en's D, with M as its anchor.
Its sequence is, for each element in order, the items 1 to 3 above for that
element (the first item of e1 with M's `glued` flag, the first item of every
later element not glued), each element but the last followed by its comma,
kept as a period (a converted comma, section "Edits"). M, the colon and
every T are removed; the period stays. `MOVE: a TO b, c TO d.` becomes `b =
a. d = c.`; an end-of-line comment behind a comma stays behind the period
that takes its place.

**Why the conditions.** The keyword documentation, topic `ABAPMOVE_OBS`:
"Without the addition `EXACT`, this statement works in the same way as
`destination = source.`", and `MOVE source ?TO destination` "works in the
same way as `destination ?= source.`" Besides data objects, the source can
be a functional method call or certain built-in functions, all of which are
allowed on the right of `=` and `?=`; constructor expressions, table
expressions and calculation expressions cannot be specified for it, and an
inline declaration (`DATA(var)`, `FINAL(var)`) or a writable expression
cannot be specified for the destination. Of the valid destinations,
condition 5 loses only those reached through a method call
(`lo_obj->get( )->attr`), which would put a call in front of the source. D
contains no call, so moving it in front of S changes nothing that is
evaluated.

Condition 3 is how the source is found: the source is not restricted to a
form the tokens can delimit, so the one `TO` at depth 0 is its end. A
variable named `to` makes two of them (`MOVE to TO b.`), and the statement
stays. Condition 2 keeps chains as written: `MOVE: a TO b, c TO d.` stands
for two statements. Condition 6 asks for what section "Comments of removed
and moved tokens" needs: a comment that trailed `MOVE` would have no token
of the statement before it, a token cannot carry two end-of-line comments,
and Z keeps its `glued` flag, so it must not end up behind an end-of-line
comment.

`MOVE EXACT` stays as written (condition 4), by decision for this version.
The documentation states its equivalent, `destination = EXACT #( source )`,
and `#` takes the type of the target even when the target is generic
(topic `ABENCONSTRUCTOR_EXPRESSION_EXACT`: "The operand type can also be
generic, and the current type is used at runtime"); the corpus has one
`MOVE EXACT`, in a chain.

**Excluded, and why:**

* Chains whose colon does not directly follow `MOVE` (`MOVE a TO: b, c.`,
  `MOVE EXACT: a TO b, c TO d.`), and chains of the form `MOVE: …` with an
  element that fails conditions 3 to 5, a pragma or a comment inside:
  condition 2 and section "Chains".
* `MOVE EXACT a TO b`: condition 4.
* Obsolete additions after the target (`MOVE a TO b PERCENTAGE 50.`):
  condition 5.
* A table expression or a call in the target (`MOVE a TO lt_tab[ 1 ]-comp.`,
  `MOVE a TO lo_obj->get( )->attr.`), a pragma between `TO` and the target:
  condition 5. ABAP does not allow the first in `MOVE`.
* A variable named `to` (`MOVE to TO b.`, `MOVE a TO to.`): condition 3.
* A comment the edit cannot place: condition 6 (`MOVE " c` / `a TO b.`,
  `MOVE a " c` / `TO b.`).
* `MOVE-CORRESPONDING`: a different statement (its first word is
  `MOVE-CORRESPONDING`).
* Macro bodies: verbatim (F.5). Macro calls: their first word is not `MOVE`.

**Examples.**

```abap
before: MOVE 1 TO ev_result.
after:  ev_result = 1.

before: MOVE lo_source ?TO lo_dest.
after:  lo_dest ?= lo_source.

before: MOVE get_next_date( iv_year = iv_year ) TO ls_result-date.
after:  ls_result-date = get_next_date( iv_year = iv_year ).

before: MOVE '12' TO ev_start+4(2).
after:  ev_start+4(2) = '12'.

before: MOVE 'Payload'(111) TO lo_toolbar->text.
after:  lo_toolbar->text = 'Payload'(111).

before: MOVE a ##NEEDED TO b.
after:  b = a ##NEEDED.

before: MOVE: view_action TO maint_mode, " mode
              corr_number TO corr_nbr.
after:  maint_mode = view_action. " mode
        corr_nbr = corr_number.                (chains: E2)

before: " status of the view
        MOVE <vim_total_struc> TO zadf_v_config. " whole line
after:  " status of the view
        zadf_v_config = <vim_total_struc>. " whole line
```

The last pair keeps both comments: the first led `MOVE` and now leads
`zadf_v_config`, the second trails the period, which no edit names.

Not rewritten:

```abap
MOVE a TO: b, c.                     " a chain with the colon after TO
MOVE EXACT a TO b.                   " condition 4
MOVE a TO b PERCENTAGE 50.           " condition 5
MOVE a TO lt_tab[ 1 ]-comp.          " condition 5
MOVE to TO b.                        " two TO: condition 3
MOVE a " source
  TO b.                              " the period is glued: condition 6
MOVE-CORRESPONDING a TO b.           " another statement
```

**Interaction.** ABAP-FIX-003 runs first: `MOVE: a TO b.` loses its colon and
is then rewritten in the same pass. A source with `EXPORTING` in a call is
rewritten by ABAP-FIX-008 independently.

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone):

* `chain`: ABAP Cleaner splits every `MOVE` chain of two or more elements
  into statements and rewrites each; origami rewrites only a chain whose
  colon directly follows `MOVE` (section "Chains"). With the chains of E2,
  the corpus's seven `MOVE: view_action TO maint_mode, corr_number TO
  corr_nbr.` in generated view maintenance modules are the same in both;
  one chain stays a difference, the `MOVE EXACT:` chain of four elements
  (abapGit, `zcl_abapgit_repo_requirements`), whose colon follows `EXACT`.
* `exact`: ABAP Cleaner turns `MOVE EXACT a TO b` into `b = EXACT #( a )`;
  origami leaves it. Expected on the corpus: 0 (its one `MOVE EXACT` is a
  chain).
* `comment`: ABAP Cleaner also rewrites the statements condition 6 leaves
  and moves the comment (`MOVE a " c` / `TO b.` becomes `b = a " c` / `.`).
  Expected: 0.
* `offset-target`: ABAP Cleaner leaves a target whose length is not a
  number (`MOVE a TO lv_x+lv_off(lv_len).`, `MOVE a TO lv_x(*).`); origami
  rewrites it. Expected: 0.
* `to-name`: ABAP Cleaner rewrites `MOVE to TO b.` and `MOVE a TO to.`;
  origami leaves them. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies (`MOVE &1 TO &2.`
  becomes `&2 = &1.`); origami never changes a verbatim region (F.5).
  Expected: 0.
* Same in both, as observed: sources that are literals, text symbols
  (`'Response'(111)`), field symbols, components, method calls over several
  lines, `lines( … )`, table expressions and string templates; targets with
  components, `->`, `=>`, `->*`, field symbols and a numeric offset and
  length; `?TO`; targets named like keywords (`MOVE a TO group.`); a statement
  split over lines (`MOVE a TO` / `b .`); a pragma in the source or after the
  target, a comment after the period. Left by both: `MOVE-CORRESPONDING`,
  `MOVE … PERCENTAGE`, `MOVE a TO DATA(b)`, calls and table expressions in
  the target.

### ABAP-FIX-005: Calculation assignment instead of `ADD`, `SUBTRACT`, `MULTIPLY`, `DIVIDE`

ABAP Cleaner rule: `ADD_TO_ETC` ("Replace obsolete ADD ... TO etc. with +=
etc."). Options: `AddToReplacementStyle` ("If cleanup is restricted to
NetWeaver < 7.54 syntax", default "replace with 'a = a + ...' etc.") and
`ProcessChains` (on). origami does what the defaults do: from release 7.54
it writes the calculation assignment, `x += 1`, below it the assignment of
an arithmetic expression, `x = x + 1`. `ProcessChains` is followed for
chains whose colon directly follows the keyword, as in ABAP-FIX-004
(section "Chains", engine stage E2).

Minimum release: none; the rule always runs. Its output depends on the
release: with `abap_release` set to 7.54 or later the calculation
assignment, with `abap_release` below 7.54 or not set the long form, since
without the setting origami does not know that `+=` exists.

**Pattern.** An anchor token K is rewritten when all of these hold:

1. K is the first token of its statement, a `WORD` in keyword position whose
   text is `ADD`, `SUBTRACT`, `MULTIPLY` or `DIVIDE`.
2. The statement contains no `COLON` and no `COMMA` token (for chains,
   see section "Chains" below).
3. The tokens after K are, in this order: a data object A; a free `WORD` J,
   which is `TO` after `ADD`, `FROM` after `SUBTRACT` and `BY` after
   `MULTIPLY` and `DIVIDE`; a data object B; nothing but `PRAGMA` tokens;
   the period. Call the token after B Z.
4. The target D is B after `ADD` and `SUBTRACT`, and A after `MULTIPLY` and
   `DIVIDE`; the other data object is the source S. The head of D is a
   name.
5. K has no trailing comment. If J has a trailing comment, the last token of
   A has none. After `ADD` and `SUBTRACT`, if Z is glued, neither the last
   token of A nor J has a trailing comment.

**After.** The edit names the range from K to the last token of B. Its
sequence depends on `abap_release`:

* 7.54 or later: the tokens of D, kept; a new `WORD`, `+=` for `ADD`, `-=` for
  `SUBTRACT`, `*=` for `MULTIPLY`, `/=` for `DIVIDE`; the tokens of S, kept.
* Below 7.54 or not set: the tokens of D, kept; a new `WORD` `=`; new tokens
  that copy the tokens of D, each with the kind, the text byte for byte and
  the `glued` flag of its original; a new `WORD`, `+`, `-`, `*` or `/`; the
  tokens of S, kept.

The first token of D takes K's `glued` flag. The operator tokens, the first
copied token and the first token of S are not glued; every other token keeps
its flag. K and J are removed. Z and everything after it stay where they
are.

```abap
                    7.54 or later      below 7.54, or not set
ADD S TO D.         D += S.            D = D + S.
SUBTRACT S FROM D.  D -= S.            D = D - S.
MULTIPLY D BY S.    D *= S.            D = D * S.
DIVIDE D BY S.      D /= S.            D = D / S.
```

Comments: D and S take theirs along; the copies of D are new and have none.
Comments that led K lead the first token of D; comments that led J lead the
next kept token in the order of the input (the first token of D after `ADD`
and `SUBTRACT`, the first token of S after `MULTIPLY` and `DIVIDE`); comments
that trailed J trail the last token of A.

**Chains (E2).** A chain whose colon directly follows K, such as `ADD:
retcode TO rc, 1 TO count.`, is rewritten in the same way as a chain of
ABAP-FIX-004 (its section "Chains"): every element, the tokens between the
colon, the commas (all at depth 0, outside every bracket, plain or nested,
as in ABAP-FIX-004) and the period, satisfies conditions 3 to 5 for K with
the element in the place of the tokens after K; no other `COLON`, no
`PRAGMA`, and no comment except comments that lead K and comments that
trail a comma or the period. One edit names the range from K to the last
token of the last element's B; its sequence is the "After" sequence of
each element in order (for the release the configuration names), each
element but the last followed by its comma kept as a period. As in
ABAP-FIX-004, the first item of the first element takes K's `glued` flag
and the first item of every later element is not glued, whatever K's flag. `ADD: retcode TO rc, 1 TO count.` becomes `rc += retcode.
count += 1.`, below 7.54 `rc = rc + retcode. count = count + 1.`

**Why the conditions.** The keyword documentation, topic `ABAPADD`: `ADD
dobj1 TO dobj2.` "has the same effect as the statement `dobj2 += dobj1.`
that is the same as `dobj2 = dobj2 + dobj1.`"; "The data objects `dobj1`
and `dobj2` must be numeric. Only data objects can be specified, no calls
or other expressions. The calculation type is determined as for an
arithmetic expression." Topic `ABAPSUBTRACT_MULTIPLY_DIVIDE` says the same
of `SUBTRACT dobj1 FROM dobj2`, `MULTIPLY dobj2 BY dobj1` and `DIVIDE dobj2
BY dobj1` with `-=`, `*=`, `/=` and `dobj2 = dobj2 - dobj1` etc., and that
division by 0 raises the same exception. Both topics state that the
statements "have been fully replaced by" the calculation assignments. So
the equivalence of both forms with the statement is documented for the
statement itself, with its own operand restriction, which is the same as
that of the calculation assignment (`ABENCALCULATION_ASSIGNMENTS`: numeric
variables on the left, numeric data objects on the right). This is what
ABAP-FIX-006 lacks for `a = a + b`.

Condition 3 asks for data objects, as the documentation does; a data
object contains no call, so reading D twice in the long form has no side
effect. Integer division is `/` in all forms, which rounds, not `DIV`. The
calculation assignments exist from release 7.54 (ABAP Cleaner's
`ABAP.REQUIRED_RELEASE_754` for this rule). Condition 5 asks for what
section "Comments of removed and moved tokens" needs, as in ABAP-FIX-004;
after `MULTIPLY` and `DIVIDE` the last item of the sequence is S, which ends
where B ended, so Z cannot end up behind a moved comment.

**Excluded, and why:**

* Chains whose colon does not directly follow the keyword (`ADD 10 TO: a,
  b.`), and chains with an element that fails conditions 3 to 5: condition
  2 and section "Chains".
* The other forms of `ADD` (`ADD n1 THEN n2 UNTIL nz GIVING m.`, `… TO m.`,
  `… ACCORDING TO sel GIVING m.`): condition 3, `THEN` follows the first
  operand. `ADD-CORRESPONDING` and its siblings: their first word differs.
* Operands that are not data objects (`ADD a + b TO c.`, `ADD get( ) TO c.`,
  `DIVIDE a BY get( ).`, `ADD a TO lt_tab[ 1 ]-x.`): condition 3. ABAP does
  not allow them in these statements.
* A pragma between the keyword and the end of the second operand
  (`ADD 1 ##NEEDED TO x.`): condition 3.
* A comment the edit cannot place: condition 5.
* Macro bodies: verbatim (F.5). Macro calls: their first word is not one of
  the four.

**Examples** (`abap_release = "7.54"` or later):

```abap
before: ADD 1 TO ls_struc-component.
after:  ls_struc-component += 1.

before: SUBTRACT lo_typedesc->length FROM lv_length.
after:  lv_length -= lo_typedesc->length.

before: MULTIPLY iv_value BY 2.
after:  iv_value *= 2.

before: DIVIDE lv_value BY zcl_c=>factor.
after:  lv_value /= zcl_c=>factor.

before: ADD 1 TO lv_date+4(2).
after:  lv_date+4(2) += 1.

before: SUBTRACT 255 FROM bytes_remain. " Solix has length 255
after:  bytes_remain -= 255. " Solix has length 255

before: ADD: retcode TO rc, 1 TO count.
after:  rc += retcode. count += 1.             (chains: E2)
```

Below 7.54, or without `abap_release`:

```abap
before: ADD 1 TO lv_date+4(2).
after:  lv_date+4(2) = lv_date+4(2) + 1.

before: MULTIPLY iv_value BY 2.
after:  iv_value = iv_value * 2.
```

Not rewritten:

```abap
ADD 10 TO: a, b.                     " a chain with the colon after TO
ADD n1 THEN n2 UNTIL nz GIVING m.    " another form of ADD
ADD a + b TO c.                      " not a data object
ADD 1 " one more
  TO x.                              " the period is glued: condition 5
ADD-CORRESPONDING a TO b.            " another statement
```

**Interaction.** ABAP-FIX-003 runs first, so `ADD: 1 TO x.` is rewritten in
the same pass. ABAP-FIX-006 runs only from 7.54, where this rule writes
`x += 1` itself, so it never sees this rule's long form.

**Differences from ABAP Cleaner 1.29.2** (default options, no release
restriction, rule run alone; origami with `abap_release = "7.58"`):

* `chain`: ABAP Cleaner splits every `ADD`, `SUBTRACT`, `MULTIPLY` and
  `DIVIDE` chain and rewrites each statement; origami only chains whose
  colon directly follows the keyword (section "Chains"). The corpus's seven
  (`ADD: retcode TO rc, 1 TO count.`, all in one generated table
  maintenance include) are of that form and the same in both. On the
  corpus: 0.
* `expression-operand`: ABAP Cleaner also rewrites operands that are
  expressions, calls or table expressions, which ABAP does not allow there
  (`ADD a + b TO c.` becomes `c += a + b.`); below 7.54 it changes their
  meaning (`MULTIPLY a BY b + c.` becomes `a = a * b + c.`). origami leaves
  them. Expected: 0.
* `comment`: ABAP Cleaner also rewrites the statements condition 5 leaves and
  moves the comment (`ADD 1 " c` / `TO x.` becomes `x += 1 " c` / `.`).
  Expected: 0.
* `pragma`: ABAP Cleaner rewrites `ADD 1 ##NEEDED TO x.` into `x += 1
  ##NEEDED.`; origami leaves it. Expected: 0.
* `offset-target`: ABAP Cleaner leaves a target whose length is not a
  number (`ADD 1 TO x+off(len).`); origami rewrites it. Expected: 0.
* `release-unset`: without `abap_release` origami writes the long form where
  ABAP Cleaner without a release restriction writes `+=`. The comparison
  sets the release, so expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies (`ADD &1 TO &2.`
  becomes `&2 += &1.`); origami never changes a verbatim region (F.5).
  Expected: 0.
* Same in both, as observed: `ADD` and `SUBTRACT` on the corpus (it has no
  `MULTIPLY` or `DIVIDE`), with literals (`'0.1'`, `-1`), `sy-subrc`, field
  symbols, components, `->`, `=>` and a numeric offset and length; targets
  named like keywords (`ADD 1 TO index.`, `MULTIPLY by BY 2.`); a comment or
  pragma after the last operand; several statements on one line; with the
  release restricted below 7.54, the long form.

### ABAP-FIX-006: Calculation assignment instead of `a = a + b`

ABAP Cleaner rule: `CALCULATION_ASSIGNMENT` ("Prefer calculation assignment
operators (+=, -= etc.)"). Options (`rules/syntax/CalculationAssignmentRule.java`
at tag `v1.29.2`, lines 82 to 84): `ConvertMinusToMultiplication`
("Convert 'a = - a' to 'a *= -1'", off), `AllowMinusBeforeMultOrDiv`
("Convert 'a = - a * b' and 'a = - a / b'", on) and `AllowVariableAtEnd`
("Convert 'a = b + a' and 'a = b * a'", on). origami rewrites only `a = a op R`, with the second
`a` directly after `=`: the two options that are on have no counterpart
(see "Why the conditions"). Neither ABAP Cleaner's rule nor origami writes
`&&=` (the rule knows `+`, `-`, `*` and `/` only, lines 144 to 147 and 166).

Minimum release: 7.54. The rule runs only when `abap_release` is set and at
least 7.54; listed in `rules` without that, it is reported as W102 (section
"Configuration"). Its output does not depend on the release.

**Pattern.** An anchor token E (the `=`) is rewritten when all of these
hold:

1. The statement contains no `COLON` and no `COMMA` token.
2. The tokens from the first token of the statement on form a data object A
   whose head is a name (section "Terms"). A pragma in front of A makes it
   not the first token.
3. E is the token directly after A, the `WORD` `=`, not glued.
4. The tokens directly after E are a copy C of A: as many tokens, each with
   the kind, the `glued` flag and, ignoring letter case, the text of the
   token of A at the same place, except that the first token of C is not
   glued.
5. The token directly after C is a `WORD` O, which is `+`, `-`, `*` or `/`,
   not glued.
6. The rest R, the tokens after O up to the period without the `PRAGMA`
   tokens at its end, is not empty, and its first token is not glued.
7. No token of R is the `WORD` `#`.
8. Read from the first token of R (section "Terms", "Depth"), no free
   `WORD` at depth 0 is a reserved word, except, after `+` and `-`, the
   words `*`, `/`, `DIV`, `MOD` and `**`, and, after `*` and `/`, the word
   `**`. Call these the operators condition 8 allows.
9. R is one of these:
   * an arithmetic expression: an operator condition 8 allows stands in R as
     a free `WORD` at depth 0;
   * one data object;
   * a plain `(`, then at least one token, then the `)` that closes it, the
     last token of R, where between the two brackets, read from the token
     after the `(`, a free `WORD` `+`, `-`, `*`, `/`, `DIV`, `MOD` or `**`
     stands at depth 0.
10. Of the last token of A, E and the last token of C, at most one has a
    trailing comment.

A followed by `=` puts the first token of the statement in name position
(section "Terms"): the statement is an assignment.

**After.** The edit names the range from E to O. Its sequence is one new
`WORD`, the text of O followed by `=`, not glued. E, the tokens of C and O
are removed. A and R lie outside the range: they stay as they are, and no
token moves.

```abap
a = a + R.          a += R.
a = a - R.          a -= R.
a = a * R.          a *= R.
a = a / R.          a /= R.
```

Comments (section "Comments of removed and moved tokens"): comments that
led E lead the new token; comments that led the first token of C or led O
lead the first token of R; comments that trailed E or the last token of C
trail the last token of A; comments that trailed O trail the new token. C
is a data object, so no comment stands inside it. No pragma is in the
range (conditions 3 to 5 ask for adjacent tokens); pragmas in R and after
it stay: `a = a + 1 ##NEEDED.` becomes `a += 1 ##NEEDED.`

**Why the conditions.** The keyword documentation, topic
`ABENCALCULATION_ASSIGNMENTS`: "As long as no constructor expressions using
the character `#` for type inference are used as `rhs`", `lhs += rhs`,
`-=`, `*=` and `/=` "have the same effect as" `lhs = lhs + ( rhs ).`, `lhs =
lhs - ( rhs ).` and so on, and "The calculation type is determined
accordingly." So `a = a op R` may become `a op= R` exactly when `a op R`
already means `a op ( R )`, R is no constructor expression with `#`, and A
and R may stand where the short form puts them. The conditions check this
from the tokens.

*Precedence.* Topic `ABENARITH_OPERATORS`: `+` and `-` have priority 1,
`*`, `/`, `DIV` and `MOD` priority 2, `**` priority 3. "Within a
parenthesis level, calculations with operators of higher priority are
performed before calculations with operators of lower priority. For
adjacent operators of the same priority, the calculation is performed in
the order specified": from left to right, `**` from right to left. So `a op
R` is `a op ( R )` when every operator of R at depth 0 binds more strongly
than op, which is condition 8: after `+` and `-` the operators of priority
2 and 3, after `*` and `/` only `**`.

| Long form | Is calculated as | Rewritten |
|---|---|---|
| `a = a + b * c.` | `a + ( b * c )` | `a += b * c.` |
| `a = a - b * c.` | `a - ( b * c )` | `a -= b * c.` |
| `a = a - b MOD c.` | `a - ( b MOD c )` | `a -= b MOD c.` |
| `a = a * b ** c ** d.` | `a * ( b ** ( c ** d ) )` | `a *= b ** c ** d.` |
| `a = a - b - c.` | `( a - b ) - c` | no |
| `a = a + b - c.` | `( a + b ) - c` | no |
| `a = a + b + c.` | `( a + b ) + c` | no |
| `a = a * b + c.` | `( a * b ) + c` | no |
| `a = a / b * c.` | `( a / b ) * c` | no |
| `a = a * b DIV c.` | `( a * b ) DIV c` | no |

`( a + b ) - c` and `a + ( b - c )` are equal in mathematics, not in ABAP.
Topic `ABENARITH_TYPE`: in the calculation types `i` and `int8` "each
interim result that is not an integer (after a division) is rounded
commercially" and "Each interim result must be in the value range of the
data type `i` or `int8`, otherwise the catchable exception
`CX_SY_ARITHMETIC_OVERFLOW` is raised"; in `p` and `decfloat34` interim
results are rounded, in `f` they carry the rounding errors of binary
floating point. With `a` of type `i` at 2,147,483,647 and `b` and `c` at 1,
`a = a + b - c.` raises the exception at `a + b`, while `a += b - c.` leaves
`a` as it is. Topic `ABENARITH_BRACKETS` shows the same for `*` and `/`:
`3 * 2 / 3` is 2, `3 * ( 2 / 3 )` is 3. Such statements stay, whatever the
calculation type.

A sign before an operand has priority 2 (topic `ABAPCOMPUTE_ARITH`: "a sign
has the same priority as a multiplication"), so `a = a + - b` is `a + ( - b
)`. Condition 8 still leaves it: a free `+` or `-` is a sign or an operator
depending on the token before it, and where the operators at depth 0 do not
decide a case, the rule takes the reading that rewrites less. For the same
reason a reserved word that stands as an operand (`len = len - offset.`,
with a variable `offset`) leaves the statement: the word may be a name, or
end the expression.

*The `#` exception.* Topic `ABENCALCULATION_ASSIGNMENTS`, "Caution": with a
constructor expression with `#` as `rhs`, "the type is not derived as in
the respective arithmetic expression but as in an assignment of `rhs` to
`lhs`"; its example computes 2 with `num *= COND #( … )` and 1 with `num =
num * COND #( … )`. Condition 7 excludes `#` anywhere in R, not only a
constructor expression that is all of R. The documentation does not say
whether `( COND #( … ) )` is one (ABAP Cleaner removes these brackets and
so writes the documented case), and inside an arithmetic expression `#` is
possible only "if the type can be determined from the constructor
expression itself" (topic `ABENARITH_TYPE`), which the tokens cannot
confirm for the short form. The `WORD` `#` stands only in constructor
expressions; in a literal, a string template or a pragma it is no `WORD`.

*What may stand as `rhs`.* Topic `ABENCALCULATION_ASSIGNMENTS`: "`rhs` is
a numeric expression position" for "numeric data objects", "numeric
constructor expressions", "numeric arithmetic expressions", "numeric table
expressions" and "numeric functions"; "Character-like expressions and bit
expressions cannot be specified." A numeric data object is a "Data object
that can be interpreted numerically if the content is appropriate. In
addition to data objects with numeric data types, byte-like and
character-like data objects can also be numeric" (topic
`ABENNUMERIC_DATA_OBJECT_GLOSRY`). In the long form the operands of `a op
R` are "general expression positions" (topic `ABAPCOMPUTE_ARITH`), where
"Arithmetic expressions, string expressions, and bit expressions cannot be
combined" either, and operands of the types `d`, `t`, `c`, `n`, `string`,
`x` and `xstring` are converted for the calculation (topic
`ABENARITH_TYPE`). Condition 9 keeps the forms of R that both positions
accept alike: an arithmetic expression, a data object, and an arithmetic
expression in brackets (topic `ABENARITH_BRACKETS`: "A full arithmetic
expression `arith_exp` can be placed in parentheses"). So the rewrite asks
nothing of R that the long form does not.

Condition 9 leaves R that is one operand of another kind: a functional
method call or method chaining, a built-in function, a table expression or
a constructor expression. As an operand of `a op R` its type may be any
type that converts; as `rhs` the documentation asks for a numeric one
(topic `ABENNUMERIC_EXPRESSION_POSITIONS`: "functional method calls and
method chainings whose return value has a numeric data type", which is an
integer, packed number or floating point type, topic
`ABENNUMERIC_DATA_TYPE_GLOSRY`). The tokens show no return type, nor do
they tell the built-in function `lines( … )` from a method of that name. It
also leaves one operand in brackets: ABAP Cleaner's source records
`iv_value *= ( -1 ).` as a syntax error, since the short form stands for
`iv_value = iv_value * ( ( -1 ) )` (`CalculationAssignmentRule.java`, lines
238 to 246).

*What may stand as `lhs`.* Topic `ABENCALCULATION_ASSIGNMENTS`: "`lhs` is a
result position" for "numeric variables" and "numeric writable
expressions". The long form takes a target of any type the result converts
to (topic `ABENEQUALS_ARITH_EXPR`), and the tokens do not show the type of
A. Whether "numeric" restricts `lhs` to the numeric types or means what the
glossary means by a numeric data object was not documented; the project
owner tested it (section "Verification"). On a system with release 7.54 or
later, on 2026-11-30, these four calculation assignments activate without
a syntax error:

```abap
DATA d TYPE d VALUE '20260101'.
DATA n TYPE n LENGTH 4 VALUE '0001'.
DATA c TYPE c LENGTH 4 VALUE '1'.
DATA s TYPE string VALUE `1`.
d += 1.
n += 1.
c += 1.
s += 1.
```

So the compiler accepts date, numeric text, character and string targets
in `+=`, and "numeric variable" is read as a variable that is a numeric
data object in the glossary's sense, not as a restriction to the numeric
types. For the numeric types (`i`, `int8`, `p`, `decfloat16`,
`decfloat34`, `f`) the documentation states it directly. Not tested:
targets of the types `t`, `x` and `xstring`, and the operators `-=`, `*=`
and `/=` on non-numeric targets. That they behave as `+=` does on `d`, `n`,
`c` and `string` is an inference: the four operators are one statement,
specified in one topic with one rule for their operands, and the glossary
names byte-like data objects as numeric as well. The equivalence of the
effect is the documentation's, for every target it accepts.

Condition 2 asks for a data object, which contains no call and no table
expression (section "Terms"); reading it twice in the long form has no side
effect, and the documented equivalent `lhs = lhs + ( rhs )` names `lhs`
twice as well. A target with a call or a table expression (`lo->get( )->x
= lo->get( )->x + 1.`, `lt_tab[ get( ) ]-x = lt_tab[ get( ) ]-x + 1.`) is
evaluated twice in the long form, and the documentation does not say how
often in the short form; such statements stay, as in ABAP Cleaner. A data
object may hold an offset and length (`lv_date+4(2)`, `lv_x+lv_off(lv_len)`)
and a dereference (`lr_ref->*`); their variables are read in both forms
after R has been calculated, since functional methods in an arithmetic
expression "are executed from left to right and from inside to outside
before the remainder of the expression is evaluated" (topic
`ABAPCOMPUTE_ARITH`). Condition 4 compares texts without regard to letter
case, as ABAP does for names: `A = a + 1.` qualifies.

*The statement.* Topic `ABENCALCULATION_ASSIGNMENTS`: "No inline
declarations are possible for `lhs`" (`DATA(a)` is no data object,
condition 2), and "Calculation assignments can currently only be specified
as standalone statements": conditions 2 and 3 find a standalone assignment
with `=`; `?=` is a down cast, not a calculation. Condition 1 leaves
chains, as in ABAP-FIX-004. The calculation assignments exist from release
7.54 (topic `ABENNEWS-754-ASSIGNMENTS`; ABAP Cleaner's
`getRequiredAbapRelease`, line 44, returns `ABAP.REQUIRED_RELEASE_754`).

`a = b + a` and `a = b * a` (ABAP Cleaner's `AllowVariableAtEnd`) stay, by
decision for this version: the rewrite needs `b + a` to equal `a + ( b )`,
which the documentation does not state. `a = - a * b` (ABAP Cleaner's
`AllowMinusBeforeMultOrDiv`) is `( -1 * a ) * b` by the sign rule above,
and `a *= - b` is `a * ( -1 * b )`, another order of calculation.

`&&=`: topic `ABENCALCULATION_ASSIGNMENT_STRING`: `lhs &&= rhs` "has the
same effect as" `lhs = lhs && rhs`, but `lhs` can be specified only "if
they are character-like", while `a = a && b` takes a target of any type the
string converts to (topic `ABENEQUALS_STRING_EXPR`: `number = 1 && 2.`
with `number` of type `i`). The tokens do not show the type, and the
owner's test covered `+=` only. It is not part of this rule.

Conditions 6 and 10 ask for what section "Comments of removed and moved
tokens" needs: the comments that trail E or C move to the last token of A,
which can carry one end-of-line comment, and those that lead C or O move in
front of the first token of R, which must not be glued.

**Excluded, and why:**

* A further addition or subtraction after `+` or `-`, or a sign
  (`a = a + b - c.`, `a = a - b - c.`, `a = a + - b.`), and an operator of
  priority 2 after `*` or `/` (`a = a * b / c.`): condition 8.
* `#` in R (`a = a + COND #( … ).`, `a = a + b * CONV #( c ).`): condition 7.
* R that is one call, built-in function, table expression or constructor
  expression (`a = a + lines( lt_tab ).`, `a = a + lo->get( ).`, `a = a +
  lt_tab[ 1 ].`, `a = a + CONV i( b ).`), or one operand in brackets (`a =
  a * ( -1 ).`, `a = a * ( ( b + c ) ).`): condition 9.
* A reserved word as an operand of R (`len = len - offset.`): condition 8.
* A target with a call or table expression, an inline declaration, `?=`:
  conditions 2 and 3. A pragma between the target and `=`, `=` and the
  copy, or the copy and the operator: conditions 3 to 5.
* `a = b + a.`, `a = b * a.`, `a = - a * b.`, `a = - a.`: condition 4.
* `a = a && b.`, bit expressions: condition 5.
* A comment the edit cannot place: condition 10 (`a " c1` / `= a " c2` /
  `+ 1.`).
* Chains: condition 1. Macro bodies: verbatim (F.5). Macro calls: the token
  after their first word is not `=`.

**Examples** (`abap_release = "7.54"` or later):

```abap
before: lv_length = lv_length - lo_typedesc->length.
after:  lv_length -= lo_typedesc->length.

before: <ls_line>-x = <ls_line>-x / zcl_c=>factor.
after:  <ls_line>-x /= zcl_c=>factor.

before: lv_date+4(2) = lv_date+4(2) - 1.
after:  lv_date+4(2) -= 1.

before: date_to = date_to - date_to+6(2).
after:  date_to -= date_to+6(2).

before: lv_count = lv_count + lines( lt_tab ) * 2.
after:  lv_count += lines( lt_tab ) * 2.

before: rv_time = rv_time - iv_days * lc_seconds_per_day.
after:  rv_time -= iv_days * lc_seconds_per_day.

before: lv_value = lv_value * lv_base ** 2.
after:  lv_value *= lv_base ** 2.

before: lv_offset = lv_offset + ( lv_len - 1 ).
after:  lv_offset += ( lv_len - 1 ).

before: lv_x = lv_x - -1.
after:  lv_x -= -1.

before: lv_total = lv_total + 1 ##NEEDED.
after:  lv_total += 1 ##NEEDED.

before: lv_sum = lv_sum " running total
          + lv_item.
after:  lv_sum " running total
          += lv_item.
```

In the last pair the comment trailed the copy of `lv_sum` and now trails
the target.

Not rewritten:

```abap
a = a + b - c.                       " ( a + b ) - c: condition 8
a = a * b / c.                       " ( a * b ) / c: condition 8
a = a + - b.                         " a sign: condition 8
a = a + COND #( WHEN b = 1 THEN 2 ELSE 3 ).
                                     " condition 7
a = a + lo->get( ).                  " one call: condition 9
a = a * ( -1 ).                      " one operand in brackets: condition 9
len = len - offset.                  " a reserved word: condition 8
a = b + a.                           " condition 4
lt_tab[ 1 ]-x = lt_tab[ 1 ]-x + 1.   " a table expression: condition 2
a = a && b.                          " condition 5
```

**Interaction.** The rules run in the order of their IDs. ABAP-FIX-004
runs first: a `MOVE` it rewrites becomes `D = S` with the source of `MOVE`,
which ABAP does not allow to be an arithmetic expression (topic
`ABAPMOVE_OBS`, see ABAP-FIX-004), so on code that compiles it writes no
long form for this rule; a `MOVE a + 1 TO a.` would become `a = a + 1.` and
then `a += 1.` in the same pass. ABAP-FIX-005 writes `D += S` itself from
7.54; below 7.54 or without `abap_release` it writes `D = D + S`, and this
rule does not run there, so the long form stays. ABAP-FIX-008 removes an
`EXPORTING` in a call inside R independently. The output, `a op= R`, does
not match condition 3, so the rule is idempotent.

**Differences from ABAP Cleaner 1.29.2** (default options, no release
restriction, rule run alone; origami with `abap_release = "7.58"`):

* `additive-rest`: after `+`, ABAP Cleaner also rewrites R with a free `+`
  or `-` at depth 0 (`a = a + b - c.` becomes `a += b - c.`, `a = a + b +
  c.` becomes `a += b + c.`); origami leaves it (condition 8). Expected: 11
  (for example `li_commentary_rows = li_commentary_rows + i_top - 1.`,
  abap2xlsx, `zcl_excel_ole`).
* `single-operand`: ABAP Cleaner rewrites R that is one call, built-in
  function, table expression or constructor expression without `#`
  (`a = a + lines( lt_tab ).` becomes `a += lines( lt_tab ).`); origami
  leaves it (condition 9). Expected: 8 (`lines( … )` 4, `strlen( … )` 2,
  method calls 2, among them `lastchanged_date = lastchanged_date +
  go_ran_travel_change_date->get_next( ).`).
* `bracket-operand`: ABAP Cleaner removes brackets around one operand and
  rewrites (`a = a * ( -1 ).` becomes `a *= -1.`, `a = a * ( ( b + c ) ).`
  becomes `a *= ( b + c ).`); origami leaves it (condition 9). Expected: 1.
* `operand-at-end`: ABAP Cleaner rewrites `a = b + a.` and `a = b * a.` into
  `a += b.` and `a *= b.` (option `AllowVariableAtEnd`); origami leaves them.
  Expected: 2 (`next_retry = 60 * next_retry.`, `lv_length = lv_offset +
  lv_length.`).
* `reserved-name`: ABAP Cleaner rewrites `len = len - offset.`; origami
  leaves it (condition 8). Expected: 1.
* `higher-priority`: origami rewrites R after `-`, `*` or `/` with an
  operator of higher priority at depth 0 (`a = a - b * c.`, `a = a - b MOD
  c.`, `a = a * b ** c.`); ABAP Cleaner takes a single operand only after
  these three. Expected: 1 (`rv_time = rv_time - iv_days *
  lc_seconds_per_day.`, abapGit, `zcl_abapgit_git_time`).
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 1 (ABAP-SDK-for-Azure,
  `zcl_adf_service`, macro `decode_key`).
* `hash-constructor`: ABAP Cleaner rewrites R with `#` (`a = a + COND #( …
  ).`, and `a = a + ( COND #( … ) ).` into `a += COND #( … ).`); origami
  leaves it (condition 7). Expected: 0.
* `sign-first`: ABAP Cleaner rewrites `a = - a * b.` into `a *= - b.` and
  `a = - a / b.` into `a /= - b.` (option `AllowMinusBeforeMultOrDiv`);
  origami leaves them. Expected: 0.
* `comment`: ABAP Cleaner leaves a statement with a comment between the
  target and R (`a = a " c` / `+ 1.`); origami rewrites it (condition 10).
  Expected: 0.
* `pragma`: ABAP Cleaner leaves `a = a + 1 ##NEEDED.`; origami rewrites it.
  Expected: 0.
* `offset-target`: ABAP Cleaner leaves a target whose offset or length is
  not a number (`x+off(len) = x+off(len) + 1.`, `x(*) = x(*) + 1.`); origami
  rewrites it. Expected: 0.
* `realign`: ABAP Cleaner re-indents the lines of R; that is layout.
* Same in both, as observed: 569 of the 593 statements ABAP Cleaner changes
  on the corpus; all four operators; targets with components, `->`, `=>`,
  `->*`, field symbols, `sy-index` and a numeric offset and length; date
  targets (`date_to = date_to - date_to+6(2).` with `date_to TYPE datum`,
  abap2xlsx-demos); targets in another letter case (`A = a + 1.`) and
  named like keywords (`group = group + 1.`); R as a literal (`-1`,
  `'1.609344'`, `` `1` ``, a text symbol), a component, an offset and length
  (`iv_xstring+lv_index(1)`), `*`, `/`, `DIV`, `MOD` and `**` after `+`,
  brackets with an arithmetic expression (`a = a - ( b - c ).`); several
  statements on one line. Left by both: `a = a - b - c.`, `a = a * b + c.`,
  `a = a * b / c.`, signs after the operator (`a = a + - b.`), calls and
  table expressions in the target, inline declarations, `a = a && b.`,
  `a = - a.` (option `ConvertMinusToMultiplication`, off).

On the corpus origami rewrites 570 statements in 157 of the 1,920 files:
the 569 it shares with ABAP Cleaner and the one of `higher-priority`. The
one file ABAP Cleaner changes and origami does not is abap-cheat-sheets,
`zbp_demo_abap_rap_ro_m_as` (three `lines( … )`).

### ABAP-FIX-007: No brackets around a whole logical expression

ABAP Cleaner rule: `NEEDLESS_PARENTHESES` ("Remove needless parentheses").
Options: `RemoveAroundAll` (around the entire logical expression, on),
`RemoveAroundRelExpr`, `RemoveOrParenthesisAnd` and `RemoveAroundSameOp`
(all off). origami does what the defaults do: it removes only a pair of
brackets around a whole logical expression. Minimum release: none; the
output does not depend on the release.

**Pattern.** An anchor token L (the `(`) is rewritten when all of these hold:

1. L is a plain `(` and the first token of a logical region R (section
   "Logical regions").
2. The opener of R is not a free `WHERE` whose innermost enclosing bracket
   is nested (`FOR … WHERE ( … )`, `FILTER #( … WHERE … )`, subqueries).
3. M, the `)` that closes L, is the last token of R, or is followed in R by
   nothing but `PRAGMA` tokens.
4. The content C, the tokens between L and M, is not one data object, and
   is not enclosed as a whole by one pair of plain brackets (its first token
   a plain `(` that its last token closes).
5. The token after L and M itself are not glued. The token after M is not
   glued, or is a period or a comma.
6. If L has a trailing comment, the token before L has none. If M has a
   trailing comment, the last token of C has none. If the token after M is
   glued, M has no leading comment and the last token of C no trailing
   comment.

**After.** Two edits, each with a range of one token and an empty sequence:
one names L (anchor L), one names M (anchor M; its check finds the L that M
closes and checks the pattern there). No other token changes, `glued` flags
included. Comments: those that led L lead the first token of C, those that
trailed L trail the token before L; those that led M lead the token after
M, those that trailed M trail the last token of C.

Two edits, not one: an edit naming the range from L to M, with C kept,
would overlap the edits of a candidate inside C (`IF ( a = xsdbool( ( b < c
) ) ).`), and the ranges of one step may not overlap. The two edits of a
pair never touch, since C is not empty, and the edits of different pairs
never touch either: L follows its region's opener (a word, or the `(` of
`xsdbool( … )`) and M is followed by the token that ends its region, and no
edit of this rule names either. Removing both brackets of a pair keeps the
brackets of the statement balanced (section "Edits"); a failure discards
the statement, and with it both edits.

**Why the conditions.** The keyword documentation, topic
`ABENLOGEXP_BRACKET`: "A complete logical expression `log_exp` can be
placed in parentheses in order to define the priority of processing", and
"A logical expression in parentheses is itself a logical expression".
Brackets around the whole expression of a region therefore set no
priority: without them the expression has the same operands, operators and
binding, in ABAP and in ABAP SQL (topic `ABENABAP_STATEMENTS` gives `DELETE
itab WHERE ( col1 = op1 AND ( col2 > op2 OR col3 < op3 ) )` as an example of
such brackets). A region is a whole logical expression only up to its end
(section "Logical regions"); a reserved word used as a name can end it
early, and then M is not its last token and nothing happens.

Condition 2: topic `ABENFOR_COND`: in `FOR … IN itab`, "a statically
specified logical expression `log_exp` in the `WHERE` condition must always
be placed in parentheses"; ABAP Cleaner leaves the other nested `WHERE`s
too. Condition 4: a dynamic condition is a data object in brackets (topic
`ABENWHERE_LOGEXP_DYNAMIC`: "a parenthesized data object `cond_syntax`";
`LOOP AT … WHERE (cond_syntax)`); without them it would be read as a static
one. No logical expression is a single data object: "The smallest unit of a
logical expression that can be placed in parentheses is a relational
expression" (`ABENLOGEXP_BRACKET`), and a single functional method call
counts as one (`ABAPCALL_METHOD_FUNCTIONAL`: it "can be used as a predicative
method call and as a relational expression"), so `IF ( lo->is_valid( ) ).`
is rewritten. `( ( a = b ) )` stays as ABAP Cleaner leaves it, which also
keeps the rule idempotent with one pair per pass. Condition 5: logical
brackets are written with blanks inside, and a token glued to M would be
glued to C after the edit. Condition 6 asks for what section "Comments of
removed and moved tokens" needs: the token after M keeps its `glued` flag
and must not end up behind a comment.

**Excluded, and why:**

* Brackets that do not enclose the whole region (`IF ( a = b ) AND ( c = d ).`,
  `IF a = b AND ( c = d OR e = f ).`, `IF ( a + b ) = c.`): condition 3. Inner
  brackets are ABAP Cleaner's other options, all off.
* `NOT ( … )`: the region starts with `NOT`, condition 1.
* `FOR … WHERE ( … )` and other `WHERE`s in nested brackets: condition 2.
* Dynamic conditions (`WHERE (lv_cond)`, `WHERE ( lv_cond )`): condition 4.
* Double brackets (`IF ( ( a = b ) ).`): condition 4.
* A comment the edits cannot place (`IF ( a = b " c` / `).`): condition 6.
* Chains: the region of `CHECK: ( a = b ).` starts with the colon, condition
  1; ABAP-FIX-003 removes the colon first.
* Statements out of scope, macro calls among them, and macro bodies
  (section "Logical regions"; F.5).

**Examples.**

```abap
before: IF ( sy-subrc <> 0 ).
after:  IF sy-subrc <> 0.

before: ELSEIF ( a = b AND c = d ).
after:  ELSEIF a = b AND c = d.

before: IF ( response IS NOT INITIAL AND ( status = 200 OR status = 201 ) ).
after:  IF response IS NOT INITIAL AND ( status = 200 OR status = 201 ).

before: IF ( lo_obj->is_valid( ) ).
after:  IF lo_obj->is_valid( ).

before: DELETE result WHERE ( status GE 200 AND status LT 300 ).
after:  DELETE result WHERE status GE 200 AND status LT 300.

before: LOOP AT itab INTO wa WHERE ( a = 1 ) GROUP BY wa-b INTO DATA(group).
after:  LOOP AT itab INTO wa WHERE a = 1 GROUP BY wa-b INTO DATA(group).

before: SELECT id FROM t WHERE ( id >= 1 AND id <= 4 ) INTO TABLE @it.
after:  SELECT id FROM t WHERE id >= 1 AND id <= 4 INTO TABLE @it.

before: x = COND #( WHEN ( a = b ) THEN 1 ELSE 2 ).
after:  x = COND #( WHEN a = b THEN 1 ELSE 2 ).

before: x = xsdbool( ( a < b ) ).
after:  x = xsdbool( a < b ).

before: IF ( a = xsdbool( ( b < c ) ) ).
after:  IF a = xsdbool( b < c ).

before: IF ( " still needed?
             a = b ).
after:  IF " still needed?
           a = b.
```

The second last pair is four edits in one step.

Not rewritten:

```abap
IF ( a = b ) AND ( c = d ).          " not the whole region
IF NOT ( a = b ).                    " the region starts with NOT
IF ( ( a = b ) ).                    " double brackets
LOOP AT itab INTO wa WHERE (lv_cond).
                                     " dynamic condition
x = VALUE #( FOR w IN itab WHERE ( a = 1 ) ( w ) ).
                                     " required brackets
IF ( a = b " still needed?
   ).                                " the period is glued: condition 6
```

**Interaction.** ABAP-FIX-001 and ABAP-FIX-002 run first and work inside the
brackets as well: `IF ( NOT a IS INITIAL ).` becomes `IF ( a IS NOT INITIAL
).` and then `IF a IS NOT INITIAL.` in one pass. ABAP-FIX-003 removes the
colon of `CHECK: ( a = b ).` before this rule runs.

**Differences from ABAP Cleaner 1.29.2:**

* `bool-eq`: ABAP Cleaner keeps the brackets in `xsdbool( ( a = b ) )` and
  `boolc( ( a = b ) )` when the content has a comparison with `=` (it removes
  them around `a < b` or `a EQ b`); origami removes them, since `=` in these
  brackets is a comparison (see ABAP-FIX-001, `bool-eq`). Expected: 0.
* `not-logical`: ABAP Cleaner leaves brackets around a whole region it does
  not read as a logical expression: an operand of `SWITCH … WHEN ( b + c )`,
  `WHILE ( a = b ) VARY …` (obsolete), `IF ( EXISTS ( … ) )`, which is not
  ABAP. origami removes them. Expected: 0.
* `nested`: outside ABAP SQL, ABAP Cleaner does not look for a logical
  expression inside one it has read: `IF ( a = xsdbool( ( b < c ) ) ).`
  becomes `IF a = xsdbool( ( b < c ) ).` there, and `IF a = xsdbool( ( b <
  c ) ).` stays. origami removes the inner pair as well. Expected: 0 (a
  search of the corpus finds no such statement).
* `comment`: ABAP Cleaner also rewrites the statements condition 6 leaves
  (`IF ( a = b " c` / `).` becomes `IF a = b " c` / `.`). Expected: 0.
* `realign`: ABAP Cleaner re-aligns the expression; that is layout, which
  `format` does afterwards.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both, as observed: `IF`, `ELSEIF`, `WHILE`, `CHECK`, `ASSERT`,
  `ASSERT … CONDITION`, `WAIT UNTIL … UP TO`, `LOOP … WHERE` (also before
  `GROUP BY`), `DELETE` and `MODIFY … WHERE`, ABAP SQL `WHERE`, `ON`,
  `HAVING`, `CASE WHEN`, `UPDATE … WHERE`, `DELETE FROM … WHERE`, `COND …
  WHEN` (also after `LET`), `FOR … UNTIL` and `FOR … WHILE`; content with
  `NOT`, `IN`, `BETWEEN`, `CP`, inner brackets and predicative method calls;
  a pragma after the brackets; a comment after the `(`. Left by both: inner
  brackets, `NOT ( … )`, `FOR … WHERE ( … )`, subqueries, dynamic
  conditions, double brackets, chains, `SWITCH … WHEN ( 1 )`.

### ABAP-FIX-008: No `EXPORTING` in a call that only passes inputs

ABAP Cleaner rule: `EXPORTING_KEYWORD` ("Omit optional EXPORTING"). No
option. Minimum release: none; the output does not depend on the release.

**Pattern.** An anchor token E is rewritten when all of these hold:

1. The statement is in scope: its first token is in name position, or in
   keyword position with one of the words of section "Logical regions" or
   `CASE`, `MESSAGE`, `WRITE`.
2. E is a free `WORD` `EXPORTING`, not glued.
3. The token before E is a `(`, call it B, glued to a `WORD` H, and the
   previous neighbour of H (pragmas skipped) is not a free `WORD` `NEW`,
   `VALUE`, `CONV`,
   `CORRESPONDING`, `CAST`, `REF`, `EXACT`, `REDUCE`, `FILTER`, `COND` or
   `SWITCH`.
4. The token after E is a `WORD` that is not glued, and the token after
   that is the free `WORD` `=`.
5. The tokens between B and the `)` that closes it, the tokens inside
   nested brackets skipped, contain no free `WORD` `IMPORTING`, `CHANGING`,
   `RECEIVING` or `EXCEPTIONS` and no other free `EXPORTING`, whatever
   follows it: a parameter named `exporting` (`m( EXPORTING exporting = 1 )`)
   makes the condition fail too.
6. If E has a trailing comment, B has none.

**After.** The edit names E alone; its sequence is empty. No other token
changes; the token after E stays not glued. Comments: those that led E lead
the token after it, those that trailed E trail B. Two edits of this rule in
one statement never touch: a parameter name and `=` stand after each `E`.

**Why the conditions.** The keyword documentation, topic
`ABAPCALL_METHOD_STATIC_SHORT`: `meth( p1 = a1 p2 = a2 ... )` "is the short
form of `meth( EXPORTING p1 = a1 p2 = a2 ... )`", the form "for methods
where only the input parameters are supplied with actual parameters".
Topic `ABAPCALL_METHOD_FUNCTIONAL`: in functional calls "the semantics of
the syntax used in parameter passing are the same as in standalone method
calls". Topic `ABAPCALL_METHOD_PARAMETERS`: "The addition `EXPORTING` can
also be omitted in the short form of the static method call", and "The
order of the additions is fixed": without `EXPORTING` the parameters are
input parameters only when no other addition follows (condition 5). Topic
`ABAPCALL_METHOD_STATIC`: `CALL METHOD meth( … )` prefixes the standalone
call with `CALL METHOD` and has the same parameter list in brackets.

Condition 3 identifies a call bracket: glued to the method name, with a
blank after it (condition 2), unlike an offset `x+2(3)`. After a
constructor operator the bracket is no method call: topic
`ABENNEW_CONSTRUCTOR_PARAMS_CLASS` gives `NEW class|#( [let_exp] p1 = a1 p2
= a2 ... )` without `EXPORTING`, abaplint does not parse `NEW cl_x(
EXPORTING a = 1 )`, and ABAP Cleaner leaves it. A call on a new instance (`x = NEW cl_x( )->m( EXPORTING … ).`) is
rewritten: there H is `m`. As a statement of its own, `NEW cl_x( )->m(
EXPORTING … ).` starts with `NEW` in keyword position and is out of scope
(condition 1), as is a statement that starts with a pragma. Condition
4 proves E is the keyword: in `m( exporting = 1 )` the word is a
parameter, followed by `=`. A parameter named `importing` or `exporting`
makes condition 5 fail; such a call stays. Condition 1 leaves macro calls, whose arguments are
text for the macro body: removing a word would shift the placeholders `&1`,
`&2`, ….

Nested calls are separate: each bracket is checked on its own level, so in
`a( EXPORTING p = b( IMPORTING q = r ) )` the outer `EXPORTING` goes and the
inner call stays as it is.

**Excluded, and why:**

* `EXPORTING` next to another addition (`m( EXPORTING a = 1 IMPORTING b = c
  )`, also `CHANGING`, `RECEIVING`, `EXCEPTIONS`): condition 5.
* `EXPORTING` without brackets, where it is required: `CALL METHOD o->m
  EXPORTING …`, `CALL FUNCTION`, `CREATE OBJECT`, `RAISE EXCEPTION TYPE …
  EXPORTING`, `RAISE EVENT`, `CALL BADI`: condition 3.
* Constructor expressions (`NEW cl_x( EXPORTING … )`, `RAISE EXCEPTION NEW
  cx_x( EXPORTING … )`): condition 3.
* `EXPORTING` glued to the bracket (`m(EXPORTING a = 1 )`): condition 2.
* A pragma directly before or after `EXPORTING`: conditions 3 and 4.
* A trailing comment on `EXPORTING` when the bracket has one too:
  condition 6.
* Macro calls and keyword statements not in the list: condition 1. Macro
  bodies: verbatim (F.5).

**Examples.**

```abap
before: lo_obj->m( EXPORTING a = 1 ).
after:  lo_obj->m( a = 1 ).

before: x = get( EXPORTING a = get( EXPORTING b = 1 ) ).
after:  x = get( a = get( b = 1 ) ).

before: CALL METHOD lo_obj->m( EXPORTING a = 1 ).
after:  CALL METHOD lo_obj->m( a = 1 ).

before: lo_obj->m( EXPORTING a = n( IMPORTING b = c ) ).
after:  lo_obj->m( a = n( IMPORTING b = c ) ).

before: lo_obj->m(
          EXPORTING
            iv_a = 1
            iv_b = 2 ).
after:  lo_obj->m(
            iv_a = 1
            iv_b = 2 ).
```

The line breaks of the last pair are for `format` to settle.

Not rewritten:

```abap
lo_obj->m( EXPORTING a = 1 IMPORTING b = c ).
CALL METHOD lo_obj->m EXPORTING a = 1.
lo_obj = NEW cl_x( EXPORTING a = 1 ).
lo_obj->m( ##PRAGMA EXPORTING a = 1 ).
lo_obj->m( EXPORTING importing = 1 ).
lo_obj->m( EXPORTING exporting = 1 ).
my_macro lo_obj->m( EXPORTING a = 1 ).
```

**Interaction.** None with the other rules: no other rule adds, removes or
moves `EXPORTING`, a bracket of a call or a parameter name.

**Differences from ABAP Cleaner 1.29.2:**

* `pragma`: ABAP Cleaner removes `EXPORTING` next to a pragma (`m( ##PRAGMA
  EXPORTING a = 1 )`, `m( EXPORTING ##PRAGMA a = 1 )`); origami leaves it.
  Expected: 0.
* `out-of-scope`: ABAP Cleaner rewrites every statement it parses; origami
  only the statements of condition 1. Expected: 0; the 75 statements ABAP
  Cleaner rewrites on the corpus are method calls, `CALL METHOD` and one
  inline declaration.
* `realign`: ABAP Cleaner moves the parameters to the left; that is layout.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0 (the corpus's macro bodies
  have `EXPORTING` only next to `IMPORTING` or `CHANGING`).
* Same in both, as observed: functional and standalone calls, static (`=>`)
  and instance (`->`) calls, chained calls (`m( )->n( … )`), nested calls,
  `CALL METHOD` with brackets, calls in `IF`, `CASE`, `MESSAGE`, `WRITE` and
  assignments, a parameter named `exporting`, a comment after `EXPORTING` or
  before it, chains. Left by both: other additions in the same bracket,
  `EXPORTING` without brackets, `NEW`, `EXPORTING` glued to the bracket,
  macro calls, a parameter named `importing`.

### ABAP-FIX-009: No `!` before parameter names that cannot be ABAP words

ABAP Cleaner rule: `ESCAPE_CHAR_FOR_PARAMS` ("Standardize escaping of
!parameters"). Option `UseEscapeCharForParams`: "always", "keep as is",
"only if parameter name is an ABAP word" (default), "only to avoid syntax
errors". The default removes `!` from parameter names that are not ABAP
words and adds it to names that are. origami does the removal, for names
that contain an underscore, and adds nothing (see "Why the conditions").
Minimum release: none; the output does not depend on the release.

**Pattern.** A token W is a candidate when all of these hold:

1. The lead word of the statement (section ABAP-FIX-003, "Structure
   level") is `METHODS` or `CLASS-METHODS`.
2. W is a `WORD` whose text starts with `!`. The rest of the text, N,
   contains an underscore `_` and is not `TABLE_LINE` or `CLASS_CONSTRUCTOR`
   (in any letter case).
3. Either W's next neighbour is a free `WORD` `TYPE` or `LIKE`, or W stands
   in the parameter list of an event handler: in W's chain element (the
   tokens after the last `COLON` or `COMMA` in front of W, or from the start
   of the statement) stand the free words `FOR` and `EVENT` as adjacent tokens
   (no pragma between them), and later a free `IMPORTING`, and between the
   last free `IMPORTING` in front of W and W stand only `WORD` and `PRAGMA`
   tokens.

Candidates that follow each other directly (`IMPORTING !e_row !e_column`)
form a run; a candidate alone is a run of one. A run is rewritten, with its
first candidate as the anchor, when, if it has two or more candidates, no
comment is attached to its candidates except comments that lead the first
and comments that trail the last.

**After.** The edit names the run. Its sequence has one new `WORD` per
candidate, in the same order, each with the text N of its candidate and the
candidate's `glued` flag. Comments that led the first candidate lead the
first new token, comments that trailed the last trail the last new token
(section "Comments of removed and moved tokens"); with a run of one, the
token keeps its comments as with ABAP-FIX-001.

A run is one edit because the ranges of one step may not touch (section
"Edits"). The comments of a candidate inside a run would end on another
token, so such a run stays as written.

**Why the conditions.** The keyword documentation, topic
`ABENNAMES_ESCAPING`: "The character `!` can be written directly before a
name `operand` of a single operand in order to distinguish it from an ABAP
word with the same notation in a statement", and "The escape character
itself is not part of a name and is ignored when the statement is
executed." A name that is no ABAP word needs no escape: without the `!` it
is read as the same name. Topic `ABENABAP_STATEMENTS`: "ABAP words are taken
from the English language"; "In addition to letters, ABAP words can also
contain hyphens (`-`) to form multiword expressions." A name with an
underscore is therefore no ABAP word. ABAP Cleaner 1.29.2 agrees: none of
the 1,072 keywords it reads from the ABAP grammar it ships (release 7.58)
contains an underscore (47 contain a digit, such as `DECFLOAT16` and `PF01`,
which the documentation's description does not mention). Of the 36 built-in
names it treats as ABAP words as well (`sy`, `me`, `string`, …), only
`TABLE_LINE` and `CLASS_CONSTRUCTOR` have one; condition 2 leaves those two,
as ABAP Cleaner does. So the removal is correct wherever W stands; condition
3 limits it to the places where ABAP Cleaner changes the escape: in front of
`TYPE` or `LIKE` (pragmas between them do not matter) and in the parameter
list of `FOR EVENT … IMPORTING`.

The other half of ABAP Cleaner's default, adding `!` to names that are ABAP
words (`text`, `value`, `out`), and the removal from names without an
underscore (`!textid`, `!sender`) both need the list of all ABAP words,
which grows with the releases ("ABAP words are not reserved names", topic
`ABENABAP_STATEMENTS`, and new language elements bring new ones). This rule
takes on no such list; the lists of ABAP-FIX-038 and 039 are fixed by a tag of
ABAP Cleaner, and their output does not depend on the release. Adding is
also harder to place: an unescaped parameter name can itself be a word such
as `type`, so finding the names needs a parser of the signature.

**Excluded, and why:**

* Names without an underscore (`!textid`, `!sender`, `!text`): condition 2.
* `!` inside `VALUE( … )` and `REFERENCE( … )`, before a method name, a type
  name, an exception class, or a parameter of a RAP handler method
  (`IMPORTING !keys FOR …`): condition 3; ABAP Cleaner leaves them too.
* Other statements: `EVENTS`, `CLASS-EVENTS`, `FORM`, `DATA` (condition 1).
  The interface of a function module is not in its source as tokens.
* A run with a comment between its candidates.
* Adding `!`: see above.

**Examples.**

```abap
before: METHODS m IMPORTING !iv_a TYPE i !iv_b LIKE iv_a OPTIONAL !text TYPE string.
after:  METHODS m IMPORTING iv_a TYPE i iv_b LIKE iv_a OPTIONAL !text TYPE string.

before: METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING !e_row !e_column !sender.
after:  METHODS on_changed FOR EVENT changed OF lcl_x IMPORTING e_row e_column !sender.

before: METHODS: a IMPORTING !iv_a TYPE i, b IMPORTING !iv_b TYPE i.
after:  METHODS: a IMPORTING iv_a TYPE i, b IMPORTING iv_b TYPE i.

before: CLASS-METHODS m IMPORTING !iv_a ##NEEDED TYPE i.
after:  CLASS-METHODS m IMPORTING iv_a ##NEEDED TYPE i.
```

In the second pair `!e_row !e_column` is one edit with a run of two.

Not rewritten:

```abap
METHODS m EXPORTING VALUE(!ev_c) TYPE i.            " inside VALUE( … )
METHODS m IMPORTING !table_line TYPE i.             " condition 2
METHODS !m_x IMPORTING iv_a TYPE i.                 " a method name
EVENTS e EXPORTING VALUE(!ev_p) TYPE i.             " not METHODS
METHODS m FOR MODIFY IMPORTING !it_entities FOR CREATE travel.
                                                    " no TYPE: condition 3
```

**Interaction.** None: no other rule changes a `!` or a `METHODS` statement
except ABAP-FIX-003, whose colon does not matter here.

**Differences from ABAP Cleaner 1.29.2:**

* `add-escape`: ABAP Cleaner adds `!` to parameter names that are ABAP words;
  origami does not. On the corpus 571 statements (1,779 names; most often
  `out` 510, `text` 509, `value` 131, `name` 98). A statement where ABAP
  Cleaner also removes a `!` that origami leaves counts here.
* `plain-name`: ABAP Cleaner removes `!` from names without an underscore that
  are not in its word list (`!textid`, `!travel`, `!sender`); origami leaves
  them. On the corpus 49 statements.
* `comment`: ABAP Cleaner also rewrites a run with a comment between its
  candidates. Expected: 0.
* `realign`: ABAP Cleaner re-aligns the signature; that is layout.
* Same in both: 2,059 of the 2,679 statements ABAP Cleaner changes on the
  corpus; `!` in front of `TYPE`, `LIKE` (also with a pragma between) and in
  `FOR EVENT … IMPORTING` lists, in `METHODS` and `CLASS-METHODS`, in class
  and interface definitions and in chains. Left by both: `VALUE(!…)`,
  `REFERENCE(!…)`, method and type names, `EVENTS`, RAP handler parameters,
  `!table_line`, `!class_constructor`.

### ABAP-FIX-010: `NEW` instead of `CREATE OBJECT`

ABAP Cleaner rule: `CREATE_OBJECT` ("Replace CREATE OBJECT with NEW
constructor"). Its one option, `ProcessChains` ("Unchain CREATE OBJECT:
chains", on by default), has no counterpart, as in ABAP-FIX-004. Minimum
release: 7.40, the release of the instance operator `NEW` (topic
`ABENNEWS-740-EXPRESSIONS`; ABAP Cleaner: `REQUIRED_RELEASE_740`,
`CreateObjectRule.java`, line 46). The output does not depend on the
release beyond that.

The rule is much smaller than ABAP Cleaner's: it rewrites only a target
that is a local variable which nothing but the statement itself can read
(conditions 6 to 9). On the corpus that is 800 of the 1,847 statements
ABAP Cleaner changes; "Why the conditions" says why the others cannot be
proven from the tokens.

**Pattern.** An anchor token C (the `CREATE`) is rewritten when all of these
hold:

1. C is the first token of its statement, the `WORD` `CREATE` in keyword
   position, and the second token is the free `WORD` `OBJECT`.
2. The statement contains no `COLON` and no `COMMA` token.
3. The third token O, the target, is a name (section "Terms", "Data
   object") that is not glued, does not start with `<` and contains no `-`
   and no `+`, and the token after O is the period or not glued.
4. After O follow, in this order and with nothing else between them:
   optionally the free `WORD` `TYPE` and a `WORD` K, the class, whose next
   token is the period or not glued; optionally the free `WORD`
   `EXPORTING`, call it E, and the parameter list P; the tail (section
   "Terms") and the period. P is the token sequence from the token after E
   up to, not including, the tail. It is not empty, its first token is a
   `WORD`, its second the free `WORD` `=`, and at depth 0 (nested brackets
   skipped) it contains no free `WORD` `EXCEPTIONS`.
5. None of C, `OBJECT`, K and E has a trailing comment.
6. The statement lies in a procedure, and O is a local variable for it
   (section "Terms").
7. The statement lies in no loop and in no block opened by `TRY`: no
   block that encloses it is one of these, at any nesting depth.
8. No `WORD` of the statement after O, and no `WORD` of the statements
   between the procedure's opener and the statement except the first token
   of the chain element that declares O, names O's variable name (section
   "Terms", "Names"). No verbatim token of the file contains O's text as a
   word: bounded on both sides by the start or end of the token or by a
   character that is not a letter, a digit or `_` (any letter case).
9. No statement of the procedure in front of the statement has the lead
   word `ASSIGN` and contains a `(` that is not glued to the token before it
   (a dynamic name: `ASSIGN (lv_name) TO <fs>`).

**After.** The edit names the range from C to the last token of P; without
P, to K; without K, to O. Its sequence is, in this order:

1. O, kept, with C's `glued` flag;
2. a new `WORD` `=`, not glued;
3. a new `WORD` `NEW`, not glued;
4. K, kept, not glued; without `TYPE`, a new `WORD` `#`, not glued;
5. a new `(`, glued;
6. the tokens of P, kept, the first not glued, the others with their own
   flags;
7. a new `)`, not glued.

C, `OBJECT`, `TYPE` and E are removed. The tail and the period stay.

```abap
CREATE OBJECT o.                          o = NEW #( ).
CREATE OBJECT o TYPE K.                   o = NEW K( ).
CREATE OBJECT o EXPORTING P.              o = NEW #( P ).
CREATE OBJECT o TYPE K EXPORTING P.       o = NEW K( P ).
```

Comments (section "Comments of removed and moved tokens"): those that led C
or `OBJECT` lead O, those that led `TYPE` lead K, those that led E lead the
first token of P, those that trailed `TYPE` trail O. O keeps its own: an
end-of-line comment after the target stays in front of `=` (`lo " c` /
`= NEW #( … )`, as ABAP Cleaner places it). The tail stays behind the new
`)`: `CREATE OBJECT lo EXPORTING a = 1 ##NEEDED.` becomes `lo = NEW #( a = 1
) ##NEEDED.` A pragma between C and P makes condition 4 fail.

**Why the conditions.** The keyword documentation states the equivalence
for a statically known class. Topic `ABAPCREATE_OBJECT_EXPLICIT`: "When a
class is used, the instance operator `NEW` acts like the statement `CREATE
OBJECT oref TYPE class`". Topic `ABAPCREATE_OBJECT_IMPLICIT`, for the form
without `TYPE`: "If the character `#` is used in an operand position with
the operand type of a class reference variable, the instance operator `NEW`
works like the statement `CREATE DATA dref`" (the topic is about `CREATE
OBJECT`; "`CREATE DATA`" is the documentation's wording), and topic
`ABENCONSTRUCTOR_EXPRESSION_NEW`: with `#` "the operand type is used", here
the static type of O. Parameters: topic `ABENNEW_CONSTRUCTOR_PARAMS_CLASS`,
`NEW class|#( [let_exp] p1 = a1 p2 = a2 ... )`: "The description of the
statement `CREATE OBJECT` specifies how parameters are passed and which
classes can be used." The bracket has no `EXPORTING` (abaplint does not
parse `NEW cl_x( EXPORTING a = 1 )`, see ABAP-FIX-008), so the rule removes
E itself. `sy-subrc`: topic `ABAPCREATE_OBJECT`: "If the `CREATE OBJECT`
statement is executed successfully, `sy-subrc` is set to 0"; topic
`ABENCONSTRUCTOR_EXPRESSION_NEW`: "If an instance of a class is created
successfully, the instance operator `NEW` sets `sy-subrc` to 0."

A target typed with an interface or an abstract class: `CREATE OBJECT`
without `TYPE` needs a class reference variable whose static type is not
abstract (`ABAPCREATE_OBJECT_IMPLICIT`), after `TYPE` a concrete class
(`ABAPCREATE_OBJECT_EXPLICIT`), and for `NEW` "The same descriptions apply
as to the `CREATE` statements" (`ABENCONSTRUCTOR_EXPRESSION_NEW`). Both
forms are rejected by the syntax check alike; no program that runs is
affected.

The documentation also states two differences, both about the target:

* When the target is set. `ABAPCREATE_OBJECT`: "If the reference variable
  `oref` specified after `CREATE OBJECT` is passed simultaneously to the
  instance constructor, it already points to the new object when it is
  executed." `ABENCONSTRUCTOR_EXPRESSION_NEW`: "the information in the
  parentheses is evaluated before the created object is bound to the target
  variable", and "Assignments to a reference variable also always create a
  temporary reference variable that is only assigned to the target variable
  afterwards. This means that the object to which the target variable
  points before the assignment can be addressed using it throughout the
  entire expression." While the instance constructor runs, the target holds
  the new object with `CREATE OBJECT` and its old value with `NEW`.
* What an exception leaves in the target. `ABAPCREATE_OBJECT`: "If a
  catchable exception is raised when the object is created in the runtime
  framework, the object is not created and the object reference variable
  `oref` is initialized. If a catchable exception is raised when the object
  is created in the instance constructor of the class, the created object is
  deleted and the object reference variable `oref` is initialized." With
  `NEW` the target is never assigned; topic `ABENEQUALS_OPERATOR`: "If an
  exception is raised on the right side, the statement is not executed, and
  the value of the target field is undefined."

Code that reads the target during the constructor, or after a handled
exception, sees the difference. For an attribute, a global variable, a
parameter, a field symbol or a component, that code can be the constructor
itself or anything it calls, in other objects the file does not show; ABAP
Cleaner checks only the parameter list (condition 8, `CreateObjectRule`,
lines 151 to 164). Conditions 6 to 9 leave a target that nothing else can
reach and that is initial whenever the statement runs:

* A local variable (condition 6) lives only during one call of the
  procedure. It starts initial: a reference variable declared with `DATA`
  can only have `VALUE IS INITIAL` (topic `ABAPDATA`, form 4), and without
  `VALUE` "data objects are filled with their type-specific initial values".
  `STATICS` keep their value between calls and are not local variables.
* Condition 7: outside a loop the statement runs at most once per call;
  `TRY` counts because `RETRY` runs its block again. So the target is still
  initial when the statement runs, and initial after an exception in both
  forms.
* Condition 8: the procedure has not used the target before the statement,
  so no data reference, field symbol or parameter can point to it (all of
  them need its name), and the statement itself does not pass it to the
  constructor. A macro body of the file that names it would be expanded by
  a macro call that does not show the name.
* Condition 9: `ASSIGN (name)` can reach a local variable through a name
  computed at run time.

What the file cannot show, and the rule therefore assumes: no macro
defined in another file and called in the procedure names the target, and
no enhancement implementation inserted into the procedure accesses it.

Conditions 3 and 4 select the statement's static forms; the others have no
counterpart in `NEW` (see "Excluded"). Condition 5 asks for what section
"Comments of removed and moved tokens" needs: C and `OBJECT` have no token
of the statement in front of them, and a comment trailing K or E would end
in front of the glued `(`.

**Excluded, and why:**

* `EXCEPTIONS` (condition 4): `NEW` is "a functional call of the instance
  constructor. As in functional calls of functional methods, no
  non-class-based exceptions can be handled"
  (`ABENNEW_CONSTRUCTOR_PARAMS_CLASS`).
* `TYPE (name)`, `PARAMETER-TABLE`, `EXCEPTION-TABLE`: condition 4; for
  `NEW` "The dynamic specification of `name` is not possible"
  (`ABAPCREATE_OBJECT_EXPLICIT`).
* `AREA HANDLE` (shared objects), `FOR TESTING` (the RAP test variant), and
  `CREATE OBJECT ole class` (automation objects): condition 4; `NEW` has no
  such addition.
* Chains: condition 2. A chain of one loses its colon through ABAP-FIX-003
  first.
* Targets that are attributes (`mo_x`, `me->mo_x`), global variables,
  parameters, field symbols, components (`ls_s-ref`) or reached through a
  selector, and every statement outside a procedure: conditions 3 and 6.
* Statements in a loop or a `TRY` block, a target the procedure uses in
  front of the statement or the statement passes to the constructor, a
  procedure with a dynamic `ASSIGN` in front of it: conditions 7 to 9.
* A pragma between `CREATE` and the parameters, a comment the edit cannot
  place: conditions 4 and 5.
* Macro bodies: verbatim (F.5). Macro calls: their first word is not
  `CREATE`.

**Examples.**

```abap
before: DATA lo_reader TYPE REF TO lcl_reader.
        CREATE OBJECT lo_reader.
after:  DATA lo_reader TYPE REF TO lcl_reader.
        lo_reader = NEW #( ).

before: CREATE OBJECT lo_writer TYPE lcl_file_writer EXPORTING iv_path = lv_path iv_mode = 'A'.
after:  lo_writer = NEW lcl_file_writer( iv_path = lv_path iv_mode = 'A' ).

before: CREATE OBJECT lo_huffman EXPORTING it_lengths = lt_lengths ##NEEDED.
after:  lo_huffman = NEW #( it_lengths = lt_lengths ) ##NEEDED.
```

Each target is a local variable declared with `DATA` in front of the
statement and not used before it, outside loops and `TRY` blocks.

Not rewritten:

```abap
CREATE OBJECT mo_log.                          " an attribute: condition 6
LOOP AT lt_keys INTO lv_key.
  CREATE OBJECT lo_item EXPORTING iv_key = lv_key.
ENDLOOP.                                       " in a loop: condition 7
IF lo_item IS INITIAL.
  CREATE OBJECT lo_item.                       " used before: condition 8
ENDIF.
CREATE OBJECT lo_node EXPORTING io_parent = lo_node.
                                               " the target as a parameter
CREATE OBJECT lo_x TYPE (lv_class).            " dynamic: condition 4
CREATE OBJECT lo_x EXCEPTIONS failed = 1.      " condition 4
CREATE OBJECT: lo_a, lo_b.                     " a chain: condition 2
```

**Interaction.** ABAP-FIX-003 runs first: `CREATE OBJECT: lo_a.` loses its
colon and is rewritten in the same pass. ABAP-FIX-008 does not touch the
bracket of `NEW` (its condition 3), so this rule removes `EXPORTING` itself.

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone;
origami with `abap_release = "7.58"`):

* `not-local`: ABAP Cleaner rewrites targets that are not local variables,
  and statements outside procedures (conditions 3 and 6); origami leaves
  them. On the corpus 844 statements: 722 whose target has no `DATA`
  declaration in the procedure (attributes, global variables, parameters),
  94 outside a procedure, 28 with a field symbol, a component or a selector
  in the target.
* `loop-or-try`: ABAP Cleaner rewrites statements in loops and `TRY`
  blocks; origami leaves them (condition 7). On the corpus 104.
* `used-before`: ABAP Cleaner rewrites when the procedure uses the target
  in front of the statement; origami leaves it (condition 8). On the corpus
  94.
* `dynamic-assign`: as condition 9. On the corpus 1.
* `chain`: ABAP Cleaner splits a chain and rewrites each statement; origami
  leaves it. On the corpus 2.
* `pragma`: ABAP Cleaner rewrites with a pragma behind the target and leaves
  the pragma there (`lo ##NEEDED = NEW #( ).`); origami leaves a pragma in
  front of the parameters and keeps one at the end of the statement at the
  end. Expected: 0.
* `comment`: ABAP Cleaner also rewrites the statements condition 5 leaves.
  Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 2.
* Same in both: 800 statements, with and without `TYPE` and `EXPORTING`,
  parameters over several lines, a comment after the target. Left by both:
  `EXCEPTIONS`, `TYPE (name)`, `AREA HANDLE`, `FOR TESTING`, the target as
  an actual parameter.

### ABAP-FIX-011: `RAISE … NEW` instead of `RAISE … TYPE`

ABAP Cleaner rule: `RAISE_TYPE` ("Replace RAISE ... TYPE with RAISE ...
NEW"). No option. Minimum release: 7.52, from which the operand of `RAISE
EXCEPTION oref` is a general expression position (topic
`ABENNEWS-752-EXPRESSIONS`; ABAP Cleaner: `REQUIRED_RELEASE_752`,
`RaiseTypeRule.java`, lines 47 to 52). `RAISE SHORTDUMP` itself needs 7.53;
the input already has it.

**Pattern.** An anchor token T (the `TYPE`) is rewritten when all of these
hold:

1. The first token of the statement is the `WORD` `RAISE` in keyword
   position. It is followed by the free `WORD` `EXCEPTION`, by the free
   `WORD`s `RESUMABLE` and `EXCEPTION`, or by the free `WORD` `SHORTDUMP`,
   and then by T, the free `WORD` `TYPE`.
2. The statement contains no `COLON` and no `COMMA` token.
3. The token after T is a `WORD` X, the exception class, that is not glued,
   and the token after X is the period or not glued.
4. After X follow either the tail and the period, or the free `WORD`
   `EXPORTING`, call it E, the parameter list P (the tokens after E up to,
   not including, the tail), the tail and the period. P is not empty, its
   first token is a `WORD`, its second the free `WORD` `=`, and at depth 0
   it contains no free `WORD` `EXCEPTIONS`.
5. Neither X nor E has a trailing comment.

**After.** The edit names the range from T to the last token of P, or to X
without P. Its sequence is a new `WORD` `NEW` with T's `glued` flag; X,
kept, not glued; a new `(`, glued; the tokens of P, kept, the first not
glued; a new `)`, not glued. T and E are removed.

```abap
RAISE EXCEPTION TYPE X.                   RAISE EXCEPTION NEW X( ).
RAISE EXCEPTION TYPE X EXPORTING P.       RAISE EXCEPTION NEW X( P ).
RAISE RESUMABLE EXCEPTION TYPE X …        RAISE RESUMABLE EXCEPTION NEW X( … ).
RAISE SHORTDUMP TYPE X …                  RAISE SHORTDUMP NEW X( … ).
```

Comments: those that led T lead the new `NEW`, those that trailed T trail
the token before T (`EXCEPTION` or `SHORTDUMP`), those that led E lead the
first token of P. The tail stays behind `)`.

**Why the conditions.** Topic `ABAPRAISE_EXCEPTION_CLASS`: `RAISE
[RESUMABLE] EXCEPTION { {TYPE cx_class [message] [EXPORTING p1 = a1 p2 = a2
...]} | oref }`; "If `oref` is specified, either an exception object
instantiated using `NEW` or `CREATE OBJECT` can be used"; `oref` "is a
general expression position". For `EXPORTING`: "The syntax is the same as
for the statement `CREATE OBJECT`", which `NEW` follows for its parameters
(ABAP-FIX-010). Topic `ABAPRAISE_SHORTDUMP` has the same two forms, and its
examples raise the same runtime error with `TYPE cx_demo_t100 EXPORTING
…` and with an object created by `NEW cx_demo_t100( … )`.

One difference is documented, for `RAISE EXCEPTION … TYPE` only
(`ABAPRAISE_EXCEPTION_CLASS`): "If the addition `TYPE` is used exception
objects are only created if they are required for performance reasons",
that is, for a `CATCH` or `CLEANUP` with `INTO` or a runtime error; "In
principle, however, an exception can be regarded as an instance of an
exception object being generated. A difference in behavior can occur only
if a non-handled exception of the instance constructor replaces the
original exception when the object is generated. However, this situation
should never occur." With `NEW` the object is always created, so an
exception class whose instance constructor raises an exception it does not
handle behaves differently in a handler without `INTO`. The rule rests on
the documentation's statement that this "should never occur". For `RAISE
SHORTDUMP` there is no such difference: "If the addition `TYPE` is
specified, an exception object of the exception class `cx_class` is
created" (`ABAPRAISE_SHORTDUMP`). Whether `sy-subrc` differs in a handler
without `INTO` (the constructor that `NEW` always calls sets it to 0) does
not matter: topic `ABENSYSTEM_FIELDS` calls the content of system fields
after statements that call ABAP code implicitly "not reliable".

Condition 4 leaves `MESSAGE` and `USING MESSAGE`, which exist only with
`TYPE` (`ABAPRAISE_EXCEPTION_MESSAGE`); ABAP Cleaner leaves them too
(`RaiseTypeRule`, lines 102 to 105). Condition 5: a comment trailing X or
E would end in front of the glued `(`.

**Excluded, and why:**

* `MESSAGE …`, `USING MESSAGE`: condition 4.
* `RAISE EXCEPTION oref` and `RAISE EXCEPTION NEW …`: no `TYPE`.
* The non-class-based `RAISE exception`: no `EXCEPTION` after `RAISE`.
* Chains: condition 2 (ABAP-FIX-003 removes the colon of a chain of one
  first).
* A pragma between `RAISE` and the parameters, a comment the edit cannot
  place: conditions 4 and 5.
* Macro bodies: verbatim (F.5).

**Examples** (`abap_release = "7.52"` or later):

```abap
before: RAISE EXCEPTION TYPE zcx_error.
after:  RAISE EXCEPTION NEW zcx_error( ).

before: RAISE EXCEPTION TYPE zcx_error EXPORTING textid = zcx_error=>not_found previous = lx_root.
after:  RAISE EXCEPTION NEW zcx_error( textid = zcx_error=>not_found previous = lx_root ).

before: RAISE RESUMABLE EXCEPTION TYPE zcx_warning.
after:  RAISE RESUMABLE EXCEPTION NEW zcx_warning( ).

before: RAISE SHORTDUMP TYPE cx_demo_t100 EXPORTING textid = cx_demo_t100=>demo.
after:  RAISE SHORTDUMP NEW cx_demo_t100( textid = cx_demo_t100=>demo ).

before: RAISE EXCEPTION " no handler expected
          TYPE zcx_error.
after:  RAISE EXCEPTION " no handler expected
          NEW zcx_error( ).
```

Not rewritten:

```abap
RAISE EXCEPTION TYPE zcx_error MESSAGE e001(zz) WITH lv_a.   " condition 4
RAISE EXCEPTION TYPE zcx_error USING MESSAGE.                " condition 4
RAISE EXCEPTION TYPE zcx_error " class
  EXPORTING textid = zcx_error=>c.                           " condition 5
```

**Interaction.** ABAP-FIX-003 runs first. ABAP-FIX-008 does not touch the
bracket of `NEW` (its condition 3), so this rule removes `EXPORTING`
itself.

**Differences from ABAP Cleaner 1.29.2** (origami with `abap_release =
"7.58"`):

* `comment`: ABAP Cleaner also rewrites the statements condition 5 leaves
  and puts the comment behind the `(`. Expected: 0.
* `chain`: ABAP Cleaner rewrites `RAISE EXCEPTION TYPE: cx_a.` into `RAISE
  EXCEPTION NEW:( cx_a ).`; origami leaves chains. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 19.
* Same in both: 687 statements; `RAISE EXCEPTION`, `RAISE RESUMABLE
  EXCEPTION` and `RAISE SHORTDUMP`, with and without `EXPORTING`, a
  namespace in the class name (`/ns/cx_a`), a pragma at the end, a comment
  in front of `TYPE`. Left by both: `MESSAGE`, `USING MESSAGE`.

### ABAP-FIX-012: Method call without `CALL METHOD`

ABAP Cleaner rule: `CALL_METHOD` ("Replace CALL METHOD with functional
call"). Its one option, `ProcessChains` (on by default), has no
counterpart, as in ABAP-FIX-004. Minimum release: none; the output does not
depend on the release.

**Pattern.** An anchor token C (the `CALL`) is rewritten when all of these
hold:

1. C is the first token of its statement, the `WORD` `CALL` in keyword
   position, and the second token is the free `WORD` `METHOD`.
2. The statement contains no `COLON` and no `COMMA` token.
3. The third token is a `WORD` H, not the free `WORD` `OF`. The method
   designator D is H followed by any number of selector pairs (section
   "Terms", "Data object"): `m`, `lo->m`, `zcl_c=>m`, `super->constructor`,
   `lo->if_x~m`. No `WORD` of D ends with `->` or `=>`. If D is H alone, H
   contains an underscore `_`.
4. One of:
   * (form A) the token after D is the `(` of a call bracket (section
     "Terms");
   * (form B) the token after D is the period or not glued, and the tokens
     after D up to, not including, the tail, the parameter list P, are
     either none or start with a free `WORD` `EXPORTING`, `IMPORTING`,
     `CHANGING`, `RECEIVING` or `EXCEPTIONS`.
5. Neither C nor `METHOD` has a trailing comment; in form B the last token
   of D has none either.

**After.**

* Form A: the edit names C and `METHOD`; its sequence is empty.
* Form B: the edit names the range from C to the last token of P, or to the
  last token of D without P. Its sequence is the tokens of D, kept, the
  first with C's `glued` flag; a new `(`, glued; the tokens of P, kept, the
  first not glued; a new `)`, not glued. C and `METHOD` are removed; the
  tail and the period stay.

```abap
CALL METHOD D( … ).                       D( … ).
CALL METHOD D.                            D( ).
CALL METHOD D EXPORTING … IMPORTING ….    D( EXPORTING … IMPORTING … ).
```

Comments: those that led C or `METHOD` lead H.

`EXPORTING` stays: when the call passes only input parameters,
ABAP-FIX-008 removes it in the next pass, under its own conditions.
`RECEIVING` stays too; ABAP-FIX-013 takes it, in the same pass.

**Why the conditions.** Topic `ABAPCALL_METHOD_STATIC` gives the two
statements `CALL METHOD meth( … ).` and `CALL METHOD meth
[parameter_list].` and says: "Both statements have the same semantics";
"The first statement prefixes the standalone method call with a `CALL
METHOD`"; "The second statement does not have any parentheses for filling
the parameter interface. Instead, either an explicit parameter list is
specified or no parameter list at all." The standalone call with brackets
takes every addition, `EXCEPTIONS` included (`ABAPCALL_METHOD_STATIC_SHORT`,
alternative 4, "the option of handling non-class-based exceptions"), in the
fixed order of `ABAPCALL_METHOD_PARAMETERS`, which the rule keeps. Both
calls set `sy-subrc` alike: "Each method call sets the system field
`sy-subrc` to 0 in the moment the method is called"
(`ABAPCALL_METHOD_STATIC_SHORT`).

Condition 3 restricts D to the static names of topic
`ABAPCALL_METHOD_METH_IDENT_STAT` (`meth`, `oref->meth`, `class=>meth`,
`super->meth`); "In the second variant without parentheses, no chained
method calls are possible and the operators `NEW` and `CAST` cannot be
used to specify the method" (`ABAPCALL_METHOD_STATIC`). A dynamic call
(`CALL METHOD (name)`, `lo->(name)`, `zcl_c=>(name)`, `(class)=>m`) has no
form without `CALL METHOD`: the statement "is now only intended for dynamic
method calls" (`ABAPCALL_METHOD_STATIC`). The lexer leaves `lo->` of
`lo->(name)` as one word, hence the test for `->` and `=>` at the end.
`PARAMETER-TABLE` and `EXCEPTION-TABLE` belong to dynamic calls and fail
condition 4. `CALL METHOD OF` is the call of an automation (OLE) method
(`ABAPCALL_METHOD_OLE2`). A method name without a selector becomes the
first word of the statement; the documentation does not say how a
statement `delete( ).` is read when the name is an ABAP word, so the name
must contain an underscore, which no ABAP word does (section ABAP-FIX-009).
Condition 5: C and `METHOD` have no token of the statement in front of
them, and in form B a comment trailing the last token of D would end in
front of the glued `(`.

Why `EXPORTING` stays: one change per rule keeps the check of each rule
simple, and ABAP-FIX-008 already states when `EXPORTING` may go (no other
addition, no pragma or comment in the way, no parameter named like an
addition). Its pattern holds for the call bracket this rule writes.

**Excluded, and why:**

* Dynamic calls, `PARAMETER-TABLE`, `EXCEPTION-TABLE`, `CALL METHOD OF`:
  conditions 3 and 4.
* Chains (`CALL METHOD: a, b.`, `CALL METHOD m EXPORTING p =: 1, 2.`):
  condition 2.
* A method name without selector and without underscore (`CALL METHOD
  init.`): condition 3.
* A table expression or a call in front of the method name without
  brackets (`CALL METHOD lt_tab[ 1 ]->m.`): condition 4.
* A pragma between `CALL` and the parameter list, a comment the edit cannot
  place: conditions 4 and 5.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: CALL METHOD lo_obj->refresh.
after:  lo_obj->refresh( ).

before: CALL METHOD zcl_util=>log EXPORTING iv_text = lv_text.
after:  zcl_util=>log( EXPORTING iv_text = lv_text ).

before: CALL METHOD lo_obj->read EXPORTING iv_key = lv_key IMPORTING es_data = ls_data
          EXCEPTIONS not_found = 1 OTHERS = 2.
after:  lo_obj->read( EXPORTING iv_key = lv_key IMPORTING es_data = ls_data
          EXCEPTIONS not_found = 1 OTHERS = 2 ).

before: CALL METHOD super->constructor EXPORTING previous = previous.
after:  super->constructor( EXPORTING previous = previous ).

before: CALL METHOD lo_obj->get_next( ).
after:  lo_obj->get_next( ).

before: CALL METHOD lo_obj->m EXPORTING iv_a = 1 ##NO_TEXT.
after:  lo_obj->m( EXPORTING iv_a = 1 ) ##NO_TEXT.
```

With ABAP-FIX-008 also listed, the second, fourth and last pair lose
`EXPORTING` in the next pass.

Not rewritten:

```abap
CALL METHOD lo_obj->(lv_method) EXPORTING iv_a = 1.   " dynamic: condition 3
CALL METHOD (lv_class)=>run.                          " dynamic: condition 3
CALL METHOD lo_obj->m PARAMETER-TABLE lt_par.         " condition 4
CALL METHOD: lo_a->m, lo_b->m.                        " a chain: condition 2
CALL METHOD init.                                     " no underscore: condition 3
CALL METHOD lo_obj->m " comment
  EXPORTING iv_a = 1.                                 " condition 5
```

**Interaction.** ABAP-FIX-003 runs first (`CALL METHOD: lo->m.`).
ABAP-FIX-008 removes `EXPORTING` from the result in the next pass;
ABAP-FIX-013 removes `RECEIVING` in the same pass. `CALL METHOD lo->m
EXPORTING a = 1 RECEIVING r = x.` becomes `x = lo->m( a = 1 ).` in two
passes, if `x` qualifies for ABAP-FIX-013.

**Differences from ABAP Cleaner 1.29.2:**

* `exporting`: ABAP Cleaner also removes `EXPORTING` when it is the only
  addition (it runs its `EXPORTING_KEYWORD` rule on the statement,
  `CallMethodRule.java`, line 156); origami leaves that to ABAP-FIX-008. The
  key is assigned when the two outputs are equal once `EXPORTING` is taken
  out of origami's. On the corpus 123.
* `parameter-table`: ABAP Cleaner rewrites `CALL METHOD lo->m
  PARAMETER-TABLE lt.` into `lo->m( PARAMETER-TABLE lt ).`, which abaplint
  does not parse; origami leaves it. Expected: 0.
* `keyword-name`: ABAP Cleaner rewrites `CALL METHOD init.` into `init( ).`;
  origami leaves a name without selector and underscore. Expected: 0.
* `comment`: ABAP Cleaner also rewrites the statements condition 5 leaves
  and puts the `(` in front of the comment. Expected: 0.
* `chain`: ABAP Cleaner splits a chain and rewrites each statement; origami
  leaves it. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 12.
* `comment-before-period`: comment lines between the last parameter and
  the period are attached to the period. origami writes the new `)` in
  front of them, and the comment lines stay in front of the period, on
  lines of their own (ABAP-SPACE-001 leaves such a period where it is);
  ABAP Cleaner writes `)` behind them, so they stay inside the brackets.
  The tokens of the call are the same in both. On the corpus 3
  (`abap2xlsx-demos`, `zdemo_excel39.prog.abap`), counted before layout
  revision 11, when the formatter still printed these comment lines behind
  the statement; `cargo xtask fix-compare` sorts the statements anew with
  ABAP Cleaner at hand.
* Same in both: 168 statements; instance, static and `super->` calls,
  interface methods, `IMPORTING`, `CHANGING`, `RECEIVING` and `EXCEPTIONS`
  kept in the bracket, the prefix of a call with brackets removed, a pragma
  at the end. Left by both: dynamic calls.

### ABAP-FIX-013: Assignment instead of `RECEIVING`

ABAP Cleaner rule: `RECEIVING_KEYWORD` ("Omit RECEIVING"). No option.
Minimum release: none, as ABAP Cleaner; the result needs a functional call
with `IMPORTING` and `CHANGING`, which the documentation of the latest
release does not date (see "Verification").

**Pattern.** An anchor token R (the `RECEIVING`) is rewritten when all of
these hold:

1. The statement is a standalone call: its first token F is a `WORD`
   followed by a glued `(` or `SELECTOR`, every token from the second up to
   the tail that is not inside a nested bracket is glued to the token
   before it (a closing bracket excepted), and the last of them is the `)`
   of a call bracket B: `lo->m( … )`, `lo->get( )->m( … )`,
   `zcl_c=>m( … )`.
2. The statement contains no `COLON` and no `COMMA` token.
3. R is a free `WORD` `RECEIVING` inside B at depth 0 (nested brackets
   skipped).
4. Inside B, no free `WORD` `EXCEPTIONS` stands at depth 0, and in front of
   R there is no inline declaration (section "Terms") at any depth.
5. After R follow a `WORD` r that is not glued, the free `WORD` `=`, the
   receiver X and the `)` of B. X is an inline declaration, or a single
   name (section "Terms", "Data object") that does not start with `<` and
   contains no `+`.
6. If X is a name: no `WORD` in B in front of R names X's variable name
   (section "Terms", "Names"), except a `WORD` directly followed by a free
   `WORD` `=` (a formal parameter). An offset counts: `IMPORTING e =
   lv_x+2(1)` and `e = lv_y+lv_x(1)` name `lv_x`.
7. The statement lies in a procedure and in no block opened by `TRY`, at
   any nesting depth. X is an inline declaration or a local variable (section
   "Terms").
8. No `PRAGMA` stands from R to the end of X, and no comment is attached to
   R, r, the `=` after r or a token of X.

**After.** The edit names the range from F to the last token of X. Its
sequence is, in this order: the tokens of X, kept, the first with F's
`glued` flag; a new `WORD` `=`, not glued; a new token with F's kind and
text, not glued; the tokens from the token after F to the token in front of
R, kept, with their own flags. F, R, r and the `=` after r are removed; the
`)` of B, the tail and the period stay.

```abap
lo->m( RECEIVING r = x ).                 x = lo->m( ).
lo->m( EXPORTING a = 1 RECEIVING r = x ). x = lo->m( EXPORTING a = 1 ).
lo->m( IMPORTING e = y RECEIVING r = DATA(x) ).
                                          DATA(x) = lo->m( IMPORTING e = y ).
```

F is written anew because it changes its place without its comments
(section "Edits"): comments that led F, a comment line in front of the
statement, lead the first token of X and so stay in front of the statement.
F has no trailing comment, since the token after it is glued.

**Why the conditions.** Topic `ABAPCALL_METHOD_PARAMETERS`, addition
`RECEIVING`: "An actual parameter can be assigned to the return value of a
functional method using `RECEIVING`. The data type of the actual parameter
does not have to follow the general rules of the typing check and it is
sufficient if the return value can be converted to the actual parameter in
accordance with the conversion rules. If the method is completed without
errors, the content of the formal parameter is assigned to the actual
parameter. The content is converted if necessary. If an exception is raised
here, it cannot be handled and a runtime error always occurs instead."; its
example: "The first call is the usual functional method call. The second
call demonstrates the unusual use of the addition `RECEIVING`. The result
is the same in both cases." Topic `ABAPCALL_METHOD_FUNCTIONAL`: "The
semantics of the syntax used in parameter passing are the same as in
standalone method calls", with three restrictions: no `RECEIVING`, no
inline declarations for actual parameters, no `EXCEPTIONS` (conditions 3
and 4). Topic `ABENEQUALS_RETURN_VALUES`: the target of `destination =
meth( )` is "A variable that is compatible with the return value or
result, or in whose type the return value or result can be converted", or
an inline declaration whose type "is the statically known type of the
return value"; with `RECEIVING`, "If an inline declaration is specified and
a formal parameter is completely typed, this type is used"
(`ABAPCALL_METHOD_PARAMETERS`), and a return value is completely typed. So
the same targets are allowed, they get the same type, and the value is
converted by the same rules. Both calls set `sy-subrc` to 0.

Two differences remain, and the conditions handle them:

* An exception raised by the method. With `RECEIVING`, the receiver is
  assigned only "If the method is completed without errors"; for the
  assignment, topic `ABENEQUALS_OPERATOR` says: "If an exception is raised
  on the right side, the statement is not executed, and the value of the
  target field is undefined." Condition 7 makes the receiver unobservable
  after an exception: a local variable or an inline declaration of the
  procedure, and no `TRY` in the procedure around the statement, so a
  class-based exception leaves the procedure, and the variable with it. (A
  non-class-based exception of a functional call is a runtime error, and
  `EXCEPTIONS` is excluded.)
* A conversion error when the value is assigned. With `RECEIVING` it
  "cannot be handled and a runtime error always occurs"; in the assignment
  "the exceptions described in the conversion rules can occur"
  (`ABENEQUALS_OPERATOR`), which a handler can catch. By condition 7 there
  is no handler in the procedure; one further up the call stack would now
  catch what was a runtime error before. The rule accepts this: it changes
  only a program that would otherwise terminate.

Condition 5 restricts X to a variable or a component of a structure. The
documentation does not say when the actual parameter of `RECEIVING` is
resolved; for a field symbol or a reference the method could change which
data object it designates, and the two forms could then write to different
places; an offset in X (`lv_x+2`, `ls_s-a+lv_off`) stays for the same
reason, since the method could change a variable offset. Condition 6: in
which order the outputs of `IMPORTING` and `RECEIVING` are assigned is not
documented, so a receiver that also takes an output, whole or in part,
stays. Condition 1 keeps the call the whole statement: `RECEIVING` is only
possible in a standalone call. Condition 8 asks for what section
"Comments of removed and moved tokens" needs and keeps comment lines
between the parameters, often commented-out parameters, inside the
bracket; moving them in front of the statement with X would separate them
from the call.

**Excluded, and why:**

* `EXCEPTIONS` in the call, another inline declaration in it: condition 4.
* `CALL METHOD … ( … RECEIVING … )`: its first token is `CALL` in keyword
  position (condition 1); ABAP-FIX-012 removes `CALL METHOD` first.
* A receiver that is a field symbol, has a selector, a table expression or
  an offset, or is an output parameter as well, also with an offset or as
  an offset: conditions 5 and 6.
* A receiver that is an attribute, a global variable or a parameter, or a
  statement in a `TRY` block or outside a procedure: condition 7.
* Comments on the moved part and pragmas in it: condition 8.
* Macro bodies: verbatim (F.5).

**Examples** (each statement in a method, outside `TRY`, with `lv_count`
declared by `DATA` in front of it):

```abap
before: lo_obj->count( EXPORTING iv_from = 1 RECEIVING rv_count = lv_count ).
after:  lv_count = lo_obj->count( EXPORTING iv_from = 1 ).

before: lo_obj->get_list( IMPORTING et_messages = lt_messages RECEIVING rt_list = DATA(lt_list) ).
after:  DATA(lt_list) = lo_obj->get_list( IMPORTING et_messages = lt_messages ).

before: /ui2/cl_json=>serialize( EXPORTING data = ls_data RECEIVING r_json = FINAL(lv_json) ).
after:  FINAL(lv_json) = /ui2/cl_json=>serialize( EXPORTING data = ls_data ).

before: " number of open items
        lo_obj->get_count( RECEIVING rv_count = lv_count ) ##NEEDED.
after:  " number of open items
        lv_count = lo_obj->get_count( ) ##NEEDED.
```

Not rewritten:

```abap
lo_obj->m( RECEIVING r = lv_x EXCEPTIONS failed = 1 ).     " condition 4
lo_obj->m( IMPORTING e = DATA(lv_e) RECEIVING r = lv_x ).  " condition 4
lo_obj->m( RECEIVING r = <ls_line>-value ).                " condition 5
lo_obj->m( IMPORTING e = lv_x RECEIVING r = lv_x ).        " condition 6
lo_obj->m( IMPORTING e = lv_x+2(1) RECEIVING r = lv_x ).   " condition 6
lo_obj->m( RECEIVING r = mv_attribute ).                   " condition 7
lo_obj->m(
*   iv_mode = 'A'
    RECEIVING r = lv_x ).                                  " condition 8
```

**Interaction.** ABAP-FIX-012 runs first and turns `CALL METHOD lo->m
EXPORTING a = 1 RECEIVING r = x.` into a call this rule takes in the same
pass. ABAP-FIX-008 removes the `EXPORTING` that remains in the next pass
(`x = lo->m( a = 1 ).`); the statement is in its scope, its first token in
name position.

**Differences from ABAP Cleaner 1.29.2:**

* `not-local`: ABAP Cleaner rewrites receivers that are not local
  variables or inline declarations of a procedure (attributes, parameters,
  variables of a report); origami leaves them (condition 7). On the corpus
  18.
* `in-try`: ABAP Cleaner rewrites calls in `TRY` blocks; origami leaves
  them (condition 7). On the corpus 14.
* `field-symbol`: ABAP Cleaner rewrites a field symbol as receiver
  (`<lfs_schema>-eventtime = convert_tstamp_utc( … )`); origami leaves it
  (condition 5). On the corpus 4.
* `receiver`: likewise for receivers with a selector or a table
  expression (`lo->attr`, `lt_t[ 1 ]`), and `receiver-in-args` for a
  receiver that also takes an output (condition 6). Expected: 0 each.
* `comment`: ABAP Cleaner moves the receiver and keeps comment lines in the
  bracket; origami leaves the statement (condition 8). On the corpus 3,
  each with a commented-out parameter in front of `RECEIVING`.
* `pragma`: ABAP Cleaner rewrites with a pragma behind the receiver;
  origami leaves it. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 1.
* `comment-moved`: in a call that ABAP Cleaner rewrites and origami
  leaves (any of the keys above), ABAP Cleaner moves a comment that
  trailed the token in front of `RECEIVING` behind the statement, where
  it leads the next one; that next statement then differs by this comment
  alone. origami moves no comment. On the corpus 1 (`ABAP-SDK-for-Azure`,
  `zcl_adf_service_reprocess.clas.abap`, the `ENDMETHOD` after line 405).
* Same in both: 18 statements; receivers that are local variables and
  inline declarations with `DATA` and `FINAL`, calls over `->`, `=>` and a
  namespace, `EXPORTING` and `IMPORTING` kept. Left by both: `EXCEPTIONS`,
  an inline declaration among the other parameters, `CALL METHOD`.

### ABAP-FIX-014: `lines( )` instead of `DESCRIBE TABLE … LINES`

ABAP Cleaner rule: `DESCRIBE_TABLE` ("Replace DESCRIBE TABLE ... LINES with
lines( )"). No option. Minimum release: none, as ABAP Cleaner; the
documentation of the latest release does not date `lines( )` (see
"Verification").

**Pattern.** An anchor token D (the `DESCRIBE`) is rewritten when all of
these hold:

1. D is the first token of its statement, the `WORD` `DESCRIBE` in keyword
   position, and the second token is the free `WORD` `TABLE`.
2. The statement contains no `COLON` and no `COMMA` token.
3. From the third token follow, in this order: the table T, a data object
   (section "Terms"), optionally followed by a glued `[` and a glued `]`
   (`itab[]`); the free `WORD` `LINES`; the target L, an inline declaration
   or a data object whose head is a name; the tail; the period.
4. The head of L does not start with `sy-` or `syst-` (any letter case).
5. No `PRAGMA` stands from D to the end of L, and no comment is attached
   to these tokens except comments that lead D.
6. The statement lies in a procedure. If its opener has the lead word
   `METHOD`, the procedure lies in the block of a statement `CLASS c
   IMPLEMENTATION`, and the file has a statement `CLASS c DEFINITION`
   (the same name, without `DEFERRED` and `LOAD`) that contains no free
   `WORD` `INHERITING`, and no token of its block is the `WORD` `lines` (any
   letter case).
7. No token of the file contains `-TFILL` or `-TLENG` in its text (any
   letter case; literals, string templates and verbatim tokens included),
   no `WORD` of the file is `sy` or `syst`, and no verbatim token contains
   `sy` or `syst` as a word (bounded as in ABAP-FIX-010, condition 8).
8. No statement from this one to the closer of the procedure has the lead
   word `INCLUDE`.

**After.** The edit names the range from D to the last token of L. Its
sequence is: the tokens of L, kept, the first with D's `glued` flag; a new
`WORD` `=`, not glued; a new `WORD` `lines`, not glued; a new `(`, glued;
the tokens of T, kept, the first not glued; a new `)`, not glued. D,
`TABLE` and `LINES` are removed. Comments that led D lead the first token
of L; the tail stays.

```abap
DESCRIBE TABLE T LINES L.                 L = lines( T ).
```

**Why the conditions.** Topic `ABAPDESCRIBE_TABLE`, addition `LINES`:
"Determines the current number of table lines in the internal table `itab`.
The return value has the type `i`. In an inline declaration, a variable of
the type `i` is declared." "The current number of lines of an internal
table can also be determined using the built-in function `lines`", and its
example "shows that the addition of `LINES` to `DESCRIBE TABLE` and the
built-in function `lines` have the same result". Topic
`ABENDESCRIPTIVE_FUNCTIONS_TABLE`: `lines( arg )` "returns the number of
lines in an internal table. The argument `arg` is a functional operand
position that expects an internal table. The return value has the type
`i`." The target of `LINES` may be an existing variable "to which the
return value can be converted" or an inline declaration; the same holds
for the assignment of a built-in function (`ABENEQUALS_RETURN_VALUES`), and
both declare type `i`. A table with a header line: its name means the table
body "in expressions in which an internal table is expected" and in
"statements whose operand type is an internal table" (`ABENITAB_HEADER_LINE`),
so both forms count the lines of the body.

What `lines( )` does not do: "In addition, the system fields `sy-tfill` and
`sy-tleng` are filled with the current number of table lines and the
length of a table line in bytes" (`ABAPDESCRIBE_TABLE`). Topic
`ABENSYSTEM_FIELDS`: "The structure `sy` exists only once in an internal
session and is used by all programs in this internal session", and "The
content of system fields is only defined as described in the table above
or for individual ABAP statements. In contexts other than those described,
the content of system fields is not reliable. In particular statements
where no effect on system fields is documented may affect the content of
certain system fields, such as `sy-subrc`, in undefined ways. This is
especially true for statements that call ABAP code implicitly or explicitly
when executed." A program can therefore rely on the two fields only within
the procedure that ran `DESCRIBE TABLE`, until a statement calls other
code; a caller that reads them after the procedure returned reads what the
documentation calls not reliable. Whether a read follows within the
procedure needs flow analysis; condition 7 makes it unnecessary by leaving
every file that reads the fields at all, by name (`sy-tfill`,
`syst-tleng`), through the whole structure `sy`, through a literal of a
dynamic name (`ASSIGN ('SY-TFILL') TO <fs>`) or in a macro body.
Condition 6 limits the rule to procedures, as ABAP Cleaner does
(`DescribeTableRule.skipOutsideMethodFunctionOrForm`): an event block or
dialog module may continue in code of another file. Condition 8 for the
same reason: an `INCLUDE` inserts statements of another file.

Condition 6 has a second reason. Topic `ABAPCALL_METHOD_FUNCTIONAL`: "If a
functional method has the same name as a built-in function, the functional
method is always called." In a method, `lines( lt )` calls a method
`lines` of the class, its own, an alias or an inherited one. In a `FORM` or
a function module no method is called without a selector. In a method the
class must be defined in the file, inherit from no class, and have no
component or alias named `lines`.

Condition 4 follows ABAP Cleaner (`DescribeTableRule`, lines 114 to 116):
a system field should not be the target. Condition 5 asks for what section
"Comments of removed and moved tokens" needs and keeps the statement on
the lines ABAP Cleaner also leaves.

**Excluded, and why:**

* `KIND`, `OCCURS`, `DESCRIBE TABLE` without `LINES`: condition 3; they
  return other properties.
* Chains: condition 2.
* A target in `sy`: condition 4.
* A pragma or comment inside the statement: condition 5.
* Statements outside procedures, in methods of a class defined in another
  file, inheriting, or with a component `lines`: condition 6.
* Every file that reads `sy-tfill` or `sy-tleng` or the whole `sy`:
  condition 7.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DESCRIBE TABLE lt_items LINES lv_count.
after:  lv_count = lines( lt_items ).

before: DESCRIBE TABLE <lt_any> LINES DATA(lv_lines).
after:  DATA(lv_lines) = lines( <lt_any> ).

before: DESCRIBE TABLE lt_items[] LINES ls_stat-count.
after:  ls_stat-count = lines( lt_items[] ).

before: DESCRIBE TABLE lt_items LINES lv_count ##NEEDED.
after:  lv_count = lines( lt_items ) ##NEEDED.
```

Not rewritten:

```abap
DESCRIBE TABLE lt_items KIND lv_kind LINES lv_count.   " condition 3
DESCRIBE TABLE lt_items LINES sy-dbcnt.                " condition 4
DESCRIBE TABLE lt_items " all items
  LINES lv_count.                                      " condition 5
DESCRIBE TABLE lt_items LINES lv_count.
lv_width = sy-tleng.                                   " condition 7
```

**Interaction.** ABAP-FIX-003 runs first (`DESCRIBE TABLE: lt LINES n.`).
None with the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `sy-fields`: ABAP Cleaner follows the program flow of the method and
  rewrites where no read of `sy-tfill` or `sy-tleng` can follow; origami
  leaves every statement of a file that reads them (condition 7).
  Expected: 0.
* `lines-shadow`: ABAP Cleaner does not consider a method named `lines`;
  origami leaves the statements of condition 6. Expected: 0.
* `include`: as condition 8. Expected: 0.
* `pragma`: ABAP Cleaner leaves a statement with a pragma at its end;
  origami rewrites it and keeps the pragma at the end. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: all 25 statements ABAP Cleaner changes on the corpus;
  targets that are variables, components and inline declarations, tables
  that are field symbols and attributes (`lo->mt`), `lt[]`, in methods,
  form routines and function modules. Left by both: `KIND`, `OCCURS`, a
  target in `sy`, statements outside procedures, a comment inside the
  statement.

### ABAP-FIX-015: Explicit type, length and decimals in declarations

ABAP Cleaner rule: `IMPLICIT_TYPE` ("Make implicit type explicit").
Options: `ExecuteOnTypes`, `ExecuteOnConstantsAndStatics`,
`ExecuteOnDataAndClassData` and `ReplaceParenthesisWithLength`, all on by
default (`ImplicitTypeRule.java`, lines 115 to 118). origami does what the
defaults do: all five statements, and the length moved out of the
brackets. Minimum release: none, as ABAP Cleaner.

**Terms of this rule.** A declaration statement here has the lead word
`DATA`, `CLASS-DATA`, `STATICS`, `CONSTANTS` or `TYPES`. If it has a colon,
the colon directly follows the lead word. Its elements are its chain
elements (section "Terms", "Local variable"). The **enumeration level** of
an element is the number of elements that start with the words `BEGIN OF
ENUM` minus the number that start with `END OF ENUM`, in front of the
element, in its statement and in all `TYPES` statements in front of it in
the file.

**Pattern.** An element is rewritten when all of these hold:

1. Its enumeration level is 0, and it does not start with the words
   `BEGIN OF` or `END OF`.
2. After the `PRAGMA` tokens it may start with, its first token is a name
   N (section "Terms", "Data object"). N is either followed by a glued `(`,
   a glued `WORD` L, the length, and a glued `)`, or by the period, a
   `COMMA` or a token that is not glued.
3. At depth 0 the element contains no free `WORD` `LIKE`, `OCCURS` or
   `STRUCTURE`.
4. L, if there is one, has no leading zero: its text is not two or more
   characters long with `0` as the first (`03` and `005` have one, `0` and
   `30` have none).
5. Its tokens after N and the length (the rest) begin with one of the forms
   of the table below. t is a free `WORD` `c`, `n`, `x` or `p` (any letter
   case) whose next token is the period, a `COMMA` or not glued; "TYPE t" means the
   free `WORD` `TYPE` followed by t. "Followed by LENGTH" and "followed by
   DECIMALS" mean that the next token is that free `WORD`; it and the token
   after it are len and dec. An element whose rest starts with `TYPE` and
   does not match a row, or that has the length L and a free `LENGTH`, is
   not rewritten; so is an element whose rest does not start with `TYPE`
   and that contains a free `DECIMALS` at depth 0. The rows read only the
   start of the rest: an element that already contains, at depth 0 and
   outside the row's range, a free `WORD` `TYPE`, `LENGTH` or `DECIMALS`
   that the row's sequence would add (`DATA lv ##P LENGTH 5.`, where the
   pragma hides `LENGTH` from the first row) is not rewritten. The words a
   row's sequence would add are its `TYPE`, `LENGTH` and `DECIMALS` after N,
   a `TYPE` written anew from the range included, compared with the
   element's words without regard to letter case. In condition
   1 and here, the `PRAGMA` tokens an element starts with are skipped. len
   and dec are the token after `LENGTH` and after `DECIMALS`, which must
   exist inside the element.
6. No `PRAGMA` stands in the range of the row, and no comment is attached
   to its tokens except comments that lead its first token and comments
   that trail its last.

| Element | Range | Sequence |
|---|---|---|
| `N`, rest not starting with `TYPE` or `LENGTH` | N | N `TYPE` `c` `LENGTH` `1` |
| `N LENGTH len` | N | N `TYPE` `c` |
| `N(L)`, rest not starting with `TYPE` | N to `)` | N `TYPE` `c` `LENGTH` L |
| `N(L) TYPE t`, t not `p` | N to t | N `TYPE` t `LENGTH` L |
| `N(L) TYPE p`, followed by `DECIMALS` | N to `p` | N `TYPE` `p` `LENGTH` L |
| `N(L) TYPE p`, not followed by `DECIMALS` | N to `p` | N `TYPE` `p` `LENGTH` L `DECIMALS` `0` |
| `N TYPE t`, t not `p`, not followed by `LENGTH` | t | t `LENGTH` `1` |
| `N TYPE p`, followed by neither `LENGTH` nor `DECIMALS` | `p` | `p` `LENGTH` `8` `DECIMALS` `0` |
| `N TYPE p DECIMALS dec` | `p` | `p` `LENGTH` `8` |
| `N TYPE p LENGTH len`, len not followed by `DECIMALS` | len | len `DECIMALS` `0` |

**After.** One edit per element, with the first token of the row's range
as its anchor. It names the range and replaces it by the sequence, all of
whose tokens are new: N, `TYPE`, t, L and len are written anew with their
kind and text byte for byte, so the letter case stays; the other tokens are
the `WORD`s `TYPE`, `c`, `LENGTH`, `DECIMALS`, `1`, `8` and `0`. The first
token of the sequence has the `glued` flag of the first token of the range;
all others are not glued. Everything after the range, `VALUE`, `READ-ONLY`
and the rest, stays. Since every token of the range is written anew,
comments that led its first token lead the first new token and comments
that trailed its last token trail the last new token (section "Comments of
removed and moved tokens"): `DATA lv_x " flag` becomes `DATA lv_x TYPE c
LENGTH 1 " flag`, as in ABAP Cleaner. The edits of two elements never
touch: a comma stands between them.

**Why the conditions.** Topic `ABAPTYPES_IMPLICIT` lists the obsolete short
forms `dtype`, `dtype(len)`, `dtype LENGTH len`, `dtype TYPE c|n|p|x`,
`dtype(len) TYPE p`, `dtype TYPE p LENGTH len` and `dtype TYPE p DECIMALS
dec`: "If `TYPE abap_type` is not specified, the type is set implicitly to
the standard type `c`. If `len` or `dec` is not specified for the ABAP types
`c`, `n`, `p`, and `x`, the length is set to the type-friendly standard
length. No decimal places are set for `p`." Its example: `TYPES: t1, t2
TYPE p.` and `TYPES: t1 TYPE c LENGTH 1, t2 TYPE p LENGTH 8 DECIMALS 0.`
Topic `ABAPDATA`: apart from `VALUE` and `READ-ONLY`, "these are the same
syntax forms as in the statement `TYPES`"; `ABAPDATA_SIMPLE`: "The syntax
and meaning of `LENGTH`, `len`, `DECIMALS`, and `dec` are identical to the
definition of elementary data types using `TYPES`", and "If `len` or `dec`
are not specified for the ABAP types `c`, `n`, `p`, and `x`, the bound type
is created using the type-specific standard length and, for `p`, without
decimal places." `CONSTANTS`: "The syntax of the additions `options` of the
statement `CONSTANTS` for declaring constants matches the statement
`DATA`" (`ABAPCONSTANTS`); `STATICS` and `CLASS-DATA` the same
(`ABAPSTATICS`, `ABAPCLASS-DATA`). The standard lengths: `c` and `n` 1
character (`ABENBUILTIN_TYPES_CHARACTER`), `x` 1 byte
(`ABENBUILTIN_TYPES_BYTE`), `p` 8 bytes (`ABENBUILTIN_TYPES_NUMERIC`), the
values of ABAP Cleaner (`ABAP.java`, lines 118 to 121). The length in
brackets is the same `len` as after `LENGTH`, a number or a constant
(ABAP Cleaner moves both). A `VALUE` does not change the implicit type:
`CONSTANTS lc_yes VALUE 'ABC'.` declares `c` of length 1 in both forms.

Condition 1: in an enumeration, `TYPES val [VALUE …]` declares an
enumerated constant, not a type: "Each enumerated value `val1`, `val2`, ...
is declared by a separate `TYPES` statement. However, it does not define a
data type" (`ABAPTYPES_ENUM`); ABAP Cleaner skips them
(`Command.isInsideBeginOfEnumBlock`). Condition 3: `LIKE` takes the type
of a data object; `OCCURS` declares a table, and ABAP Cleaner's comment on
it (`ImplicitTypeRule.java`, lines 225 to 230) notes that `DATA lt_val(20)
OCCURS 0 WITH HEADER LINE.` with `TYPE c LENGTH 20` would be a syntax
error. `STRUCTURE` takes the components of a structure: in a chain the
element `INCLUDE STRUCTURE s` starts with the word `INCLUDE`, which is no
name of a data object there, and `TYPE c LENGTH 1 STRUCTURE s` is no form
of a declaration; ABAP Cleaner leaves these elements too. Condition 2
does not stop `INCLUDE`, which reads as a name; condition 3 does. The
condition counts every free word of the element, N included, so a data
object named `like`, `occurs` or `structure` is left as well. A length in
brackets with `d`, `f`, `i` or `t` is ignored
(`ABENDECLARATION_WRONG_LENGTH`); removing it would be a different change,
and ABAP Cleaner leaves it too. Condition 4 follows ABAP Cleaner, which
moves a length out of the brackets only when it is a constant or an integer
without a leading zero (`ImplicitTypeRule.java`, line 256;
`ABAP.consistsOfDigitsOnlyWithNoLeading0`); `LENGTH 03` would mean the same
length. In classes some short forms are syntax
errors ("This is only allowed outside of classes or interfaces",
`ABAPTYPES_IMPLICIT`); the explicit form compiles, so no program that runs
changes. Condition 6 lets every comment keep its place in front of or
behind the element's changed part.

**Excluded, and why:**

* `LIKE`, `OCCURS`, `STRUCTURE`, `TYPE` of any other type, `BEGIN OF` and
  `END OF` elements: conditions 1, 3 and 5.
* Enumerated values: condition 1.
* A length in brackets with `TYPE d`, `f`, `i`, `t`: condition 5.
* A length in brackets with a leading zero (`gv_jobno(03) TYPE n`):
  condition 4.
* `PARAMETERS`, `SELECT-OPTIONS`, `FIELD-SYMBOLS`, `RANGES`: not
  declaration statements of this rule (ABAP Cleaner does not change them
  either).
* A pragma inside the range, a comment inside it: condition 6.
* A colon that does not follow the lead word directly.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DATA lv_flag.
after:  DATA lv_flag TYPE c LENGTH 1.

before: DATA lv_text(30).
after:  DATA lv_text TYPE c LENGTH 30.

before: DATA lv_num TYPE n.
after:  DATA lv_num TYPE n LENGTH 1.

before: DATA lv_amount TYPE p.
after:  DATA lv_amount TYPE p LENGTH 8 DECIMALS 0.

before: DATA lv_rate(5) TYPE p DECIMALS 2.
after:  DATA lv_rate TYPE p LENGTH 5 DECIMALS 2.

before: DATA lv_price TYPE p LENGTH 10.
after:  DATA lv_price TYPE p LENGTH 10 DECIMALS 0.

before: CONSTANTS lc_yes VALUE 'X'.
after:  CONSTANTS lc_yes TYPE c LENGTH 1 VALUE 'X'.

before: DATA: lv_a, lv_b(3) TYPE x, lv_c TYPE i.
after:  DATA: lv_a TYPE c LENGTH 1, lv_b TYPE x LENGTH 3, lv_c TYPE i.

before: TYPES ty_code(4).
after:  TYPES ty_code TYPE c LENGTH 4.

before: DATA lv_len(lc_len) ##NEEDED.
after:  DATA lv_len TYPE c LENGTH lc_len ##NEEDED.
```

Not rewritten:

```abap
DATA lv_x LIKE lv_y.                       " condition 3
DATA lt_lines(72) OCCURS 0.                " condition 3
DATA: BEGIN OF ls,
        INCLUDE STRUCTURE zs,              " condition 3
      END OF ls.
DATA lv_i(4) TYPE i.                       " a wrong length: condition 5
DATA gv_jobno(03) TYPE n.                  " a leading zero: condition 4
TYPES: BEGIN OF ENUM ty_color,
         red,
         green,
       END OF ENUM ty_color.               " enumerated values: condition 1
DATA lv_x(5) " width
  TYPE p.                                  " a comment inside: condition 6
```

**Interaction.** ABAP-FIX-003 runs first (`DATA: lv_x.`). None with the
other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `leading-zero`: with a leading zero in the length, ABAP Cleaner leaves
  the brackets but still adds what is missing after them (`DATA y(05).`
  becomes `DATA y(05) TYPE c.`, `DATA z(05) TYPE p.` becomes `DATA z(05)
  TYPE p DECIMALS 0.`); origami leaves the element as written. With `TYPE
  c`, `n` or `x` both leave it. Expected: 0 (the corpus's one such element,
  `gv_jobno(03) TYPE n` in `ABAP-SDK-for-Azure`,
  `zrest_sched_batch_top.prog.abap`, is left by both).
* `comment`: ABAP Cleaner also rewrites an element with a comment inside the
  range and leaves the comment where it was (`DATA lv_x(5) " width` /
  `TYPE p LENGTH 5 DECIMALS 0.`); origami leaves it. Expected: 0.
* `pragma`: likewise with a pragma inside the range. Expected: 0.
* `realign`: ABAP Cleaner puts every changed element of a chain on a line
  of its own; that is layout.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: all 172 statements ABAP Cleaner changes on the corpus;
  `DATA`, `CONSTANTS`, `STATICS`, `CLASS-DATA` and `TYPES`, chains,
  components of structures, lengths that are numbers and constants, types
  `c`, `n`, `x` and `p`, a comment behind the element. Left by both:
  `LIKE`, `OCCURS`, `STRUCTURE`, enumerated values, wrong lengths for `i`,
  a length with a leading zero and `TYPE n`.

### ABAP-FIX-016: Additions of `CLASS … DEFINITION` in the documented order

ABAP Cleaner rule: `CLASS_DEFINITION` ("Standardize CLASS ... DEFINITION").
All its options concern layout: `MaxLineLength`, `IndentStyle`,
`OneLinerAction` and ten `NewLineFor…` options (`ClassDefinitionRule.java`
at tag `v1.29.2`, lines 139 to 155). origami has none of them; line breaks
are for `format`. The rewrite is the order of the additions, which ABAP
Cleaner sets whatever its options say (lines 212 to 244). Minimum release:
none; the output does not depend on the release.

**Pattern.** A statement is rewritten when all of these hold:

1. Its first token is the `WORD` `CLASS` in keyword position, its second
   token a `WORD`, the class name, and its third token the free `WORD`
   `DEFINITION`, call it D.
2. The statement contains no `COLON` and no `COMMA` token.
3. The tokens after D up to the tail (section "Terms") are a sequence of
   additions, read from left to right, each starting at the token after the
   one before. Each addition has one of the forms of the table, and no rank
   occurs twice: two forms of one rank (`CREATE PUBLIC … CREATE PRIVATE`,
   `FOR BEHAVIOR OF b … FOR EVENTS OF b`) leave the statement as written,
   as does one form written twice. Every token of an addition is a `WORD`
   that is not glued; the words the table names are free words, and c, b
   and the names after `FRIENDS` are one `WORD` each.

   | Rank | Addition |
   |---:|---|
   | 1 | `PUBLIC` |
   | 2 | `INHERITING FROM` c |
   | 3 | `ABSTRACT` |
   | 4 | `FINAL` |
   | 5 | `CREATE PUBLIC`, `CREATE PROTECTED` or `CREATE PRIVATE` |
   | 6 | `SHARED MEMORY ENABLED` |
   | 7 | `FOR TESTING` |
   | 8 | `RISK LEVEL` followed by `CRITICAL`, `DANGEROUS` or `HARMLESS` |
   | 9 | `DURATION` followed by `SHORT`, `MEDIUM` or `LONG` |
   | 10 | `FOR BEHAVIOR OF` b, `FOR EVENTS OF` b |
   | 11 | `FRIENDS` or `GLOBAL FRIENDS`, followed by one or more names up to the tail |

   A friends list runs to the tail, so `FRIENDS` can only be the last
   addition. A `PRAGMA` between D and the tail is no addition, so the
   condition fails; pragmas in the tail do not matter.
4. The additions are not ordered by rank: sorted by rank, some of them
   change their position (their index in the sequence). Call the first of
   these in the input P and the last Q.
5. No comment is attached to a token from the first token of P to the last
   token of Q.

**After.** The edit names the range from the first token of P to the last
token of Q; its anchor is the first token of P. Its sequence is the
additions of the range in the order of their ranks, each with all its
tokens, kept, in their order and with their own `glued` flags (none is
glued, condition 3). Nothing else changes.

```abap
CLASS c DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL.
CLASS c DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
```

Here `RISK LEVEL HARMLESS` keeps its position, the third, and the others
change theirs: the range runs from `FOR` to `FINAL`. In `CLASS c DEFINITION
PUBLIC FINAL INHERITING FROM b CREATE PUBLIC.` only `FINAL` and `INHERITING
FROM b` change places, and the range runs from `FINAL` to `b`.

**Why the conditions.** Topic `ABAPCLASS_OPTIONS` gives the additions as
`[PUBLIC] [INHERITING FROM superclass] [ABSTRACT] [FINAL] [CREATE
{PUBLIC|PROTECTED|PRIVATE}] [SHARED MEMORY ENABLED] [FOR TESTING] [FOR
BEHAVIOR OF] [[GLOBAL] FRIENDS class1 class2 ... intf1 intf2 ...]`; topic
`ABAPCLASS_FOR_TESTING` gives `FOR TESTING [RISK LEVEL
{CRITICAL|DANGEROUS|HARMLESS}] [DURATION {SHORT|MEDIUM|LONG}]`; topic
`ABENCLASS_FOR_EVENTS` gives `PUBLIC [ABSTRACT] [FINAL] FOR EVENTS OF ent`
at the place of `FOR BEHAVIOR OF`. The ranks are this order. Topic
`ABENSYNTAX_CONVENTIONS`: "The syntax diagrams of the ABAP keyword
documentation show the language elements in a syntactically correct order.
In many statements, other orders are also possible, but are not
mentioned." The sorted statement is therefore syntactically correct.

That the input's order is allowed as well is what makes the rewrite a
reordering and not a repair: the documentation names one constraint, "The
addition `FRIENDS` must be specified as the last addition after the other
additions" (`ABAPCLASS_OPTIONS`), which condition 3 keeps, and writes other
orders in its own examples (`CLASS cl_demo_create_simple_data DEFINITION
INHERITING FROM cl_demo_classrun PUBLIC CREATE PUBLIC.` in
`ABENCREATE_SIMPLE_DATA_ABEXA` and the other demo classes). Each addition
is described as a property of the class on its own: a global class, its
superclass, abstract, final, where it can be instantiated, shared memory,
a test class with its risk level and duration, a behavior pool, an event
handler class, its friends. No description depends on the position of the
addition, and the statement declares; nothing in it is evaluated. ABAP
Cleaner uses the same order (`OptionType`, lines 28 to 41, read by
`identifyOptions`, lines 318 to 334). The short reference
(`ABAPCLASS_SHORTREF`) lists `FOR BEHAVIOR OF` in front of `FOR TESTING`;
both orders are diagrams of the documentation, and the rule follows
`ABAPCLASS_OPTIONS` and ABAP Cleaner.

Condition 3 reads the whole statement, as ABAP Cleaner does, which leaves
it when a word follows that is no addition (lines 340 to 343) and so leaves
`DEFERRED`, `LOAD` and `LOCAL FRIENDS` (also lines 172 to 175). ABAP
Cleaner moves additions across a pragma and puts the pragma at the end
(lines 310 to 315); origami leaves the statement, since a pragma must keep
a neighbour it had (section "Comments of removed and moved tokens").
Condition 5 keeps every comment at its token; ABAP Cleaner leaves any
statement with a comment in front of its period (lines 177 to 180).

**Excluded, and why:**

* `CLASS c DEFINITION DEFERRED`, `… LOAD`, `CLASS c DEFINITION LOCAL
  FRIENDS …`: condition 3; the first two have no additions to order, the
  last is a statement of its own with one.
* A pragma between `DEFINITION` and the tail: condition 3.
* A comment inside the range: condition 5.
* An addition that is not in the table, one written twice, or two forms of
  one rank (all syntax errors): condition 3.
* Chains (`CLASS c DEFINITION: FINAL.` loses its colon through ABAP-FIX-003
  first): condition 2.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: CLASS ltcl_reader DEFINITION FOR TESTING DURATION SHORT RISK LEVEL HARMLESS FINAL.
after:  CLASS ltcl_reader DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.

before: CLASS lcl_buffer DEFINITION CREATE PRIVATE FINAL.
after:  CLASS lcl_buffer DEFINITION FINAL CREATE PRIVATE.

before: CLASS zcl_reader DEFINITION PUBLIC FINAL INHERITING FROM zcl_base CREATE PUBLIC.
after:  CLASS zcl_reader DEFINITION PUBLIC INHERITING FROM zcl_base FINAL CREATE PUBLIC.

before: CLASS lcl_util DEFINITION ABSTRACT INHERITING FROM lcl_base FRIENDS lcl_test.
after:  CLASS lcl_util DEFINITION INHERITING FROM lcl_base ABSTRACT FRIENDS lcl_test.

before: CLASS zcl_flights DEFINITION SHARED MEMORY ENABLED FINAL PUBLIC CREATE PRIVATE.
after:  CLASS zcl_flights DEFINITION PUBLIC FINAL CREATE PRIVATE SHARED MEMORY ENABLED.

before: " buffer of the reader
        CLASS lcl_buffer DEFINITION FINAL INHERITING FROM lcl_base. " local
after:  " buffer of the reader
        CLASS lcl_buffer DEFINITION INHERITING FROM lcl_base FINAL. " local
```

The comments of the last pair lead `CLASS` and trail the period; neither
token is in the range.

Not rewritten:

```abap
CLASS ltcl_a DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
                                              " in order: condition 4
CLASS ltcl_b DEFINITION FOR TESTING " test double
  FINAL.                                      " a comment in the range: condition 5
CLASS lcl_c DEFINITION FINAL ##NEEDED INHERITING FROM lcl_x.
                                              " a pragma: condition 3
CLASS lcl_d DEFINITION DEFERRED.              " condition 3
CLASS zcl_e DEFINITION LOCAL FRIENDS ltcl_e.  " condition 3
CLASS lcl_f DEFINITION FINAL CREATE PRIVATE CREATE PUBLIC.
                                              " rank 5 twice: condition 3
```

**Interaction.** ABAP-FIX-003 runs first. None with the other rules: no
other rule changes a `CLASS … DEFINITION` statement.

**Differences from ABAP Cleaner 1.29.2:**

* `pragma`: ABAP Cleaner reorders additions around a pragma and moves the
  pragma to the end (`CLASS c DEFINITION FINAL ##NEEDED INHERITING FROM x.`
  becomes `CLASS c DEFINITION INHERITING FROM x FINAL ##NEEDED.`); origami
  leaves the statement. Expected: 0.
* `comment`: ABAP Cleaner leaves a statement with any comment in front of
  its period; origami rewrites when no comment is attached to the range
  (`CLASS c DEFINITION " c` / `FINAL INHERITING FROM x.`). Expected: 0.
* `realign`: ABAP Cleaner puts additions on lines of their own; that is
  layout.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: all 403 statements ABAP Cleaner changes on the corpus, 377
  of them test classes (`FINAL` in front of `FOR TESTING`; `RISK LEVEL`
  in front of `DURATION`, in 205), the others with `INHERITING FROM` in
  front of `PUBLIC`, `ABSTRACT` or `FINAL`, `FINAL` in front of `CREATE`,
  `PUBLIC` first. Left by both: `DEFERRED`, `LOAD`, `LOCAL FRIENDS`,
  statements already in order.

### ABAP-FIX-017: Expectation in front of the actual value in `cl_abap_unit_assert` calls

ABAP Cleaner rule: `ASSERT_PARAMETER_ORDER` ("Standardize assertion
parameter order"). Options (`AssertParameterOrderRule.java`, lines 176 to
182): `ComparisonParamOrder`, `NumTextTableParamOrder` and
`ReturnCodeParamOrder`, each "expectation first" (the default), "actual
value first" or "keep as is", and `AssertClassName`, the name of a
project's own assert class with the same signatures (empty by default).
origami does what the defaults do: the expectation first in all three
groups of methods, and only in calls of `cl_abap_unit_assert`. Minimum
release: none; the output does not depend on the release.

**Pattern.** A statement is rewritten when all of these hold:

1. Its first token is the `WORD` `cl_abap_unit_assert` (any letter case),
   followed by a glued `SELECTOR` `=>`, a glued `WORD` M, one of the method
   names of the table, and the `(` of a call bracket B (section "Terms")
   glued to M. After the `)` of B follow only the tail and the period: the
   statement is a standalone call.
2. The statement contains no `COLON` and no `COMMA` token.
3. Inside B stand, optionally, a free `WORD` `EXPORTING` as the first token,
   then an assignment list (section "Terms") up to the `)` of B: the
   parameters, whose names are the formal parameters and whose values are
   the actual parameters. No name occurs twice (letter case ignored): a
   parameter passed twice (a syntax error) leaves the statement. No other
   free `EXPORTING`, `IMPORTING`, `CHANGING`, `RECEIVING` or `EXCEPTIONS`
   stands in B at depth 0.
4. The **lead parameters** of M are the names the table gives, in its
   order, that the call passes (names compared without regard to letter
   case). They are not the first parameters of the call in this order. The
   **new order** is the lead parameters in the order of the table, followed
   by the other parameters in their order in the input.

   | Methods | Lead parameters |
   |---|---|
   | `assert_equals`, `assert_equals_float`, `assert_differs`, `assert_char_cp`, `assert_char_np` | `exp`, `act` |
   | `assert_that`, `assume_that` | `exp`, `act`, `act_as_text` |
   | `assert_number_between` | `lower`, `upper`, `number` |
   | `assert_text_matches`, `assert_text_not_matches` | `pattern`, `text` |
   | `assert_table_contains`, `assert_table_not_contains` | `line`, `table` |
   | `assert_subrc`, `assert_return_code`, `assume_return_code` | `exp`, `act` |

5. The actual parameters of every two parameters whose order the new order
   reverses commute (section "Terms").
6. Call P the first parameter of the input whose position the new order
   changes and Q the last. No `PRAGMA` stands from the first token of P to
   the last token of Q, and no comment leads a token in this range.

**After.** The edit names the range from the name of P to the last token of
Q; its anchor is the name of P. Its sequence is the parameters of the range
in the new order, each with all its tokens, kept, with their own `glued`
flags (the name of each parameter is not glued, condition 3). `EXPORTING`
stays in front of the range.

```abap
cl_abap_unit_assert=>assert_equals( act = A exp = E ).
cl_abap_unit_assert=>assert_equals( exp = E act = A ).
```

Comments: a comment that trails a token of a parameter moves with that
parameter, as in ABAP Cleaner (`createTermFromLine`, lines 354 to 367): an
end-of-line comment behind `act = lv_a` stays behind it. Comment lines in
the range (a commented-out parameter between two that move) make condition
6 fail.

**Why the conditions.** Topic `ABAPCALL_METHOD_PARAMETERS`: "these
additions assign actual parameters `a1 a2...` to the formal parameters `p1
p2 ...`" by name, `p1 = a1 p2 = a2 ...`; the new order binds every actual
parameter to the same formal parameter, in the same addition. The
documentation fixes "the order of the additions", not the order of the
parameters within one; that the order within one addition is free is not
stated in so many words (see "Verification"), but the corpus does it in
both directions: of the calls ABAP Cleaner changes, 85 name `exp` in front
of `act` (with another parameter first) and most of the others `act` in
front of `exp`.

What the order does change is the order of evaluation. Topic
`ABENTYPING_ARITH_EXPR`: "The parameters are evaluated from left to right
(and from inside to outside) and the procedure is executed. A parameter
cannot be affected by the method itself but by the evaluation of a
preceding expression." In `act = lo_cut->get( ) exp = lv_exp` the call runs
before `lv_exp` is read; in the new order after it, and if the call changes
`lv_exp` the assertion compares another value. Which of two failing
parameters raises its error first changes as well. Condition 5 allows only
pairs whose order cannot matter: a constant is not changed by anything and
evaluating it does nothing; reading data objects has no side effect, and at
most one of the two can fail. Static attributes (`zcl_c=>attr`) count as
data objects: reading one can start the static constructor of its class,
but "The time of execution of the static constructor is not fixed" and
"Static constructors must be implemented so that they can be executed in
any order" (`ABAPCLASS-METHODS_CONSTRUCTOR`).

The rule does not depend on what `cl_abap_unit_assert` is or does: the
reordering is correct for a call of any method, and the class and method
names only select what ABAP Cleaner selects (`AssertParameterOrderRule`,
lines 36 and 73 to 89, and `executeOn`, lines 214 to 231, which looks at the
first token of the statement only). A local class of that name changes
nothing. Condition 1 takes standalone calls as ABAP Cleaner does; `CALL
METHOD` gets its brackets from ABAP-FIX-012 first. Condition 6 keeps comment
lines, often commented-out parameters, where they are, and pragmas next to
their neighbours.

**Excluded, and why:**

* Actual parameters that do not commute, mostly a call as `act` and a
  variable as `exp`: condition 5.
* Calls of a project's own assert class, of an alias, of a wrapper method
  or of a local helper: condition 1; none can be recognised from the
  tokens, and ABAP Cleaner takes them only through its option.
* Calls inside expressions (`lv_ok = xsdbool( … )` around a call), `CALL
  METHOD … EXPORTING` without brackets: condition 1.
* A comment line or a pragma in the range: condition 6.
* Chains: condition 2.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 ).
after:  cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count ).

before: cl_abap_unit_assert=>assert_equals( msg = 'wrong total' exp = 5 act = lo_cut->sum( ) ).
after:  cl_abap_unit_assert=>assert_equals( exp = 5 act = lo_cut->sum( ) msg = 'wrong total' ).

before: cl_abap_unit_assert=>assert_number_between( number = lv_n upper = 10 lower = 5 ).
after:  cl_abap_unit_assert=>assert_number_between( lower = 5 upper = 10 number = lv_n ).

before: cl_abap_unit_assert=>assert_subrc( act = lv_rc exp = 4 ).
after:  cl_abap_unit_assert=>assert_subrc( exp = 4 act = lv_rc ).

before: cl_abap_unit_assert=>assert_equals( EXPORTING act = <ls_line>-amount exp = lv_total ).
after:  cl_abap_unit_assert=>assert_equals( EXPORTING exp = lv_total act = <ls_line>-amount ).

before: cl_abap_unit_assert=>assert_equals( act = lv_a " actual
                                            exp = 1 ).
after:  cl_abap_unit_assert=>assert_equals( exp = 1 act = lv_a " actual
                                            ).
```

In the second pair the new order reverses `msg` against `exp` and against
`act`; `'wrong total'` is a constant, so both pairs commute, and the call in
`act` keeps its place after `exp`. The line breaks of the last pair are for
`format` to settle.

Not rewritten:

```abap
cl_abap_unit_assert=>assert_equals( act = lo_cut->get_total( ) exp = lv_total ).
                                                   " a call and a variable: condition 5
cl_abap_unit_assert=>assert_equals( act = <ls_a>-x exp = lr_b->y ).
                                                   " two fallible data objects: condition 5
cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count msg = 'm' ).
                                                   " in order: condition 4
cl_abap_unit_assert=>assert_equals(
*   msg = 'old message'
    act = lv_count exp = 3 ).                      " a comment line: condition 6
lo_assert->assert_equals( act = lv_count exp = 3 ). " another class: condition 1
```

**Interaction.** ABAP-FIX-008 runs first and may remove `EXPORTING`; the
rule takes the call with or without it. ABAP-FIX-012 turns `CALL METHOD
cl_abap_unit_assert=>assert_equals EXPORTING act = a exp = 1.` into a call
with brackets that this rule takes in the same pass. ABAP-FIX-020 turns a
concatenation in an actual parameter into a template with embedded
expressions; neither is a constant or a data object, so whether the
parameter commutes does not change. ABAP-FIX-018 and ABAP-FIX-019 run after
this rule and take `exp` and `act` in either order.

**Differences from ABAP Cleaner 1.29.2:**

* `side-effect`: ABAP Cleaner reorders parameters whose actual parameters do
  not commute. On the corpus 832 statements, nearly all a call as `act`
  with a data object as `exp`; in 150 of them `exp` is `abap_true` or
  `abap_false`, which the tokens cannot tell from a variable of that name.
* `own-class`: ABAP Cleaner's option `AssertClassName`; with its default
  (empty) it changes no other class. Expected: 0.
* `comment`: ABAP Cleaner also reorders across comment lines. Expected: 0.
* `pragma`: ABAP Cleaner moves a pragma in front of a parameter along with
  it. Expected: 0.
* `realign`: ABAP Cleaner aligns the parameters; that is layout.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: 3,804 statements; `assert_equals` (most), `assert_char_cp`,
  `assert_differs`, `assert_char_np`, `assert_text_matches`, with and
  without `msg`, `EXPORTING` kept, end-of-line comments moved with their
  parameter. Left by both: calls already in order, `CALL METHOD` without
  brackets, `assert_subrc( )` without parameters.

### ABAP-FIX-018: `assert_true` and `assert_false` instead of `assert_equals`

**Proof basis: released SAP class** (`CL_ABAP_UNIT_ASSERT`; section "Rules
that rest on a released SAP class"). The rule ships only after R1 and
tests T6 to T11 of that section have been run on a system with the
results stated there. They have been, with those results ("Results"
there).

ABAP Cleaner rule: `ASSERT_EQUALS_BOOLEAN` ("Use assert_true and
assert_false"), option `RemoveActIfOnlyParameter` ("Remove 'act =' if only
this parameter is passed", on by default, `AssertEqualsBooleanRule.java`,
line 60). origami does what the default does, in a restricted form.
Configuration: the ID in `rules`; the rule has no options. Minimum
release: none, as in ABAP Cleaner (see "Not verified" in "ABAP-FIX-018 and
ABAP-FIX-019: ABAP Cleaner side").

**Pattern.** A statement is rewritten when all of these hold:

1. Its first token is the `WORD` `cl_abap_unit_assert` (any letter case),
   followed by a glued `SELECTOR` `=>`, a glued `WORD` M `assert_equals`
   (any letter case) and the `(` of a call bracket B (section "Terms")
   glued to M. After the `)` of B follow only the tail and the period: the
   statement is a standalone call.
2. The statement contains no `COLON` and no `COMMA` token.
3. Inside B stand, optionally, a free `WORD` `EXPORTING` as the first token,
   then an assignment list (section "Terms") up to the `)` of B: the
   parameters. No name occurs twice (letter case ignored, a leading `!`
   ignored: `act` and `!act` are the same name), and no other free
   `EXPORTING`, `IMPORTING`, `CHANGING`, `RECEIVING` or `EXCEPTIONS` stands
   in B at depth 0 (as condition 3 of ABAP-FIX-017).
4. Every parameter name is one of `exp`, `act`, `msg`, `level` and `quit`
   (letter case ignored, a leading `!` ignored), and the call passes `exp`
   and `act`. A call that passes `tol` or `ignore_hash_sequence`, which
   `ASSERT_TRUE` and `ASSERT_FALSE` lack (R1), is left.
5. The value of `exp` is one token, the free `WORD` `abap_true` or
   `abap_false` (any letter case).
6. The value of `act` is a data object (section "Terms") with all of
   these:
   * its head is a name that does not start with `<`;
   * it holds no dereference: no `SELECTOR` `->` followed by a `WORD` that
     starts with `*` (`lr->*`, `lr->*-comp`);
   * no `WORD` of it contains `+` (an offset: `lv_x+1`);
   * it does not end in a glued bracket (a length: `lv_x(1)`, `lv_x+1(1)`);
   * the variable name of its head is neither `sy` nor `syst`.
7. No comment leads or trails a token that the edit removes (below), M
   included. A run of removed tokens is a sequence of removed tokens that
   stand next to each other in B. M itself belongs to no run of removed
   tokens, although the edit replaces it: N takes its place, glued, so M
   leaves no gap. The token after each run is not glued.
8. No statement of the file starts with the words `CLASS` and
   `cl_abap_unit_assert` (any letter case): the file defines no class of
   that name. Pragmas anywhere in front of the class name (before `CLASS`
   or between `CLASS` and the name) and a `COLON` between the two words are
   skipped, and the rest of the statement does not matter:
   `CLASS cl_abap_unit_assert DEFINITION …`, `… IMPLEMENTATION`, `…
   DEFINITION DEFERRED`, `CLASS ##X cl_abap_unit_assert DEFINITION
   DEFERRED.` and `CLASS: cl_abap_unit_assert …` all count.
9. No statement of the file declares the name `abap_true` or `abap_false`,
   and the file holds no `DEFINE` statement. Either name excludes the file,
   whichever constant the call uses: a file that declares `abap_false` is
   left whole even where its call passes `abap_true`. A statement declares
   the name when it holds a `WORD` whose text is the name (any letter case, a
   leading `!` ignored) and
   * the `WORD` is the word of an inline declaration (section "Terms"):
     `DATA(abap_true)`, `FINAL(abap_false)`; or
   * the statement's lead word (section ABAP-FIX-003, "Structure level") is
     one of `DATA`, `CLASS-DATA`, `CONSTANTS`, `STATICS`, `TYPES`,
     `RANGES`, `TABLES`, `NODES`, `PARAMETERS`, `SELECT-OPTIONS`,
     `ALIASES`, `METHODS`, `CLASS-METHODS`, `EVENTS`, `CLASS-EVENTS` and
     `FORM`, and the token before the `WORD` is not the `WORD` `VALUE` or
     `DEFAULT` (any letter case).

   So `DATA lv TYPE abap_bool VALUE abap_true.` and `METHODS m IMPORTING
   iv TYPE abap_bool DEFAULT abap_false.` declare nothing, while
   `CONSTANTS abap_true …`, `DATA: BEGIN OF abap_true, …`, `METHODS m
   IMPORTING !abap_true …`, `… RETURNING VALUE(abap_false) …`, `FORM f
   USING abap_true` and `ALIASES abap_true FOR …` do. The test is stricter
   than the language: a component or a type of that name, which hides no
   data object, counts as well.

**After.** One edit; its anchor is M. N is `assert_true` when the value of
`exp` is `abap_true` and `assert_false` when it is `abap_false`, written all
in upper case when M has no lower-case letter and all in lower case
otherwise (`Assert_Equals` gives `assert_true`). The removed tokens are M;
the name of `exp`, its `=` and its value; and, when the input passes
exactly `exp` and `act` and no `EXPORTING` stands in B, the name of `act`
and its `=` (the default of `RemoveActIfOnlyParameter`). In every other
case `act =` stays.
The range runs from M to the last removed token. Its sequence is N, a new
`WORD`, glued, followed by the tokens of the range that are not removed,
kept, in their input order and with their own `glued` flags.

```abap
cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ).
cl_abap_unit_assert=>assert_true( lv_is_json ).
```

M carries no comment: the tokens around it are glued. The comments of the
other removed tokens are excluded by condition 7, so every comment of the
statement stays on its token.

**Check (F.3).** The check does not use the edit's range. It verifies that
the edit's anchor is M and that the statement has one output statement.
From the input statement it reads the call of condition 1, whether
`EXPORTING` stands in B, and the parameters as pairs of a name and the
tokens of its value, and it tests conditions 2 to 9 on them. From the
output statement it reads the tokens up to the method name, the method
name, and the tokens of the call bracket that follows it. It accepts the
edit when all of these hold:

* the tokens in front of the method name, and the tokens from the closing
  bracket to the period, are those of the input, each with its kind, text
  and `glued` flag;
* the method name is N of "After", text for text, glued, and opens a call
  bracket;
* the output's call bracket holds exactly the tokens of B that "After" does
  not remove, in their input order, each with its kind, text and `glued`
  flag. So `EXPORTING` stands in the output exactly when it stands in the
  input; every parameter but `exp` keeps its name, its `=` and its value;
  and `act` stands without its name exactly when the input passes exactly
  `exp` and `act` and no `EXPORTING`.

**What the rewrite assumes.** The old call is
`assert_equals( exp = k act = v [msg = m] [level = l] [quit = q] )`, with k
the constant `abap_true` or `abap_false` and v a named data object; the new
call is `assert_true( v … )` or `assert_false( v … )` with the same `msg`,
`level` and `quit`. The two give the same test result, and both log a
failure with the same severity and the same flow control, when these
properties of `CL_ABAP_UNIT_ASSERT` hold (section "Rules that rest on a
released SAP class", where each is marked as documented or undocumented):

* U1: `cl_abap_unit_assert` names SAP's global class. Condition 8 excludes
  a local class of that name in the file.
* U2: `MSG`, `LEVEL` and `QUIT` mean the same in both methods (documented)
  and have the same types and defaults (R1).
* U3: `ASSERT_EQUALS` reports a failure exactly when `act` and `exp` differ
  (documented in substance: "Checks … if two objects are the same").
* U5: `ASSERT_TRUE` and `ASSERT_FALSE` have the input parameter `ACT`,
  non-optional, passed by value, typed completely as `ABAP_BOOL`, the
  optional `MSG`, `LEVEL` and `QUIT`, no other input parameter and no
  preferred parameter; they report a failure exactly when `ACT` is not
  `abap_true`, or not `abap_false` (undocumented; confirmed by R1 and tests
  T6 to T11, "Results").

**Why the conditions.** The argument, with the topics it rests on:

* The type of `act`. The tokens do not show it. Topic
  `ABENTYPING_CHECK_GENERAL`: the typing check applies to "The binding of
  named data objects to input … parameters"; "In assignments to completely
  typed … formal parameters, the technical properties of the data type of
  the assigned data object must correspond exactly to the typing"; the
  result "is independent of the pass by type"; and "In the case of
  completely typed field symbols and formal parameters of methods, the
  check is performed by the syntax check". With `ACT` typed `ABAP_BOOL`
  (U5), a `c LENGTH 1`, there are two cases. Either v has the technical
  type `c LENGTH 1` (`abap_bool`, `boolean`, `flag`, `xfeld`, `char1`, …),
  and the new call compiles and passes v unconverted; or it has another
  type, and the new call does not compile: the activation fails with a
  syntax error, a loud change, never a silent one. Condition 6 keeps the
  first case for every data object whose type is known statically: a field
  symbol (`<…>`) or a dereference (`->*`) can be typed generically, and
  "In the case of generically typed field symbols … the typing is only
  checked at the time of the assignment, that is, at runtime", which would
  turn a failing comparison into a runtime error. An offset or a length is
  excluded as well: with an offset or a length given by a variable
  (`lv_x+lv_off`, `lv_x(lv_len)`) the length of the substring is not known
  statically. A literal is excluded too
  (it follows the rules for literals as actual parameters,
  `ABENTYPING_LITERALS`, not those for named data objects); so is a call or
  an expression, whose result "is converted, if necessary, to the type of
  the input parameter" (`ABENTYPING_ARITH_EXPR`): a method that returns
  `'XY'` as a `string` fails `assert_equals( exp = abap_true … )`, and,
  converted to `'X'`, passes `assert_true( … )`. The type of the result is
  not in the file.
* The value. For v of type `c LENGTH 1` the old call fails exactly when v
  is not the value of k (U3), the new one exactly when v is not
  `abap_true`, or not `abap_false` (U5). These agree for every value of v,
  `abap_undefined` (`'-'`) and any other character included, if and only if
  U5 holds as stated: an `ASSERT_TRUE` that tested `IS NOT INITIAL` would
  pass `'-'`, which `assert_equals( exp = abap_true … )` fails. Tests T6 to
  T8 settle this; it is the property the rule most depends on.
* The constants. `abap_true` and `abap_false` are taken to be the constants
  of the type group `ABAP` (`'X'` and `' '`) that the class compares with.
  A data object of the same name would hide them:

  ```abap
  CONSTANTS abap_true TYPE abap_bool VALUE '-'.   " in the test class
  DATA lv TYPE abap_bool VALUE '-'.
  cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv ). " passes
  cl_abap_unit_assert=>assert_true( lv ).                          " fails
  ```

  Condition 9 excludes a file that declares one, and a file with a macro,
  whose body or arguments could declare one. A declaration the file does
  not hold is not seen: one in another include of the program, an
  attribute of a superclass, an interface constant reached through an
  alias declared elsewhere, a macro defined elsewhere. The corpus declares
  none.
  `space`, `' '`, `'X'` and `abap_undefined` are not taken (condition 5),
  as ABAP Cleaner does not take them: only the two words name the values
  the two methods test.
* System fields (condition 6). Topic `ABENUSE_ACTUAL_PARAMETERS_GUIDL`: "If
  the value of a system field changes implicitly within a procedure, the
  value of the parameter passed by reference, which refers to this system
  field, also changes." R1 shows that both methods take `ACT` by value, so
  this does not apply to them. The rule still leaves system fields: what
  `sy-subrc` holds at the call is the case of ABAP-FIX-019, and the corpus
  has no other system field as `act` (`act-system-field`, below).
* The other parameters. SAP Help, "Methods of Class CL_ABAP_UNIT_ASSERT":
  "All methods have the optional import
  parameters MSG, LEVEL, and QUIT with the same meaning"; R1 shows them with
  the same types and defaults in both methods (`LEVEL`
  `if_abap_unit_constant=>severity-medium`, `QUIT`
  `if_abap_unit_constant=>quit-test`; the page's "CRITICAL" and "METHOD"
  do not hold on SAP_BASIS 816), so a failure is logged with the same
  severity and ends the same unit (U2). `TOL` and `IGNORE_HASH_SEQUENCE`
  are parameters of `ASSERT_EQUALS` that SAP Help does not list and that
  `ASSERT_TRUE` and `ASSERT_FALSE` lack (R1); ABAP Cleaner keeps them and
  writes a call that does not compile (`assert_true( act = lv_flag tol = 1
  )`). Condition 4 admits only the five names, so such a call is left.
* The order of evaluation. The rewrite removes `exp = abap_true`, whose
  evaluation does nothing (a constant), and keeps every other actual
  parameter in its place, so the parameters are evaluated in the same order
  as before (`ABENTYPING_ARITH_EXPR`: "The parameters are evaluated from
  left to right").
* `act` without its name. Topic `ABAPCALL_METHOD_STATIC_SHORT`: in `meth(
  a )`, "The value of `a` is passed to the non-optional input parameter or
  to the preferred parameter", for a method with "exactly one non-optional
  input parameter `p` and any number of optional input parameters". By U5
  (R1: `ACT` is the only non-optional input parameter, and neither method
  has a preferred parameter) that parameter of `ASSERT_TRUE` and
  `ASSERT_FALSE` is `ACT`. With
  `EXPORTING` the short form does not exist (`meth( EXPORTING p = a )` is
  the long form), so `act =` stays.
* Standalone calls only (condition 1). The methods return a value
  (`assertion_failed TYPE abap_bool` in all four, R1); a call with
  `RECEIVING` or in an operand position is not rewritten, as ABAP Cleaner
  does not rewrite it. `CALL METHOD … EXPORTING` without brackets gets them
  from ABAP-FIX-012 first.
* Condition 7 keeps every comment on its token and every glued token
  glued to what it was glued to. Condition 8: a local class named
  `cl_abap_unit_assert` would hide the global one (U1); a local class in
  another include of the same program (a class pool's local types) is not
  seen. Condition 9: see "The constants" above.

What changes, by design: the text that ABAP Unit logs for a failure without
`msg`. `ASSERT_EQUALS` reports the two values, `ASSERT_TRUE` and
`ASSERT_FALSE` a text of their own (undocumented). This is the purpose of
the rule (Clean ABAP, "Use the right assert type").

**Excluded, and why:**

* `act` a method call, a functional expression, a table expression or a
  constructor expression: the conversion of its result, condition 6.
* `act` a field symbol, a dereference, an offset or a length: a typing
  check at run time or a length not known statically, condition 6. A
  literal: condition 6.
* `act` a system field: condition 6.
* `exp` any other value (`space`, `' '`, `'X'`, `abap_undefined`, a
  variable): condition 5.
* Parameters other than `exp`, `act`, `msg`, `level`, `quit` (`tol`,
  `ignore_hash_sequence`): condition 4.
* A comment or comment line on a removed token: condition 7.
* Chains, calls in expressions, `RECEIVING`: conditions 1 and 2.
* A file that defines a class `cl_abap_unit_assert`: condition 8.
* A file that declares `abap_true` or `abap_false`, or holds a `DEFINE`
  statement: condition 9.
* Calls of a project's own assert class or of a wrapper: condition 1.
* Macro bodies: verbatim (F.5).

What the rule cannot see: `act` named after a formal parameter of the
enclosing method that is typed generically (`TYPE any`, `TYPE simple`, …)
is checked at run time like a field symbol; a test method has no
parameters, a helper method may. On a value of another type than `c LENGTH
1`, such a call ends with a runtime error instead of a failed assertion.

**Examples.**

```abap
before: cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ).
after:  cl_abap_unit_assert=>assert_true( lv_is_json ).

before: cl_abap_unit_assert=>assert_equals( act = ls_result-valid exp = abap_false msg = 'must be invalid' ).
after:  cl_abap_unit_assert=>assert_false( act = ls_result-valid msg = 'must be invalid' ).

before: cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = lv_flag ).
after:  cl_abap_unit_assert=>assert_true( EXPORTING act = lv_flag ).

before: CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = ABAP_FALSE ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).
after:  CL_ABAP_UNIT_ASSERT=>ASSERT_FALSE( ACT = LV_FLAG QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).

before: cl_abap_unit_assert=>assert_equals( act = lo_cut->mv_done " after run
                                            exp = abap_true ).
after:  cl_abap_unit_assert=>assert_true( lo_cut->mv_done " after run
                                            ).
```

The comment of the last pair trails `lo_cut->mv_done`, which stays; the
line breaks are for `format` to settle.

Not rewritten:

```abap
cl_abap_unit_assert=>assert_equals( exp = abap_true act = lo_cut->is_valid( ) ).
                                                    " a call: condition 6
cl_abap_unit_assert=>assert_equals( exp = abap_true act = <lv_flag> ).
                                                    " a field symbol: condition 6
cl_abap_unit_assert=>assert_equals( exp = abap_true act = sy-batch ).
                                                    " a system field: condition 6
cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flags+1 ).
                                                    " an offset: condition 6
cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag tol = 1 ).
                                                    " tol: condition 4
cl_abap_unit_assert=>assert_equals( exp = abap_undefined act = lv_flag ).
                                                    " condition 5
lv_failed = cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag ).
                                                    " not standalone: condition 1
cl_abap_unit_assert=>assert_equals(
*   act = lv_old
    exp = abap_true act = lv_flag ).                " a comment line on exp: condition 7
```

**Interaction.** ABAP-FIX-008 runs first and may remove `EXPORTING`, so
that `act =` can go as well. ABAP-FIX-012 turns `CALL METHOD
cl_abap_unit_assert=>assert_equals EXPORTING …` into a call with brackets
that this rule takes in the same pass. ABAP-FIX-017 runs first and may put
`exp` in front of `act`; the rule takes either order and keeps the order it
finds. ABAP-FIX-019 never takes a statement this rule takes (its `exp` is a
number) and the other way round (`act = sy-subrc` is a system field). After
the rewrite no rule of this document matches the statement again: the
method is no longer `assert_equals`.

**Differences from ABAP Cleaner 1.29.2:**

* `act-expression`: ABAP Cleaner rewrites calls whose `act` is not a data
  object (condition 6). On the corpus 172 statements: 171 with a method
  call as `act` (`lo_cut->is_valid( )`, mostly predicate methods), 1 with a
  table expression.
* `act-generic`: `act` is a field symbol, a dereference, an offset or a
  length. 3 statements, field symbols.
* `act-literal`, `act-system-field`: a literal or a system field as `act`.
  Expected: 0.
* `parameter`: ABAP Cleaner keeps any other parameter (`tol`,
  `ignore_hash_sequence`) and writes a call that does not compile.
  Expected: 0.
* `comment`: ABAP Cleaner also rewrites when a comment is attached to the
  removed tokens; it moves an end-of-line comment behind the previous token
  and keeps comment lines (`AssertEqualsRuleBase.changeAssert`, lines 42 to
  59). Expected: 0.
* `local-class`: the file defines a class `cl_abap_unit_assert`. Expected: 0.
* `abap-constant`: the file declares `abap_true` or `abap_false`, or holds
  a `DEFINE` statement (condition 9). Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Letter case: ABAP Cleaner writes `cl_abap_unit_assert=>assert_true(` in
  lower case, the class name included; origami changes only the method name,
  in the case of M. The comparison does not see letter case.
* Same in both: 149 statements in 35 files, all with a named data object
  as `act`; 127 pass only `exp` and `act` (then `act =` goes as well), 22
  also `msg`, `level` or `quit`; none uses `EXPORTING`.

### ABAP-FIX-019: `assert_subrc` instead of `assert_equals`

**Proof basis: released SAP class** (`CL_ABAP_UNIT_ASSERT`; section "Rules
that rest on a released SAP class"). The rule ships only after R1 and
tests T1 to T5 of that section have been run on a system. If T1 or T2
shows that `assert_equals( … act = sy-subrc )` sees the 0 that the call
itself sets, the rewrite changes test results and the rule goes back to
"not planned" (ADR 0001). They have been run, and T1 and T2 show that it
sees the value in front of the call ("Results" there).

ABAP Cleaner rule: `ASSERT_EQUALS_SUBRC` ("Use assert_subrc instead of
assert_equals"), option `RemoveExpEqualsZero` ("Remove 'exp = 0'", on by
default, `AssertEqualsSubrcRule.java`, line 58). origami does what the
default does, in a restricted form. Configuration: the ID in `rules`; the
rule has no options. Minimum release: none, as in ABAP Cleaner.

**Pattern.** A statement is rewritten when all of these hold:

1. to 3. Conditions 1 to 3 of ABAP-FIX-018.
4. Every parameter name is one of `exp`, `act`, `msg`, `level` and `quit`
   (letter case ignored, a leading `!` ignored), and the call passes `exp`
   and `act`. A call that passes `tol` or `ignore_hash_sequence`, which
   `ASSERT_SUBRC` lacks (R1), is left; so is one that passes `symsg`.
5. The value of `act` is one token, the `WORD` `sy-subrc` (any letter
   case).
6. The value of `exp` is one token, a `WORD` of digits only (`0`, `4`,
   `16`, `00`) whose value is at most 2147483647, the largest value of type
   `i`. A larger number is a literal of type `p` and is left.
7. The value of `msg`, `level` and `quit`, where passed, is a constant or a
   data object (section "Terms").
8. No comment leads or trails a token that the edit removes, M included,
   and the token after each run of removed tokens is not glued (runs as in
   condition 7 of ABAP-FIX-018; M itself belongs to no run of removed
   tokens, because N takes its place, glued).
9. No statement of the file starts with the words `CLASS` and
   `cl_abap_unit_assert` (any letter case), read as condition 8 of
   ABAP-FIX-018 (pragmas anywhere in front of the class name are skipped).

**After.** One edit; its anchor is M. N is `assert_subrc`, written all in
upper case when M has no lower-case letter and all in lower case otherwise.
The removed tokens are M; the name of `act`, its `=` and its value; when
the value of `exp` is the `WORD` `0`, its text exactly `0`, the name of
`exp`, its `=` and its value (the default of `RemoveExpEqualsZero`; `exp =
00` stays); and, when then no parameter is
left, the `EXPORTING` of condition 3, if it stands. The range runs from M to
the last removed token, the sequence is N, a new `WORD`, glued, followed by
the tokens of the range that are not removed, kept, in their input order
and with their own `glued` flags.

```abap
cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).
cl_abap_unit_assert=>assert_subrc( ).

cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 ).
cl_abap_unit_assert=>assert_subrc( exp = 4 ).
```

The rule never writes the short form `assert_subrc( 4 )`: in the class's
signature (R1) `ACT` is the preferred parameter of `ASSERT_SUBRC`, so the
short form would pass 4 as `act` (ABAP Cleaner says the same,
`AssertEqualsSubrcRule.java`, lines 80 to 82).

**Check (F.3).** As for ABAP-FIX-018, without the edit's range: it
verifies that the anchor is M and that the statement has one output
statement; from the input statement it reads the call, `EXPORTING` and the
parameters, and tests conditions 2 to 9; from the output statement the
tokens up to the method name, the method name and the tokens of its call
bracket. It accepts the edit when the tokens in front of the method name
and from the closing bracket to the period are those of the input (kind,
text and `glued` flag); the method name is N of "After", text for text,
glued, and opens a call bracket; and that bracket holds exactly the tokens
of B that "After" does not remove, in their input order, each with its
kind, text and `glued` flag. So the output's parameters are the input's
without `act`, and without `exp` exactly when its value is the text `0`;
`EXPORTING` stands in the output exactly when it stands in the input and
the output passes a parameter; and the output bracket never holds a
positional value.

**What the rewrite assumes.** The old call is
`assert_equals( exp = n act = sy-subrc [msg = m] [level = l] [quit = q] )`
with n a number; the new one is `assert_subrc( [exp = n] [msg = m] [level
= l] [quit = q] )`. They give the same test result, and log a failure with
the same severity and flow control, when these hold (section "Rules that
rest on a released SAP class"):

* U1, U2 and U3 as for ABAP-FIX-018.
* U4: `ASSERT_SUBRC` checks the value that `sy-subrc` had in front of the
  call, against `EXP`, and reports a failure exactly when they differ;
  `ACT` is optional and defaults to that `sy-subrc`; `EXP` defaults to 0
  and is typed `SYSUBRC`. Documented: that the method checks `sy-subrc` and
  that `act` may be left out (SAP's own examples); undocumented, and
  confirmed by R1 and tests T3 to T5: the defaults and the typing.
* U6: `ASSERT_EQUALS` called with `act = sy-subrc` sees the value that
  `sy-subrc` had in front of the call, not the 0 the call sets. Not
  documented, and doubtful (below); confirmed by T1 and T2 ("Results").

**Why the conditions.**

* What the old call compares (U6). Topic `ABAPCALL_METHOD_STATIC_SHORT`:
  "Each method call sets the system field `sy-subrc` to 0 in the moment the
  method is called." Topic `ABENUSE_ACTUAL_PARAMETERS_GUIDL`: "Never use
  system fields as actual parameters - especially not for passing by
  reference", and topic `ABAPMETHODS_TESTING`: "To prevent inaccurate test
  results, the rule that no system fields are passed as actual parameters
  must be observed, especially for the `ASSERT` methods of the class
  `CL_ABAP_UNIT_ASSERT`. The special method `ASSERT_SUBRC` is only used for
  checking the return value." Whether `ASSERT_EQUALS` takes `ACT` by
  reference, and whether a value is copied before `sy-subrc` is set to 0,
  is not documented; R1 shows `ACT` passed by value, which does not say
  when the value is taken. If the old call sees 0, `assert_equals( exp = 0 act =
  sy-subrc )` passes whatever `sy-subrc` was and `assert_equals( exp = 4
  act = sy-subrc )` always fails; `assert_subrc` tests the real value, and
  the rewrite changes the result of the test. This is why T1 and T2 decide
  whether the rule exists. The corpus hinted that U6 holds: 15 of the 55
  statements expect 1, 4 or 16 (13 in open-abap, 2 in abapGit), and a test
  written so would always fail if `assert_equals` saw 0. T1 and T2 confirm
  it on SAP_BASIS 816.
* What the new call compares (U4). SAP Help, "Methods of Class
  CL_ABAP_UNIT_ASSERT": `ASSERT_SUBRC` "Requires a specific value of the
  return value sy-subrc". SAP Help, ABAP RAP, "Test Scenario Create +
  Validation": `COMMIT ENTITIES …` followed by
  `cl_abap_unit_assert=>assert_subrc( exp = 4 )`, "the method asserts that
  the system field sy-subrc contains the return value 4". So `ACT` can be
  left out and the method then tests `sy-subrc` as the statement before the
  call left it. That `EXP` defaults to 0, which lets `exp = 0` go, is seen
  only in the signature (R1, T4 and T5); the same page says that "All
  assert methods have the non-optional import parameter ACT (type: Any)",
  which SAP's own examples contradict for `ASSERT_SUBRC`, so the page is
  not exact about parameters.
* The other actual parameters (condition 7). Evaluating a constant or
  reading a data object does not set `sy-subrc`; a call or an expression in
  `msg` could (`msg = get_text( )` after a `READ TABLE` in `get_text`). In
  the old call `act = sy-subrc` has its place among the parameters; in the
  new one the default of `ACT` is taken at a moment the documentation does
  not state. With constants and data objects only, the moment does not
  matter. A fallible data object (a field symbol, a reference) fails while
  the parameters are passed in both calls, before either method runs.
* The expected value (condition 6). A number up to 2147483647 is a
  literal of type `i`; a larger one has type `p`, and passing it to `EXP`
  of `ASSERT_SUBRC` could fail the syntax check or end with a conversion
  error at run time instead of a failed assertion, so condition 6 leaves
  it. In
  its signature (R1) `EXP` of `ASSERT_SUBRC` is typed `SYSUBRC` (an `i`);
  `EXP` of `ASSERT_EQUALS` is of type "Any" (SAP Help, documented), so a
  number keeps its type `i` (`ABENTYPING_LITERALS`); `sy-subrc` is an `i`
  (topic `ABENSYSTEM_FIELDS`). So both calls compare two values of type `i`, equal
  exactly when the numbers are. A data object as `exp` (`lc_rc`) binds to
  `SYSUBRC` only with the technical type `i` (`ABENTYPING_CHECK_GENERAL`,
  see ABAP-FIX-018); of another type it makes the new call fail the syntax
  check, so it is excluded, and so are `sy-subrc` itself and character
  literals.
* `EXPORTING`. The addition is `EXPORTING p1 = a1 p2 = a2 ...`
  (`ABAPCALL_METHOD_PARAMETERS`), so `EXPORTING` without a parameter is no
  valid call. ABAP Cleaner leaves it and writes `assert_subrc( EXPORTING
  )`, which does not compile; the rule removes it with the last parameter.
* Parameters (condition 4), comments (condition 8), standalone calls
  (condition 1) and a local class (condition 9): as for ABAP-FIX-018.
  R1: `ASSERT_EQUALS` also has `tol` and `ignore_hash_sequence`, which
  `ASSERT_SUBRC` lacks, and `ASSERT_SUBRC` has `symsg`, which
  `ASSERT_EQUALS` lacks; ABAP Cleaner keeps all three. Condition 4 admits
  only the five, so such a call is left, and the rewrite never adds
  `symsg`. `MSG`, `LEVEL` and `QUIT` carry over unchanged (U2).
  ABAP-FIX-018's condition 9 is not needed here: the rule compares with no
  named constant.

What changes, by design: the text logged for a failure without `msg`.

**Excluded, and why:**

* `exp` not a number (`lc_rc`, `'4'`, `sy-subrc`, `-4`), or a number above
  2147483647: condition 6.
* `msg`, `level` or `quit` a call or an expression: condition 7.
* Another parameter (`tol`, `ignore_hash_sequence`, `symsg`): condition 4.
* `act` anything but `sy-subrc`, other system fields included: condition 5.
* A comment on a removed token: condition 8.
* Chains, calls in expressions, `RECEIVING`: conditions 1 and 2.
* A file that defines a class `cl_abap_unit_assert`: condition 9.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: cl_abap_unit_assert=>assert_equals( exp = 0 act = sy-subrc ).
after:  cl_abap_unit_assert=>assert_subrc( ).

before: cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 4 msg = 'not found' ).
after:  cl_abap_unit_assert=>assert_subrc( exp = 4 msg = 'not found' ).

before: cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 ).
after:  cl_abap_unit_assert=>assert_subrc( ).

before: cl_abap_unit_assert=>assert_equals( EXPORTING act = sy-subrc exp = 0 quit = if_abap_unit_constant=>quit-no ).
after:  cl_abap_unit_assert=>assert_subrc( EXPORTING quit = if_abap_unit_constant=>quit-no ).
```

Not rewritten:

```abap
cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = lc_not_found ).
                                                    " a data object: condition 6
cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 3000000000 ).
                                                    " type p: condition 6
cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 0 msg = get_text( ) ).
                                                    " a call: condition 7
cl_abap_unit_assert=>assert_equals( act = sy-tabix exp = 1 ).
                                                    " not sy-subrc: condition 5
cl_abap_unit_assert=>assert_equals( act = lv_subrc exp = 0 ).
                                                    " a variable: condition 5
```

**Interaction.** ABAP-FIX-008, 012 and 017 as for ABAP-FIX-018; ABAP-FIX-017
also orders `exp` and `act` of the result, which has at most `exp` of the
two. ABAP-FIX-018 never takes the same statement.

**Differences from ABAP Cleaner 1.29.2:**

* `exp-not-number`: ABAP Cleaner also rewrites when `exp` is a data object
  or `sy-subrc` (`assert_subrc( exp = sy-subrc )`), or a number above
  2147483647. Expected: 0.
* `side-effect`: ABAP Cleaner also rewrites when `msg`, `level` or `quit`
  holds a call or an expression. Expected: 0.
* `parameter`: ABAP Cleaner keeps `tol`, `ignore_hash_sequence` and
  `symsg`. Expected: 0.
* `exporting`: ABAP Cleaner leaves an `EXPORTING` without parameters
  (`assert_subrc( EXPORTING )`), a syntax error; origami removes it.
  Expected: 0.
* `comment`, `local-class`, `macro-body`: as for ABAP-FIX-018. Expected: 0.
* Letter case: as for ABAP-FIX-018.
* Same in both: 55 statements in 8 files, all with a number as `exp` (0 in
  40, 1 in 10, 4 in 4, 16 in 1) and no other parameter.

### ABAP-FIX-020: String template instead of a concatenation with `&&`

ABAP Cleaner rule: `STRING_TEMPLATE` ("Use string templates to assemble
text"). Options (`StringTemplateRule.java`, lines 100 to 105):
`StringTemplateCondition` ("Embed operands with |{ ... }|", default "if
result is shorter or equal"), `AlwaysConvertLiterals` (on),
`RequireOperandsOnSameLine` (off), `IgnoreMultiLineOperands` (on) and
`KeepControlCharsSeparate` (on). origami follows the defaults where they do
not depend on line breaks: it embeds operands when the concatenation holds
a text literal or a template, and keeps templates of control characters
apart. It does not work line by line, and it does not convert text
literals on their own (see "Why the conditions"). Minimum release: none.
String templates and `&&` came with the same release, 7.0 EhP2 (topic
`ABENNEWS-71-STRING_PROCESSING`; ABAP Cleaner: `REQUIRED_RELEASE_702`,
line 51), so the input already needs it.

**Terms of this rule.**

* A **chain** is a token sequence O1 `&&` O2 … `&&` On with n ≥ 2, where
  every `&&` is a free `WORD` `&&` that is not glued and every operand Oi
  is one of:
  * a **text literal**: a character literal or string literal that is not
    followed by a glued `(`;
  * a **template**: a `TEMPLATE_FULL`, or a `TEMPLATE_HEAD` with all
    tokens up to and including the `TEMPLATE_TAIL` that closes it (section
    "Terms", "Brackets");
  * a data object (section "Terms") whose next token is not glued, or is a
    period or comma: the data object is complete. Its first word is no
    reserved word and no constructor operator (`NEW`, `VALUE`, `CONV`,
    `CORRESPONDING`, `CAST`, `REF`, `EXACT`, `REDUCE`, `FILTER`, `COND`,
    `SWITCH`), in any letter case: `a && COND #( … )` is no chain. The
    constructor operators are compared by the text of the word alone, so
    a data object named `value` or `ref` (`value-x && 'a'`) is no operand
    either.

  A character or string literal that is not followed by a glued `(` is
  always a text literal, never a data-object operand, although the section
  "Terms" counts it as a data object too; with a glued `(` it is a text
  symbol, a data-object operand.

  The first token of O1 is not glued. The token in front of O1 and the
  token after On are not the `WORD` `&&` or `&`: a chain is never part of
  a longer one and never touches the literal operator. A concatenation
  with any other operand (a call, a table expression, a constructor
  expression) is no chain.
* The **embedded expressions** of a template are the token sequences
  between its parts (`TEMPLATE_HEAD`, `TEMPLATE_MIDDLE`, `TEMPLATE_TAIL`).
* The **text** of a text literal is the characters between its delimiters,
  each doubled delimiter (two quotes, two backquotes) read as one, without
  the trailing blanks of a character literal, and then with `\`, `|`, `{`
  and `}` each preceded by `\`. The **text** of a template part is its
  token text without its first and last character.
* A text is **control-only** when it consists of blanks and the escape
  sequences `\n`, `\r` and `\t` only, with at least one escape sequence:
  a text of blanks only, and the empty text, are not control-only.
* Two neighbouring operands are **kept apart** when both are text literals
  or templates and the text facing the other one is control-only: the text
  of the left operand's last part (a text literal's text, a
  `TEMPLATE_FULL`'s or `TEMPLATE_TAIL`'s text) or of the right operand's
  first part (a text literal's text, a `TEMPLATE_FULL`'s or
  `TEMPLATE_HEAD`'s text).
* The **runs** of a chain are its operands split between every two
  neighbours kept apart. A run is **embedding** when it has two or more
  operands and one of them is a data object or a template with an embedded
  expression. A run of one operand is never rewritten: a template on its
  own (`|{ a }\n|` kept apart from the `'b'` behind it) would be written
  as it is, in every pass (F.8).

**Pattern.** A chain C is rewritten when all of these hold:

1. Its statement is an expression statement (section "Terms") whose first
   token is not in keyword position with the word `DELETE` or `MODIFY`; if
   that word is `INSERT`, the statement contains the free `WORD`s `INTO`
   and `TABLE` as adjacent tokens at depth 0. The statement contains no
   `COLON` and no `COMMA` token.
2. C does not lie inside a template: no `TEMPLATE_HEAD` or
   `TEMPLATE_MIDDLE` in front of C is closed after it.
3. At least one operand of C is a text literal or a template, and at least
   one run is embedding.
4. Every embedded expression of a template operand of C is one data object,
   and no text literal of C contains a character below U+0020. This holds
   for every operand of C, also in the runs that are not rewritten.
5. Of the operands of C that are data objects or constants and the data
   objects of the embedded expressions of its templates, every two commute
   (section "Terms"); again in all runs of C, not only the rewritten ones.
6. No `PRAGMA` stands in C. This follows from the definition of a chain and
   condition 4 (a pragma is no operand and no `&&`, and an embedded
   expression that holds one is no data object); it is stated for the
   check.
7. For every embedding run (the runs the edits below write), no comment is
   attached to a token from the run's first to its last token, with two
   exceptions: comments that lead the run's first token when that token is
   a text literal or a template part, and comments that trail the run's
   last token when that token is a text literal or a template part. A
   comment that leads a data object at the start of the run (a comment
   line in front of `lv_a` in `lv_a && 'x'`), or trails one at its end,
   leaves the whole chain as written.
8. Every template the edits for C would write is at most 120 characters
   long: the sum of the text lengths of the edit's sequence plus one for
   every item after the first that is not glued. If one of them is longer,
   no run of C is rewritten.

**After.** One edit for every embedding run R. It names the range from the
first to the last token of R; its anchor is R's first token. It writes one
template that holds, in the order of R, the texts of R's text literals and
template parts, and as embedded expressions the data-object operands of R
and the embedded expressions of its templates. Its sequence is:

1. a new token `|` + t0 + `{`, or `|` + t0 + `|` when the template has no
   embedded expression; t0 is the text in front of the first embedded
   expression (the texts of consecutive text literals and template parts
   joined, possibly empty);
2. for each embedded expression: its tokens, kept, the first not glued, the
   others with their own flags; then a new token `}` + ti + `{`, or `}` + ti
   + `|` after the last one, where ti is the text up to the next embedded
   expression or to the end of R.

The first new token has the `glued` flag of R's first token; every other
new token is not glued. The `&&` tokens of R, its text literals and the
parts of its templates are removed. Runs that are not embedding stay as
they are, and so does every `&&` between two runs.

```abap
lv_x = 'a  ' && lv_b && `c `.            lv_x = |a{ lv_b }c |.
lv_x = |{ lv_a }-| && lv_b.              lv_x = |{ lv_a }-{ lv_b }|.
lv_x = lv_a && |\n| && 'b'.              lv_x = |{ lv_a }\n| && 'b'.
```

In the first line the range runs from `'a  '` to `` `c ` ``; the sequence
is the new `|a{`, `lv_b` kept and the new `}c |`. In the last line
`|\n|` and `'b'` are kept apart; the run `lv_a && |\n|` is rewritten and
the run `'b'` is not embedding.

Comments: those that lead R's first token lead the first new token, those
that trail R's last token trail the last new token (section "Comments of
removed and moved tokens"). A comment line in front of a statement stays
in front of it.

**Why the conditions.** Topic `ABENNEWS-71-STRING_PROCESSING`: "A string
expression is either a string template or a concatenation with operator
`&&`." Topic `ABAPCOMPUTE_STRING`: "The result of a string expression is a
character string." Both forms are string expressions with the same result
type, so the rewrite fits every operand position the concatenation stood
in. The text of the result:

* Data objects. Topic `ABENSTRING_OPERATORS`: "In the case of
  character-like operands with a fixed length, trailing blanks are
  ignored. An operand that does not have a character-like data type is
  regarded implicitly as an embedded expression of a string template and
  formatted as a text string before the concatenation in accordance with
  the associated predefined format", and "The operand `operand` must be
  elementary." Topic `ABENSTRING_TEMPLATES_PREDEF_FORMAT`: "For
  character-like data types with fixed lengths (`c` and `n`) and the
  date/time types (`d`, `t`), the content is passed ignoring trailing
  blanks. The content of text strings with the type `string` is passed
  completely", and "no formatting is applied to the data types `d` and `t`
  and no separators are inserted". So `x` in a concatenation and `{ x }` in
  a template give the same text for every type `x` can have: without
  trailing blanks for `c`, `n`, `d` and `t`, completely for `string`, and
  in the same predefined format for every other type. Enumerated objects
  are not character-like and are formatted as embedded expressions in both
  (`ABAPCOMPUTE_STRING`).
* Text literals. Topic `ABENSTRING_TEMPLATES`: "For purely literal content,
  [`|...| && |...|`] are the same as `` `...` && `...` ``. However, they are
  different to … `'...' && '...'` … In the third case, trailing blanks are
  ignored." Topic `ABENSTRING_TEMPLATES_LITERALS`: a literal text
  "represents the exact character string it displays"; "blanks in string
  templates are always significant"; `|`, `{`, `}` and `\` are written
  with the escape character `\`. Hence the text of a text literal: the
  trailing blanks of a character literal go, a string literal keeps all,
  and the four special characters are escaped. Condition 4 leaves a
  literal with a tab or another control character, which the documentation
  does not describe in literal text.
* Templates. Their parts and embedded expressions are taken over in order;
  `|...| && |...|` and the joined template are the same string
  (`ABENSTRING_TEMPLATES`).

What the documentation does not state is the order in which `&&`
evaluates its operands. Topic `ABENSTRING_TEMPLATES_EXPRESSIONS`: "The
embedded expressions in a string template are evaluated from left to
right. If functional methods are specified, they are executed during the
analysis", and "Unlike arithmetic expressions and bit expressions,
embedded functional methods are not executed before the entire expression
is evaluated." A concatenation of a variable and a method that changes it
could therefore give another text as a template. Conditions 4 and 5 make
the order irrelevant: no operand calls anything, and the data objects
commute. The same holds for a variable appended to itself: topic
`ABENSTRING_EXPR_PERFO` lists `str = |{ str }...{ dobj1 }...|` with data
objects among the forms optimised like `str &&= dobj1 && dobj2`, so the
rewrite of `rv = rv && x` keeps the optimisation.

Condition 1: in ABAP SQL `&&` concatenates SQL operands (`ABENSQL_STRING`),
and templates are not SQL; `DELETE` and `MODIFY` have SQL forms the tokens
do not tell apart from the forms for internal tables, `INSERT` its form
for internal tables with `INTO TABLE`. Macro calls are no expression
statements. Condition 2: ABAP Cleaner leaves a concatenation that is the
embedded expression of a template, since a template inside a template is
harder to read (lines 126 to 133); origami leaves every chain inside a
template. Condition 3 is ABAP Cleaner's default "if result is shorter or
equal", which embeds operands only when the line holds a literal or a
template (lines 228 to 247). Runs and control characters are its
`KeepControlCharsSeparate` (lines 344 to 361).

Lines. ABAP Cleaner works on each line of a concatenation on its own (lines
183 to 214): it joins only what stands on one line, and it converts text
literals on their own (`AlwaysConvertLiterals`). origami's rule cannot
depend on line breaks: `fix` formats its result, the formatter joins the
lines of a statement that fits (ABAP-WIDTH-001), and a second run would
then join what the first left apart (F.8). The rule therefore takes the
whole chain, whatever its line breaks. It leaves the runs that hold text
only: joining them gains nothing but removes the author's line structure,
and the documentation recommends a text string literal over a template
that holds literal text only, "for performance reasons"
(`ABENSTRING_TEMPLATES_LITERALS`). Condition 8 bounds the result:
"The maximum line width of an ABAP program is restricted to 255
characters" (`ABENLINE_WIDTH_GUIDL`), "A string template that starts with
`|` must be closed with `|` within the same line of source code. The only
exceptions to this rule are line breaks in embedded expressions"
(`ABENSTRING_TEMPLATES`), and `format` never splits a template. A chain
that would give a longer template than 120 characters, the default line
width, stays as written.

Conditions 6 and 7 ask for what section "Comments of removed and moved
tokens" needs: a pragma cannot keep its neighbours when the operands around
it become one token, and a comment inside the range would end up inside
the template or on another token.

**Excluded, and why:**

* Concatenations with a call, a table expression, a constructor expression
  or another operand that is no text literal, template or data object (`'x'
  && lo_obj->get( )`): no chain. Templates with an embedded expression that
  is not one data object (`|{ lv_a WIDTH = 5 }|`, `|{ get( ) }|`):
  condition 4.
* Data objects that do not commute (`<ls_a>-x && ':' && <ls_b>-y`, two
  offsets `lv_date+0(4) && '-' && lv_date+4(2)`): condition 5.
* Concatenations without a text literal or template (`lv_a && lv_b`), and
  runs of text only (`'a' && 'b'`): condition 3.
* Concatenations inside a template, next to the literal operator `&`, in
  ABAP SQL, in `DELETE` and `MODIFY`, in macro calls: conditions 1 and 2
  and the definition of a chain.
* A pragma in the chain, a comment inside a rewritten run: conditions 6
  and 7.
* A template longer than 120 characters: condition 8.
* Chains of statements (`x = 'a' && b, …` after a colon): condition 1.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: lv_text = 'Name: ' && ` ` && lv_name.
after:  lv_text = |Name: { lv_name }|.

before: lv_url = mv_base && `/items/` && lv_id && '?x=1'.
after:  lv_url = |{ mv_base }/items/{ lv_id }?x=1|.

before: lv_key = ls_key-bukrs && '|' && ls_key-belnr.
after:  lv_key = |{ ls_key-bukrs }\|{ ls_key-belnr }|.

before: rv_html = rv_html && |<td>{ lv_cell }</td>|.
after:  rv_html = |{ rv_html }<td>{ lv_cell }</td>|.

before: lv_x = 'a\b{c}' && <ls_line>-name && 'Total'(001).
after:  lv_x = |a\\b\{c\}{ <ls_line>-name }{ 'Total'(001) }|.

before: lv_x = `first ` && lv_a
            && `second ` && lv_b.
after:  lv_x = |first { lv_a }second { lv_b }|.
```

In the first pair `'Name: '` loses its trailing blank and `` ` ` `` keeps
its own. In the fifth the text symbol is a data object, embedded, and
`<ls_line>-name` is the only fallible data object. The last pair shows the
tokens; the edit keeps the line break in front of the kept `lv_b`, which
then stands inside the embedded expression (`|first { lv_a }second {` /
`lv_b }|`, allowed there, `ABENSTRING_TEMPLATES`). That line break is
layout, for `format` to settle.

Not rewritten:

```abap
lv_x = lv_a && lv_b.                          " no text literal: condition 3
lv_x = 'x' && lo_obj->get( ).                 " a call: no chain
lv_x = <ls_a>-x && ':' && <ls_b>-y.           " two fallible data objects: condition 5
lv_x = 'a' & 'b' && lv_c.                     " next to the literal operator
lv_x = `abc` && `def`.                        " text only: condition 3
SELECT carrid && '_' && carrname AS name FROM scarr INTO TABLE @DATA(lt_names).
                                              " ABAP SQL: condition 1
```

**Interaction.** ABAP-FIX-001 and ABAP-FIX-007 run first and touch
neither `&&`, literals nor templates: ABAP-FIX-001 replaces comparison
operators, ABAP-FIX-007 removes brackets around logical expressions; in
`IF lv_a && 'x' EQ lv_b.` the first writes `=` and this rule the template,
each in its own step. Every template this rule writes has an embedded
expression, so it is no constant; ABAP-FIX-017 treats it as any other
expression. A chain
as the value of a component in `VALUE` is an expression for ABAP-FIX-021,
before and after.

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone):

* `text-only`: ABAP Cleaner converts text literals on their own and joins
  runs of text only (`'a' && 'b'` becomes `|ab|`, `'a'` alone in a line of
  a longer chain becomes `|a|`); origami leaves them. On the corpus 183 statements,
  many of them JSON and XML assembled from literals over many lines.
* `call`: ABAP Cleaner embeds calls, table expressions and constructor
  expressions, and templates with such embedded expressions or formatting
  options; origami leaves the chain. On the corpus 106. A statement with
  such a concatenation has this key also when origami rewrites another
  chain in it.
* `long`: origami leaves a chain whose template would be longer than 120
  characters; ABAP Cleaner converts it line by line. On the corpus 37.
* `multi-line`: ABAP Cleaner converts each line of a chain on its own and
  keeps `&&` between the lines; origami writes one template for the chain.
  On the corpus 18 statements both rewrite, and 72 that only origami
  rewrites (ABAP Cleaner leaves them because each of their lines holds one
  operand only, mostly one template).
* `can-fail`: data objects that do not commute (condition 5). On the
  corpus 16.
* `comment`: ABAP Cleaner rewrites across comments; origami leaves the
  chain (condition 7). On the corpus 2.
* `embedded`: ABAP Cleaner rewrites a chain inside a template when the
  chain is not the embedded expression itself (`|{ COND #( WHEN … THEN `a`
  && lv ) }|`); origami leaves it. On the corpus 2.
* `out-of-scope`: ABAP Cleaner also rewrites in `DELETE … WHERE` for
  internal tables. On the corpus 1.
* `control-char`: a text literal with a character below U+0020 (condition
  4). Expected: 0.
* `empty-literal`: ABAP Cleaner leaves a chain of one data object and an
  empty text literal (``<ref> && `` ``, an idiom to get a string); origami
  writes `|{ <ref> }|`. The key is assigned when the chain as written has
  exactly two operands, one of them a text literal with the empty text,
  and ABAP Cleaner left the statement unchanged. On the corpus 1
  (`open-abap`, `kernel_call_transformation.clas.locals_imp.abap`).
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 1.
* Same in both: 461 statements; assignments, actual parameters of calls,
  `APPEND`; character and string literals with trailing blanks, quotes
  and `|`, `{`, `}`, `\`; text symbols, field symbols, components,
  `->` and `=>`; templates joined with their neighbours; templates of
  control characters kept apart. Left by both: concatenations without a
  text, inside templates, next to `&`, in ABAP SQL.

### ABAP-FIX-021: Component values common to all rows of `VALUE` in front of the rows

ABAP Cleaner rule: `VALUE_STATEMENT` ("Shorten VALUE statements"). Options
(`ValueStatementRule.java`, lines 103 to 109): `MoveIntegerLiterals`,
`MoveFloatLiterals`, `MoveStringLiterals`, `MoveIdentifiers` and
`MoveComplexExpressions` (all on), `MoveMethodCalls` (off, "could change
behavior if methods with side effects are called") and
`SkipIfRowsCommentedOut` (on). origami moves literals and data objects, not
other expressions (see "Why the conditions"), never method calls, and
skips commented-out rows as the default does. Minimum release: none, as
ABAP Cleaner (line 48: the short form "was immediately available with the
VALUE constructor operator"); the input already has `VALUE`.

**Pattern.** A `VALUE` expression, at a free `WORD` `VALUE` called V, is
rewritten when all of these hold:

1. The statement is an expression statement (section "Terms") and
   contains no `COLON` and no `COMMA` token.
2. V is followed by a `WORD` T that is not glued (`#` or a type) and the
   `(` B glued to T, with the `)` that closes it.
3. The **rows** are the `(` tokens inside B at depth 0 (counted from the
   token after B) that are not glued, each with the `)` that closes it.
   There are two or more. No free `WORD` `FOR` stands at depth 0 in front
   of the first row R1. Between two rows stands nothing or an assignment
   list (section "Terms"), after the last row only the `)` of B.
4. The tokens inside each row are an assignment list in which no name
   occurs twice (letter case ignored); a component named twice in a row (a
   syntax error) leaves the expression.
5. No comment of `*` syntax is attached to a token inside B, the `)` of B
   included, whose text, after its leading `*` characters and blanks,
   starts with `(` (a commented-out row; a commented-out last row leads the
   `)` of B).
6. An assignment `c = x` of R1 is **common** when every other row has an
   assignment with the same name (letter case ignored) whose value has as
   many tokens as x, of the same kinds, with the same texts (`WORD`s
   compared without regard to letter case, all other tokens byte for byte)
   and the same `glued` flags. A common assignment is **moved** when x is
   a data object (section "Terms") and:
   * if x is not a constant, no token sequence of B may run code: every
     token from the token after B to its `)` is read, the rows, the outside
     assignments between them and in front of R1, and `BASE` and `LET`
     included (`VALUE #( d = lines( lt ) ( a = lv_a ) ( a = lv_a ) )` is
     not rewritten);
   * if x is fallible, every assignment in front of c's assignment in each
     row has a constant as value.

   A token sequence **may run code** when it contains the free `WORD`
   `NEW`, or a call bracket (section "Terms") whose `(` is glued to a
   `WORD` that does not directly follow a free `WORD` `VALUE`, `CONV`,
   `CORRESPONDING`, `CAST`, `REF`, `EXACT`, `REDUCE`, `FILTER`, `COND` or
   `SWITCH`. Built-in functions count as code: the tokens do not tell
   `lines( lt )` from a method.
7. At least one assignment of R1 is moved. The **removed** assignments are
   the assignments of the other rows with the names of the moved ones.
8. No comment is attached to a token of a moved or removed assignment, and
   no `PRAGMA` is among them. The token after each removed assignment is
   not glued. The clause on pragmas follows from conditions 4 and 6 (a name
   is directly followed by its `=`, a data object contains no pragma, and a
   removed value has the tokens of the moved one); it is stated for the
   check.

**After.** The edit names the range from the `(` of R1 to the last token of
the last removed assignment, which lies in the last row; its anchor is the
`(` of R1, the first token of the range. Its sequence is, in this order:

1. the moved assignments, in the order of R1, each with all its tokens,
   kept, with their own `glued` flags (a name is not glued);
2. every other token of the range in the order of the input, kept, with its
   own flag, except the moved and the removed assignments.

```abap
VALUE #( ( a = 1 b = 2 ) ( a = 1 b = 3 ) ).       VALUE #( a = 1 ( b = 2 ) ( b = 3 ) ).
VALUE #( BASE t ( b = 2 a = 1 ) ( a = 1 b = 3 ) ). VALUE #( BASE t a = 1 ( b = 2 ) ( b = 3 ) ).
VALUE #( ( a = 1 ) ( a = 1 ) ).                    VALUE #( a = 1 ( ) ( ) ).
```

A row whose assignments all move becomes `( )`. A `VALUE` expression that
qualifies is left in this step whenever an earlier `VALUE` expression of
the statement (one whose V comes first) qualifies on its own and its range
overlaps or touches this one's range (one inside a row of the other). This
holds along a chain of overlaps as well: when A overlaps B and B overlaps
C, but A does not overlap C, only A is rewritten in this pass; B and C are
left, and a later pass (F.7) takes what still qualifies then.

**Why the conditions.** Topic `ABENVALUE_CONSTRUCTOR_PARAMS_LSPC`, "Short
Form for Structured Line Types": `VALUE dtype|#( [let_exp] [BASE itab]
col1 = dobj11 ... ( col2 = dobj12 col3 = dobj13 ... ) ( col2 = dobj22 col3
= dobj23 ... ) ... )` "has the same semantics as" `VALUE dtype|#(
[let_exp] [BASE itab] ( col1 = dobj11 ... col2 = dobj12 col3 = dobj13 ... )
( col1 = dobj11 ... col2 = dobj22 col3 = dobj23 ... ) ... )`. "Values can be
assigned to individual structure components outside of the inner
parentheses. An assignment of this type applies to all subsequent inner
parentheses until the next assignment is made to the corresponding
component. Assignments outside of the inner parentheses must be followed
by at least one inner parenthesis. Since a component cannot be assigned a
value more than once in the construction of a structure, a component that
has been assigned a value outside of the inner parentheses can no longer
be listed in an inner parenthesis." So the rewrite is the documented
equivalence read from right to left, for a component that every row
assigns the same data object: placed in front of R1 it applies to every
row, and no outside assignment of the same component can stand between the
rows, since the later rows list it (that would be a syntax error). The
example of the same topic, `VALUE #( sign = 'I' option = 'BT' ( low = 1
high = 10 ) … )`, and `VALUE t_itab( ( ) ( 1 ) … )` (an initial row) show
the forms the rewrite writes.

The documentation states the equivalence for data objects (`dobj11`), and
places the outside assignments first in each row. Three differences remain
that the conditions handle:

* Expressions. Whether a value after an outside `=` is evaluated once or
  once per row is not documented; for a method call ABAP Cleaner itself
  warns that moving it "could change behavior". Condition 6 moves data
  objects only, constants among them.
* The order within a row. In the input `c = x` may stand behind other
  assignments; the documented long form evaluates it first. If x is not a
  constant and a value of the expression may run code, that code could
  change x before or after it is read; condition 6 then leaves it. If x is
  fallible, only constants may stand in front of it, so that no other
  failure comes first.
* The target. Topic `ABENVALUE_CONSTRUCTOR_PARAMS_ITAB`: the target table is
  initialised or set to `BASE` first, and "Then, `line_spec` data is then
  evaluated and inserted directly into the target table." A data object
  that reads the target sees the rows inserted so far; the rule rests on
  the documented "same semantics" here, see "Verification".

Condition 3: the documentation shows the short form with `LET` and `BASE`,
not after `FOR`; ABAP Cleaner moves assignments behind `FOR` (`VALUE #( FOR
i = 1 UNTIL i > 2 a = i b = 1 ( ) ( ) )`), origami does not. Rows of `LINES
OF` and rows with an elementary line type (`( 1 )`) are no assignment lists
(condition 4); ABAP Cleaner leaves them too (lines 184 to 190). Condition 5
is `SkipIfRowsCommentedOut` (lines 131 to 149): a row in a comment no longer
agrees when it is commented in again. Condition 1 keeps macro calls, whose
arguments are text for the macro body. Condition 8 asks for what section
"Comments of removed and moved tokens" needs, and keeps `)` from being
glued to a `(` (`()`).

**Excluded, and why:**

* Values that are no data object (`VALUE #( )`, `CORRESPONDING #( … )`,
  `a + b`, `lt[ 1 ]-x`, calls): condition 6.
* Data objects that are no constants, in a `VALUE` in which any token
  sequence may run code, in a row, between rows, in front of the rows,
  after `BASE` or in `LET`: condition 6.
* Rows after `FOR`, rows that are not assignment lists, fewer than two rows:
  conditions 3 and 4.
* Commented-out rows, comments on the assignments that move or go, pragmas
  among them: conditions 5 and 8.
* Values that differ in letter case inside a literal (`'x'` and `'X'`):
  condition 6.
* Macro calls, chains: condition 1. Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: lt_range = VALUE #( ( sign = 'I' option = 'EQ' low = 'A' ) ( sign = 'I' option = 'EQ' low = 'B' ) ).
after:  lt_range = VALUE #( sign = 'I' option = 'EQ' ( low = 'A' ) ( low = 'B' ) ).

before: lt_seats = VALUE #( ( carrid = lv_carrier seatsmax = 100 ) ( carrid = lv_carrier seatsmax = 200 ) ).
after:  lt_seats = VALUE #( carrid = lv_carrier ( seatsmax = 100 ) ( seatsmax = 200 ) ).

before: lt_x = VALUE #( BASE lt_x ( b = 2 a = 'X' ) ( a = 'X' b = 3 ) ).
after:  lt_x = VALUE #( BASE lt_x a = 'X' ( b = 2 ) ( b = 3 ) ).

before: lt_x = VALUE #( ( a = 1 b = 2 ) d = 7 ( a = 1 b = 3 ) ).
after:  lt_x = VALUE #( a = 1 ( b = 2 ) d = 7 ( b = 3 ) ).

before: lt_x = VALUE #( ( a = 1 ) ( a = 1 ) ).
after:  lt_x = VALUE #( a = 1 ( ) ( ) ).
```

Not rewritten:

```abap
lt_x = VALUE #( ( a = lv_a b = get( ) ) ( a = lv_a b = get( ) ) ).
                                         " lv_a is no constant, get( ) may run code
lt_x = VALUE #( ( a = VALUE #( ) b = 1 ) ( a = VALUE #( ) b = 2 ) ).
                                         " no data object: condition 6
lt_x = VALUE #( FOR i = 1 UNTIL i > 2 ( a = i b = 1 ) ( a = i b = 1 ) ).
                                         " FOR: condition 3
lt_x = VALUE #( ( a = 'x' b = 2 ) ( a = 'X' b = 3 ) ).
                                         " different literals: condition 6
lt_x = VALUE #( ( a = 1 b = 2 )
*               ( a = 2 b = 3 )
                ( a = 1 b = 4 ) ).       " a commented-out row: condition 5
```

**Interaction.** ABAP-FIX-003 runs first. ABAP-FIX-020 turns a
concatenation in a value into a template, which is no data object; such a
value stays in its rows before and after. The rule repeats itself in the
next pass for a `VALUE` inside a row of one rewritten before.

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone):

* `call`: ABAP Cleaner moves a data object that is no constant out of the
  rows although a value of the expression may run code (`%control-x =
  if_abap_behv=>mk-on` next to `flightdate = cl_abap_context_info=>
  get_system_date( ) + 10`); origami leaves that assignment. On the corpus
  9.
* `expression-value`: ABAP Cleaner also moves values that are expressions
  (`%control = VALUE #( … )`, `t100 = CORRESPONDING #( … )`). On the corpus
  7.
* `comment`: comments on the assignments that move or go (condition 8). On
  the corpus 1.
* `row-comment`: an end-of-line comment behind the last assignment that
  stays in a row is attached to that assignment's last token and stays
  there, inside the row; ABAP Cleaner writes it behind the `)` of the
  row. The tokens are the same in both. The key is assigned when both
  outputs have the same tokens and the same comments in the same order,
  and a comment that trails the token in front of a row's `)` in
  origami's output trails that `)` in ABAP Cleaner's. On the corpus 6
  (`abap-platform-refscen-flight`, two test classes).
* `for`: ABAP Cleaner moves assignments behind `FOR`. Expected: 0.
* `realign`: ABAP Cleaner puts the moved assignments on lines of their own;
  that is layout.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: 110 statements; ranges tables (`sign = 'I' option = 'EQ'`),
  RAP structures (`%is_draft = if_abap_behv=>mk-on`), test data with
  constants and variables, `BASE`, outside assignments already present,
  nested `VALUE` rewritten in a later pass, `INSERT … FROM TABLE @( VALUE
  … )`, `MODIFY ENTITIES … WITH VALUE`, `APPEND LINES OF VALUE`, rows that
  become `( )`. Left by both: one row, `FOR`, rows without assignments,
  commented-out rows, literals that differ in letter case.

### ABAP-FIX-022: No empty statements

ABAP Cleaner rule: `EMPTY_COMMAND` ("Remove empty commands"), no option
(`EmptyCommandRule.java`). It removes statements that consist of nothing
but periods, colons and commas (lines 64 to 73), keeping their comments.
Minimum release: none. The rule needs engine stage E2 (removed statements).

**Pattern.** A statement is rewritten when all of these hold:

1. Every token of the statement is a `PERIOD`, `COLON` or `COMMA`: a lone
   period (`.` after another statement, as in `lv_x = 1..` or the three
   statements of `...`), or an empty chain (`:,.`).
2. No comment is attached to a token of the statement except comments that
   lead its first token, and when there are such comments, a statement that
   condition 1 does not take stands after it in the file (the statements of
   condition 1 behind it may be removed in the same step, so only such a
   statement is sure to keep a token behind it).
3. The token behind the statement is not glued (section "Terms"), or
   there is none. The **token behind** a statement is the first token of
   the first statement after it that conditions 1 and 2 do not take; there
   is none when conditions 1 and 2 take every statement after it. The
   statements in between may be removed in the same step, so the token
   behind is the first token that is sure to stay. Conditions 1 and 2 do
   not depend on condition 3: empty statements that conditions 1 and 2
   take and that follow each other directly have the same token behind
   them, and the rule removes all of them or none.

The three conditions are read on the input of the step. The check (F.3)
tests them there, as the rule does, without looking at the other edits of
the step.

**After.** The edit names the whole statement, its period included, with an
empty sequence (a removed statement, section "Edits"); its anchor is the
first token of the statement. Comments that led the first token lead the
first token of the file that stays after it.

```abap
lv_x = 1..                                lv_x = 1.
...                                       (removed)
:,.                                       (removed)
```

**Why the conditions.** A statement without an ABAP word, operand or
operator has nothing that could act: topic `ABENABAP_STATEMENTS`, "ABAP
statements consist of the following tokens and always end with a period":
ABAP words, operands and operators, combined with special characters; a
period, colon or comma alone is none of them. Topic
`ABENCHAINED_STATEMENTS` describes the colon and the commas only as the
notation of a chain ("If further colons are listed after the first colon
of a chained statement, they are handled like blanks"), so `:,.` stands for
statements with no tokens at all. The documentation does not mention a
statement of a period alone (see "Verification"); ABAP Cleaner calls such
code "syntactically correct" (its example, lines 33 to 55) and removes it,
and the corpus has it in 17 files (`...` as a placeholder in the cheat
sheets). Condition 2 asks for what section "Comments of removed and moved
tokens" needs: an end-of-line comment behind a removed period would have
to move to another line; ABAP Cleaner moves it to the line before or onto
a line of its own (lines 87 to 110), origami leaves the statement.

Condition 3 asks for what F.2 needs. The token behind a removed statement
keeps its `glued` flag and follows the token in front of the statement
(section "Edits", "Removed statement"). A token glued to the removed
period would be glued to that token. Behind a comment (`" c` ⏎ `.y = 2.`)
or at the start of the file (`.REPORT z.`) that cannot be written: the
edit fails F.2, and the fallback discards the edits of the whole file
(W005). Elsewhere the token joins the line in front: `x = 1.` ⏎ `.y = 2.`
would become `x = 1.y = 2.`, and `format` never separates glued tokens.
The token in front of the statement does not matter: a token behind that
is not glued keeps the blanks or line break in front of it, and `format`
puts each statement on its own line. Only the token that stays counts. In
`...` the second and third periods are glued to the period before them,
but they go in the same step, and the token behind them starts the next
line. In `... " comment` the third period stays (condition 2) and is glued
to the second, so all three stay; removing the first two would write
`LOOP AT lt_items INTO ls_item.. " handle the item`. Empty statements
that follow each other are decided together, so the rule and its check
decide each from the input alone, in no order. Removing only the front of
such a run would help only where a blank or line break separates two of
its periods (`. ..y = 2.`); the corpus has no such code. Whether ABAP reads a period glued to
the token after it is not documented (see "Verification"); the rule
leaves such code as it is either way.

**Excluded, and why:**

* A statement with an end-of-line comment or a comment inside it (`...
  " placeholder`): condition 2.
* A statement that holds a pragma (`##NEEDED.`) or any other token:
  condition 1.
* Empty statements whose token behind is glued: `.y = 2.` behind another
  statement or behind a comment line, `.REPORT z.` at the start of the
  file (the first token of a file is never glued, so it could not stay
  glued), `x = 1..y = 2.`, `...y = 2.`, `:,.y = 1.`, and the first two
  periods of `... " comment`: condition 3.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: lv_percent = '0.1'..
after:  lv_percent = '0.1'.

before: LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).
          ...
        ENDLOOP.
after:  LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).
        ENDLOOP.

before: " next step
        :,.
        lv_x = 2.
after:  " next step
        lv_x = 2.
```

Not rewritten:

```abap
LOOP AT lt_items INTO ls_item.
  ... " handle the item                  " an end-of-line comment: condition 2
ENDLOOP.
```

The third period of `...` in this block carries the comment and stays. It
is glued to the second, so the first two stay as well (condition 3).

```abap
lv_x = 1.
.lv_x = 2.                                " glued to the period: condition 3

" next step
.lv_x = 2.                                " the same behind a comment line

lv_x = 1..lv_x = 2.                       " the same in one line
```

**Interaction.** None: no other rule writes or reads empty statements.
ABAP-FIX-003 leaves `:,.` (it has a comma).

**Differences from ABAP Cleaner 1.29.2:**

* `comment`: ABAP Cleaner removes an empty statement that carries an
  end-of-line comment and moves the comment (condition 2). On the corpus
  15, each the third period of `... " comment`.
* `glued`: ABAP Cleaner removes an empty statement whose token behind is
  glued (condition 3) and writes that token in its place: `x = 1.` ⏎
  `.y = 2.` becomes `x = 1.` ⏎ `y = 2.`, `x = 1. .y = 2.` becomes
  `x = 1.y = 2.`, `.REPORT z.` becomes `REPORT z.`. On the corpus 28: the
  first two periods of 14 of the 15 statements of `comment`, whose third
  period is glued to the second (`... "No implementation added` in the
  cheat sheets). In the fifteenth (abap2xlsx, `zcl_excel_graph`) blanks
  separate the periods, and origami removes the first.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: 105 statements in 16 files, almost all the periods of
  `...` placeholders, and the second period of `x = 1..`, `ENDIF..`.
  Before condition 3 these were 133 in 17; the difference are the 28 of
  `glued`.

### ABAP-FIX-023: No empty visibility sections

ABAP Cleaner rule: `EMPTY_SECTIONS` ("Remove empty class definition
SECTIONs"). Option `EmptySectionsMeasure` (`EmptySectionsInClassDefRule.java`,
lines 92 and 93): "Remove empty PROTECTED SECTIONs from FINAL classes",
"Remove any empty SECTION from non-empty class definitions" (the default)
or "Remove any empty SECTION". origami does what the default does. Minimum
release: none. The rule needs engine stage E2 (removed statements).

**Pattern.** A statement S is rewritten when all of these hold:

1. S is `PUBLIC SECTION.`, `PROTECTED SECTION.` or `PRIVATE SECTION.`: two
   free `WORD`s, the first in keyword position, and the period; no
   `PRAGMA`.
2. The innermost block that S lies in is the block of a statement `CLASS c
   DEFINITION …` (section "Terms", "Blocks"), the opener O.
3. The next statement is the `ENDCLASS` of O or has exactly the shape of
   condition 1: the free `WORD` `PUBLIC`, `PROTECTED` or `PRIVATE`, the
   free `WORD` `SECTION` and the period, nothing else.
4. The class is not empty: between O and its `ENDCLASS` stands at least one
   statement that is not a section statement. Here a **section statement**
   is any statement whose first two tokens are the free `WORD` `PUBLIC`,
   `PROTECTED` or `PRIVATE` and the free `WORD` `SECTION`, with a pragma or
   without (`PRIVATE SECTION ##NEEDED.` is one).
5. If O contains the addition `PUBLIC`, it also contains the addition
   `FINAL` and no free `WORD` `INHERITING`. The addition `PUBLIC` is a free
   `WORD` `PUBLIC` of O whose token directly in front is not a free `WORD`
   `CREATE`; a free `PUBLIC` anywhere else in O counts. The addition
   `FINAL` is a free `WORD` `FINAL` of O after `DEFINITION` that is neither
   the token directly after a free `FROM` (the superclass of `INHERITING
   FROM`) nor a word after a free `FRIENDS` (a friends list runs to the end
   of the statement, as in ABAP-FIX-016).
6. No comment is attached to a token of S except comments that lead its
   first token, and no comment leads the first token of the next
   statement.

**After.** The edit names S, its period included, with an empty sequence (a
removed statement); its anchor is the first token of S. Two empty sections
in a row are two edits of the same step. Comments that led S stand in the
section in front of S; they lead the next statement afterwards, and so
stay where they were.

**Why the conditions.** Topic `ABAPCLASS_DEFINITION`: "Each component must
be listed in a visibility section after one of the statements `PUBLIC
SECTION`, `PROTECTED SECTION`, or `PRIVATE SECTION` which must be specified
in the order above. The class does not need to contain all the `SECTION`
statements." A section that lists no component declares nothing:
conditions 3 and 6 make sure that no statement and no comment stands in it
(a macro call or an `INCLUDE` is a statement and keeps the section).
Friendship and inheritance concern components (topic `ABAPCLASS_OPTIONS`:
friends "have unrestricted access to all components of the class"; "The
class `class` inherits all components of `superclass`, without changing
their visibility sections"), so an empty section changes neither.

Conditions 4 and 5 follow ABAP Cleaner and are not documented. Condition 4
is its default: a class whose sections are all empty "was probably freshly
created with a template" (its example, lines 80 to 89). Condition 5: "For
technical reasons, the statement "PROTECTED SECTION" or "PRIVATE SECTION"
must exist in non-final global classes", a message of the syntax check
quoted in the source (lines 155 to 159), and a syntax error ADT shows for a
global class that inherits from a class with `CREATE PROTECTED` when both
sections are missing (lines 161 to 171). Both concern global classes
(`PUBLIC`), and the rule leaves every global class that is not final or
that inherits. The corpus does not settle the question: of its 980 global
classes, 257 have neither a `PROTECTED SECTION` nor a `PRIVATE SECTION`,
205 of them not final, most in `open-abap`, whose classes are not activated
on an SAP system. Condition 6 keeps comments in their section; ABAP Cleaner
deletes the comment lines a class builder generated (`*"* do not include
other source files here!!!`, lines 199 to 204), origami never removes a
comment.

**Excluded, and why:**

* A section with a statement or a comment in it: conditions 3 and 6.
* All sections of a class that has no other statement: condition 4.
* Global classes that are not final or that inherit: condition 5.
* Sections with the generated comment lines of the class builder:
  condition 6.
* Sections of an interface do not exist; macro bodies: verbatim (F.5).

**Examples.**

```abap
before: CLASS lcl_reader DEFINITION FINAL.
          PUBLIC SECTION.
            METHODS read.
          PROTECTED SECTION.
          PRIVATE SECTION.
        ENDCLASS.
after:  CLASS lcl_reader DEFINITION FINAL.
          PUBLIC SECTION.
            METHODS read.
        ENDCLASS.

before: CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
          PUBLIC SECTION.
          PRIVATE SECTION.
            METHODS read FOR TESTING.
        ENDCLASS.
after:  CLASS ltcl_reader DEFINITION FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
          PRIVATE SECTION.
            METHODS read FOR TESTING.
        ENDCLASS.

before: CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.
          PUBLIC SECTION.
            METHODS read.
          PROTECTED SECTION.
          PRIVATE SECTION.
        ENDCLASS.
after:  CLASS zcl_reader DEFINITION PUBLIC FINAL CREATE PUBLIC.
          PUBLIC SECTION.
            METHODS read.
        ENDCLASS.
```

Not rewritten:

```abap
CLASS lcl_empty DEFINITION.
  PUBLIC SECTION.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.                                 " an empty class: condition 4

CLASS zcl_base DEFINITION PUBLIC CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION.
  PRIVATE SECTION.
ENDCLASS.                                 " global, not final: condition 5

CLASS lcl_c DEFINITION.
  PUBLIC SECTION.
    METHODS run.
  PROTECTED SECTION.
    " nothing here yet
  PRIVATE SECTION.
ENDCLASS.                                 " PROTECTED holds a comment: condition 6;
                                          " PRIVATE SECTION is removed
```

**Interaction.** ABAP-FIX-016 orders the additions of O and changes none
of the words condition 5 reads. None with the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `include-warning`: ABAP Cleaner removes a section that holds only the
  comment lines the class builder generated, and the comments with it;
  origami leaves it (condition 6). On the corpus 21.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: 332 statements, mostly `PROTECTED SECTION.`
  of final global classes, and empty sections of local and test classes.
  Left by both: empty classes, non-final and inheriting global classes,
  sections with comments.

### ABAP-FIX-024: No `CLEAR` of a local variable at the start of a procedure

ABAP Cleaner rule: `NEEDLESS_CLEAR` ("Remove needless CLEAR"). Options
(`NeedlessClearRule.java`, lines 96 to 98): `ActionAtStart` ("delete", the
default), `ActionAtEnd` ("add TODO comment", the default) and
`KeepStrucBeforeAssign` (on). origami deletes at the start, as the default
does, and changes nothing at the end: it writes no comments. Minimum
release: none. The rule needs engine stage E2 when it removes a whole
statement.

**Pattern.** A statement S is rewritten when all of these hold:

1. Its first token is the `WORD` `CLEAR` in keyword position. If a `COLON`
   follows `CLEAR`, it follows directly, and S has no other colon. The
   **elements** of S are the token sequences after `CLEAR` (and the colon),
   separated by the `COMMA`s at depth 0; none is empty. S holds no
   `PRAGMA`.
2. S lies in a procedure (section "Terms", "Blocks"), and every statement
   of the procedure in front of S has the lead word `DATA`, `TYPES`,
   `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS` or `CLEAR`: S stands at the
   start of the procedure, behind declarations and other `CLEAR`s only.
3. An element E is **needless** when it is one `WORD` V, a name (section
   "Terms", "Data object") without `-` and without `+`, that does not
   start with `<`, and:
   * V is a local variable for S (section "Terms"), and the chain element
     that declares it contains no free `WORD` `VALUE` other than in `VALUE
     IS INITIAL`;
   * no `WORD` of a `CLEAR` statement in front of S in the procedure names
     V's variable name (section "Terms", "Names"): `CLEAR v WITH 'A'.`,
     `CLEAR v+2(1) WITH 'A'.` and `CLEAR v+3(4).` are such statements;
   * the next statement after S, with the `PRAGMA` tokens at its start
     skipped, does not start with a `WORD` in name position whose text
     starts with V's text followed by `-` (an assignment to a component of
     V, ABAP Cleaner's `KeepStrucBeforeAssign`; `##NEEDED ls_s-a = 1.`
     is one).
4. At least one element is needless.
5. When every element is needless: no comment is attached to a token of S
   except comments that lead `CLEAR`, and when there are such comments, a
   token of the file stands after S. Otherwise: no comment is attached to
   a needless element or to a comma removed with it ("After").

**After.** All needless elements of S are removed in the same step.

* Every element needless: the edit names S, its period included, with an
  empty sequence (a removed statement); its anchor is the `CLEAR`, the
  first token of S, as in ABAP-FIX-022 and 023.
* Otherwise: needless elements next to each other form a **run**, and each
  run is one edit with an empty sequence, its anchor the `WORD` of the
  run's first element. A run that does not end the chain is removed with
  the comma after each of its elements; a run that ends with the last
  element is removed with the comma in front of its first element and the
  commas between its elements. The step holds one edit for every run of S;
  edits for only some of the runs are not this rule's "After".
  `CLEAR: ev_result, lv_count.` becomes `CLEAR: ev_result.`, a chain of
  one, which ABAP-FIX-003 takes in the next pass; `CLEAR: a, b, c.` with b
  and c needless becomes `CLEAR: a.`, one edit from the comma after `a` to
  `c`, anchored at `b`.

**Why the conditions.** Topic `ABAPCLEAR`: "Without the optional
additions, `dobj` is assigned the type-dependent initial value"; for an
internal table, "All lines of an internal table are deleted". Topic
`ABAPDATA`: without the addition `VALUE`, "data objects are filled with
their type-specific initial values", and `VALUE IS INITIAL` gives the same.
A local variable lives only during one call of its procedure and starts
initial in each (section "Terms", "Local variable", and ABAP-FIX-010,
"Why the conditions"; `STATICS` are not local variables). In
front of S stand only declarations and other `CLEAR`s (condition 2), and
no statement in front of S can set V: declarations execute nothing, a
`CLEAR` that names V is excluded by condition 3, and a `CLEAR` of another
data object reaches V only through a field symbol or reference to V, which
nothing has set yet. So V holds its initial value when S runs, and the
`CLEAR` changes nothing. A `CLEAR` in front that names V can leave V not
initial: `CLEAR v WITH val` replaces "all places in `dobj`" with the first
character or byte of `val` (topic `ABAPCLEAR`), on an offset (`v+2(1)`)
some of them; and topic `ABENOFFSET_LENGTH` gives an offset of a structure
the type `c`, so `CLEAR s+3(4).` writes blanks into a component of type
`n`, whose initial value is zeros. Condition 3 takes only the variable
itself, not a component (`ls_s-a`), a field symbol or a
dereference, as ABAP Cleaner does (lines 209 to 213), and only the plain
form of `CLEAR` (no `WITH`, no `WITH NULL`: the element is one word,
lines 183 to 185). The structure before an assignment to one of its
components is ABAP Cleaner's option, on by default (lines 230 to 236):
clarity, not meaning.

What the file cannot show, as in ABAP-FIX-010: no enhancement
implementation inserted at the start of the procedure sets V. ABAP Cleaner
also skips every method with a macro call or a test seam (lines 112 to
114); in origami a macro call or `TEST-SEAM` in front of S makes
condition 2 fail, and one after S does not matter. ABAP Cleaner also lets
`ASSERT`, `BREAK-POINT` and `LOG-POINT` stand in front of S (lines 129 and
130); origami does not, since a method called in an `ASSERT` condition can
change a variable passed to it.

At the end of a procedure, ABAP Cleaner's default adds the comment line `"
TODO: remove needless CLEAR (ABAP cleaner)`; origami does not write
comments and leaves those statements.

**Excluded, and why:**

* A `CLEAR` after any statement other than a declaration or a `CLEAR`:
  condition 2.
* Parameters, attributes, global variables, `STATICS`, structures declared
  with `BEGIN OF`, variables declared with a `VALUE`: condition 3.
* Components, field symbols, dereferences, offsets, `CLEAR … WITH …`:
  condition 3.
* A variable that a `CLEAR` in front names, also by a `CLEAR` without
  `WITH`: condition 3. Of `CLEAR v. CLEAR v.` the first goes in one pass
  and the second in the next.
* A structure assigned to by the next statement: condition 3.
* Comments on what would be removed, pragmas: conditions 1 and 5.
* `CLEAR` at the end of a procedure (ABAP Cleaner's comment).
* Outside procedures (event blocks, where `DATA` declares global
  variables): condition 2.
* Macro bodies: verbatim (F.5).

**Examples** (each in a method):

```abap
before: DATA lv_count TYPE i.
        CLEAR lv_count.
        lv_count = lines( lt_items ).
after:  DATA lv_count TYPE i.
        lv_count = lines( lt_items ).

before: DATA lv_text TYPE string.
        DATA lv_max TYPE i VALUE 5.
        CLEAR: ev_result, lv_text, lv_max.
after:  DATA lv_text TYPE string.
        DATA lv_max TYPE i VALUE 5.
        CLEAR: ev_result, lv_max.

before: DATA lv_text TYPE string.
        DATA lv_count TYPE i.
        CLEAR: ev_result, lv_text, lv_count.
after:  DATA lv_text TYPE string.
        DATA lv_count TYPE i.
        CLEAR: ev_result.
```

Not rewritten:

```abap
DATA ls_line TYPE ty_line.
CLEAR ls_line.
ls_line-id = 1.                          " assigned next: condition 3

DATA lv_count TYPE i.
lv_count = 1.
CLEAR lv_count.                          " not at the start: condition 2

DATA lv_flag TYPE abap_bool VALUE abap_true.
CLEAR lv_flag.                           " VALUE: condition 3

DATA lv_text TYPE c LENGTH 5.
CLEAR lv_text+2(1) WITH 'A'.
CLEAR lv_text.                           " a CLEAR in front: condition 3
```

**Interaction.** ABAP-FIX-003 removes the colon of what remains as a chain
of one in the next pass. ABAP-FIX-025 does not touch `CLEAR:` chains.

**Differences from ABAP Cleaner 1.29.2:**

* `end-of-procedure`: ABAP Cleaner adds a TODO comment in front of a `CLEAR`
  of a local variable at the end of a procedure; origami changes nothing
  there. On the corpus 9 comments.
* `assert-before`: ABAP Cleaner also removes a `CLEAR` behind `ASSERT`,
  `BREAK-POINT` or `LOG-POINT`. Expected: 0.
* `comment`: comments on what would be removed (condition 5). Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: all 14 statements ABAP Cleaner changes at the start of a
  procedure, in 10 files: whole `CLEAR` statements and elements of `CLEAR:`
  chains next to parameters (`CLEAR: query_table, query_string.` becomes
  `CLEAR: query_string.`). Left by both: structures assigned to next,
  variables with `VALUE`, parameters.

### ABAP-FIX-025: One declaration per statement

ABAP Cleaner rule: `DECLARATION_CHAIN` ("Unchain into multiple
statements", class `ChainRule`). Options (`ChainRule.java`, lines 128 to
133): `ExecuteOnInterfaces`, `ExecuteOnClassDefinitionSections`,
`ExecuteOnLocalDeclarations` (all on), `KeepTablesWithStructures` (on),
`ExecuteOnSimpleCommands` (off: `CLEAR:`, `CHECK:` and the like) and
`ExecuteOnComplexCommands` (on: a colon after more than the keyword).
origami does the declarations, in interfaces, class definitions and
procedures, and no other statement; chains of structures stay. Minimum
release: none. The rule needs engine stage E2 (splits).

**Pattern.** A statement S is rewritten when all of these hold:

1. Its first token is a `WORD` in keyword position with one of the words
   `DATA`, `TYPES`, `CONSTANTS`, `STATICS`, `CLASS-DATA`, `FIELD-SYMBOLS`,
   `METHODS`, `CLASS-METHODS`, `EVENTS`, `CLASS-EVENTS`, `INTERFACES`,
   `ALIASES`, call it K, and its second token is a `COLON` C, the only one
   of S.
2. The **elements** of S are the token sequences after C, separated by the
   `COMMA` tokens; there are two or more, none is empty, and every `COMMA`
   of S stands at depth 0.
3. S contains no `BEGIN OF` and no `END OF` (section ABAP-FIX-003,
   "Structure level"), and its structure level is 0.
4. No element starts with a `PRAGMA`, and no `PRAGMA` stands between K and
   C.
5. No comment that trails C contains the text `CHAIN_DECL_USAG`, in any
   letter case (the pseudo comment `"#EC CHAIN_DECL_USAG`; ABAP Cleaner
   skips the statement, lines 198 to 202).

**After.** The edit names the range from K to the last token of the last
element; its anchor is K. Its sequence is, for each element in order:

1. for the first element K, kept; for every later element a new token that
   copies K (kind and text byte for byte), not glued;
2. the tokens of the element, kept, the first not glued, the others with
   their own flags;
3. for every element but the last, the comma after it, kept as a period (a
   converted comma).

C is removed. The period stays at the end of the last element.

```abap
DATA: a TYPE i, b TYPE string.            DATA a TYPE i. DATA b TYPE string.
```

Comments (sections "Comments of removed and moved tokens", "Split"): an
end-of-line comment behind a comma stays behind the period that takes its
place; a comment line in front of an element stays in front of its new
`DATA`; a comment that trailed C trails K.

**Why the conditions.** Topic `ABENCHAINED_STATEMENTS`: "When the syntax
is checked and the program is executed, a chained statement is handled in
the same way as the corresponding sequence of individual ABAP statements",
and its example spells `DATA: BEGIN OF struc, col1 …, col2 …, END OF
struc.` as four statements. Topic `ABENCHAINED_STATEMENTS_GUIDL`: "During
the syntax check and the compilation, a chained statement is handled like
the respective sequence of individual ABAP statements, where the shared
starting part is put in front of each remaining part." The rewrite writes
that sequence. Condition 2 keeps each statement's brackets balanced (no
comma inside a bracket); condition 1 keeps the shared part to the keyword,
which the rule repeats as new tokens.

Condition 3 keeps structures chained, as ABAP Cleaner does (lines 187 to
196): the guideline recommends chains for `BEGIN OF … END OF`, and a
structure with other elements in one chain would need a new colon, which
E2 does not allow. Condition 4: a pragma at the start of an element
belongs to the element in front of it more often than not; ABAP Cleaner
moves it there (lines 287 to 301), origami leaves the statement. Condition
5 follows ABAP Cleaner. The rule leaves `CLEAR:`, `WRITE:` and other
operational chains (ABAP Cleaner's default leaves the simple ones and
`WRITE:` always), and chains whose colon stands after more than the
keyword (`lv_x = : 1, 2.`), which ABAP Cleaner's option takes; for those
the documentation warns that "it must be ensured that no syntactically
correct statements with incorrect behavior are created by mistake"
(`ABENCHAINED_STATEMENTS`), and origami keeps out of them.

**Excluded, and why:**

* Chains with `BEGIN OF` or `END OF`, statements at a structure level other
  than 0: condition 3.
* Chains of other statements and chains with the colon after more than the
  keyword: condition 1.
* A pragma at the start of an element or in front of the colon: condition
  4.
* Empty elements, commas inside brackets: condition 2.
* A comment after the colon that contains `CHAIN_DECL_USAG`, such as the
  pseudo comment `"#EC CHAIN_DECL_USAG`: condition 5.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DATA: lv_count TYPE i, " counter
              " the result
              lv_text TYPE string.
after:  DATA lv_count TYPE i. " counter
        " the result
        DATA lv_text TYPE string.

before: METHODS: read IMPORTING iv_id TYPE i, write.
after:  METHODS read IMPORTING iv_id TYPE i. METHODS write.

before: CONSTANTS: c_on TYPE abap_bool VALUE abap_true, c_off TYPE abap_bool VALUE abap_false.
after:  CONSTANTS c_on TYPE abap_bool VALUE abap_true. CONSTANTS c_off TYPE abap_bool VALUE abap_false.
```

`format` puts the statements of the second and third pair on lines of their
own.

Not rewritten:

```abap
TYPES: BEGIN OF ty_s, a TYPE i, END OF ty_s, tt TYPE STANDARD TABLE OF ty_s WITH EMPTY KEY.
                                          " a structure: condition 3
DATA: a TYPE i, ##NEEDED b TYPE i.        " a pragma at an element's start: condition 4
CLEAR: lv_a, lv_b.                        " not a declaration: condition 1
lv_x = : 1, 2.                            " condition 1
```

**Interaction.** ABAP-FIX-003 takes a chain of one (no comma); this rule
takes chains of two or more. ABAP-FIX-009 and ABAP-FIX-015 change the
elements of declaration chains, before this rule in each pass and
independently of it; their edits of one element and this rule's edit of
the whole chain are in different steps. ABAP-FIX-004 and ABAP-FIX-005 split
their own chains (sections "Chains").

**Differences from ABAP Cleaner 1.29.2** (default options, rule run alone):

* `structure`: ABAP Cleaner unchains a chain that holds a structure and
  other elements, and keeps the structure chained; origami leaves the whole
  chain (condition 3). On the corpus 97.
* `complex`: ABAP Cleaner unchains chains whose colon stands after more than
  the keyword (`CREATE OBJECT : regex EXPORTING …, matcher EXPORTING …`,
  `DELETE FROM: /dmo/trvl_stat, …`, `APPEND lc_initial_line TO : lt_fc,
  lt_fc.`). On the corpus 6.
* `pragma`: ABAP Cleaner moves a pragma that follows a comma to the element
  in front of it (condition 4). Expected: 0.
* `colon-comment`: ABAP Cleaner moves comments that stand after the colon
  onto lines of their own; origami lets them trail the keyword, as
  ABAP-FIX-003 does. Where ABAP Doc lines stand between the colon and the
  first element, ABAP Cleaner also drops the `"` of some of them, which
  leaves them as code; the comparison puts it back. The simulation ignores
  comments and does not count them; on the corpus 54 statements.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). On the corpus 1 (a `DATA :` chain of two
  elements in a macro body).
* Same in both: 3,345 statements in 715 files (`DATA`, `TYPES`,
  `CONSTANTS`, `FIELD-SYMBOLS`, `METHODS`, `CLASS-METHODS`, `CLASS-DATA`,
  `INTERFACES`, `ALIASES`, `EVENTS`), with comments behind the commas and
  comment lines between the elements. Left by both: `CLEAR:`, `WRITE:`,
  `PARAMETERS:`, `SELECT-OPTIONS:`, `TABLES:`, structures alone in their
  chain, chains inside `BEGIN OF … END OF`.

### ABAP-FIX-026: One assignment per statement

ABAP Cleaner rule: `EQUALS_SIGN_CHAIN` ("Resolve equals sign chain into
several commands"), no option (`EqualsSignChainRule.java`). Minimum
release: none. The rule needs engine stage E2 (splits).

**Pattern.** A statement is rewritten when all of these hold:

1. Its first token is a `WORD` in name position. It contains no `COLON`, no
   `COMMA` and no `PRAGMA`.
2. At depth 0 it holds two or more free `WORD`s `=`, E1 … En (n ≥ 2), so
   that it reads `D1 = D2 = … = Dn = R.`: the tokens in front of E1, and
   those between two of them, are each one data object (section "Terms")
   whose head is a name, D1 … Dn; R, the tokens after En up to the period,
   is not empty.
3. No comment is attached to a token of the statement except comments
   that lead its first token and comments that trail its period.

**After.** The edit names the range from the first token of D1 to the last
token of R; its anchor is E1. Its sequence writes the assignments from
right to left:

1. `Dn = R.`: the tokens of Dn, kept, the first with D1's first token's
   `glued` flag; En, kept; the tokens of R, kept; a new period, glued.
2. For i from n − 1 down to 2, `Di = Di+1.`: the tokens of Di, kept, the
   first not glued; Ei, kept; new tokens that copy the tokens of Di+1 (kind,
   text and `glued` flag), the first not glued; a new period, glued.
3. `D1 = D2`: new tokens that copy D1, the first not glued; E1, kept; new
   tokens that copy D2, the first not glued. The statement's period stays
   behind them.

The tokens of D1 are removed and written anew, so that the comments that
led the statement's first token lead its first item, `Dn` (section
"Comments of removed and moved tokens").

```abap
a = b = c.                                b = c. a = b.
a = b = c = 1.                            c = 1. b = c. a = b.
```

**Why the conditions.** Topic `ABAPMOVE_MULTIPLES`: `destination1 =
destination2 = ... = destination = rhs.` "This statement is the same as:
`destination = rhs`, `... = destination`, `destination2 = ...`,
`destination1 = destination2.`"; "Only existing variables can be specified
for `destination`, `destination1`, `destination2`, but no inline
declarations." The rewrite writes that sequence, with each destination read
in the next statement as the source, so every conversion happens as in the
statement ("Any conversions are performed for each assignment"; R is not
repeated, as ABAP Cleaner notes, lines 130 to 132). Condition 2 takes
destinations that are data objects, which contain no call and can be
written twice. Condition 3 asks for what section "Comments of removed and
moved tokens" needs; a pragma would have to stay with one of the new
statements.

**Excluded, and why:**

* Destinations that are no data object (table expressions, calls), inline
  declarations (a syntax error anyway): condition 2.
* Chains (`a = b = : 1, 2.`), pragmas: condition 1.
* Comments inside the statement: condition 3.
* Calculation assignments (`a += b = c` is no multiple assignment; it has
  one `=`): condition 2.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: <lf_list>-key = <lf_list>-text = <lf_archtab>-variant.
after:  <lf_list>-text = <lf_archtab>-variant. <lf_list>-key = <lf_list>-text.

before: " both rights alike
        update_granted = delete_granted = is_create_granted( ).
after:  " both rights alike
        delete_granted = is_create_granted( ). update_granted = delete_granted.
```

`format` puts each statement on a line of its own.

Not rewritten:

```abap
lt_tab[ 1 ]-a = lv_b = 1.                 " a table expression: condition 2
lv_a = lv_b " the second
  = 1.                                    " a comment inside: condition 3
```

**Interaction.** After the split, `lv_x = lv_y = lv_y + 1.` gives `lv_y =
lv_y + 1. lv_x = lv_y.`, whose first statement ABAP-FIX-006 may take in the
next pass. Rules that change R (ABAP-FIX-020, for example) run before this
one and leave the statement a multiple assignment.

**Differences from ABAP Cleaner 1.29.2:**

* `comment`, `pragma`: statements condition 1 or 3 leaves. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: all 6 statements in 5 files, with field symbols,
  components and a method call as R.

### ABAP-FIX-027: `IF … CONTINUE` instead of `CHECK` in a loop

ABAP Cleaner rule: `CHECK_IN_LOOP` ("Convert CHECK in loop to IF NOT ...
CONTINUE", class `CheckInLoopRule`). Options (`CheckInLoopRule.java`,
lines 79 and 80; `CheckStatementRuleBase.java`, lines 13 and 14):
`KeepCondition` ("never", the default: every `CHECK` in a loop is
converted), `ProcessChains` (on: `CHECK:` chains are unchained first),
`NegationStyle` (`AVOID_INNER_NEGATIONS`) and `ConvertAbapFalseAndAbapTrue`
(on). origami converts every `CHECK` in a loop, as the default does, leaves
chains of two or more, and negates with N(c) (section "Negated
conditions"). Minimum release: none. The rule needs engine stage E2b
(added statements).

**Pattern.** A statement S is rewritten when all of these hold:

1. Its first token is the `WORD` `CHECK` in keyword position, the second
   token is not the word `SELECT-OPTIONS`, and S holds no `COLON`, `COMMA`
   or `PRAGMA`. c is the tokens after `CHECK`, without the period, at
   least one: a `CHECK.` without a condition is not rewritten.
2. S lies in a loop (section "Terms", "Blocks": `LOOP`, `DO`, `WHILE`,
   `SELECT`, `WITH`, `PROVIDE`).
3. S does not lie in a `CLEANUP` block: for no `TRY` block that S lies in
   does a `CLEANUP` statement of that block stand in front of S. Only the
   `TRY` blocks that enclose S count: the `CLEANUP` of a `TRY` block that
   ended in front of S, one nested in a `TRY` block around S included,
   does not.
4. N(c) exists (not line 1 of "Negated conditions").
5. No comment is attached to a token of S, except comments that lead
   `CHECK` and an end-of-line comment behind the period.

**After.** One edit, its anchor `CHECK`, its range S with its period. The
sequence: a new `IF` in the place of `CHECK`, with the `glued` flag of
`CHECK`, N(c), the kept period, and the added statements `CONTINUE.` and
`ENDIF.` (new tokens; `CONTINUE` and `ENDIF` not glued, their periods
glued). Kept tokens, the kept period included, keep their `glued` flag;
every new word is written in upper case (`check` becomes `IF`). The
comments that led `CHECK` lead `IF`; an end-of-line comment behind the
period stays behind `IF … .`.

**Why the conditions.** Topic `ABAPCHECK_LOOP`: "Within a loop, `CHECK
log_exp` has the same effect as: `IF NOT log_exp. CONTINUE. ENDIF.`"; and
`IF NOT c` is `IF N(c)` (section "Negated conditions"). Topic
`ABAPCONTINUE`: "The statement `CONTINUE` may only be used in loops. If it
is used, the current loop pass is terminated immediately and the program
flow is continued with the next loop pass." Both hold in every processing
block, so the rule needs no procedure: a `CHECK` in a loop of an event
block is converted as well. The loops of condition 2 are those of the
structural pass, `LOOP AT SCREEN`, `LOOP AT GROUP` and the `SELECT` and
`WITH` loops included. `CHECK SELECT-OPTIONS` is another statement
(`ABAPCHECK_SELECT-OPTIONS`, only in `GET` event blocks) and has no
logical expression: condition 1. A chain `CHECK: a, b.` is two statements,
which E2b cannot split and extend in one edit; a chain of one loses its
colon to ABAP-FIX-003 first. Condition 3: topic `ABAPCLEANUP`, "If an
attempt is made to exit the context of a `CLEANUP` block prematurely, a
runtime error occurs"; the rule does not decide whether a `CHECK` there
leaves the block, and leaves it. Condition 5 keeps the comments in their
places without the rules for removed tokens inside c.

The evaluation of c does not change: N(c) keeps every operand of c, in its
order, and changes only operators, `NOT` and brackets around it (topic
`ABENLOGEXP`: functional methods in operands "are executed from left to
right and from inside to outside before the relational expression is
evaluated").

**Excluded, and why:**

* `CHECK` outside loops: ABAP-FIX-028.
* `CHECK SELECT-OPTIONS`, `CHECK.` without a condition, chains of two or
  more, pragmas: condition 1.
* `CHECK sel` with a selection table alone (the obsolete short form):
  condition 4.
* `CHECK` in a `CLEANUP` block: condition 3.
* Comments inside the statement: condition 5.
* Macro bodies: verbatim (F.5).

**Examples** (each in a loop):

```abap
before: CHECK ls_item-active = abap_true.
after:  IF ls_item-active <> abap_true.
          CONTINUE.
        ENDIF.

before: CHECK lo_x->is_valid( ls_item ).
after:  IF NOT lo_x->is_valid( ls_item ).
          CONTINUE.
        ENDIF.

before: CHECK lv_object <> 'SICF' AND lv_object <> 'CPUB'.
after:  IF NOT ( lv_object <> 'SICF' AND lv_object <> 'CPUB' ).
          CONTINUE.
        ENDIF.

before: CHECK ls_item-id NOT IN lt_range.
after:  IF ls_item-id IN lt_range.
          CONTINUE.
        ENDIF.

before: TRY.
            TRY.
                lv_x = 1.
              CLEANUP.
                CLEAR lv_x.
            ENDTRY.
            CHECK lv_x = 1.
          CATCH cx_root.
        ENDTRY.
after:  TRY.
            TRY.
                lv_x = 1.
              CLEANUP.
                CLEAR lv_x.
            ENDTRY.
            IF lv_x <> 1.
              CONTINUE.
            ENDIF.
          CATCH cx_root.
        ENDTRY.
```

In the last example the inner `TRY` block ended in front of the `CHECK`,
so its `CLEANUP` does not count, and the outer one has none (condition 3).

Not rewritten:

```abap
CHECK.                                   " no condition: condition 1
CHECK: lv_a IS BOUND, lv_b IS BOUND.     " a chain: condition 1
CHECK sel.                               " a selection table: condition 4
CHECK lv_x = 1 " the first
  AND lv_y = 2.                          " a comment inside: condition 5
```

**Interaction.** ABAP-FIX-001, 002, 003 and 007 run before this rule and
may simplify c (`NOT … IS` becomes `IS NOT`, a chain of one loses its
colon, brackets around the whole condition go). The three statements this
rule makes count for the size conditions of ABAP-FIX-030, which runs after
it in the same pass.

**Differences from ABAP Cleaner 1.29.2:**

* `abap-bool`, `de-morgan`, `byte`: the negation (section "Negated
  conditions"). On the corpus 6, 5 and 0 statements.
* `chain`: ABAP Cleaner unchains `CHECK:` and converts each element;
  origami leaves the chain. On the corpus 3 statements.
* `cleanup`: ABAP Cleaner also converts a `CHECK` in a `CLEANUP` block.
  Expected: 0.
* `with-loop`: ABAP Cleaner's loops are `LOOP`, `DO`, `WHILE`, `SELECT` and
  `PROVIDE` (`ABAP.java`, line 238), not `WITH … ENDWITH`; its
  `CHECK_OUTSIDE_LOOP` converts a `CHECK` there to `RETURN`, origami
  (this rule) to `CONTINUE`. Expected: 0.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5). Expected: 0.
* Same in both: 55 of the 69 statements ABAP Cleaner changes (in 40
  files), with comparisons, `IS` predicates and predicative method calls.

### ABAP-FIX-028: `IF … RETURN` instead of `CHECK` in a procedure

ABAP Cleaner rule: `CHECK_OUTSIDE_LOOP` ("Convert CHECK outside loop to IF
NOT ... RETURN", class `CheckOutsideLoopRule`). Options
(`CheckOutsideLoopRule.java`, lines 95 to 97; `CheckStatementRuleBase.java`,
lines 13 and 14): `KeepCondition` ("keep after declarations", the
default: a `CHECK` that follows only declarations at the start of a
procedure stays), `AllowCheckAfterCheckpoints` (on: `ASSERT`, `BREAK-POINT`
and `LOG-POINT` in front of it do not count), `ProcessChains` (on),
`NegationStyle` and `ConvertAbapFalseAndAbapTrue` (on). origami follows
the first two defaults (lines 120 to 144 of the same file), leaves chains,
and negates with N(c). Minimum release: none. The rule needs engine stage
E2b (added statements).

**Pattern.** A statement S is rewritten when all of these hold:

1. As condition 1 of ABAP-FIX-027.
2. S lies in a procedure (`METHOD`, `FORM`, `FUNCTION`) and in no loop.
3. As condition 3 of ABAP-FIX-027.
4. Not at the start: let P be the nearest statement in front of S, in the
   order of the file, whose lead word is not `CHECK`, `ASSERT`,
   `BREAK-POINT` or `LOG-POINT`. P is not the opener of S's procedure, and
   P's lead word is not `DATA`, `TYPES`, `CONSTANTS`, `STATICS`,
   `FIELD-SYMBOLS` or `INCLUDE`. Every other statement can be P, one
   without a lead word (section ABAP-FIX-003) included: an empty
   statement (section ABAP-FIX-022) or an inline declaration such as
   `DATA(lv_x) = 1.` in front of S is P, and S is rewritten.
5. The file holds no `DEFINE` statement.
6. As conditions 4 and 5 of ABAP-FIX-027.

**After.** As ABAP-FIX-027, with the added statements `RETURN.` and
`ENDIF.`.

**Why the conditions.** Topic `ABAPCHECK_PROCESSING_BLOCKS`: "In a
procedure (a method, function module, or subroutine), `CHECK log_exp`
works outside a loop in the same way as: `IF NOT log_exp. RETURN.
ENDIF.`" Outside procedures the two differ: `CHECK` cannot exit
`LOAD-OF-PROGRAM`, and after `CHECK` in `GET` "any subordinate nodes … are
no longer processed", while `RETURN` also differs in `START-OF-SELECTION`
(`ABAPRETURN`). origami does not delimit event blocks, so condition 2
takes procedures only, as ABAP Cleaner does ("only change the statement if
we are SURE to be inside a method", line 143); dialog modules (`MODULE`)
are not procedures (section "Terms"). Condition 4 is ABAP Cleaner's
default: a `CHECK` that guards the whole procedure behind its
declarations stays, which is also the use the topic's example shows ("At
the start of a procedure, a prerequisite for executing the procedure is
checked"). The order is that of the file, so P can be the `ENDIF` or
`ENDLOOP` of a block in front of S; `CLEAR` counts as any other statement
(ABAP Cleaner's level "after declarations and CLEAR").

Condition 5: a macro can open or close a loop (`DEFINE start_loop. DO.
END-OF-DEFINITION.`); a `CHECK` between two such calls lies in a loop that
the tokens do not show, and `RETURN` would leave the procedure where
`CHECK` ends the loop pass. A file with a macro definition is left whole.
What the file cannot show: a macro defined in another file or an include
that opens a loop around S; origami assumes there is none, as ABAP
Cleaner does.

**Excluded, and why:**

* `CHECK` in loops: ABAP-FIX-027.
* `CHECK` outside procedures (event blocks, dialog modules): condition 2.
* `CHECK` at the start of a procedure, behind declarations, other `CHECK`s
  and checkpoints only: condition 4.
* Files with macro definitions: condition 5.
* As ABAP-FIX-027: chains, pragmas, `CHECK SELECT-OPTIONS`, `CHECK sel`,
  `CLEANUP`, comments inside, macro bodies.

**Examples** (each in a method):

```abap
before: DATA lv_x TYPE i.
        CHECK iv_a IS NOT INITIAL.
        lv_x = 1.
        CHECK lv_x EQ iv_b.
after:  DATA lv_x TYPE i.
        CHECK iv_a IS NOT INITIAL.
        lv_x = 1.
        IF lv_x <> iv_b.
          RETURN.
        ENDIF.

before: CLEAR et_messages.
        CHECK it_booking IS NOT INITIAL.
after:  CLEAR et_messages.
        IF it_booking IS INITIAL.
          RETURN.
        ENDIF.

before: DATA(lv_n) = lines( it_items ).
        CHECK lv_n > 0.
after:  DATA(lv_n) = lines( it_items ).
        IF lv_n <= 0.
          RETURN.
        ENDIF.
```

Not rewritten:

```abap
METHOD m.
  DATA lt_ids TYPE tt_id.
  CHECK it_items IS NOT INITIAL.         " at the start: condition 4
ENDMETHOD.

START-OF-SELECTION.
  lv_x = 1.
  CHECK lv_x = 1.                        " no procedure: condition 2
```

**Interaction.** As ABAP-FIX-027. The statements this rule makes count for
the size conditions of ABAP-FIX-031.

**Differences from ABAP Cleaner 1.29.2:**

* `abap-bool`, `de-morgan`, `byte`: the negation. On the corpus 2, 1 and 0
  statements.
* `chain`: as ABAP-FIX-027. On the corpus 1 statement.
* `cleanup`, `macro-body`: as ABAP-FIX-027. Expected: 0.
* `define`: ABAP Cleaner also converts in files with a macro definition
  (condition 5). Expected: 0 (no file with a `DEFINE` has a `CHECK` that
  either rewrites).
* `with-loop`: a `CHECK` in `WITH … ENDWITH`, which ABAP Cleaner converts
  to `RETURN` and origami leaves to ABAP-FIX-027. Expected: 0.
* Same in both: 76 of the 80 statements ABAP Cleaner changes (in 25
  files); both leave 34 `CHECK`s at the start of a procedure.

### ABAP-FIX-029: `RETURN` instead of `EXIT` outside loops

ABAP Cleaner rule: `EXIT_OUTSIDE_LOOP` ("Replace EXIT outside loop with
RETURN", class `ExitOutsideLoopRule`). Options
(`ExitOutsideLoopRule.java`, lines 87 and 88): `ApplyToProcedures` (on)
and `ApplyToEventBlocks` (on). origami replaces in procedures only.
Minimum release: none. The rule needs no engine stage beyond the first.

**Pattern.** A statement S is rewritten when all of these hold:

1. S is two tokens: the `WORD` `EXIT` in keyword position and the period
   (no `FROM STEP-LOOP`, no `FROM SQL`, no pragma, no chain).
2. S lies in a procedure and in no loop.
3. As condition 3 of ABAP-FIX-027 (no `CLEANUP` block).
4. As condition 5 of ABAP-FIX-028 (no `DEFINE` in the file).

**After.** One edit, its anchor and range the `EXIT`, its sequence a new
`RETURN`. Comments that led or trailed `EXIT` lead or trail `RETURN`.

**Why the conditions.** Topic `ABAPEXIT_PROCESSING_BLOCKS`: "If the
statement `EXIT` is outside a loop, it immediately terminates the current
processing block", and afterwards the runtime framework behaves as after
a regular exit, except in `LOAD-OF-PROGRAM`, `START-OF-SELECTION` and
`GET`; its example marks an `EXIT` in a method with "works as RETURN
here!". Topic `ABAPRETURN`: "This statement immediately terminates the
current processing block", with the same exceptions. In a procedure both
end the procedure in the same way. In `GET` they differ: after `EXIT` "the
runtime framework does not raise any more reporting events", after
`RETURN` only the subordinate nodes are skipped. Since origami does not
delimit event blocks, condition 2 takes procedures only. `CLEANUP`:
leaving it early is an error (`ABAPCLEANUP`), and the rule leaves such
code. Condition 4 as in ABAP-FIX-028: an `EXIT` between macro calls that
open and close a loop leaves that loop.

**Excluded, and why:**

* `EXIT` in loops (it ends the loop) and in event blocks: condition 2.
* `EXIT FROM STEP-LOOP`, `EXIT FROM SQL`, pragmas: condition 1.
* `CLEANUP`, files with macro definitions: conditions 3 and 4.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: FORM f.
          DO 3 TIMES.
            EXIT.
          ENDDO.
          EXIT.
        ENDFORM.
after:  FORM f.
          DO 3 TIMES.
            EXIT.
          ENDDO.
          RETURN.
        ENDFORM.
```

Not rewritten:

```abap
START-OF-SELECTION.
  EXIT.                                  " an event block: condition 2
```

**Interaction.** None. ABAP-FIX-030 and 031 treat `RETURN` and `EXIT`
alike (exceptional logic).

**Differences from ABAP Cleaner 1.29.2:**

* `event-block`: ABAP Cleaner also replaces `EXIT` outside loops in event
  blocks (option `ApplyToEventBlocks`), which changes the behaviour in
  `GET`. Expected: 0.
* `cleanup`, `define`, `macro-body`: as ABAP-FIX-028. Expected: 0.
* Same in both: all 40 statements ABAP Cleaner changes (in 11 files).

### ABAP-FIX-030: `IF … CONTINUE` instead of a long `IF` block at the end of a loop

ABAP Cleaner rule: `IF_BLOCK_AT_LOOP_END` ("Replace long IF blocks at loop
end", class `IfBlockAtLoopEndRule`). Options (`IfBlockRuleBase.java`,
lines 13 to 19): `MinLineCount` (10 lines), `MinLinePercentage` (50
percent of the lines of the loop), `KeepExceptionalLogicInIf` (on),
`NegationStyle`, `ConvertAbapFalseAndAbapTrue` (on) and
`EnsureEmptyLineAfterEndIf` (on). The loops are those that end with
`ENDLOOP`, `ENDDO` or `ENDWHILE` (`IfBlockAtLoopEndRule.java`, line 12); the
conditions and the repetition over nested blocks are at lines 111 to 152,
the exceptional logic in `IfBlockRuleBase.java`, lines 96 to 104. origami
counts statements instead of lines (below), keeps exceptional logic in the
block as the default does, and leaves blank lines to `format`. Minimum
release: none. The rule needs engine stage E2b (added statements,
re-closing a block).

**Pattern.** Let L be a loop whose opener has the lead word `LOOP`, `DO` or
`WHILE`, and E its closer. A is the number of statements between L's
opener and E, in the step's input. An `IF` block I, with opener F and
closer D (section "Terms", "Blocks"), **qualifies** when:

1. F's first token is the `WORD` `IF` in keyword position, F holds no
   `PRAGMA`, `COLON` or `COMMA`, and no statement that lies directly in I
   is one the structural pass reads as a block's intermediate statement (`ELSE`, `ELSEIF`, and also a `WHEN`,
   `CATCH` or `CLEANUP` that stands there), which the generic checker
   refuses between a re-closed opener and its closer.
2. B, the number of statements between F and D (nested ones included), is
   at least 8 and at least A / 2, compared exactly as 2 · B ≥ A, without
   rounding: with A = 17, a block of 8 statements does not qualify, one of
   9 does.
3. No statement whose innermost block is I has the lead word `RAISE`,
   `MESSAGE`, `RETURN` or `EXIT` (exceptional logic).
4. N(c) exists for c, the tokens of F after `IF` without the period.
5. No comment is attached to a token of F except comments that lead `IF`
   and an end-of-line comment behind its period, and none to a token of D
   except comments that lead `ENDIF`.

The **end chain** of L: I1 is the `IF` block whose closer stands directly
in front of E; I2 the one whose closer stands directly in front of I1's
closer, and so on. The rule takes the blocks of the end chain from I1 on,
as long as each qualifies, and rewrites all blocks it takes in one step,
from the outermost, I1, inwards. An edit that re-closes a block of the end
chain while a block of the chain around it is not re-closed in the same
step is not this rule's "After".

**After.** For each block taken, one edit unit (E2b): F becomes `IF N(c).`
with the added statements `CONTINUE.` and `ENDIF.` (a re-closing: the
anchor `IF`, the range F with its period, and as sequence the kept `IF`
of F with its `glued` flag, N(c), the kept period and the new tokens
`CONTINUE`, `.`, `ENDIF`, `.`), and D is removed (a removed statement, its
anchor the `ENDIF` token, D's first token). The new words are written in
upper case and not glued, the two new periods glued; kept tokens keep
their `glued` flag, and N(c) is written as in "Negated conditions".
The statements between F and D stay as they are, one level further out.
Comment lines in front of D lead the token after D, which `format` keeps in
front of the next statement.

**Why the conditions.** I is the last statement of the loop body: nothing
follows D up to E. If c is true, both forms run the body and reach E. If
c is false, the input skips the body and reaches E, which starts the next
loop pass (or ends the loop, as at every pass end); the output runs
`CONTINUE`, which "terminates the current loop pass immediately and the
program flow is continued with the next loop pass" (`ABAPCONTINUE`). For
`WHILE`, the next pass starts with the evaluation of the condition in
both forms. c is evaluated once in both, at the same point, with the same
operands (section "Negated conditions"). The blocks of the end chain stand
in each other's last position, so after one block is rewritten, the next is the
last statement of the loop body and the same reasoning applies; taking
the whole chain in one step keeps the rule idempotent (F.8): after the
step, the statement in front of E is either no `ENDIF` or the closer of a
block that does not qualify, and it does not qualify in the next pass
either, since A has grown and B has not. Moving statements out of an `IF`
changes no declaration: data declared in a procedure is visible in the
whole procedure, wherever it is declared. `ELSE` and `ELSEIF` would need
the other branches kept; condition 1.

Conditions 2 and 3 are not about meaning but about style, as in ABAP
Cleaner: only a block that holds most of the loop is worth the rewrite,
and an `IF` that guards a `RAISE`, `MESSAGE`, `RETURN` or `EXIT` reads
better as it is. ABAP Cleaner counts lines, which depend on the layout:
`format` joins and splits lines, so a line count taken before `format`
changes between runs of `fix`, and a block could cross the threshold on
the second run (F.8). origami counts statements, which only the tokens
decide. The threshold 8 is the one that comes closest to ABAP Cleaner's
10 lines on the corpus (with 50 percent in both). Blocks rewritten by both,
only by origami and only by ABAP Cleaner, for ABAP-FIX-030 and 031: with 6
statements 46, 20, 12 and 134, 34, 17; with 8 statements 39, 8, 19 and
124, 22, 27; with 10 statements 37, 3, 21 and 103, 10, 48. Condition 5 keeps comments in place
without moving an end-of-line comment of `ENDIF` to another statement.

Loops ending with `ENDSELECT`, `ENDWITH` or `ENDPROVIDE` are not taken, as
in ABAP Cleaner.

**Excluded, and why:**

* `SELECT`, `WITH` and `PROVIDE` loops: the pattern.
* Blocks with `ELSE` or `ELSEIF`, pragmas: condition 1.
* Small blocks: condition 2.
* Blocks with exceptional logic: condition 3.
* Conditions of one data object: condition 4.
* Comments in `IF` or behind `ENDIF`: condition 5.
* A block in front of a statement other than `ENDIF` or E: the end chain.
* Macro bodies: verbatim (F.5).

**Examples** (with eight statements in the body, shortened here):

```abap
before: LOOP AT lt_items INTO ls_item.
          lv_count = lv_count + 1.
          IF ls_item-active = abap_true.
            a = 1.
            …
            h = 8.
          ENDIF.
        ENDLOOP.
after:  LOOP AT lt_items INTO ls_item.
          lv_count = lv_count + 1.
          IF ls_item-active <> abap_true.
            CONTINUE.
          ENDIF.
          a = 1.
          …
          h = 8.
        ENDLOOP.
```

Not rewritten:

```abap
LOOP AT lt_items INTO ls_item.
  IF ls_item-active = abap_true.
    process( ls_item ).                  " one statement: condition 2
  ENDIF.
ENDLOOP.

LOOP AT lt_items INTO ls_item.
  IF ls_item-active = abap_true.
    …                                    " eight statements, and
    RAISE EXCEPTION NEW cx_failed( ).    " exceptional logic: condition 3
  ENDIF.
ENDLOOP.
```

**Interaction.** ABAP-FIX-027 runs before this rule in the same pass; its
statements count in A and B. ABAP-FIX-031 runs after it and counts the
statements this rule adds. In the simulation on the corpus, ABAP-FIX-030
and 031 reach their result in one pass.

**Differences from ABAP Cleaner 1.29.2:**

* `line-count`: ABAP Cleaner measures in lines, origami in statements
  (condition 2). On the corpus 18 blocks only ABAP Cleaner rewrites and 10
  only origami rewrites.
* `abap-bool`, `de-morgan`, `byte`: the negation. On the corpus 2, 2 and 0
  blocks.
* `comment`: a block condition 5 leaves. On the corpus 1.
* `blank-line`: ABAP Cleaner adds a blank line after the new `ENDIF`
  (`EnsureEmptyLineAfterEndIf`); layout, which the comparison does not see.
* `macro-body`: as above. Expected: 0.
* Same in both: 35 of the 58 blocks ABAP Cleaner changes (in 36 files);
  origami rewrites 49 blocks.

### ABAP-FIX-031: `IF … RETURN` instead of a long `IF` block at the end of a procedure

ABAP Cleaner rule: `IF_BLOCK_AT_METHOD_END` ("Replace long IF blocks at
method end", class `IfBlockAtMethodEndRule`). Options as ABAP-FIX-030
(`IfBlockRuleBase.java`, lines 13 to 19); the conditions at
`IfBlockAtMethodEndRule.java`, lines 102 to 137, for the ends of
`METHOD`, `FUNCTION` and `FORM`. origami differs from it as ABAP-FIX-030
does. Minimum release: none. The rule needs engine stage E2b.

**Pattern.** As ABAP-FIX-030, with a procedure (`METHOD`, `FORM`,
`FUNCTION`) in the place of L, its closer in the place of E, and the added
statements `RETURN.` and `ENDIF.`. A is the number of statements between
the procedure's opener and its closer; condition 2 compares exactly as
there, 2 · B ≥ A. Condition 1 holds as there: no statement of I itself
(`ELSE`, `ELSEIF`, or a `WHEN`, `CATCH` or `CLEANUP` standing in I) lies
between F and D.

**After.** As ABAP-FIX-030, with `RETURN` in the place of `CONTINUE`: the
kept `IF` with its `glued` flag, the removed `ENDIF` statement anchored at
its `ENDIF` token, the whole end chain from I1 inwards in one step, and the
same `glued` flags and letter case.

**Why the conditions.** As ABAP-FIX-030, with `RETURN` for `CONTINUE`:
topic `ABAPRETURN`, "This statement immediately terminates the current
processing block", and for a procedure the runtime framework behaves as
after a regular exit, "In particular, the output parameters of procedures
are passed on to the bound actual parameters". The topic also says that
"If `RETURN` is the last statement in front of `ENDMETHOD`, it is skipped
internally", the end of a method and a `RETURN` there being the same. The
block stands directly in the procedure, so no `TRY`, loop or `CLEANUP`
lies between the `RETURN` and the procedure. A functional method keeps the
value its returning parameter has, in both forms.

**Excluded, and why:** as ABAP-FIX-030, with procedures for loops. Event
blocks and dialog modules have no closer and are not taken.

**Examples** (with eight statements in the body, shortened here):

```abap
before: METHOD m.
          lv_count = lv_count + 1.
          IF iv_a < 5.
            a = 1.
            …
            h = 8.
          ENDIF.
        ENDMETHOD.
after:  METHOD m.
          lv_count = lv_count + 1.
          IF iv_a >= 5.
            RETURN.
          ENDIF.
          a = 1.
          …
          h = 8.
        ENDMETHOD.
```

Not rewritten:

```abap
METHOD m.
  IF iv_a < 5.
    …                                    " eight statements
  ELSE.                                  " an ELSE: condition 1
    lv_x = 1.
  ENDIF.
ENDMETHOD.
```

**Interaction.** ABAP-FIX-028 and 030 run before this rule in the same
pass; their statements count in A and B.

**Differences from ABAP Cleaner 1.29.2:**

* `line-count`: as ABAP-FIX-030. On the corpus 25 blocks only ABAP Cleaner
  rewrites and 22 only origami rewrites.
* `abap-bool`, `de-morgan`, `byte`: the negation. On the corpus 11, 10 and
  0 blocks.
* `comment`: on the corpus 2.
* `blank-line`, `macro-body`: as ABAP-FIX-030.
* Same in both: 103 of the 151 blocks ABAP Cleaner changes (in 82 files);
  origami rewrites 146 blocks.

### Comment rules and the admission bar

ABAP-FIX-032 to 037 change comments and pragmas, not statements. Topic
`ABENCOMMENT`: a comment "is ignored when the program is generated by the
ABAP Compiler", so no comment change alters what a program does. The
admission bar of ADR 0001 therefore takes another form for them: a rule
must leave every comment that a tool reads, since there a change of text
is a change of behaviour of that tool. These are:

* pseudo comments, `"#EC …` (`ABENPSEUDO_COMMENT_SLIN`,
  `ABENPSEUDO_COMMENT_CI`) and `"#AU …` (`ABENPSEUDO_COMMENT_TEST_CLASS`),
  which hide check messages or set test properties, and pragmas `##…`
  (`ABENPRAGMA`), which are tokens;
* ABAP Doc, `"!` (`ABENDOCCOMMENT`), read by ADT, by the syntax check
  ("A violation of this rule produces a syntax check warning") and by the
  synchronization of short texts;
* lines that the ABAP Workbench generates and regenerates: the signature
  comments `*"` of function modules and class pools, the frames `*&` of
  the program editor's templates, and the lines ABAP Cleaner also treats
  as generated (`* <SIGNATURE>`, `* | `, `* +-`, `CommentIdentifier.java`,
  line 176);
* commented-out code, which a developer, or the editor's "uncomment",
  turns back into code;
* every comment inside a verbatim region (macro bodies, `EXEC SQL`, AMDP):
  there `*` and `"` may not mean the same, and origami never changes such
  a region (F.5).

Each section below says which comments it leaves for these reasons.

### ABAP-FIX-032: `"` instead of `*` for comment lines of text

ABAP Cleaner rule: `COMMENT_TYPE` ("Comment with ", not with * (for
text)", class `CommentTypeRule`). Options (`CommentTypeRule.java`, lines
86 and 87): `MeasureForLeadingAsterisks` ("remove", the default) and
`MeasureForTrailingAsterisks` ("convert to ---", the default). ABAP Cleaner
decides per section of `*` lines by a heuristic (`CommentIdentifier.java`,
1,251 lines: dictionaries of English and German words, ABAP keywords and
their case, punctuation), and converts a section when fewer of its lines
look like code than like text and fewer than three look generated
(`CommentTypeRule.java`, lines 114 to 156). origami does not reproduce the
dictionary heuristic; it converts a run only when none of its lines looks
like code by the test below, and writes the text as the two defaults do.
Minimum release: none. The rule needs engine stage E3 (comment changes).

**Pattern.** A **run** is a maximal sequence of `*` comment lines on
consecutive lines of the file, with no other line between them, all
leading the first token of the same statement (or the end of the file).
Lines that lead a statement's period count as well: `format` puts a period
in front of the comments that precede it (ABAP-SPACE-001), so they then
lead the next statement (or the end of the file).
For a line L, its **content** K is the text after its leading run of `*`,
without blanks at both ends. L is **code-like** when one of these holds:

1. K starts with `"`.
2. K contains `=`, `?=`, `+=`, `-=` or `&&` with a blank or the end of K
   on both sides, or `->` or `=>` with a letter, digit or `_` on both
   sides. The start of K counts as a blank in front of an operator and the
   end of K as a blank behind it (`= b` and `a =` hold); no other character
   may stand next to `=`, `?=`, `+=`, `-=` or `&&` (`a == b` and `a <= b`
   hold none of them), and for `->` and `=>` a letter, digit or `_` must
   stand on both sides, so the start or the end of K does not do.
3. K contains a letter, digit or `_` directly followed by `(` and then a
   blank, `)` or the end of K (`* call run(` is code-like).
4. K contains a character literal (`'…'`), a string literal (`` `…` ``) or
   a template (`|…|`), each on one line.
5. K starts with `(`, or ends with `)` or `).`.
6. The first word of K (up to the first blank, without a trailing `.`, `,`
   or `:`) is, in all upper or all lower case, one of `DATA` `TYPES`
   `CONSTANTS` `STATICS` `FIELD-SYMBOLS` `CLASS-DATA` `CLASS-EVENTS`
   `CLASS-METHODS` `METHODS` `EVENTS` `INTERFACES` `ALIASES` `TYPE-POOLS`
   `IF` `ELSE` `ELSEIF` `ENDIF` `LOOP` `ENDLOOP` `DO` `ENDDO` `WHILE`
   `ENDWHILE` `CASE` `WHEN` `ENDCASE` `TRY` `CATCH` `CLEANUP` `ENDTRY`
   `METHOD` `ENDMETHOD` `CLASS` `ENDCLASS` `INTERFACE` `ENDINTERFACE`
   `FORM` `ENDFORM` `FUNCTION` `ENDFUNCTION` `MODULE` `ENDMODULE` `PERFORM`
   `CALL` `SELECT` `ENDSELECT` `WITH` `ENDWITH` `PROVIDE` `ENDPROVIDE`
   `APPEND` `INSERT` `MODIFY` `DELETE` `READ` `CLEAR` `FREE` `MOVE`
   `CONCATENATE` `SPLIT` `CONDENSE` `REPLACE` `FIND` `TRANSLATE` `SHIFT`
   `WRITE` `RETURN` `EXIT` `CONTINUE` `CHECK` `RAISE` `MESSAGE` `ASSIGN`
   `UNASSIGN` `CREATE` `SORT` `COLLECT` `AUTHORITY-CHECK` `COMMIT`
   `ROLLBACK` `SUBMIT` `LEAVE` `SET` `GET` `EXPORTING` `IMPORTING`
   `CHANGING` `RECEIVING` `EXCEPTIONS` `TABLES` `INCLUDE` `REPORT`
   `PARAMETERS` `SELECT-OPTIONS` `ADD` `SUBTRACT` `MULTIPLY` `DIVIDE`
   `ASSERT` `OPEN` `CLOSE` `FETCH` `UPDATE` `AT` `ENDAT` `NEW` `DEFINE`
   `END-OF-DEFINITION`, or K starts with `DATA(`, `FINAL(` or
   `FIELD-SYMBOL(` in any letter case (`Data(` too).
7. K ends with `.`, `,` or `:`, and its first word consists of two or more
   upper-case letters, digits, `_` and `-`, with at most a trailing `.`,
   `,` or `:`. The first word has two or more characters (without that
   trailing character), each an upper-case letter, a digit, `_` or `-`; at
   least one upper-case letter is not required, so `10:` and `--,` hold.

In this test a tab counts as a blank. A letter, a digit and an upper-case
letter (conditions 2, 3 and 7) are those of Unicode, not only of ASCII: a
letter is a character with the property Alphabetic, a digit one of the
general categories Nd, Nl and No, an upper-case letter one with the
property Uppercase (`ä` is a letter, `Ä` an upper-case letter).

L is **generated** when its text starts with `*"`, `*&`, `* <SIGNATURE>`,
`* | ` or `* +-`, or is exactly `* |` (the same line with its trailing
blank lost).

A run is rewritten when none of its lines is code-like or generated, no
line holds a tab, a carriage return or any other control character, and it
lies in no verbatim region (the lexer reads none there). A run with such a
character in any line is left as written.

**After.** One comment edit (a change) per line of the run, for every line
of the run in the same step: a run is converted as a whole or not at all,
never one part of it. With T the text of the line after its first `*`: a
leading run of `*` in T is removed when T holds, anywhere after that run,
a character other than `*` and blank (not only directly after it: in
`**** heading ****` a blank follows the run, and the run is removed); a
trailing run of `*` is replaced by as many `-`; then the smallest number
of leading blanks that a non-empty line of the run has in T is removed
from each line's T. The new text is `" ` followed by T, or `"` when T is
empty. `format` then indents the line like the statement it leads.

Two consequences of these steps (examples below). The smallest number of
leading blanks is taken across the whole run, after the runs of `*` are
removed or replaced: a line of two or more `*` only, which becomes
`" ----`, has no leading blank and makes it 0, so the blanks of the other
lines stay (`*****` and `*   first` become `" ----` and `"    first`). And
a line whose leading run of `*` is removed keeps the blanks behind that
run, as its own indentation (`*** x` and `*text` become `"  x` and
`" text`).

**Why the conditions.** Topic `ABENCOMMENT`: "The `*` character in the
first position of a line in a program defines the entire line as a
comment", and "The `"` character at any position defines that all of the
remaining content in the line is a comment"; a comment line "can be
defined either by the `*` character in the first position in the program
line or by the `"` character at any position of an otherwise blank program
line". Both are comment lines; changing one into the other changes nothing
the compiler sees. What the change can affect are the readers of the
second list of "Comment rules and the admission bar": generated lines (the
generated test, and conditions 1 and 6 for `*"` lines with signatures) and
commented-out code (conditions 1 to 7). The test is deliberately
one-sided: a run with a single code-like line stays as a whole, so a line
of code inside a block of text is not converted, and a line of text that
looks like code only leaves its run unchanged. The runs are those of
ABAP Cleaner (a blank line ends one, `CommentTypeRule.java`, line 148)
without the comment lines inside a statement, which ABAP Cleaner does not
treat either. The new text follows ABAP Cleaner's defaults for separators
(`**** heading ****` becomes `" heading ----`); its relative indentation
within the run stays.

The run and the test read only the comment texts and line breaks of the
input, and the output has no `*` line left in the run, so a second run
finds nothing (F.8). A `"` line need not start in column 1, unlike a `*`
line (GEN-COMMENT-001).

**Excluded, and why:**

* Runs with a code-like line: commented-out code, conditions 1 to 7.
* Runs with a generated line: tool-read.
* Runs with a tab in a line: the pattern (the leading blanks that "After"
  removes are counted, and a tab has no fixed width). Runs with another
  control character in a line, such as a lone carriage return: the pattern
  (the engine refuses a changed comment that holds a line break, F.4).
* `*` lines inside a statement (other than in front of its period), and
  lines in verbatim regions: the pattern.
* `"` comments, ABAP Doc, pseudo comments: not `*` lines.

**Examples.**

```abap
before: * compute the total
        lv_total = lv_net + lv_tax.
after:  " compute the total
        lv_total = lv_net + lv_tax.

before: **** heading ****
after:  " heading ----

before: *****
        *   first
after:  " ----
        "    first

before: *** x
        *text
after:  "  x
        " text
```

Not rewritten:

```abap
*    lo_contract_exp->assert_equals( lo_contract_act ).   " condition 2
* call run(                                               " condition 3
*&---------------------------------------------------------------------*
*&      Form  create_fieldcat                              " generated
*"  IMPORTING
*"     VALUE(IV_NAME) TYPE  STRING                         " generated
```

**Interaction.** None with the rules before it. ABAP-FIX-033 and 034 do not
read comment lines.

**Differences from ABAP Cleaner 1.29.2:**

* `code-like`: ABAP Cleaner converts a run with code-like lines when its
  dictionary finds more text than code. On the corpus 2,210 lines.
* `generated`: ABAP Cleaner converts a run with a line origami takes as
  generated (`* | `, `* +-` within a run of text). On the corpus 0 lines: `fix-compare` assigns a
  run to the first condition of the pattern it fails, and the runs with a
  generated line also hold a code-like line.
* `in-statement`: ABAP Cleaner converts `*` lines that origami does not
  read as comment lines in front of a statement (inside a statement, or
  in a verbatim region). On the corpus 0 lines: the lines inside
  statements that the lexer reads are none (the comparison counts the lines
  the lexer reads as comments, 18 fewer than the simulation's 7,713, which
  lie in verbatim regions).
* `text-heuristic`: origami converts lines whose section ABAP Cleaner
  takes as code or as generated by its dictionary (lists of field names,
  `* LOCAL FILE RECORD`). On the corpus 68 lines.
* `indent`, `separator`: blanks inside the comment and the exact form of
  separators; layout, which the comparison does not see.
* Same in both: 5,485 of the 7,695 lines ABAP Cleaner converts (in 596
  files); origami converts 5,553 lines (in 561 files), 5,583 over all
  files, those ABAP Cleaner cannot parse included.

### ABAP-FIX-033: No end-of comments that repeat the opener

ABAP Cleaner rule: `END_OF_COMMENT` ("Remove end-of comments", class
`EndOfCommentRule`). Options (`EndOfCommentRule.java`, lines 96 to 98):
`EndOfCommentActionInsideMethod` and `EndOfCommentActionOutsideMethod`
("remove if redundant", the defaults) and `LineLimitInsideMethod` (50:
"Keep comment in method if opening command is > 50 lines away"). origami
removes only comments that its opener's tokens already say, and counts
statements instead of lines. Minimum release: none. The rule needs engine
stage E3 (comment removal).

**Pattern.** A statement S is taken when all of these hold:

1. S closes a block and opens none (section "Terms", "Blocks"): its lead
   word starts with `END` (`ENDIF`, `ENDLOOP`, `ENDMETHOD`, `ENDCLASS`, …),
   and the structural pass pairs it with an opener O.
2. An end-of-line comment C trails the period of S, and C's text does not
   start with `"!`, `"#` (pseudo comments, in any letter case) or `""`.
3. C **repeats** O. With b the text of C without its `"` and without
   blanks at both ends, two texts are formed: c1, b without a trailing
   `.`, `..`, `...` or `....` and then with all blanks removed, and c2, b
   with all blanks removed and then without a trailing `.`, `..`, `...` or
   `....` (the longest of the four that the text ends with is removed, so
   five dots leave one). Each of c1 and c2 is not empty and equals the texts of O's
   tokens W(i) to W(j), concatenated without blanks, for i = 1 or i = 2
   and some j ≥ i. W(1), W(2), … are O's tokens without its period and
   its pragmas. A token's text is taken as written, blanks inside it (a
   literal such as `'a b'`) included, so a comment that repeats such a
   token is not taken. Letter case is ignored for the ASCII letters `a`
   to `z` only; every other character must be equal.
4. If S's lead word is not `ENDMETHOD`, `ENDFUNCTION`, `ENDFORM`,
   `ENDMODULE`, `ENDCLASS` or `ENDINTERFACE`, at most 20 statements stand
   between O and S, whether the block lies in a procedure or outside
   every procedure.

**After.** A comment edit that removes C.

**Why the conditions.** A comment changes nothing the compiler sees
(`ABENCOMMENT`). The risk is to delete information: condition 3 takes a
comment only when its whole text is already written in O's tokens, from
O's first or second token on (with or without the lead word: `" IF
<lft_tab> IS ASSIGNED.` and `" <lft_tab> IS ASSIGNED` for `IF <lft_tab> IS
ASSIGNED.`), up to an abbreviation by dots. A comment that names another
block (`" lcl_x DEFINITION` behind the `ENDCLASS` of `lcl_x
IMPLEMENTATION`) or says anything else stays. The two orders of
condition 3 differ only for dots apart from each other at the end
(`" IF x. .`, c1 `IFx.` and c2 `IFx`); a comment is taken only when it
repeats O under both. Condition 2 keeps the comments tools read.
Condition 4 replaces ABAP Cleaner's 50 lines inside a method, a layout
measure that `format` changes, by statements, and applies them outside
procedures too, where ABAP Cleaner sets no limit; 20 comes
closest on the corpus (with 40, origami also removes a comment ABAP
Cleaner keeps; with 15, it keeps 5 that ABAP Cleaner removes). Topic
`ABENCOMMENT` itself shows such end-of comments in its recommended
example (`ENDMETHOD. "main`); the Clean ABAP style guide, which ABAP
Cleaner follows, advises against them. The rule is opt-in like every
other.

**Excluded, and why:**

* Comments that say more than O's tokens, or something else: condition 3.
* Pseudo comments and ABAP Doc behind a closer: condition 2.
* End-of comments of blocks of more than 20 statements, in a procedure or
  outside one, except behind `ENDMETHOD`, `ENDFUNCTION`, `ENDFORM`,
  `ENDMODULE`, `ENDCLASS` and `ENDINTERFACE`: condition 4.
* `ELSE`, `ELSEIF`, `WHEN`, `CATCH` (they close and open): condition 1.
* Comment lines in front of a closer: condition 2.
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: ENDIF. " IF <lft_tab> IS ASSIGNED.
after:  ENDIF.

before: ENDFORM.                    "set_requests
after:  ENDFORM.

before: ENDCLASS.       "lcl_Adf_Service_Reprocess_T
after:  ENDCLASS.
```

Not rewritten:

```abap
ENDLOOP. " at items          (O is LOOP AT lt_items …: condition 3)
ENDIF. "#EC NEEDED           (a pseudo comment: condition 2)
ENDCLASS. " lcl_x DEFINITION (O is CLASS lcl_x IMPLEMENTATION)
ENDIF. " IF x. .             (O is IF x.: c1 is IFx., condition 3)
ENDIF. " IF x = 'a b'        (O is IF x = 'a b'.: c1 is IFx='ab', condition 3)
```

**Interaction.** ABAP-FIX-034 runs after this rule; a pseudo comment
behind a closer is left here and may become a pragma there.

**Differences from ABAP Cleaner 1.29.2:**

* `far`: ABAP Cleaner removes a comment that condition 4 keeps (more than
  20 statements, and at most 50 lines inside a method or any number
  outside one). On the corpus 2.
* `fuzzy`: ABAP Cleaner also matches a comment to parts of an identifier
  (`" at items` for `LOOP AT lt_items`, `EndOfCommentRule.java`, lines 195
  to 211) and skips keywords anywhere in O. Expected: 0 on the corpus.
* Same in both: 338 of the 340 comments ABAP Cleaner removes (in 54
  files); origami removes 338 (in 53 files).

### ABAP-FIX-034: Pragma instead of pseudo comment

ABAP Cleaner rule: `PSEUDO_COMMENT` ("Replace obsolete pseudo comments
with pragmas", class `PseudoCommentRule`). No options. Its pairs of
pseudo comment and pragma come from the resource `pseudo_comments.txt` in
the plug-in, "derived from table SLIN_DESC (columns PSEUDO_COM and PRAGMA)
by excluding NOCOMMENT entries and correcting pragma 'ENHOK' into
'ENH_OK'" (its first line): 133 pseudo comments; one, `LIT_INCOMP`, has
two pragmas and is dropped (`PseudoCommentRule.java`, lines 92 to 137).
origami's pairs come from the output of the program `ABAP_SLIN_PRAGMAS`,
which the documentation names for them (below), on a system with
`SAP_BASIS` 816, support package 1; the list was supplied by the
maintainer on 2026-12-01. It has one row per message of the extended program check; the
pairs are committed as `crates/origami_fix/data/abap_slin_pragmas.tsv`
(pseudo comment and pragma, without the message texts), which the rule
and its check both read: 138 pairs of 137 pseudo comments. One,
`LIT_INCOMP`, has two pragmas, `LIT_COMPATIBLE` and `LIT_INCOMP`, one per
message. Five pragmas belong to several pseudo comments: `AUTH_OBJ_OK`
(`AUTOBJ_DEP`, `AUTOBJ_OBS`, `AUTOBJ_WRO`), `CURSOR_LOST` (`CURS_LOST`,
`CURS_PERF`), `FM_SUBRC_OK` (`FB_NORC`, `FB_RC`), `FM_UPDATE_OK`
(`FB_NO_UPD`, `FB_UPD_ILL`) and `MG_MISSING` (`MG_MISSING`,
`MG_PAR_CNT`). Minimum release: 7.02 (`ABENNEWS-71-PRAGMAS`: "From ABAP
release 7.0, EhP2, pragmas can be used"; ABAP Cleaner requires the same,
line 53). The rule needs engine stage E3 (a created pragma with the
change of its pseudo comment).

**Pattern.** An end-of-line comment C is taken when all of these hold:

1. C trails a `PERIOD` or `COMMA` token P (not a colon, not another
   token: the pseudo comment ends a statement or an element of a chain).
   A `COMMA` counts only when it ends an element of a chain: a `COLON`
   stands in front of it in its statement, and it stands outside every
   bracket (section "Terms"). A comma of a SQL column list (`SELECT a, b
   FROM …` without a colon) or inside a bracket is not one.
2. C's text is `"#EC` (in any letter case), one blank, an ID of upper-case
   letters, digits and `_`, and then nothing, or one blank and a text R
   that does not start with a blank or a tab. A pseudo comment with more
   than one blank behind its ID is left as written. R is the rest of C's
   text after the ID and the one blank, as the lexer gives the comment, which
   ends at its last character that is no blank, tab or carriage return: R
   never ends in a blank, and `"#EC NEEDED ` with a blank behind the ID and
   nothing else is `"#EC NEEDED`; the new comment is `" ` and R as written.
3. The ID is one of the 136 pseudo comments that have exactly one pragma
   in `abap_slin_pragmas.tsv` (all but `LIT_INCOMP`); so no `CI_` pseudo
   comment (Code Inspector), no `*`.
4. The statement part that P ends (from the previous `PERIOD`, `COMMA` or
   `COLON` to P) holds no pragma with the same code. A pragma's code is
   its text after `##` up to a `[` (without its parameters); it is
   compared with the pragma of the ID ignoring the letter case of ASCII
   letters, so `##needed` in the part leaves `"#EC NEEDED`.

**After.** One edit unit (E3): a created pragma `##` + the pragma of the
ID, in upper case, directly in front of P, and a comment edit of C: C is
removed when R is empty or `.` (`"#EC NEEDED .`, one blank in front of
the dot, goes as a whole), and otherwise changed to `" ` + R.

**Why the conditions.** Topic `ABENPSEUDO_COMMENT_SLIN`: "When pragmas
were introduced, corresponding pragmas (`##...`) were introduced for all
`"#EC...` pseudo comments. These pragmas should be used instead of the
pseudo comments", and "The program `ABAP_SLIN_PRAGMAS` shows which pragmas
are to be used instead of the obsolete pseudo comments"; its example
replaces `"#EC NEEDED` behind `DATA: a TYPE string,` with `##needed`
before the comma. Topic `ABENPRAGMA`: "A pragma applies to the current
statement, that is to the statement that ends at the next `.` or `,`", and
the allowed positions are "At the end of a line, only followed by `.`,
`,`, or `:`". A pseudo comment behind P concerns the statement or element
that P ends; the pragma directly in front of P applies to exactly that
part (condition 1), and stays in an allowed position whatever `format`
does with the lines, since `format` keeps a pragma glued to the period or
comma behind it (ABAP-SPACE-001). A pseudo comment after a colon would
need its pragma in front of the colon, which applies "to the entire
chained statement" (as ABAP Cleaner notes, lines 193 to 199): left. Topic
`ABENPSEUDO_COMMENT_CI`: Code Inspector pseudo comments "have not yet been
replaced by pragmas" (condition 3). Condition 3 also leaves an ID with two
pragmas: which of them stands for the pseudo comment depends on the
message, which the source does not show. A pragma that several pseudo
comments share is no reason to leave them, in this direction (pseudo
comment to pragma; the reverse would not be unique): the list assigns
`CURSOR_LOST` to each of the two messages that `CURS_LOST` and
`CURS_PERF` stand for, so either becomes the pragma the system names for
its message (and hides both messages, as when written by hand); the same
holds for the other four shared pragmas. Topic `ABENPRAGMA`: "The
description of a message in the extended program check also indicates
the pragma that can be used to hide it". It also says that "Unknown,
formally incorrect, or incorrectly parameterized pragmas produce a syntax
warning", so a pragma from a wrong pair would show itself.

The text R after the ID is ignored by the extended program check (ABAP
Cleaner, line 157) and stays as a comment. `"#EC` with a lower-case ID is
not taken: ABAP Cleaner states that such a pseudo comment has no effect
(line 153), and a pragma would give it one.

**Excluded, and why:**

* Pseudo comments as comment lines, or behind a token other than a period
  or comma, or behind a colon, or behind a comma that ends no element of
  a chain: condition 1.
* `"#EC CI_…`, `"#EC *`, IDs with no pragma or two pragmas in the list,
  lower-case IDs, more than one blank behind the ID: conditions 2 and 3.
* A part that already holds the pragma, in any letter case or with
  parameters: condition 4.
* `"#AU` pseudo comments of test classes: condition 2 (they have real
  additions, `RISK LEVEL` and `DURATION`, not pragmas).
* Macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DATA: a TYPE string, "#EC NEEDED
              b TYPE string.
after:  DATA: a TYPE string ##NEEDED,
              b TYPE string.

before: lv_x = 'abc'. "#EC NOTEXT some text
after:  lv_x = 'abc' ##NO_TEXT. " some text

before: DATA d TYPE string. "#EC NEEDED .
after:  DATA d TYPE string ##NEEDED.

before: super->constructor( ) "#EC NOTEXT
          .
after:  super->constructor( ) ##NO_TEXT.
```

Not rewritten:

```abap
DATA: "#EC NEEDED                         (behind a colon: condition 1)
  c TYPE string.
SELECT carrid, "#EC NEEDED                (no colon in front: condition 1)
       connid FROM spfli INTO TABLE @lt.
lv_x = 'abc'. "#EC NOTEXT  some text      (two blanks: condition 2)
DATA e TYPE string ##needed. "#EC NEEDED  (same code: condition 4)
CALL METHOD lo_x->m "#EC CI_SUBRC         (Code Inspector: condition 3)
  EXPORTING a = 1.
zcl_x=>m( 'a' ). "#EC LIT_INCOMP          (two pragmas: condition 3)
```

**Interaction.** ABAP-FIX-033 runs before it and leaves pseudo comments.
The pragma is a token; later rules treat it as any pragma.

**Differences from ABAP Cleaner 1.29.2:**

* `mid-statement`: ABAP Cleaner also replaces a pseudo comment behind
  another token, at the end of a line inside a statement, by a pragma at
  that place. On the corpus 3.
* `several-blanks`: ABAP Cleaner replaces a pseudo comment whose text R
  stands behind more than one blank after the ID (`"#EC NEEDED     for
  future …`); origami leaves it as written (condition 2). On the corpus 5.
* `comment-line`: ABAP Cleaner moves a pseudo comment on a line of its own
  in an empty block to a pragma of the statement before it
  (`PragmaPositionRule.pragmaBelongsToPrevCommand`). Expected: 0.
* `cleaner-only-id`: `ENHOK`, which ABAP Cleaner's table maps to `ENH_OK`
  (its correction of SLIN_DESC) and the system list does not have; ABAP
  Cleaner replaces it, origami leaves it. Expected: 0 (no `"#EC ENHOK`
  on the corpus).
* `system-only-id`: `AUTOBJ_DEP`, `AUTOBJ_OBS`, `COMMON_OK`, `FM_EXC_OK`
  and `NON_UTC`, which only the system list has; origami replaces them,
  ABAP Cleaner does not. Expected: 0 (none on the corpus).
* No ID has a different pragma in the two tables; ABAP Cleaner also
  drops `LIT_INCOMP` and replaces the IDs of shared pragmas.
* Same in both: 676 of the 684 pseudo comments ABAP Cleaner replaces (in
  61 files), most of them `NOTEXT` and `SUBRC_OK`. The 8 others: the 3 of
  `mid-statement` and the 5 of `several-blanks`. Both keep the Code
  Inspector pseudo comments. The system list changed the set of IDs
  replaced (136 instead of 124: the eight IDs of shared pragmas and the
  five of `system-only-id` added, `ENHOK` dropped), not this count: none
  of these 14 IDs occurs on the corpus (section "ABAP-FIX-032 to
  ABAP-FIX-037: ABAP Cleaner side").

### ABAP-FIX-035: No `lang` in synchronized ABAP Doc short texts (not planned)

ABAP Cleaner rule: `ABAP_DOC_LANG` ("Remove lang="en" from ABAP Doc",
class `AbapDocLangRule`). Option (`AbapDocLangRule.java`, line 71):
`RemoveNonEnglishLang` (off). It removes `lang="en"` from `<p
class="shorttext synchronized" lang="en">` (line 90), "since anyway, only
the original language of the ABAP object is allowed, as defined in TADIR"
(its description). On the corpus it changes 16 lines in 10 files.

Not planned. Topic `ABENDOCCOMMENT`: the attribute `lang` "must be used to
specify the original language of the repository object as a two-character
ISO code, otherwise, a syntax check warning occurs. This attribute makes
it clear in which language the short text should be specified in the
source code. It is also intended for future enhancements regarding the
translatability of short texts." ABAP Doc is read by tools (section
"Comment rules and the admission bar"). When `lang="en"` is right, it is
documented information that the removal loses; when it is wrong, the
removal makes a syntax check warning disappear. Which of the two holds
depends on the original language of the object, which the file does not
show.

### ABAP-FIX-036: Parameters of ABAP Doc in the order of the signature (not planned)

ABAP Cleaner rule: `ABAP_DOC_PARAMETERS` ("Add missing parameters to ABAP
Doc", class `AbapDocParametersRule`). Options
(`AbapDocParametersRule.java`, lines 101 to 107): `AddParameters` and
`AddExceptions` ("Only to non-synchronized ABAP Doc"),
`OnlyAddToExistingDetails` (off), `Update order` (on), `DeleteParameters`
and `DeleteExceptions` ("Only if description is empty"). It reads the
method's signature from the `METHODS` statement the ABAP Doc stands in
front of (lines 135 to 156) and adds empty `"! @parameter name |` and `"!
@raising name |` lines, reorders sections and deletes sections of
parameters that do not exist (lines 158 to 239). On the corpus it adds 157
lines in 19 files and reorders and deletes none.

Not planned. What is checkable: the signature stands in the same
statement, so the names of a `METHODS` statement that is not a chain are
tokens (after `IMPORTING`, `EXPORTING`, `CHANGING`, `RETURNING VALUE( )`,
`RAISING`, `EXCEPTIONS`), and whether ABAP Doc is synchronized is in its
text. What is not: topic `ABENDOCCOMMENT` requires each `@parameter` to be
"followed by the corresponding documentation, separated by `|`"; an empty
one adds no documentation, and whether ADT and the syntax check accept it
without a message is not documented. Deleting a section of a parameter
that does not exist removes a syntax check warning, a change for a tool.
Reordering alone is documented as equivalent ("The arrangement of the
parameter interface documentation of procedures does not depend on the
order of the corresponding declarations"), but nothing on the corpus would
change. A later version can specify the reordering, with comment changes
of E3 (the lines of the block get each other's texts).

### ABAP-FIX-037: Pragmas in front of the period (not planned)

ABAP Cleaner rule: `PRAGMA_POSITION` ("Move pragmas to correct position",
class `PragmaPositionRule`). Option (`PragmaPositionRule.java`, line 93):
`MovePragmaFromLineStartToEnd` (off). By default it moves only pragmas
that stand where topic `ABENPRAGMA` does not allow them: after a period,
comma or colon, in the middle of a line, or on a line of their own in
some blocks (lines 148 to 190). On the corpus it changes nothing: of the
1,056 pragmas, 996 stand directly in front of a period, comma or colon, 2
at the start of a line and 58 at the end of a line inside a statement, all
allowed positions.

Not planned. Topic `ABENPRAGMA`: "Incorrectly positioned pragmas for
warnings in the syntax check have no effect." Moving a pragma from a
wrong position to a right one gives it an effect it did not have, which is
a change for the check tools, and the moves ABAP Cleaner makes by default
are all of that kind. The moves between allowed positions (its option,
off by default) keep the effect ("A pragma applies to the current
statement, that is to the statement that ends at the next `.` or `,`")
when they cross no period, comma or colon, but they are a choice of
layout, and the allowed positions are defined by lines, which `format`
owns: `format` keeps a pragma at the end of a line where it is (checked
with `VALUE #( ##NO_TEXT` followed by a line break) and a pragma in front
of a period glued to it. E3 specifies the moved pragma, so that a later
rule could make such a move without a new engine stage.

### ABAP-FIX-038: Known CDS names in CamelCase

ABAP Cleaner rule: `CAMEL_CASE_NAME` ("Use CamelCase for known CDS names",
class `CamelCaseNameRule`, package `rules/prettyprinter`). It "changes known
VDM CDS view names and field names to CamelCase", from two tables it ships
(below), and "does not distinguish between structures from ABAP or CDS View
context" (its own hint). Options (`CamelCaseNameRule.java`, lines 142 to
156): `ProcessViewNames` and `ProcessFieldNames` (on), `ProcessComments`
(on: commented-out rows of `VALUE` and `NEW`), `MinLengthOfSureMatch` (11),
`RequireApprovalForSureMatch` (off), `ContextAllKnownAction` ("change all
known field names in the context"), `ContextWithUnknownAction` ("do not
change any field names in the context"), `DeviationAction` (correct an
existing mixed-case name "if it differs from an approved name"), and the
files of custom view and field names (`CustomViewNames.txt`,
`CustomFieldNames.txt` in the profile folder; none by default). ABAP Cleaner
decides per name from its parser's structure information (`StrucElement`:
whether a token names a structure, a component or a parameter) and groups
the names of one `VALUE` constructor, one SQL statement, one table key and
so on into a context, in which a known name is changed only together with
the others (lines 368 to 441). origami has no such information. It changes
a name only where the tokens show its role, a component behind `-` or the
first part of a word, and only when the known spelling is a **sure match**,
as ABAP Cleaner calls a spelling that ABAP's own style, with underscores
between words, could not have produced. Minimum release: none; the output
does not depend on the release.

**Data.** ABAP Cleaner 1.29.2 ships the known names as two resources of its
plug-in, `camel_case_field_names.txt` (219,442 entries, 3,713,524 bytes) and
`camel_case_view_names.txt` (159,191 entries, 2,695,632 bytes). They hold no
names: each line after three header lines (`24`, the technical version
ABAP Cleaner requires; `28`, the version that wrote the file; the number of
entries) is one 64-bit value in 1 to 16 lower-case hexadecimal digits,
whose upper 32 bits are a hash of the name in upper case and whose lower 32
bits are its **case bits** (`CamelCaseNames.java`, lines 287 to 326 and 402
to 419). ABAP Cleaner writes the values with Java's `Long.toHexString`,
which drops leading zeros: 15,473 lines of the field table and 9,948 lines
of the view table have fewer than 16 digits (`4282a2141045`). ABAP
Cleaner's maintainers derive them from SAP's catalogue of VDM view and
field names, approved and not yet approved (`preprocessFromGTNC`, lines 176
to 273; bit 31 of the case bits marks an approved name), and publish them
under Apache-2.0 with the rest of ABAP Cleaner. The rule and its check
both read them as committed in
`crates/origami_fix/data/abap_cleaner_field_names.txt` and
`abap_cleaner_view_names.txt`: the three header lines replaced by one line
that starts with `#` (source, tag `v1.29.2`, licence and copyright, and that
the header was replaced), every other line as in the resource. The build
converts them into sorted binary tables, and only with the feature
`cds-names` of `origami_fix` (section "ABAP-FIX-038 and ABAP-FIX-039: ABAP
Cleaner side"). In this section a **lower-case letter** is one of `a` to
`z` and an **upper-case letter** one of `A` to `Z`; no other character is
a letter. For a word part P (below) of n characters, n at most 30:

* U is P with the letters `a` to `z` in upper case, and **h(P)** is Java's
  `String.hashCode` of U as an unsigned 32-bit number: h = U(1)·31^(n−1) +
  U(2)·31^(n−2) + … + U(n), modulo 2^32, with each character's code (all
  characters of P are ASCII, see "Pattern").
* P is **known** in a table when an entry's upper 32 bits equal h(P) (they
  are unique within a file) and its case bits b, with bit 31 (approval)
  cleared, equal 2^n plus a sum of distinct powers 2^(i−1), 1 ≤ i ≤ n:
  bit n marks the length, and an entry for a name of another length with
  the same hash is no match (lines 757 to 760).
* The **spelling** S(P) of a known P is P with each letter changed by its
  bit: the i-th character in upper case where bit i−1 of b is set and in
  lower case where it is not. Every other character (a digit, `_`, `/`)
  stays as it is, whatever its bit. S(P) has the length of P.
* S is a **sure match** when it holds a lower-case letter directly followed
  by an upper-case letter (`yN` in `CountryName`), or an upper-case letter
  or digit followed by an upper-case letter and a lower-case letter (`IDs`,
  `1Xy`), the three adjacent (lines 716 to 763, `hasUpperAfterLower`).

**Pattern.** A `WORD` token W is a candidate when all of these hold:

1. W is not in keyword position as the first token of its statement, nor
   as the first token of its statement that is no `PRAGMA`
   (`##NEEDED i_countrytext lv_x.`). Keyword position is the test of
   "Terms" with W in place of the first token and the token after W in
   place of the second; a W directly in front of the period is in keyword
   position. W does not stand behind a selector: the token in front of W
   is no `SELECTOR`, glued to W or not (no `->attr`, `=>attr` or `~comp`),
   and no `WORD` whose text ends in `->`, `=>` or `~` (the lexer reads
   `lo_obj-> attr` as the `WORD` `lo_obj->` and the `WORD` `attr`, as it
   reads `lo->(name)`; section "Local declarations (E5)", "Dynamic
   access"). W lies in no verbatim region.
2. W's text, split at each `-`, gives its **parts**; the first is W's head,
   the others its components. A part is a **name part** when it is not
   empty, has 1 to 30 characters, each an ASCII letter, a digit, `_` or
   `/`, and starts with a letter, `_` or `/` (`/dmo/i_agencytp`,
   `countryname`; not `<ls_x>`, `%element`, `1`, `2(3)`).
3. A part is **taken** when it is a name part whose letters are all lower
   case or all upper case (a part already in mixed case is left; a part
   without letters counts as one case, but its spelling is never a sure
   match), and
   either it is a component, known in the field table, with a sure-match
   spelling of 11 or more characters; or it is the head, known in the view
   table, with a sure-match spelling.
4. At least one part of W is taken.

**After.** The edit names W; its sequence is one new `WORD`, not glued if W
is not, glued if W is, whose text is W's text with each taken part replaced
by its spelling S(P), and, when W's text holds no lower-case letter (no
`a` to `z`), every other part in lower case (letters `A` to `Z` become `a`
to `z`). When W's text holds a lower-case letter, every other part stays as
it is. W keeps its comments as in ABAP-FIX-001. The anchor is W.

```abap
before: DATA lv_name TYPE i_countrytext-countryname.
after:  DATA lv_name TYPE I_CountryText-CountryName.
```

**Why the conditions.** Topic `ABENLOWER_UPPER_CASE_GUIDL`: "ABAP is not
case-sensitive for ABAP words … nor for operators and names of operands",
and "case-sensitivity in ABAP source code is not significant in the syntax
outside of character literals (that is, text field literals in single
quotes ('), text string literals in backquotes (\`), and string templates
in vertical bars (|))"; topic `ABENNAMING_CONVENTIONS`: "Since ABAP is not
case-sensitive, the names of program-internal objects are not case-sensitive
either". The names that the tables hold are names of the repository, CDS
entities and their elements: topic `ABENCDS_GENERAL_SYNTAX_RULES`, "Names
are not case-sensitive" (`MYVIEW`, `myview` and `myView` "all identify the
same operand"), and topic `ABENCDS_DEFINE_VIEW_ENTITY`, the name of a CDS
view entity "is not case-sensitive (it is transformed internally into
uppercase letters)"; topic `ABENBDL_GENERAL_SYNTAX_RULES` says the same of
the names of a behaviour definition, which EML statements use. A `WORD`
token is never a literal, a template part or a comment (they are tokens of
other kinds or no tokens), so the edit changes letter case only where it is
not significant, whatever W names: a CDS entity, a component of a DDIC
structure, a local variable, a type that hides a DDIC type of the same name
(the hiding does not depend on letter case either). The places the
documentation names as exceptions are not tokens the rule edits:
"dynamic programming, where the names of operands usually have to be
specified in uppercase" concerns the content of literals and data objects;
static names that the runtime passes on as text are converted to upper
case (topic `ABAPCALL_TRANSFORMATION`: "If specified statically (`b1`,
`b2`, ...), uppercase is used"); a macro call needs no exclusion, since
its operands "replace the placeholders literally" and "In addition to the
content of the literals, the characters are converted to uppercase
letters" (topic `ABENMACRO_INCLUDE`), so the case of an operand is lost
even where the macro body places it in a literal (the topic's example
`write: / 'The result of &1 &2 &3 is', &4.`). Text symbols (`TEXT-a01`)
and the offsets of `+2(3)` are no name parts of 11 characters with a sure
spelling (condition 2 and 3). Inside a macro body, `EXEC SQL` and AMDP the
names are SQL or text of other languages (case may matter in Native SQL
with quoted names), and origami never changes a verbatim region (F.5).

The conditions beyond letter case decide where the change is wanted, not
whether it is safe. Condition 3 takes field names only behind a `-`, where
the token says that a component of a structure is meant, and only sure
matches of at least 11 characters, ABAP Cleaner's own threshold for a name
it changes outside a context (`MinLengthOfSureMatch`); a short or
one-word field name (`price`, `status`, `country`) is as likely a
component of an ABAP structure. It takes view names wherever they are the
first part of a word, but only sure matches, so that `i_country` (also a
common name of an importing parameter) or `/dmo/i_carrier` stays; a view
name with a sure spelling (`I_CountryText`, `/DMO/I_AgencyTP`) is unlikely
to be anything else. Words behind `->`, `=>` and `~` are attributes,
methods, interface components or SQL columns behind an alias; they are left
(ABAP Cleaner also leaves the words behind `->` and `=>`; behind `~` it
changes a column of ABAP SQL, `dtab~AnyComponent`, which happens nowhere
on the corpus). A part in mixed case was spelled on purpose and stays.

Condition 1 keeps the rule off keywords. A keyword in keyword position is
never a candidate; anywhere else, a keyword would have to be a name part
taken by condition 3: of the 12,732 words in upper case in ABAP Cleaner's
grammar resource (`grammar.txt`, its keywords and additions among them)
and their parts between hyphens, none is known in the view table with a sure
spelling, and one, `ERRORMESSAGE`, is known in the field table with a
sure spelling of 11 or more characters (`ErrorMessage`); it is no part
behind a `-` of any keyword. Checked again when the tables are updated
(below).

**The tables are hash tables.** A name not in SAP's lists whose upper-case
hash and length equal those of a listed name gets that name's case bits
(the table cannot tell them apart; ABAP Cleaner has the same limit). The
result is still a change of letter case only, so the equivalence above
holds; the spelling may look arbitrary. The rule and its check use the
same tables, so they agree.

**Stability (F.8).** Every spelling the rule writes has a lower-case letter
and an upper-case letter (a sure match has both), so the new token has a
lower-case letter, and `format` keeps it (ABAP-CASE-002: only a word
without a lower-case letter is printed in lower case). When W has no
lower-case letter, `format` would have printed all of it in lower case;
the rule writes the parts it does not take in lower case for that reason,
so that `fix` gives the same token in its first run as in a run on its
own output (`LS_X-COUNTRYNAME` becomes `ls_x-CountryName` at once, not
`LS_X-CountryName`, nor `ls_x-countryname` and then `ls_x-CountryName`).
A taken part is no longer in one case after the edit, so a second run
takes nothing.

**Run-time check (F.3).** For the edit with range W and the new token N,
written from this section and the tables alone:

* the range is the one token W, the anchor, a `WORD` that satisfies
  condition 1 (both first tokens, a selector in front glued or not, a
  `WORD` in front that ends in a selector), and the sequence one new `WORD`
  with W's `glued` flag;
* N and W have the same length and the same text when letters `a` to `z`
  and `A` to `Z` are compared without regard to case (every other
  character equal);
* split both at `-`, at the same places; for each part P of W and the part
  Q of N at the same place: if P is taken (conditions 2 and 3, with the
  tables), Q is S(P); otherwise Q is P in lower case when W has no
  lower-case letter (`a` to `z`), and Q is P when it has one;
* at least one part of W is taken.

**Excluded, and why:**

* Field names that are the first part of a word (an ABAP SQL field list or
  condition, the component names in `VALUE #( ( name = … ) )`,
  `CORRESPONDING … MAPPING`, `SORT … BY`, a table key): the tokens do not
  show that a CDS component is meant.
* Field names shorter than 11 characters or without a sure spelling
  (`Price`, `Description`, `AgencyID`), view names without a sure spelling
  (`/DMO/I_Carrier`, `I_Country`): too likely the names of ABAP data
  objects.
* Parts in mixed case: written on purpose.
* Words behind `->`, `=>`, `~` (also with a blank between), and the first
  token, or first token that is no pragma, in keyword position: condition
  1.
* Literals, string templates' literal text, comments (ABAP Cleaner's
  commented-out rows of `VALUE`), pragmas: not `WORD` tokens; comments
  are not changed by this rule (the commented-out code of "Comment rules
  and the admission bar").
* Verbatim regions: F.5.
* Custom names (ABAP Cleaner's `CustomFieldNames.txt`): the first version
  has no per-rule options.

**Examples.**

```abap
before: DATA lv_name TYPE i_countrytext-countryname.
after:  DATA lv_name TYPE I_CountryText-CountryName.

before: SELECT FROM i_countrytext FIELDS country, countryname INTO TABLE @lt_c.
after:  SELECT FROM I_CountryText FIELDS country, countryname INTO TABLE @lt_c.

before: IF booking-currencycode IS INITIAL.
after:  IF booking-CurrencyCode IS INITIAL.

before: READ ENTITIES OF /dmo/i_agencytp IN LOCAL MODE
after:  READ ENTITIES OF /DMO/I_AgencyTP IN LOCAL MODE

before: lv_x = |{ agency-emailaddress }|.
after:  lv_x = |{ agency-EmailAddress }|.

before: LV_NAME = LS_STRUC-COUNTRYNAME.
after:  LV_NAME = ls_struc-CountryName.
```

In the second pair the field names stay: they are heads, not components.
In the last, `format` then prints `lv_name` (ABAP-CASE-002).

Not rewritten:

```abap
lv_name = ls_struc-price.              " Price: shorter than 11 characters
lv_name = ls_struc-CountryNAME.        " a part in mixed case
lv_name = lo_obj->countryname.         " behind ->
lv_name = 'countryname'.               " a literal
SELECT FROM /dmo/i_carrier FIELDS …    " /DMO/I_Carrier: no sure match
METHODS m IMPORTING i_country TYPE i.  " I_Country: no sure match
DATA x TYPE TABLE FOR READ RESULT /dmo/i_agencytp\\/dmo/zz_review.
                                       " one word with a \: no name part
* lv_name = ls_struc-countryname.       " a comment
```

**Interaction.** None with the rules before it: they keep or copy the
`WORD` tokens they move, and a copy has the text of the original, which
this rule then changes like any other. ABAP-FIX-039 changes comments only.

**Differences from ABAP Cleaner 1.29.2** (counted per name part, by
`cargo xtask fix-compare`; the section "ABAP-FIX-038 and ABAP-FIX-039: ABAP
Cleaner side"). The numbers of the specification's first version (377, 106,
74 and 337) came from a simulation with an approximate lexer, and a short
field name as the first part of a word counts under `head-field` here, since
the keys are tested in the order `deviation`, `view-not-sure`, `head-field`
for a head and `short` for a component:

* `head-field`: ABAP Cleaner changes a field name that is the first part
  of a word, where its parser sees a component (SQL field lists and
  conditions, component names in `VALUE` and `CORRESPONDING`, `SORT … BY`,
  table keys, parameter names of exception classes). On the corpus 414.
* `short`: ABAP Cleaner changes a component whose spelling is no sure
  match or has fewer than 11 characters, because all names of its context
  are known and one is a sure match. On the corpus 69.
* `view-not-sure`: ABAP Cleaner changes a view name without a sure
  spelling (`/DMO/I_Carrier`). On the corpus 43.
* `deviation`: ABAP Cleaner corrects a part already in mixed case to an
  approved spelling (`agency-Phonenumber`). On the corpus 1.
* `comment`: ABAP Cleaner changes names in commented-out rows of `VALUE`
  and `NEW` (`ProcessComments`). Expected: 0 (the corpus gives the same
  output with the option off).
* `no-context`: origami changes a name that ABAP Cleaner leaves, because
  its context holds an unknown name or its parser has no structure
  information there (`READ ENTITIES OF /dmo/i_agencytp`, `FOR BEHAVIOR OF`,
  `FROM i_timezone` in the cheat sheets, which ABAP Cleaner leaves). On the
  corpus 65; the only key of names only origami changes. The simulation
  expected 74: the other 9 parts are `/dmo/i_agencytp` and `/dmo/r_agencytp`
  in `/dmo/i_agencytp\\/dmo/zz_review`, a path of two CDS entities that the
  lexer reads as one `WORD` whose head holds a `\`, so condition 2 gives it
  no name part (`abap-platform-refscen-flight/src/reuse/agency/rev/
  #dmo#zz_bp_x_review_r_agencytp.clas.testclasses.abap`, lines 75, 84 to 87,
  186, 187, 259 and 260); the simulation cut the word at the `\`.
* `custom-names`: names from ABAP Cleaner's custom files. Expected: 0 (none
  by default).
* Same in both: 263 of the 790 name parts ABAP Cleaner changes (in 39
  files); origami changes 328 (in 41 files).

### ABAP-FIX-039: Typos in comments

ABAP Cleaner rule: `TYPO` ("Correct frequent typos", class `TypoRule`,
package `rules/syntax`). It "corrects frequent typos in textual comments,
ABAP documentation, and literals. Only considers typos with unambiguous
correction." Options (`TypoRule.java`, lines 146 to 152): `CorrectTypos`
(on), `ConvertBritishToAmerican` (on: "Change from British English to
American English"), `ProcessAbapDoc` (on), `ProcessShorttexts` (on:
synchronized short texts in ABAP Doc), `ProcessComments` (on),
`AddTodoBeforeMessage` (on: a comment directly in front of `MESSAGE` gets a
`TODO` comment line instead of the correction, since it likely holds the
message text, which the message class holds too) and `MeasureForLiterals`
("add TODO comment": a literal with a typo gets a comment line `" TODO:
check spelling: … (ABAP cleaner)` above its line). A comment that is no
ABAP Doc is processed only when ABAP Cleaner's dictionary heuristic
(`CommentIdentifier.identifyComment`) takes it as English text (lines 276
to 293). origami corrects typos in comments of text only: no literals, no
ABAP Doc, no British English, no `TODO` lines, and instead of the
dictionary heuristic the test for code-like lines of ABAP-FIX-032.
Minimum release: none. The rule needs engine stage E3 (comment changes).

**Data.** ABAP Cleaner 1.29.2 ships its typos as the resource
`frequent_typos_english.txt` of the plug-in: 723 lines, 12,946 bytes, each
a typo, a tab and its correction; 106 typos have an empty correction ("a
word is sure to be wrong, but possible corrections are ambiguous",
`CommentIdentifier.java`, lines 238 and 239). origami commits the 617 lines
with a correction, in their order, as
`crates/origami_fix/data/abap_cleaner_typos.tsv` with one line in front
that starts with `#` (source, tag `v1.29.2`, licence and copyright, and that
the lines without a correction were left out), which the rule and its
check both read. Two corrections hold a blank (`atleast` to `at least`,
`doesnot` to `does not`); five typos hold a `'` or `-` (`doen't`,
`does'nt`, `dont't`, `havn't`, `non-existant`); all 617 typos start with a
lower-case letter. The **table** is these pairs and, for each pair whose
typo and correction have two or more characters and no blank, the pair of
both with their first letter in upper case, unless the typo so formed is
already a key or the two are equal (`Adress` to `Address`, but not
`French` to `French`; `CommentIdentifier.java`, lines 241 to 266): 600
more, 1,217 keys. Three pairs are excluded: `colour` to `color`, as
British spellings are no typos (see "Excluded"), and `ressource` to
`resource` and `ressources` to `resources`, as `Ressource` is correct German
and both are correct French (#273). So the table has none of these keys,
neither in lower case nor with an upper-case first letter: 614 pairs and
597 more, 1,211 keys. The file keeps its 617 lines as taken from ABAP
Cleaner; the rule and its check leave the three pairs out. A word is looked up as written, in its letter case: `ADRESS` is not a
key. 15 corrections change only the letter case
(`french` to `French`, `monday` to `Monday`).
`frequent_british_english.txt` (34 pairs) is not taken (see "Excluded").

**Words.** As ABAP Cleaner's `TextReader` reads a comment (lines 55 to 98):
a **word** starts at a character that is a letter (Unicode general category
Lu, Ll, Lt, Lm or Lo), a decimal digit (Nd), `-`, `_` or `/`, and runs
while the characters are such characters or `'`; exactly one `'` at its end
is not part of it (`adress''` is the word `adress'`). Every other character
separates words. A comment is read by Unicode code point, with the general
categories above (a combining mark, Mn or Mc, is none of them and separates
words). So `lv_adress`,
`/dmo/adress` and `ls_x-adress` are one word each, and none is a key.

**Pattern.** A comment C (section "Terms"; comments are not tokens) is
taken when all of these hold:

1. C lies in no verbatim region (the lexer reads none there) and is attached
   to no token of one, and C holds no control character other than a tab.
2. C's text does not start with `"!` (ABAP Doc) or `"#` (pseudo comments
   `"#EC`, `"#AU`, and any other `"#`), and C is not generated: its text
   does not start with `*"`, `*&`, `* <SIGNATURE>`, `* | ` or `* +-` and is
   not exactly `* |` (ABAP-FIX-032).
3. C is not code-like. Its content K is its text after its leading run of
   `*` (a comment line in column 1) or after its first `"`, without blanks
   and tabs at both ends. K is code-like when one of the conditions 1 to 7
   of ABAP-FIX-032 holds for it (a tab counts as a blank), or when
   8. K holds one of the words `TYPE` `LIKE` `VALUE` `TO` `INTO` `FROM`
      `WHERE` `AND` `OR` `EQ` `NE` `IS`, in upper case, with a blank or the
      start of K in front of it and a blank or the end of K behind it (a
      tab counts as a blank).
4. C is not a comment line that leads the first token of a statement whose
   first token is the free word `MESSAGE` in keyword position. Pragmas may
   stand in front of `MESSAGE`: for such a statement, a comment that leads
   the statement's first token, or stands between those pragmas and
   `MESSAGE`, is left; this is not limited to comment lines (an end-of-line
   comment behind a pragma in front of `MESSAGE` is left too).
5. A word of C is a key of the table (a typo).

**After.** One comment edit (a change, E3) per taken comment: its new text
is its text with every word that is a key replaced by the key's
correction, every other character unchanged. The first character (`*` or
`"`) is never part of a word, so the new text starts as the old one, keeps
its placement and is no ABAP Doc, pseudo comment or generated line.

**Why the conditions.** Topic `ABENCOMMENT`: a comment "is ignored when the
program is generated by the ABAP Compiler", so no comment change alters
what a program does; the admission bar for comment rules (section "Comment
rules and the admission bar") is that a rule leaves every comment a tool
reads. Condition 2 leaves ABAP Doc. Topic `ABENDOCCOMMENT`: it is
evaluated by ADT and the syntax check; after `@parameter` "the name … of
an existing parameter or an exception must be specified", so a corrected
word there (`@parameter adress |`) breaks the link and "produces a syntax
check warning"; and "When an ABAP Doc short text is created or modified in
the source code, the corresponding short text of the repository object is
used when the source code is saved", so a correction of a synchronized
short text changes a text outside the file. Condition 2 also leaves pseudo
comments (`ABENPSEUDO_COMMENT`) and the lines the ABAP Workbench
generates. Condition 1 leaves verbatim
regions (F.5) and texts the engine cannot change (a changed comment holds
no line break). Conditions 3 and 4 leave commented-out code, which a
developer or the editor's "uncomment" turns back into code: there a word
that looks like a typo may be a name (`" lv_x = adress.`, which ABAP
Cleaner changes, makes `adress` a different variable after uncommenting).
The test is that of ABAP-FIX-032, one-sided towards leaving a comment;
condition 8 adds the upper-case words with which a statement continues
(`*   adress TYPE string,` in a commented-out chain, which conditions 1 to 7
take as text). Condition 4 follows ABAP Cleaner's `AddTodoBeforeMessage`
without adding a line: a comment line in front of `MESSAGE` often quotes
the message text, whose typo is in the message class; changing only the
comment would hide it (ABAP Cleaner adds a `TODO` comment instead, origami
adds no comment).

What changes is prose, under E3's change of a comment's text (F.4: the
comment keeps its token, side, index and placement and gets exactly the
new text). Each replacement is ABAP Cleaner's own correction of a word that
is "sure to be wrong" and whose correction is "unambiguous" (its
description; pairs without a correction are left out). The words of a
comment are read in their letter case and only whole words are replaced,
so identifiers with `_`, `-` or `/` and upper-case names (`ADRESS`, a DDIC
field) stay. The comment's language is not identified, unlike in ABAP
Cleaner: no key with a correction is one of the 2,146 distinct words (2,147 lines)
of ABAP Cleaner's German word list (`frequent_words_german.txt`, umlauts also as
`ae`, `oe`, `ue`, `ss`) nor of its 5,000 English words
(`frequent_words_english.txt`), so a key is a misspelling in any comment
these lists cover. British spellings are no typos: changing them is a
choice of dialect, not a correction, and needs an option (open: section
"ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side").

**Stability (F.8).** No correction is itself a key of the table, neither
whole nor, for the two with a blank, word by word (`at`, `least`, `does`,
`not` are no keys), and a replacement keeps the characters around the
word, which separate words, so the words of a changed comment are its
old words that are no keys and the corrections: a second run finds no key
in it (condition 5) and makes no edit, whatever conditions 1 to 4 then
say. `format` changes no comment text other than the indentation of `"`
lines and the blank after a `"` (ABAP-COMMENT-003), which create no word.

**Run-time check (F.3).** For each comment edit, from this section and the
table alone: the edit is a change (not a removal or addition) of a comment
C that satisfies conditions 1 to 5 in the step's input, and its new text is
the text that results from C's old text when every word that is a key of
the table (read as in "Words") is replaced by its correction and nothing
else changes. The check reads the words of the old text itself and builds
the expected text; it does not take the positions of the replacements
from the rule. No comment that this rule does not name changes (F.4).

**Excluded, and why:**

* Literals and string templates: their text is a value the program
  processes; a corrected literal changes what the program outputs or
  compares. ABAP Cleaner by default only adds a `TODO` line there.
* ABAP Doc, synchronized short texts included; pseudo comments; generated
  lines: condition 2.
* Comments that look like code: condition 3.
* Comment lines in front of `MESSAGE`: condition 4.
* British spellings (`behaviour`, `initialise`, and `colour`, which the data
  file holds as a typo of `color`): not typos; ABAP Cleaner's default
  changes them.
* `Ressource`, `ressource` and `ressources`, which the data file holds as
  typos of `resource(s)`: correct German and French words (#273); ABAP
  Cleaner changes them.
* Typos without an unambiguous correction (`activ`, `adhoc`): not in the
  committed table.
* Verbatim regions, comments with a control character: condition 1.

**Examples.**

```abap
before: " the adress is seperate
after:  " the address is separate

before: * Fetch xml contents atleast for 1 time
after:  * Fetch xml contents at least for 1 time

before: lv_name = lv_name. " recieved the lenght
after:  lv_name = lv_name. " received the length

before: CATCH cx_static_check. " cx_x doesnt exist on 740sp05
after:  CATCH cx_static_check. " cx_x doesn't exist on 740sp05
```

In the second pair the `*` stays: ABAP-FIX-032 converts the line, if it
is enabled.

Not rewritten:

```abap
" lv_x = adress.                   (code-like: condition 3, `=`)
*   adress TYPE string,            (code-like: condition 3, `TYPE`)
"! the adress is seperate          (ABAP Doc: condition 2)
" the behaviour of the module      (British English, not a typo)
lv_name = 'the adress is seperate'. (a literal)
" the adress for the message      (in front of MESSAGE: condition 4)
MESSAGE e001(zz).
" the adress for the message      (in front of MESSAGE, behind a pragma)
##NEEDED MESSAGE e001(zz).
" the colour of it                 (British English, not a typo)
" Die Ressource ist gesperrt       (German, not a typo)
" lv_adress, ADRESS                (no word is a key)
```

**Interaction.** ABAP-FIX-032 runs before it and may turn a `*` line into a
`"` line, whose content K is the same text, so condition 3 decides alike.
ABAP-FIX-033 may remove an end-of comment first; ABAP-FIX-034 may have
changed a pseudo comment to `" ` and its text R, which this rule then
reads as any other comment.

**Differences from ABAP Cleaner 1.29.2** (counted per word; the section
"ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side"):

* `code-like`: ABAP Cleaner corrects a word in a comment that condition 3
  takes as code (`" Regular lenght is 15 … (%2e)`, `* if non-existant,
  create it`). On the corpus 9 words.
* `british`: ABAP Cleaner changes British spellings
  (`ConvertBritishToAmerican`), the pairs of its
  `frequent_british_english.txt`, `colour` included. On the corpus 6 words.
* `literal-todo`: ABAP Cleaner adds a `TODO` comment line in front of a
  literal with a typo. On the corpus 23 lines.
* `message-todo`: ABAP Cleaner adds a `TODO` comment line in front of a
  comment line that precedes `MESSAGE`. On the corpus 0.
* `abap-doc`: ABAP Cleaner corrects ABAP Doc. On the corpus 0.
* `not-english`: origami corrects a word in a comment that ABAP Cleaner's
  heuristic does not take as English; the only key of words only origami
  corrects. On the corpus 0.
* Same in both: 91 of the 106 words ABAP Cleaner corrects in comments;
  origami corrects 91 words in 91 comments (in 51 files).

### ABAP-FIX-040: `condense( )` instead of `CONDENSE` for a text of known type

ABAP Cleaner rule: `CONDENSE` ("Replace CONDENSE with string function",
class `CondenseRule`). Options (`CondenseRule.java`, lines 99 to 103):
`SpecifyValName` (off), `SpecifyDel` (off), `SpecifyFromForNoGaps` (on),
`KeepParamsOnOneLine` (off, layout) and `SkipUnknownTypes` (on, "Only
replace CONDENSE for known unstructured types"). origami writes what these
defaults write. Configuration: the ID in `rules`; no options. Minimum
release: 7.02. The rule needs engine stage E5 (section "Local declarations
(E5)") and relies on presence only.

**Pattern.** A statement S is rewritten when all of these hold:

1. Its first token K is the `WORD` `CONDENSE` in keyword position, and S
   holds no `COLON` and no `COMMA`.
2. The tokens after K are, in this order: the operand V, one `WORD` that is
   a name (section "Terms", "Data object") without `-` and `+` that does
   not start with `<` (no field symbol), not glued to K, followed by no
   glued `(`, `[` or `SELECTOR`; optionally the free word `NO-GAPS`; the
   tail; the period.
3. No `PRAGMA` stands from K to the token before the tail, and no comment is
   attached to these tokens except comments that lead K.
4. S lies in a procedure P, and V's name resolves in S to an entry e of P
   (E5, "Resolution") of the kind variable, static or parameter, whose type
   is `string`, `c`, or, for a parameter, `csequence`.
5. If P's opener has the lead word `METHOD`: P lies in the block of a
   statement `CLASS c IMPLEMENTATION.` (exactly these four tokens, as in
   E5, "Signature"), the file has a statement `CLASS c DEFINITION` that
   opens a block, no statement `CLASS c DEFINITION` of the file holds the
   free `WORD` `INHERITING`, and no token of the blocks these statements
   open is the `WORD` `condense` (any letter case), as condition 6 of
   ABAP-FIX-014.

**After.** The edit names the range from K to the last token in front of
the tail. Its sequence: V, kept, with K's `glued` flag; a new `WORD` `=`;
a new `WORD` `condense`; a new `(`, glued; then, without `NO-GAPS`, a new
`WORD` with V's text; with `NO-GAPS`, the new tokens `val` `=`, a new
`WORD` with V's text, `from` `=` `` ` ` `` (a string literal of one blank),
`to` `=` ```` `` ```` (an empty string literal); a new `)`. New tokens are
not glued except the `(`. K and `NO-GAPS` are removed; comments that led K
lead V. The tail stays.

```abap
CONDENSE v.                  v = condense( v ).
CONDENSE v NO-GAPS.          v = condense( val = v from = ` ` to = `` ).
```

**Check (F.3).** At the anchor K of the input, the check verifies
conditions 1 to 5 on the step's input with its own reading of E5 (built at
most once per procedure and step), and that the edit's range runs from K
to the token in front of the tail and its sequence is exactly the one above,
token for token: texts (the new `WORD`s compared without regard to letter
case, the literals byte for byte), kinds of the literals, `glued` flags,
and V kept once. It does not look at how the rule found S.

**Why the conditions.** Topic `ABAPCONDENSE`: the statement "removes any
leading and trailing blanks from the variable `text`", without `NO-GAPS`
replaces every substring of blanks "by exactly one blank", with `NO-GAPS`
removes them, and "If the data object has a fixed length, the space created
by condensing is padded with blanks on the right. If the data object is of
the type `string`, its length is adapted". Topic `ABENCONDENSE_FUNCTIONS`:
"When `del`, `from`, and `to` are not specified or their default values
(one blank) are passed, the `condense` function works in the same way as
the `CONDENSE` statement without the `NO-GAPS` addition", and "When for
`del` and `from` their default values (one blank) are passed and for `to`
an empty string is passed, the `condense` function works in the same way as
the `CONDENSE` statement with the `NO-GAPS` addition". The same topic
warns that a text field literal `' '` passed to these parameters counts as
an empty string, not as the default value of one blank, which is why the
rule writes string literals. "The return value has the type `string`."

The assignment back to V then gives V the statement's result:

* V of type `string`: no conversion (`ABENCONVERSION_TYPE_STRING`, target
  `string`); the length is that of the result, as in the statement.
* V of type `c`: the argument `val` ignores the trailing blanks of a text
  field (`ABENSTRING_FUNCTIONS_VAL`: "If a character-like data object with
  a fixed length is specified, any trailing blanks are ignored"), which
  condensing removes anyway; the result is at most as long as V and is
  assigned left-aligned and padded with blanks (`ABENCONVERSION_TYPE_STRING`,
  target `c`: as a source field of type `c`, "with the difference that
  trailing blanks are passed"; `ABENSTRING_PROCESSING_TRAIL_BLANKS`), which
  is the statement's padding.
* A parameter typed `csequence` is bound to a `c` or `string` data object
  (`ABENBUILT_IN_TYPES_GENERIC`); either case above applies.

Other types are left: for `n`, `d` and `t` the conversion from `string`
differs from padding with blanks (an empty string gives `0` characters in
`n`, `d` and `t`, `ABENCONVERSION_TYPE_STRING`), and for `val` "Only
elementary data types can be processed" (`ABENSTRING_FUNCTIONS_VAL`) while
`CONDENSE` takes any character-like data object, a structure of
character-like components included (ABAP Cleaner's example,
`CondenseRule.java`, lines 90 to 95: "unlike CONDENSE, the string function
condense( ) does not work on structured data"), so a type the tokens do not
state can make the result not compile. Condition 4
asks for the type as the tokens state it in P (E5); presence suffices,
since a second declaration of V in P would not compile.

Neither form is documented to set a system field or raise an exception
(`ABAPCONDENSE`, `ABENCONDENSE_FUNCTIONS`), and V is read and written once
in each. Topic `ABAPCALL_METHOD_FUNCTIONAL`: "If a functional method has
the same name as a built-in function, the functional method is always
called"; condition 5 excludes a method `condense` of the class, its own,
an alias or an inherited one, as in ABAP-FIX-014. In a `FORM` or a function
module no method is called without a selector. The functions came with
release 7.0, EhP2 (`ABENNEWS-71-STRING_PROCESSING`: string functions "have
been introduced as a new type of embedded function", among them the
processing functions), hence the minimum release 7.02; ABAP Cleaner requires
none ("these built-in functions were introduced with ABAP release 7.02",
its comment, line 55). Condition 3 asks for what section "Comments of
removed and moved tokens" needs.

**Excluded, and why:**

* Field symbols, components (`ls_s-text`), offsets (`lv_text+5(7)`),
  references: condition 2; their type is not an entry of P.
* Types other than `string` and `c`, types the tokens do not state (`TYPE
  char10`, a type of the class or the dictionary), structures, a `LIKE` of
  anything but an entry of P: condition 4.
* Attributes and global variables: condition 4; they are no entries of P.
* Chains, comments inside, pragmas: conditions 1 and 3.
* Methods of a class defined in another file, inheriting, or with a
  component `condense`: condition 5.
* Outside procedures: condition 4. Macro bodies: verbatim (F.5).

**Examples** (in a `FORM`, or in a method of a class that the file defines
without `INHERITING`):

```abap
before: DATA lv_text TYPE string.
        CONDENSE lv_text.
after:  DATA lv_text TYPE string.
        lv_text = condense( lv_text ).

before: DATA lv_c TYPE c LENGTH 10.
        CONDENSE lv_c NO-GAPS.
after:  DATA lv_c TYPE c LENGTH 10.
        lv_c = condense( val = lv_c from = ` ` to = `` ).

before: DATA(lv_s) = |{ lv_a } { lv_b }|.
        CONDENSE lv_s.
after:  DATA(lv_s) = |{ lv_a } { lv_b }|.
        lv_s = condense( lv_s ).
```

Not rewritten:

```abap
DATA lv_n TYPE n LENGTH 5.
CONDENSE lv_n.                          " type n: condition 4
DATA ls_s TYPE ty_struc.
CONDENSE ls_s.                          " unknown type: condition 4
CONDENSE mv_text.                       " an attribute: condition 4
CONDENSE <lv_text>.                     " a field symbol: condition 2
```

**Interaction.** ABAP-FIX-003 runs first (`CONDENSE: lv_a.`). None with
the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `inheriting`: ABAP Cleaner does not consider a method named `condense`;
  origami leaves the methods of condition 5. On the corpus 9.
* `type-unknown`: ABAP Cleaner also takes `TYPE char10`, `numc5`, `n`, `d`,
  `t`, character-like system fields and dictionary types it knows by name
  (`VariableInfo.hasUnstructuredCharlikeType`, lines 224 to 291); origami
  only `string` and `c` (condition 4). On the corpus 3.
* `field-symbol`: ABAP Cleaner also rewrites a field symbol typed `string`;
  origami leaves field symbols (condition 2). On the corpus 1.
* `inline`: ABAP Cleaner types no inline declaration (it reads the token
  after the name, which is `)`, as no `TYPE`), so it leaves `CONDENSE` of a
  variable declared `DATA(x) = 'abc'.`; origami rewrites it (E5, "Type").
  On the corpus 3, which only origami rewrites.
* `chain` (ABAP Cleaner unchains `CONDENSE:` and rewrites each element;
  origami leaves chains, condition 1), `comment` (a comment or a pragma
  inside, condition 3) and `macro-body` (as for ABAP-FIX-014): on the corpus
  0.
* Same in both: 203 of the 216 statements ABAP Cleaner changes, in 42
  files (origami rewrites 206 statements in 35 files).

### ABAP-FIX-041: `to_upper( )`, `to_lower( )` and `translate( )` instead of `TRANSLATE`

ABAP Cleaner rule: `TRANSLATE` ("Replace TRANSLATE with string functions",
class `TranslateRule`). Options (`TranslateRule.java`, lines 113 to 117):
`ReplaceTranslateToUpperLower` (on), `ReplaceTranslateUsing` (on),
`ReplaceUnevenMasks` (on), `ProcessChains` (on) and `SkipUnknownTypes`
(on). origami replaces both forms and masks of odd length, and leaves
chains (ABAP-FIX-003 removes the colon of a chain of one first).
Configuration: the ID in `rules`; no options. Minimum release: 7.02. The
rule needs engine stage E5 and relies on presence only.

**Pattern.** A statement S is rewritten when all of these hold:

1. Its first token K is the `WORD` `TRANSLATE` in keyword position, and S
   holds no `COLON` and no `COMMA`.
2. The operand V after K is as in condition 2 of ABAP-FIX-040, and after it
   stand, before the tail and the period, either the free words `TO`,
   `UPPER` or `LOWER`, `CASE` (the **case form**), or the free word `USING`
   and the mask M, one character or string literal not followed by a glued
   `(` (the **mask form**).
3. As condition 3 of ABAP-FIX-040.
4. As condition 4 of ABAP-FIX-040.
5. As condition 5 of ABAP-FIX-040, with the `WORD` `to_upper`, `to_lower`
   or `translate` that the rule writes: only that one is asked for (for
   `TO UPPER CASE` a `WORD` `to_lower` or `translate` in the block does
   not matter).
6. In the mask form: let m be M's text without its delimiters, with each
   pair of delimiters inside it read as one (`''` in `'…'`, ```` `` ```` in
   `` `…` ``), all characters kept, trailing blanks included. m holds no
   character outside the Basic Multilingual Plane (ABAP counts a text in
   UTF-16 code units, in which such a character is two), and m has at
   least two characters. The **pairs** are the characters of m at the
   positions 1 and 2, 3 and 4, and so on; a last character without a
   partner is not part of a pair. No character is the first of two pairs.
   If e's type is not `string`, no pair has a blank as its first character.

**After.** The edit names the range from K to the last token in front of
the tail, and its sequence starts with V, kept, with K's `glued` flag, a new
`WORD` `=`, then:

* case form: a new `WORD` `to_upper` (for `UPPER`) or `to_lower` (for
  `LOWER`), a new `(`, glued, a new `WORD` with V's text, a new `)`;
* mask form: a new `WORD` `translate`, a new `(`, glued, the new tokens
  `val` `=`, a new `WORD` with V's text, `from` `=`, a new string literal of
  the first characters of the pairs, `to` `=`, a new string literal of the
  second characters, in the order of the pairs, and a new `)`. In both
  literals a backquote is written twice.

New tokens are not glued except the `(`. K, `TO`, `UPPER` or `LOWER`,
`CASE`, `USING` and M are removed; comments that led K lead V. The tail
stays.

```abap
TRANSLATE v TO UPPER CASE.   v = to_upper( v ).
TRANSLATE v TO LOWER CASE.   v = to_lower( v ).
TRANSLATE v USING 'a1b2c'.   v = translate( val = v from = `ab` to = `12` ).
```

**Check (F.3).** As for ABAP-FIX-040: conditions 1 to 6 on the step's
input with the check's own E5, and the sequence above token for token. For
the mask form the check reads m from M again, forms the pairs, and compares
the text of both new string literals with the literals it writes itself
(backquotes doubled), and that each lexes as one `STRING_LITERAL`.

**Why the conditions.** Topic `ABAPTRANSLATE`: with `UPPER` "all lowercase
letters of the data object `text` are translated to uppercase", with
`LOWER` "all uppercase letters are translated to lowercase", and "To change
the case of the letters in a character string in an operand position, a
case function can be used that includes the functions of the statement
`TRANSLATE`". Topic `ABENCASE_FUNCTIONS`: "The function `to_upper`
transforms all letters in the character string to uppercase letters",
`to_lower` to lowercase, "The return value has the type `string`"; case
conversion is not among what the text environment affects
(`ABENTEXT_ENVIRONMENT`: the locale "affects all statements that sort
character-like data objects as text"). Blanks have no case, so the
trailing blanks that `val` ignores for a text field
(`ABENSTRING_FUNCTIONS_VAL`) change nothing, and the assignment back to V
holds as in ABAP-FIX-040.

For the mask form, topic `ABAPTRANSLATE`: the mask "is interpreted as a
string of character pairs. Starting with the first pair, a search is
performed in `text` for the first character in every pair and each
occurrence is replaced with the second character of the pair"; "If `mask`
contains a character multiple times as the first character of a pair, only
the first pair is respected. A character in `text` that has already been
replaced cannot be replaced again"; "Trailing blanks in data objects
`text` and `mask` are respected for data objects. If `mask` contains an
odd number of characters, the last character is ignored." Topic
`ABENTRANSLATE_FUNCTIONS`: `translate` returns the string "where each
character that occurs in `from` is replaced by the character that occurs in
the same place in `to` as in `from`", "If `to` is shorter than `from`, the
surplus characters from `from` are removed", and "`from` and `to` are
character-like expression positions. If they have a fixed length, trailing
blanks are ignored." So:

* Each character of `text` is looked at once and replaced by its pair, in
  both. `from` and `to` have the same length, so nothing is removed; a
  last character without a partner is left out, as the statement ignores
  it.
* `from` and `to` are written as string literals, whose trailing blanks
  count; a text field literal would lose them.
* A character that is the first of two pairs (condition 6): the statement
  takes the first pair; the function's "the same place in `to` as in
  `from`" does not say which place counts. The rule leaves such a mask.
* A blank as the first character of a pair on a text field (condition 6):
  the statement replaces V's trailing blanks ("Trailing blanks in data
  objects `text` ... are respected"), the function does not see them
  (`ABENSTRING_FUNCTIONS_VAL`), and the assignment pads with blanks again.
  The results differ, so the rule leaves such a statement unless V is a
  `string`, whose blanks both see.

Conditions 4 and 5, the minimum release (`ABENNEWS-71-STRING_PROCESSING`:
the case functions and `translate` are processing functions of release 7.0,
EhP2) and the absence of system fields and exceptions (`ABAPTRANSLATE`,
`ABENCASE_FUNCTIONS`, `ABENTRANSLATE_FUNCTIONS` document none for these
functions) as in ABAP-FIX-040.

**Excluded, and why:**

* A mask that is not one literal (a constant, a variable, `'ab' & 'cd'`),
  or shorter than two characters: conditions 2 and 6.
* A character that is the first of two pairs; on a text field, a blank as
  the first of a pair: condition 6.
* Chains: condition 1. The rest as in ABAP-FIX-040.

**Examples** (in a `FORM`, or in a method of a class that the file defines
without `INHERITING`):

```abap
before: DATA lv_ext TYPE string.
        TRANSLATE lv_ext TO UPPER CASE.
after:  DATA lv_ext TYPE string.
        lv_ext = to_upper( lv_ext ).

before: DATA lv_name TYPE c LENGTH 30.
        TRANSLATE lv_name USING '/_-_'.
after:  DATA lv_name TYPE c LENGTH 30.
        lv_name = translate( val = lv_name from = `/-` to = `__` ).
```

Not rewritten:

```abap
DATA lv_c TYPE c LENGTH 10.
TRANSLATE lv_c USING ' X'.                " a blank to replace on c: condition 6
DATA lv_s TYPE string.
TRANSLATE lv_s USING 'abac'.              " `a` first of two pairs: condition 6
TRANSLATE lv_s USING lc_mask.             " no literal: condition 2
TRANSLATE: lv_a TO UPPER CASE, lv_b TO LOWER CASE.   " a chain: condition 1
```

**Interaction.** ABAP-FIX-003 runs first. None with the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `chain`: ABAP Cleaner unchains `TRANSLATE:` (option `ProcessChains`) and
  rewrites the elements; origami leaves chains of two or more elements. On
  the corpus 1 chain of 3.
* `inheriting`, `type-unknown`, `field-symbol`, `inline`: as in
  ABAP-FIX-040. On the corpus 1, 0, 0 and 2 (`inline`, only origami).
* `duplicate-from`: ABAP Cleaner writes `from = `aa` to = `bc`` for `USING
  'abac'`; origami leaves the statement (condition 6). Expected: 0.
* `blank-from`: ABAP Cleaner rewrites a mask with a blank to replace on a
  text field, which changes the result for the trailing blanks; origami
  leaves it (condition 6). Expected: 0.
* `comment`, `macro-body`: as in ABAP-FIX-040. On the corpus 0.
* Same in both: 18 of the 20 statements ABAP Cleaner changes, in 13 files
  (origami rewrites 20 statements in 12 files).

### ABAP-FIX-042: No `me->` where no local name hides the member

ABAP Cleaner rule: `SELF_REFERENCE_ME` ("Remove the self-reference me->",
class `SelfReferenceMeRule`). No option. Minimum release: none. The rule
needs engine stage E5 and relies on absence: P must be closed and its
signature known (section "Local declarations (E5)").

**Pattern.** An anchor token M is rewritten when all of these hold:

1. M is the `WORD` `me`, not glued to a `SELECTOR` in front of it; the
   token after it is the `SELECTOR` `->`, glued; the token after that is a
   `WORD` N, glued. N's **name** is its variable name (section "Terms",
   "Variable name"), its text up to the first `-` or `+` (`mv_s` for
   `mv_s-comp`, `mv_x` for `mv_x+2` in `me->mv_x+2(3)`, which condition 3
   then leaves next to a local `mv_x`); after N may stand a glued `(` (a
   method call), a `~` (an interface component), selectors, or anything
   else.
2. M lies in a statement S of a procedure P whose opener has the lead word
   `METHOD`; P is closed, and P's signature is known (E5). This covers
   methods whose `METHODS` or `CLASS-METHODS` statement stands in the
   definition of their class in the same file, interface methods `METHOD
   i~m` whose interface the file defines, and event handlers; it leaves
   redefinitions, methods of classes defined in another file (the
   `.clas.locals_imp.abap` of abapGit), interface methods of interfaces
   defined elsewhere and RAP handler methods.
3. No entry of P (E5, every kind, parameters and types included), wherever
   it is declared in P, has N's name.
4. M is the first token of S, the `PRAGMA` tokens at its start skipped; or
   the token in front of M is a free `WORD` that is one of `=` `<>` `<`
   `>` `<=` `>=` `><` `=<` `=>` `EQ` `NE` `LT` `GT` `LE` `GE` `?=` `+=`
   `-=` `*=` `/=` `&&=`.
5. S holds no free `WHERE`, `ON` or `HAVING` (at any depth), and neither
   S's first token, if it is in keyword position, nor S's lead word
   (section ABAP-FIX-003, "Structure level": the first token that is not a
   `PRAGMA`, in keyword position) is one of `SELECT` `WITH` `OPEN` `FETCH`
   `UPDATE` `INSERT` `MODIFY` `DELETE` `LOOP` `READ` (so `##P SELECT …` is
   left too).

Both attributes and method calls are in scope, under the same conditions.

**After.** The edit names the range M, `->`, N. Its sequence: N, kept,
with M's `glued` flag. M and `->` are removed; comments that led M lead N
(M and `->` are glued to their next token, so no other comment can be
attached to them).

```abap
me->mv_count = me->mv_count + 1.        mv_count = mv_count + 1.
me->do_it( ).                           do_it( ).
lv_x = me->get( )->mv_y.                lv_x = get( )->mv_y.
```

Each `me->` is one edit; the edits of one statement neither overlap nor
touch, since at least the token in front of M stands between two of them,
or M is the first token.

**Check (F.3).** At the anchor M of the input, the check verifies
conditions 1 to 5 with its own reading of E5 for P (closed, signature
known, the set of entry names, built at most once per procedure and step),
and that the range is exactly M, `->`, N and the sequence N alone, kept,
with M's `glued` flag.

**Why the conditions.** Topic `ABENCLASS_COMPONENTS_ADDRESSING`: "In
internal access, that is, within a method of the same class, the name of
the component is sufficient", and "the self-reference `me` can also be used
within a class to access its components: Access to personal attributes
`attr` within the class: `me->attr`; Call of a personal method `meth`
within the same class: `me->meth( ... )`". The two forms name the same
component unless something more local takes the name: the same topic notes
under `me` that "attributes within an object which are hidden by the local
attributes of the method" can be reached this way, and "Local declarations, however, hide
global declarations with the same name" (`ABENLIFETIME_AND_VISIBILITY`;
"Methods also 'see' the components of their class"). The local names of a
method are its local data objects, its formal parameters and the helper
fields of its expressions (`ABAPLET`: "the same namespace as the data
objects or field symbols of the current procedure"). Condition 3 asks that
none of them has N's name, read in the whole of P, not only in front of S:
a declaration after S changes from where a local name hides the member
(ADR 0001 on `LOCAL_DECLARATION_ORDER`), and an inline declaration in S
itself hides the member only after S (`ABENEQUALS_OPERATOR`). Types and
field symbols cannot hide a data object or a method; they are in condition
3 only because it costs nothing. Since `me->N` compiles, N is a component
of the class, its own, inherited or an alias: a component hides the global
data of the program (`ABENLIFETIME_AND_VISIBILITY`), and the system fields
"are hidden by global program data objects" (same topic), so without a
local name N resolves to the component `me->N` names. The internal access
by name covers static components as well as instance components (same
topic).

That P has no local name N is a claim of absence, so condition 2 needs P
closed: no macro of the file, no include, test seam or explicit enhancement
can add a declaration the tokens do not show (E5, "Closed"), and the
parameters are known (E5, "Signature"). Without the signature, a parameter
N may exist (typically `me->name = name` in a constructor). ABAP Cleaner
draws the same line for attributes (`SelfReferenceMeRule.java`, lines 117
to 147, "we cannot be completely sure whether there may be a parameter of
the same name"), but removes `me->` in front of every method call
(line 112 and 150). origami asks the same for both: whether a data object
can hide a method in a call `N( … )` is not documented (the topic above
speaks of hidden attributes only), and a test on a system would settle it
(see "Verification").

Conditions 4 and 5 restrict where the shorter name stands to positions
where a name is read as an operand, the positions ABAP Cleaner takes
(lines 92 and 93: the first token, or after an assignment or comparison
operator). As the first token, N followed by `=`, a glued `(`, `[` or
selector is in name position (section "Terms", "Keyword position"); a
member with the name of an ABAP word stays a name there, as for
ABAP-FIX-004's targets. After an operator, an operand starts. In ABAP SQL
an operand without `@` may be a column (`ABENABAP_SQL_HOSTVAR_OBSOLETE`:
host variables "can still be specified without the escape character `@`",
and "The escape character `@` must always be specified to distinguish ABAP
data objects" from columns), and in the `WHERE` of `LOOP`,
`DELETE`, `MODIFY` and table iterations a name may be a component of the
line, so condition 5 leaves those statements, as it leaves the keys of
`READ TABLE`.

What a closed P cannot show (E5): a macro of a type pool or of `TRMAC`
whose name is N would be called by a statement that starts with N
(`ABENMACRO_INCLUDE`: a macro is included "If a macro is listed as the first
word in an ABAP statement instead of a valid ABAP keyword"). The rule
assumes there is none, as ABAP-FIX-010 assumes for macros of other files;
a test on a system would show whether an assignment `n = 1.` calls a
`TRMAC` macro `n` (see "Verification").

**Excluded, and why:**

* Methods with an unknown signature (redefinitions, interface methods of
  interfaces in other files, methods of classes defined in other files,
  RAP handlers, `FOR` other than `TESTING` and `EVENT`): condition 2.
* Files with a `DEFINE` or an `INCLUDE`, procedures with a test seam or an
  enhancement: condition 2.
* A member whose name a local data object, field symbol, type, helper
  field or parameter of the method has: condition 3.
* `me->` in other positions (after `IF`, in a positional argument `m(
  me->x )`, in a string template, after `TO`): condition 4.
* ABAP SQL, `WHERE` conditions, `LOOP`, `READ`, `DELETE`, `MODIFY`,
  `INSERT`: condition 5.
* `FORM`, `FUNCTION`: no `me`. Macro bodies: verbatim (F.5).
* Not valid ABAP: a statement that starts with `me->N` and goes on with
  neither `=` nor another assignment operator, nor a glued `(`, `[` or
  selector (`me->endif.`, found by the stress test in a mutated file). The
  edit would make N the keyword of the statement and change its structure,
  which F.2 rejects. origami's rule leaves such a statement; the conditions
  above do not ask for it.

**Examples** (in `METHOD set_text.` of a class whose definition, in the
file, declares `METHODS set_text IMPORTING iv_text TYPE string.`):

```abap
before: me->mv_text = iv_text.
after:  mv_text = iv_text.

before: IF lv_count > me->mv_max.
after:  IF lv_count > mv_max.

before: me->log( ).
after:  log( ).
```

Not rewritten:

```abap
METHOD constructor.                     " IMPORTING name TYPE string
  me->name = name.                      " parameter name: condition 3
ENDMETHOD.
METHOD process.
  DATA mv_text TYPE string.
  mv_text = me->mv_text.                " local mv_text: condition 3
  IF me->mv_flag = abap_true.           " after IF: condition 4
  LOOP AT mt_rows INTO DATA(ls_row) WHERE id = me->mv_id.   " condition 5
ENDMETHOD.
METHOD zif_x~run.                       " interface defined elsewhere
  me->mv_text = `a`.                    " condition 2
ENDMETHOD.
```

**Interaction.** ABAP-FIX-012 (`CALL METHOD me->m.` becomes `me->m( ).`)
runs first, in the same pass. ABAP-FIX-003 frees chains of one. None with
the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `signature`: ABAP Cleaner removes `me->` in front of method calls in
  methods whose signature it does not see; origami leaves them
  (condition 2). On the corpus 32.
* `opener-pragma`: ABAP Cleaner removes `me->` in front of attributes and
  calls in a method whose opener holds a pragma (`METHOD constructor
  ##ADT_SUPPRESS_GENERATION.`, as the exception classes of the ABAP
  platform's flight reference scenario have it); origami leaves them, since
  a pragma in the opener makes the signature unknown (E5, "Signature";
  condition 2). On the corpus 54, in 9 files.
* `where`: ABAP Cleaner also removes `me->` after a comparison operator in
  the `WHERE` of `LOOP AT`; origami leaves the statement (condition 5). On
  the corpus 6 `me->`, in 3 statements.
* `not-closed`: ABAP Cleaner rewrites in files with a `DEFINE` or an
  `INCLUDE`; origami leaves them (condition 2). On the corpus 7.
* `definition-load`: in a class whose definition holds a statement `CLASS
  … DEFINITION LOAD`, ABAP Cleaner 1.29.2 does not find the method
  signatures and leaves `me->` in front of attributes; origami removes it.
  On the corpus 8, which only origami changes, in
  `abap2xlsx/src/zcl_excel_style_cond.clas.abap` (without that statement
  ABAP Cleaner removes them; tried on a copy of the file).
* `expression-name`: ABAP Cleaner does not count the helper fields of
  `FOR` and `LET` as local names; origami does (condition 3). On the corpus
  0.
* `macro-body`: ABAP Cleaner removes `me->` inside a macro body (as for
  ABAP-FIX-014); origami never changes a verbatim region (F.5). On the
  corpus 1 statement, in `ABAP-SDK-for-Azure/src/zadf/
  zcl_adf_service_reprocess.clas.abap`.
* Same in both: 504 of the 603 `me->` ABAP Cleaner removes, in 48 files
  (origami removes 512 in 34 files).

### Warnings without a change

ABAP-FIX-043 and ABAP-FIX-044 are **warning rules**: they report a warning
and change nothing in the file. ADR 0001 declined such diagnostics at
first; the owner accepted these two on 2026-12-02 (ADR 0001, "Which rules
are admitted"). Each corresponds to an ABAP Cleaner rule that does change
the file: `UNUSED_PARAMETERS` adds TODO comments, `UNUSED_VARIABLES`
deletes or comments out declarations or adds TODO comments. origami does
none of that.

ABAP Cleaner's form for unused parameters, a TODO comment that the rule
adds, keeps and removes again once the parameter is used, was considered
as a comment rule of engine stage E3 and declined by the owner in favour
of the warning.

**How a warning rule runs.**

* Opt-in like every rule: it runs only when its ID is in `rules`. It runs on
  ABAP files only and has no minimum release.
* It runs once, after the last pass of the rewrite rules (F.7), on the
  rewritten source of that pass: the source the formatter receives, which
  is the input when no rewrite rule changed the file. A rewrite that
  removes the last use of a name (ABAP-FIX-024 removes a `CLEAR`) is so
  taken into account, and a run on `fix`'s own output gives the same
  findings, since that output has the same tokens (F.8, F.10). A warning
  rule makes no edit: it adds no pass, and F.1, F.2 and F.4 to F.6 have
  nothing to check for it.
* A **finding** names the rule, one token (the name in its declaration), the
  name as its message gives it (`IV_ID`) and a message. It is reported as
  a diagnostic of its own code: **W006** for ABAP-FIX-043, **W007** for
  ABAP-FIX-044. Severity warning, scope file, the
  run continues; exit 0, 5 with `--strict`. A finding is not a change:
  `--check` does not exit 1 because of it. Its range is that of the token
  in the rewritten source, as for every diagnostic of `fix` but W005 (the
  rewritten source has the input's lines unless a rewrite moved a comment
  to another line).
* The findings appear in every diagnostics format (human, agent, json,
  sarif) like the other warnings and count against `--max-diagnostics`; the
  MCP tools `fix` and `fix_files` return them among the `diagnostics` of the
  file. `--review` shows, in a file it shows (one that changes), a note
  below the line of the token in the output (`↳ ABAP-FIX-043: parameter
  IV_ID is never used in method GET`), located as the note of a rewrite; a
  finding in a file that does not change is on stderr only.
* A file with a structural error (E001 to E005) gets no finding (F.9).
* When the rules ship, CLI.md lists W006 and W007, and W005 also covers a
  finding withdrawn by its check (below).

**Shared terms.**

* A token **mentions** a name N when its text contains N, compared without
  regard to letter case, at a place where neither the character in front of
  N nor the character behind it is a letter (`A` to `Z`, `a` to `z`), a
  digit or `_`. The comparison is on the bytes of the text, with the letter
  case of `A` to `Z` ignored; a byte outside ASCII (a part of `ä`) is
  neither a letter nor a digit, so `'äIV_IDä'` mentions `iv_id`. Any token
  but a `PRAGMA` can mention a name: words, literals, the parts of string
  templates and verbatim tokens (`OPAQUE`) alike; comments are not
  tokens and never mention a name. `iv_id` is mentioned by `iv_id`, `!iv_id`,
  `iv_id-comp` (one word), `@iv_id`, `lv_x+iv_id`, `<iv_id>`, `'IV_ID'` and
  `|id: { iv_id }|` (a word inside the template), and also by a component or
  formal parameter of that name (`ls_s-iv_id`, `m( iv_id = 1 )`); not by
  `iv_id2` or `xiv_id`. A mention that is not a use only suppresses a
  warning; a use that is not a mention would make one false, and the
  definition is wide for that reason.
* The **body** of a procedure (section "Terms", "Blocks, procedures,
  loops") is the statements between its opener and its closer. A procedure
  is **analysable** when all of these hold:
  1. Its opener is plain: `METHOD name.`, `FORM name …` or `FUNCTION
     name.`; a method `BY DATABASE PROCEDURE`, `BY DATABASE FUNCTION`, `BY
     DATABASE GRAPH WORKSPACE` or `BY KERNEL MODULE` is not. `METHOD name.`
     means exactly the tokens `METHOD`, a `WORD` and the period, or
     `METHOD i~m.` (`METHOD`, a `WORD`, the `SELECTOR` `~`, a `WORD`, the
     period); `FUNCTION name.` exactly `FUNCTION`, a `WORD` and the period;
     `FORM name …` a statement whose first token is `FORM` and whose second
     is a `WORD`. A `PRAGMA` anywhere in a `METHOD` or `FUNCTION` opener, or
     in front of `FORM`, makes the opener not plain.
  2. origami's statement grammar recognizes every statement of the body:
     `format`, run on the source the rule reads with the default options,
     reports no W003 for it. A macro call is not recognized, since its first
     word is the macro's name. Not recognized either: a statement whose
     first token is glued to the last token of the statement in front of it
     (`format` leaves it as written, without W003); and every statement of
     the file when `format` reports W004 (a statement nested too deep)
     anywhere in it.
  3. No statement of the body starts with the name of a macro that a
     `DEFINE` of the file defines (the first token of the statement that is
     not a `PRAGMA` is a `WORD` with the text of the `WORD` behind `DEFINE`,
     letter case ignored), and no token of the body is a verbatim region (a
     macro body, `EXEC SQL`).
  4. No statement of the body has the lead word `INCLUDE` (other than
     `INCLUDE TYPE` and `INCLUDE STRUCTURE`: the token right after the lead
     word is the free word `TYPE` or `STRUCTURE`), `TEST-SEAM`,
     `TEST-INJECTION`, `ENHANCEMENT-POINT`, `ENHANCEMENT-SECTION` or
     `ENHANCEMENT`, and no statement with the lead word `ASSIGN` holds the
     free word `INCREMENT`.
  5. No token of the body is a **dynamic specification**: a `(` whose next
     token is glued to it and which is either not glued to the token before
     it or glued to a `SELECTOR`. As in E5 ("Dynamic access"), a `(` glued
     to a `WORD` whose text ends in `->`, `=>` or `~` counts as glued to a
     `SELECTOR`. `(name)`, `('IV_ID')`, `(lv_class)=>(lv_attr)`,
     `lo->(lv_attr)` and, by this wording, the value list of `IN ('A','B')`
     hold one; `m( a )`, `lv_x+2(3)`, `'Total'(001)`, `DATA(lv_x)`,
     `VALUE(p)` and `IN ( 'A', 'B' )` do not.
* A declaration is **marked as needed** when one of its tokens is a
  `PRAGMA` whose whole text is `##NEEDED` (letter case ignored), or a
  comment attached to one of its tokens starts with exactly `"#EC NEEDED`
  (letter case ignored). Its tokens, for this purpose, are those of its
  statement in front of the statement's first element (the lead word, the
  pragmas, the colon), those of its element, and the comma or period that
  ends the element. So for an element of a chain, the pragmas in front of
  the chain's colon and the comments attached to the lead word and the
  colon count for every element; for a statement without a chain, the
  whole statement counts. For a `BEGIN OF` group of ABAP-FIX-044 they are
  the tokens of its first statement in front of that statement's first
  element, every token of its extent, and the comma or period that ends
  its last element. `"#EC NEEDED` and `##NEEDED` are the
  pair of pseudo comment and pragma that the documentation itself names as
  its example (section "ABAP-FIX-032 to ABAP-FIX-037: ABAP Cleaner side",
  "Not verified"); both tell the extended program check that a name is
  unused on purpose, and ABAP Cleaner reads both (`RuleForDeclarations.java`,
  lines 724 to 784).

**Why the conditions of "analysable".** A local data object or a formal
parameter is reached by its name in the body, statically or dynamically,
or not at all: a procedure called from the body sees its own local data,
not the caller's. Statically, the name is a token, and a token that
mentions it is found. What hides a static use: a macro, whose body text
stands elsewhere and is placed by the call (2, 3); an include program
(4); a test injection, whose code stands in the test class and replaces the
seam (4); an enhancement section or point, whose implementation lives in
another object (4); `EXEC SQL`, whose host variables (`:lv_x`) are in a
verbatim region (3). Dynamically, topic `ABAPASSIGN_MEM_AREA_DYNAMIC_DOBJ`:
for `ASSIGN (dobj_name)`, "If the statement is located in a procedure,
the system searches for the local data objects of the procedure" first;
`ASSIGN dobj INCREMENT inc` reaches memory behind `dobj` (4). Dynamic
`WHERE`, `HAVING` and `SET` clauses of ABAP SQL and of internal tables, the
parameter tables of `EXPORT` and `IMPORT` and dynamic `WRITE` can name
data objects in text as well. Rather than list which dynamic form can
reach a local name, condition 5 takes every dynamic specification: abaplint
reads one (`Dynamic`, `@abaplint/core`) only with no blank after `(` and
none before `)`, and a `(` that opens anything else, a call or a bracket,
is usually followed by a blank or glued to a word or literal in front of
it; one written without blanks (the value list `IN ('A','B')`) counts as a
dynamic specification as well, which costs warnings, never a false one. The
cost on the corpus: 726 of the 14,417 procedures are not analysable, 563 of
them for a dynamic specification (simulation, "ABAP-FIX-043 and
ABAP-FIX-044: ABAP Cleaner side"). A literal that holds the name counts as
a mention for the same reason: it may be a name used dynamically
elsewhere in the body, and in the open-abap repository `WRITE '@KERNEL
…'` statements reach parameters from JavaScript that the transpiler runs
(43 parameters on the corpus).

What the file cannot show: an implicit enhancement implementation at the
start or the end of a procedure, which lives in another object and sees the
procedure's parameters and local data. A finding is false when such an
enhancement uses the name; the warning says what the file shows.

What condition 2 leaves out (observed with the check, 2026-12-02): origami's
grammar does not recognize a pragma next to a comma of a chain in a body
(`DATA: lv_a TYPE i ##NEEDED, lv_b TYPE i.`; seen for `DATA`, `CONSTANTS`
and `WRITE`), and so neither a pragma between the components of a chained
`BEGIN OF` (`DATA: BEGIN OF ls_s, a TYPE i ##NEEDED, END OF ls_s.`); nor
`EXEC SQL`, a `DEFINE` inside a procedure body, or a macro call. A procedure whose body holds one of these
is never analysable, and neither rule reports anything in it: a `##NEEDED`
on a chain element other than the last silences both rules for the whole
procedure. A pragma in front of a statement's lead word (`##NEEDED DATA
lv_x TYPE i.`), in front of a chain's colon or in front of the period is
recognized.

**The check (proof at run time).** Each finding is checked before it is
reported, by a check written apart from the rule from this document, as
F.3 checks an edit. The check derives the conditions of the rule's
pattern for the one finding from the tokens of the rewritten source, with
code of its own; it does not use the rule's lists of procedures,
declarations or mentions. A finding that fails its check is not reported,
and W005 is reported instead, for the statement that holds the finding's
token: ``Warning of ABAP-FIX-043 withdrawn: failed check 043.6 (…)``. The
check guards against the failure that matters, a false warning; that the
rule found every unused name is not checked, since a missed warning
changes nothing.

**In CI (proof 2).** `cargo xtask fix-oracle` runs each warning rule alone,
and with all rules, on every ABAP file of the corpus. It fails when

* the output with the rule alone is not byte for byte the output of
  `origami format`, or the output with all rules not that with all rules
  but the warning rules (a warning rule changes nothing);
* a second run over the output gives other findings (by rule and name);
* abaplint does not confirm a finding. abaplint (as in
  `tools/abaplint-oracle`) parses the rewritten source; the finding's
  procedure, a `MethodImplementation`, `Form` or `FunctionModule` up to its
  end statement, holds no statement of the types `Unknown`, `MacroCall`,
  `MacroContent`, `Include`, `Define`, `ExecSQL`, `NativeSQL`, `TestSeam`,
  `TestInjection`, `EnhancementPoint`, `EnhancementSection` or
  `Enhancement` and no token of the type `WParenLeft` (and no `ParenLeft`
  behind `->` or `=>`), and no token of the procedure mentions the name,
  apart from the tokens of the declaration (ABAP-FIX-044). This reads the
  claim of the finding with another lexer and parser. One exception: when
  the only hiding statement of the procedure is of the type `Unknown`,
  abaplint cannot parse a statement that origami recognizes, and so it can
  neither confirm nor refute the finding. Such a finding is counted as
  **unparsed**, not as a problem, and printed as its own number. The token
  test (the name, the dynamic specifications) and the other statement types
  still apply to it, so it must pass them. A finding that abaplint parses and
  contradicts, or whose procedure holds a statement of another listed type,
  is still a problem, and the command ends with an error on any problem.

abaplint's own rule `unused_variables` is no such proof: run on each file
of the corpus alone, it reports in 92 of the 1,920 files, since it needs
the types of other objects to analyse a file.

**Locally (proof 3).** `cargo xtask fix-compare` runs the corresponding
ABAP Cleaner rule alone with its default options, and the warning rule
alone, on the same files, and compares the **units** each marks: for
ABAP-FIX-043 the parameters ABAP Cleaner writes a `" TODO: parameter NAME …
(ABAP cleaner)` line for, matched by file, method and parameter name; for
ABAP-FIX-044 the declarations ABAP Cleaner deletes, comments out, marks
with a TODO comment or a `##NEEDED`, matched by the declaration in the
input. A unit that only one tool marks gets the key of the first
documented difference of the rule whose condition holds, or "unexplained";
the command fails on an unexplained unit. The counts go to the unit columns
of `fix-compare.tsv` (`cleaner_units`, `origami_units`, `same_units`), the
units to `fix-compare-statements.tsv`. The keys of the two sections explain
only units that ABAP Cleaner marks and origami does not; a unit that only
origami marks stays unexplained until it is reviewed and a key with its
reason is added here. `fix-compare` found none for ABAP-FIX-043. For
ABAP-FIX-044 it found six units that only ABAP Cleaner marks and that no key
of the specification covered (a word that mentions the name, a type of the
same name); they were looked at and got the keys `mentioned` and
`shared-name`. It found no unit that only origami marks.

**Comments ABAP Cleaner wrote.** A TODO comment of ABAP Cleaner in the
source (`" TODO: parameter IV_ID is never used (ABAP cleaner)`, `" TODO:
variable is never used (ABAP cleaner)`) is a comment like any other: it is
not a mention (so it never counts as a use), it is not read as a finding or
as the reason for one, and it stays as written. A comment that has become
stale (the parameter is used now) stays as well; origami reports nothing
for that name. The corpus holds no such comment.

### ABAP-FIX-043: Warning for parameters a method never uses

ABAP Cleaner rule: `UNUSED_PARAMETERS` ("Report unused parameters", class
`UnusedParametersRule`). Options (`UnusedParametersRule.java`, lines 113
to 118): `ImportingParamScope` and `ChangingParamScope` ("in non-interface
methods", the defaults), `ExportingParamScope` ("in all methods"),
`ReturningParamScope` ("never"), `IgnoreEmptyMethods` (on: "Only add TODO
comments in methods with executable statements") and
`IgnoreExportingByValue` (on). It reads the signature from the `METHODS`
statement of the same file (`RuleForDeclarations.java`, lines 291 to 377),
skips a method with a macro call, a test seam or a dynamic `ASSIGN` (lines
167 to 182 and 218 to 220 there; `UnusedParametersRule.java`, line 147),
and writes `" TODO: parameter NAME is never used (ABAP cleaner)` ("is never
cleared or assigned" for `EXPORTING`, "is never used or assigned" for
`CHANGING`, "is only used in commented-out code" and similar when the name
appears in a `*` comment that looks like code) directly behind the `METHOD`
statement, keeps such lines that match and removes the others (lines 198
to 225). origami reports W006 instead and writes nothing (section "Warnings
without a change"). Minimum release: none.

**Pattern.** A parameter P of a method implementation M is reported when all
of these hold:

1. M is a procedure whose opener has the lead word `METHOD`, it lies in
   `CLASS c IMPLEMENTATION`, and its name (the word behind `METHOD`) holds
   no `~`: no interface method. M is found by c and its name: the file
   holds exactly one method implementation of that name (letter case
   ignored) in the blocks of `CLASS c IMPLEMENTATION`. As in E5
   ("Signature"), the statement `CLASS c IMPLEMENTATION.` M lies in is
   exactly its four tokens; a `PRAGMA` in it fails this condition.
2. The file holds exactly one statement `CLASS c DEFINITION` that opens a
   block (not `DEFERRED`, not `LOAD`, not `LOCAL FRIENDS`), and in its block
   exactly one **declaration** D of M: a `METHODS` or `CLASS-METHODS`
   statement, or an element of such a chain, whose first word after the
   lead word (and the colon) equals M's name, without a leading `!` and
   without regard to letter case. D is the declaration E5 finds for M
   ("Signature"), which E5 reads only for an opener of exactly the tokens
   `METHOD`, m and the period: a method whose opener holds a `PRAGMA` fails
   this condition. D holds neither the free word `REDEFINITION` nor a free
   `FOR` with the word `EVENT` directly behind it (an event handler). P's
   token lies in an element of a `METHODS` or `CLASS-METHODS` statement in
   the block of a `CLASS c DEFINITION`; a token anywhere else, in the
   declaration of an interface method included, fails this condition.
3. The **parameters** of D. The **signature** is D's tokens up to the first
   free `RAISING` or `EXCEPTIONS`, or its end. A **candidate** is a word
   directly in front of a free word `TYPE` or `LIKE`, or the word inside a
   glued `VALUE( )` or `REFERENCE( )` directly in front of it (the `(`
   glued to `VALUE` or `REFERENCE`, the word directly behind it and the `)`
   directly behind the word). D is taken only if no two words `TYPE` or
   `LIKE` (letter case ignored) follow each other in the signature, with
   nothing but pragmas between them: then no parameter is named `type` or
   `like`, and the candidates are exactly the parameter names. Each
   candidate is a parameter of the **section** named by the last of the
   free words `IMPORTING`, `EXPORTING`, `CHANGING`, `RETURNING` in front of
   it that is not itself a candidate. P's name is the candidate's text
   without `!`. P is taken only where E5 reads the same: M's signature is
   known to E5 ("Signature") and lists P's token as a parameter of the same
   section, written `VALUE( )` exactly when the candidate is. A signature
   E5 does not know (a handler of RAP, `FOR VALIDATE ON SAVE …`) fails this
   condition.
4. P is in scope: its section is `IMPORTING` or `CHANGING`, or it is
   `EXPORTING` and P is not written `VALUE(P)`. `RETURNING` and `EXPORTING
   VALUE( )` are not. Optional parameters (`OPTIONAL`, `DEFAULT`) and the
   `PREFERRED PARAMETER` are.
5. D is not marked as needed (section "Warnings without a change").
6. M is analysable (section "Warnings without a change").
7. M's body is not **empty**: at least one of its statements holds a token
   other than periods, colons, commas and pragmas (unlike an empty
   statement, ABAP-FIX-022), and has a lead word other than `DATA`,
   `TYPES`, `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS`, `ASSERT`,
   `BREAK-POINT` and `LOG-POINT`. A statement without a lead word (an
   assignment, a method call, `DATA(x) = …`) has none of these and makes
   the body not empty.
8. No token of M's body mentions P's name.

**Finding.** W006 at the token of P's name in D, with the message
``ABAP-FIX-043: parameter `IV_ID` is never used in method `GET` `` for
`IMPORTING`, ``… is never used or changed …`` for `CHANGING` and ``… is
never assigned or cleared …`` for `EXPORTING`; the names in upper case, as
ABAP Cleaner writes them: P's name without `!`, and the method's name as
the word behind `METHOD` in M's opener. The finding's name is P's name in
that form (`IV_ID`). All three say the same: M's body does not name P.
The check verifies conditions 1 to 8 for the finding (043.1 to 043.8), and
the finding's name and message (043.finding): a finding whose name or
message is not the one given here is withdrawn.

**Why the conditions.** Conditions 6 and 8 make the claim (section
"Warnings without a change"): nothing in the body reaches P. Inside the
body a formal parameter is addressed like local data, by its name, so the
reasoning given there for local data holds for it. Conditions 1 to 3 find P's
declaration in the file, without types or other objects: an interface
method takes its signature from the interface, usually another object; a
redefinition from the superclass; an event handler's parameters are the
event's, and a handler that ignores some of them is normal. Condition 3
reads the signature as ABAP Cleaner does (the word in front of `TYPE` or
`LIKE`, lines 330 to 347 there) and leaves a signature with a parameter
named `type` or `like`, where that reading is ambiguous (`IMPORTING type
TYPE string` holds two candidates, `IMPORTING` and `type`). Conditions 4 and
7 are ABAP Cleaner's defaults: an `EXPORTING VALUE( )` parameter starts
initial and its value is passed back, which its example calls
"automatically cleared, because it is passed by value"; a `RETURNING`
parameter likewise; an empty method may be a stub for redefinitions or not
implemented yet (`IgnoreEmptyMethods`). Condition 5 respects the developer's
statement that P is not used on purpose; origami reads it for the whole
declaration, ABAP Cleaner only on P's line (lines 724 to 784 there), so
origami may stay silent where ABAP Cleaner writes.

**Excluded, and why:**

* Interface methods, aliases, redefinitions, event handlers, methods
  without a declaration in the file: conditions 1 and 2.
* Signatures with a parameter named `type` or `like`, and signatures E5
  does not know (handlers of RAP): condition 3.
* `RETURNING` and `EXPORTING VALUE( )` parameters: condition 4.
* Declarations with `##NEEDED` or `"#EC NEEDED`: condition 5.
* Methods with a macro call, an include, a test seam or injection, an
  enhancement, `EXEC SQL`, a dynamic specification, a statement origami
  does not recognize, AMDP and kernel methods: condition 6.
* Empty methods: condition 7.
* A name in a literal or in a template: condition 8.
* `FORM` and `FUNCTION` parameters: ABAP Cleaner reports only methods,
  and so does this rule.

**Examples** (the class definition holds `METHODS get IMPORTING iv_id TYPE
i iv_mode TYPE c OPTIONAL EXPORTING es_data TYPE ty_data CHANGING
ct_log TYPE ty_log.`):

```abap
METHOD get.                       " W006: IV_MODE is never used
  es_data = read( iv_id ).        " W006: CT_LOG is never used or changed
ENDMETHOD.
```

Not reported:

```abap
METHOD get.
  IF iv_mode IS SUPPLIED.         " a mention: IV_MODE is used
  ENDIF.
  WRITE '@KERNEL ct_log.set(…);'. " a literal mentions CT_LOG
  ASSIGN ('ES_DATA') TO FIELD-SYMBOL(<ls>).  " dynamic: no finding at all
ENDMETHOD.

METHOD get.
  " TODO: parameter IV_ID is never used (ABAP cleaner)
ENDMETHOD.                        " empty (condition 7); the comment stays
```

**Interaction.** The rule reads the source after all rewrites (section
"Warnings without a change"); no rewrite rule of this document removes the
last mention of a parameter. ABAP-FIX-044 reports local data, not
parameters.

**Differences from ABAP Cleaner 1.29.2** (parameters; the counts are those of
`fix-compare`, "ABAP-FIX-043 and ABAP-FIX-044: ABAP Cleaner side"):

* `literal`: the name stands only in a literal or template of the body;
  ABAP Cleaner reports P, origami does not (condition 8). On the corpus 44,
  all in open-abap, whose methods reach parameters through `WRITE '@KERNEL
  …'`; there ABAP Cleaner's TODO is false.
* `mentioned`: a word of the body mentions the name, but ABAP Cleaner does
  not read it as a use: a parameter named like an ABAP word (`request`,
  `data`, `xstring`, `name`, `source`), a formal parameter or component of
  that name. In the three methods of `zcl_adf_service_blob` the body passes
  `request` on (`set_binary_body( request )`), and ABAP Cleaner's TODO is
  false. On the corpus 6.
* `not-assigned`: an `EXPORTING` parameter that the body mentions but
  never assigns; ABAP Cleaner reports it (its assignment analysis),
  origami does not. On the corpus 4.
* `empty`: ABAP Cleaner counts a method of empty statements (`...`) as
  having executable statements. On the corpus 51, in three methods of
  `zcl_demo_abap_objects_misc` (29, 18 and 4 parameters).
* `dynamic`, `unrecognized`, `macro`: condition 6; ABAP Cleaner skips only
  macros, test seams and dynamic `ASSIGN`. On the corpus 7, 0 and 0.
* `type-named`: condition 3. On the corpus 4.
* `needed`: condition 5, a `##NEEDED` on another line of D. On the corpus 2.
* `interface-method`: ABAP Cleaner reports `EXPORTING` parameters of an
  interface method whose interface the file declares. On the corpus 0.
* Same in both: 212 parameters in 60 files, and none that only origami
  reports. ABAP Cleaner writes 332 TODO lines (330 parameters) in 84 files.

**What 043 needs from engine stage E5 ("local declarations").** When E5
(specified for ABAP-FIX-040 to 042) provides these, 043 uses them instead
of its own reading:

* the procedures of a file with their bodies and, for a method, its class
  and the `CLASS … IMPLEMENTATION` it lies in;
* for a method implementation, its declaration in the same file (condition
  2) and the parameters of condition 3, each with its token, section and
  `VALUE( )`, or "no signature" when the reading is ambiguous (condition 3
  takes P only where E5's and its own reading agree);
* analysability of a procedure (section "Warnings without a change"), with
  the condition that fails;
* the mention test over a body, comments excluded, literals included;
* the needed marking of a declaration;
* the empty-body test of condition 7 (043 only).

### ABAP-FIX-044: Warning for local data a procedure never uses

ABAP Cleaner rule: `UNUSED_VARIABLES` ("Delete unused variables", class
`UnusedVariablesRule`). Options (`UnusedVariablesRule.java`, lines 106 to
112): `MeasureForVarsNeverUsed` ("delete"), `MeasureForVarsOnlyUsedInComment`
("comment out with *"), `MeasureForAssignedVars` and
`MeasureForAssignedVarsOnlyUsedInComment` ("add TODO comment"),
`MeasureForVarsOnlyAssignedInMessageInto` ("add pragma ##NEEDED"),
`MeasureForConstantsNeverUsed` and `MeasureForConstantsOnlyUsedInComment`
("comment out with *"). It distinguishes data that is never used, used
only in commented-out code, and assigned but never read (lines 291 to 330),
reads `DATA`, `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS` and inline
declarations of methods, forms, function modules and the event blocks `AT
SELECTION-SCREEN` and `GET` (`Command.java`, lines 390, 391, 491 and 402 to
410), and skips a procedure with a macro call, a test seam or a dynamic `ASSIGN`
(line 157). origami reports W007 for data that is never used and changes
nothing. Minimum release: none.

**"Assigned but never read" is left out.** ABAP Cleaner reports a variable
that the body only writes (`lv_x = 1.`, `CLEAR lv_x.`, an inline
declaration never read again) with a TODO comment. Whether a mention reads
or writes needs, for every operand position, the direction of the
parameter of a called method, function module or form (`m( lv_x )` reads
for an importing parameter and writes for a changing one), which the
tokens do not show; and the variable of `MESSAGE … INTO lv_x` is needed for
what the statement does (without `INTO` the message is sent), not for its
value, which ABAP Cleaner's own option for it acknowledges.
A false "never read" is the failure to avoid, so origami reports only data
whose name no other token mentions, and inline declarations (`DATA( )`,
`FINAL( )`, `FIELD-SYMBOL( )`), which are always written where they are
declared, not at all. ABAP Cleaner's 1,580 such units on the corpus are the
key `assigned`.

**Pattern.** A declaration E in a procedure S is reported when all of these
hold:

1. S is a procedure (opener `METHOD`, `FORM` or `FUNCTION`), and S is
   analysable (section "Warnings without a change"). E's name token lies
   in S's body, inside nested blocks as well; a token in no procedure's
   body fails this condition, and so does the parameter of a `FORM`, which
   stands in the opener.
2. E is a **local declaration** of S: a statement of S's body, or an element
   of such a chain, whose lead word is `DATA`, `CONSTANTS`, `STATICS` or
   `FIELD-SYMBOLS`, at structure level 0 (section ABAP-FIX-003); its **name**
   is the first word of the element without a leading `!` (`lv_text` of
   `lv_text(30) TYPE c`, `<ls_line>` of a field symbol). An element whose
   first words are `BEGIN OF` declares the word behind them and takes,
   as its **extent**, every element and statement up to the matching `END
   OF` (nested `BEGIN OF` included); `BEGIN OF COMMON PART` (the word
   `COMMON` behind `OF`, the word `PART` next) is not taken, and neither is
   `BEGIN OF ENUM` (the word `ENUM` behind `OF`: the group declares an
   enumeration type and the constants after it, not a constant named `enum`).
   The extent of
   any other E is the element itself, up to its comma or period. E is the
   entry E5 reads for that element at level 0 (section "Local declarations
   (E5)", "Entries", item 1, which gives `BEGIN OF COMMON PART` an entry
   named `common`); the entries of `RANGES` and `TYPES`, inline
   declarations and expression names are not taken.
3. No other entry of S in E5 has the same name, letter case ignored, of
   any kind: a local declaration, a type, an inline declaration, an
   expression name, or a parameter of a simple `FORM` or of a known method
   signature.
4. E is not marked as needed (section "Warnings without a change"); for a
   `BEGIN OF` group, that reads every token of its extent.
5. No token of S's body outside E's extent mentions the name.

**Finding.** W007 at the token of the name, with the message
``ABAP-FIX-044: variable `LV_COUNT` is never used`` (``constant`` for
`CONSTANTS`, ``field symbol`` for `FIELD-SYMBOLS`, ``static variable`` for
`STATICS`); the name in upper case, without `!`. The finding's name is the
name in that form (`LV_COUNT`). The check verifies conditions 1 to 5 for
the finding (044.1 to 044.5), and the finding's name and message
(044.finding): a finding whose name or message is not the one given here
is withdrawn.

**Why the conditions.** Local data of a procedure is visible only in the
procedure and is reached by its name in the body or not at all (section
"Warnings without a change"); a `STATICS` variable keeps its value between
calls but has the same visibility. Condition 1 takes procedures only:
`DATA` in an event block or a dialog module declares global data of the
program (ABAP Cleaner's
comment on `startsLocalVariableContext`, `Command.java`, lines 402 to 405,
quotes `ABENEVENT_BLOCKS`), which other includes of the program can use.
The extent of condition 2 keeps the declaration from counting as its own
use, the `END OF ls_s` of a structure included; a mention in another
declaration (`DATA lv_b LIKE lv_a.`) is a mention, as in ABAP Cleaner.
Condition 3 leaves names that the file declares twice in one procedure,
which the compiler rejects for data objects; origami does not decide which
is meant, and counts a type or a parameter of that name as well. `TYPES` and
`RANGES` are not taken: types are not data, and ABAP Cleaner leaves
`TYPES` as well (line 162); `RANGES` is obsolete and declares a table that
origami would have to read differently.

**Excluded, and why:**

* Data that is written but never read, inline declarations: "Assigned but
  never read is left out" above.
* Attributes (`DATA` in a class definition), global data of programs and
  function groups, data in event blocks and modules: condition 1.
* `TYPES`, `RANGES`, components of a `BEGIN OF` structure, `BEGIN OF COMMON
  PART` and `BEGIN OF ENUM`: condition 2.
* Names declared twice: condition 3.
* Declarations marked as needed: condition 4.
* A name in a literal or template, in another declaration, as a component
  or formal parameter name: condition 5 (a mention).
* Procedures that are not analysable: condition 1.

**Examples** (each in a method without dynamic access):

```abap
DATA lv_count TYPE i.                 " W007: variable LV_COUNT is never used
CONSTANTS lc_max TYPE i VALUE 10.     " W007: constant LC_MAX is never used
FIELD-SYMBOLS <ls_line> TYPE ty_line. " W007: field symbol <LS_LINE> is never used
DATA: BEGIN OF ls_pair,               " W007: variable LS_PAIR is never used
        a TYPE i,
      END OF ls_pair.
```

Not reported:

```abap
DATA lv_total TYPE i.
lv_total = 1.                         " assigned, never read: left out
DATA(lv_msg) = get( ).                " inline declaration: left out
DATA lv_flag TYPE abap_bool ##NEEDED. " marked as needed
DATA lv_name TYPE string.
WRITE '@KERNEL lv_name.set("x");'.    " a literal mentions LV_NAME
```

**Interaction.** The rule reads the source after all rewrites: when
ABAP-FIX-024 removes the only `CLEAR` of a local variable, the variable is
reported in the same run. ABAP-FIX-025 splits declaration chains; each
element keeps its name and extent.

**Differences from ABAP Cleaner 1.29.2** (declarations; the counts are those
of `fix-compare`, "ABAP-FIX-043 and ABAP-FIX-044: ABAP Cleaner side"):

* `assigned`: ABAP Cleaner marks data that is written but never read with a
  TODO comment or a `##NEEDED` (`MESSAGE … INTO`); origami leaves it. On
  the corpus 744.
* `inline`: the same for inline declarations. On the corpus 836.
* `not-analysable`: condition 1 (dynamic specifications, statements origami
  does not recognize, …); ABAP Cleaner skips only macros, test seams and
  dynamic `ASSIGN`. On the corpus 51.
* `literal`: a literal of the body mentions the name. On the corpus 2.
* `shared-name`: condition 3, the procedure has another entry of the name,
  a type (`TYPES p_d3` and `DATA p_d3`) or a declaration; ABAP Cleaner reads
  the data object apart. On the corpus 1.
* `mentioned`: condition 5, a word of the body mentions the name where ABAP
  Cleaner reads no use of the data object: a keyword of the same text
  (`type`, `ref`, `result`), a component or formal parameter of that name, or
  a name that holds it (`<travel>` for `travel`). On the corpus 5.
* `event-block`: ABAP Cleaner also reads `AT SELECTION-SCREEN` and `GET`
  blocks. On the corpus 0.
* Same in both: 401 declarations in 87 files, none that only origami
  reports. ABAP Cleaner marks 2,040 declarations.

**What 044 needs from engine stage E5 ("local declarations").** Next to the
procedures, analysability, mention test and needed marking of 043:

* the local declarations of a procedure (condition 2) with their names,
  name tokens, kinds (`DATA`, `CONSTANTS`, `STATICS`, `FIELD-SYMBOLS`,
  inline) and extents, `BEGIN OF` groups as one declaration;
* the names declared more than once in a procedure (condition 3);
* the mention test with an extent left out.

### ABAP-FIX-045: `ASSIGN itab[ … ]` instead of `READ TABLE … ASSIGNING`

ABAP Cleaner rule: `READ_TABLE` ("Replace READ TABLE with table
expression"), its option "Replace with ASSIGN itab[ ... ]" (on by
default). Its options for `line_exists( )` and `line_index( )` have no
counterpart yet. Minimum release: 7.40, as ABAP Cleaner (table expressions
came with 7.40). Issue #265.

**Pattern.** An anchor token R (the `READ`) is rewritten when all of these
hold:

1. R is the first token of its statement, the `WORD` `READ` in keyword
   position, and the second token is the free `WORD` `TABLE`.
2. The statement ends with a period and contains no `COLON`, `COMMA`,
   `PRAGMA` and verbatim token. No comment is attached to its tokens except
   comments that lead R and an end-of-line comment behind the period.
3. The third token starts the table T: a data object (section "Terms")
   whose head is a name and whose tokens are words and selectors only (no
   bracket: no `itab[]`, no method call, no constructor expression).
4. After T follow, in either order, up to the period and nothing else:
   * the line L, one of
     * the free `WORD`s `WITH` `KEY` and one or more pairs `c = v`: `c` a
       single `WORD` that is a name and not the free `WORD` `ASSIGNING`, the
       `WORD` `=`, and `v` a plain operand;
     * the free `WORD` `INDEX` and a plain operand;
   * the free `WORD` `ASSIGNING` and the field symbol F: a `WORD` `<fs>`, or
     the `WORD` `FIELD-SYMBOL` with a glued `(`, a glued `WORD` `<fs>` and a
     glued `)`.
   A plain operand is a data object or a literal whose tokens are words,
   selectors and literals only and whose head is no reserved word.
5. The statement lies in a procedure whose opener has the lead word
   `METHOD`.
6. No token of the file contains `-TFILL` or `-TLENG` in its text (any
   letter case), no `WORD` of the file is `sy` or `syst`, and no verbatim
   token contains `sy` or `syst` as a word (as ABAP-FIX-014, condition 7).
7. No statement from this one to the closer of the method has the lead
   word `INCLUDE`.
8. Every `WORD` `sy-subrc` or `syst-subrc` (any letter case) of the method
   stands in `S op 0` or `0 op S`, `op` one of `=`, `<>`, `EQ`, `NE`, or in
   `S IS INITIAL` or `S IS NOT INITIAL`.

**After.** The edit names the range from R to the token before the period.
Its sequence is: a new `WORD` `ASSIGN` with R's `glued` flag; the tokens of
T, kept, the first not glued; a new `[`, glued; for a key, the tokens of the
pairs, kept, in their order, the first not glued; for an index, the tokens
of the operand, kept, the first not glued; a new `]`, not glued; a new
`WORD` `TO`, not glued; the tokens of F, kept, the first not glued. `READ`,
`TABLE`, `WITH`, `KEY`, `INDEX` and `ASSIGNING` are removed. Comments that
led R lead `ASSIGN`; the period and its comment stay.

```abap
READ TABLE T WITH KEY c1 = v1 c2 = v2 ASSIGNING F.     ASSIGN T[ c1 = v1 c2 = v2 ] TO F.
READ TABLE T ASSIGNING F INDEX i.                      ASSIGN T[ i ] TO F.
```

**Why the conditions.** Topic `ABAPASSIGN_MEM_AREA_WRITABLE_EXP` (`ASSIGN`,
table expressions): "If the specified line is not found, an exception is
not raised, unlike in other uses of table expressions", and "the value of
`sy-subrc` and `sy-tabix` is set as in the statement `READ TABLE`". If no
line is found, the field symbol keeps its state, as after `READ TABLE …
ASSIGNING` (`ABAPREAD_TABLE_OUTDESC`). Topic `ABENTABLE_EXP_ITAB_LINE`: a
free key `c1 = v1 c2 = v2 …` and an index `i` select the line as the free
key of `WITH KEY` and the addition `INDEX` of `READ TABLE` do; the table
expression has no `BINARY SEARCH`, no `FROM wa` and no `CASTING`, and
condition 4 leaves every other addition (`USING KEY`, `WITH TABLE KEY`,
`WITH KEY k COMPONENTS`, `ELSE UNASSIGN`, the obsolete `WITH KEY dobj` and
`WITH KEY = dobj`). The pairs keep their order and their operands, so the
comparison is the same; `EQ` in a pair (`WITH KEY c EQ v`) is left, as
ABAP-FIX-001 leaves it (section ABAP-FIX-001, `read-key`).

What `ASSIGN` does not do: `READ TABLE` also fills `sy-tfill` and
`sy-tleng`; condition 6 leaves every file that reads them, for the reasons
of ABAP-FIX-014. `sy-subrc` is set as by `READ TABLE`, but the values
other than 0 differ between the forms of `READ TABLE` (2, 4, 8); like ABAP
Cleaner (`ReadTableRule.skipDueToSySubrcUsage`), condition 8 lets through
only methods that compare it with 0. Condition 5: a table with a header
line is not allowed in a method (topic `ABENITAB_HEADER_LINE`), so `T`
names the table body in both statements; in a form routine or a function
module (`TABLES` parameters) `T[ … ]` could name the header line. Condition
7 as in ABAP-FIX-014. Condition 3 and the plain operands of condition 4:
a table expression does not take a method call or a constructor expression
as its table, and an operand with brackets would need the formatter's
grammar to be bounded. Condition 2 keeps the statement on the lines ABAP
Cleaner also leaves (`getCommentOrPragmaOutsideOfTerms`).

**Excluded, and why:**

* `INTO`, `REFERENCE INTO`: `wa = itab[ … ]` raises `CX_SY_ITAB_LINE_NOT_FOUND`
  where `READ TABLE` sets `sy-subrc` (ADR 0001); not planned.
* `TRANSPORTING NO FIELDS` with a following `IF sy-subrc = 0`
  (`line_exists( )`) and `sy-tabix` (`line_index( )`): they change two
  statements; not yet specified.
* `BINARY SEARCH`, `FROM wa`, table keys, `CASTING`, `ELSE UNASSIGN`:
  condition 4.
* Chains, pragmas, comments inside: condition 2.
* Form routines, function modules, event blocks: condition 5.
* A method that compares `sy-subrc` with another value or passes it on:
  condition 8.

**Examples.**

```abap
before: READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id.
after:  ASSIGN lt_items[ id = lv_id ] TO <ls_item>.

before: READ TABLE lt_items ASSIGNING FIELD-SYMBOL(<ls_first>) INDEX 1.
after:  ASSIGN lt_items[ 1 ] TO FIELD-SYMBOL(<ls_first>).

before: READ TABLE mt_items WITH KEY id = iv_id kind = 'A' ASSIGNING <ls_item>.
after:  ASSIGN mt_items[ id   = iv_id
                         kind = 'A' ] TO <ls_item>.
```

Not rewritten:

```abap
READ TABLE lt_items ASSIGNING <ls_item> WITH KEY id = lv_id BINARY SEARCH.   " condition 4
READ TABLE lt_items INTO ls_item WITH KEY id = lv_id.                        " condition 4
READ TABLE get_items( ) WITH KEY id = lv_id ASSIGNING <ls_item>.             " condition 3
READ TABLE lt_items ASSIGNING <ls_item> INDEX 1.
IF sy-subrc = 4.                                                             " condition 8
```

**Interaction.** ABAP-FIX-001 runs first and leaves the `EQ` of a key, so a
pair with `EQ` stays as written. ABAP-FIX-003 runs first (`READ TABLE: lt
ASSIGNING <ls> INDEX 1.`). None with the other rules.

**Differences from ABAP Cleaner 1.29.2:**

* `line-exists`: ABAP Cleaner also replaces `READ TABLE … TRANSPORTING NO
  FIELDS` and the following check of `sy-subrc` or `sy-tabix` by
  `line_exists( )` or `line_index( )`; origami leaves them.
* `table-key`: ABAP Cleaner also rewrites `WITH TABLE KEY` and `WITH KEY k
  COMPONENTS` (with `INTO`, `TRANSPORTING NO FIELDS`); origami leaves them.
* `procedure`: ABAP Cleaner also rewrites in form routines and function
  modules; origami only in methods (condition 5).
* `sy-fields`: ABAP Cleaner follows the program flow; origami leaves every
  file that reads `sy-tfill` or `sy-tleng` (condition 6) and every method
  that reads `sy-subrc` other than in a comparison with 0 (condition 8).
* `operand`: an operand with brackets (a method call as the value, `lines(
  lt )` as the index): ABAP Cleaner rewrites it; origami leaves it.
* `macro-body`: ABAP Cleaner rewrites inside macro bodies; origami never
  changes a verbatim region (F.5).
* Not yet compared on the corpus: `cargo xtask fix-compare` needs ABAP
  Cleaner and has no row for this rule yet.

## CDS

### CDS sources (E4)

Engine stage **E4** lets `origami fix` rewrite files of the CDS family.
Without a CDS rule in `rules` it only formats them (CLI.md, "origami fix");
with E4, a file of the CDS family gets the `CDS-FIX-…` rules listed in `rules` that are specified for its
kind, then formatting. Each CDS rule states its file kinds. A rule ships
only with all three proofs of ADR 0001, and the CI proof needs abaplint to
parse the file, which its CDS parser does for DDLS and DDLX only; so no
rule is specified for DCL, SRVD or BDEF (BDEF has no annotations either),
and those files are only formatted. The IDs follow the layout rules of the CDS family in
STYLE.md (`CDS-UNIT-001`, `CDS-ANNO-001`): `CDS-FIX-001`. CLI.md describes
the behaviour.

What carries over unchanged from the sections above, with the CDS tokens
of `crates/origami_cds/src/lexer.rs` in the place of the ABAP ones: a
token's kind, text and `glued` flag; comments attached to tokens
(INVARIANTS.md, section 3; `//`, `/* */`, and `--` in DDLS, DDLX and DCL);
an edit as a range and a sequence of kept and new tokens; F.1, F.2, F.4,
F.7 to F.10; the fallback of "What happens on a violation" with W005; the
`--review` position (the first new token of an edit). A file with a
structural error (E001, E002) is neither rewritten nor formatted (F.9).
The CDS family has no verbatim regions, so F.5 has nothing to protect.
`abap_release` plays no part.

What is new, because CDS has no statements in the ABAP sense:

* **Annotation.** An `AT` (`@`) or `AT_LT` (`@<`) token, its **name** and
  optionally a `COLON` and a **value**. The name is an `IDENT` followed by
  any number of pairs of a glued `DOT` and a glued `IDENT`; its **path** is
  the list of these identifiers. A value is:
  * an **object**: `{`, one or more items separated by `COMMA`, `}`; an
    item is a name (as above, without `@`), optionally a `COLON` and a
    value;
  * an **array**: `[`, one or more values separated by `COMMA`, `]`;
  * a **scalar**: a `STRING`; an `ENUM_VALUE`; an `IDENT` `true`, `false` or
    `null` (any letter case); a `NUMBER`, optionally with a glued `-` in
    front and optionally followed by an exponent, which is exactly a glued
    `IDENT` `E`, a glued `-` and a glued `NUMBER` (`1E-5`); or a `#` with a
    glued `(` and the tokens up to the `)` that closes it (an unchecked
    expression).

  An annotation reaches, readable or not, from its introducer over its
  name and, if a `COLON` follows, the colon and one value (a bracket with
  everything up to the bracket that closes it), and on over each glued
  token that follows, other than `,`, `;`, `}`, `]`, `)`, `@` and `@<`
  (brackets again matched). Anything other than the forms above makes the
  annotation unreadable for the rules, and its scope is left: among it an
  empty object or array, one with a comma before its closing bracket, and
  an item with a colon but no value (`[ ]`, `{ }`, `{ y: }`, `[ 1, ]`);
  an exponent of another form (`1E+5`, `1e-5`, `1E5`); and a value
  continued by a glued token other than these seven (`#X.Y`, `1E5`). An
  annotation is one unit of CDS-UNIT-001.
* **Scope.** A maximal sequence of annotations with no token between them
  other than annotations: the annotations in front of one entity, element,
  parameter or `annotate` block. Comments may stand between them. This is
  topic `ABENCDS_ANNOTATIONS_SCOPES`'s notion of a source code position for
  annotations. An unreadable annotation is one annotation of its scope, as
  far as it reaches, and does not start a fresh scope: an annotation
  directly behind it stays in the same scope, so in
  `@X: [ ] @A.b.c: 1 @A.b.d: 2` all three are one scope, which is left as a
  whole.
* **Leaves.** The leaves of an annotation are its (introducer, path,
  value) triples, read in order: an annotation without value or with a
  scalar or array value is one leaf; an object value adds the item names to
  the path, recursively, each item one or more leaves. Arrays are leaves as
  a whole: their elements are not descended into. The value of a leaf is
  its tokens. The **model** of a sequence of annotations is the
  concatenation of their leaves.
* **Edits on annotations.** A range is a **run**: one or more whole,
  consecutive annotations of one scope, with no comment between or inside
  them; the range may hold the comments that lead its first token and the
  comment that trails its last. Its sequence is one or more whole
  annotations of the same introducer. The tokens of every leaf value are
  kept tokens, each kept once and in the order of the model; new tokens
  are only the introducer, `IDENT`s of the paths (copies of identifiers of
  the run, with their text), `DOT`, `COLON`, `COMMA`, `LBRACE` and
  `RBRACE`. Comments that led the run's first token lead the output's
  first token; a comment that trailed its last token trails the output's
  last token. A run is the unit of correspondence, of fallback (W005) and
  of F.6, which for CDS reads: every range is a run, and the output of
  each run is a sequence of whole annotations. The anchor of an edit is
  the first token of its run. The ranges of two runs never overlap; they
  may touch (no token between them) where a comment or a change of
  introducer separates them, so two edits may meet at a comment (runs of
  different scopes always have a token between them).
* **The model check.** The generic checker for CDS verifies, besides F.1,
  F.2 and F.4, that the model of each run and the model of its output are
  equal: the same leaves in the same order, with the same introducer, the
  same path (identifiers compared byte for byte) and the same value tokens.
  The checker reads the annotations with its own reader, apart from the
  rule's. A rule may change how annotations are written, never what they
  say or in which order.

The tests of E4: `fix_cds.rs` (`crates/origami_core/tests/`), with
test-only CDS rules.

### CDS-FIX-001: Structured annotations from the third level on

ABAP Cleaner rule: `DDL_ANNO_NESTING` ("Rearrange annotations", class
`DdlAnnotationNestingRule`), for DDL and DCL sources
(`RuleForDdlAnnotationScopes.java`, line 20). Options
(`DdlAnnotationNestingRule.java`, lines 92 to 102): `NestingMinDepth`
("Starting from level 3", the default), `NestingAllowList` and
`NestingBlockList` (empty), `SortOrder` ("Sort by first and second level,
keep others as they are"), `EmptyLinesMain` ("For multi-liners or if first
element differs") and `EmptyLinesList` ("Never"); the rule reuses the
layout of `DDL_ANNO_LAYOUT` (line 129). It rewrites each scope as a whole
(lines 120 to 150): nesting by the depth option, then sorting, then
blank lines. origami takes the nesting of the default, keeps the order of
the annotations, and leaves blank lines to `format` (CDS-BLANK-001).
Minimum release: none. The rule needs engine stage E4.

File kinds: DDLS and DDLX (section "CDS sources (E4)": abaplint parses no
DCL and no SRVD, so the CI proof would be missing there).

**Pattern.** In a DDLS or DDLX file, a scope S is taken when all
of these hold:

1. Every annotation of S is readable (section "CDS sources (E4)"), and
   none holds a comment between its first and its last token. So a comment
   inside one annotation leaves every run of S as written.
2. The paths of S's leaves, compared without regard to the introducer
   (`@` or `@<`) and without regard to letter case (each identifier in
   Unicode lower case), are all different, and none is the beginning of
   another.
3. For a run R of S (maximal: consecutive annotations of the same
   introducer, no comment between or inside them), the **canonical
   writing** W(R) of R's leaves differs from R in its tokens.

W(R), with L the leaves of R in their order:

* L is split into **groups**, in order: a group is a maximal sequence of
  consecutive leaves whose paths have more than two identifiers and whose
  first two identifiers are equal (byte for byte); every other leaf is a
  group of its own.
* A group of one leaf is written as one annotation: the introducer, the
  path joined by `.`, and, if the leaf has a value, `:` and the value.
* A group of several leaves is written as one annotation: the introducer,
  P, `:`, `{`, the items of the group relative to P, `}`, where P is the
  longest common beginning of the group's paths (at least two
  identifiers).
* The items of leaves M with relative paths: M is split into maximal
  sequences of consecutive leaves whose first identifiers are equal; a
  sequence of one leaf is the item `q: value` (q its relative path joined
  by `.`; `q` alone without value); a sequence of several leaves is the
  item `Q: { … }`, with Q their longest common beginning and, inside, the
  items of the rest. Items are separated by `,`.

**After.** One edit per run of item 3, its anchor the run's first token:
the run is replaced by W(R), value tokens kept. The edits of all such runs
of a file, in all its scopes, are reported in the same step. The `glued`
flags of the sequence:

* The first item, the run's first introducer, has the flag of the run's
  first token.
* The first identifier of a name is glued to its introducer, as every
  example shows; each `.` of a path, and the identifier after it, is
  glued.
* A new `:` is glued to the name in front of it, a new `,` to the token in
  front of it; a new `{` and a new `}` are not glued, as the examples
  show.
* The first token of a value is not glued, as the examples show; every
  other token of a value keeps the flag it has in the input, so
  `[ 1, 2 ]` stays as written.
* Every other new token is not glued: the introducer of each later
  annotation and the first identifier of an item.

`format` then lays the result out (CDS-UNIT-001, CDS-ANNO-001).

**Why the conditions.** Topic `ABENCDS_ANNOTATIONS_SYNTAX`: an annotation is
`@[<]Anno` followed by a value, "Subannotations … specified in curly
brackets `{ ... }`", array elements in square brackets, or "The main
annotation `Anno` chained with a subannotation `subAnno` using a period
(`.`)"; its example shows "the alternatives to specifying a structured
annotation using a comma-separated list in curly brackets and by using
structured names" (`@DemoAnno.vAnnot4:{ annot0, annot1:'abc', annot2:123 }`
and `@DemoAnno.vAnnot5.annot0`, `.annot1:'abc'`, `.annot2:123`). Topics
`ABENCDS_ANNOTATIONS_SYNTAX_SUBANNO` and `ABENCDS_ANNOTATIONS_SYNTAX_NAME`
each say of their example: "This example has the same semantics as the
example using structured names" and "… using comma-separated lists", and
both allow a subannotation inside the brackets to be chained again with
`.subAnno`. So `@A.b.c: 1 @A.b.d: 2` and `@A.b: { c: 1, d: 2 }` are the
same annotations, and so are the forms in between; the model check
(section "CDS sources (E4)") confirms for each run that the leaves are
unchanged.

What the documentation does not say, and the rule therefore does not do:

* **Order.** No topic says that the order of annotations in a scope does
  not matter. The metadata is stored by name (`ABENCDS_ANNOTATIONS_SYNTAX`:
  the tables `DDHEADANNO`, `DDFIELDANNO`, `DDPARAMETERANNO`), which
  suggests it, but frameworks evaluate the annotations themselves ("The
  evaluation of the annotations of CDS source code is currently the
  responsibility of the framework"). The rule keeps the order of the
  leaves, so it groups only leaves that stand next to each other, and does
  not sort as ABAP Cleaner's default does.
* **Duplicates.** "An annotation name must be unique within a scope", and
  "A structured annotation name must be unique within the scope of the
  annotation" (`ABENCDS_ANNOTATIONS_SYNTAX_NAME`); which one wins when a
  source breaks this is not documented. Condition 2 leaves such scopes,
  and also scopes where a name stands both alone and with
  subannotations.
* **Arrays.** "Arrays are not intended to be nested directly and one
  element in an array represents an annotation to which the same rules
  apply as to single annotations" (`ABENCDS_ANNOTATIONS_SYNTAX_ARRAY`);
  the elements are indexed (`$1$`, `$2$`). The rule never changes an
  array, its order or its elements: an array value is one leaf.
* **`@` and `@<`.** `@<` places an annotation after a list element
  (`ABENCDS_ANNOTATIONS_SYNTAX`; not in view entities and not in metadata
  extensions). A run never mixes the two.
* **Comments.** A comment between two annotations ends a run (the runs on
  both sides are rewritten, each by its own edit), and a comment inside
  one leaves its whole scope, its other runs too: the rule moves no
  comment.
* **Letter case.** Whether annotation names are case-insensitive is not
  stated; the rule groups only identifiers that are equal byte for byte,
  and keeps every identifier as written.
* **Values.** Strings with special characters, enumeration symbols `#X`,
  unchecked expressions `#( … )`, `true`, `false`, `null` and numbers are
  kept tokens; the rule neither reads nor changes them
  (`ABENCDS_ANNOTATIONS_SYNTAX_VALUE`).

Element and entity annotations are separate scopes by construction; the
annotations of a DDLX `annotate` block (`ABENCDS_ANNOTATIONS_SYNTAX`: "the
annotations are specified with the same syntax as in the DDL source code of
a CDS entity") are treated alike. The canonical writing depends only on
the leaves, so a second run writes the same text (F.8). Admission (ADR
0001): the rewrite is checked from the tokens alone, by the model check,
without the annotation definitions.

**Excluded, and why:**

* Annotations that stand apart (another annotation or a comment between):
  the order is kept, item 3.
* Scopes with an unreadable annotation (among them an empty object or
  array, or one with a trailing comma), a comment inside an annotation, or a
  repeated name (introducer and letter case aside): conditions 1 and 2.
* The inside of arrays: the leaves.
* DCL and SRVD files: no CI proof (the file kinds). BDEF files: no
  annotations.

**Examples.**

```cds
before: @ObjectModel.usageType.serviceQuality: #X
        @ObjectModel.usageType.sizeCategory: #S
        @ObjectModel.usageType.dataClass: #MIXED
after:  @ObjectModel.usageType: { serviceQuality: #X, sizeCategory: #S, dataClass: #MIXED }

before: @UI: { lineItem:       [ { position: 20, label: '1st Operand' } ],
               identification: [ { position: 20, label: '1st Operand' } ] }
after:  @UI.lineItem: [ { position: 20, label: '1st Operand' } ]
        @UI.identification: [ { position: 20, label: '1st Operand' } ]

before: @UI: { headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' } }
after:  @UI.headerInfo: { typeName: 'Calculation', typeNamePlural: 'Calculations' }

before: @A.b.c: 1
        @A.b.d: 2
        // a comment between two runs: two edits, which meet at the comment
        @E.f.g: 'x'
        @E.f.h: 'y'
after:  @A.b: { c: 1, d: 2 }
        // a comment between two runs: two edits, which meet at the comment
        @E.f: { g: 'x', h: 'y' }
```

Not rewritten:

```cds
@ObjectModel.usageType.serviceQuality: #X
@EndUserText.label: 'Travel'                -- stands between: item 3
@ObjectModel.usageType.sizeCategory: #S

@Consumption.valueHelpDefinition: [ { entity.name: 'I_CurrencyStdVH',
                                      entity.element: 'Currency' } ]
                                            -- inside an array: the leaves

@X: [ ] @A.b.c: 1 @A.b.d: 2                 -- [ ] is unreadable, one scope: condition 1

@A.b.c: 1E5 @A.b.d: 2                       -- 1E5 is unreadable: condition 1

@A.b.c: 1 @A.b.d: 2
// a comment between the runs
@E.f.g: 'x' @E.f.h: /* inside */ 'y'        -- a comment inside: condition 1

@A.b.c: 1 @A.b.d: 2 @a.B.C: 3               -- a.b.c twice in lower case: condition 2
```

**Interaction.** None; it is the only CDS rule.

**Differences from ABAP Cleaner 1.29.2:**

* `sort`: ABAP Cleaner sorts the annotations of a scope by their first two
  identifiers. On the corpus 257 scopes of DDLS and DDLX files: in 133 of
  them the two outputs hold the same annotations in another order, in 124
  ABAP Cleaner only reorders.
* `array-element`: ABAP Cleaner also nests and un-nests inside the
  elements of arrays (`{ entity: { name: …, element: … } }`). On the
  corpus 1 scope.
* `file-kind`: ABAP Cleaner also rewrites SRVD (and DCL) files, which
  this rule does not take. On the corpus 2 scopes in 2 SRVD files.
* `comment`: ABAP Cleaner skips comment lines between annotations and
  treats the scope as one; origami ends a run there. Expected: 0.
* `blank-line`: ABAP Cleaner adds blank lines between annotations
  (`EmptyLinesMain`); layout, which the comparison does not see.
* Same in both: 44 of the 304 scopes ABAP Cleaner changes (in 94 files);
  origami changes 178 scopes in 30 files, each of them a scope ABAP
  Cleaner changes too.

## Verification

The three layers of ADR 0001 ("How a rewrite is proven"), on 2026-11-30.

**At run time.** The checker verifies F.1 to F.6 on every run (W005).

**In CI: abaplint.** `cargo xtask fix-oracle`, a step of the `corpus` job,
runs `fix` on every ABAP file of the test corpus with each rule alone and
with all rules together. It fails on W005, X001 or X002, and when a second
run over the output still rewrites or changes anything (F.8). Every file
with a rewrite then goes to abaplint 2.120.121 (`tools/abaplint-oracle`)
before and after: each statement abaplint parses in the input must have the
same statement type in the output, comment lines left out. The changes
allowed are those the "After" of a rule makes, each only in the run of its
rule and in the run with all rules, because abaplint reads an assignment as
`Move`: ABAP-FIX-005's `Add`, `Subtract`, `Multiply` or `Divide`,
ABAP-FIX-010's `CreateObject`, ABAP-FIX-013's `Call` with `RECEIVING`,
ABAP-FIX-014's `Describe`, ABAP-FIX-040's `Condense` and ABAP-FIX-041's
`Translate`; and ABAP-FIX-045 writes a `ReadTable` as an `Assign`.
ABAP-FIX-006, 011, 012, 015 and 042 keep the type (`Move`,
`Raise`, `Call`, `Data` or `Constant` or `Type`, and for 042 that of the
statement). With engine stage
E2 the proof compares abaplint's statements per statement group (F.6): a
removed statement may have the type its rule removes (`REMOVED` in
`xtask/src/fix_oracle.rs`: ABAP-FIX-022 `Empty` and `Unknown`, ABAP-FIX-023
`Public`, `Protected` and `Private`, ABAP-FIX-024 `Clear`), and a group for
which abaplint counts other statements than for the input statement may hold
the types its rule splits into (`SPLIT`: ABAP-FIX-024 `Clear` into `Clear`,
a chain with elements taken out, and ABAP-FIX-026 `Move` into `Move`). The
chains of ABAP-FIX-004, 005 and 025 need no entry: abaplint counts the
elements of a chain as statements already, and the statements the rules write
have the type of the elements (`Move`, `Data`, `Type`, `MethodDef`, …). A run
with ABAP-FIX-024 is judged per group even where origami's groups are all of
one statement (`CHANGES_COUNT`: ABAP-FIX-024 and 029). With engine stage E2b
a group that gets added statements is judged by `ADDED` (the type of the
input statement and the types of its group: ABAP-FIX-027 `Check` becomes `If`,
`Continue`, `EndIf`; ABAP-FIX-028 `Check` becomes `If`, `Return`, `EndIf`;
ABAP-FIX-029 `Exit` becomes `Return`; ABAP-FIX-030 and 031 `If` becomes `If`,
`Continue` or `Return`, `EndIf`), the `EndIf` that ABAP-FIX-030 and 031
remove is a group of no statement (`RECLOSING`), and abaplint's block
structure of the output must pair each `If` of such a group with the `EndIf`
of the same group; the statements between a re-closed `If` and its removed
`EndIf` keep their types. `cargo xtask stress` also runs `fix` with all rules
on each mutated ABAP input, and with the CDS rules on each mutated DDLS and
DDLX input: no X001 or X002, and a second run is stable.
With engine stage E3 the oracle takes ABAP-FIX-032, 033 and 039 as rules that
change only comments (`COMMENTS_ONLY`: in their runs the tokens of input and
output are the same, so abaplint's statement types are compared one to one) and
ABAP-FIX-034 as a rule that creates pragmas (`CREATED_PRAGMAS`: the output has
the tokens of the input and new pragmas, each directly in front of the period
or comma a `"#EC` comment followed, and as many `"#EC` comments fewer; the 674
pseudo comments are counted as the allowed change `PseudoComment` to
`Pragma`).

On the 1,920 ABAP files: 863 rewrites by ABAP-FIX-001, 208 by ABAP-FIX-002,
2,960 by ABAP-FIX-003, 84 by ABAP-FIX-004, 154 by ABAP-FIX-005, 570 by
ABAP-FIX-006, 24 edits (12 pairs of brackets) by ABAP-FIX-007, 75 by
ABAP-FIX-008, 4,528 by ABAP-FIX-009, 796 by ABAP-FIX-010, 687 by
ABAP-FIX-011, 291 by ABAP-FIX-012, 18 by ABAP-FIX-013, 25 by ABAP-FIX-014
276 edits (in 172 statements) by ABAP-FIX-015, 403 by ABAP-FIX-016, 3,804
by ABAP-FIX-017, 149 by ABAP-FIX-018, 55 by ABAP-FIX-019, 573 by ABAP-FIX-020, 126 by ABAP-FIX-021, 105 by
ABAP-FIX-022, 332 by ABAP-FIX-023, 14 by ABAP-FIX-024, 3,345 by ABAP-FIX-025,
6 by ABAP-FIX-026, 66 by ABAP-FIX-027, 79 by ABAP-FIX-028, 40 by ABAP-FIX-029,
49 blocks by ABAP-FIX-030, 146 by ABAP-FIX-031, 5,583 comment lines by
ABAP-FIX-032, 316 comments by ABAP-FIX-033, 674 pseudo comments by
ABAP-FIX-034, 91 comments by ABAP-FIX-039, 206 by ABAP-FIX-040, 20 by ABAP-FIX-041 and 512 `me->` by
ABAP-FIX-042 (28,455 with all thirty-eight together, `abap_release` 7.58; 7 of
the 84 and 154 are the chains of ABAP-FIX-004 and 005); abaplint compared
1,410 files with 6,098 rewritten outputs and skipped two, a Web Dynpro view
and an include of comment lines only, which it does not read. No problem; ABAP-FIX-016, 017, 018, 019, 020 and 021 keep
the statement type (`ClassDefinition`, `Call`, `Call`, `Call`, `Move`, `Move`). The allowed
changes of statement type are, in the runs of the rule: 147 `Add` and 14
`Subtract` read as `Move` (ABAP-FIX-005), 796
`CreateObject` (ABAP-FIX-010), 18 `Call` (ABAP-FIX-013), 25 `Describe`
(ABAP-FIX-014), 206 `Condense` (ABAP-FIX-040) and 20 `Translate`
(ABAP-FIX-041); in the run with all rules the same, with 36 `Call` instead
of 18, because ABAP-FIX-012 first makes a call of `CALL METHOD … RECEIVING`.
The removals and splits that abaplint sees: 332 sections removed by
ABAP-FIX-023 (11 `Public`, 238 `Protected`, 83 `Private`), 7 `Clear` removed
and 9 `Clear` chains that lose elements by ABAP-FIX-024, 12 `Move` split by
ABAP-FIX-026 (the lone periods of ABAP-FIX-022 are abaplint's `Empty`, which
the proof leaves out). The groups of E2b: 66 `Check` that became `If`,
`Continue`, `EndIf` (ABAP-FIX-027) and 79 that became `If`, `Return`, `EndIf`
(ABAP-FIX-028), 40 `Exit` read as `Return` (ABAP-FIX-029), 49 `If` that became
`If`, `Continue`, `EndIf` with 49 `EndIf` removed (ABAP-FIX-030) and 146 that
became `If`, `Return`, `EndIf` with 146 removed (ABAP-FIX-031); in the run with
all rules 69 and 80 `Check` (the chains of one that ABAP-FIX-003 frees first),
140 `If` for `Return` instead of 146 (ABAP-FIX-028 makes `If`, `Return`,
`EndIf` blocks of its own that count for ABAP-FIX-031) and 189 removed
`EndIf`. 75 of these groups lie in files for which abaplint builds no block
structure; there the pairing of the `If` with its new `EndIf` is not
verified by abaplint, only the statement types are, and the pairing is
verified at run time by origami's own structural pass over the output of the
step (F.6, "What happens on a violation"). The stress test (20,000 inputs, seed 1) rewrote 8,027
mutated inputs without a failure and with one W005: a mutation turned a
comment line into `…….*`, so that ABAP-FIX-022 removed the periods in front
of a `*` that would then start a line and so a comment; the file was kept as
written, the fallback of "What happens on a violation". Run time on this
machine (release build): `origami fix --check` over the 1,964 files of
`corpus/repos` 0.97 s with the thirty-two rules, 0.78 s with the twenty-nine
before them, 0.65 s with the twenty-four and 0.55 s with the nineteen before
those; the slowest file,
`zcl_demo_abap_dynamic_prog.clas.abap` (291 kB), takes about 0.1 s. Over
these files, 527 need no pass with edits, 1,387 one and 50 two (F.7): no file
needs a third, so the cap of four passes is not reached.

**CDS-FIX-001 (engine stage E4), 2026-12-01.** The CDS part of
`cargo xtask fix-oracle` (`xtask/src/fix_oracle_cds.rs`) runs `fix` with the
rule alone and with all CDS rules (the same, there being one) on the DDLS and
DDLX files of the corpus: 356 rewrites, 178 scopes in each of 30 files,
abaplint's `CDSParser` reads input and output of all 30 files (60 outputs),
and the ordered (introducer, path, value) leaves of abaplint's annotation
trees are equal; no W005, X001 or X002, and a second run rewrites nothing
and changes nothing (F.8): 0 problems. `fix-compare` is in the table above
and in "CDS-FIX-001: ABAP Cleaner side". The stress test (20,000 inputs, seed
1, now with `fix` on DDLS and DDLX inputs) rewrote 8,192 mutated inputs, 165
of them more than before the CDS rule, with the same one W005 as before (the
ABAP one) and 0 failures. Of the 159 DDLS and DDLX files of `corpus/repos`,
30 need one pass with edits and 129 none (F.7); `origami fix --check` over
`corpus/repos` with only CDS-FIX-001 gives no W005. Run time (release build,
on a machine at a load average of about 17, so only the order of magnitude
counts): `fix --check` over `corpus/repos` with the thirty-two ABAP rules
takes a median of 1.43 s over five runs and 1.53 s with CDS-FIX-001 added;
with no rule 0.34 s and with CDS-FIX-001 alone 0.30 s, which is within the
noise.

**ABAP-FIX-039 (engine stage E3), 2026-12-02.** The oracle's runs are in the
paragraph above: 91 comments, no W005, X001 or X002, a second run changes
nothing, abaplint reads the same statement types in 1,409 files and 5,973
outputs. The stress test ran with the rule included on 21 seeds (the odd
numbers 1 to 41, 20,000 inputs each, 420,000 in all): 0 failures, none of the
runs not idempotent. The 29 W005 of those runs are 27 of ABAP-FIX-022 (F.2,
each a discarded file, the kind of W005 the stress test of 2026-11-30 found),
1 of ABAP-FIX-025 (F.2) and 1 of ABAP-FIX-028 (F.3); none is a W005 of
ABAP-FIX-039, whose check accepted every edit. They were not analysed here.
With ABAP-FIX-040 to 042 registered next to it, the same runs over the
combined set: `cargo xtask fix-oracle` finds 91 comments by ABAP-FIX-039 and
28,251 rewrites with all thirty-six rules, abaplint compares 1,410 files and
6,055 outputs, 0 problems; `cargo xtask fix-compare` finds all 91 corrections
as ABAP Cleaner makes them and 0 unexplained differences in all; the stress
test on the 22 odd seeds 1 to 43 (20,000 inputs each, 440,000 in all) has 0
failures and the same 29 W005 as above (27 of ABAP-FIX-022, 1 of ABAP-FIX-025,
1 of ABAP-FIX-028), none of ABAP-FIX-039 to 042.

**ABAP-FIX-040 to 042 (engine stage E5), 2026-12-02.** `cargo xtask
fix-oracle` over the 1,920 files: 206, 20 and 512 rewrites, 28,160 with all
thirty-five rules, abaplint compares 1,410 files and 6,004 outputs, 0
problems; `Condense` and `Translate` become `Move`, 206 and 20 times, as the
"After" of the two rules says. The stress test (20,000 inputs, 107 odd seeds
from 1 to 99,999) found W005 of the new rules in three inputs, each a
disagreement of rule and check, and all fixed: a chain with an empty element
(`DATA: a TYPE i, , b TYPE i.`, which E5 reads as not readable), `CLASS c
perimental_features( ) DEFINITION` (the word `DEFINITION` is the third token
of `CLASS c DEFINITION`), and `me->endif.` (see ABAP-FIX-042, "Excluded"). It
found no failure of `fix`; one input (seed 139) is not idempotent under
`format` alone, which no rule is involved in. E5 is built once per rule call
and procedure: in a method of 64,000 lines with 16,000 candidates of
ABAP-FIX-040 (32,000 of ABAP-FIX-042) the rule finds its edits in 16 ms (release
build, 5 ms for a fourth of the lines; `rules::e5::tests` has a test of the
same shape), and the generic part of the pipeline takes 0.09 s. The rule's
check grows faster than the number of edits: ABAP-FIX-040 with its check takes
1.1 s for these 16,000 edits and 0.3 s for 8,000, a factor of 3.7 for each
doubling, against 17 s that ABAP-FIX-014's check needs for 4,000 edits.

**ABAP-FIX-043 and 044 (warning rules), 2026-12-02.** `cargo xtask fix-oracle`
runs each warning rule alone and both with all rules (section "Warnings
without a change", "In CI"): over the 1,920 files 212 findings of ABAP-FIX-043
and 401 of ABAP-FIX-044 alone, 212 and 428 with the thirty-five rewrite rules;
the output with a warning rule alone is `format`'s in every file, with all
rules it is that of the rewrite rules, no run reports a W005, a second run
gives the same findings, and abaplint confirms 1,217 of the 1,253 findings;
for the other 36 the procedure holds a statement that abaplint cannot parse,
they are counted as unparsed and passed the token test (see the table of "ABAP-FIX-043 and ABAP-FIX-044: ABAP Cleaner side"). The
stress test (20,000 inputs, 26 odd seeds from 1 to 99,999, which is 520,000
mutated inputs, with the warning rules alone and with all rules on each ABAP
input) found 114,876 findings, no failure and W005 of the new rules in one
seed, 20 times in two inputs: a `DATA:` chain whose first element holds a
`BEGIN OF` behind other words. The check counts every `BEGIN OF` of an element
for the level of the elements after it, as "Entries", item 1, of E5 says, and
the rule side counted only an element that starts with it; the rule side now
counts as the specification says, and the 26 seeds ran again without a W005 of
these rules. Run time on this machine (release build, load average of about
6): `origami fix --check` over the 1,964 files of `corpus/repos` takes a median
of 0.27 s with no rule, 0.47 s with ABAP-FIX-043 and 044 (0.39 s and 0.43 s
each alone), 0.95 s with the thirty-five rewrite rules and 1.17 s with these
and both warning rules. Each warning rule needs `format`'s W003 and W004 for
the statements of a procedure, which one run of `format` on the rewritten
source gives (shared by the two rules). A method with 4,000 parameters
takes 132 ms against 39 ms for 1,000, and a procedure with 10,000
declarations 422 ms against 109 ms for 2,500 (debug build; unit tests of the
two rules), so the time grows with the length of the procedure.

**ABAP-FIX-018, 019 and 038 to 044 on the combined `main`, 2026-12-02.** The
nine rules were merged one by one, each green alone; these are the proofs on
`main` at commit `4218f0b`, with all of them registered. `cargo test
--workspace`: 1,410 tests, 0 failed (`origami_fix` alone 842, `origami_core`
232 and `origami_wasm` 15, each run with its own set of features); `clippy
-D warnings`, `cargo fmt --check` and `cargo deny check licenses` are clean,
the site builds and the WebAssembly smoke test passes. `cargo xtask
fix-oracle` over the 1,920 files: 28,780 rewrites with all thirty-nine
rewrite rules (ABAP-FIX-018 149, 019 55, 038 327, 039 91, 040 206, 041 20,
042 512), abaplint compares 1,413 files and 6,142 outputs and skips 2, 0
problems; the warning rules alone and with all rules (`fix-oracle
warnings`): 212 findings of ABAP-FIX-043 and 401 of ABAP-FIX-044 alone, 212
and 428 with all rules, abaplint confirms 1,217, 36 are unparsed (6 files),
0 problems; CDS-FIX-001 356 rewrites in 30 files, 0 problems. `cargo xtask
fix-compare`: 0 unexplained differences in any rule, and the regenerated
`fix-compare.tsv` and `fix-compare-statements.tsv` are the committed ones,
byte for byte. `cargo xtask stress 20000` on 30 odd seeds from 101 to 159
(600,000 mutated inputs): 0 failures and no input that is not idempotent.
W005 in 40 inputs: ABAP-FIX-022 35 (F.2), ABAP-FIX-009 2 (F.2 and F.4),
ABAP-FIX-008 1 (F.3), ABAP-FIX-023 1 (F.3) and ABAP-FIX-033 1 (F.3), none of
ABAP-FIX-018, 019 or 038 to 044; each is a rewrite that its check withdrew,
the file kept as written. The warning rules gave 134,737 findings, and two
were withdrawn by their check, both ABAP-FIX-044, check 044.1, on one input
of seed 149 (the opener `METHOD validate_currency_ => not_valid .`, which
the check does not find plain); they were not analysed here.

**ABAP-FIX-022, condition 3 (a glued token behind), 2026-12-02.** With the
condition in the rule: `cargo xtask fix-oracle` over the 1,920 files finds 105
rewrites of ABAP-FIX-022 (133 before) and 28,752 with all rewrite rules
(28,780 before), 0 problems; `cargo xtask fix-compare` finds the same 105
statements in 16 files, `comment` 15 and `glued` 28, 0 unexplained; the 28
removals that stay out are the first two periods of 14 of the `... " comment`
placeholders. `cargo xtask stress 20000` on the 20 odd seeds 201 to 239
(400,000 mutated inputs): 0 failures and no W005 of ABAP-FIX-022 (35 in 30
seeds before); the W005 that remain are ABAP-FIX-025 2 (F.2), ABAP-FIX-009 1
(F.4) and ABAP-FIX-027 1 (F.3).

**Locally: ABAP Cleaner.** `cargo xtask fix-compare` runs ABAP Cleaner 1.29.2
(the VS Code extension's binaries, through its Java API) with only the
corresponding rule active and its default options, and `fix` with only the
rule, on the same 1,920 files. ABAP Cleaner's output is formatted by origami
as well, and the two outputs are compared without whitespace and letter
case. Each statement that differs is assigned to the key in front of one of
the documented differences of its rule, or to "unexplained"; the command
fails on an unexplained statement. The result is committed:
`scripts/abap-cleaner-compare/fix-compare.tsv` (the counts) and
`fix-compare-statements.tsv` (every differing statement with file, line,
input and both outputs).

| Rule | Files ABAP Cleaner changes | Files origami changes | Files identical | Differing statements | Documented | Unexplained |
|---|---:|---:|---:|---:|---|---:|
| ABAP-FIX-001 | 92 | 92 | 1,887 | 5 | `bool-eq` 3, `macro-body` 2 | 0 |
| ABAP-FIX-002 | 84 | 84 | 1,889 | 2 | `reserved-name` 1, `macro-body` 1 | 0 |
| ABAP-FIX-003 | 672 | 672 | 1,881 | 13 | `colon-comment` 12, `macro-body` 1 | 0 |
| ABAP-FIX-004 | 17 | 16 | 1,890 | 1 | `chain` 1 | 0 |
| ABAP-FIX-005 | 24 | 24 | 1,891 | 0 | none | 0 |
| ABAP-FIX-006 | 158 | 157 | 1,876 | 25 | `additive-rest` 11, `single-operand` 8, `operand-at-end` 2, `bracket-operand` 1, `reserved-name` 1, `higher-priority` 1, `macro-body` 1 | 0 |
| ABAP-FIX-007 | 6 | 6 | 1,891 | 0 | none | 0 |
| ABAP-FIX-008 | 25 | 25 | 1,891 | 0 | none | 0 |
| ABAP-FIX-009 | 656 | 438 | 1,651 | 620 | `add-escape` 571, `plain-name` 49 | 0 |
| ABAP-FIX-010 | 512 | 226 | 1,473 | 1,051 | `not-local` 844, `loop-or-try` 104, `used-before` 98, `chain` 2, `macro-body` 2, `dynamic-assign` 1 | 0 |
| ABAP-FIX-011 | 135 | 135 | 1,883 | 9 | `macro-body` 9 | 0 |
| ABAP-FIX-012 | 73 | 70 | 1,840 | 135 | `exporting` 123, `macro-body` 9, `comment-before-period` 3 | 0 |
| ABAP-FIX-013 | 20 | 10 | 1,874 | 41 | `not-local` 18, `in-try` 14, `field-symbol` 4, `comment` 3, `macro-body` 1, `comment-moved` 1 | 0 |
| ABAP-FIX-014 | 9 | 9 | 1,891 | 0 | none | 0 |
| ABAP-FIX-015 | 97 | 97 | 1,891 | 0 | none | 0 |
| ABAP-FIX-016 | 272 | 272 | 1,891 | 0 | none | 0 |
| ABAP-FIX-017 | 215 | 202 | 1,800 | 832 | `side-effect` 832 | 0 |
| ABAP-FIX-018 | 61 | 35 | 1,855 | 175 | `act-expression` 172, `act-generic` 3 | 0 |
| ABAP-FIX-019 | 8 | 8 | 1,891 | 0 | none | 0 |
| ABAP-FIX-020 | 199 | 152 | 1,768 | 439 | `text-only` 183, `call` 106, `long` 37, `multi-line` 90, `can-fail` 16, `comment` 2, `embedded` 2, `out-of-scope` 1, `empty-literal` 1, `macro-body` 1 | 0 |
| ABAP-FIX-021 | 28 | 27 | 1,885 | 23 | `call` 9, `expression-value` 7, `comment` 1, `row-comment` 6 | 0 |
| ABAP-FIX-022 | 17 | 16 | 1,885 | 43 | `comment` 15, `glued` 28 | 0 |
| ABAP-FIX-023 | 235 | 221 | 1,870 | 21 | `include-warning` 21 | 0 |
| ABAP-FIX-024 | 16 | 10 | 1,884 | 9 | `end-of-procedure` 9 | 0 |
| ABAP-FIX-025 | 715 | 698 | 1,795 | 158 | `structure` 97, `colon-comment` 54, `complex` 6, `macro-body` 1 | 0 |
| ABAP-FIX-026 | 5 | 5 | 1,891 | 0 | none | 0 |
| ABAP-FIX-027 | 40 | 40 | 1,880 | 14 | `abap-bool` 6, `de-morgan` 5, `chain` 3 | 0 |
| ABAP-FIX-028 | 25 | 25 | 1,888 | 4 | `abap-bool` 2, `de-morgan` 1, `chain` 1 | 0 |
| ABAP-FIX-029 | 11 | 11 | 1,891 | 0 | none | 0 |
| ABAP-FIX-030 | 36 | 24 | 1,863 | 33 | `line-count` 28, `abap-bool` 2, `de-morgan` 2, `comment` 1 | 0 |
| ABAP-FIX-031 | 82 | 80 | 1,842 | 70 | `line-count` 47, `abap-bool` 11, `de-morgan` 10, `comment` 2 | 0 |
| ABAP-FIX-032 | 596 | 561 | 1,667 | 2,278 lines | `code-like` 2,210, `text-heuristic` 68 | 0 |
| ABAP-FIX-033 | 54 | 53 | 1,890 | 2 comments | `far` 2 | 0 |
| ABAP-FIX-034 | 61 | 58 | 1,886 | 8 pseudo comments | `mid-statement` 3, `several-blanks` 5 | 0 |
| ABAP-FIX-038 | 39 | 41 | 1,844 | 592 name parts | `head-field` 414, `short` 69, `no-context` 65, `view-not-sure` 43, `deviation` 1 | 0 |
| ABAP-FIX-039 | 73 | 51 | 1,861 | 38 (15 words and 23 `TODO` lines) | `code-like` 9, `british` 6, `literal-todo` 23 | 0 |
| ABAP-FIX-040 | 42 | 35 | 1,882 | 16 | `inheriting` 9, `inline` 3, `type-unknown` 3, `field-symbol` 1 | 0 |
| ABAP-FIX-041 | 13 | 12 | 1,888 | 4 | `inline` 2, `chain` 1, `inheriting` 1 | 0 |
| ABAP-FIX-042 | 48 | 34 | 1,868 | 105 | `opener-pragma` 54, `signature` 32, `definition-load` 8, `not-closed` 7, `where` 3, `macro-body` 1 | 0 |
| ABAP-FIX-043 | 84 | 60 | 1,856 | 118 units | `literal` 44, `empty` 51, `mentioned` 6, `dynamic` 7, `type-named` 4, `not-assigned` 4, `needed` 2 | 0 |
| ABAP-FIX-044 | 287 | 87 | 1,627 | 1,639 units | `inline` 836, `assigned` 744, `not-analysable` 51, `mentioned` 5, `literal` 2, `shared-name` 1 | 0 |
| CDS-FIX-001 (190 CDS files) | 94 | 30 | 96 | 260 scopes | `sort` 257, `file-kind` 2, `array-element` 1 | 0 |
| CDS-FIX-001, `SortOrder` kept | 31 | 30 | 187 | 2 scopes | `file-kind` 1, `array-element` 1 | 0 |

The other keys count 0; `not-case` and `realign` are letter case and
layout, which the comparison does not see. A key is assigned only when its
condition holds in the statement: `macro-body` when the statement is the
body between `DEFINE` and `END-OF-DEFINITION`, `reserved-name` when a
reserved word stands as an operand in front of the first `NOT` that only
ABAP Cleaner moved, `structure-statement` when ABAP Cleaner kept a colon
that origami removed and a macro body in front of the statement holds a
`BEGIN OF` or `END OF` outside comments (none on the corpus).

For ABAP-FIX-004 to 021 the comparison reads ABAP Cleaner's split of a chain
as the statements of that chain (`chain`: origami left a chain of two or
more elements, ABAP Cleaner made one statement per element), and each key
tests its own condition on the statement as written and on both outputs
(`xtask/src/fix_classify.rs`, with unit tests): for example `exact` when
ABAP Cleaner wrote `D = EXACT #( S )` for a `MOVE EXACT`, `offset-target`
when it left a target whose length is not a number, `comment` when the
specification's comment condition fails in the input and ABAP Cleaner
rewrote the statement, `bool-eq` when a bracket kept by ABAP Cleaner stands
directly in `xsdbool( )` or `boolc( )` around a comparison with `=`,
`pragma` when `EXPORTING` stands next to a pragma, `add-escape` when ABAP
Cleaner wrote a `!` before a name that origami left as written. On the
1,920 files origami rewrites the 12 statements of ABAP-FIX-007 that ABAP
Cleaner rewrites, and no other: the 15 statements of the 1,964 files include
three in `open-abap/test/shma/zcl_shma_area.clas.abap`, which the manifest
(`src/**` for that repository) does not take.

The `macro-body` counts of ABAP-FIX-011 and 012 are statements, that is
macro bodies (9 each); the 19 and 12 of the "ABAP Cleaner side" tables below
count the changes of ABAP Cleaner in them. ABAP-FIX-010's `used-before` is 98, not 94, and origami rewrites 796
of the statements, not 800: a variable that is named `ref` is "used" by the
word `REF` of `TYPE REF TO`, in its own declaration or in another `DATA`, as
condition 8 reads every `WORD`; the other uses are real. The keys
`comment-before-period` (ABAP-FIX-012) and `comment-moved` (ABAP-FIX-013)
test, on the statement that differs, that the two outputs have the same
tokens and differ by comment lines in front of the statement; for the first
that these lie in front of the period of the `CALL METHOD` before it in the
input, which both tools rewrote; for the second that ABAP Cleaner's lines
are comments of the call before it, which ABAP Cleaner rewrote and origami
left, that trailed a token in front of `RECEIVING`.

ABAP-FIX-022 to 026 are compared per statement group: `fix-compare` takes
origami's groups from the rewrite (none for a removed statement) and aligns
ABAP Cleaner's statements with the input's by the assignment of least cost
that lets a statement stay, be removed (ABAP-FIX-022, 023, 024) or be split
(ABAP-FIX-025, 026), `xtask/src/fix_classify/p4.rs`. A comment that one side
left on a statement the other removed is read with the statement after it
(`comment`, `include-warning`). ABAP-FIX-022 (15), 023 (21), 024 (9),
025's `structure` (97) and `complex` (6), and ABAP-FIX-004's one `chain`
match the specification. ABAP-FIX-025's `colon-comment` counts 54
statements; in many of them the comments between the colon and the first
element are ABAP Doc lines or other comment lines, and ABAP Cleaner drops
the `"` of some of them, which leaves them as code (`! Returns TRUE …`); the
comparison puts the `"` back where the input has a comment line after a
colon, and then the two outputs have the same tokens and the same comments
in other places. `macro-body` of ABAP-FIX-025 is 1, not 0: a `DATA :` chain
of two elements in a macro body (ABAP-SDK-for-Azure,
`zcl_adf_service_reprocess`) that ABAP Cleaner unchains and origami, by F.5,
leaves.

ABAP-FIX-032 to 034 and 039 are compared by comment (`fix-compare` counts
lines, comments and words, not statements, for them; `scripts/abap-cleaner-compare/
fix-compare.tsv` has three more columns for them, the comments ABAP Cleaner
changes, those origami changes and those both change): 7,695 comment lines
ABAP Cleaner converts and 5,553 origami converts, 5,485 both; 340 end-of
comments ABAP Cleaner removes and 338 origami removes, 338 both; 684
pseudo comments ABAP Cleaner replaces and 676 origami replaces, 676 both; for
ABAP-FIX-039 the unit is a word of a comment: 106 words ABAP Cleaner corrects
and 91 origami corrects, 91 both, and the 23 `TODO` lines ABAP Cleaner adds in
front of literals, which are differences of their own (`literal-todo`) and no
unit. The differences are the keys of the table (ABAP-FIX-034's `several-blanks` is the
text R behind more than one blank after the ID, which condition 2 leaves as
written and ABAP Cleaner replaces). The `generated` and `in-statement` keys count 0: a run with a generated
line also holds a code-like line (the key is the first condition the run
fails), and the 18 lines the simulation counted inside statements are not
among the 7,695 (7,713 − 7,695): they lie in verbatim regions, which the lexer
reads as no comment. The 98 lines of `text-heuristic` are 68; the cause was
not analysed (the tab and Unicode readings of the settled specification are
candidates).

ABAP-FIX-027 to 031 are compared per statement group as ABAP-FIX-022 to 026
(`xtask/src/fix_classify/p5.rs`): the `ENDIF` statements are left out of both
sides before the alignment, a `CHECK` or `IF` of the input stays or becomes
`IF` and `CONTINUE` or `RETURN` (an `ENDIF` is then added to its group), a
`CHECK:` chain becomes one such pair for each element, and the `ENDIF` of an
`IF` block that ABAP Cleaner rewrote has no statement. A block that only one
tool rewrites is one difference, not two: the `ENDIF` that one side removed
with it, and, for a block keyed `comment`, the statements up to the one behind
the `ENDIF` that differ in their comments only (ABAP Cleaner moves the
comment of the `ENDIF` onto the new one and may drop its `"`), are no other
differences. ABAP-FIX-027 to 029 match the specification's counts (14, 4 and
0 differing statements, with the keys 6, 5, 3 and 2, 1, 1). For ABAP-FIX-030
and 031 the totals match as well, the 58 and 151 blocks ABAP Cleaner changes
(origami: 49 and 146 blocks, 35 and 103 the same), but the keys divide
otherwise: `abap-bool` and `de-morgan` 2 and 2 (specification 1 and 3) and 11
and 10 (7 and 14), the sums 4 and 21 being the same (`fix-compare` assigns `de-morgan`
when origami wrote `NOT ( … )` and ABAP Cleaner negated the parts, and
`abap-bool` when the two conditions are the same but for the comparison with
`abap_true` or `abap_false`); `line-count` 28 (18 only ABAP Cleaner, 10
only origami; specification 18 and 8) and 47 (25 and 22; specification 26 and
22), and `comment` 2 for ABAP-FIX-031 (specification 1): one block that the
simulation counted as `line-count` has a comment on its `ENDIF` and is a
`comment` here. The two blocks that ABAP-FIX-030 rewrites in addition to the
simulation's 47 are not explained by the key beyond `line-count`; `fix-compare-statements.tsv` lists them.

ABAP-FIX-040 to 042 are compared per statement as well
(`xtask/src/fix_classify/p6.rs`; one statement of the input is one statement of
each output, a `CONDENSE:` or `TRANSLATE:` chain being the one statement of
its elements). The keys are those of the specification except for one that
the simulation of the specification missed, `opener-pragma` (ABAP-FIX-042: 54
`me->` in 9 files, the exception classes of `abap-platform-refscen-flight`
whose methods are written `METHOD constructor ##ADT_SUPPRESS_GENERATION.`; E5,
"Signature", reads a pragma in the opener as an unknown signature), and
`macro-body` of ABAP-FIX-042 counts 1 where 0 was expected, a macro body in
`ABAP-SDK-for-Azure`. The counts of ABAP-FIX-042 in the table are statements;
the three extra columns of `fix-compare.tsv` count its `me->`: ABAP Cleaner
removes 603, origami 512, both 504 (the 8 only origami removes are
`definition-load`; the 99 only ABAP Cleaner removes are the 54, 32, 6 and 7
of `opener-pragma`, `signature`, `where` and `not-closed`, the 6 being the
`me->` of the 3 statements). The `type-unknown` of ABAP-FIX-040 is 3, not 4,
and no `blank-from`, `duplicate-from`, `comment` or `chain` of ABAP-FIX-040 or
041 occurs but the one `chain` of three of ABAP-FIX-041.

ABAP-FIX-043 and 044 are compared by unit, as ABAP-FIX-042 counts its `me->`
(`xtask/src/fix_compare_warn.rs`; the last three columns of `fix-compare.tsv`
hold the units ABAP Cleaner marks, those origami reports and those both
mark): ABAP Cleaner's units are read from a line diff of its output and the
input (a `" TODO: parameter NAME …` line for ABAP-FIX-043, matched by method
and name; for ABAP-FIX-044 a declaration deleted, commented out or given a
TODO "is never used", matched by name and procedure, and one marked "assigned
but never used" or given `##NEEDED`, which origami never reports and which
the keys `assigned` and `inline` explain), origami's are its W006 and W007.
Of 330 and 2,040 units that ABAP Cleaner marks, origami reports 212 and 401
and all of them are units ABAP Cleaner marks as well: no unit only origami
marks, so no false "unused" among the 613 findings. `fix-compare` in its
first run found six units of ABAP-FIX-044 that no key covered; they are
`mentioned` (a keyword or a component of the name, `<travel>`) and
`shared-name` (a `TYPES p_d3` next to the `DATA p_d3`), and the specification
now lists them.

ABAP-FIX-016 to 021 match the specification's counts. `fix-compare` takes
the first failing condition of a statement's chains in the order of the
conditions, and a `&&` outside the chains (an operand that is a call, a
table expression or a constructor expression) as `call` even where origami
rewrote another chain of the statement. `empty-literal` (one statement) and
`row-comment` (six) are assigned by the conditions of their sections:
two operands, one of them an empty text literal, and ABAP Cleaner left the
statement unchanged; the same tokens and the same comments in both outputs,
and a comment that trails the token in front of a row's `)` in origami's
output trails that `)` in ABAP Cleaner's.

ABAP Cleaner cannot parse 29 of the files; they are counted, not compared.
The files are those of `corpus/manifest.toml`; `rules.tsv` counts every
`.abap` file below `corpus/repos` (1,964), hence 87 and 674 there.

Reproduce:

```sh
cargo xtask corpus fetch
(cd tools/abaplint-oracle && npm ci)
cargo xtask fix-oracle
cargo xtask stress 20000 1
cargo build --release -p xtask
ABAP_CLEANER_PLUGINS=…/abapcleaner.app/Contents/Eclipse/plugins \
  target/release/xtask fix-compare
```

The cases named in this document were also run as hand-written snippets
through ABAP Cleaner and abaplint, before and after.

Not verified: the ABAP documentation's rule for the positions of pragmas,
which is the reason for condition 3 of ABAP-FIX-003, and whether a pseudo
comment that ABAP Cleaner moves to a line of its own still applies to the
statement.

### ABAP-FIX-004 to ABAP-FIX-009: ABAP Cleaner side

ABAP-FIX-004 to 009 are implemented; their origami side is in the sections
above and in the table at the top of this section. What was run on
2026-11-30, for the specification:

* ABAP Cleaner 1.29.2 (the VS Code extension's binaries, through its Java
  API), each rule alone with its default options and no release
  restriction, on the 1,964 `.abap` files of the corpus, and `ADD_TO_ETC`
  once more with the release restricted to 7.53, which gives the long form
  on the same 154 statements. The statements it changes were counted with a
  simple splitter of that experiment (comments dropped, split at periods),
  not with origami's structural pass; `fix-compare` counts again (above).
* The cases the six sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner, and the examples before and after through abaplint
  (2.120.112, as installed in `tools/abaplint-oracle` on that machine),
  which reads each as the statement type expected (`Move`, `Add`, `If`,
  `Call`, `MethodDef`, …) and does not parse `NEW cl_x( EXPORTING a = 1 )`.
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/commands/MoveToRule.java`, `AddToEtcRule.java`,
  `rules/syntax/CalculationAssignmentRule.java`,
  `NeedlessParenthesesRule.java`, `ExportingKeywordRule.java`,
  `rules/declarations/EscapeCharForParametersRule.java`) and its word list
  (`base/ABAP.java`), for the options and their defaults.
* The statements the conditions rest on, in the ABAP keyword documentation
  of the latest release (through the project's documentation server, see
  `.mcp.json`): `ABAPMOVE_OBS`, `ABENCONSTRUCTOR_EXPRESSION_EXACT`,
  `ABAPADD`, `ABAPSUBTRACT_MULTIPLY_DIVIDE`, `ABENCALCULATION_ASSIGNMENTS`,
  `ABENLOGEXP_BRACKET`, `ABENFOR_COND`, `ABENWHERE_LOGEXP_DYNAMIC`,
  `ABENABAP_STATEMENTS`, `ABAPCALL_METHOD_STATIC_SHORT`,
  `ABAPCALL_METHOD_FUNCTIONAL`, `ABAPCALL_METHOD_PARAMETERS`,
  `ABAPCALL_METHOD_STATIC`, `ABENNEW_CONSTRUCTOR_PARAMS_CLASS`,
  `ABENNAMES_ESCAPING`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements it changes (1,920) | Expected differences |
|---|---|---:|---:|---|
| ABAP-FIX-004 | `MOVE_TO` | 17 / 17 | 85 | `chain` 8 |
| ABAP-FIX-005 | `ADD_TO_ETC` | 24 / 24 | 154 | `chain` 7 |
| ABAP-FIX-006 | `CALCULATION_ASSIGNMENT` | 159 / 158 | 593 | `additive-rest` 11, `single-operand` 8, `operand-at-end` 2, `bracket-operand` 1, `reserved-name` 1, `higher-priority` 1, `macro-body` 1 |
| ABAP-FIX-007 | `NEEDLESS_PARENTHESES` | 7 / 6 | 12 | none |
| ABAP-FIX-008 | `EXPORTING_KEYWORD` | 25 / 25 | 75 | none |
| ABAP-FIX-009 | `ESCAPE_CHAR_FOR_PARAMS` | 659 / 656 | 2,679 | `add-escape` 571, `plain-name` 49 |

The keys not listed are expected at 0, with origami run with
`abap_release = "7.58"`. None of the statements ABAP Cleaner changes with
these rules stands in a macro body, except one of `CALCULATION_ASSIGNMENT`.

For ABAP-FIX-006 the expected counts come from a simulation of its
conditions (a tokenizer that follows `lexer.rs`, with macro bodies left
out) on the 1,920 files, compared statement by statement with ABAP
Cleaner's output: 569 of its 593 statements come out the same, 24 are left
for the keys above, and origami rewrites one statement more
(`higher-priority`), 570 in 157 files. The documentation topics the section
rests on besides `ABENCALCULATION_ASSIGNMENTS`: `ABENARITH_OPERATORS`,
`ABAPCOMPUTE_ARITH`, `ABENARITH_TYPE`, `ABENARITH_BRACKETS`,
`ABENEQUALS_ARITH_EXPR`, `ABENNUMERIC_EXPRESSION_POSITIONS`,
`ABENNUMERIC_DATA_OBJECT_GLOSRY`, `ABENNUMERIC_DATA_TYPE_GLOSRY`,
`ABENCALCULATION_ASSIGNMENT_STRING`, `ABENEQUALS_STRING_EXPR`,
`ABENNEWS-754-ASSIGNMENTS`.

**Tested by the project owner, not documented.** On a system with release
7.54 or later, on 2026-11-30, the calculation assignments `d += 1.`, `n +=
1.`, `c += 1.` and `s += 1.`, with targets declared `TYPE d`, `TYPE n LENGTH
4`, `TYPE c LENGTH 4` and `TYPE string`, activate without a syntax error
(the program is in section ABAP-FIX-006). ABAP-FIX-006 rests on this test
for targets that are not of a numeric type.

Not verified: targets of the types `t`, `x` and `xstring` in calculation
assignments, and `-=`, `*=` and `/=` on targets that are not of a numeric
type; ABAP-FIX-006 infers that they are accepted as `+=` is. Also not
verified: whether `rhs` in a calculation assignment accepts a method call
whose return value is not of a numeric type, which ABAP-FIX-006 avoids
(condition 9), and that `a = a + b - c` and `a += b - c` give different
results on a system, which ABAP-FIX-006 takes from the documented interim
results.

### ABAP-FIX-010 to ABAP-FIX-015: ABAP Cleaner side

These rules are implemented; their origami side is in the sections above and
in the table at the top of this section (`fix-compare` counts again, the
numbers there are the ones that count). What was run on 2026-11-30, for the
specification:

* ABAP Cleaner 1.29.2, each rule alone with its default options and no
  release restriction, on the 1,964 `.abap` files of the corpus, as for
  ABAP-FIX-004 to ABAP-FIX-009; the statements it changes counted with the
  same splitter.
* The patterns of the six sections, reimplemented on tokens for this
  experiment (outside the repository, with an approximation of origami's
  lexer, statements, blocks and verbatim regions), over the 1,920 files of
  `corpus/manifest.toml`, compared statement by statement with ABAP
  Cleaner's changes. This gives the expected counts per key below. The
  comparison ignores comments, so the keys `comment` count statements the
  pattern leaves only because of a comment. ABAP Cleaner's changes inside
  macro bodies were found by their text in the verbatim regions.
  `fix-compare` will count again.
* The cases the six sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone), and the examples before and after through
  abaplint 2.120.112, which reads each "before" as the statement type
  expected (`CreateObject`, `Raise`, `Call`, `Describe`, `Data`, `Constant`,
  `Type`) and each "after" as `Move`, `Raise`, `Call`, `Data`, `Constant` or
  `Type`. abaplint parses `delete( ).` as a call and does not parse
  `lo->m( PARAMETER-TABLE lt ).`
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/commands/CreateObjectRule.java`, `RaiseTypeRule.java`,
  `CallMethodRule.java`, `DescribeTableRule.java`,
  `rules/syntax/ReceivingKeywordRule.java`,
  `rules/declarations/ImplicitTypeRule.java`,
  `rulehelpers/SyFieldAnalyzer.java`, `base/ABAP.java`), for the options,
  their defaults and the release requirements.
* The statements the conditions rest on, in the ABAP keyword documentation
  of the latest release: `ABAPCREATE_OBJECT`, `ABAPCREATE_OBJECT_IMPLICIT`,
  `ABAPCREATE_OBJECT_EXPLICIT`, `ABAPCREATE_OBJECT_PARAMETERS`,
  `ABENCONSTRUCTOR_EXPRESSION_NEW`, `ABENNEW_CONSTRUCTOR_PARAMS_CLASS`,
  `ABENNEWS-740-EXPRESSIONS`, `ABENEQUALS_OPERATOR`, `ABAPDATA`,
  `ABAPRAISE_EXCEPTION_CLASS`, `ABAPRAISE_SHORTDUMP`,
  `ABENNEWS-752-EXPRESSIONS`, `ABAPCALL_METHOD_STATIC`,
  `ABAPCALL_METHOD_STATIC_SHORT`, `ABAPCALL_METHOD_METH_IDENT_STAT`,
  `ABAPCALL_METHOD_PARAMETERS`, `ABAPCALL_METHOD_FUNCTIONAL`,
  `ABENEQUALS_RETURN_VALUES`, `ABAPDESCRIBE_TABLE`,
  `ABENDESCRIPTIVE_FUNCTIONS_TABLE`, `ABENITAB_HEADER_LINE`,
  `ABENSYSTEM_FIELDS`, `ABAPTYPES_IMPLICIT`, `ABAPDATA_SIMPLE`,
  `ABAPCONSTANTS`, `ABAPSTATICS`, `ABAPCLASS-DATA`,
  `ABENDECLARATION_WRONG_LENGTH`, `ABENBUILTIN_TYPES_CHARACTER`,
  `ABENBUILTIN_TYPES_BYTE`, `ABENBUILTIN_TYPES_NUMERIC`, `ABAPTYPES_ENUM`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-010 | `CREATE_OBJECT` | 523 / 512 | 1,847 | 800 | `not-local` 844, `loop-or-try` 104, `used-before` 94, `chain` 2, `macro-body` 2, `dynamic-assign` 1 |
| ABAP-FIX-011 | `RAISE_TYPE` | 137 / 135 | 706 | 687 | `macro-body` 19 |
| ABAP-FIX-012 | `CALL_METHOD` | 73 / 73 | 303 | 168 | `exporting` 123, `macro-body` 12 |
| ABAP-FIX-013 | `RECEIVING_KEYWORD` | 20 / 20 | 58 | 18 | `not-local` 18, `in-try` 14, `field-symbol` 4, `comment` 3, `macro-body` 1 |
| ABAP-FIX-014 | `DESCRIBE_TABLE` | 9 / 9 | 25 | 25 | none |
| ABAP-FIX-015 | `IMPLICIT_TYPE` | 97 / 97 | 172 | 172 | none |

The keys not listed are expected at 0, with origami run with
`abap_release = "7.58"`. Every difference is a statement only ABAP Cleaner
changes, or (`exporting`) changes further; origami changes no statement
that ABAP Cleaner leaves. For ABAP-FIX-015 the one element with a leading
zero in the corpus is left by both.

Not verified:

* The release from which the functional call with `IMPORTING` and
  `CHANGING` (ABAP-FIX-013), the function `lines( )` (ABAP-FIX-014) and the
  addition `LENGTH` (ABAP-FIX-015) exist. The documentation of the latest
  release does not date them; the rules follow ABAP Cleaner, which requires
  no release for them.
* ABAP-FIX-010 assumes that no macro defined in another file and no
  enhancement implementation reads the local target; the file does not show
  either.
* ABAP-FIX-011 rests on the documentation's statement that an exception
  class whose instance constructor raises an exception it does not handle
  "should never occur".
* ABAP-FIX-013: when the actual parameter of `RECEIVING` is resolved; the
  documentation does not say, which is why field symbols and selectors are
  excluded.
* ABAP-FIX-014: whether `DESCRIBE TABLE … LINES` and the assignment of
  `lines( )` raise the same exception when the target cannot take the
  number (an `int1` target for more than 255 lines).

### ABAP-FIX-016 to ABAP-FIX-021: ABAP Cleaner side

ABAP-FIX-016, 017, 020 and 021 are implemented, their origami side is in the
sections above and in the table at the top of this section;
ABAP-FIX-018 and 019 were not planned then and are specified since
2026-12-02 ("ABAP-FIX-018 and ABAP-FIX-019: ABAP Cleaner side"). What was
run on 2026-11-30, for the specification:

* ABAP Cleaner 1.29.2, each of the six rules alone with its default options
  and no release restriction, on the 1,964 `.abap` files of the corpus, as
  for ABAP-FIX-004 to 015; the statements it changes counted with the same
  splitter, paired one to one between input and output.
* The patterns of ABAP-FIX-016, 017, 020 and 021, reimplemented on tokens
  for this experiment (outside the repository, with an approximation of
  origami's lexer and statements, repeated passes for ABAP-FIX-021), over
  the 1,920 files of `corpus/manifest.toml`, compared statement by
  statement with ABAP Cleaner's output. This gives the counts per key in
  the sections; they are simulation numbers, and `fix-compare` will count
  again.
* The cases the sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone): the order of the additions, a pragma and a
  comment among them; `exp` first in every method group, a call moved across
  a variable, `CALL METHOD` left; `assert_true( act = lv_flag tol = 1 )` and
  `assert_subrc( tol = 1 )`; trailing blanks, escapes, text symbols, `&`,
  ABAP SQL, a chain over two lines, templates of control characters; `VALUE`
  with `BASE`, `FOR`, an outside assignment between rows, a commented-out
  row, literals in another letter case. The examples before and after went
  through abaplint 2.120.112, which reads each "before" and "after" as the
  same statement type (`ClassDefinition`, `Call`, `Move`), and also parses
  `VALUE #( FOR i = 1 UNTIL i > 2 a = i b = 1 ( ) ( ) )`, ABAP Cleaner's
  output behind `FOR`.
* origami 0.5.0 (`format`), to confirm that it joins a concatenation over
  two lines into one when it fits (the reason ABAP-FIX-020 does not work
  line by line).
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/declarations/ClassDefinitionRule.java`,
  `rules/commands/AssertParameterOrderRule.java`,
  `AssertEqualsRuleBase.java`, `AssertEqualsBooleanRule.java`,
  `AssertEqualsSubrcRule.java`, `rules/syntax/StringTemplateRule.java`,
  `ValueStatementRule.java`), for the options, their defaults and the
  release requirements.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABAPCLASS_OPTIONS`, `ABAPCLASS_FOR_TESTING`,
  `ABAPCLASS_FOR_BEHAVIOR_OF`, `ABENCLASS_FOR_EVENTS`, `ABAPCLASS_SHORTREF`,
  `ABENSYNTAX_CONVENTIONS`, `ABENCREATE_SIMPLE_DATA_ABEXA`,
  `ABAPCALL_METHOD_PARAMETERS`, `ABENTYPING_ARITH_EXPR`,
  `ABAPCLASS-METHODS_CONSTRUCTOR`, `ABAPMETHODS_TESTING`,
  `ABAPCALL_METHOD_STATIC_SHORT`, `ABENUSE_ACTUAL_PARAMETERS_GUIDL`,
  `ABENNEWS-71-STRING_PROCESSING`, `ABAPCOMPUTE_STRING`,
  `ABENSTRING_OPERATORS`, `ABENSTRING_TEMPLATES`,
  `ABENSTRING_TEMPLATES_LITERALS`, `ABENSTRING_TEMPLATES_EXPRESSIONS`,
  `ABENSTRING_TEMPLATES_PREDEF_FORMAT`, `ABENSTRING_EXPR_PERFO`,
  `ABENSQL_STRING`, `ABENLINE_WIDTH_GUIDL`,
  `ABENVALUE_CONSTRUCTOR_PARAMS_ITAB`, `ABENVALUE_CONSTRUCTOR_PARAMS_LSPC`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-016 | `CLASS_DEFINITION` | 286 / 272 | 403 | 403 | none |
| ABAP-FIX-017 | `ASSERT_PARAMETER_ORDER` | 225 / 215 | 4,636 | 3,804 | `side-effect` 832 |
| ABAP-FIX-018 | `ASSERT_EQUALS_BOOLEAN` | 63 / 61 | 324 | see below | |
| ABAP-FIX-019 | `ASSERT_EQUALS_SUBRC` | 8 / 8 | 55 | see below | |
| ABAP-FIX-020 | `STRING_TEMPLATE` | 207 / 199 | 828 | 461 | `text-only` 183, `call` 105, `long` 40, `multi-line` 17 (and 71 statements only origami rewrites), `can-fail` 16, `comment` 2, `embedded` 2, `out-of-scope` 1, `macro-body` 1 |
| ABAP-FIX-021 | `VALUE_STATEMENT` | 28 / 28 | 127 | 110 | `call` 9, `expression-value` 7, `comment` 1 |

The keys not listed are expected at 0. Every difference is a statement only
ABAP Cleaner changes, except the 71 of `multi-line`, which only origami
changes. The 1,964 files include the 44 that `corpus/manifest.toml` does not
take.

Not verified:

* ABAP-FIX-017: that the parameters of one addition may be written in any
  order. The documentation assigns them by name and states that "The order
  of the additions is fixed", but says nothing about the order within one;
  the corpus, abaplint and ABAP Cleaner use both orders.
* ABAP-FIX-016: that no addition of `CLASS … DEFINITION` has a meaning that
  depends on its position. The documentation describes each addition on
  its own and calls the order of its diagrams "syntactically correct", but
  does not say that the order is free (apart from `FRIENDS`, which must be
  last).
* ABAP-FIX-020: whether a character below U+0020 may stand in the literal
  text of a template (the rule leaves such literals), and the order in which
  `&&` evaluates its operands (the rule does not depend on it).
* ABAP-FIX-021: the release from which the short form of `VALUE` exists;
  the rule follows ABAP Cleaner, which requires none. Whether a data object
  after an outside `=` is read once or for each row; the rule rests on the
  documented "same semantics" for data objects and excludes code.
* ABAP-FIX-018 and 019: see "ABAP-FIX-018 and ABAP-FIX-019: ABAP Cleaner
  side".

### ABAP-FIX-018 and ABAP-FIX-019: ABAP Cleaner side

ABAP-FIX-018 and 019 are implemented; their origami side is in the sections
above. They rest on
`CL_ABAP_UNIT_ASSERT` (section "Rules that rest on a released SAP class");
R1 and T1 to T11 there were run on 2026-12-02 ("Results" there). What was
run on 2026-12-02, for the specification:

* ABAP Cleaner 1.29.2 (the VS Code extension's binaries, through its Java
  API, `Compare rule` of `scripts/abap-cleaner-compare/Compare.java`), each
  of the two rules alone with its default options, on the 1,920 files of
  `corpus/manifest.toml`; it fails on 29 of them, as for the other rules.
* The two patterns, reimplemented on tokens for this experiment (outside
  the repository, with an approximation of origami's lexer and
  statements), over the same files, compared statement by statement with
  ABAP Cleaner's output, comments and letter case ignored. Every statement
  ABAP Cleaner changes is one of these two rules' calls, and ABAP Cleaner
  changes no statement in a macro body on the corpus. The counts are
  simulation numbers.
* The cases the two sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone): `EXPORTING` before the parameters (it
  writes `assert_subrc( EXPORTING )` when no parameter is left), a comment
  line and an end-of-line comment on `exp`, a pragma among the parameters,
  `ignore_hash_sequence` and `symsg` (kept), `msg = get_msg( )` (kept, the
  call rewritten), `exp = lc_rc` and `exp = sy-subrc` (rewritten), `abap_undefined`,
  `space` and `'X'` as `exp` (left), a call with a result, `CALL METHOD`
  and a chain (left), upper case (written in lower case), a macro body
  (`ASSERT_EQUALS_BOOLEAN` rewrites it).
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/commands/AssertEqualsRuleBase.java`, `changeAssert`, lines 24 to
  73; `AssertEqualsBooleanRule.java`, lines 60 and 72 to 99;
  `AssertEqualsSubrcRule.java`, lines 58 and 70 to 109): the token pattern
  `cl_abap_unit_assert=>assert_equals(`, any tokens, `exp = abap_true` (or
  `abap_false`, or `act = sy-subrc`) on the first token of a statement, and
  no other condition.
* The documentation the sections rest on: the ABAP keyword documentation
  of the latest release, topics `ABAPMETHODS_TESTING`,
  `ABAPCALL_METHOD_STATIC_SHORT`, `ABAPCALL_METHOD_PARAMETERS`,
  `ABAPMETHODS_PARAMETERS`, `ABENTYPING_CHECK_GENERAL`,
  `ABENTYPING_LITERALS`, `ABENTYPING_ARITH_EXPR`,
  `ABENUSE_ACTUAL_PARAMETERS_GUIDL`, `ABENSYSTEM_FIELDS`; SAP Help, ABAP
  platform 2025 FPS02, "Methods of Class CL_ABAP_UNIT_ASSERT" and "Test
  Scenario Create + Validation"; the API release state of the class.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-018 | `ASSERT_EQUALS_BOOLEAN` | 63 / 61 | 324 | 149 (35 files) | `act-expression` 172, `act-generic` 3 |
| ABAP-FIX-019 | `ASSERT_EQUALS_SUBRC` | 8 / 8 | 55 | 55 (8 files) | none |

The keys not listed are expected at 0. Every difference is a statement
only ABAP Cleaner changes. The 1,964 files are those of `rules.tsv`.

Results, 2026-12-02, with the implementation (the three proofs of ADR 0001):

* `cargo xtask fix-oracle` over the 1,920 files: 149 rewrites by
  ABAP-FIX-018 in 35 files and 55 by ABAP-FIX-019 in 8 files, as above; both
  keep the statement type (`Call`), 28,455 rewrites with all thirty-eight
  rewrite rules together, abaplint compares 1,410 files and 6,098 outputs;
  0 problems, and 0 for the warning rules and the CDS rule.
* `cargo xtask fix-compare`: ABAP Cleaner changes 61 files with
  ABAP-FIX-018 and origami 35; 175 statements differ, `act-expression` 172
  and `act-generic` 3, as expected, and the other keys count 0; the 149
  statements origami rewrites are the ones ABAP Cleaner rewrites the same
  way. For ABAP-FIX-019 both change the same 8 files, no statement differs.
  0 unexplained. The keys are read from the tokens in
  `xtask/src/fix_classify/p7.rs`, with unit tests.
* `cargo xtask stress 20000` with 25 odd seeds from 1 to 49 (500,000 mutated
  inputs): no failure, no input that is not idempotent, and no W005 of
  ABAP-FIX-018 or 019. The W005 that the seeds show (37 inputs) belong to
  ABAP-FIX-022 (32), 025 (1), 028 (1), 009 (2, seeds 45 and 47) and 027 (1,
  seed 47); on mutated input the checks of those rules withdraw a rewrite and
  the file is kept as written.

Not verified:

* From which release `ASSERT_TRUE`, `ASSERT_FALSE` and `ASSERT_SUBRC`
  exist. The keyword documentation does not date them; the rules follow
  ABAP Cleaner, which requires no release.
* That a class's later release keeps the properties U2 to U6; the tests
  hold for the release they ran on.
* ABAP-FIX-018: a declaration of `abap_true` or `abap_false` that the file
  does not hold (another include of the program, an attribute of a
  superclass, an interface constant reached through an alias declared
  elsewhere, a macro defined elsewhere). Condition 9 sees only the file.

### ABAP-FIX-022 to ABAP-FIX-026: ABAP Cleaner side

These rules and the chain forms of ABAP-FIX-004 and 005 are implemented;
their origami side is in the sections above and in the table at the top of
this section. They need engine stage E2 (section "Edits"), so `cargo xtask
fix-oracle` compares abaplint's statement types per statement group instead
of one to one. What was run on 2026-12-01, for the specification:

* ABAP Cleaner 1.29.2, each of the five rules alone with its default
  options and no release restriction, on the 1,964 `.abap` files of the
  corpus; `MOVE_TO` and `ADD_TO_ETC` once more on the chains as snippets.
* The patterns of the five sections, reimplemented on tokens for this
  experiment (outside the repository, with an approximation of origami's
  lexer, statements and blocks), over the 1,920 files of
  `corpus/manifest.toml`, compared with ABAP Cleaner's output per block of
  changed statements, since a statement can become none or several. The
  comparison ignores comments; ABAP Cleaner's comment-only changes
  (`end-of-procedure`) were counted from its output. The counts are
  simulation numbers; `fix-compare` will count again. For ABAP-FIX-025, 40
  of the 3,345 statements stand in a block together with a structure chain
  that origami leaves, and were compared by their own output only.
* The cases the sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone): `...`, `x = 1..`, `:,.`; a final local
  class, an empty class, a section with a comment line, a non-final global
  class; `CLEAR` of variables with and without `VALUE`, of a parameter, of a
  structure assigned next, at the end of a method; a declaration chain with
  comments, with a structure, with a pragma after a comma, `CLEAR:`; a
  multiple assignment with a call as source; `MOVE:` and `ADD:` chains,
  with a comment behind a comma. The examples before and after went
  through abaplint 2.120.112, which reads each as the expected statement
  type (`Move`, `Add`, `Data`, `MethodDef`, `Clear`, `Public`, `Empty` for a
  lone period) and `:,.` as an unknown statement.
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/syntax/EmptyCommandRule.java`, `EqualsSignChainRule.java`,
  `rules/declarations/EmptySectionsInClassDefRule.java`,
  `NeedlessClearRule.java`, `ChainRule.java`,
  `rulebase/RuleForDeclarations.java`, `rules/commands/MoveToRule.java`,
  `AddToEtcRule.java`), for the options, their defaults and the conditions.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABENABAP_STATEMENTS`, `ABENCHAINED_STATEMENTS`,
  `ABENCHAINED_STATEMENTS_GUIDL`, `ABAPCLASS_DEFINITION`,
  `ABAPCLASS_OPTIONS`, `ABAPCLEAR`, `ABAPDATA`, `ABAPCALL_METHOD_PARAMETERS`,
  `ABAPMOVE_MULTIPLES`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-022 | `EMPTY_COMMAND` | 17 / 17 | 148 | 105 | `comment` 15, `glued` 28 |
| ABAP-FIX-023 | `EMPTY_SECTIONS` | 236 / 235 | 353 | 332 | `include-warning` 21 |
| ABAP-FIX-024 | `NEEDLESS_CLEAR` | 16 / 16 | 14, and 9 comments | 14 | `end-of-procedure` 9 |
| ABAP-FIX-025 | `DECLARATION_CHAIN` | 716 / 715 | 3,449 | 3,345 | `structure` 97, `complex` 6 (one statement not mapped) |
| ABAP-FIX-026 | `EQUALS_SIGN_CHAIN` | 5 / 5 | 6 | 6 | none |
| ABAP-FIX-004, chains | `MOVE_TO` | | 8 | 7 | `chain` 1 |
| ABAP-FIX-005, chains | `ADD_TO_ETC` | | 7 | 7 | none |

The keys not listed are expected at 0. Every difference is a statement only
ABAP Cleaner changes; origami changes no statement that ABAP Cleaner
leaves.

Not verified:

* ABAP-FIX-022: a statement of a lone period is not described in the
  documentation; the rule rests on such a statement having no token that
  could act. abaplint does not parse `:,.`.
* ABAP-FIX-022, condition 3: whether ABAP reads a period glued to the
  token after it (`.lv_x = 2.`) is not documented. ABAP Cleaner removes
  such a period (`glued`); origami leaves it either way. A test for the
  owner's system: if the syntax check accepts this program and it writes
  2, a period glued to the next token is valid ABAP.

  ```abap
  REPORT z_glued_period.
  DATA lv_x TYPE i.
  lv_x = 1.
  " a comment line
  .lv_x = 2.
  WRITE lv_x.
  ```
* ABAP-FIX-023: the two exclusions for global classes are ABAP Cleaner's
  (a message of the syntax check and an ADT error it quotes), not the
  documentation's; whether a global final class may omit both sections in
  every system is not documented either, and the rule follows ABAP Cleaner.
* ABAP-FIX-024 assumes, as ABAP-FIX-010, that no enhancement implementation
  inserted at the start of a procedure sets the variable.

### ABAP-FIX-027 to ABAP-FIX-031: ABAP Cleaner side

These rules are implemented; their origami side is in the sections above and
in the table at the top of this section. ABAP-FIX-027, 028, 030 and 031 need
engine stage E2b (section "Edits"), ABAP-FIX-029 none. What was run on
2026-12-01, for the specification:

* ABAP Cleaner 1.29.2, each of the five rules alone with its default
  options and no release restriction, on the 1,964 `.abap` files of the
  corpus.
* The patterns of the five sections and N(c), reimplemented on tokens for
  this experiment (outside the repository, with an approximation of
  origami's lexer, statements and blocks), over the 1,920 files of
  `corpus/manifest.toml`. ABAP-FIX-027 to 029 were compared with ABAP
  Cleaner's output per block of changed statements, as for ABAP-FIX-022 to
  026; ABAP-FIX-030 and 031 per `IF` statement, the k-th `IF` of the input
  with the k-th of each output (both rewrites keep the number of `IF`s), a
  block counting as rewritten when its `IF` is followed by `CONTINUE.` or
  `RETURN.` and `ENDIF.`. The comparison ignores comments and blank lines;
  the counts are simulation numbers, and `fix-compare` will count again.
  ABAP-FIX-030 and 031 were also run with the thresholds 6 and 10 (section
  ABAP-FIX-030) and repeated on their own output, which they left.
* The cases the sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone): `CHECK` in a loop with a comparison with
  `abap_true`, `NOT IN`, `BETWEEN`, `NOT … IS INITIAL`, a predicative call,
  `AND`, `CP`; `CHECK` behind a declaration and behind an assignment, in a
  `CLEANUP` block, in `START-OF-SELECTION`; `EXIT` in a `DO` loop, in a
  `FORM` and in `START-OF-SELECTION`; an `IF` block of ten statements at a
  loop end, and nested `IF` blocks at a method end, of which ABAP Cleaner
  rewrote only the outer one (the inner one is below 50 percent). The
  outputs of the examples went through abaplint 2.120.112, which reads them
  as `If`, `Continue`, `Return` and `EndIf`.
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/commands/CheckStatementRuleBase.java`, `CheckInLoopRule.java`,
  `CheckOutsideLoopRule.java`, `ExitOutsideLoopRule.java`,
  `IfBlockRuleBase.java`, `IfBlockAtLoopEndRule.java`,
  `IfBlockAtMethodEndRule.java`, `rulehelpers/LogicalExpression.java`,
  `NegationStyle.java`, `base/ABAP.java`), for the options, their defaults
  and the negation.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABAPCHECK_LOOP`, `ABAPCHECK_PROCESSING_BLOCKS`,
  `ABAPCONTINUE`, `ABAPEXIT_PROCESSING_BLOCKS`, `ABAPRETURN`, `ABAPCLEANUP`,
  `ABENLOGEXP`, `ABENLOGEXP_NOT`, `ABENLOGEXP_BRACKET`,
  `ABENLOGEXP_ANY_OPERAND`, `ABENOBSOLETE_LOGEXP_OP`, `ABENLOGEXP_STRINGS`,
  `ABENLOGEXP_INITIAL`, `ABENLOGEXP_BOUND`, `ABENLOGEXP_ASSIGNED`,
  `ABENLOGEXP_SUPPLIED`, `ABENLOGEXP_INSTANCE_OF`,
  `ABENLOGEXP_SELECT_OPTION`, `ABENLOGEXP_IN_SHORT_FORM`,
  `ABENLOGEXP_BETWEEN`, `ABENPREDICATIVE_METHOD_CALLS`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Statements or blocks it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-027 | `CHECK_IN_LOOP` | 40 / 40 | 69 | 55 | `abap-bool` 6, `de-morgan` 5, `chain` 3 |
| ABAP-FIX-028 | `CHECK_OUTSIDE_LOOP` | 25 / 25 | 80 | 76 | `abap-bool` 2, `de-morgan` 1, `chain` 1 |
| ABAP-FIX-029 | `EXIT_OUTSIDE_LOOP` | 11 / 11 | 40 | 40 | none |
| ABAP-FIX-030 | `IF_BLOCK_AT_LOOP_END` | 36 / 36 | 58 blocks | 35 | `line-count` 18 (and 8 blocks only origami rewrites), `de-morgan` 3, `abap-bool` 1, `comment` 1 |
| ABAP-FIX-031 | `IF_BLOCK_AT_METHOD_END` | 82 / 82 | 151 blocks | 103 | `line-count` 26 (and 22 blocks only origami rewrites), `de-morgan` 14, `abap-bool` 7, `comment` 1 |

The keys not listed are expected at 0. Every difference is a statement or
block only ABAP Cleaner changes, or changes in another way (the negation),
except the blocks of `line-count` only origami rewrites.

With E2b, `cargo xtask fix-oracle` compares abaplint's statement types per
statement group (as with E2), and allows these changes in the run of the
rule and in the run with all rules: ABAP-FIX-027 a `Check` that becomes
the group `If`, `Continue`, `EndIf`; ABAP-FIX-028 a `Check` that becomes
`If`, `Return`, `EndIf`; ABAP-FIX-029 an `Exit` that becomes a `Return`;
ABAP-FIX-030 and 031 an `If` that becomes `If`, `Continue` or `Return`,
`EndIf`, and an `EndIf` with an empty group. The statements between a
re-closed `IF` and its removed `ENDIF` keep their types. In addition,
`fix-oracle` has to verify that abaplint's block structure of the output
pairs each re-closed `IF` with the new `ENDIF` of its group.

Not verified:

* That the size comparisons of line 4 of "Negated conditions" are total:
  that `a < b` is false exactly when `a >= b` is true, for every pair of
  types the comparison rules allow. `ABENLOGEXP_ANY_OPERAND` defines each
  operator by the values compared, and ABAP Cleaner relies on the same; the
  documentation does not state the complement in so many words.
* Whether a `CHECK` or `EXIT` inside a loop inside a `CLEANUP` block, or a
  `CONTINUE` there, may leave the block; the rules leave every statement in
  a `CLEANUP` block.
* ABAP-FIX-028 and 029 assume that no macro defined in another file and no
  include opens or closes a loop around the statement.

### ABAP-FIX-032 to ABAP-FIX-037: ABAP Cleaner side

ABAP-FIX-032, 033 and 034 are implemented; they need engine stage E3
(section "Edits"), and their origami side is in the sections above and in
the table at the top of this section. ABAP-FIX-035 to 037 are not planned.
What was run on 2026-12-01, for the specification:

* ABAP Cleaner 1.29.2, each of the six rules alone with its default
  options and no release restriction, on the 1,964 `.abap` files of the
  corpus. Its changes were counted per line (a comment rule changes
  lines, not statements).
* The patterns of ABAP-FIX-032 to 034, reimplemented for this experiment
  (outside the repository, with an approximation of origami's lexer,
  comments, statements and blocks), over the 1,920 files of
  `corpus/manifest.toml`, compared line by line with ABAP Cleaner's
  output. For ABAP-FIX-032 every `*` line was compared, for ABAP-FIX-033
  every end-of-line comment behind a closer, for ABAP-FIX-034 every
  pseudo comment. ABAP-FIX-033 was also run with 15, 25, 30 and 40
  statements, ABAP-FIX-032 also with ABAP Cleaner's majority instead of
  "no code-like line" (6,823 lines the same, 826 only ABAP Cleaner, 158
  only origami). The counts are simulation numbers; `fix-compare` will
  count again.
* The cases the sections attribute to ABAP Cleaner, as snippets through
  ABAP Cleaner (each rule alone): pseudo comments behind a comma, a
  period, a colon, a `CATCH`, on a line of their own in a `DO` loop, with
  text behind them, with `"#ec` and with a lower-case ID, `CI_SUBRC`,
  `CURS_PERF`; end-of comments that repeat the condition, the loop table,
  a part of an identifier (`" at items`), `"#EC NEEDED` behind `ENDIF`,
  `" x...`; a `*` line of text, one inside a statement, `**** heading
  ****`. The examples went through abaplint 2.120.112, which reads the
  statements before and after as the same types (`Data`, `Move`, `If`,
  `EndIf`) and the pragmas as part of them.
* origami 0.5.0 (`format`) on `VALUE #( ##NO_TEXT` followed by a line
  break, which it keeps (section ABAP-FIX-037).
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/syntax/CommentTypeRule.java`, `EndOfCommentRule.java`,
  `EndOfCommentAction.java`, `PseudoCommentRule.java`,
  `PragmaPositionRule.java`, `rules/declarations/AbapDocLangRule.java`,
  `AbapDocParametersRule.java`, `rulehelpers/CommentIdentifier.java`) and
  the resource `pseudo_comments.txt` of the 1.29.2 plug-in, for the
  options, their defaults, the heuristics and the pairs.
* The output of `ABAP_SLIN_PRAGMAS` (section ABAP-FIX-034) against
  `pseudo_comments.txt` at tag `v1.29.2`, pair by pair, and a plain text
  scan of the 1,920 files of `corpus/manifest.toml` for the 14 IDs whose
  treatment the list changed (`"#EC` in any letter case, one blank, the
  ID, then a blank or the end of the line; the first `"` of a line
  outside `'…'`, `` `…` `` and `|…|`, not origami's lexer): 0 for each.
  The same scan finds the 679 and the 5 of the table for the other IDs.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABENCOMMENT`, `ABENPSEUDO_COMMENT`,
  `ABENPSEUDO_COMMENT_SLIN`, `ABENPSEUDO_COMMENT_CI`,
  `ABENPSEUDO_COMMENT_TEST_CLASS`, `ABENPRAGMA`, `ABENNEWS-71-PRAGMAS`,
  `ABENDOCCOMMENT`, `ABENABAP_DOC_COMMENT_GLOSRY`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | Lines it changes (1,920) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-032 | `COMMENT_TYPE` | 605 / 596 | 7,695 | 5,485 | `code-like` 2,210, `text-heuristic` 68 (only origami) |
| ABAP-FIX-033 | `END_OF_COMMENT` | 54 / 54 | 340 | 338 | `far` 2 |
| ABAP-FIX-034 | `PSEUDO_COMMENT` | 62 / 61 | 684 | 676 | `mid-statement` 3, `several-blanks` 5 |
| ABAP-FIX-035 | `ABAP_DOC_LANG` | 10 / 10 | 16 | not planned | |
| ABAP-FIX-036 | `ABAP_DOC_PARAMETERS` | 19 / 19 | 157 added | not planned | |
| ABAP-FIX-037 | `PRAGMA_POSITION` | 0 / 0 | 0 | not planned | |

The keys not listed are 0. Every difference is a line only ABAP Cleaner
changes, except the 68 lines of `text-heuristic`. The simulation's 7,713,
318 and 684 are replaced by the measured numbers: the lines the lexer reads as
comments and `fix-compare` counts (7,695), the comments removed behind a
closer (340, with the settled reading that the limit holds everywhere but
behind the named closers) and the pseudo comments replaced (684).

What `cargo xtask fix-oracle` can verify for these rules: ABAP-FIX-032 and
033 change no token, so the tokens of input and output are identical and
abaplint reads the same statement types, one to one; ABAP-FIX-034 adds one
`PRAGMA` per pseudo comment, so the tokens are identical apart from the
pragmas, abaplint's statement types stay the same, and the oracle checks
that each new pragma stands directly in front of the period or comma that
the removed pseudo comment followed, and that the number of `"#EC`
comments fell by the number of new pragmas. The comparison with ABAP
Cleaner (`fix-compare`) needs a comparison by comment lines for these
rules, since the statements are unchanged. `fix-compare` does so
(`xtask/src/fix_compare_comments.rs`): it looks up each comment of the input
(a `*` line, an end-of comment behind a closer, a pseudo comment) in both
outputs, counts the comments each tool changes, and gives the ones only one of
them changes the key of the first condition they fail; the lines inside
verbatim regions are no comments for the lexer and are not counted.

Not verified:

* ABAP-FIX-034: the pairs are verified, against the system's own list
  (`ABAP_SLIN_PRAGMAS`); still an assumption is that a pragma hides the
  same messages, in the same positions, as the pseudo comment it
  replaces. The documentation states the replacement
  (`ABENPSEUDO_COMMENT_SLIN`: "corresponding pragmas (`##...`) were
  introduced for all `"#EC...` pseudo comments. These pragmas should be
  used instead of the pseudo comments"; `ABENPRAGMA`: "Pragmas replace
  the previously used pseudo comments to hide warnings from the extended
  program check") and the scope of each (a pseudo comment stands "after a
  statement or a part of a statement" and hides warnings "for a
  particular statement"; a pragma "applies to the current statement, that
  is to the statement that ends at the next `.` or `,`"), but not that the
  two have the same effect at the same place; its only example is
  `"#EC NEEDED` and `##needed`. Also ABAP Cleaner's statements that a
  pseudo comment works only with exactly one blank after `"#EC` and an
  upper-case ID, and that text behind the ID is ignored.
* ABAP-FIX-032: whether the ABAP Workbench or ADT regenerates or reads
  other `*` lines than the generated ones the section names; the test for
  code-like lines is a heuristic, one-sided towards leaving lines.

### ABAP-FIX-038 and ABAP-FIX-039: ABAP Cleaner side

ABAP-FIX-038 and ABAP-FIX-039 are implemented; the numbers in the table
below are those of `cargo xtask fix-compare` and `fix-oracle` (2026-12-02,
"Differences" in the section of each rule); the variants of ABAP-FIX-038 in
the list are the simulation's. ADR 0001 listed
`CAMEL_CASE_NAME` and `TYPO` as "not planned: scope, not proof"; the owner
ordered both on 2026-12-02. What was run on 2026-12-02, for the
specification:

* ABAP Cleaner 1.29.2 (the VS Code extension's binaries, through its Java
  API, a harness like `Compare rule` that keeps letter case), each rule
  alone with its default options and no release restriction, on the 1,964
  `.abap` files of the corpus; it cannot parse 29 of them, as for the
  other rules. Also `CAMEL_CASE_NAME` with `ProcessComments` off
  (the same output), `TYPO` with `ConvertBritishToAmerican` off, and `TYPO`
  with literals kept, no `TODO` lines and no ABAP Doc. `rules.tsv` cannot
  show `CAMEL_CASE_NAME`: it counts letter case as layout (0 files with
  other changes). Changes were counted per name part (038) and per
  corrected word (039), by a line diff of input and output.
* The patterns of ABAP-FIX-038 and 039, reimplemented for this experiment
  (outside the repository, with an approximation of origami's lexer,
  comments and statements, the hash lookup of the tables and the test for
  code-like lines of ABAP-FIX-032), over the 1,891 of the 1,920 files of
  `corpus/manifest.toml` that ABAP Cleaner parses, compared name by name and
  word by word with ABAP Cleaner's output. For ABAP-FIX-038 several
  variants were measured: field names also as heads, of any length (5,345
  names, 4,644 of them only origami, most of them `textid`, `filename`,
  `fieldname` of ABAP structures), field names of any length as components
  (2,089, 1,786 only origami), view names without the sure-match condition
  (561, 255 only origami: `i_country`, `p_url`, `test1`), with `~` columns
  (339, 2 more only origami, none more the same), and the specified one
  (337, 74 only origami). For ABAP-FIX-039 condition 8 was added after
  the measurement of conditions 1 to 7; it leaves no word of the corpus
  that they take. The counts of the variants of ABAP-FIX-038 are simulation
  numbers, from an approximate lexer; the table has those of `fix-compare`
  with the rule (the simulation's first counts for the specified variant were
  `head-field` 377, `short` 106 and `no-context` 74, origami 337). Those of
  ABAP-FIX-039 were counted again by `fix-compare` with the rule: the
  simulation's 91, 9, 6 and 23 were right.
* The cases the sections attribute to ABAP Cleaner, as a snippet through
  ABAP Cleaner (each rule alone): `TYPE i_countrytext-countryname`, `TABLE
  OF i_countrytext`, `SELECT FROM i_countrytext FIELDS country, countryname
  WHERE language = …`, components in lower case, upper case and mixed case
  (`CountryNAME` becomes `CountryName`: `deviation`), `lo_obj->countryname`
  (left), a literal (left), a component in a string template, a variable
  declared as `emailaddress` (left); typos in a `"` line, a `*` line, an
  end-of-line comment, ABAP Doc (corrected), a commented-out assignment `"
  lv_x = adress.` (corrected), a British spelling (corrected), a comment line
  in front of `MESSAGE` and a literal (each a `TODO` line, the text left).
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/prettyprinter/CamelCaseNameRule.java`,
  `CamelCaseContextAllKnownAction.java`,
  `CamelCaseContextWithUnknownAction.java`, `CamelCaseDeviationAction.java`,
  `rulehelpers/CamelCaseNames.java`, `rules/syntax/TypoRule.java`,
  `TypoAction.java`, `rulehelpers/CommentIdentifier.java`,
  `TextReader.java`) and the resources `camel_case_field_names.txt`,
  `camel_case_view_names.txt`, `frequent_typos_english.txt`,
  `frequent_british_english.txt`, `frequent_words_english.txt`,
  `frequent_words_german.txt` and `grammar.txt`, for the options, their
  defaults, the lookup and the word lists.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABENLOWER_UPPER_CASE_GUIDL`,
  `ABENNAMING_CONVENTIONS`, `ABENCDS_GENERAL_SYNTAX_RULES`,
  `ABENCDS_DEFINE_VIEW_ENTITY`, `ABENBDL_GENERAL_SYNTAX_RULES`,
  `ABAPCALL_TRANSFORMATION`, `ABAPDEFINE`, `ABENMACRO_INCLUDE`,
  `ABENCOMMENT`, `ABENDOCCOMMENT`, `ABENPSEUDO_COMMENT`.

| Rule | ABAP Cleaner rule | Files it changes (1,964 / 1,920) | What it changes (1,891 files) | Same in origami | Expected differences |
|---|---|---:|---:|---:|---|
| ABAP-FIX-038 | `CAMEL_CASE_NAME` | 39 / 39 | 790 name parts | 263 (origami 328, in 41 files) | `head-field` 414, `short` 69, `view-not-sure` 43, `deviation` 1; `no-context` 65 (only origami) |
| ABAP-FIX-039 | `TYPO` | 75 / 73 | 106 words in comments, 23 `TODO` lines | 91 (origami 91, in 91 comments in 51 files) | `code-like` 9, `british` 6, `literal-todo` 23 lines |

The keys not listed are 0. ABAP-FIX-039 corrects no word that ABAP Cleaner
leaves; ABAP Cleaner's language test took every comment origami corrects
as English. ABAP Cleaner corrects no ABAP Doc on the corpus and adds no
`TODO` line in front of `MESSAGE`; all 23 `TODO` lines are for literals
(`'A problem occured when reading the file'(001)`, and `french` in
`'quail_with_french_salad…'`, where `_` separates words in a literal).

**Results of ABAP-FIX-038** (the rule on the corpus, 2026-12-02, ABAP
Cleaner 1.29.2). `cargo xtask fix-oracle`: 327 rewrites of the rule on the
1,920 ABAP files, 0 problems (class `CASE_ONLY`); no rewrite of the rule is
withdrawn (no W005 from ABAP-FIX-038 on the corpus, nor on 21 odd seeds of
`cargo xtask stress 20000`, 420,000 mutated inputs). `cargo xtask
fix-compare`: ABAP Cleaner changes 790 name parts in 39 files, origami 328 in
41 files, 263 parts the same; 0 unexplained. Only ABAP Cleaner: `head-field`
414, `short` 69, `view-not-sure` 43, `deviation` 1, `comment` 0,
`custom-names` 0 (527 together, as in the simulation); only origami:
`no-context` 65. The sum agrees with the simulation, the split does not:
`fix-compare` tests the keys in the order `deviation`, then for a head
`view-not-sure` and `head-field`, for a component `short`, so that a short
field name as the first part of a word (`price`, `agency` in the rows of
`VALUE`) is `head-field`; 37 parts that the simulation counted as `short` are
`head-field` here. origami changes 328 parts, not 337, so `no-context` is 65,
not 74; no rewrite was withdrawn. The 9 parts are the entity paths of the
form `/dmo/i_agencytp\\/dmo/zz_review`, in one file (lines 75, 84 to 87, 186,
187, 259 and 260 of `abap-platform-refscen-flight/src/reuse/agency/rev/
#dmo#zz_bp_x_review_r_agencytp.clas.testclasses.abap`): the lexer reads such
a path as one `WORD` with a `\`, which condition 2 does not admit in a name
part, and the simulation's lexer cut it at the `\`. A scan of the corpus
with a regular expression for names, run against the rule's output, finds
no other part that the specification takes and the rule leaves.

**Data taken from ABAP Cleaner.** Three resources of the plug-in at tag
`v1.29.2`, committed to `crates/origami_fix/data/` next to
`abap_slin_pragmas.tsv`, each with one first line that starts with `#` and
names the source (repository, tag, path), `SPDX-License-Identifier:
Apache-2.0`, the copyright line of ABAP Cleaner ("2023 SAP SE or an SAP
affiliate company and ABAP cleaner contributors", `REUSE.toml`) and what
was changed:

| File | Source | Lines | Size | Changed |
|---|---|---:|---:|---|
| `abap_cleaner_field_names.txt` | `camel_case_field_names.txt` | 219,442 + 1 | about 3.7 MB (1.6 MB compressed) | the three header lines replaced by the `#` line |
| `abap_cleaner_view_names.txt` | `camel_case_view_names.txt` | 159,191 + 1 | about 2.7 MB (1.2 MB compressed) | the same |
| `abap_cleaner_typos.tsv` | `frequent_typos_english.txt` | 617 + 1 | 12,321 bytes | the 106 lines without a correction left out |

The name tables cannot be stored more readably: they hold hashes, not
names. A file per table keeps an update a copy and a replacement of the
header. Apache-2.0 (section 4) requires a copy of the licence, the
copyright notice and a note on modified files: `LICENSE-APACHE` is in the
repository, the `#` lines carry the notice and the note, and
`THIRD_PARTY_NOTICES.md` gets a section for the three files, which also
corrects its sentence "No source code was copied" (data is taken over;
code is not). The files are under Apache-2.0 only, while origami is "MIT
OR Apache-2.0" (decided below).

**Keeping the data current.** The files belong to the version of ABAP
Cleaner that `fix-compare` runs (now 1.29.2). When that version changes,
the three files are taken from the new tag by an `xtask` step (to be
written with the rules), which also checks what this document relies on:
the header numbers (technical version at most what the reader supports,
entry count equal to the lines), 1 to 16 lower-case hexadecimal digits
per line (leading zeros dropped, as `Long.toHexString` writes them), unique
hashes, a length bit between 1 and 30; none of the words in upper case in
`grammar.txt` or their parts between hyphens is known in the view table
with a sure spelling, or in the field table with a sure spelling of 11 or
more characters, other than `ERRORMESSAGE` (ABAP-FIX-038, "Why the
conditions"); no correction is a key of the typo table, whole or word by
word, and no key is in `frequent_words_german.txt` or
`frequent_words_english.txt` (ABAP-FIX-039). Then `fix-compare` runs again
and the counts above are updated. ABAP Cleaner's names are refreshed by its
maintainers from SAP's catalogue; nothing else updates them.

What `cargo xtask fix-oracle` verifies: ABAP-FIX-038 changes the letter
case of `WORD` tokens only. `fix-oracle` has the class `CASE_ONLY` for it
(`xtask/src/fix_oracle.rs`, next to `COMMENTS_ONLY`). In the rule's own
run, the tokens of input and output, comments left out, must be equal:
words compared without regard to letter case, literals and string
templates compared exactly. abaplint's statement types are then compared
one to one, as for every run that keeps the statements. The class is in
place and applies as soon as the rule is registered; it needs nothing from
the rule. ABAP-FIX-039 changes no token (`COMMENTS_ONLY`, as ABAP-FIX-032
and 033).

`fix-compare` needed two additions, which belonged to the rules' work, and
both are written: for ABAP-FIX-038 a comparison that keeps letter case, by
name part, with the keys of "Differences from ABAP Cleaner 1.29.2" (the
comparison of the other rules removes letter case, so it cannot see this
rule's changes); and for ABAP-FIX-039 a comparison by comment and word, as
`fix_compare_comments.rs` does for ABAP-FIX-032 to 034, with ABAP Cleaner's
added `TODO` lines counted as `literal-todo` or `message-todo`. The first,
`xtask/src/fix_compare_names.rs`, pairs the tokens of the input, of the
rule's output and of ABAP Cleaner's output, all three as written (not
formatted: the formatter would lower the words without a lower-case letter in
the output of one tool and not in the other), splits each `WORD` at `-` and
counts the parts that a tool changes. For ABAP Cleaner that is any part whose
letters differ from the input; for origami a part that stands in mixed case
in the output, since the rule's spelling always does, while the parts of a
word in upper case that it writes in lower case are no change of a name. A
part that only ABAP Cleaner changes gets the first fitting key, tested from
the committed tables and the definitions of "Data", not by the rule's code:
`deviation` for a part in mixed case in the input, for the head `view-not-sure`
when the view table spells it without a sure match and `head-field` when the
field table does, for a component `short` when the field table spells it with
fewer than 11 characters or without a sure match; a change in a comment
(`ProcessComments`) is `comment`. A part that only origami changes is
`no-context`; a part both change differently, and every part that fits no
key, is unexplained. The second is written: each comment of the input is paired with the comment at its
place in both outputs (ABAP Cleaner's `TODO` lines left out first), the
words of the comment are read anew (not by the rule's code), and the words
that a tool changes are found by aligning the words of input and output.
A word that only ABAP Cleaner changes gets the first fitting key: `abap-doc`
for a comment that starts with `"!`, `british` for a word of the pairs of
ABAP Cleaner's `frequent_british_english.txt` (which `fix-compare` reads
from its plug-in), `code-like` for a comment that condition 3 of
ABAP-FIX-039 takes as code; a word that only origami changes is
`not-english`; a word both change differently is unexplained.

Decided by the owner (2026-12-02): the data stays in `origami_fix`, and the
crate's `license` field is `(MIT OR Apache-2.0) AND Apache-2.0`: its code
is under "MIT OR Apache-2.0" as before, the data files taken from ABAP
Cleaner are under Apache-2.0 only. The other crates keep "MIT OR
Apache-2.0".

Also decided on 2026-12-02 (owner and coordinator). The data, the
conversion, the feature and the check of ABAP-FIX-038 came with PR #236;
the rest comes with the rule.

* **Size.** The two name tables add about 6.4 MB to the repository as text
  and about 2.8 MB to the published crate. The program does not include
  them as text: `build.rs` of `origami_fix` converts each into
  `$OUT_DIR/abap_cleaner_field_names.bin` and
  `$OUT_DIR/abap_cleaner_view_names.bin`. Each holds the table's values
  as unsigned 64-bit numbers, 8 bytes each in little-endian byte order,
  sorted in ascending order (so by hash, as an unsigned 32-bit number); a
  lookup is a binary search. The two files hold 378,633 values, about 3.03
  MB together. `build.rs` stops the build when a line is no value, a hash
  is listed twice, a length bit is not between 1 and 30, or a table has
  another number of values than above.
* **Playground.** ABAP-FIX-038 is not in the WebAssembly build. The tables,
  the check and the rule are behind the cargo feature `cds-names` of
  `origami_fix`. `origami_cli` and `xtask` turn it on; `origami_core` and
  `origami_wasm` do not, so the CLI has the rule and the playground does
  not. Measured: the playground's Fix module is 2.70 MB without the
  feature and would be 5.74 MB with it; the release `origami` binary grows
  by 3.06 MB with it.
* **Registration.** The rule is registered behind the same feature as its
  check: `#[cfg(feature = "cds-names")]` on its `mod` line and on its entry
  in `RULES`, as on the check's in `CHECKS`. Its note text needs no
  feature.
* **Tests.** `origami_fix` takes itself as a dev-dependency with
  `cds-names`, so its own tests always include ABAP-FIX-038. The tests that
  list the rules must give the same result whether a crate is tested alone
  or with the workspace (where the CLI turns the feature on). With the
  rule, `origami_core` takes `origami_fix` with `cds-names` as a
  dev-dependency, and the test of `origami_wasm` that counts the rules
  computes its expected count from whether the registry holds
  ABAP-FIX-038.
* **Names outside CDS.** ABAP-FIX-038 changes a name wherever the tables
  know it, also in structures that are not CDS (`outlinelevel` of
  abap2xlsx becomes `OutlineLevel`; 74 names on the corpus that ABAP
  Cleaner leaves). Accepted: safe, and ABAP Cleaner warns of the same.

Open for the owner:

* ABAP-FIX-039 and British spellings: ABAP Cleaner converts them by
  default. The first version has no per-rule options ("Configuration"); the
  rule corrects typos only. Converting would need an option (and the 34
  pairs of `frequent_british_english.txt` committed as a fourth file).

Not verified:

* ABAP-FIX-038: the documentation states that letter case is not
  significant outside literals and names the exceptions; that no other
  place of the language (a statement that passes a static name on as text
  without converting it) exists is taken from that statement, not from a
  test of every statement. A test on the owner's system (`SAP_BASIS` 816):
  an RTTI name (`cl_abap_typedescr=>describe_by_data( … )->absolute_name`)
  and an asJSON serialization of a structure typed with a CDS entity whose
  type and components are written in lower case and in CamelCase, which
  should give the same text.
* ABAP-FIX-039: the test for code-like comments is a heuristic, one-sided
  towards leaving comments; a commented-out statement it takes as text can
  have a name corrected. ABAP Cleaner's own language test was not
  reproduced; on the corpus it changed nothing.

### ABAP-FIX-040 to ABAP-FIX-042: ABAP Cleaner side

ABAP-FIX-040, 041 and 042 are implemented; they need engine stage E5
(section "Local declarations (E5)"). Their origami side is in the sections
above and in the table at the top of this section. What was run on
2026-12-02, for the specification:

* ABAP Cleaner 1.29.2 (the VS Code extension's binaries, through `Compare
  rule` of `scripts/abap-cleaner-compare`), each rule alone with its
  default options and no release restriction, on the 1,920 files of
  `corpus/manifest.toml`; it parses 1,891 of them. Its changes were counted
  per statement for `CONDENSE` and `TRANSLATE` (a statement of the input
  that is no longer in the output, the statements of both aligned in their
  order) and per `me->` for `SELF_REFERENCE_ME` (the statements of input and
  output correspond one to one, and a `me` `->` of the input that the
  output lacks is a change).
* E5 and the patterns of the three sections, reimplemented for this
  experiment (outside the repository, with an approximation of origami's
  lexer, statements and blocks), over the same files, compared change by
  change with ABAP Cleaner's. This gave the first counts; `fix-compare`
  has counted again with the implementation, and the table below holds its
  numbers (the simulation's were 202, 18 and 558 changes the same, and the
  keys `type-unknown` 4 and `where` 6; it did not see `opener-pragma`).
* Snippets through ABAP Cleaner: `CONDENSE` of variables of type `c`,
  `string`, `LIKE` a local and declared inline from a string literal and a
  text field literal; `TRANSLATE … USING` with `' X'` on a text field,
  `'abac'`, a backquote and a quote in the mask, `TO UPPER CASE` on a
  `LIKE`; `me->` in front of an attribute, a parameter's name, a method
  call, after `IF`, after `=`, in a string template, in a `FOR` expression
  whose variable has the member's name, and in a method with a local of
  the member's name. ABAP Cleaner rewrites as the sections say, leaves both
  inline declarations, writes `from = `aa` to = `bc`` for `'abac'`, and
  rewrites the mask `' X'` on the text field. A copy of
  `abap2xlsx/src/zcl_excel_style_cond.clas.abap` without its statement
  `CLASS zcl_excel_style_conditional DEFINITION LOAD.` makes ABAP Cleaner
  remove the 8 `me->` it leaves in the original (`definition-load`).
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/commands/CondenseRule.java`, `TranslateRule.java`,
  `rules/syntax/SelfReferenceMeRule.java`,
  `rulebase/RuleForDeclarations.java`, `rulehelpers/Variables.java`,
  `VariableInfo.java`), for the options, their defaults, the types it
  accepts and where it removes `me->`.
* The statements the sections rest on, in the ABAP keyword documentation
  of the latest release: `ABAPCONDENSE`, `ABENCONDENSE_FUNCTIONS`,
  `ABAPTRANSLATE`, `ABENCASE_FUNCTIONS`, `ABENTRANSLATE_FUNCTIONS`,
  `ABENSTRING_FUNCTIONS_VAL`, `ABENSTRING_PROCESSING_TRAIL_BLANKS`,
  `ABENCONVERSION_TYPE_STRING`, `ABENTEXT_ENVIRONMENT`,
  `ABENNEWS-71-STRING_PROCESSING`, `ABAPCALL_METHOD_FUNCTIONAL`,
  `ABENNAMING_CONVENTIONS`, `ABENLIFETIME_AND_VISIBILITY`,
  `ABENCLASS_COMPONENTS_ADDRESSING`, `ABENDATA_INLINE`,
  `ABENDECLARATION_POSITIONS`, `ABENEQUALS_OPERATOR`, `ABAPMOVE`,
  `ABENEQUALS_STRING_EXPR`, `ABENTEXT_STRING_LITERAL_GLOSRY`,
  `ABENTEXT_FIELD_LITERAL_GLOSRY`, `ABAPLET`, `ABAPMETHODS_PARAMETERS`,
  `ABAPMETHODS_EVENT_HANDLER`, `ABENBUILT_IN_TYPES_GENERIC`,
  `ABAPTYPES_IMPLICIT`, `ABAPDATA_SIMPLE`, `ABENMACRO_INCLUDE`,
  `ABAPDEFINE`, `ABENABAP_SQL_HOSTVAR_OBSOLETE`.

| Rule | ABAP Cleaner rule | Files it changes (1,920) | Files origami changes | Changes of ABAP Cleaner | Changes of origami | Same in both | Differences |
|---|---|---:|---:|---:|---:|---:|---|
| ABAP-FIX-040 | `CONDENSE` | 42 | 35 | 216 statements | 206 statements | 203 | `inheriting` 9, `type-unknown` 3, `field-symbol` 1, `inline` 3 (only origami) |
| ABAP-FIX-041 | `TRANSLATE` | 13 | 12 | 20 statements | 20 statements | 18 | `inheriting` 1, `chain` 1 (of three elements), `inline` 2 (only origami) |
| ABAP-FIX-042 | `SELF_REFERENCE_ME` | 48 | 34 | 603 `me->` | 512 `me->` | 504 | `opener-pragma` 54, `signature` 32, `not-closed` 7, `where` 6 (3 statements), `macro-body` 1 statement, `definition-load` 8 (only origami) |

The keys not listed count 0, with origami run with `abap_release = "7.58"`.
origami rewrites 206 of the 288 `CONDENSE` and 20 of the 58 `TRANSLATE`
statements and removes 512 of the 1,124 `me->`; it makes the same change as
ABAP Cleaner in 94 %, 90 % and 83 % of its changes. Both tools leave the
others for an unknown type, for their position (`me->` after `IF`, as an
argument), or for a local name. Every difference is a change only ABAP
Cleaner makes, except the `inline` and `definition-load` ones.

Results of the tests below, run on 2026-12-02 on SAP_BASIS 816, support
package 1:

* Test 1: `TRANSLATE … TO UPPER CASE` and `to_upper( )` gave the same text
  for `äöüßéıiǆ`, and `TRANSLATE … TO LOWER CASE` and `to_lower( )` for
  `ÄÖÜẞÉIİǄ` (both comparisons true).
* Test 2: `TRANSLATE lv_s1 USING 'abac'` and `translate( … from = `aa` to =
  `bc` )` both gave `bbc`: the function takes the first pair, as the
  statement does. On a `c LENGTH 6` with `a b`, `TRANSLATE … USING ' X'`
  gave `aXbXXX` and `translate( )` gave `aXb`: they differ as documented,
  and ABAP-FIX-041 is right to leave such statements.
* Test 3: the program activates and writes `method`: a local data object
  `m` does not hide the method in a call `m( )`.
* Test 4: the program writes 1: `break = 1.` is an assignment to the
  attribute, not a call of the macro.
* Test 5: `DATA iv TYPE i.` in a method with the parameter `iv` is a syntax
  error ("IV" is already declared).

None of the results contradicts a condition of ABAP-FIX-040 to 044 or of
E5. Tests 2 (the first pair) and 3 would allow ABAP-FIX-041 and 042 to
take more cases; the rules were not widened.

What was not verified before these tests (each settled by a test on a
system, with the programs below):

* That a statement and its function give the same result on characters
  beyond ASCII: the documentation says the case functions include "the
  functions of the statement `TRANSLATE`", not that they are the same.
* Which pair `translate( )` takes for a character that is the first of two
  pairs (ABAP-FIX-041 leaves such masks), and that `TRANSLATE … USING ' X'`
  on a text field replaces its trailing blanks while `translate( )` does
  not (ABAP-FIX-041 leaves such statements; ABAP Cleaner rewrites them).
* Whether a local data object hides a method in a call `m( )`. If not,
  ABAP-FIX-042 could take method calls in methods with an unknown signature
  (the 32 of `signature`).
* Whether an assignment `n = 1.` to an attribute calls a macro `n` of the
  table `TRMAC` (ABAP-FIX-042 assumes not, condition 4 and E5).
* That a local data object with the name of a parameter does not compile
  (E5, "Presence").

Tests 1 and 2:

```abap
REPORT zorigami_e5_strings.

START-OF-SELECTION.
  " test 1: case conversion beyond ASCII
  DATA(lv_u1) = `äöüßéıiǆ`.
  DATA(lv_u2) = lv_u1.
  TRANSLATE lv_u1 TO UPPER CASE.
  lv_u2 = to_upper( lv_u2 ).
  WRITE: / lv_u1, / lv_u2, / boolc( lv_u1 = lv_u2 ).
  DATA(lv_l1) = `ÄÖÜẞÉIİǄ`.
  DATA(lv_l2) = lv_l1.
  TRANSLATE lv_l1 TO LOWER CASE.
  lv_l2 = to_lower( lv_l2 ).
  WRITE: / lv_l1, / lv_l2, / boolc( lv_l1 = lv_l2 ).
  " test 2: a character first of two pairs, a blank to replace on c
  DATA lv_s1 TYPE string VALUE `abc`.
  DATA lv_s2 TYPE string VALUE `abc`.
  TRANSLATE lv_s1 USING 'abac'.
  lv_s2 = translate( val = lv_s2 from = `aa` to = `bc` ).
  WRITE: / lv_s1, / lv_s2.              " statement: bbc
  DATA lv_c1 TYPE c LENGTH 6 VALUE 'a b'.
  DATA lv_c2 TYPE c LENGTH 6 VALUE 'a b'.
  TRANSLATE lv_c1 USING ' X'.
  lv_c2 = translate( val = lv_c2 from = ` ` to = `X` ).
  WRITE: / lv_c1, / lv_c2.              " documented: aXbXXX and aXb
```

Test 3, in a program of its own, since it may not activate:

```abap
REPORT zorigami_e5_hide.

CLASS lcl DEFINITION.
  PUBLIC SECTION.
    METHODS run.
    METHODS m RETURNING VALUE(r) TYPE string.
ENDCLASS.

CLASS lcl IMPLEMENTATION.
  METHOD run.
    DATA m TYPE string VALUE `local`.
    WRITE / m( ).                       " `method`, or a syntax error
  ENDMETHOD.
  METHOD m.
    r = `method`.
  ENDMETHOD.
ENDCLASS.

START-OF-SELECTION.
  NEW lcl( )->run( ).
```

Test 4, also on its own (`break` is the `TRMAC` macro the documentation
names, `ABAPDEFINE`):

```abap
REPORT zorigami_e5_macro.

CLASS lcl DEFINITION.
  PUBLIC SECTION.
    DATA break TYPE i.
    METHODS run.
ENDCLASS.

CLASS lcl IMPLEMENTATION.
  METHOD run.
    break = 1.                          " an assignment, or the macro?
    WRITE / break.                      " expected: 1
  ENDMETHOD.
ENDCLASS.

START-OF-SELECTION.
  NEW lcl( )->run( ).
```

Test 5 is a syntax check only: `METHODS t IMPORTING iv TYPE string.` with
`METHOD t. DATA iv TYPE i. ENDMETHOD.` must not activate.

### ABAP-FIX-043 and ABAP-FIX-044: ABAP Cleaner side

ABAP-FIX-043 and 044 are implemented; they make no edit (section "Warnings
without a change"). What was run on 2026-12-02, for the specification:

* ABAP Cleaner 1.29.2 (`Compare rule`, the binaries of the VS Code
  extension), `UNUSED_PARAMETERS` and `UNUSED_VARIABLES` each alone with
  its default options, on the 1,920 files of `corpus/manifest.toml`. It
  parses 1,891 of them. Its changes were read from a line diff of input and
  output: for `UNUSED_PARAMETERS` the added `" TODO: parameter …` lines with
  the method they stand in; for `UNUSED_VARIABLES` the declarations
  deleted, commented out, preceded or followed by a TODO comment, or given a
  `##NEEDED`, named by the declaration's first word. No file of the corpus
  holds a TODO comment of ABAP Cleaner before the run.
* The patterns of ABAP-FIX-043 and 044, reimplemented for this experiment
  (outside the repository) on abaplint 2.120.112's statements and tokens
  (`@abaplint/core` as installed in the main checkout's
  `tools/abaplint-oracle`), over the same
  1,920 files. The simulation reads statements as abaplint does: a
  statement abaplint does not parse is `Unknown` (condition 2 of
  "analysable"), and a `METHODS` statement it does not parse is no
  declaration. It compared its findings with ABAP Cleaner's, for 043 by
  file, method and parameter, for 044 by file and name.
* abaplint's rule `unused_variables` on each file alone (release 7.58):
  1,181 findings in 92 files; it needs the types of other objects for the
  rest.
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/declarations/UnusedParametersRule.java`, `UnusedParameterScope.java`,
  `UnusedVariablesRule.java`, `rulebase/RuleForDeclarations.java`,
  `rulehelpers/Variables.java`, `VariableInfo.java`, `ClassInfo.java`,
  `parser/Command.java`), for the options, the reading of signatures and
  declarations, and what makes it skip a method.
* The statement the section "Warnings without a change" rests on, in the
  ABAP keyword documentation of the latest release:
  `ABAPASSIGN_MEM_AREA_DYNAMIC_DOBJ` (the search for a dynamic name starts
  with the local data objects of the procedure; `INCREMENT`).

| Rule | ABAP Cleaner rule | Files it changes (1,920) | Units it marks | Same in origami | Only origami | Differences |
|---|---|---:|---:|---:|---:|---|
| ABAP-FIX-043 | `UNUSED_PARAMETERS` | 84 | 330 parameters (332 TODO lines) | 212 | 0 | `literal` 44, `empty` 51, `mentioned` 6, `dynamic` 7, `type-named` 4, `not-assigned` 4, `needed` 2 |
| ABAP-FIX-044 | `UNUSED_VARIABLES` | 287 | 2,040 declarations | 401 | 0 | `inline` 836, `assigned` 744, `not-analysable` 51, `mentioned` 5, `literal` 2, `shared-name` 1 |

The table is that of `fix-compare` (the simulation's first counts were 211 and
416 the same, 2,044 declarations, and `unrecognized` 4, which origami's
grammar recognizes: abaplint did not parse them; `fix-compare` matches by
declaration and counts the TODO lines of ABAP Cleaner as units by method and
name, 332 lines for 330 units).

ABAP Cleaner's 332 TODO lines are 275 "is never used", 55 "is never
cleared or assigned" and 2 "is never used or assigned"; none is "only used
in commented-out code", and none stands in an interface method. Its
declarations are, in the simulation's reading of the line diff, 403 deleted
and 6 marked "is never used" (data never used), 55 commented out with `*`
(constants never used, data used only in commented-out code), and 1,580
written but never read: 1,567 marked "is assigned but never used" (835 of
them inline declarations), 10 "assigned but only used in commented-out code"
(6 inline) and 3 given `##NEEDED` (`MESSAGE … INTO`); `fix-compare` reads
the same diff by declaration and gets 2,040 (744 and 836 of the assigned
ones, non-inline and inline, which are 1,580 as before).

The simulation's procedures: 14,417 (14,224 method implementations), of
which 726 are not analysable, 563 for a dynamic specification, 137 for a
statement abaplint does not parse, the rest for `DEFINE`, `EXEC SQL`,
test seams and injections (these numbers are the simulation's; with origami's
statement grammar instead of abaplint's, `fix-compare` counts 51 declarations
in procedures that are not analysable, where the simulation saw 38).
ABAP-FIX-043 leaves 4,332 interface methods, 171 redefinitions, 35 event
handlers, 7 AMDP methods and 199 empty methods. 25 declarations and 8 method
declarations are marked as needed.

The CI proof is the second implementation of the absence claim on abaplint's
parse, as the simulation was (section "Warnings without a change", "In CI"):
`cargo xtask fix-oracle` reads each finding of each warning rule, alone and
with all rules, in abaplint's tokens. The result, 2026-12-02: 1,253 findings
(ABAP-FIX-043 212 alone and 212 with all rules, ABAP-FIX-044 401 and 428:
27 more, because of what the rewrites leave), the output with a
warning rule alone is `format`'s in every file, no finding is withdrawn (no
W005), a second run gives the same findings, and abaplint confirms 1,217 of
the findings. For 36 findings (18 in the run of the rule alone and 18 in the
run with all rules: 17 of ABAP-FIX-044 and 1 of ABAP-FIX-043), in six files
(`zcl_demo_abap_numeric_op` and `zcl_demo_abap_internal_tables` of
`abap-cheat-sheets`, four of `abap-platform-refscen-flight`), abaplint reads a
statement of the procedure as `Unknown` (`SELECT SINGLE 1 + 2 AS add, …`,
`READ TABLE … ELSE UNASSIGN`, `SET LOCKS OF …`, `CORRESPONDING #( … MAPPING
TO ENTITY )`), which origami's grammar recognizes; the proof as it is worded
fails for them, although the tokens of abaplint show no mention of the name
and no dynamic specification. The simulation had required abaplint's parse
for the rule itself and so did not meet them. The owner decided (2026-12-02)
that a finding in a procedure with an `Unknown` statement is no problem but
is counted apart, as unparsed; the token test still holds for it. The
summary of `cargo xtask fix-oracle warnings` now reads: abaplint confirmed
1,217, unparsed 36 in 6 files, 0 problems. The unparsed findings by file,
with the first `Unknown` statement of each run: `zcl_demo_abap_numeric_op` 26
(13 per run, line 1416 and 1414), `zcl_demo_abap_internal_tables` 2 (lines
1368 and 1418), `#dmo#tc_travel_m_bo_consumer` 2 (lines 403 and 401),
`#dmo#bp_booking_u` testclasses 2 (449 and 455), `#dmo#bp_bookingsupplement_u`
locals 2 (183 and 184) and testclasses 2 (481 and 486). The scope is the
procedure of the finding, not the file: an `Unknown` statement elsewhere in
the file does not excuse a finding.

Not verified:

* That every dynamic form that can name local data writes its `(` without a
  blank behind it; abaplint's grammar says so for the forms it knows, and
  the ABAP documentation writes them so. A test on the owner's system
  (`ASSIGN ( lv_name ) TO <fs>.` with blanks) would settle it.
* Implicit enhancements: whether any object of the corpus is enhanced is
  not in the corpus.
* origami's statement grammar recognizes fewer statements than abaplint in
  some places (W003 is still reported for some) and more in others (the 36
  findings above): a procedure that abaplint parses but origami does not is
  not analysable for origami, and one that origami parses but abaplint does
  not is analysable for origami.

### CDS-FIX-001: ABAP Cleaner side

CDS-FIX-001 needs engine stage E4 (section "CDS sources (E4)"). What was
run on 2026-12-01, for the specification (the counts are the simulation's;
`fix-compare` has counted again, below, with the same numbers):

* ABAP Cleaner 1.29.2, `DDL_ANNO_NESTING` alone with its default options,
  on the 226 CDS files of the corpus (all in the repositories and paths of
  `corpus/manifest.toml`): 132 DDLS, 27 DDLX, 12 DCL, 36 BDEF, 19 SRVD.
  It changes 94 files (71 DDLS, 21 DDLX, 2 SRVD) and cannot parse 37 (the
  36 BDEF and one more). The 1,920 files of the other sections are the
  ABAP files of the same manifest.
* The pattern of CDS-FIX-001, reimplemented for this experiment (outside
  the repository: a CDS tokenizer, the annotation reader, the leaves and
  the canonical writing), over the 190 DDLS, DDLX, DCL and SRVD files,
  compared scope by scope with ABAP Cleaner's output, without whitespace.
  ABAP Cleaner changes 304 scopes (162 in DDLS, 140 in DDLX, 2 in SRVD,
  none in DCL); the simulation, on DDLS and DDLX only, changes 178 in 30
  files (55 and 123); on SRVD it would change 1.
* abaplint 2.120.112's CDS parser (`CDSParser` of `@abaplint/core`, as
  installed in `tools/abaplint-oracle`) on the DDLS and DDLX files: it
  parses all 71 DDLS inputs and ABAP Cleaner's outputs, and the 30 DDLS and
  DDLX files of the simulation's output, and returns a tree with the nodes
  `CDSAnnotation`, `CDSAnnotationObject`, `CDSAnnotationArray` and
  `CDSAnnotationSimple`. It does not parse DCL or SRVD.
* origami 0.5.0 (`format`) on the 30 simulated outputs: no error, and a
  second run changes nothing.
* The rule classes of ABAP Cleaner at tag `v1.29.2`
  (`rules/ddl/annotations/DdlAnnotationNestingRule.java`,
  `rulehelpers/RuleForDdlAnnotationScopes.java`, `DdlAnnotationScope.java`,
  `DdlAnnotation.java`, `DdlAnnotationNestingDepth.java`,
  `DdlAnnotationNestingRange.java`, `DdlAnnotationElement.java`,
  `DdlAnnotationWriter.java`), for the options and the scopes.
* The statements the section rests on, in the ABAP keyword documentation
  of the latest release: `ABENCDS_ANNOTATIONS_SYNTAX`,
  `ABENCDS_ANNOTATIONS_SYNTAX_SUBANNO`, `ABENCDS_ANNOTATIONS_SYNTAX_NAME`,
  `ABENCDS_ANNOTATIONS_SYNTAX_ARRAY`, `ABENCDS_ANNOTATIONS_SYNTAX_VALUE`,
  `ABENCDS_ANNOTATIONS_SCOPES`.

| Rule | ABAP Cleaner rule | Files it changes (190) | Scopes it changes | Same in origami | Differences |
|---|---|---:|---:|---:|---|
| CDS-FIX-001 | `DDL_ANNO_NESTING` | 94 | 304 | 44 | `sort` 257 (133 of them the same annotations in another order), `file-kind` 2, `array-element` 1 |
| CDS-FIX-001 | `DDL_ANNO_NESTING`, `SortOrder` "keep as is" | 31 | 179 | 177 | `array-element` 1, `file-kind` 1 |

Measured by `cargo xtask fix-compare` on the 190 DDLS, DDLX, DCL and SRVD
files (ABAP Cleaner parses 189 of them; the BDEF files are not compared):
the same numbers as the simulation's, in both runs, and no unexplained scope.
The keys not listed count 0. Every difference is a scope only ABAP Cleaner
changes or changes further; origami changes no scope that ABAP Cleaner
leaves. With `SortOrder` kept, ABAP Cleaner changes the 178 scopes origami
changes (177 to the same text, one to the `array-element` text) and one scope
of an SRVD file.

What the CI proof can be, since abaplint reads no statement types in CDS:
`cargo xtask fix-oracle` runs `fix` with CDS-FIX-001 on every DDLS and DDLX
file, has abaplint's `CDSParser` parse input and output (a failure on the
output fails the job), and flattens abaplint's annotation tree of both into
the ordered list of (introducer, path, value) leaves of "CDS sources (E4)",
compared without whitespace and without regard to the letter case of
keywords. This is a second implementation of the model check, independent
of origami's reader. abaplint does not parse DCL and SRVD; that is why
CDS-FIX-001 does not take them. `fix-compare` runs ABAP Cleaner's
`DDL_ANNO_NESTING` twice: with its defaults, which gives the `sort` counts
above, and with `SortOrder` "Keep as is (as far as nestings allows)"
(`DDL_ANNO_NESTING+KEEP` of `Compare rule`), with which the `sort` key falls
to 0 and the remaining differences are the others listed above. The 1.29.2
binaries handle DDL through the same Java API
(`Job.createForSingleCodeDocument`), which detects the language from the
code.

The comparison is by scope (`xtask/src/fix_compare_cds.rs`, with unit tests).
It reads the scopes of the input and of the three outputs again from the
tokens, with a reader of its own; neither tool adds or removes a scope, so
the k-th scope of one text is that of the others. A scope is changed by a
tool when its tokens, without whitespace and comments, differ from the
input's. A scope where the two outputs differ gets the first of these keys
whose condition holds, from the leaves read of both outputs: `file-kind`
when it lies in an SRVD or DCL file and origami left it; `array-element`
when the outputs are the same with each array replaced by `[...]` and the
same in the leaves of the elements; `sort` when they hold the same leaves in
another order; `comment` when the scope holds a comment. A scope that origami
changes and ABAP Cleaner leaves is never explained. `blank-line` is layout,
which the whitespace-free texts do not show. The listing
`fix-compare-statements.tsv` has the scopes under the rule IDs
`CDS-FIX-001` and `CDS-FIX-001-keep`, with the line of the scope.

Not verified:

* That the order of annotations within a scope never matters to a
  framework; the rule does not depend on it, but the `sort` difference
  does.
* Whether annotation names are case-insensitive; the rule does not depend
  on it.
* ABAP Cleaner's output with `SortOrder` "Keep as is" on other sources than
  the corpus.
