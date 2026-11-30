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
rules = ["ABAP-FIX-001", "ABAP-FIX-002", "ABAP-FIX-003"]
```

* `rules` is a list of rule IDs. The first version has no per-rule options.
* An ID that is not specified in this document is a configuration error
  (E020), and so is a value that is not a list of strings. A rule listed
  twice runs once.
* The order of the list does not matter: the rules always run in the order
  of their IDs (F.7).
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

### Comments of removed and moved tokens

ABAP-FIX-002 and ABAP-FIX-003 take a token out of its place. Its comments
stay in the statement, in the same order among the remaining tokens, with
the same text, syntax and placement:

* Comments that led the token now lead the next remaining token, in front
  of that token's own leading comments.
* Comments that trailed the token now trail the previous remaining token.
  If that token already has a trailing comment, the edit is not made: a
  token cannot carry two end-of-line comments.

A comment never changes between end of line and own line, as in `format`
([STYLE.md](STYLE.md), ABAP-SPACE-001).

## Fix invariants

These hold for every `origami fix` run. The checker verifies F.1 to F.6 on
every run; F.7 to F.10 are properties of the pipeline. The tests named here:
`fix.rs` (`crates/origami_core/tests/`) tests each invariant with test-only
rules; `checks.rs` and `passes.rs` (`crates/origami_fix/tests/`) test each
rule's F.3 check against this document and the repeated pass; `fix_rules.rs`
(`crates/origami_core/tests/`) runs the fixtures in `fix_rules/<ID>/` and
`fix_rules/all/`: expected output, no W005, idempotence.

| # | Rule | Test |
|---|---|---|
| F.1 | A rule reports each edit with its rule ID and its anchor token (the operator for ABAP-FIX-001, the `NOT` for ABAP-FIX-002, the colon for ABAP-FIX-003). | `fix.rs` |
| F.2 | With the tokens that edits name left out of both, the input and output token sequences are identical: same number, kinds, texts byte for byte and `glued` flags, and the same comments attached to the same tokens in the same position, except for the re-anchored comments of F.4. A statement without an edit is identical as a whole. | `fix.rs` |
| F.3 | Each edit satisfies the preconditions of exactly one enabled rule at its anchor, and the tokens it names are exactly the rule's "after" for that anchor. The checker derives the "after" from this document, not from the rule's code. | `fix.rs`, `checks.rs` |
| F.4 | No comment and no pragma is lost, duplicated, changed or moved to another statement. Within a statement, the comments keep their order among the tokens, their text, syntax and placement; only the comments of a removed or moved token change their anchor, as described above. A pragma token is never named by an edit of the first three rules, so it keeps its place among the tokens no edit names. | `fix.rs` |
| F.5 | A verbatim region (an `OPAQUE` token: AMDP body, `EXEC SQL`, macro body) is never named by an edit and is unchanged byte for byte. | `fix.rs` |
| F.6 | An edit names tokens of one statement only and never a period, so the statements of the rewritten file correspond one to one to those of the input. No rule specified here spans statements. | `fix.rs` |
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
3. A difference the checker cannot attribute to one statement (for example
   a changed number of statements) discards all edits of the file, which
   is then formatted only. W005 is reported once for the file.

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
and after. The edit names N, `IS` and P; the tokens of X do not change.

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
token before C). No other token changes. The edit names C and A.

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

## Verification

The three layers of ADR 0001 ("How a rewrite is proven"), on 2026-11-30.

The numbers below, and the assignment of `structure-statement`, predate
condition 6 of ABAP-FIX-003; they will be regenerated with its
implementation.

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
3,026 by ABAP-FIX-003 (4,097 with all three together); abaplint compared 705
files with 1,554 rewritten outputs and skipped one, a Web Dynpro view it
does not read. No problem. The stress test (20,000 inputs, seed 1)
rewrote 3,935 mutated inputs without a failure or W005.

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
| ABAP-FIX-003 | 672 | 674 | 1,848 | 79 | `structure-statement` 66, `colon-comment` 12, `macro-body` 1 | 0 |

The other keys count 0; `not-case` and `realign` are letter case and
layout, which the comparison does not see. A key is assigned only when its
condition holds in the statement: `macro-body` when the statement is the
body between `DEFINE` and `END-OF-DEFINITION`, `reserved-name` when a
reserved word stands as an operand in front of the first `NOT` that only
ABAP Cleaner moved, `structure-statement` when the statement opens, closes
or lies inside a structure whose `BEGIN OF` and `END OF` are in different
declarations.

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
