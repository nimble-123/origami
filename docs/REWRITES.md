# origami rewrite rules

`origami fix` rewrites ABAP code with rules that change tokens, not only
layout, and then formats the result like `origami format`. The decision and
its limits are recorded in [ADR 0001](adr/0001-rewrite-mode.md). This
document specifies each rule exactly enough that the rule and its checker
can be written independently of each other.

* **Opt-in.** Every rule is off until its ID is listed in `origami.toml`.
  Without a list, `origami fix` rewrites nothing and only formats.
* **Rewrite, then format.** The rules run first, a checker verifies their
  edits, and the formatter then works on the rewritten tokens. Its
  self-check ([INVARIANTS.md](INVARIANTS.md)) compares its output with the
  rewritten tokens, not with the input.
* **Experimental.** The behaviour of a rule may change in a minor version.
* **Scope of the proof.** Each rule is checked against its specification at
  run time, and its output on the test corpus is compared with ABAP Cleaner
  and parsed by abaplint. Equivalence is shown against these two tools, not
  against the ABAP compiler.

Implemented in `crates/origami_fix`: the rules in `src/rules/`, their
checks, written apart from them, in `src/checks/`. This document is the
specification both are written from.

## Configuration

```toml
[fix]
rules = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003", "ABAP-FIX-004", "ABAP-FIX-005", "ABAP-FIX-006", "ABAP-FIX-007", "ABAP-FIX-008", "ABAP-FIX-009"]
abap_release = "7.54"
```

* `rules` is a list of rule IDs. The first version has no per-rule options.
* An ID that is not specified in this document is a configuration error
  (E020), and so is a value that is not a list of strings. A rule listed
  twice runs once.
* The order of the list does not matter: the rules always run in the order
  of their IDs (F.7).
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
  `--strict`), not silently left out. Of the rules of this document, only
  ABAP-FIX-006 has one (7.54).
* A rule may also depend on the release in what it writes (for example
  `ADD 1 TO x` as `x += 1` from 7.54 and as `x = x + 1` below). The rule
  and its check read the configured release; such a rule states the
  difference in its "After".
* An unknown key in `[fix]` is W101, as for every other section.
  `origami format` does not read `[fix]`.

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

### Edits

A rule reports each change as an **edit**: its rule ID, its anchor token
(where its pattern starts), a **range** and a **sequence**.

* The **range** is one or more consecutive tokens of one statement. It
  never holds the period or a verbatim token. An edit **names** the tokens
  of its range; every other token stays as it is.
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
  before or after it, and it does not open a literal, string template or
  comment that runs on. It is no period, comma, colon or pragma, and no
  verbatim region. Statements are not split or joined, and chains not
  changed, by a new token; that is for a later version of this document.
  A comma or colon may be removed or kept.
* Brackets introduced or removed leave the brackets of the statement
  balanced: `(`/`)`, `[`/`]`, `{`/`}` and string templates, where a new
  `|…{`, `}…{` or `}…|` counts as a bracket ("Terms"). Removing both
  brackets of a pair, or inserting both, keeps the balance.
* The ranges of the edits a rule reports in one step neither overlap nor
  touch: at least one token no edit names stands between two of them. Two
  changes close together are one edit.
* The **position** of an edit in the output is its first new token; without
  one, its first item; with an empty sequence, the token after its range.
  `--review` puts the edit's note below the line of its position.

A rule whose output depends on `abap_release` reads the configured release;
so does its check.

The three rules of this document in these terms: ABAP-FIX-001 replaces the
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

For the first rules this gives: the comments of T stay with the new token
of ABAP-FIX-001. Those that led the `NOT` of ABAP-FIX-002 or the colon of
ABAP-FIX-003, the first token of their range, lead the first token of the
operand or the token after the colon; those that trailed it trail the token
before it.

**Pragmas** are tokens. An edit never creates a pragma (no new token is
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
| F.2 | With the ranges of the edits left out of both, the input and output token sequences are identical: same number, kinds, texts byte for byte and `glued` flags, and the same comments attached to the same tokens in the same position. In the place of each range the output holds exactly the edit's sequence: each kept token, a token of the range kept at most once, with its kind and text and the `glued` flag of the sequence, and each new token as one token with exactly the text and `glued` flag of the sequence. The ranges of one step neither overlap nor touch. A statement without an edit is identical as a whole. | `fix.rs`, `fix_sequences.rs` |
| F.3 | Each edit satisfies the preconditions of exactly one enabled rule at its anchor, and its range and sequence are exactly the rule's "after" for that anchor. The checker derives the "after" from this document, not from the rule's code. Its check sees the input, the output, the edit, where each input token went and where the sequence stands; F.2 already holds there, so the check reads the "after" from the edit and the output agrees with it. | `fix.rs`, `checks.rs` |
| F.4 | No comment and no pragma is lost, duplicated, changed or moved to another statement. Within a statement, the comments keep their order, text, syntax and placement, and each ends on the token that "Comments of removed and moved tokens" names; no token carries two end-of-line comments. No pragma is created or removed by an edit, and a moved pragma keeps a neighbour it had. | `fix.rs`, `fix_sequences.rs` |
| F.5 | A verbatim region (an `OPAQUE` token: AMDP body, `EXEC SQL`, macro body) is never in a range, no new token is one, and it is unchanged byte for byte. | `fix.rs`, `fix_sequences.rs` |
| F.6 | A range lies in one statement and never holds its period, and no new token is a period, comma or colon, so the statements of the rewritten file correspond one to one to those of the input. No rule specified here spans statements. | `fix.rs`, `fix_sequences.rs` |
| F.7 | The rules run in the order of their IDs, each on the output of the one before. The checker checks each step against the input of that step. The pass over the rules is repeated until a pass makes no edit, at most four times, because a rule can make room for an earlier one (`CHECK a AND: NOT b IS INITIAL.`: ABAP-FIX-003 removes the colon, then ABAP-FIX-002 matches). | `fix.rs`, `passes.rs` |
| F.8 | `fix` is idempotent: run on its own output, no rule makes an edit. | `fix.rs`, `fix_rules.rs`, `passes.rs` |
| F.9 | A file with a structural error (E001 to E005) is neither rewritten nor formatted. | `fix.rs` |
| F.10 | After the rewrite, the formatter's self-check holds as in INVARIANTS.md, with the rewritten tokens in the place of the input. | `fix.rs` |

### What happens on a violation

The unit of fallback is the **statement** as defined above, a chain
included.

1. If any edit in a statement fails F.2 to F.6, in any step, all edits of
   all rules in that statement are discarded. The statement goes to the
   formatter with its input tokens and comments and is formatted as usual.
2. origami reports **W005** once for each such statement: warning, exit 0
   (5 with `--strict`), scope file, the run continues. The message names
   the rule whose step failed. The other statements of the file keep their
   edits.
3. When the rewritten source of a step does not lex, fails the structural
   pass (an unbalanced bracket, for example) or has another number of
   statements, the edits of each statement of that step are applied alone;
   each statement whose edits fail so (a new token that is a period or
   opens a literal) is discarded as in 1.
4. A difference the checker cannot attribute to one statement (an anchor
   outside the source, a failure that only the edits of several statements
   together cause) discards all edits of the file, which is then formatted
   only. W005 is reported once for the file.

W005 is listed in [CLI.md](CLI.md) and defined in
`crates/origami_syntax/src/diagnostic.rs`.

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
one option, `ProcessChains` ("Unchain MOVE: chains", on by default), has no
counterpart: an edit never splits a statement (section "Edits"), so a chain
of two or more elements stays as written. A chain of one loses its colon
through ABAP-FIX-003 first. Minimum release: none; the output does not
depend on the release.

**Pattern.** An anchor token M (the `MOVE`) is rewritten when all of these
hold:

1. M is the first token of its statement, the `WORD` `MOVE` in keyword
   position. A pragma in front of `MOVE` makes it not the first token.
2. The statement contains no `COLON` and no `COMMA` token.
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

* Chains (`MOVE: a TO b, c TO d.`, `MOVE a TO: b, c.`): condition 2.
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

before: " status of the view
        MOVE <vim_total_struc> TO zadf_v_config. " whole line
after:  " status of the view
        zadf_v_config = <vim_total_struc>. " whole line
```

The last pair keeps both comments: the first led `MOVE` and now leads
`zadf_v_config`, the second trails the period, which no edit names.

Not rewritten:

```abap
MOVE: a TO b, c TO d.                " a chain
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

* `chain`: ABAP Cleaner splits a `MOVE` chain of two or more elements into
  statements and rewrites each; origami leaves it. The corpus has eight such
  chains: `MOVE: view_action TO maint_mode, corr_number TO corr_nbr.` in seven
  generated view maintenance modules and one `MOVE EXACT:` chain of four
  elements (abapGit, `zcl_abapgit_repo_requirements`). A chain counts here
  whatever else it contains.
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
an arithmetic expression, `x = x + 1`. `ProcessChains` has no counterpart,
as in ABAP-FIX-004.

Minimum release: none; the rule always runs. Its output depends on the
release: with `abap_release` set to 7.54 or later the calculation
assignment, with `abap_release` below 7.54 or not set the long form, since
without the setting origami does not know that `+=` exists.

**Pattern.** An anchor token K is rewritten when all of these hold:

1. K is the first token of its statement, a `WORD` in keyword position whose
   text is `ADD`, `SUBTRACT`, `MULTIPLY` or `DIVIDE`.
2. The statement contains no `COLON` and no `COMMA` token.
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

* Chains (`ADD: 1 TO a, 2 TO b.`, `ADD 10 TO: a, b.`): condition 2.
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
ADD: retcode TO rc, 1 TO count.      " a chain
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

* `chain`: ABAP Cleaner splits `ADD`, `SUBTRACT`, `MULTIPLY` and `DIVIDE`
  chains and rewrites each statement; origami leaves them. The corpus has
  seven (`ADD: retcode TO rc, 1 TO count.`, all in one generated table
  maintenance include).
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
`ABENABAP_STATEMENTS`, and new language elements bring new ones). ADR 0001
keeps origami free of such lists. Adding is also harder to place: an
unescaped parameter name can itself be a word such as `type`, so finding
the names needs a parser of the signature.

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

## Verification

The three layers of ADR 0001 ("How a rewrite is proven"), on 2026-11-30.

**At run time.** The checker verifies F.1 to F.6 on every run (W005).

**In CI: abaplint.** `cargo xtask fix-oracle`, a step of the `corpus` job,
runs `fix` on every ABAP file of the test corpus with each rule alone and
with all rules together. It fails on W005, X001 or X002, and when a second
run over the output still rewrites or changes anything (F.8). Every file
with a rewrite then goes to abaplint 2.120.121 (`tools/abaplint-oracle`)
before and after: each statement abaplint parses in the input must have the
same statement type in the output, comment lines left out. `cargo xtask
stress` also runs `fix` with all rules on each mutated ABAP input: no X001
or X002, and a second run is stable.

On the 1,920 ABAP files: 863 rewrites by ABAP-FIX-001, 208 by ABAP-FIX-002,
2,960 by ABAP-FIX-003 (4,031 with all three together); abaplint compared 703
files with 1,550 rewritten outputs and skipped one, a Web Dynpro view it
does not read. No problem. The stress test (20,000 inputs, seed 1)
rewrote 3,909 mutated inputs without a failure or W005.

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

The other keys count 0; `not-case` and `realign` are letter case and
layout, which the comparison does not see. A key is assigned only when its
condition holds in the statement: `macro-body` when the statement is the
body between `DEFINE` and `END-OF-DEFINITION`, `reserved-name` when a
reserved word stands as an operand in front of the first `NOT` that only
ABAP Cleaner moved, `structure-statement` when ABAP Cleaner kept a colon
that origami removed and a macro body in front of the statement holds a
`BEGIN OF` or `END OF` outside comments (none on the corpus).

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

These rules are specified, not yet implemented; the origami side of the
three layers comes with the implementation. What was run on 2026-11-30, for
the specification:

* ABAP Cleaner 1.29.2 (the VS Code extension's binaries, through its Java
  API), each rule alone with its default options and no release
  restriction, on the 1,964 `.abap` files of the corpus, and `ADD_TO_ETC`
  once more with the release restricted to 7.53, which gives the long form
  on the same 154 statements. The statements it changes were counted with a
  simple splitter of that experiment (comments dropped, split at periods),
  not with origami's structural pass; `fix-compare` will count again.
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
