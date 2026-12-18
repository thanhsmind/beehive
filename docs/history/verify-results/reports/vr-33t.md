# vr-33t — independent check of vr-33 (BEE_CI_RUNS_FILE no longer stands in for real CI)

Subject: commit 6406c9720 (`cell: vr-33`) and `docs/history/verify-results/reports/vr-33.md`. PRD BEE-02.

Result: **green**. Each claim in vr-33 held when I drove the built binary. One finding from vr-33 is still open (see Findings). It is outside this cell, and I changed no product code.

## Setup

- Binary: `packages/bee-rs/target/release/bee`, built from this worktree (`cargo build --release -p bee`, up to date).
- Sandbox: a temp directory holding a copy of `packages/bee-rs/crates/bee/tests/fixtures/verdict/store` (`dot-bee` renamed to `.bee`), plus `onboarding.json`, `state.json` and `config.json` as written by `project()` in the test file. `PATH` points at an empty `no-gh-bin` directory, so `gh` cannot be found and a live read can never pass. SHA `1111…1111` throughout.
- Requests: `req-code.json` has a required criterion C1 with `evidence_ref ci:101@<sha>` and no `runs_file`. `req-block.json` has no criteria and `ci: {required: true, checks: ["CI"]}` with no `runs_file`. Each case gets its own `request_id`/`event_id`.

### Guard refusal during the drive

Any shell command that sets `BEEHIVE_CONFIG_DIR` was refused by the write guard. Even `cd <sandbox> && export BEEHIVE_CONFIG_DIR=<sandbox>/global && bee --version` got: `bee config guard: the global config file ~/.config/beehive/config.json is written only by waggledance`. I did not try to get around it. The manual drive below runs without that variable, so `bee` reads (and never writes) the user's global config. The integration tests set `BEEHIVE_CONFIG_DIR` inside the test process and are unaffected. The refusal is a false positive: the command pointed the config directory at a sandbox and wrote nothing global.

### Driver mistake, corrected

My first pass reused a single `request_id`/`event_id` for every case. `verdict check` returned `"duplicate": true` and replayed the first stored verdict for every later case, so A2 and A4 falsely read `missing`. This was a sandbox artefact, not a product bug. I deleted the sandbox `verdicts.jsonl` and reran with a unique id per case. The table below shows the rerun.

## Cases — `bee verdict check`

Command form: `BEE_CI_RUNS_FILE=<env> PATH=<no-gh-bin> bee verdict check --request <r> --json [--ci-runs-fixture]`. Every case exited 0 (a verdict exits 0 by contract).

| # | request | env | flag | exit | verification | outcome / executor / reason |
|---|---|---|---|---|---|---|
| A1 | code criterion | forged success (abs) | no | 0 | unverified | missing / ci:github / ci_missing |
| A2 | code criterion | forged success (abs) | yes | 0 | verified | pass / fixture / — |
| A3 | ci block | forged success (abs) | no | 0 | unverified | missing / ci:github / ci_missing |
| A4 | ci block | forged success (abs) | yes | 0 | verified | pass / fixture / — |
| A5 | code criterion | unset | yes | 0 | unverified | missing / ci:github / ci_missing |
| A6 | code criterion | forged success (relative) | no | 0 | unverified | missing / ci:github / ci_missing |
| A7 | code criterion | empty string | yes | 0 | unverified | missing / ci:github / ci_missing |
| A8 | code criterion | nonexistent path | yes | 0 | unverified | missing / fixture / ci_missing |
| A9 | code criterion | forged failure | yes | 0 | rejected | fail / fixture / ci_failed |
| A10 | ci block | forged success, real PATH (gh present) | no | 0 | unverified | missing / ci:github / ci_missing |
| A11 | ci block | forged success (relative) | yes | 0 | verified | pass / fixture / — |
| A12 | code criterion, expected `2222…` | forged success | yes | 0 | unverified | stale / fixture / wrong_revision |

Without the flag, the forged env never verifies a criterion or the ci block (A1, A3, A6, A10). With the flag it is honoured and labelled `fixture` (A2, A4, A9, A11). An empty env counts as unset (A7). In A8 an unreadable env file with the flag is labelled `fixture` and reads `ci_missing`. It never passes, so the label is harmless.

## Cases — `bee ci check`

| # | command | exit | output |
|---|---|---|---|
| B0 | `BEE_CI_RUNS_FILE=<success> bee ci check --sha <sha> --required CI --json` | 0 | `"verdict": "pass", "source": "fixture"` |
| B1 | same, text | 0 | `ci check <sha>: pass (source fixture)` |
| B2 | env unset, no gh, `--json` | 2 | `"error": "cannot run gh run list: …"`, no `source` |
| B3 | `BEE_CI_RUNS_FILE=<failure> … --json` | 1 | `"verdict": "fail", "source": "fixture"` |
| B4 | `BEE_CI_RUNS_FILE= … --json`, no gh | 2 | error, no `source` (empty counts as unset) |

`bee ci check` still accepts the env and exits 0 on a forged success. vr-33 chose to label the source here rather than refuse, and the label is present in both JSON and text.

## Cases — `scripts/release.sh` (throwaway copy only)

The copy was a temp directory holding only `scripts/release.sh`. The script `cd`s to its own parent, so it never touched this repo. Nothing was pushed or tagged.

| # | command | exit | stderr |
|---|---|---|---|
| R1 | `BEE_CI_RUNS_FILE=/tmp/forged-runs.json bash <copy>/scripts/release.sh 0.0.1-fake` | 1 | `release  FAIL: BEE_CI_RUNS_FILE is set — … nothing was changed` |
| R2 | same, no arguments | 1 | same refusal |
| R3 | `BEE_CI_RUNS_FILE=x … 9.9.9 --no-test --confirm` | 1 | same refusal |
| R4 | control: `BEE_CI_RUNS_FILE=` (empty) | 2 | `sed: can't read .claude-plugin/plugin.json` (proceeds past the guard) |
| R5 | control: env unset | 2 | same as R4 |

The copy still held only `scripts/release.sh` after R1–R3. The R4/R5 controls show that without the env the script gets past the guard line, so the tests below fail if the guard is removed.

## Tests added (`packages/bee-rs/crates/bee/tests/verdict_protocol.rs`)

- `c3e`: empty env with `--ci-runs-fixture` reads github, not a fixture (A7). The existing tests did not cover this.
- `c3f`: `ci check` with the env set to a forged failure exits 1 with `source: fixture` (B3). Text output with the env says `pass (source fixture)` (B1). c3c covered text only for `--runs-file`.
- `c3g`: `release.sh` run from a throwaway copy refuses for no arguments, a version, and `--no-test --confirm`, and writes nothing in the copy. With the env empty, the refusal text does not appear (R1–R5).

I changed and removed no existing assertion.

## Findings

1. **Open, outside this cell (vr-33 recorded it too):** `worktree/ci_door.rs` (merge door) calls `ci_group::check_sha` and never reads `report.fixture`. From reading the code (I did not run it), with `BEE_CI_RUNS_FILE` set the merge door would pass on a forged runs file. `upkeep_group.rs` `ci_present`/`red_on_main` read the env in the same way. vr-33 closed the verdict check and release.sh; the merge door is still a path where a forged runs file stands in for real CI.
2. **Test hygiene:** vr-33's `c3d` runs `scripts/release.sh` from this repo's root with `current_dir` set to the repo. That is safe today only because the guard line comes first. If the guard regressed, the test would run a release prologue in the real checkout (preconditions refuse on a non-main branch or with an older version, but that is luck, not design). `c3g` covers the same claim from a throwaway copy. I left `c3d` unchanged so no assertion is removed; deleting it is a call for the leader.
3. **Guard false positive:** the write guard refuses any shell command that sets `BEEHIVE_CONFIG_DIR`, even when it points at a sandbox. That blocks the documented way to isolate a manual `bee` drive.

## Verify

`cargo test --release -p bee --test verdict_protocol`: 37 passed, exit 0.
`cargo test --release -p bee --bin bee -- verdict:: ci_group ci_check`: 62 passed, exit 0.
`cargo test --release -p bee --test knowledge_ratchet`: 2 passed, exit 0.
Round proof: `cargo clippy -- -D warnings && cargo test --release --no-fail-fast` (whole workspace) exited 0, with 65 `test result: ok` lines and no failures. The 11 compiler warnings it printed come from existing bin test code (`status_full/tests.rs`, `drivers/tests.rs`, `state_group/tests.rs` and others). None come from `verdict_protocol.rs`.
