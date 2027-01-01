# Let the harness do the chores: context

Feature: `harness-chores`. Branch: `wt/harness-chores`. Base: `152a27f1d`, the head of `wt/runtime-drift`, which is not merged. Main and origin/main: `f808b44dd`. Full PRD: `PRD.md` in this folder.

## Request

Owner, 2027-01-01, verbatim: «Đồng ý, cập nhật PRD v3.7 theo hướng này rồi giao leader Beehive triển khai đi. Nhớ giữ Hat một lượt và tránh overtest.»

The order covers parts A to D of the PRD on a separate branch, with commits and checks. No merge, push or release.

## Decisions the owner locked

- **D1 (A) Hand-over between cells.** The prompt of a cell shows what a capped dependency left for it: `skipped`, `unknowns` and `stopped`, next to outcome, commit, files and deviations. An item goes to the cell that it names, by exact cell id or by an assigned file. A gate, a blocker, a red test that is not solved, a safety warning and a read error are never lost. A risk with no clear receiver goes to the leader and to the dependent cells that it can touch. Each line has a label and its source cell. `found` stays with the leader. A cut shows that it is a cut. A note gives no order and no right.
- **D2 (A) Old reports stay readable.** A missing field is "no answer", never "passed". The list of files stays. The rule that a worker declares a skipped order in `deviations` stays.
- **D3 (B) One report.** A worker gives a value one time. Rust takes commit and files from git when the source is reliable, and says so when it is not. Each error in a report that can be found alone comes back in one answer. Old reports and old flags work. Nothing caps two times. Reflection at close stays.
- **D4 (C) No false refusal.** A harmless search with `wait` or a pipe inside quotes, and a write into the own mailbox after `cd`, pass. A real pipe, a write outside the mailbox and a target that cannot be resolved stay refused. No broad exception.
- **D5 (C) Cost is visible.** Usage shows new input, output, cache read and cache write apart when the source has them. Missing data shows as missing. The old fields stay.
- **D6 (D) Merge facts are read-only.** An existing view shows if the test proof is fresh, old or not known for the present head, with the blocker, the gates and the next operation. It gives no right to merge.
- **D7 (D) Instructions by role and stage.** Only the hand-over and the finish of a cell, in this feature. A text goes when Rust does the work. A stop, a principle and a judgement stay.
- **D8 (D) Wave totals.** The result of a wave has counts and a state, and names a cell with no answer. An empty list or a waiting job is not success. Nothing starts again by itself.
- **D9 Limits.** No new command when an existing one can do it. No YAML, `bee flow`, checkpoint store, policy files, provider schema or machine settings. No test quota, no stress run, no model benchmark, no copy of the repository. One Hat round.

## Facts found

Code is at the base. `<src>` is `packages/bee-rs/crates/bee/src`.

- `upstream_lines` (`<src>/verbs/drivers/prepare.rs`) gives outcome, commit, 20 files and deviations. It reads no `skipped`, `unknowns` or `stopped`. A deviation has no label.
- `hatonce-1` has `skipped`: "skill_triggers is red on 54d68aec7 for the bee-architect description; hatonce-2 owns that file and corrects it". Its deviations are empty and its outcome does not name the red test. `hatonce-2` depends on it.
- `rd-2` has `skipped` items for the leader.
- A replay of all 1,216 stored edges with a report: 284 have at least one of the three fields, with 821 items. 31 items name the receiver by exact id and 4 name one of its files (29 edges). 38 name a different cell, 31 name the leader, 717 name nobody. All items add 8.6% characters to the section; the addressed items add 0.4%. The 21.8% of the PRD comes from a different set of 218 edges.
- Most items without a receiver look like "full suite — the cell prohibits it".
- `skipped` and `unknowns` are lists of text, `stopped` is one text.
- The native worker gives outcome and files in flags and again in `--report`, and again in the status token. The mailbox path has one result file.
- `report_from_job` takes `files_changed` of the worker first and git only when that list is empty. `read_job_git_facts` takes the diff from the merge base with main to HEAD, so it holds the work of each cell of the branch. Each cell commit has the last line `cell: <id>`.
- 1,718 of 1,750 reports have the same files as the trace. Both come from the worker.
- `parse_report_flag` stops at the first error.
- `tokenize` (`<src>/hooks/write_guard/guards.rs`) and `strip_redirects` (`<src>/hooks/worker_guard.rs`) do not know `\"` inside double quotes, so the quote ends early and a pipe in a search pattern looks real. The stored denials of earlier read-only jobs show this form many times. The write guard and the git guard use the same `tokenize`.
- `read_only_bash_blocked` refuses `$(` and a backquote anywhere, also inside single quotes. It drops the folder when the command has a `cd`, so a relative mailbox path after `cd <mailbox>` cannot be resolved.
- `report_usage.rs` has `cache_write` and `cache_read` apart and adds them into one number.
- `merge_ready` has since, branch, worktree, uat and blocked_by, and no head. `<src>/verbs/worktree/full_suite.rs` already compares the test record (`.bee/logs/test-results.json`) with the head of the worktree for the merge door.
- `wave_run.rs` gives `ran`, `native`, `skipped` and, for a silent wave, `empty_wave`. `all_done` is true for an empty list, and then the exit code is 0.
- The project program in `.bee/bin/bee` is 2.141.0. A check must use the program built from this branch.
- `wt/task-names` is open and changes `herding/run.rs`, `claude_session.rs`, `paseo.rs`, `lead_group.rs`, `feature_group.rs` and `state_group/policy.rs`.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---|---|---|
| docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md | suspect | How a prompt is filled |
| docs/knowledge/areas/workflow-state/merge-readiness.md | suspect | What merge_ready says |

### Code

| Path | What it decides |
|---|---|
| packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs | The upstream section |
| packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs | The report |
| packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs | The finish of a cell |
| packages/bee-rs/crates/bee/src/hooks/worker_guard.rs | The read-only guard |
| packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs | The shared tokenizer |
| packages/bee-rs/crates/bee/src/verbs/report_usage.rs | Token numbers |
| packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs | If the test proof is fresh |
| packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs | The next operation |
| packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs | The result of a wave |
| packages/bee/prompts/worker-cell.md | The worker prompt |

## Pass criteria

1. The rendered prompt of `hatonce-2` shows the red `skill_triggers`, its source and who handles it, and does not call it a present blocker.
2. A leader note of `rd-2` does not go into each worker prompt. Id `x-1` does not match `x-10`.
3. A report with no such field, and a broken report, say so and do not read as passed.
4. A native worker can finish with one report, without the same value in flags. Old calls with flags work. Two independent errors come back together.
5. The stored false refusals pass, and a real pipe to a command that is not allowed, a write outside the mailbox and an unresolved target stay refused.
6. Usage shows cache read and cache write apart and keeps the old fields.
7. An old proof shows as old and a fresh one as fresh, in an existing read-only view.
8. An empty wave, a waiting job and a silent worker are not success.

## Open questions

None for the owner.
