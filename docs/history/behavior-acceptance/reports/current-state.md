# Current state: tests, rules and runners before behavior acceptance

Recorded 2026-12-25 for PRD section 7, step 1. Every `path:line` is at commit `508a72df0`, the start of this feature. Other cells of this feature are changing several of these lines now, so read them with `git show 508a72df0:<path>`.

## The short answer

- **No job, gate or threshold runs or requires either old level on its own.** Some rules name unit and integration tests as examples. There is one suite, `cargo test`. CI, the declared test command and the merge door all run or check that one suite. "Removing the two levels" is therefore a change to what agents are told to write and to which tests stay in the suite, not to a job that can be switched off.
- **No code coverage tool or threshold** was found in `.github/`, `.bee/config.json`, `scripts/` or the two crate manifests.
- **Most tests are in-process internal tests.** 6,908 of 7,715 run inside the test process. 561 start the `bee` binary. The other 246 read repository files or run another program.
- **Branch protection on `main`: none.** A red CI run does not stop a push or a merge on GitHub.

## 1. What depends on the two old levels

### Agent rules

| rule | where |
|---|---|
| A separate tester verifies each code feature and "adds the missing tests" | `skills/bee-swarming/references/execute.md:100`, `skills/bee-planning/SKILL.md:170`, `skills/bee-planning/SKILL.md:96` |
| The tester authors only what existing tests do not cover | `skills/bee-planning/references/plan-artifact.md:104`, `skills/bee-swarming/references/worker-details.md:39` |
| "Tests are yours to write, TDD-style, as part of the cell's own work" | `skills/bee-swarming/references/worker-details.md:38` |
| A code cell is testable by "related tests" | `skills/bee-planning/references/cells.md:81` |
| The agent owns test scope, `commands.test` is the one declared command | `skills/bee-planning/references/cells.md:214` |
| A bug fix starts with a failing test | `skills/bee-principle-red-before-green/SKILL.md:8`, `skills/bee-tdd/SKILL.md:22`, `skills/bee-planning/playbooks/bugfix/bug-fix.md:23`, `skills/bee-planning/playbooks/bugfix/bug-fix.md:53` |
| The test may be a "unit, component, integration, or regression test" | `skills/bee-tdd/SKILL.md:21` |
| A fix with no red-first proof is a P2 review finding | `skills/bee-reviewing/SKILL.md:144` |
| Test levels and doubles, "an integration test already covers the seam" | `expertise/tests.md:185`, `expertise/tests.md:327` |
| A bug's failing test may be at any seam, "unit" first in the list | `expertise/debugging.md:45` |

`AGENTS.md` names neither level.

### Task templates and cell rules

| item | where |
|---|---|
| The worker prompt asks for `<command> — <green:unit\|green:live\|green:static> — <scope reason>` | `packages/bee/prompts/worker-cell.md:99` |
| The proof classes. `green:unit` means "automated tests passed", at any level | `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:100` |
| `green:unit` is the least proof for a cell with code files | `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:117`, `:133` |
| Every new cell gets `tester_rule: true` | `packages/bee-rs/crates/bee/src/verbs/cells/validate.rs:606` |
| A plan is refused when a code cell has no `test` cell behind it | `packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs:218` |
| Which cells need a tester | `packages/bee-rs/crates/bee/src/verbs/cells/proof.rs:86` |
| Adding a cell with no tester warns that close and merge will refuse | `packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs:127` |
| The implement-plan template lists "the related tests" as automated validation | `skills/bee-shaping/references/implement-plan-template.md:118` |

### Runner commands

| command | where |
|---|---|
| `commands.test`: clippy with warnings as errors, then `cargo test --release --no-fail-fast` | `.bee/config.json:12` |
| `test_impact`: which tests `bee test --affected` selects for a change | `.bee/config.json:51` |
| Each worktree builds in its own target folder | `scripts/own-profile.sh` |
| The release test gate: `bee test --affected --committed` since the last tag | `scripts/release.sh:348` |
| The deep run attacks commits that no deep run covered | `skills/bee-deep-verify/SKILL.md:4` |
| The record that `bee test` writes | `packages/bee-rs/crates/bee/src/verbs/test_runner.rs:60` |

### CI jobs

| workflow and job | what it runs | where |
|---|---|---|
| CI, `verify` (Linux): push, pull request, daily | build, clippy, `cargo test --release --no-fail-fast`, hook manifest check | `.github/workflows/ci.yml:37`, `:61`, `:82`, `:88`, `:93` |
| Windows, `verify-windows`: push, pull request, daily | the same test command, no clippy | `.github/workflows/windows.yml:32`, `:59` |
| Windows, `install-ps1-syntax` | PowerShell 5.1 syntax check of the installer | `.github/workflows/windows.yml:61` |
| CI result | files a bug from the failed test names of a red run | `.github/workflows/ci-result.yml:46` |
| Release binaries | builds the binaries, runs no `cargo test` | `.github/workflows/release-binaries.yml:74`, `:168` |

### Branch protection

None, read on 2026-12-25 with `gh api`:

- `repos/{owner}/{repo}/branches/main/protection`: 404 "Branch not protected"
- `repos/{owner}/{repo}/rulesets`: empty list
- `repos/{owner}/{repo}/rules/branches/main`: empty list

### Reports and doors

| report or door | what it reads | where |
|---|---|---|
| `bee worktree merge` test-record door | the last `bee test` record: missing, red or stale refuses | `packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:95`, `:102`, `:116` |
| Proof line of a cell | `green:unit`, `green:live`, `green:static`, `green:red-first` | `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:100` |
| Herding settle line | prints `green:unit` as "unit-test evidence", and uses `green:unit` as the placeholder | `packages/bee-rs/crates/bee/src/herding/run.rs:6286`, `:6322` |
| Leader report form | status `unit-test-verified` | `skills/bee-planning/playbooks/session/orchestrate.md:221` |
| CI failure report | failed test names from the log | `scripts/ci-result.sh` |

## 2. Baseline numbers

### Test counts

Source: `python3 .bee/spikes/behavior-acceptance/inventory.py --rev 508a72df0`. Add `--per-file` for the count of each file. The script is in an ignored folder of the repository and was added to the commit by force.

| crate | place | files | files with tests | tests | marked ignored | start the binary | in-process internal | other |
|---|---|---|---|---|---|---|---|---|
| bee | src | 207 | 207 | 6,869 | 31 | 78 | 6,791 | 0 |
| bee | tests | 109 | 61 | 729 | 6 | 483 | 0 | 246 |
| fleet | src | 7 | 7 | 69 | 0 | 0 | 69 | 0 |
| fleet | tests | 4 | 4 | 48 | 0 | 0 | 48 | 0 |
| all | | 327 | 279 | 7,715 | 37 | 561 | 6,908 | 246 |

For `src`, only files with tests are counted. For `tests/`, every file is counted, fixtures too.

- **start the binary**: the test function, or a helper in the same file that it calls, names `built_bee`, `cargo_bin` or `CARGO_BIN_EXE_bee`.
- **in-process internal**: it does not, and it is a test in `src`, a test of the `fleet` library, or a call into a source file included by path.
- **other**: a test under `bee/tests` that reads repository files or runs another program. The `bee` crate has no library, so such a test cannot call internal functions.

Limits of these counts:

- They are a static read of the source. A helper in another file, other than the three names above, is not followed.
- Checked against one real run. At `e41365897` the script counts 7,686. The Linux log of CI run 51497604964 sums to 7,683 (7,646 passed, 0 failed, 37 ignored), after removing one summary line that a test prints for its own child process. The difference is 8 tests that build on Windows only, minus 5 tests of `heading_section.rs` that are compiled twice.
- `rg` gives 46 tests fewer. `packages/bee-rs/crates/bee/src/verbs/feedback.rs` holds one NUL byte, so `rg` treats it as a binary file and skips it.

### Times and results

| number | value | source |
|---|---|---|
| Linux, last green full suite read | 7,646 passed, 0 failed, 37 ignored | CI run 51497604964 at `e41365897`, one run |
| Windows, last green full suite read | 7,155 passed, 0 failed, 36 ignored | run 51665690369 at `e41365897`, one run |
| Linux test step (compile and run) | 354 s, after a 68 s build and 16 s of clippy, with a restored cache | run 51497604964, one run |
| Windows test step | 1,094 s | run 51665690369, one run |
| Green CI workflow, start to end, on `main` | median 507 s, 446 to 606 s, 13 runs | `gh run list --workflow ci.yml --branch main --limit 40` |
| Green Windows workflow, start to end, on `main` | median 951 s, 757 to 1,189 s, 13 runs | `gh run list --workflow windows.yml --branch main --limit 40` |
| Scheduled CI on `main` | red on clippy | run 51712557245, cause as recorded in `CONTEXT.md` |
| Suite time on this machine | not measured | the worker guard refuses the full suite inside a cell |
| Code coverage | not measured | no coverage tool |
| False accept rate and false block rate | not measured | no labelled set of builds |
| Seconds from submit to verdict | not measured | `submit` does not exist at `508a72df0` |
| Tokens for each task | not measured | no source read |
| Share of cases with an unstable result | not measured | only single flake records exist, see below |

The workflow times are `updatedAt` minus `createdAt`, so they include queue time.

## 3. Real faults that the tests found

A fault is listed when a record says a test went red on a real defect of the product or of a shipped file. This is a search of `.bee/backlog.jsonl`, `docs/knowledge/patterns/` and the commit messages, not a full history. Faults that a test found before the commit leave no record, so the true number is higher and not measured.

| fault | test | source |
|---|---|---|
| A non-ASCII dash in `install.ps1`, which must be ASCII for PowerShell 5.1 | `install_ps1_is_pure_ascii` (`bee/tests/installer_contracts.rs`) | commit `77a1e7c1f` |
| Worktree roots did not resolve on Windows when a path had a short 8.3 name. Four releases shipped while Windows CI was red | 17 tests, names not recorded | commit `0171face6` |
| Hold renewal ignored its root argument and used the process folder. The commit says shipped callers behaved the same | the commit names no test. By its subject, `renew_cross_worktree_holds_renews_active_session_rows_only` (inferred) | commit `5e82b32ec` |
| A patch-id match had no identity check, so a cap on the branch matched its own commit | "the existing stale test", not named. The guard is now `a_proof_that_descends_from_the_merge_base_is_silent` | `.bee/backlog.jsonl:1608`, `:2040` |
| Shipped plan files quoted command spellings that the guard refuses | `no_shipped_command_spelling_is_refused_by_the_widened_guard` (`bee/src/hooks/cli_shape.rs`) | `.bee/backlog.jsonl:1476`, `:1502`, commit `4360f0cfc` |
| CI gained `--no-fail-fast` and `commands.test` did not | `ci_runs_the_declared_test_command_and_adds_no_flags_to_it` (`bee/tests/proof_gate.rs`) | `docs/knowledge/patterns/20260826-a-rule-living-in-n-places-needs-one-test-that-reads-all-n.md:11` |
| The committed `AGENTS.md` carried a tail for PowerShell only | `agents_md_block_is_the_rendered_source_byte_for_byte` (`bee/tests/agents_block_render_parity.rs`) | `.bee/backlog.jsonl:1260` |
| Knowledge findings above the accepted baseline on `main` | `knowledge_check_findings_never_exceed_the_baseline` (`bee/tests/knowledge_ratchet.rs`) | CI runs 50067910521 and 50964998760 |

Six of the eight are about shipped text, files or CI settings, or about one platform. This list cannot show how often the internal tests catch a wrong behavior during the work itself.

### Reds that were not product faults

| what | source |
|---|---|
| A backup test assumed a POSIX shell and failed on Windows | run 51313374119, fixed by commit `93b463ba6` |
| A test pinned the order of a prompt, not its behavior | commit `4360f0cfc` |
| The pi test harness kept `PASEO_AGENT_ID`, so a test failed and the guard extension created 63 real `bee-lea…` items (the record title is cut there) | `.bee/backlog.jsonl:1579`, `:1581` |
| Flaky tests or runs | `.bee/backlog.jsonl:931`, `:1113`, `:1749`, `:2088`, `:2092`, `:2186`, `:2244` |

### Faults that the tests did not find

`reports/baseline-probe.md` shows four gaps in `bee verdict` on the installed binary, with the suite in place: an artifact with no build passes, a replay of an old build hides a newer one, criteria are locked again with no reason, and a command that ran zero cases passes.

## 4. Not searched

- `.bee/LEADER.md` and `.bee/playbooks/`: a worker may not read them. They can hold test rules.
- The rendered copies of the skills (`.claude/`, `.agents/`, plugin folders): the source in `skills/` is listed.
- Other projects. This cell reads this repository only.
