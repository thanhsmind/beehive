# vr-14t: independent check of vr-14 (cap proof observe mode and replay)

Cell under test: vr-14, commit e818dffac. It adds `cells.cap_proof_mode` (observe by default, or enforce) and the `bee report cap-proof` replay verb in `verbs/report_cap_proof.rs`.

Verdict: **green, with one finding (consider).** The cell verify passes on a `git archive` export of HEAD. The replay is read-only against the real store. It found 1 would-refuse cell in the history, and that refusal is correct. The replay found 0 false rejects. The replay cannot see 787 older caps. One of them, bln-2, is a false reject that the replay does not report.

## Verify on a git-archive export

- Export: `git archive HEAD` of 2fe73a257 (it contains e818dffac), extracted to `/tmp/vr14t/src`, with `CARGO_TARGET_DIR=/tmp/vr14t/target`. `.pi/extensions/bee-guard` is now tracked, so nothing was copied in.
- Command: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cap_proof`
- Exit 0: `running 5 tests`, `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 6636 filtered out`. The tests that ran:
  - `cap_proof_observe_mode_caps_and_records_the_would_refuse_row`
  - `cap_proof_observe_mode_writes_no_row_for_a_valid_proof`
  - `cap_proof_enforce_mode_refuses_and_writes_no_row`
  - `cap_proof_invalid_mode_refuses_with_a_fix`
  - `cap_proof_replay_counts_would_refuse_cells_by_rule`

## Replay on the real store

The binary is a release build of the same export: `/tmp/vr14t/target/release/bee report cap-proof --json --root /mnt/data/Projects/goglbe/beehive`. It ran from an empty directory under `/tmp`, so no cwd store picks up a timing row.

Read-only check: I ran it a second time with a marker file in place. Afterwards no file under the store's `.bee/` was newer than the marker, apart from other jobs' mailboxes. `.bee/logs/contention.jsonl` had the same row count before and after (377104). Both runs printed byte-identical JSON.

| Field | Value |
|---|---|
| `cells_scanned` | 2193 |
| `capped` | 2140 |
| `replayed` | 1353 |
| `no_proof_record` | 787 |
| `would_refuse_count` | 1 |
| `by_rule.self_reported` | 0 |
| `by_rule.zero_tests` | 1 |
| `by_rule.open_p1` | 0 |

`code_cap_check` skips docs-only cells. Of the 1353 replayed cells, 1008 are code cells that the rules actually judge, and 345 are docs cells that pass by design.

### Each would-refuse cell, judged by hand

| Cell | Rule | Proof line | Judgment |
|---|---|---|---|
| swp-8 (capped 2026-11-02) | zero_tests | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee -- plan_conflicts — green:unit — the verify filter matches 0 tests; the real proof is the worktree_scope filter, 2 passed` | **Right refusal.** The recorded proof command is the cell verify, and the worker says it matched 0 tests. The 2 passing tests came from a different filter, and that filter is not the recorded command. D7 refuses this case. The enforce FIX ("correct the test filter in the verify command so at least one test runs") is the right remedy. |

False rejects among the replayed cells: **0**.

The vr-5t false-reject shape is a multi-target run that prints `running 0 tests` for the doc-test target next to a non-zero `N passed`. It does not occur in the history. No capped proof pastes raw multi-target output.

## Independent cross-check of the heuristic

I wrote a Python version of `is_code_cell`, `proof_command_is_runnable` and `proof_ran_zero_tests` from `cells/finish_support.rs:137-177`, kept outside the repo at `/tmp/vr14t/scripts/`. I ran it over the store read-only. On the 1353 cells that carry `trace.verify_command`, it flags exactly swp-8, the same as the binary. The open-P1 rule was not reimplemented. The binary reports 0 for it.

## Finding (consider): 787 capped cells are outside the replay

`proof_record` in `report_cap_proof.rs` needs `trace.verify_command`. A cap writes that field from the parsed proof tuple (the D4 note on `parse_tests_proof` in `finish_support.rs`). The dated cells below are from 2026-07 and 2026-08, so my guess is that these caps predate the field. I did not trace when it landed. Those 787 cells go to `no_proof_record` and are never judged. The same Python check applied to them, using `trace.report.tests` and taking its first ` — ` segment as the command:

- 65 are docs-only cells and would pass.
- 299 are code cells with no `trace.report` at all, all capped in 2026-07 and 2026-08 (for example wgh-1, wgh-2, wgh-3). No proof line exists to judge.
- 423 are code cells with a `tests` string. One of them would refuse:

| Cell | Rule | Proof line (abridged) | Judgment |
|---|---|---|---|
| bln-2 (slp-blind-lanes, capped 2026-08-28) | zero_tests | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml verbs::drivers — green — 275 tests over the touched dispatch-door module, …; plus an exact-name run of the seven new guard probes (7 passed) because the cell verify half filtered on "brief_lint" matches 0 tests` | **False reject.** The proof command ran 275 tests, and a second run passed 7. The text "matches 0 tests" describes one half of a two-part verify. It is not the proof's result. The runner-gated phrase `0 tests` matches inside the worker's prose. |

The replay's false-reject count on the positive set is therefore 0 of 1008 judged code cells. If the unrecorded caps are included, it is 1 of 1431 judgable code cells (1008 + 423): bln-2. Enforce mode only sees new caps, and every new cap writes `verify_command`. So the gap affects this measurement, not the gate.

The bln-2 miss and swp-8 share one shape. The zero-test phrase sits in the worker's reason segment, not in runner output. The difference is whether the recorded command itself ran tests. If the false-reject rate should cover the whole history, a follow-up could give the replay the same fallback this check used: take the command from `trace.report.tests` when `verify_command` is missing. Another follow-up could match the zero-test phrases only outside the scope-reason segment. Both are product changes, and this cell makes neither.

## Tests added

None. This is a test-role report cell. Its only file is this report.
