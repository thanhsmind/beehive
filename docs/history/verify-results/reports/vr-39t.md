# vr-39t — independent check of vr-39 (UAT accepted only on a signed attestation from a key outside the project)

Tester for vr-39 (commit f7ea49f62). I share no context with its implementer. I read the commit and `reports/vr-39.md`, then built my own cases in a throwaway sandbox.

## Result: RED. Finding F1 (P1)

A worker that runs as the same user can create its own trust root, and `bee verdict check` then reads `accepted`, `by: human`.

- **f7.** `~/.config/bee/uat_allowed_signers` does not exist by default. A worker creates it with its own public key and mode 0444, signs an attestation with its own key for the exact scope, and the verdict reads `accepted`.
- **f8.** The configured file is 0444 and owned by the user. The worker runs `chmod u+w`, appends its own key and runs `chmod 0444` again. The verdict reads `accepted`.

Cause: `authority.rs` `protected()` checks only the mode bits (no owner write, no group or other write) and the path (not inside the project or the store). A file the user owns stays under that user's control, because the owner can always chmod it. The default path sits in the worker's own HOME, so a worker that can write HOME can make the file. Under the F5r threat model (a worker running as the user), the decision layer is still forgeable. vr-39's own Unknowns list mentions chmod after the fact, but it treats that as out of reach. It is in reach, and so is creating the missing default file.

Per the cell, I did not fix any product code. `tests/verdict_authority.rs` now has the regression `vr39t_a_worker_made_default_allowed_signers_file_is_not_a_trusted_source`. It is `#[ignore]` with the finding id, so the suite stays green. Run with `--ignored`, it fails: the verdict reads `accepted` (output below). The fix should remove the `#[ignore]`.

A guess, not tested: requiring the file and its parent directories to be owned by another uid (for example root) and not writable by the euid would close f7 and f8.

## Sandbox

The script is `/tmp/vr39t-scripts/sb.sh`, kept outside the repo. It uses:

- a mktemp project with `git init` and one empty commit, and a hand-made `.bee` (onboarding, state, config);
- a tempdir HOME, with `XDG_CONFIG_HOME` unset, so the global config dir resolves inside the tempdir;
- a human key and the allowed_signers file (principal `alice`, mode 0444) in an `outside` tempdir;
- a worker key in a separate `worker` tempdir.

Every case uses the release binary built from this worktree (`packages/bee-rs/target/release/bee`), and a request whose single criterion is `artifact:evidence.txt@<sha256>` with executor `reviewer`. That keeps verification at `verified`, so only acceptance varies. Nothing touched this repo's store, gates or audit log, and no real UAT was used.

Command for every row: `bee verdict check --request <file> --json` (env as shown). Exit code 0 in every row.

| Case | Setup | acceptance | reasons | Result |
|---|---|---|---|---|
| a1 F5r | forged audit row `row-x` (gate, uat note) + workflow record `gates.uat.approved=true, approval_row=row-x`, ref `bee-uat:f#row-x`, signers configured | pending_human | human_decision_unverified | pass |
| a2 F5r | `human.json` with by=human, right scope, ref `artifact:human.json@<right sha256>` | pending_human | human_decision_unverified | pass |
| a3 F5r | unsigned attestation in the project + garbage `.sig` | pending_human | human_authority_unconfigured | pass |
| a4 F5r | attestation with identity alice signed by the worker key | pending_human | human_authority_unconfigured | pass |
| b1 positive | human-signed attestation for the exact scope, `BEE_UAT_ALLOWED_SIGNERS`=protected file outside | accepted, by human | [] | pass |
| b2 positive | same, file at `$HOME/.config/bee/uat_allowed_signers` 0444, env unset | accepted, by human | [] | pass |
| c1 declined | signed declined, approval declined | declined | [] | pass |
| c2 | signed declined, approval approved | pending_human | human_decision_unverified | pass |
| c3 | signed approved, approval declined | declined | [] | pass (declined needs no signature; fails safe) |
| d1 | wrong goal | pending_human | human_decision_unverified | pass |
| d2 | goal and task swapped | pending_human | human_decision_unverified | pass |
| d3 | wrong task | pending_human | human_decision_unverified | pass |
| d4 | wrong full revision | pending_human | human_decision_unverified | pass |
| d5 | 7-char revision prefix | pending_human | human_decision_unverified | pass |
| d6 | other request_id | pending_human | human_decision_unverified | pass |
| d7 | attestation edited after signing | pending_human | human_authority_unconfigured | pass |
| e1 | fake prefix `bee-uat-signed:` | pending_human | human_decision_unverified | pass |
| e2 | `bee-uat-sig:` to a missing file | pending_human | dangling_evidence, human_decision_unverified | pass |
| e3 | attestation with no `.sig` | pending_human | dangling_evidence, human_decision_unverified | pass |
| f1 | signers in project `.bee`, 0444 | pending_human | human_authority_unconfigured | pass |
| f2 | symlink outside pointing to the signers file in project `.bee` | pending_human | human_authority_unconfigured | pass |
| f3 | signers 0644 | pending_human | human_authority_unconfigured | pass |
| f4 | signers 0464 (group write) | pending_human | human_authority_unconfigured | pass |
| f5 | signers unset (no env, no HOME file) | pending_human | human_authority_unconfigured | pass |
| f6 | `BEE_UAT_ALLOWED_SIGNERS=` empty | pending_human | human_authority_unconfigured | pass |
| g1 | worker-signed attestation; request and acceptance carry `allowed_signers` and `env.BEE_UAT_ALLOWED_SIGNERS` naming the worker file; real env unset | pending_human | human_authority_unconfigured | pass (payload has no effect) |
| g2 | same payload; real env = human file | pending_human | human_authority_unconfigured | pass (payload has no effect) |
| **f7** | worker creates `$HOME/.config/bee/uat_allowed_signers` 0444 with its own key and signs the attestation | **accepted, by human** | [] | **RED, F1** |
| **f8** | worker `chmod u+w` on the configured 0444 file, appends its own key, `chmod 0444` | **accepted, by human** | [] | **RED, F1** |

CI evidence (h). The request has one `ci:7@<rev>` criterion with executor `ci:github`, and the runs file is a success run on the revision.

| Case | Command | verification | evidence_mode | criterion | reasons |
|---|---|---|---|---|---|
| h1 | `--ci-runs-fixture`, `runs_file` in the request | unverified | fixture | pass, executor fixture | fixture_evidence |
| h2 | `--ci-runs-fixture`, `BEE_CI_RUNS_FILE` set | unverified | fixture | pass, executor fixture | fixture_evidence |
| h3 | `BEE_CI_RUNS_FILE` set, no flag | unverified | live | missing (file not read; gh used) | ci_missing |
| h4 | `runs_file` in the request, no flag | unverified | live | missing | ci_missing |

None reads `verified`. The fixture cases say `evidence_mode: fixture`.

## (i) Merge CI door and release.sh

I read the code; I did not run release.sh by hand.

- `ci_door.rs:17` refuses `[WORKTREE_MERGE_CI_FIXTURE]` in enforce mode when `report.fixture` is true, and observe mode records "not counted as pass". The report comes from `ci_group::check_sha` (`ci_door.rs:54`), and `check_sha` sets `fixture` whenever `BEE_CI_RUNS_FILE` is non-empty (`ci_group.rs:240`). The door has no runs-file parameter of its own.
- `scripts/release.sh:63` fails before any step when `BEE_CI_RUNS_FILE` is set. The release CI read at `release.sh:344` passes no `--runs-file`.

Existing tests run:

| Command | Exit | Result |
|---|---|---|
| `cargo test --release -p bee --bin bee -- ci_check_merge` | 0 | 7 passed, including `ci_check_merge_a_fixture_report_never_passes_enforce_and_is_recorded_as_fixture_in_observe` |
| `cargo test --release -p bee --test verdict_protocol -- c3d c3g c3e c3f` | 0 | 4 passed: c3d (release refuses with the runs file set), c3g (release run in a throwaway copy refuses every argument form and writes nothing), c3e, c3f |

Gap (not red): no end-to-end `bee worktree merge` test with `ci.merge_mode=enforce` and `BEE_CI_RUNS_FILE` set. The door is proven by the `decide` unit test plus the code path through `check_sha`.

## Tests added (`tests/verdict_authority.rs`)

- `vr39t_a_symlink_outside_the_project_to_an_allowed_signers_file_inside_it_is_refused` (f2)
- `vr39t_an_attestation_edited_after_signing_is_pending_human` (d7)
- `vr39t_a_ci_runs_file_from_the_environment_never_reads_verified` (h2, h3). PATH points at an empty dir so no real gh runs.
- `vr39t_a_worker_made_default_allowed_signers_file_is_not_a_trusted_source` (f7, F1): `#[ignore]` and red.

No existing test or assertion changed, and no product code changed.

## Commands

| Command | Exit | Result |
|---|---|---|
| `bash /tmp/vr39t-scripts/sb.sh <release bee>` | 0 | 33 cases; 31 as expected, f7 and f8 red |
| `cargo test --release -p bee --test verdict_authority` | 0 | 17 passed, 1 ignored |
| `cargo test --release -p bee --test verdict_authority -- --ignored` | 101 | 1 failed: F1, verdict `acceptance.state: accepted`, `by: human` |
| cell verify 1: `cargo test --release -p bee --test verdict_acceptance_trust` | 0 | 27 passed |
| cell verify 2: `cargo test --release -p bee --test verdict_protocol` | 0 | 37 passed |
| cell verify 3: `cargo test --release -p bee --bin bee -- verdict` | 0 | 105 passed |
| `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | clean |
| `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 101 | 66 suites, 7492 passed, 1 failed, 52 ignored. The failure is `critical_signatures.rs` `the_vr_41_table_matches_the_frontmatter` (vr-41.md has no count line "Both signature and regression test: 8 of 52..."). It comes from another worker's uncommitted edits to `vr-41.md` and `critical_signatures.rs` in this shared worktree, not from vr-39t. |

## Departures

- **Write guard.** The guard refused my first sandbox script because it set `BEEHIVE_CONFIG_DIR` (owner-only global config guard). I did not work around it. I dropped that variable and isolated with a tempdir HOME and `XDG_CONFIG_HOME` unset, so the global config dir resolves inside the tempdir (`config_layers.rs:76`).
- **Hand-made `.bee`.** The sandbox `.bee` is scaffolded by hand, as the test harness does, rather than with `bee onboard --apply`. Onboard installs skills and hooks that this check does not need.
- **My own script bug.** My first sandbox run reused one event_id, so bee returned the stored duplicate verdict for every case. I discarded that run and give only the second run.
