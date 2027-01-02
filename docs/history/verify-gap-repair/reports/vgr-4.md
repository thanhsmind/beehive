# vgr-4: the changed pages against the code, checked at `ce3f593fa` on 2027-01-02

Result: both criteria of vgr-3 hold. Two sentences are not true as written (rows 2 and 10). "No check" rows rest on a search of the Rust tests, `scripts/`, the CI files and `control-bee`; the `control-bee` smoke was read, not run.

| # | Claim | True | Evidence |
|---|---|---|---|
| 1 | Overview: each non-empty affected selection runs every unit test of the binary | yes | `test_impact.always` holds one `-p bee --bin bee` with no filter; `test_impact.rs` `select` puts `always` first; a full scope runs the whole suite |
| 2 | Overview: the old entry left the other unit tests to run **only after a push** | **no** | `select` returns `Full` for a shared or unmapped code path, and the full command ran all unit tests before a merge at the base too. True only for a selection that is not full |
| 3 | Overview: small tests for six paths, chosen rules only | yes | the new tests in `worker_guard.rs`, `wave_run.rs`, `wave.rs`, `skills.rs`, `hooks_wiring.rs` and `resume_tests.rs` |
| 4 | `20260713`: nothing drives the write guard in the second terminal phase | yes | `is_terminal_phase` has no test; the only test with `compounding-complete` is in `next_step.rs`; `control-bee` never sets that phase |
| 5 | `20260724`: nothing compares the two statusline copies | yes | `statusline_contract.rs` is gone; the release manifest lists only the `packages/bee` copy. The copies are equal today (`cmp`) |
| 6 | `20260807`: nothing covers the repaired label | yes | `repair_dispatch_label` has one caller and no test; the `control-bee` model-guard probe checks only a refusal |
| 7 | `20260818`: nothing merges a branch with a tracked lane file | yes | `integration_queue_contract.rs` ignores `.bee/*` except two files; nothing outside `phases.rs` names `verify_mutated_tracked_files` |
| 8 | `20260828`: the allowlist test is gone, the mode_b test checks only shell commands | yes | `1352cf61a` removed `supervisor_allowlist_*`; the new test calls only `evaluate_mode_b` with command strings |
| 9 | Delivery: what changed, the five listed commits, the cost table, 13 faults plus one | yes | `git log`, the diff of `packages` and `reports/vgr-2.md` agree |
| 10 | Delivery: **one** commit holds the knowledge and "can be reverted on its own" | **no** | there are two, `b6d64ddeb` and `a4aa6a8d3`, and `00c9b4dbe` changed `delivery.md` after them. A simulated revert of `b6d64ddeb` alone conflicts in six files; `00c9b4dbe`, `a4aa6a8d3`, `b6d64ddeb` in that order is clean |
| 11 | Delivery: revert `b20ad8269`, then `a897e5830` | yes | simulated with `git merge-tree`, no conflict |
| 12 | Delivery: three affected runs | yes, in part | run 3: `test-results.json` has 120 ms and 26349 ms, green, full, `a4aa6a8d3`. Red cause of run 2: four values have 8 to 10 words at `b6d64ddeb`. The times of runs 1 and 2 are only the record of the Leader |
| 13 | Delivery: what stays unchecked; nothing merged | yes | same list as `reports/vgr-2.md`; `main` is still `beb91b8c7`. A push was checked only in the local remote refs |

```json vgr-3
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "reader-learns-unit-tests-run-before-merge", "status": "PASS", "evidence": "commit ce3f593fa: overview.md says it and .bee/config.json does it; its reason 'only after a push' is too strong (row 2)"}, {"id": "no-reason-names-a-core-case", "status": "PASS", "evidence": "commit ce3f593fa: git grep finds no core case in an unguarded_reason, and all five values are true (rows 4-8); delivery.md has one wrong revert sentence (row 10)"}], "fixability": "automatic", "confidence": "high"}
```
