# origami and ABAP Cleaner: layout comparison

Builds [site/abap-cleaner.html](../../site/abap-cleaner.html), the page that
shows the same code formatted by ABAP Cleaner's layout rules and by origami,
and lists every ABAP Cleaner rule next to origami's rules.

* `examples/`: the inputs, run through both tools as they are.
* `Compare.java`: runs ABAP Cleaner through its Java API (the same way as
  [the benchmark](../abap-cleaner-bench/Bench.java)), not through its
  launcher.
* `rules.tsv`: every ABAP Cleaner rule, run alone over the test corpus; the
  last column counts files where more than whitespace and letter case
  changed.
* `build.py`: runs both tools on the examples and writes the page in the
  website's design system (the same head, nav and footer as `site/index.html`;
  its own CSS in `site/compare.css`, its one script `site/compare.js`). The
  page's sentences are in `COPY` near the top, the examples' texts in
  `EXAMPLES` and the four differences in `STEPS`; every count is computed. The two
  tables of what origami does for each rule are written by hand: `MAP` for the
  layout rules (check it when a STYLE rule changes) and `FIX` for the rules
  that change code (check it when the ADR or REWRITES.md changes).
* `fix-compare.tsv`, `fix-compare-statements.tsv`: the rewrite rules of
  `origami fix` against the corresponding ABAP Cleaner rules on the ABAP
  files of the corpus, written by `cargo xtask fix-compare` (see
  [REWRITES.md](../../docs/REWRITES.md#verification)): the counts per rule,
  and every statement in which the outputs differ, with the documented
  difference it belongs to or "unexplained". For CDS-FIX-001 the unit is a
  scope of the DDLS, DDLX, DCL and SRVD files, and ABAP Cleaner runs twice:
  with its defaults and with `SortOrder` "keep as is" (the rows
  `CDS-FIX-001` and `CDS-FIX-001-keep`).

## Status of each rule

The comparison and its examples are about layout: formatting never changes
code. For each ABAP Cleaner rule the page shows one status:

| Status | Rules | Meaning |
| --- | --- | --- |
| Same, Own layout, No | the layout rules (`MAP`) | origami formats it the same way, with its own layout, or not at all |
| Implemented | 42 | the rule exists in `origami fix`, the separate opt-in command; the ID links to [REWRITES.md](../../docs/REWRITES.md); a rule whose proof rests on a released SAP class says so in its note ("Proof basis: released SAP class", ADR 0001) |
| Planned | 0 | planned for `origami fix` (none at the moment) |
| Not planned | 11 | not planned for `origami fix`, with the one-line reason of the ADR |

The last three follow the classification in
[ADR 0001](../../docs/adr/0001-rewrite-mode.md) exactly (`FIX` and `PLANNED`
in `build.py`): its 42 planned rules are all implemented, and its
two lists of rules that are not planned make 11. The script stops if an ABAP
Cleaner rule is in neither `MAP` nor `FIX`. The counts on the page come from
these tables, so the numbers above change only when the tables do.
When a rule of `origami fix` ships, move it from planned to implemented in
`FIX` (status `fixed`, its ABAP-FIX ID, a one-line note); the link to
REWRITES.md is computed from the rule's heading there.

## The layout-only profile

ABAP Cleaner's default profile, reduced to:

* all rules in the groups Empty lines, Spaces, Pretty printer, Alignment and
  the CDS groups for spaces, alignment, empty lines, line breaks and
  annotations;
* minus the rules there that change names, comments or code: CamelCase for
  CDS names (3 rules), test classes for CDS views, typo correction in DDL
  comments, and rearranging annotations;
* plus "Move AND/OR etc. from line end to next line start", which only moves
  line breaks;
* with default options, except that "Remove notorious 'do not include other
  source files here!!!' comments" is off.

On the 1,964 ABAP and 144 CDS files of the test corpus (2026-11-23) this
profile changes no code and deletes no comment. The one change of token
order: a closing bracket moved in front of an end-of-line comment or a
pragma.

## Run

```sh
cargo build --release -p abap-origami
ABAP_CLEANER_PLUGINS=~/.vscode/extensions/saposs.abap-cleaner-<version>-<os>/binary/abapcleaner.app/Contents/Eclipse/plugins \
  python3 scripts/abap-cleaner-compare/build.py          # add --scan to redo rules.tsv (about 30 minutes)
```

The rewrite comparison (about 20 seconds; fails on an unexplained
difference):

```sh
cargo build --release -p xtask
ABAP_CLEANER_PLUGINS=… target/release/xtask fix-compare   # optional: a work directory for ABAP Cleaner's outputs
```
