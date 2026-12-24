# Deep verify stage — Context

**Feature slug:** deep-verify-stage
**Date:** 2026-12-23
**Status:** locked. The owner approved the design on 2026-12-23 and the plan on 2026-12-24.
**Scope:** High-risk (changes the proof rule of bee for every project)

## Owner words (verbatim)

1. "tôi muốn tách việc này ra stage khác, để tăng việc release sản phẩm vì bản chất việc này sẽ nặng và nhiều góc nhìn, nên có thể tách riêng không nên luôn luôn chạy rất nặng"
2. "tôi muốn chỉ test dựa trên những gì lượng code bị ảnh hưởng thôi. tách ra để tôi có thể setup schedule co bot khác chạy eval review sau"
3. "khi cần vá gapá bỏ qua kiểm tra sâu. kiểm tra sâu nên tách hẳn ra ngoài để tôi có thể chạy sau"
4. "tôi muốn beehive release không cần chời CI, CI check nếu có lỗi thì post bug và tôi sẽ fix sau"
5. "không cần chờ CI xanh khi nâng cấp toàn bộ proẹct"
6. "Có cả 5" (2026-12-24). Item 2 of the list was: approve this plan, and a release waits neither for CI nor for the macOS files.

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
| D6 | Deep verification blocks no release by default, also for risky code: data loss, security, migration, writes into other projects, and install, upgrade and release code. Config `deep_verify.risk_paths` holds the globs of the risky code. The release prints a warning for risky code with no deep run, and the next deep run takes that code first. A project that wants the block sets `deep_verify.release_gate` to `before_release`. The default is `after_release`. | 10fdb241 |
| D7 | The project leader fixes a fault from a deep run before new work. A serious fault (data loss, security, broken install) goes to the owner at once. The owner decides on a patch release. Other faults go into the next release. | d45be5cc |
| D8 | GitHub CI and Windows keep the full `commands.test` on the release commit. For the beehive repo they do not block the release: `scripts/release.sh` tags and publishes with no wait for them. | 8c32a518 |
| D10 | A red CI or Windows run of a release tag or of a nightly run files a bug by itself. The bug names the version, the workflow and the failed tests. One set of failures has one open bug. A red run never pulls a release back. | 788ba520 |
| D11 | A release is published when the Linux and Windows files are there. It does not wait for the macOS files. The same workflow adds each macOS file by itself. While a macOS file is missing, the installer on a Mac says so in clear words and builds from source, or stops with the choices when cargo is missing. It never installs a wrong file. | 21d422f7 |
| D12 | An upgrade of all projects does not wait for green CI. | 543c31bf |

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
- `check [--base <ref>]`: the release check. It finds the paths that match `risk_paths` and changed after the risk mark. With none it exits 0. With `after_release` it prints a warning with the count, the names, the range and the text that the next deep run takes them first, and exits 0. With `before_release` it prints the same list as a refusal with the next command, and exits 1. An unreadable range is a warning with `after_release` and exit 2 with `before_release`. With no baseline the mark is `--base`. The globs are the union of the config at the mark and the config at HEAD. It writes nothing.
- With `before_release`, a run with ordinary faults only does not hold a release (D7). A serious fault does.

**Release with no CI wait** (D8)
- Order: local checks (affected tests, lint, live smoke), release commit, push main, tag, push the tag, wait for `release-binaries`, check the files, `OK`.
- After the files are there, the script reads `bee ci check` one time. It prints the real state of each workflow. A run that did not finish shows as `not finished`, a read error as `unknown`. Only a green run shows as green. The state never changes the exit code. The `OK` line carries it.
- The wait for the Linux and Windows files stays (D11). `release-binaries` has three build jobs that count: Linux x64, Linux arm64 and Windows x64. When all three pass, the publish job makes a draft, uploads the three files and `SHA256SUMS`, checks the names, and only then publishes it as Latest. A failed build or upload of these leaves the older release as Latest, and the script ends red with the command to run that workflow again. The tag stays, because a tag never moves.
- The script waits for the publish job, not for the whole run, because the run also holds the macOS jobs. It then checks that the release is public and has the three files and `SHA256SUMS`. It prints each macOS file as `there` or `not there yet`, never as passed.

- The publish job knows three states. No release: make a draft. A draft: use it again and replace its files. A public release: upload only a missing file, and never change `SHA256SUMS` or a file that is there.
- The publish job sets `--latest` only when the tag is the highest `v*` tag. A run for an older tag never takes Latest from a newer release.
- The end of the script reads the release first. A public release with the four names needs no poll, so a resume after a rerun can end green. The poll reads the newest attempt. No publish job in the list means wait. A publish job that is failed, skipped, cancelled or timed out is red. The red message names `gh run rerun <id> --failed`.
- File checks match exact names, because a `.sha256` file also starts with `bee-`.

**macOS files** (D11)
- One job for each Mac target builds and uploads its own file after the publish job. One job never waits for the other. The Mac jobs hold back nothing.
- Each Mac file has its own checksum file `<asset>.sha256`, in the format of `sha256sum`. The checksum line holds the bare asset name. When both files are there and agree, a rerun uploads nothing. In each other case the job deletes the binary, uploads the checksum, and then uploads the binary, so a half run leaves a missing file and never a wrong pair. `SHA256SUMS` lists only the files of the publish job and does not change after the release is public. So two jobs never write one file.
- `ci-result` also watches `Release binaries`. A failed Mac build files a bug (D10).

**Installer on a Mac** (D11)
- `install.sh` reads the checksum from `<asset>.sha256` for a Darwin asset, and from `SHA256SUMS` when that file is not there, because an older release has only `SHA256SUMS`.
- An HTTP 404 for a Darwin asset gives a clear message: the macOS file of that version is not published yet, it comes by itself, and the installer now builds the same version from source. Another download error keeps its own reason.
- With no cargo, the installer stops before it writes into the target. It names the version and three choices: run it again when the file is there, install rustup, or install an older version with `--ref <tag>`.
- A missing or different checksum never installs the file. The source build uses the tag of the release, so the program and the skills have one version.
- An old copy of `install.sh` finds no Mac line in `SHA256SUMS`, prints a checksum message and builds from source. It installs no wrong file. INSTALL.md says to download the script again.
- `install.ps1` serves only Windows and does not change.

**CI result workflow** (`.github/workflows/ci-result.yml`, D10)
- Trigger: `workflow_run` completed, for `CI`, `Windows` and `Release binaries`. It covers a build, lint, test, setup or timeout failure, because it reads the run and not one step. It handles tag runs `v*`, nightly runs and manual runs. It files nothing for a normal push or a pull request.
- `scripts/ci-result.sh` does the work, so a test can run it with a fake `gh`. Values from the event go in through the environment, never into the script text.
- The failed tests come from the log of the failed jobs, not from the last 60 lines. With no failed test, the failed job and step stand in.
- Fingerprint: a hash of the sorted names. An open `verify-red` issue with the same fingerprint gets one comment for each run id, and no second issue. A closed issue with that fingerprint gives a new issue, because the fault came back.
- For a tag run, green or red, the script writes one line for each workflow in the notes of the GitHub release, so the final state is on record. When the release is not there yet, it waits up to 30 minutes. GitHub gives `cancelled` also to a run whose job passed its time limit. The script reads the job annotations: a time limit is red and files a bug. A run that a newer run replaced shows as `no result`.
- The old step in `ci.yml` goes away.

**Config `deep_verify`**: `{"enabled": false, "cadence_hours": 24, "release_gate": "after_release", "risk_paths": ["<glob>"]}`

**`bee upkeep due --kind deep`**: present when `enabled` is true. Due reasons: `never_started` (no baseline) `unverified_commits` (code commits after the schedule mark) and `unverified_risk` (the count of risky paths after the risk mark). The cadence counts only from the newest finished `all` run in the store, so a risk run or a blocked run delays nothing. The kind shows only with `--kind deep`: the general upkeep loop of waggledance hands each due item to a leader, and the owner wants a schedule of their own.

**One build profile for each checkout** (added by the supervisor on 2026-12-24)
- All checkouts share one `CARGO_TARGET_DIR`. A probe on 2026-12-24 with two small crates showed the fault: `cargo test` in checkout B ran the test program of checkout A and passed. `cargo build` in B left the program of A in place.
- `scripts/own-profile.sh <command> [args]` runs a cargo command with a build profile that belongs to this checkout. The profile inherits `release`. Its name is `wt-` and the first eight characters of the sha256 of the real path of the checkout that holds the script. Cargo then writes to `$CARGO_TARGET_DIR/<profile>/`. The same probe gave the right program in each checkout.
- It does not set or change `CARGO_TARGET_DIR`, and it deletes nothing. Each checkout uses its own space there, about 1 GB.
- `scripts/own-profile.sh --dir` prints the folder of the built program. It takes the target folder from `cargo metadata`, because `CARGO_TARGET_DIR` can be absent.
- The script writes the checkout path into the file `checkout-path` of its profile folder, so a person can see which folder is no longer in use. Nothing deletes a folder by itself.
- Local clippy then reads the release profile. Code that only a debug build has gets its lint in GitHub CI.
- `commands.test`, the live smoke, the canary and `scripts/release.sh` use it. GitHub CI does not need it, because each run has its own machine.

## Measured on 2026-12-23

- 148 tester cells since 2026-11-23: median 4.9 minutes, slowest tenth from 17.3 minutes, 21.2 hours in total.
- Median share of tester time in the cell time of a feature: 49% (98 features).
- Full local suite: 1.2 to 3.4 minutes for each green run.
- Release 2.136.0: 28 minutes from the push of main to the binaries. The Windows run took 15 of them.
- Windows was red on each of the ten release tags from v2.127.0 to v2.135.0, and green on v2.136.0 and v2.136.1, the first two after the CI wait.
- The open auto-filed issue 172 has 22 comments. Its text shows the last 60 log lines, which are passing tests, and names no failed test.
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
