# vgr-4: the changed pages against the code, checked on 2027-01-02 at `ce3f593fa`, rows 2 and 10 again at `e20b2a52c`

Result: both criteria of vgr-3 hold and no changed sentence is untrue now. The first check found two untrue sentences (rows 2 and 10); the Leader corrected them in `e20b2a52c`. The other rows were not checked again: after `ce3f593fa` only `overview.md`, `delivery.md` and this report changed. "No check" rows rest on a search of the Rust tests, `scripts/`, the CI files and `control-bee`; the `control-bee` smoke was read, not run.

| # | Claim | True | Evidence |
|---|---|---|---|
| 1 | Overview: each non-empty affected selection runs every unit test of the binary | yes | `test_impact.always` holds one `-p bee --bin bee` with no filter; `test_impact.rs` `select` puts `always` first; a full scope runs the whole suite |
| 2 | Overview: with the old one-filter entry, a selection that was not full left the other unit tests out | yes, corrected | at `beb91b8c7` the only `--bin bee` command in `test_impact` (`always` and `rules`) has the filter `devtools::comment_baseline`. Before: "to run only after a push", untrue because a full scope ran them before a merge |
| 3 | Overview: small tests for six paths, chosen rules only | yes | the new tests in `worker_guard.rs`, `wave_run.rs`, `wave.rs`, `skills.rs`, `hooks_wiring.rs` and `resume_tests.rs` |
| 4 | `20260713`: nothing drives the write guard in the second terminal phase | yes | `is_terminal_phase` has no test; the only test with `compounding-complete` is in `next_step.rs`; `control-bee` never sets that phase |
| 5 | `20260724`: nothing compares the two statusline copies | yes | `statusline_contract.rs` is gone; the release manifest lists only the `packages/bee` copy. The copies are equal today (`cmp`) |
| 6 | `20260807`: nothing covers the repaired label | yes | `repair_dispatch_label` has one caller and no test; the `control-bee` model-guard probe checks only a refusal |
| 7 | `20260818`: nothing merges a branch with a tracked lane file | yes | `integration_queue_contract.rs` ignores `.bee/*` except two files; nothing outside `phases.rs` names `verify_mutated_tracked_files` |
| 8 | `20260828`: the allowlist test is gone, the mode_b test checks only shell commands | yes | `1352cf61a` removed `supervisor_allowlist_*`; the new test calls only `evaluate_mode_b` with command strings |
| 9 | Delivery: what changed, the five listed commits, the cost table, 13 faults plus one | yes | `git log`, the diff of `packages` and `reports/vgr-2.md` agree |
| 10 | Delivery: `b6d64ddeb`, `a4aa6a8d3` and the later commits hold only knowledge, plan and reports; they do not revert cleanly out of order; two page lines to remove by hand | yes, corrected | `git show --name-only` of the seven commits lists only `docs/`. Simulated on `e20b2a52c`: `b6d64ddeb` alone conflicts; `e20b2a52c`, `00c9b4dbe`, `a4aa6a8d3`, `b6d64ddeb` in that order is clean. Only lines 36 and 37 of the page name the feature. Before: one commit that "can be reverted on its own" |
| 11 | Delivery: revert `b20ad8269`, then `a897e5830` | yes | simulated with `git merge-tree`, no conflict |
| 12 | Delivery: three affected runs | yes, in part | run 3: `test-results.json` has 120 ms and 26349 ms, green, full, `a4aa6a8d3`. Red cause of run 2: four values have 8 to 10 words at `b6d64ddeb`. The times of runs 1 and 2 are only the record of the Leader |
| 13 | Delivery: what stays unchecked; nothing merged | yes | same list as `reports/vgr-2.md`; `main` is still `beb91b8c7`. A push was checked only in the local remote refs |

```json vgr-3
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "reader-learns-unit-tests-run-before-merge", "status": "PASS", "evidence": "commit e20b2a52c: overview.md line 36 says it with a true reason, and test_impact.always in .bee/config.json does it (rows 1 and 2)"}, {"id": "no-reason-names-a-core-case", "status": "PASS", "evidence": "commit e20b2a52c: the five pattern pages are the same as at ce3f593fa, where git grep found no core case in an unguarded_reason and all five values were true (rows 4-8)"}], "fixability": "automatic", "confidence": "high"}
```
