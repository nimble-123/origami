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

Not built yet. This document is the specification the first version is
implemented from.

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
every run; F.7 to F.10 are properties of the pipeline. The tests named here
are planned: `crates/origami_core/tests/fix.rs` and the rule directories
`crates/origami_core/tests/rules/<ID>/`.

| # | Rule | Test |
|---|---|---|
| F.1 | A rule reports each edit with its rule ID and its anchor token (the operator for ABAP-FIX-001, the `NOT` for ABAP-FIX-002, the colon for ABAP-FIX-003). | `fix.rs` |
| F.2 | With the tokens that edits name left out of both, the input and output token sequences are identical: same number, kinds, texts byte for byte and `glued` flags, and the same comments attached to the same tokens in the same position, except for the re-anchored comments of F.4. A statement without an edit is identical as a whole. | `fix.rs` |
| F.3 | Each edit satisfies the preconditions of exactly one enabled rule at its anchor, and the tokens it names are exactly the rule's "after" for that anchor. The checker derives the "after" from this document, not from the rule's code. | `rules/<ID>/` |
| F.4 | No comment and no pragma is lost, duplicated, changed or moved to another statement. Within a statement, the comments keep their order among the tokens, their text, syntax and placement; only the comments of a removed or moved token change their anchor, as described above. A pragma token is never named by an edit of the first three rules, so it keeps its place among the tokens no edit names. | `fix.rs` |
| F.5 | A verbatim region (an `OPAQUE` token: AMDP body, `EXEC SQL`, macro body) is never named by an edit and is unchanged byte for byte. | `fix.rs` |
| F.6 | An edit names tokens of one statement only and never a period, so the statements of the rewritten file correspond one to one to those of the input. No rule specified here spans statements. | `fix.rs` |
| F.7 | The rules run in the order of their IDs, each on the output of the one before. The checker checks each step against the input of that step. The pass over the rules is repeated until a pass makes no edit, at most four times, because a rule can make room for an earlier one (`CHECK a AND: NOT b IS INITIAL.`: ABAP-FIX-003 removes the colon, then ABAP-FIX-002 matches). | `fix.rs`, `crates/origami_fix/tests/passes.rs` |
| F.8 | `fix` is idempotent: run on its own output, no rule makes an edit. | `fix.rs` |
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

W005 is the next free warning code (W001 to W004 and W101 are taken). It
enters `docs/CLI.md` and `crates/origami_syntax/src/diagnostic.rs` with the
implementation.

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

* ABAP Cleaner leaves `EQ`, and only `EQ`, inside `xsdbool( … )`,
  `boolc( … )` and the `WHERE ( … )` of a `FOR … IN` iteration in `VALUE`
  and `REDUCE`, where `=` could be read as a parameter assignment. It
  replaces `NE`, `GE` and the others there. origami replaces `EQ` there too:
  these brackets hold a logical expression, so `=` is a comparison. The
  corpus has two such places (`xsdbool( sy-subrc EQ 0 )`,
  `xsdbool( retry EQ abap_true )`).
* ABAP Cleaner replaces the operator when the left operand is named like an
  operator or reserved word (`IF eq EQ 1`, `IF group EQ 1`,
  `IF a EQ case`); origami leaves these. Both leave
  `IF a EQ ne` and `IF lt LT gt`.
* ABAP Cleaner replaces `EQ'x'` and `EQ - 1`; origami leaves them.
* ABAP Cleaner rewrites the key of `READ TABLE … WITH KEY a EQ 1`; abaplint
  2.120.112 does not parse that input. origami leaves it.
* ABAP Cleaner rewrites inside macro bodies (`DEFINE … END-OF-DEFINITION`);
  origami never changes a verbatim region.
* ABAP Cleaner replaces the obsolete forms `><` `=<` `=>` only outside
  classes. In classes they are a syntax error, so the difference only shows
  in code that does not compile.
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
leaves that (condition 6). abaplint 2.120.112 does not parse `NOT NOT`.

**Differences from ABAP Cleaner 1.29.2:**

* ABAP Cleaner writes the moved `NOT` in upper case (`IF not a is initial.`
  becomes `IF a is NOT initial.`); origami keeps the token's text.
* ABAP Cleaner re-aligns the condition after the change. That is layout;
  `format` does it after the rewrite.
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
* Chains inside macro bodies: verbatim (F.5).

**Examples.**

```abap
before: DATA: lv_count TYPE i.
after:  DATA lv_count TYPE i.

before: CLASS-METHODS: get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.
after:  CLASS-METHODS get_instance RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.

before: TYPES: BEGIN OF ty_s.
after:  TYPES BEGIN OF ty_s.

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
```

**Differences from ABAP Cleaner 1.29.2:**

* ABAP Cleaner moves an end-of-line comment after the colon, or after the
  keyword when the colon starts the next line, to a comment line in front of
  the statement (`DATA: " c` becomes `" c` and `DATA …` below). It does the
  same with a pseudo comment (`DATA: "#EC NEEDED`). origami keeps the
  comment at the end of the line (section "Comments of removed and moved
  tokens"), so a pseudo comment stays at the end of the statement's line.
  The corpus has two such chains.
* ABAP Cleaner removes the colon next to a pragma (`DATA ##NEEDED: g` becomes
  `DATA ##NEEDED g`); origami leaves these. The corpus has none.
* ABAP Cleaner turns `o->m:( 1 )` into `o->m ( 1 )`; origami leaves it.
  abaplint parses neither.
* Same in both: every kind of statement, including `METHODS`, `INTERFACES`,
  `ALIASES`, `EVENTS`, `SET HANDLER`, `CALL METHOD`, `WRITE`, `CLEAR`,
  `PERFORM`, `CHECK`, `SELECT-OPTIONS`, `PARAMETERS`, `RANGES`, `TABLES`,
  `INCLUDE`, `MESSAGE` and `METHOD`; `BEGIN OF` and `END OF` as single
  elements; a colon away from the keyword (`CALL METHOD o->m: …`,
  `x = : 1`, `x := 1`); a colon glued on both sides (`DATA:j`); a chain with
  an empty element left as written.

## Verification

ABAP Cleaner 1.29.2 (the VS Code extension's binaries), each rule run alone
with its default options through the Java API, on 2026-11-30:

* On hand-written snippets for every case named in this document.
* On the 1,964 ABAP files of the test corpus. The rules changed 92
  (`COMPARISON_OPERATOR`), 87 (`NOT_IS`) and 674 (`CHAIN_OF_ONE`) files, the
  numbers in `scripts/abap-cleaner-compare/rules.tsv`.
  `COMPARISON_OPERATOR` changed only statements in the scope above (`IF`,
  `ELSEIF`, `WHILE`, `CHECK`, `ASSERT`, `LOOP`/`DELETE`/SQL `WHERE`, `COND`).
  `NOT_IS` changed only the forms listed. `CHAIN_OF_ONE` changed two chains
  with a comment after the colon, the only corpus places where the outputs
  will differ for that rule.

abaplint 2.120.112 (`tools/abaplint-oracle`) parsed the snippets before and
after.

Not verified: the ABAP documentation's rule for the positions of pragmas,
which is the reason for condition 3 of ABAP-FIX-003, and whether a pseudo
comment that ABAP Cleaner moves to a line of its own still applies to the
statement.
