# Runtime drift: delivery

Feature: `runtime-drift`. Cell: rd-3, role test. Candidate: `cb6b3731e`. Base: main `f808b44dd`.
Decisions and pass criteria: `docs/history/runtime-drift/CONTEXT.md`.
The person who made these checks did not write the code.

## Result

The seven pass criteria are proven, with the limits in `Not proven`.

The first affected run was red in one test, because of two texts in `docs/history/runtime-drift/plan.md`. The cause was not in the code. The leader reworded the two texts, and the second run is green (see `Second run`).

## How the proof ran

- Program: built from this checkout with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml --bin bee`.
- Throwaway project: `.bee/tmp/rd-proof`, made with `git init` and `bee onboard --repo-root .bee/tmp/rd-proof --apply --runtime both --repo-hooks`. It has its own store. Git does not track it.
- Scripts and raw output: `.bee/tmp/rd-proof-scripts` and its folder `out`. Git does not track them.
- No install command ran. Each package command was only text in the hook JSON on stdin.
- No request went to the real OSV service. `BEE_SUPPLY_CHAIN_OSV_BASE` pointed to a local server with a fixed table, or to a closed local port.
- `HOME` pointed to an empty folder, so the audit read no file of the user.
- The shape and execution gates of the throwaway project were set with `--actor auto`. They are not an approval by the owner.

## Criterion 1: the same verdict (D1)

Command: `python3 -I d1.py`. It sends one payload to `bee hook pre-tool` and to `bee hook supply-chain`, and removes the OSV cache before each call. It compares the exit code, stderr, `additionalContext` and the number of OSV requests.

| Case | Command text | Exit, both | Answer, both | Equal |
|---|---|---|---|---|
| Pinned, `MAL-` id | `npm install rd-bad@1.0.0` | 2 | `bee supply-chain: blocked. rd-bad@1.0.0 (npm) is listed as malware in OSV: MAL-2099-0001.` and the remedy | yes |
| Pinned, clean | `npm install rd-good@1.0.0` | 0 | no text | yes |
| Not pinned, `MAL-` id | `npm install rd-bad` | 0 | note: `has malware advisories (MAL-2099-0001) on some version` | yes |
| No install | `ls docs` | 0 | no text, no OSV request | yes |
| OSV not reachable | `npm install rd-good@1.0.0` | 0 | note: `verification skipped, OSV was not reachable` | yes |
| `guards.supply_chain` is `off` | `npm install rd-bad@1.0.0` | 0 | no text, no OSV request | yes |
| Pinned, `MAL-` id, `BEE_HERDING_WORKER=1` | `npm install rd-bad@1.0.0` | 2 | the same refusal as the first case | yes |

- Each call that asked OSV sent one request. Thus the guard ran one time in the joined entry.
- The wired `PreToolUse` command of `.claude/settings.json`, run with `sh -c` and the deny payload: `exit=2 osv_requests=1`, with the same reason. The command text in this checkout and in the throwaway project is equal.
- Snapshot: `after pre-tool exists=True; after post-tool exists=False exit=0`.

## Criterion 2: two refusals (D1)

Command: `python3 -I d1b.py`, payload `npm install rd-bad@1.0.0 && echo x > .bee/state.json`.

Output: `exit=2 osv_requests=1 supply_chain_reason_count=1 write_guard_reason_count=1`. The joined stderr is the text of write-guard, a line break, and the text of supply-chain.

## Criterion 3: paths that open (D3)

Command: `python3 -I d3.py`. It runs `bee dispatch prepare --kind cell` for a cell of the throwaway project and opens the path that the prompt prints.

| Layout | claude | codex |
|---|---|---|
| Installed project | `.claude/skills/bee-swarming/references/execute.md`, opens | `.agents/skills/bee-swarming/references/execute.md`, opens |
| Skill folder absent | `load bee-swarming with skill_get ... when that does not open it, go on from this prompt` | the same text |
| Checkout layout, with a `skills` folder | `skills/bee-swarming/references/execute.md`, opens | the same path, opens |

- The same relative path opens in this checkout.
- The reviewer prompt names one path, in its text and in its default reading list. This checkout and a source layout: `expertise/review.md`. Installed project: `.bee/expertise/review.md`. A project with its own `expertise/review.md`, no bee marker and no installed guide: `.bee/expertise/review.md (not found here; use the lens and the brief)`.
- Only a native worker gets the `execute.md` line. A herding worker gets no such line, and the template on main has the same condition. For the claude case the throwaway project had `dispatch.claude_sessions` set to `false`.

## Criterion 4: flags (D4)

- `bee cells finish --help` declares `--report` and `--deviation`. `bee finish --help` declares neither.
- Audit of each `bee` example in both files against the registry, with a run of the forms in a throwaway project. Accepted: `status --brief`, `reservations list --active-only`, `reservations reserve --agent --cell --path --ttl`, `decisions active --recent`, `cells show --id`, `cells finish --id --report --outcome --files --deviation --friction`, `worktree new --feature --json`, `worktree list --json`, `worktree unregister --id`. A control with `--active-onl` is refused as an unknown flag.
- One more wrong example: the nudge consult had no `--runtime`, which `bee dispatch prepare` requires (`missing required argument(s) ... --runtime`). With the flag the call prepares a dispatch.
- `git worktree remove --force` is a valid flag. It was removed because it hides unsaved work, not because it is wrong.
- `grep -c worker-details packages/bee-rs/crates/bee/tests/fixtures/skill_command_refs_allow.txt`: `0`. The allowlist line is gone.
- `git worktree remove` in the throwaway project, clean tree: `exit 0`, the tree is gone.
- The same command with an unsaved file: `exit 128`, `contains modified or untracked files, use --force to delete it`. The file stays.

## Criterion 5: check limits (D5)

The owner found the first version (six bullets, 340 words) too long. The section now has six bullets and 140 words with its header line; main has seven bullets and 400 words. This is a comparison by reading.

| Core limit | Bullet |
|---|---|
| One smallest reliable check for each criterion, reuse of evidence, stop | 1 |
| A check comes only from a quote; an order that was left out goes in `deviations` | 2 |
| Required checks stay; data loss, permission and irreversible boundaries are proved one time | 3 |
| What blocks; no search for rare cases | 4 |
| The check after a repair | 5 |
| No new tests by default, no weaker checks, missing evidence is reported | 6 |

These clauses of main are no longer written out in the section: a successful command alone proves no user outcome; a check of the test proves no criterion; high risk alone does not widen the scope; use one folder again. The header line points to `behavior-acceptance.md` for the detail, and bullets 1 and 2 still limit the scope.

| 7 | A successful command alone proves no user outcome | 1 |

No clause is without a home.

## Criterion 6: the reflect example (D6)

The script reads both commands from the `AGENTS.md` that onboarding wrote in the throwaway project and runs them with no change. The project had two capped cells, `auth-3` and `auth-4`.

| Step | `bee close --feature tiny --dry-run`, line `door mistakes` |
|---|---|
| Before | `BLOCKING — pending — 2 capped cell(s) recorded no reflection and no clean-run statement (auth-3, auth-4)` |
| After the example with a mistake, `exit 0` | `BLOCKING — pending — 1 capped cell(s) recorded no reflection and no clean-run statement (auth-4)` |
| After the example with no mistake, `exit 0` | `open — answered by this run` |

A real `bee close --feature tiny` then stopped at a different door, the leader check, and did not ask for a reflection. No entry went to the mailbox of this repository.

## Criterion 7: regen (D2)

- `python3 -I d2.py` reads each TOML file with a TOML parser and compares name, description and body with the template. All six are equal on the branch. On main only `bee-guard` is equal.
- `bee dev regen`, one run on the committed candidate: `bee dev regen: all 4 steps green.`
- `git status --porcelain` is empty before and after. The hash of all tracked files is `719903aa63a773e8` before and after. The files on the branch come from the regen of rd-2, so this run is the repeat that changes nothing.

## Affected checks

Command: `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main`, one run on `cb6b3731e`.

- Scope: `full suite because no test_impact rule matches` the changed file `packages/bee-rs/crates/bee/tests/fixtures/skill_command_refs_allow.txt`.
- Clippy: passes, 11.7 s.
- Tests: exit 101, 36.8 s. 139 tests pass and 1 fails.

The red test is `no_shipped_command_spelling_is_refused_by_the_shape_guard` in `repository_text_rules`. It reads each `bee` command in a fenced block of a document and refuses one that does not match the CLI. It names two texts, both in the fenced JSON of `docs/history/runtime-drift/plan.md`:

- In the action of rd-2: the command `cells finish` with `--id` and no value.
- In the truths of rd-2: the sentence that starts with `worker-details.md names`. The test reads the rest of the sentence as a command with no `--id`.

State on main: `plan.md` is not on main, and the test file is the same there. With `plan.md` moved aside for one run on this branch, the same test binary gives `17 passed; 0 failed`. The file is back and has no change. Thus this branch brought the red. The test did not run in a checkout of main.

Repair, not done here because this cell may change only this file: write the two texts in the plan so that the word `bee` does not stand before `cells finish`, then run the affected checks again.

### Second run

The leader reworded the two texts and ran the same command one time on 2027-01-01, after the commit of that repair. Clippy passes in 13.5 s and all tests pass in 70.7 s. `.bee/logs/test-results.json` holds `green: true`.

## Lines outside D1 to D6

- `devtools/mod.rs`: the comments on the history and the order of the chain are gone, and three other comment lines no longer say "three". They describe the step count that D2 changes.
- `docs/handbook/register.md`, `cells-authoring-and-revision.md`, `cells/obligation.rs` and `registry_payload.json`: only the text on the regen steps (D2).
- `verbs/status_full/orient.rs`: `playbook_ref` uses the shared lookup (D3). The list of folders and the fallback text did not change.
- No other source line is outside D1 to D6. No file of `wt/task-names` changes. The one change in a test folder removes the allowlist line, so that check is stricter.

## Not proven

- The second round ran the nine text contract tests (75 passed), clippy and a repeated regen with no change. The full affected run was green at `60ce6fc28`; it did not run again after the change of the review path. It must run before a merge.
- A real Claude session and a real Codex session with the new program. The hooks ran only with fake payloads.
- The answer of the real OSV service.
- A worker prompt for a cell of this checkout. The checkout layout ran in the throwaway project, because the order forbids a dispatch of a real cell.
- The `execute.md` lookup for a feature with its own worktree, with the absolute path to the control root. No criterion names it.
- `bee close` to its end in the throwaway project. The leader check and the user test stay open there.

## Found, not changed

- The program at `.bee/bin/bee` of this repository is version 2.141.0. The wired Claude hook uses that program, so the new guard works here only after an update of the program.
- `bee finish --report` works when you run it, although its help does not declare the flag. The corrected text names the declared command.
- The help of `bee dispatch prepare` says that `--session-id` is ignored without `--claim`. The program refuses the call. Version 2.141.0 does the same.
- `spawn-proof.md` keeps one line with `git worktree remove --force` as the recorded result of an old run. The plan orders this.
