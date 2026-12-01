# ADR 0001: An opt-in rewrite command, `origami fix`

Status: accepted, 2026-11-30. Tracking issue: [#130](https://github.com/nimble-123/origami/issues/130).

## Context

origami changes layout and nothing else, and proves it: the self-check compares
the tokens of the output with the input ([INVARIANTS.md](../INVARIANTS.md),
1.1 to 1.4). ABAP Cleaner also has rules that change code, comments and names.
Teams that want those rules have to keep ABAP Cleaner and its JVM next to
origami. Issue #130 asks for these rules as a separate, opt-in mode; issues
#131 to #137 list 53 of them.

## Decision

origami gets a second command, `origami fix`, that rewrites code. The aim is to
replace ABAP Cleaner for layout and for every rewrite rule that can be checked
from the tokens alone.

This deliberately narrows the promise "changes layout and nothing else": from
now on it holds for `origami format`, not for everything the binary can do.

### What `format` keeps

- A format run never rewrites. No setting makes it do so.
- INVARIANTS.md stays as it is. Rules that change comments (`*` to `"`,
  removing `" ENDIF`) are rewrite rules, not new exceptions to invariant 1.3.
- STYLE.md stays the document of layout rules only.

### Which rules are admitted

A rewrite rule is admitted only if its correctness can be checked mechanically
from the tokens, without knowing types, visibility or other objects.

Rules that need such knowledge are not planned: removing unused variables,
`FINAL` for inline declarations, removing `me->`, `READ TABLE` to a table
expression, and others of that kind (see "Classification"). The reason:
origami has no type system and reads one file at a time, so it could not tell
when such a rewrite changes behaviour. Whoever needs these rules keeps ABAP
Cleaner for them.

Diagnostics that change nothing were declined at first: they would make
origami a linter and need the same knowledge. On 2026-12-02 the owner
accepted two of them, as rules of `origami fix` that report a warning and
change nothing: `UNUSED_PARAMETERS` (ABAP-FIX-043, W006) and
`UNUSED_VARIABLES` (ABAP-FIX-044, W007). The knowledge they need is in the
file: each reports only a name that no token of its procedure mentions, in a
procedure without macros, includes, dynamic access or statements origami
does not recognize, and says nothing otherwise. ABAP Cleaner's forms of the
two rules, TODO comments and deleted declarations, were declined.

This opens no general lint mode. A further diagnostic needs a decision of
the owner like these two, the proofs in their form for warnings (below),
and must report only what the tokens of one file prove. Diagnostics that
need types, other objects or a judgement of style stay declined, and
`origami format` reports none.

### How a rewrite is proven

1. At run time. A rule reports every place it changed. A checker, written
   independently of the rule, confirms that the tokens outside these places
   are identical and that every place matches the rule's before/after
   pattern. If the check fails, the statement stays as written and origami
   reports a warning code of its own, W005.
2. In CI. abaplint parses every rewritten statement in the corpus without
   errors.
3. Locally. The output of each rule on the corpus equals ABAP Cleaner's
   output for the corresponding rule, or each difference is documented. CI
   has no ABAP Cleaner, so an `xtask` runs this comparison on a developer's
   machine and its result is committed, as
   `scripts/abap-cleaner-compare/rules.tsv` is today.

A rule ships only when all three hold, the third in the committed result. The documentation states that
equivalence is shown against ABAP Cleaner and abaplint, not against the ABAP
compiler.

A warning rule makes no edit, so the three proofs take another form
(`docs/REWRITES.md`, "Warnings without a change"): at run time, a check
written apart from the rule confirms each finding before it is reported,
and W005 reports a finding it withdraws; in CI, the rule alone changes no
output, and abaplint's parse of the file confirms each finding; locally,
the findings are compared with what ABAP Cleaner's rule marks, and each
difference is documented.

### Pipeline and configuration

- `fix` rewrites first and formats afterwards. The formatter's token
  self-check runs against the rewritten token stream, so the two checks stay
  separate. There is no `fix` without formatting.
- Every rule is off until it is switched on by name in a `[fix]` section of
  `origami.toml`. A preset that mirrors ABAP Cleaner's defaults may follow
  once enough rules exist.
- The setting `abap_release` names the release of the target system. A
  rule whose result needs a release carries a minimum release; without
  the setting, or below the minimum, it does not run and origami reports
  W102.

### Naming and documents

- Rule IDs have the form `ABAP-FIX-001`, and `CDS-FIX-001` for the rules
  of CDS sources. They are specified in
  `docs/REWRITES.md`, each with the name of the ABAP Cleaner rule it
  corresponds to.
- Rule tests use the directory scheme of the layout rules.
- The comparison page states for every ABAP Cleaner rule one of: implemented,
  planned, not planned.

### First version

- Three rules without a release dependency, one per kind of change:
  `COMPARISON_OPERATOR` (replace a token), `CHAIN_OF_ONE` (remove tokens),
  `NOT_IS` (reorder tokens). Since then a rule reports each change as a
  range of tokens and the sequence that replaces it (`docs/REWRITES.md`,
  "Edits"), which covers all three kinds.
- Available in the CLI and as a separate MCP tool. `--review` shows a note
  per rewrite. The VS Code extension, the GitHub Action and the playground
  follow later.
- `fix` is marked experimental: the behaviour of a rule may change in a minor
  version.

## Consequences

- Texts that promise "nothing else" for origami as a whole (README, website,
  the "Not a goal" label on the comparison page) have to be reworded when
  `fix` ships, so that the promise names `format`.
- The checker is a second implementation of every rule's pattern. That is
  the price of the proof and roughly doubles the work per rule.
- ABAP Cleaner stays necessary for the rules that are not planned. origami
  will not be a complete replacement.

## Classification

The 53 ABAP Cleaner rules of issues #131 to #137, classified on 2026-11-30
and revised on 2026-12-01, when the specifications of `ASSERT_EQUALS_BOOLEAN`
and `ASSERT_EQUALS_SUBRC`, and of `ABAP_DOC_LANG`, `ABAP_DOC_PARAMETERS` and
`PRAGMA_POSITION`, showed that they are not provable from the tokens, and on
2026-12-02, when the owner accepted `UNUSED_PARAMETERS` and
`UNUSED_VARIABLES` as warnings without a change. "Planned" often means a restricted form (for example `CREATE_OBJECT` without
`EXCEPTIONS` and without a dynamic type); `docs/REWRITES.md` will state the
limits per rule.

### Planned (35)

| Issue | Rules |
| --- | --- |
| #131 | `COMPARISON_OPERATOR`, `NOT_IS`, `MOVE_TO`, `ADD_TO_ETC`, `CALCULATION_ASSIGNMENT`, `CREATE_OBJECT`, `RAISE_TYPE`, `CALL_METHOD`, `DESCRIBE_TABLE`, `EQUALS_SIGN_CHAIN`, `STRING_TEMPLATE`, `VALUE_STATEMENT` |
| #132 | `CHECK_IN_LOOP`, `CHECK_OUTSIDE_LOOP`, `EXIT_OUTSIDE_LOOP`, `IF_BLOCK_AT_LOOP_END`, `IF_BLOCK_AT_METHOD_END` |
| #133 | `CHAIN_OF_ONE`, `DECLARATION_CHAIN`, `ESCAPE_CHAR_FOR_PARAMS`, `EMPTY_SECTIONS`, `IMPLICIT_TYPE`, `NEEDLESS_CLEAR`, `CLASS_DEFINITION`, `UNUSED_PARAMETERS`, `UNUSED_VARIABLES` |
| #134 | `EMPTY_COMMAND`, `NEEDLESS_PARENTHESES`, `EXPORTING_KEYWORD`, `RECEIVING_KEYWORD` |
| #135 | `COMMENT_TYPE`, `END_OF_COMMENT`, `PSEUDO_COMMENT` |
| #136 | `ASSERT_PARAMETER_ORDER` |
| #137 | `DDL_ANNO_NESTING` |

`CLASS_DEFINITION` as a rewrite rule is the fixed order of the additions
(`FINAL`, `FOR TESTING`, `RISK LEVEL`, `DURATION`, …), which ABAP Cleaner
1.29.2 changes on the corpus; its line breaks are a matter for `format`.

`UNUSED_PARAMETERS` and `UNUSED_VARIABLES` are planned as warnings without a
change (ABAP-FIX-043 and 044, W006 and W007): origami reports a parameter or
a local declaration that no token of its procedure mentions, and writes no
TODO comment and deletes no declaration. `UNUSED_VARIABLES` takes only data
that is never mentioned, not data that is written but never read.

### Not planned: not provable from the tokens (12)

| Rule | Reason |
| --- | --- |
| `READ_TABLE` | `sy-subrc` against an exception: the behaviour changes |
| `FINAL_VARIABLE` | macros, dynamic access, passing to `CHANGING` parameters of other objects |
| `LOCAL_DECLARATION_ORDER` | moving a declaration changes from where a local name hides an attribute |
| `SELF_REFERENCE_ME` | needs every attribute, inherited ones included |
| `ASSERT_CLASS` | replaces `ASSERT` by a project's own class, with different behaviour |
| `CONDENSE`, `TRANSLATE` | the statements accept flat structures, the functions do not; the type is not visible in the tokens |
| `ASSERT_EQUALS_BOOLEAN`, `ASSERT_EQUALS_SUBRC` | replace the call of one method of `CL_ABAP_UNIT_ASSERT` by another; that they behave alike rests on that class, not on the tokens (`docs/REWRITES.md`, ABAP-FIX-018 and 019) |
| `ABAP_DOC_LANG` | whether `lang="en"` names the original language is not in the file; removing it loses documented information or hides a syntax check warning (`docs/REWRITES.md`, ABAP-FIX-035) |
| `ABAP_DOC_PARAMETERS` | adds empty parameter documentation, whose validity is not documented, and deletes entries, which changes syntax check warnings (`docs/REWRITES.md`, ABAP-FIX-036) |
| `PRAGMA_POSITION` | its default moves only wrongly placed pragmas, which have no effect, so the move gives them one (`docs/REWRITES.md`, ABAP-FIX-037) |

### Not planned: scope, not proof (6)

- `TYPO`, `DDL_TYPO`: need a maintained word list and change prose.
- `DDL_CAMEL_CASE_NAME`, `CAMEL_CASE_NAME`, `CAMEL_CASE_IN_CDS_TEST`: need a
  maintained list of released SAP names.
- `CDS_TEST_CLASS_LINES`: concerns generated test classes only.

## Order

After the first three, the rules are built in packages: first those that
change tokens inside one statement, then those that add, remove or split
statements, then control flow, comments and pragmas, and CDS last. Each
package needs the three proofs above before it merges.
