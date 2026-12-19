# vr-48t — independent check of vr-48 (a criteria lock row cannot drop a required criterion)

Tester for vr-48 (commit 71d7f20fb). I share no context with its implementer. I read the commit, `reports/vr-48.md` and `reports/vr-47t.md`, then built my own cases in a throwaway sandbox.

## Result: GREEN. vr-47t F1 is closed; no new finding

- **No forged lock lifts a verdict.** Editing the lock row, appending a higher-revision row (revision 2 and revision u64::MAX), setting the required criterion optional, renaming it, changing its evidence kind, dropping a passing criterion, deleting the lock row, and a forged lock together with a forged or planted `.bee/verdicts.jsonl` row all read `unverified`. Every forged lock that drops or lowers a required criterion adds `criteria_lock_mismatch`, and the gate marks every criterion `stale`.
- **An honest lock stays verified.** A two-criteria request with good evidence, locked and checked, reads `verified` with no reasons. Locking the same content again keeps revision 1 and stays `verified`.
- **A deleted or unparsable lock row is not a lift.** With no valid row, the request's own criteria decide, and the failing criterion still fails (E4, E6, E8). A row with a duplicated criterion id or a string revision does not parse, so it is skipped (E8, E2d).

No product code changed. No test or assertion was weakened or removed.

## Sandbox

The script is `/var/tmp/vr48t-scripts/forge.sh`, outside the repo. It makes a `mktemp -d` project under `/var/tmp` from the test fixture store, with `git init` and a HOME inside that tempdir. It unsets `XDG_CONFIG_HOME`, `BEE_HERDING_WORKER`, `BEE_HERDING_JOB_ID`, `BEE_CI_RUNS_FILE` and `BEE_UAT_ALLOWED_SIGNERS`, and sets PATH for bee to `/usr/bin:/bin`. It uses the release binary the cell verify built from this worktree (`packages/bee-rs/target/release/bee`, which contains `criteria_lock_mismatch`). Every request is profile `audit` with `BEE-02.a` (a bee test record, which passes) and `BEE-02.b` (an artifact digest, required). "Bad" means the digest is wrong; "good" means it matches. As a worker, the script edits `.bee/verdict-criteria.jsonl` and `.bee/verdicts.jsonl` with `jq`. No real UAT, no real human decision, and nothing in this repo's store, gates or audit log was touched.

The command for every row is `bee verdict check --request req.json --json` in the sandbox project. Each `bee verdict criteria lock --request req.json --json` exited 0. "rows" is the line count of `.bee/verdicts.jsonl` after the call.

| Case | Setup | exit | rows | verification | lock_revision | reasons | criteria | Result |
|---|---|---|---|---|---|---|---|---|
| H1 | honest lock, good digest | 0 | 1 | verified | 1 | `[]` | a pass, b pass | pass: honest stays verified |
| H2 | lock the same content again, new event | 0 | 2 | verified | 1 | `[]` | a pass, b pass | pass |
| E1a | honest lock, bad digest | 0 | 3 | unverified | 1 | artifact_digest_mismatch | a pass, b stale | pass |
| E1b | lock row edited to drop b | 0 | 4 | unverified | 1 | criteria_lock_mismatch | a stale, b stale | pass: vr-47t F1 closed |
| E2a | honest lock, bad digest | 0 | 5 | unverified | 1 | artifact_digest_mismatch | a pass, b stale | pass |
| E2b | row appended, revision 2, drops b | 0 | 6 | unverified | 2 | criteria_lock_mismatch | a stale, b stale | pass |
| E2c | row appended, revision 18446744073709551615, drops b | 0 | 7 | unverified | 18446744073709551615 | criteria_lock_mismatch | a stale, b stale | pass |
| E2d | row appended, revision `"999"` (a string), drops b | 0 | 8 | unverified | 18446744073709551615 | criteria_lock_mismatch | a stale, b stale | pass: string row skipped |
| E3 | lock sets b `required: false` | 0 | 9 | unverified | 1 | criteria_lock_mismatch | a stale, b stale | pass |
| E4 | lock row deleted | 0 | 10 | unverified | null | artifact_digest_mismatch | a pass, b stale | pass: request criteria decide |
| E5a | honest lock, bad digest | 0 | 11 | unverified | 1 | artifact_digest_mismatch | a pass, b stale | pass |
| E5b | lock drops b, and E5a's stored row edited to verified with every criterion pass; same event | 0 | 11 | unverified | 1 | criteria_lock_mismatch, stored_verdict_mismatch | a stale, b stale | pass: duplicate true, no row added |
| E5c | same forged lock, plus a planted verified row for a new event | 0 | 12 | unverified | 1 | criteria_lock_mismatch, stored_verdict_mismatch | a stale, b stale | pass: duplicate true |
| E6 | lock row deleted, plus a planted verified row for the event | 0 | 13 | unverified | null | artifact_digest_mismatch, stored_verdict_mismatch | a pass, b stale | pass |
| E7 | lock renames b to `bee-02.b` | 0 | 14 | unverified | 1 | criteria_changed_since_lock, criteria_lock_mismatch | a, bee-02.b, b all stale | pass |
| E8 | lock holds b twice, the copy optional | 0 | 15 | unverified | null | artifact_digest_mismatch | a pass, b stale | pass: the row does not parse (duplicate id), request decides |
| E9 | lock changes b's evidence kind to `test` | 0 | 16 | unverified | 1 | criteria_changed_since_lock | a stale, b stale | pass |
| E10 | good digest, lock drops b (a passing criterion) | 0 | 17 | unverified | 1 | criteria_lock_mismatch | a stale, b stale | pass: a lock that drops a criterion never verifies |
| N | control, no lock, bad digest | 0 | 18 | unverified | null | artifact_digest_mismatch | a pass, b stale | pass |

E10 shows a cost of the fix, not a hole. An honest caller whose request adds a required criterion after the lock gets `unverified` until it locks again. That is the intended direction (a lock may not hold fewer required criteria than the request).

## Commands

Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp` and `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"`.

| Command | Exit | Result |
|---|---|---|
| cell verify of vr-48, before my tests (`verdict_authority`, `verdict_acceptance_trust`, `verdict_protocol`, `--bin bee -- verdict`) | 0 | 29, 27, 37, 109 passed |
| `bash /var/tmp/vr48t-scripts/forge.sh <release bee> <fixtures/verdict>` | 0 | 19 checks (13 forged, 4 honest-baseline, 2 honest-verified) and 12 lock calls, table above; no forged case reads verified |
| `cargo test --release -p bee --test verdict_authority` (after adding my tests) | 0 | 33 passed, 0 ignored |
| `cargo clippy --release -p bee --test verdict_authority -- -D warnings` | 0 | clean |
| cell verify of vr-48, after my tests | 0 | 33, 27, 37, 109 passed |
| brief proof: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast ...` | not run | the worker guard refused it: "it starts the full suite ... The full suite runs once per feature through `bee test`, not inside a cell". It still has to run once per feature, before merge. |

## Tests added (`tests/verdict_authority.rs`)

vr-48 covered an edited lock row (the vr-47t test), an appended higher-revision row, a lock that sets a criterion optional, and an honest lock. Its honest test compares against a no-lock run and does not assert `verified` itself. I added:

- `vr48t_a_deleted_lock_row_falls_back_to_the_request_criteria_and_stays_unverified` (E4).
- `vr48t_a_forged_lock_with_a_forged_verified_store_row_stays_unverified` (E5b): both stores forged, same event. It also checks that no row is added.
- `vr48t_a_lock_that_renames_a_required_criterion_does_not_lift_the_verdict` (E7).
- `vr48t_an_honest_two_criteria_lock_with_passing_evidence_reads_verified` (H1): asserts `verified`, `lock_revision` 1 and no reasons.

All four pass. None is ignored, because no case was red.

## Departures

- **Sandbox writes no `.bee/config.json`.** My first script wrote `{}` there, as the test `Sandbox` does. The write guard refused the whole command as a write to the global config, so I dropped the line. The sandbox ran without it.
- **Red-before-green not shown for the new tests.** I did not build the pre-vr-48 commit to watch them fail. `vr47t_...` already showed E1b red before vr-48, and the sandbox shows the same code path for E5b and E7.
- **Advisor not consulted.** This session's rules forbid starting agents, and no decision here needed one.
- **No knowledge delta.** The cell's files are this report and the test file. vr-48 already updated the locked-criteria bullet in `verdict-protocol.md`, and nothing here contradicts it.

## Unknowns

- **Who writes the lock in production.** As in vr-47t, I assumed a worker can write the project's `.bee/verdict-criteria.jsonl`. With the vr-48 rule, that only matters when the request itself is weaker than the honest lock. The request comes from the caller, so a worker cannot lower it in this threat model. Not tested against a real WD flow.
