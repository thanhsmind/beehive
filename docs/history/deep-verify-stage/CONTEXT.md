# Deep verify stage — Context

**Feature slug:** deep-verify-stage
**Date:** 2026-12-23
**Status:** locked. The owner approved the design on 2026-12-23.
**Scope:** High-risk (changes the proof rule of bee for every project)

## Owner words (verbatim)

1. "tôi muốn tách việc này ra stage khác, để tăng việc release sản phẩm vì bản chất việc này sẽ nặng và nhiều góc nhìn, nên có thể tách riêng không nên luôn luôn chạy rất nặng"
2. "tôi muốn chỉ test dựa trên những gì lượng code bị ảnh hưởng thôi. tách ra để tôi có thể setup schedule co bot khác chạy eval review sau"
3. "khi cần vá gapá bỏ qua kiểm tra sâu. kiểm tra sâu nên tách hẳn ra ngoài để tôi có thể chạy sau"

## Feature boundary

Before a release, bee tests only the code that a change affects. Deep verification is a separate job. A different bot runs it on a schedule that the owner sets.

## Locked Decisions

| ID | Decision | Store id |
|----|----------|----------|
| D1 | Before a release, local tests cover only the code that a change affects. `bee test --affected` maps the changed files to commands through config `test_impact`. The merge door and `scripts/release.sh` use the same selection. | 3e91b1dd |
| D2 | `bee test --affected` runs the full `commands.test`, and records the reason, when: the project has no map, a changed code file matches no rule, a shared path changed, or the base cannot be read. | ba9ce6b8 |
| D3 | A selected test command that runs zero tests is red. An empty selection for a code change is never green. | eae6feb4 |
| D4 | One independent tester checks each feature, on the affected code only, and adds the missing tests. It does not break the code on purpose. One capped test cell that depends on every code cell satisfies the pairing. | 09488a83 |
| D5 | Deep verification is the skill `bee-deep-verify`. Any bot can run it on a schedule of the owner. Any person or bot can start it at any time, with no session of the feature leader. It never starts by itself after a release. `bee deep-verify` keeps the range: from the last commit that a finished run covered to HEAD of main. `bee upkeep due` reports kind `deep`. | c34b9bb9 |
| D6 | Deep verification blocks no release by default, also for risky code: data loss, security, migration, writes into other projects, and install, upgrade and release code. Config `deep_verify.risk_paths` holds the globs of the risky code. The release prints a warning for risky code with no deep run, and the next deep run takes that code first. A project that wants the block sets `deep_verify.release_gate` to `before_release`. The default is `after_release`. | supersedes 28aea44c; id after the pause on main |
| D7 | The project leader fixes a fault from a deep run before new work. A serious fault (data loss, security, broken install) goes to the owner at once. The owner decides on a patch release. Other faults go into the next release. | d45be5cc |
| D8 | GitHub CI keeps the full `commands.test` and still blocks the release. | 8c79ff3c |

The owner approved the final design, D7 and D8 on 2026-12-23: "cả ba có". Owner words 3 are newer and change D6. The supervisor read them as "no block by default" and reported that reading to the owner.

## Contracts

**Config `test_impact`** (absent: always the full suite):
`{"always": ["<cmd>"], "shared": ["<glob>"], "rules": [{"paths": ["<glob>"], "commands": ["<cmd>"]}]}`

**`bee test --affected --base <ref> [--committed] [--dry-run] [--json]`**
- Files: the diff from the merge base of `<ref>` and HEAD to HEAD. Without `--committed`, uncommitted and untracked files too. A rename counts both paths.
- `.bee/config.json` is always a shared path, in code, because it holds the map itself.
- A path under `.bee/` or `docs/`, or a `.md` path, that matches no rule and no shared glob selects nothing. Each other path is a code path.
- Selection: `always`, then the commands of each matching rule in config order, with no repeat. With no code path and no matching rule, nothing runs, no record is written, and the result says so.
- A rule or a map that is malformed, or a rule with no commands, gives the full suite and names the cause.
- Zero tests is judged on the total of one command, for the runners that `proof_ran_zero_tests` knows. One command names one test target.
- The text result names the scope: the count of commands and files, and the base.
- `--dry-run` prints the files, the commands and the reason. It runs nothing and writes nothing.
- The record `.bee/logs/test-results.json` gains `scope` (`full` or `affected`), `base` (a full sha), `files` and `full_reason`. A plain `bee test` writes `scope: "full"`. A record with no `scope` counts as full. The claim door does not read a green affected record as proof of a green base; it warns as for an unknown base.
- The merge door reads the config of the main checkout. With a map, an unreadable merge base or diff means the full suite.

**`bee deep-verify`** (store: `.bee/deep-verify.jsonl`, append only, `merge=union`)

Two marks come from one fold over the rows, in order:

| Mark | Starts at | Moves to `to` when | Moves back when |
|---|---|---|---|
| schedule | the `start` commit | a finished `all` run has `from` at or before the mark | never |
| risk | the newest `v*` tag at `start`, or the `start` commit when there is no tag | a finished run of any scope has `serious` 0 and `from` at or before the mark | a finished run with `serious` above 0 has `from` before the mark: the mark goes back to that `from` |

- Finished means outcome `clean` or `filed`. A `blocked` run moves no mark. A run whose `from` is after a mark leaves a hole, so it does not move that mark.
- `start`: writes the baseline one time. A second call changes nothing. `start --again --reason <text>` writes a new baseline after a rewritten history, with an audit row. It never moves the risk mark past the newest `v*` tag.
- `range`: from the schedule mark to HEAD of main. `range --risk`: from the risk mark to HEAD, only the paths that match `risk_paths`. Both print `from`, `to`, the commits and the code files. `range` also prints `risk_first`: the risky paths with no covering run. The list comes from the rows, so nobody must write it and a release cannot lose it.
- `record --from <sha> --to <sha> --scope all|risk --outcome clean|filed|blocked --faults <n> --serious <n> --actor <name> --report <path>`: appends one row with an id. `clean` and `filed` need a report file that exists. `clean` needs 0 faults.
- `void --id <row> --reason <text>`: the fold ignores that row. It writes an audit row.
- There is no waive verb. With the default gate nothing blocks. A project with the block changes `release_gate` for an urgent patch.
- `check [--base <ref>]`: the release check. It finds the paths that match `risk_paths` and changed after the risk mark. With none it exits 0. With `after_release` it prints a warning with the count, the names, the range and the text that a later deep run takes them first, and exits 0. With `before_release` it prints the same list as a refusal with the next command, and exits 1. An unreadable range is a warning with `after_release` and exit 2 with `before_release`. With no baseline the mark is `--base`. The globs are the union of the config at the mark and the config at HEAD. It writes nothing.
- With `before_release`, a run with ordinary faults only does not hold a release (D7). A serious fault does.

**Config `deep_verify`**: `{"enabled": false, "cadence_hours": 24, "release_gate": "after_release", "risk_paths": ["<glob>"]}`

**`bee upkeep due --kind deep`**: present when `enabled` is true. Due reasons: `never_started` (no baseline) `unverified_commits` (code commits after the schedule mark) and `unverified_risk` (the count of risky paths after the risk mark). The cadence counts only from the newest finished `all` run in the store, so a risk run or a blocked run delays nothing. The kind shows only with `--kind deep`: the general upkeep loop of waggledance hands each due item to a leader, and the owner wants a schedule of their own.

## Measured on 2026-12-23

- 148 tester cells since 2026-11-23: median 4.9 minutes, slowest tenth from 17.3 minutes, 21.2 hours in total.
- Median share of tester time in the cell time of a feature: 49% (98 features).
- Full local suite: 1.2 to 3.4 minutes for each green run.
- Release 2.136.0: 28 minutes from the push of main to the binaries. The Windows run took 15 of them.
- The records do not show how many testers found a real fault.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | States the once per feature suite and the separate tester. |
| docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md | confirmed | States the tester pairing that D4 changes. |
| docs/knowledge/areas/workflow-state/eval-upkeep.md | unverified | The model for the deep upkeep kind. |
| docs/knowledge/patterns/20260727-an-impacted-run-computed-after-the-commit-selects-nothing.md | pattern | The false green that D3 prevents. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/test_runner.rs` | Runs the declared suite and writes the record. |
| `packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs` | The merge door reads the record. |
| `packages/bee-rs/crates/bee/src/verbs/cells/proof.rs` | The tester pairing at close and merge. |
| `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` | The upkeep kinds and the cadence. |
| `scripts/release.sh` | The release test gate and the CI wait. |
