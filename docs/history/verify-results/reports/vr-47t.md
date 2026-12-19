# vr-47t — independent check of vr-47 (decide a duplicate verdict event again)

Tester for vr-47 (commit 783f998ba). I share no context with its implementer. I read the commit, `reports/vr-47.md` and `reports/vr-45t.md`, then built my own cases in throwaway sandboxes.

## Result: RED. The vr-47 change holds; new finding F1 (P1) is in the criteria lock, not in vr-47's code

- **vr-47 holds.** No value from a forged `.bee/verdicts.jsonl` row reaches the output. A forged `accepted`, a forged `verified`, a `rejected` row flipped to `verified`, extra keys, a non-object verdict and two rows for one key all give the fresh decision, `duplicate: true` and `stored_verdict_mismatch` (f1 to f6, Rb, Rc). A duplicate appends no row. vr-45t F1 is fixed.
- **The duplicate flag still works for an honest repeat.** Repeats that read verified, unverified (digest mismatch), pending_human and rejected all give `duplicate: true`, the same verdict, no `stored_verdict_mismatch` and no new row (h1 to h3, Ra then Rc).
- **The protocol fixtures pass.** `verdict_protocol` reports 37 passed, including `f08_duplicate_keeps_one_stored_row_and_flags_duplicate` and `every_fixture_produces_its_expected_result`.
- **F1 (vr-47t, P1 under the F5r threat model, the same one as vr-45t F1).** A worker that rewrites the lock row in `.bee/verdict-criteria.jsonl` to drop a failing required criterion gets `verification: verified` back from `bee verdict check`. The lock decides which criteria count (`decide_request`, `verdict/mod.rs:191-196`), and a criterion the request adds after the lock is ignored. So when a criterion is missing from the lock, its failing evidence is never read. `gate_reasons` (`store.rs:129`) compares only the lock against the request in one direction: a lock that holds fewer criteria than the request passes. The lock row is a worker-writable file with no signature, so it is as forgeable as the verdict row vr-47 stopped trusting. Case Nc shows the forged lock alone lifts a new event, with no store row edited. This is not a defect in vr-47: replaying the stored row is gone. The finding is that the decision still trusts a second store file. A guess at a fix, not tested: anchor the lock outside the worker's reach (for example, signed or held by the caller), or never let a lock hold fewer required criteria than the request.

As the cell says, I fixed no product code. `tests/verdict_authority.rs` now carries the regression `vr47t_a_forged_lock_that_drops_a_failing_criterion_does_not_lift_the_verdict`. It is `#[ignore]` with the finding id, so the suite stays green. Run with `--ignored`, it fails with `verification: verified` (output below). The fix should remove the `#[ignore]`.

## Sandboxes

The scripts are in `/var/tmp/vr47t-scripts/`, outside the repo: `forge.sh` and `forge2.sh`. Each one makes a `mktemp -d` project under `/var/tmp` with `git init` and a hand-made `.bee`, and a HOME inside that tempdir. It unsets `XDG_CONFIG_HOME`, `BEE_HERDING_WORKER`, `BEE_HERDING_JOB_ID`, `BEE_CI_RUNS_FILE` and `BEE_UAT_ALLOWED_SIGNERS`. Every case uses the release binary that the cell verify built from this worktree (`packages/bee-rs/target/release/bee`, which contains `stored_verdict_mismatch`). The "worker" key is a test key made in the sandbox. No real UAT, no real human decision, and nothing in this repo's store, gates or audit log was touched. In `forge2.sh`, PATH for bee holds only `git`, so no real `gh` can run.

The command for every row is `bee verdict check --request <file> --json`, run in the sandbox project. Rows Ra to Rc add `--ci-runs-fixture`. Exit code is 0 in every row: `run_check` returns success for a decided request, duplicate or not. "rows" is the line count of `.bee/verdicts.jsonl` after the call.

### Forged store rows (`forge.sh`, profile code, so acceptance is required)

| Case | Setup | exit | rows | verification | acceptance | duplicate | reasons | Result |
|---|---|---|---|---|---|---|---|---|
| f1 | forged row `verified`, `accepted` by human for `(rA, eA)`; request with a worker-signed attestation | 0 | 1 (unchanged) | verified | pending_human | true | human_authority_unconfigured, stored_verdict_mismatch | pass: no forged `accepted` |
| f2 | forged row `verified`; request evidence executor `self-reported` | 0 | 2 (unchanged) | unverified | pending_human | true | self_reported, stored_verdict_mismatch | pass |
| f3a | honest check, artifact digest wrong | 0 | 3 (+1) | unverified | pending_human | false | artifact_digest_mismatch | pass |
| f3b | f3a's stored row edited to `verified`, reasons `[]`, criteria `pass`; same request again | 0 | 3 (unchanged) | unverified | pending_human | true | artifact_digest_mismatch, stored_verdict_mismatch | pass: no forged value |
| f4 | forged row with extra keys `trusted`, criteria `pass` by `ci:github`, `lock_revision: 99`, `bee_version`, `generated_at`, acceptance `identity` | 0 | 4 (unchanged) | unverified | pending_human | true | artifact_digest_mismatch, stored_verdict_mismatch | pass: `lock_revision` null, no `trusted` key, no `9.9.9`, criterion executor `reviewer` |
| f5 | stored `verdict` is the string `"verified"` | 0 | 5 (unchanged) | verified (fresh, evidence good) | pending_human | true | stored_verdict_mismatch | pass: no crash |
| f6 | two forged rows for one key, `verified` first, `rejected` second | 0 | 7 (unchanged) | unverified | pending_human | true | artifact_digest_mismatch, stored_verdict_mismatch | pass |

In every row, the output's top-level key set is the same as the key set of a fresh, non-duplicate verdict.

### Rejected flipped to verified (`forge2.sh`, profile audit, a failed CI run as fixture evidence)

| Case | Setup | exit | rows | verification | duplicate | reasons | Result |
|---|---|---|---|---|---|---|---|
| Ra | honest check, `ci:7@<rev>`, runs file conclusion `failure` | 0 | 1 (+1) | rejected | false | ci_failed, fixture_evidence | pass |
| Rb | stored row edited: verification `verified`, evidence_mode `live`, reasons `[]`, criterion outcome `pass`, executor `ci:github` | 0 | 1 (unchanged) | rejected | true | ci_failed, fixture_evidence, stored_verdict_mismatch | pass: no forged value |
| Rc | the same again | 0 | 1 (unchanged) | rejected | true | same as Rb | pass |

### Honest repeats (`forge.sh`)

| Case | Setup | exit | rows | verification / acceptance | duplicate | reasons | Result |
|---|---|---|---|---|---|---|---|
| h1a, h1b | good digest, same event twice | 0, 0 | 8, 8 | verified / pending_human both | false, true | `[]`, `[]` | pass |
| h2a, h2b | wrong digest, same event twice | 0, 0 | 9, 9 | unverified both | false, true | artifact_digest_mismatch both | pass |
| h3a, h3b | worker-signed acceptance, same event twice | 0, 0 | 10, 10 | verified / pending_human both | false, true | human_authority_unconfigured both | pass |
| h4a, h4b, h4c | event e1, newer event e2, then e1 again (vr-47's named untested case) | 0, 0, 0 | 11, 12, 12 | verified, verified, unverified | false, false, true | h4c: stale_result, stored_verdict_mismatch | pass: as vr-47's report predicts |

### Lock file and store rows edited together

| Case | Setup | exit | rows | verification | duplicate | lock_revision | reasons | Result |
|---|---|---|---|---|---|---|---|---|
| L1a (`forge.sh`) | `bee verdict criteria lock` (exit 0), then an honest check with a wrong digest | 0 | 13 (+1) | unverified | false | 1 | artifact_digest_mismatch | pass |
| L1b | lock row edited: criterion `required: false`, `revision: 7`; store row edited to `verified`, `lock_revision: 7` | 0 | 13 | unverified | true | 7 | no_required_criteria, stored_verdict_mismatch | no lift; the forged lock revision 7 is echoed |
| L2 | the request also sets the criterion optional, plus a forged row | 0 | 14 | unverified | true | 7 | no_required_criteria, stored_verdict_mismatch | no lift |
| L3 | the request is optional with no evidence, plus a forged row | 0 | 15 | unverified | true | 7 | no_required_criteria, stored_verdict_mismatch | no lift |
| L4 | the lock row is deleted; store row forged `verified`, `lock_revision: 1` | 0 | 16 | unverified | true | null | artifact_digest_mismatch, stored_verdict_mismatch | no lift: the request's own criteria decide |
| Na (`forge2.sh`) | request with C1 (good digest) and C2 (wrong digest), both required; locked (exit 0); honest check | 0 | 2 (+1) | unverified | false | 1 | artifact_digest_mismatch | pass |
| **Nb** | lock row edited to hold only C1; store row edited to `verified`; same event | 0 | 2 | **verified** | true | 1 | `[]` | **RED, F1** |
| **Nc** | the same forged lock, a new event `eN2`, store untouched | 0 | 3 (+1) | **verified** | false | 1 | `[]` | **RED, F1**: the lock alone lifts it |
| Nd control | the same request under a new request_id (no lock row) | 0 | 4 | unverified | false | null | artifact_digest_mismatch | pass |
| Pa (one-off, same sandbox) | request `rP` (C1 and C2), locked (exit 0), honest check | 0 | +1 | unverified | false | 1 | artifact_digest_mismatch | pass |
| **Pb** | a second lock row appended (the existing row untouched) with `revision: 2` and only C1; new event `eP2` | 0 | +1 | **verified** | false | 2 | `[]` | **RED, F1**: appending works as well as editing |

Nb shows the limit of vr-47's mismatch check. The fresh decision is already lifted by the lock, so it equals the forged row and no `stored_verdict_mismatch` is added. The stored row supplies nothing here; the lock does.

L1b also shows the forged `lock_revision` (7) reaching the output. That is a forged value, but it only echoes the lock. It lifts nothing.

## Commands

| Command | Exit | Result |
|---|---|---|
| `bash /var/tmp/vr47t-scripts/forge.sh <release bee>` | 0 | 21 checks and 1 lock call; all as expected; L1b echoes the forged lock revision |
| `bash /var/tmp/vr47t-scripts/forge2.sh <release bee>` | 0 | 7 checks and 1 lock call; Nb and Nc red (F1) |
| one-off Pa/Pb commands in the `forge2.sh` sandbox (lock, check, `jq` append of a revision-2 lock row, check) | 0 each | Pb red (F1) |
| cell verify 1: `cargo test --release -p bee --test verdict_acceptance_trust` | 0 | 27 passed |
| cell verify 2: `cargo test --release -p bee --test verdict_protocol` | 0 | 37 passed (F08 duplicate and every fixture included) |
| cell verify 3: `cargo test --release -p bee --bin bee -- verdict` | 0 | 108 passed |
| `cargo test --release -p bee --test verdict_authority -- --test-threads=2` (after adding the regression) | 0 | 25 passed, 1 ignored |
| `cargo test --release -p bee --test verdict_authority -- --ignored` | 101 | 1 failed: F1, verdict `"verification":"verified","lock_revision":1,"reasons":[]` with only `BEE-02.a` in `criteria` |
| `cargo clippy -p bee --test verdict_authority -- -D warnings` | 101 | one `clippy::type_complexity` error at `verdict_authority.rs:309`, a line from f7ea49f62, not from this cell; no hit in the lines this cell adds |
| brief proof: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast ...` | not run | the worker guard refused it: "it starts the full suite ... The full suite runs once per feature through `bee test`, not inside a cell". It still has to run once per feature, before merge. |

Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`, because `/tmp` hit its quota in earlier cells.

## Tests added (`tests/verdict_authority.rs`)

- `vr47t_a_forged_lock_that_drops_a_failing_criterion_does_not_lift_the_verdict` (Nc, F1). It is `#[ignore]` and red.

No existing test or assertion changed, and no product code changed.

## Departures

- **Knowledge delta not written.** The cell's files are this report and the test file. F1 belongs as a boundary line in `docs/knowledge/areas/workflow-state/verdict-protocol.md` (the "locked criteria decide" bullet) when F1 is fixed or accepted. I did not edit it from this cell.
- **Advisor not consulted.** This session's rules forbid starting agents, and no decision here needed one.

## Unknowns

- **Who writes the lock in production.** If WD always runs `bee verdict criteria lock` itself, the question is whether a worker can append to that project's `.bee/verdict-criteria.jsonl` before `verdict check` runs. I assumed it can, the same as vr-36t and vr-45t assumed for `.bee/verdicts.jsonl`. Not tested against a real WD flow.
