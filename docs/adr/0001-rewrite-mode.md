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
`FINAL` for inline declarations, `READ TABLE … INTO` to a table
expression, and others of that kind (see "Classification"). `READ TABLE …
ASSIGNING` becomes `ASSIGN itab[ … ]` (ABAP-FIX-045, added 2026-12-17,
issue #265): unlike `wa = itab[ … ]`, `ASSIGN` with a table expression
raises no exception and sets `sy-subrc` and `sy-tabix` as `READ TABLE`
does, so the file shows all the rule needs; `INTO`, `REFERENCE INTO` and
`TRANSPORTING NO FIELDS` stay not planned for now. Removing `me->`, `CONDENSE`
and `TRANSLATE` are implemented only where the file itself shows what they
need: the type of the operand, or that no local name hides the member
(engine stage E5, `docs/REWRITES.md`). The reason:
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

### Rules that rest on a released SAP class

Added on 2026-12-02. Some rewrites replace the call of one method of a
released SAP class by the call of another (`assert_equals` by
`assert_true`). That the two calls behave alike cannot be read from the
tokens; it rests on the class. The owner admits such rules, as an
exception to "Which rules are admitted", under a second, marked **proof
basis: "released SAP class"**:

- The class is released (API state "released") and the rule names it.
  `docs/REWRITES.md` lists every property of the class the rewrite relies
  on and marks each as documented, with the documentation quoted, or as
  undocumented, seen only in the class's signature or source. The pattern
  is restricted so that the rewrite relies on nothing else.
- Every undocumented property has a test, written into `docs/REWRITES.md`
  with its expected result, that the owner runs on a system. The rule
  ships only when the results are recorded there and agree; a result that
  disagrees makes the rule "not planned" again.
- The three proofs above still apply. They prove the rewrite against its
  specification; the tests prove the properties of the class, for the
  release they ran on.
- Such a rule is marked wherever rules are listed: a first line "Proof
  basis: released SAP class" in its section of `docs/REWRITES.md`, a tag
  next to "planned" or "implemented" on the comparison page, the same mark
  in the configuration reference. No preset switches it on.

The basis is weaker than the tokens: a later release of the class could
change a property, and a class of the same name in another include of the
program is not visible. Rules with this basis: `ASSERT_EQUALS_BOOLEAN`
(ABAP-FIX-018) and `ASSERT_EQUALS_SUBRC` (ABAP-FIX-019), both on
`CL_ABAP_UNIT_ASSERT`; both are implemented, and the tests of the class
ran on SAP_BASIS 816 SP 1 (`docs/REWRITES.md`, "Rules that rest on a
released SAP class", "Results").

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
`PRAGMA_POSITION`, showed that they are not provable from the tokens. On
2026-12-02 `ASSERT_EQUALS_BOOLEAN` and `ASSERT_EQUALS_SUBRC` moved to
"Planned" with the proof basis of "Rules that rest on a released SAP
class" (marked † below). On 2026-12-02 the owner also accepted
`UNUSED_PARAMETERS` and `UNUSED_VARIABLES` as warnings without a change.
On 2026-12-02 `CONDENSE`, `TRANSLATE` and `SELF_REFERENCE_ME` moved to
"Planned" in a restricted form: only where the type of the operand, or the
absence of a local name that hides the member, is visible in the same
procedure (engine stage E5; `docs/REWRITES.md`, ABAP-FIX-040 to 042).
On 2026-12-17 `READ_TABLE` moved to "Planned" in a restricted form (issue
#265): only `READ TABLE … ASSIGNING` with a free key or `INDEX`, as
`ASSIGN itab[ … ]` (`docs/REWRITES.md`, ABAP-FIX-045).
"Planned" often means a restricted form (for example `CREATE_OBJECT` without
`EXCEPTIONS` and without a dynamic type); `docs/REWRITES.md` states the
limits per rule.

The heading "Planned" is the classification as it was made. Since then every
rule of the table has been built: ABAP-FIX-001 to 034 and 038 to 044 for the
ABAP rules (ABAP-FIX-043 and 044 as warnings that change nothing),
ABAP-FIX-045 and CDS-FIX-001, 43 rules of `origami fix` in all. ABAP-FIX-038 is built only
with the feature `cds-names` and is not in the playground. The comparison page
states the present status of each of the 53 rules.

### Planned (43)

| Issue | Rules |
| --- | --- |
| #131 | `COMPARISON_OPERATOR`, `NOT_IS`, `MOVE_TO`, `ADD_TO_ETC`, `CALCULATION_ASSIGNMENT`, `CREATE_OBJECT`, `RAISE_TYPE`, `CALL_METHOD`, `DESCRIBE_TABLE`, `EQUALS_SIGN_CHAIN`, `STRING_TEMPLATE`, `VALUE_STATEMENT`, `CONDENSE`, `TRANSLATE`, `READ_TABLE` (#265, `ASSIGNING` only) |
| #132 | `CHECK_IN_LOOP`, `CHECK_OUTSIDE_LOOP`, `EXIT_OUTSIDE_LOOP`, `IF_BLOCK_AT_LOOP_END`, `IF_BLOCK_AT_METHOD_END` |
| #133 | `CHAIN_OF_ONE`, `DECLARATION_CHAIN`, `ESCAPE_CHAR_FOR_PARAMS`, `EMPTY_SECTIONS`, `IMPLICIT_TYPE`, `NEEDLESS_CLEAR`, `CLASS_DEFINITION`, `UNUSED_PARAMETERS`, `UNUSED_VARIABLES` |
| #134 | `EMPTY_COMMAND`, `NEEDLESS_PARENTHESES`, `EXPORTING_KEYWORD`, `RECEIVING_KEYWORD`, `SELF_REFERENCE_ME` |
| #135 | `COMMENT_TYPE`, `END_OF_COMMENT`, `PSEUDO_COMMENT`, `TYPO` |
| #136 | `ASSERT_PARAMETER_ORDER`, `ASSERT_EQUALS_BOOLEAN` †, `ASSERT_EQUALS_SUBRC` † |
| #137 | `DDL_ANNO_NESTING`, `CAMEL_CASE_NAME` |

`CLASS_DEFINITION` as a rewrite rule is the fixed order of the additions
(`FINAL`, `FOR TESTING`, `RISK LEVEL`, `DURATION`, …), which ABAP Cleaner
1.29.2 changes on the corpus; its line breaks are a matter for `format`.

`UNUSED_PARAMETERS` and `UNUSED_VARIABLES` are implemented as warnings without a
change (ABAP-FIX-043 and 044, W006 and W007): origami reports a parameter or
a local declaration that no token of its procedure mentions, and writes no
TODO comment and deletes no declaration. `UNUSED_VARIABLES` takes only data
that is never mentioned, not data that is written but never read.

`TYPO` and `CAMEL_CASE_NAME` were "scope, not proof" until the owner
ordered them on 2026-12-02. Both are implemented in a restricted form that
meets the three proofs, each with a word or name list taken over from ABAP
Cleaner 1.29.2 (`docs/REWRITES.md`, ABAP-FIX-038 and 039): `TYPO` only in
comments of text, without literals, ABAP Doc and British spellings;
`CAMEL_CASE_NAME` only for components behind `-` and view names, each only
in a spelling that ABAP style could not have written, since a change of
letter case of a name is neutral anywhere but the tokens do not show where
a CDS name is meant.

### Not planned: not provable from the tokens (6)

| Rule | Reason |
| --- | --- |
| `FINAL_VARIABLE` | macros, dynamic access, passing to `CHANGING` parameters of other objects |
| `LOCAL_DECLARATION_ORDER` | moving a declaration changes from where a local name hides an attribute |
| `ASSERT_CLASS` | replaces `ASSERT` by a project's own class, with different behaviour |
| `ABAP_DOC_LANG` | whether `lang="en"` names the original language is not in the file; removing it loses documented information or hides a syntax check warning (`docs/REWRITES.md`, ABAP-FIX-035) |
| `ABAP_DOC_PARAMETERS` | adds empty parameter documentation, whose validity is not documented, and deletes entries, which changes syntax check warnings (`docs/REWRITES.md`, ABAP-FIX-036) |
| `PRAGMA_POSITION` | its default moves only wrongly placed pragmas, which have no effect, so the move gives them one (`docs/REWRITES.md`, ABAP-FIX-037) |

### Not planned: scope, not proof (4)

- `DDL_TYPO`: changes prose in CDS sources, and the fix engine has no edit of
  CDS comments (`docs/REWRITES.md`, E3 and E4).
- `DDL_CAMEL_CASE_NAME`, `CAMEL_CASE_IN_CDS_TEST`: need a maintained list
  of released SAP names.
- `CDS_TEST_CLASS_LINES`: concerns generated test classes only.

## Order

After the first three, the rules are built in packages: first those that
change tokens inside one statement, then those that add, remove or split
statements, then control flow, comments and pragmas, and CDS last. Each
package needs the three proofs above before it merges.
