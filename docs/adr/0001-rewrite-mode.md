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
`FINAL` for inline declarations, removing `me->`, omitting `EXPORTING`,
`READ TABLE` to a table expression, and others of that kind. The reason:
origami has no type system and reads one file at a time, so it could not tell
when such a rewrite changes behaviour. Whoever needs these rules keeps ABAP
Cleaner for them.

Diagnostics that change nothing (for example "unused parameter") are declined
for now. They would make origami a linter and need the same knowledge.

### How a rewrite is proven

1. At run time. A rule reports every place it changed. A checker, written
   independently of the rule, confirms that the tokens outside these places
   are identical and that every place matches the rule's before/after
   pattern. If the check fails, the statement stays as written and origami
   reports a warning code of its own.
2. In CI. abaplint parses every rewritten statement in the corpus without
   errors.
3. In CI. The output of each rule on the corpus equals ABAP Cleaner's output
   for the corresponding rule, or each difference is documented.

A rule ships only when all three hold. The documentation states that
equivalence is shown against ABAP Cleaner and abaplint, not against the ABAP
compiler.

### Pipeline and configuration

- `fix` rewrites first and formats afterwards. The formatter's token
  self-check runs against the rewritten token stream, so the two checks stay
  separate. There is no `fix` without formatting.
- Every rule is off until it is switched on by name in a `[fix]` section of
  `origami.toml`. A preset that mirrors ABAP Cleaner's defaults may follow
  once enough rules exist.
- A setting `abap_release` arrives with the first rule that needs it. Each
  such rule carries a minimum release; without the setting it does not run.

### Naming and documents

- Rule IDs have the form `ABAP-FIX-001`. They are specified in
  `docs/REWRITES.md`, each with the name of the ABAP Cleaner rule it
  corresponds to.
- Rule tests use the directory scheme of the layout rules.
- The comparison page states for every ABAP Cleaner rule one of: implemented,
  planned, not planned.

### First version

- Three rules without a release dependency, one per kind of change:
  `COMPARISON_OPERATOR` (replace a token), `CHAIN_OF_ONE` (remove tokens),
  `NOT_IS` (reorder tokens).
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

## Open

- The classification of each of the 53 rules as planned or not planned.
- The order of rules after the first three.
