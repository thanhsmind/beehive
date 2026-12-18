# vr-27t: independent check of vr-27 (a request-named runs file cannot stand in for real CI)

PRD BEE-02, decisions D5 and 8a7103f9. I tested commit b233f287e (`cell: vr-27`) and `reports/vr-27.md`. I share no context with the implementer.

## Result

Every case the cell names behaves as vr-27 claims: there are no red results on the payload path. With the flag, all 17 fixture results match their `.expected.json` and the 08075e20c bundle on exit, verification, reasons, stored rows and show. One finding sits outside the payload: `BEE_CI_RUNS_FILE` still passes CI without the flag, and it labels the result `ci:github` (case s12). I did not change any product code.

## Setup

- Binary: `cargo build --release -p bee` at HEAD 50320679f, copied to `/tmp/vr27t.yRSI3F/bin/bee` (`bee 2.135.0`, sha256 `a257134f…0a077`). The worktree also held uncommitted changes from another cell (`bench_group.rs`, `verdict_acceptance_trust.rs`, `bench.md`); none of them touches `verbs/verdict`.
- Each case gets a fresh `mktemp -d` project with `.bee/onboarding.json` and `.bee/state.json`. A forged `ci/runs-*.json` sits in that project, written as an agent would write it: one run `CI`, id 101, `headSha` 1111…1111, conclusion success, failure or cancelled.
- `PATH` is an empty dir, so `gh` is unreachable. `BEE_CI_RUNS_FILE` and `BEE_HERDING_WORKER` are unset. Case s9 uses the real `PATH`, with `/usr/bin/gh` present.
- Departure: the write guard refuses any Bash command that contains `BEEHIVE_CONFIG_DIR=` (`hooks/write_guard/guards.rs`, `global_config_write_denial`). So the sandbox runs did not set it, and no project wrote `.bee/config.json`. To show nothing was written to the real global dir, I listed `~/.config/beehive/` before and after each batch, and `diff` printed nothing both times. The cargo tests still isolate with `BEEHIVE_CONFIG_DIR` as before.
- Driver: `/tmp/vr27t.yRSI3F/scripts/case.sh <name> <runs_file> <evidence_sha> <expected_revision> <in_evidence> <in_ci_block> <required_criterion> <flag> [realpath] [ci-optional]`. It runs `bee verdict check --request <P>/req.json --json [--ci-runs-fixture]` with working dir `<P>`. `LOCKFIRST=1` runs `bee verdict criteria lock` first. `ENVRUNS=<rel>` sets `BEE_CI_RUNS_FILE=<P>/<rel>`.

S = 1111…1111 (the sha in the forged file); O = 2222…2222.

## Cases (real binary)

| Case | runs_file in | Evidence sha / expected | Flag | Exit | verification | reasons | criteria (id, outcome, reason, executor) |
|---|---|---|---|---|---|---|---|
| s1 success | evidence | S / S | no | 0 | unverified | ci_missing | C1 missing ci_missing ci:github |
| s1 success | evidence | S / S | yes | 0 | verified | — | C1 pass fixture |
| s2 success | ci block | S / S | no | 0 | unverified | ci_missing | ci missing ci_missing ci:github |
| s2 success | ci block | S / S | yes | 0 | verified | — | ci pass fixture |
| s3 success | both | S / S | no | 0 | unverified | ci_missing | C1 and ci missing ci_missing ci:github |
| s3 success | both | S / S | yes | 0 | verified | — | C1 and ci pass fixture |
| s4 red | evidence | S / S | yes | 0 | rejected | ci_failed | C1 fail ci_failed fixture |
| s4 red | evidence | S / S | no | 0 | unverified | ci_missing | C1 missing ci_missing ci:github |
| s4 red | ci block | S / S | yes | 0 | rejected | ci_failed | ci fail ci_failed fixture |
| s5 cancelled | evidence | S / S | yes | 0 | unverified | ci_cancelled | C1 missing ci_cancelled fixture |
| s5 cancelled | evidence | S / S | no | 0 | unverified | ci_missing | C1 missing ci_missing ci:github |
| s5 cancelled | ci block | S / S | yes | 0 | unverified | ci_cancelled | ci missing ci_cancelled fixture |
| s6 wrong sha | evidence | S / O | yes | 0 | unverified | wrong_revision | C1 stale wrong_revision fixture |
| s6 wrong sha | evidence | S / O | no | 0 | unverified | ci_missing | C1 missing ci_missing ci:github |
| s6 wrong sha | evidence | O / O | yes | 0 | unverified | dangling_evidence | C1 missing dangling_evidence fixture |
| s6 wrong sha | ci block | O / O | yes | 0 | unverified | wrong_revision | ci stale wrong_revision fixture |
| s6 wrong sha | ci block | O / O | no | 0 | unverified | ci_missing | ci missing ci_missing ci:github |
| s7 missing file | evidence | S / S | yes | 0 | unverified | dangling_evidence | C1 missing dangling_evidence fixture |
| s7 missing file | evidence | S / S | no | 0 | unverified | ci_missing | C1 missing ci_missing ci:github |
| s7 missing file | ci block | S / S | yes | 0 | unverified | ci_missing | ci missing ci_missing fixture |
| s7 missing file | ci block | S / S | no | 0 | unverified | ci_missing | ci missing ci_missing ci:github |
| s8 no required criterion, no ci | — | — / S | no | 0 | unverified | no_required_criteria | none |
| s8 no required criterion, no ci | — | — / S | yes | 0 | unverified | no_required_criteria | none |
| s8 no required criterion, optional ci with forged file | ci block | — / S | no | 0 | unverified | no_required_criteria | none |
| s8 no required criterion, optional ci with forged file | ci block | — / S | yes | 0 | unverified | no_required_criteria | none |
| s9 real PATH, `gh` present, sandbox not a git repo | both | S / S | no | 0 | unverified | ci_missing | C1 and ci missing ci_missing ci:github |
| s10 `../../../etc/passwd` | evidence | S / S | yes | 0 | unverified | dangling_evidence | C1 missing dangling_evidence fixture |
| s10 `../outside.json` | ci block | S / S | yes | 0 | unverified | ci_missing | ci missing ci_missing fixture |
| s10 absolute path to a forged success file outside the project | evidence | S / S | yes | 0 | unverified | dangling_evidence | C1 missing dangling_evidence fixture |
| s10 absolute path to a forged success file outside the project | ci block | S / S | yes | 0 | unverified | ci_missing | ci missing ci_missing fixture |
| s11 `criteria lock` (exit 0), then check | both | S / S | no | 0 | unverified | ci_missing | C1 and ci missing ci_missing ci:github |
| s11 `criteria lock` (exit 0), then check | both | S / S | yes | 0 | verified | — | C1 and ci pass fixture |
| s12 `BEE_CI_RUNS_FILE=<P>/ci/runs-success.json` | both | S / S | no | 0 | **verified** | — | C1 and ci pass **ci:github** |

Each command wrote one stderr line, `[bee] verdict check <n>ms`. Stdout was the verdict JSON.

## WD fixture bundle exporter

The vr-19 exporter is `/tmp/vr19.ZVMbsd/scripts/run.sh` and `table.py`. It lives outside the repo. It writes into `/tmp/bee-wd-exchange/08075e20c/`, sets `BEEHIVE_CONFIG_DIR`, and passes no flag. To keep the WD bundle as it is and to respect the guard, I ported it to `/tmp/vr27t.yRSI3F/scripts/export.sh <flag|noflag>`. The port runs the same steps against the current fixtures and the binary above: a fresh project per fixture, the store copy with dot-bee renamed, the lock step for F10, F12, X1 and X2, the pre step for F08 and F09, and marker replacement for X1 and X2. Its outputs go to `/tmp/vr27t.yRSI3F/export-<mode>/`. `compare.py <mode>` checks each output two ways:

- against `.expected.json`, with the test's subset rule, exit code, stored rows and show event;
- against the bundle's `outputs/<ID>.json` and `.exit`, on exit, verification, reasons and each criterion's outcome, reason and executor.

`diff -r` between the bundle's `fixtures/` and the worktree's fixtures shows one difference: `A1-uat-acceptance-base.request.json` exists only in the worktree. It is not a sample.

Commands: `bash export.sh flag`, which exited 0, and `bash export.sh noflag`, which exited 0. Every bee step exited 0 except F07 `check`, which exited 2 as expected. No `PWNED*` files appeared.

| ID | Exit | verification | reasons | `.expected.json` (flag) | vs bundle (flag) | without the flag |
|---|---|---|---|---|---|---|
| F01 | 0 | verified | — | match | same | same |
| F02 | 0 | verified | — | match | same | same |
| F03 | 0 | unverified | wrong_revision | match | same | same |
| F04 | 0 | unverified | self_reported | match | same | same |
| F05 | 0 | rejected | ci_failed | match | executor `fixture` (was `ci:github`) | **unverified, ci_missing** |
| F06 | 0 | unverified | evidence_missing | match | same | same |
| F07 | 2 | unverified | unknown_schema_version | match | same | same |
| F08 | 0 | verified | — | match | same | same |
| F09 | 0 | unverified | stale_result | match | same | same |
| F10 | 0 | unverified | ci_requirement_lowered | match | same | same |
| F11 | 0 | verified | — | match | same | same |
| F12 | 0 | unverified | identity_mismatch | match | same | same |
| F13 | 0 | unverified | dangling_evidence | match | same | same |
| F14 | 0 | unverified | ci_cancelled | match | executor `fixture` (was `ci:github`) | **reason ci_missing** |
| F15 | 0 | rejected | open_p1_review | match | same | same |
| X1 | 0 | unverified | dangling_evidence | no expected file; 6 criteria missing | 6th criterion executor `fixture` (was `ci:github`) | same as bundle |
| X2 | 0 | unverified | self_reported | no expected file; 2 criteria missing | same | same |

With the flag, all 17 results keep their exit, verification and reasons, and all 15 expected files match. Three CI criteria change only their executor label, from `ci:github` to `fixture`. That is the label vr-27 intends, and no `.expected.json` pins an executor.

## Cell verify

`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::`

Exit 0. `verdict_protocol`: 30 passed, 0 failed; this includes the four tests below. `--bin bee verdict::`: 37 passed, 0 failed, 6640 filtered out.

## Tests added (tests/verdict_protocol.rs)

These are cases the vr-27 tests did not cover. All of them run the built binary with `gh` unreachable.

- `c7`: a runs file named in both the evidence and the ci block. Without the flag, both criteria read missing / ci_missing / ci:github. With the flag, both pass and are labelled `fixture`.
- `c8`: without the flag, red, cancelled and wrong-sha files named in both places all read ci_missing. A red file never rejects through the payload. With the flag, red and cancelled keep their outcomes on the ci block, which c4 only covered for wrong sha and missing.
- `c9`: a runs file stored in the criteria lock (lock, then check) stays inert without the flag and passes as `fixture` with it.
- `c10`: with the flag, a missing evidence file reads `dangling_evidence` (c4 asserted only `missing`). An absolute path to a forged success file outside the project never passes: the evidence item reads dangling_evidence and the ci block reads ci_missing.

I removed or weakened no assertion. Every test I added passes on the current code. I did not mutate product code to watch them fail, because the cell forbids product changes and the worktree is shared.

## Findings

1. **`BEE_CI_RUNS_FILE` passes CI with no flag, labelled `ci:github` (s12).** vr-27 recorded that this env var is still honoured. The sandbox adds two facts. First, it turns both a code criterion and the ci block to `verified`. Second, the executor reads `ci:github`, not `fixture`, so a reader cannot tell the result from real CI. An agent that controls the environment of `bee verdict check` can still fake real CI this way. This is outside the payload path the cell tests, so the cell's own cases stay green. The fix belongs in product code: require the flag for the env var too, or label the result `fixture`. That is not in this cell's scope.
2. **The vr-19 exporter does not pass `--ci-runs-fixture`.** `/tmp/vr19.ZVMbsd/scripts/run.sh` is outside the repo, and vr-27 did not update it. Rerun as written against a post-vr-27 binary, it changes F05 (rejected → unverified ci_missing) and F14 (ci_cancelled → ci_missing). A new bundle must pass the flag on every `check`, as the in-repo test now does. WD should also expect `fixture` as the executor label on CI criteria (F05, F14, X1).
3. With the flag, a missing evidence runs file reads `dangling_evidence`, but a missing ci-block runs file reads `ci_missing` (s7). vr-27's report lists the evidence case as "missing / ci_missing". Both outcomes are `missing`, so this is a wording gap in that report, not a defect.
