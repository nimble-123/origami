# origami in CI

<!-- x-release-please-start-version -->

All variants download a released binary and run `origami --check`: exit 0 if
everything is formatted, 1 if a file would change, 2 for a structural error
(see [CLI.md](CLI.md)). The version below is the current release.
Each release ships a `.sha256` file next to every binary.

To introduce origami into an existing code base without reformatting
everything, check only what a change touches: `--changed <base revision>`.

## GitHub Actions

```yaml
name: origami
on: [pull_request]
permissions:
  contents: read
  security-events: write   # only for sarif: "true"
jobs:
  format:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0       # only for --changed
      - uses: nimble-123/origami@v0.8.1
        with:
          args: --check --changed origin/${{ github.base_ref }}
          sarif: "true"        # findings as code-scanning annotations
```

Without `version`, the action downloads the release that matches the tag it
is used at (`@v0.8.1`), else the latest release. When the action is pinned by
commit SHA or used at a branch or another floating ref, the binary version is
not pinned with it: the action prints a warning (it does not fail) and
installs the newest release. Set `version: v0.8.1` to pin the binary as well.

"The newest release" means the newest one that has a binary and a `.sha256`
file for the runner: release-please creates a release when it tags, and the
binaries are attached some time later, so the action skips a release that has
none yet. It fails, with a message, if none of the 30 newest releases has one.

The action checks the checksum of the download and its build provenance
attestation. Releases made before attestations existed have none; for them it
prints a warning and checks the checksum only, unless `require-attestation:
"true"` is set, which refuses them. Only "there is no attestation" (HTTP 404 or
an empty list) counts as none: any other error while looking it up (rate limit,
server error, a token without access) fails the step, as does a binary whose
attestation does not verify.

### Rewrite rules in CI

[`origami fix`](CLI.md#origami-fix) (experimental) applies the opt-in rewrite
rules and then formats. In the action it is an `args` value that starts with
the word `fix`; nothing else changes. The rules are not an input of the
action: they come from `[fix]` in the `origami.toml` of the repository
(`rules`, and `abap_release` for the rules that need it). Without a list,
`origami fix` rewrites nothing and only formats.

<!-- x-release-please-end -->
The action needs origami v0.6.0 or later for `fix`: an older release does not
know the command. When `args` starts with `fix` and the installed binary is
older, the action stops with a message that says so.
<!-- x-release-please-start-version -->

`fix` must be the first word of `args`, as in the command line. The action
puts its own arguments (`--diagnostics sarif`) behind yours. `--lines` and
`--changed` are not supported by `fix` and end the run with exit 3.

**Check: fail the job when a rewrite or a layout change is pending.**

```yaml
name: origami fix
on: [pull_request]
permissions:
  contents: read
jobs:
  rewrites:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: nimble-123/origami@v0.8.1
        with:
          args: fix --check
```

Nothing is written. The log lists the files that would change (`CHANGE path`),
and the step ends with the exit code of the command:

| Exit code | Meaning |
|---|---|
| 0 | nothing to rewrite, nothing to format |
| 1 | a rule or the formatter would change at least one file |
| 2 | a file has a structural error and was left as it is |
| 3 | configuration or usage error: invalid `origami.toml`, an unknown rule ID (E020), `--lines` or `--changed` (E021) |
| 4 | an I/O error, for example a path that does not exist |
| 5 | with `--strict`: a warning, for example W102 (a rule in `fix.rules` needs `abap_release`) or W005 (a rewrite failed its check and was discarded) |

The full table is in [CLI.md](CLI.md#exit-codes). Without `--strict` a W102
or W005 is only a warning: the run goes on and the
exit code is 0 or 1. To see the rewrites before you accept them, run
`origami fix --review` locally.

**Write, then commit: the action rewrites the files in the workspace.**

`args` replaces the default `--check`, so `args: fix` writes the files, and the
action does nothing more: it neither commits nor pushes. A later step does that, here with the `gh` CLI
of the runner and no further action. The repository setting "Allow GitHub
Actions to create and approve pull requests" must be on.

```yaml
name: origami fix
on: workflow_dispatch
permissions:
  contents: write
  pull-requests: write
jobs:
  rewrites:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: nimble-123/origami@v0.8.1
        with:
          args: fix
      - name: Open a pull request with the rewrites
        env:
          GH_TOKEN: ${{ github.token }}
          BASE: ${{ github.ref_name }}
        run: |
          if git diff --quiet; then
            echo "Nothing to rewrite."
            exit 0
          fi
          git config user.name "github-actions[bot]"
          git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
          git switch -c origami/fix
          git commit -a -m "chore: apply origami fix"
          git push origin origami/fix
          gh pr create --fill --base "$BASE"
```

A pull request that a workflow opens with `github.token` does not start other
workflows; use a token of your own if the checks must run on it. Review such a
pull request like any code change: the rewrites are checked against the rules'
specification, not against the ABAP compiler.

`sarif: "true"` works with `fix` as it does without: the diagnostics go to
code scanning (the job needs `security-events: write`). A pending rewrite is
not a result there, as a pending layout change is not one either; the results
are the warnings and errors (W005, W102, E020 and so on). The log and the exit
code tell that a rewrite is pending.

To run `origami fix` before each commit with the pre-commit framework, use a
local hook; the hooks of this repository run the plain command only:

```yaml
repos:
  - repo: local
    hooks:
      - id: origami-rewrite
        name: origami fix
        entry: origami fix
        language: system
        files: \.(abap|asddls|asddlxs|asdcls|asbdef|srvdsrv|acds)$
```

## GitLab CI

```yaml
origami:
  image: debian:stable-slim
  variables:
    ORIGAMI_VERSION: "0.8.1"
    GIT_DEPTH: 0
  before_script:
    - apt-get update -qq && apt-get install -y -qq curl ca-certificates git
    - curl -fsSL -o origami "https://github.com/nimble-123/origami/releases/download/v${ORIGAMI_VERSION}/origami-${ORIGAMI_VERSION}-x86_64-unknown-linux-musl"
    - curl -fsSL -o origami.sha256 "https://github.com/nimble-123/origami/releases/download/v${ORIGAMI_VERSION}/origami-${ORIGAMI_VERSION}-x86_64-unknown-linux-musl.sha256"
    - echo "$(cut -d' ' -f1 origami.sha256)  origami" | sha256sum -c -
    - chmod +x origami
  script:
    # In merge requests: only the lines the merge request changes.
    - if [ -n "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME" ]; then
        git fetch -q origin "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME";
        ./origami --check --diff --changed "origin/$CI_MERGE_REQUEST_TARGET_BRANCH_NAME";
      else
        ./origami --check;
      fi
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH
```

## Azure Pipelines

```yaml
variables:
  ORIGAMI_VERSION: "0.8.1"

steps:
  - checkout: self
    fetchDepth: 0
  - script: |
      set -e
      base="https://github.com/nimble-123/origami/releases/download/v$(ORIGAMI_VERSION)"
      name="origami-$(ORIGAMI_VERSION)-x86_64-unknown-linux-musl"
      curl -fsSL -o origami "$base/$name"
      curl -fsSL -o origami.sha256 "$base/$name.sha256"
      echo "$(cut -d' ' -f1 origami.sha256)  origami" | sha256sum -c -
      chmod +x origami
      ./origami --check --diff
    displayName: origami
```

## Any other CI, or without released binaries

```sh
cargo install --locked abap-origami   # once v1.0 is on crates.io
origami --check
```

<!-- x-release-please-end -->

The JSON diagnostics (`--diagnostics json`, on stderr) follow
[schemas/diagnostics.v1.json](../schemas/diagnostics.v1.json);
`--diagnostics sarif` produces SARIF 2.1.0 for tools that read it.

## origami's own CI

For contributors: `.github/workflows/ci.yml` skips the jobs that build and
test the code when a pull request changes only documentation (the `changes`
job decides). Files under `site/` and `docs/assets/` are documentation for
that decision, with one exception: `site/build.sh` copies several of them
(`site/{index.html,abap-cleaner.html,style.css,compare.css,*.js,samples/*,fonts/*,assets/**}` and files
from `docs/assets/`), so a change to any of them still runs the `wasm` job,
which builds the site, while the other code jobs are skipped.

The `corpus` job also proves the rewrite rules of `origami fix` on the test
corpus: `cargo xtask fix-oracle` runs each rule alone and all together,
checks that a second run changes nothing, and has abaplint parse every
rewritten file ([REWRITES.md](REWRITES.md#verification)). The comparison
with ABAP Cleaner needs its binaries and runs locally only.

The `action` job runs the composite action itself (`uses: ./`) on
`tests/action-fixture` with a pinned, released `version`, so that a change to
`action.yml` is exercised before it ships. The pin is not updated by
release-please; raise it by hand when the action needs a newer binary. The job
also runs `fix` through the action (pinned to v0.6.0, the first release with
the command) on `tests/action-fixture/fix`: `fix --check` passes on a rewritten
file and fails with exit code 1 on one with a pending rewrite, and `fix`
writes it. It runs without the permission for SARIF, so the upload is not part
of it.
