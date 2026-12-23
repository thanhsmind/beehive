# Deep verify stage — Context

**Feature slug:** deep-verify-stage
**Date:** 2026-12-23
**Status:** locked. The owner approved the design on 2026-12-23.
**Scope:** High-risk (changes the proof rule of bee for every project)

## Owner words (verbatim)

1. "tôi muốn tách việc này ra stage khác, để tăng việc release sản phẩm vì bản chất việc này sẽ nặng và nhiều góc nhìn, nên có thể tách riêng không nên luôn luôn chạy rất nặng"
2. "tôi muốn chỉ test dựa trên những gì lượng code bị ảnh hưởng thôi. tách ra để tôi có thể setup schedule co bot khác chạy eval review sau"

## Feature boundary

Before a release, bee tests only the code that a change affects. Deep verification is a separate job. A different bot runs it on a schedule that the owner sets.

## Locked Decisions

| ID | Decision | Store id |
|----|----------|----------|
| D1 | Before a release, local tests cover only the code that a change affects. `bee test --affected` maps the changed files to commands through config `test_impact`. The merge door and `scripts/release.sh` use the same selection. | 3e91b1dd |
| D2 | `bee test --affected` runs the full `commands.test`, and records the reason, when: the project has no map, a changed code file matches no rule, a shared path changed, or the base cannot be read. | ba9ce6b8 |
| D3 | A selected test command that runs zero tests is red. An empty selection for a code change is never green. | eae6feb4 |
| D4 | One independent tester checks each feature, on the affected code only, and adds the missing tests. It does not break the code on purpose. One capped test cell that depends on every code cell satisfies the pairing. | 09488a83 |
| D5 | Deep verification is the skill `bee-deep-verify`. Any bot can run it on a schedule of the owner. It never starts by itself after a release. `bee deep-verify` keeps the range: from the last commit that a finished run covered to HEAD of main. `bee upkeep due` reports kind `deep`. | c34b9bb9 |
| D6 | Data loss, security, migration, writes into other projects, and install, upgrade and release code need a clean deep run before the release. Config `deep_verify.before_release` holds the path globs. `scripts/release.sh` refuses when such a path has no clean deep run. | 28aea44c |
| D7 | The project leader fixes a fault from a deep run before new work. A serious fault (data loss, security, broken install) goes to the owner at once. The owner decides on a patch release. Other faults go into the next release. | d45be5cc |
| D8 | GitHub CI keeps the full `commands.test` and still blocks the release. | 8c79ff3c |

The owner approved the final design and D6, D7 and D8 on 2026-12-23: "cả ba có".

## Contracts

**Config `test_impact`** (absent: always the full suite):
`{"always": ["<cmd>"], "shared": ["<glob>"], "rules": [{"paths": ["<glob>"], "commands": ["<cmd>"]}]}`

**`bee test --affected --base <ref> [--committed] [--dry-run] [--json]`**
- Files: the diff from the merge base of `<ref>` and HEAD to HEAD. Without `--committed`, uncommitted and untracked files too. A rename counts both paths.
- A path under `.bee/` or `docs/`, or a `.md` path, that matches no rule and no shared glob selects nothing. Each other path is a code path.
- Selection: `always`, then the commands of each matching rule in config order, with no repeat. With no code path and no matching rule, nothing runs and the result says so.
- `--dry-run` prints the files, the commands and the reason. It runs nothing and writes nothing.
- The record `.bee/logs/test-results.json` gains `scope` (`full` or `affected`), `base` (a full sha), `files` and `full_reason`. A plain `bee test` writes `scope: "full"`. A record with no `scope` counts as full.

**`bee deep-verify`** (store: `.bee/deep-verify.jsonl`, append only)
- `start`: writes the baseline row at HEAD of main one time. A second call changes nothing.
- `range [--risk]`: prints `from`, `to`, the commits and the changed code files. `--risk` keeps only paths that match `before_release`.
- `record --from <sha> --to <sha> --scope all|risk --outcome clean|filed|blocked --faults <n> --serious <n> [--report <path>]`: appends one row and one audit row of kind `deep-verify`. A `blocked` row moves no mark.
- `check [--base <ref>]`: the release door. Exit 0 when no path that matches `before_release` is uncovered, 1 with the list when one is, 2 when the range cannot be read. With no `before_release` globs it exits 0.
- Schedule mark: the `to` of the newest finished row with scope `all` whose `from` is at or before the mark.
- Release mark: the same rule, for both scopes, and only rows with `serious` 0. With no baseline, the mark is the `--base` ref.
- A row whose `from` is after the mark leaves a hole, so it does not move the mark.

**Config `deep_verify`**: `{"enabled": false, "cadence_hours": 24, "before_release": ["<glob>"]}`

**`bee upkeep due --kind deep`**: present when `enabled` is true. Due reasons: `never_started` (no baseline) and `unverified_commits` (code commits after the schedule mark), inside the cadence rule of `curator`.

## Measured on 2026-12-23

- 148 tester cells since 2026-11-23: median 4.9 minutes, slowest tenth from 17.3 minutes, 21.2 hours in total.
- Median share of tester time in the cell time of a feature: 49% (98 features).
- Full local suite: 1.2 to 3.4 minutes for each green run.
- Release 2.136.0: 28 minutes from the push of main to the binaries. The Windows run took 15 of them.
- The records do not show how many testers found a real fault.
