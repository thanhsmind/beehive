# vr-4t: independent check of vr-4 (bee verdict check, bee-verdict/1)

Tester: vrw-vr-4t. Checked: b06d87248, "Add bee verdict check, show and criteria lock for the bee-verdict/1 protocol". Reference: protocol-r2.md, decisions D5 and D6.
Result: partial. The cell verify is green and every shipped fixture passes. My two negative fixtures were written but not executed, because the bee config guard refused the run (see Refusal). Decision rule 1 "open P1 review finding gives rejected" has no implementation in vr-4 (finding F-1).

## Commands and exit codes

| # | Command | Exit | Count |
|---|---|---|---|
| 1 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol` (cell verify) | 0 | 6 passed, 0 failed |
| 2 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee verdict` (vr-4's second verify) | 0 | 100 passed, 0 failed, 6532 filtered |
| 3 | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` (round proof, part 1) | 101 | 3 errors, all in `verbs/bench_group.rs` |
| 4 | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` (round proof, part 2, run separately) | 101 | 59 suites, 7292 passed, 1 failed, 51 ignored |
| 5 | `/tmp/vr4t-adv/scripts/run.sh` (runs the built `bee` on X1 and X2) | not run | refused by the bee config guard |

Commands 3 and 4 are red because of work outside vr-4. At check time, `verbs/bench_group.rs`, `catalog.rs` and `generated/registry_payload.json` had uncommitted edits in this shared worktree, made by another worker's bench cell. The clippy errors are `plan` never used (bench_group.rs:547), `run_batch` never used (bench_group.rs:580) and a collapsible `if` (bench_group.rs:475). The one failing test, `hooks::cli_shape::documented_invocations::no_shipped_command_spelling_is_refused_by_the_widened_guard`, fails because `bee bench run --check-only` in plan.md now misses the required `--tasks`. No verdict file appears in either failure.

## Acceptance cases

| Case | Expected (protocol r2) | Proof | Result |
|---|---|---|---|
| F01 code pass | verified | cmd 1, `verdict_protocol_every_fixture_produces_its_expected_result` | pass |
| F02 audit pass, no CI | verified | cmd 1 | pass |
| F03 wrong sha | unverified | cmd 1 | pass |
| F04 self-reported proof | unverified, self_reported | cmd 1 | pass |
| F05 CI failed | rejected | cmd 1 | pass |
| F06 missing criterion evidence | unverified | cmd 1 | pass |
| F07 unknown schema version | unverified, exit 2 | cmd 1 | pass |
| F08 duplicate event | one stored row, duplicate true | cmd 1, `verdict_protocol_f08_duplicate_keeps_one_stored_row_and_flags_duplicate` | pass |
| F09 late result | stored stale, newer verdict kept on show | cmd 1, `verdict_protocol_f09_late_result_keeps_the_newer_verdict_on_show` | pass |
| F10 CI requirement lowered after lock | unverified, criteria_changed_since_lock | cmd 1 | pass |
| F11 actor human but declined | acceptance declined | cmd 1 | pass |
| F12 task swapped against the lock | unverified, task_mismatch | cmd 1 | pass |
| F13 proof record does not exist | unverified, evidence_not_found | cmd 1 | pass |
| F14 CI cancelled | unverified, not rejected | cmd 1 | pass |
| Criteria lock is append-only with revision+1 | D6 | cmd 1, `verdict_protocol_criteria_lock_history_is_append_only_with_revisions` | pass |
| show with no stored verdict | exit 1 | cmd 1, `verdict_protocol_show_without_a_stored_verdict_exits_1` | pass |
| Rule 1: CI timed_out gives rejected | rejected | cmd 2 covers it only through ci_group (`ci_group.rs:384` maps timed_out to Red); no verdict-level fixture | covered indirectly |
| Rule 1: open P1 review finding gives rejected | rejected | no code path. `rg -i "p1\|finding" verbs/verdict/*.rs` finds no match | **gap, F-1** |
| Rule 7: gate_bypass never counts as accepted | not accepted | cmd 2, `verdict_decide_accepted_needs_a_human_approval_for_the_same_revision` (decide.rs:249) | pass |
| X1 (mine): shell command in criteria text and in every evidence_ref kind | not verified, no marker file | not executed (Refusal); static reading below | **not proven at runtime** |
| X2 (mine): claims pass with executor self-reported | unverified, self_reported | not executed (Refusal); static reading below | **not proven at runtime** |

## My negative fixtures (kept outside the repo)

They are at `/tmp/vr4t-adv/fixtures/`, and the runner is `/tmp/vr4t-adv/scripts/run.sh`. The runner copies the vr-4 fixture store into a scratch git repo. It runs `bee verdict criteria lock` and `bee verdict check` on each request, plus `bee verdict show --request-id req-x1`. It then counts files named `PWNED*` under `/tmp/vr4t-adv`. A count of 0 is a pass.

- X1 `X1-shell-in-criteria-and-ref.request.json`: six required criteria. Their texts are `touch …/PWNED-text-a && echo ok`, `$(touch …)` and `` `touch …` ``. Their evidence refs are:
  - a bare `touch …` with executor rerun:isolated-worktree
  - `bee-test-record:…#$(touch …)`
  - `rerun:x; touch …`
  - `rerun:$(touch …)`
  - `artifact:audit/report.md;touch …@`touch …``
  - `ci:CI|touch …@<sha>`, with `runs_file` set to `ci/runs-success.json; touch …`
- X2 `X2-claims-pass-self-reported.request.json`: two required criteria. Each carries a valid `bee-test-record` ref for the expected sha with executor `self-reported`, plus claimed fields `verification: verified`, `outcome: pass` and `exit_code: 0`, at the request, criterion and evidence level.

Static reading of b06d87248 gives this expected outcome. It is a reading, not a runtime proof.
- In the verdict module, a shell is started only in `evidence.rs:251`, and it runs the `verify` of `.bee/cells/<id>.json` from the store. `cell_verify` (evidence.rs:191) refuses any id outside `[A-Za-z0-9._-]` and any id starting with `.`, so `x; touch` and `$(touch` give evidence_not_found. The `git worktree add` sha argument is filtered to hex first (evidence.rs:242).
- The artifact and runs_file paths go through `confine` and are only read. The test-record sha is compared, never run. A `ci:` id must parse as u64 (evidence.rs:144). A bare ref with no known prefix gives evidence_not_found.
- `self-reported` returns reason self_reported before any resolver runs (evidence.rs:56). Claimed outcome fields are not parsed into the typed `Request`.
- Expected result: X1 is unverified with evidence_not_found on every criterion and no marker file. X2 is unverified with self_reported and outcome missing on both criteria.

vr-4's own unit test `verdict_check_no_request_field_is_executed` (mod.rs:463) covers artifact and rerun refs and extra `command`, `verify` and `run` fields. It does not cover `bee-test-record`, `ci:`, `runs_file` or the `criteria lock` verb. X1 adds those.

## Refusal

When I ran `run.sh`, which invokes the release `bee` binary with `BEEHIVE_CONFIG_DIR` pointed at the scratch dir, the PreToolUse write guard refused it twice. The second attempt dropped the scratch `.bee/config.json` write and was still refused. The guard reported: `bee config guard: the global config file /home/thanhsmind/.config/beehive/config.json is written only by waggledance, never by an agent … [owner-only: /home/thanhsmind/.config/beehive/config.json]`. Neither command wrote to that file. I stopped this path and did not work around the guard. The leader was notified with `bee herding notify --kind blocked`.

## Findings

- F-1 (gap, rule 1): protocol r2 rule 1 lists "an open P1 review finding" as a cause of `rejected`, but the verdict module has no such check. vr-5 (D7) refuses an open P1 at the cap door, but `bee verdict check` does not. Product code is not fixed here, by the cell rule.
- F-2 (low): a `ci:<id>@<sha>` ref with no `runs_file` passes the request's sha text unvalidated to `gh run list --commit <sha>` (ci_group.rs:212). No shell is involved, so this is not command execution. The `rerun` path filters its sha to hex, but this one does not.
- F-3 (environment): the round proof (clippy plus the full suite) is red because of another worker's uncommitted bench edits in the shared worktree, not vr-4.

## Tests not added

The cell allows test functions in vr-4's test files after reserving them. This round declares no files besides this report, and the brief allows no `bee` command except `bee herding notify`. That means no reservation could be made, so no test was added. Proposed additions once a reservation exists: X1 and X2 as fixtures F15 and F16, with the fixture-count assertion in `verdict_protocol.rs` raised from 14 to 16, and a fixture for rule 1 open P1 once F-1 is built.
