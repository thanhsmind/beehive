# dvs-6 — independent check of the deep verify stage

Date: 2026-12-24. Checked commit: `bf8359193`. Range: `5a4294a34..bf8359193` and `bab81b3a0`.

**Result: not accepted yet.** Two faults break a decision (F1, F2). Two smaller faults need a choice (F3, F4). All tests that ran are green, because no test holds these four cases.

The program under test is `<profile folder>/bee` from `bash scripts/own-profile.sh --dir`. The lab scripts and their full output are in `.bee/tmp/dvs6-lab/` of this worktree. Git does not track that folder, so this report holds the important output.

## Faults

### F1 — a Go or Node command that runs zero tests is green (breaks D3)

File: `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:211-216`, called from `verbs/test_runner.rs` (`run_recorded`). Cell: dvs-1.

`proof_ran_zero_tests` names `go test` and `node --test` as runners that it knows. It looks for `0 tests`, `ran 0`, `no tests ran` and `no tests run`. The real programs print other words: Go prints `[no tests to run]`, and Node prints `tests 0`. So the affected run is green, and the merge door accepts that record.

```
$ go test ./... -run Nothing
ok  	x	0.002s [no tests to run]
[exit 0]
$ bee test --affected --base HEAD
scope: affected — 1 command(s) for 1 changed file(s) since 1576ef34b5898858a1d5e484cb7fc579af439edf
✓ go test ./... -run Nothing (0.0s)
next: green (record: .bee/logs/test-results.json) — back to what you were doing
[exit 0]

$ node --test 'nothing/*.test.mjs'
ℹ tests 0
ℹ pass 0
[exit 0]
$ bee test --affected --base HEAD
✓ node --test 'nothing/*.test.mjs' (0.0s)
next: green (record: .bee/logs/test-results.json) — back to what you were doing
[exit 0]
```

A Node name filter that matches nothing (`--test-name-pattern=nothing`) prints `tests 1` and `pass 1` for the file, so the count cannot show that case.

This repo uses only cargo, so its own releases do not meet F1. Each other project with a Go or Node map does.

### F2 — the release publish script is not in the risk list of this repo (breaks D6)

File: `.bee/config.json`, `deep_verify.risk_paths`. The script came with dvs-8, after dvs-4 wrote the list.

D6 names release code as risky. `scripts/publish-assets.sh` decides what becomes public and what becomes Latest. A change of it gives no warning at a release and does not come first in a deep run. With the real config of this repo in a throwaway repository, six scripts changed and three were reported:

```
$ bee deep-verify check --base 750185e9201aef62ec71951f396056b798e0ba05
bee deep-verify check: warning: 3 risky path(s) changed after the risk mark with no deep run, ...
  scripts/install.sh
  scripts/release-dirt.sh
  scripts/release.sh
```

Not reported: `scripts/publish-assets.sh`, `scripts/ci-result.sh`, `scripts/own-profile.sh`. The first one is release code without doubt. The other two are a choice of the leader. The check of this branch shows the same hole: it lists 8 risky paths and not `scripts/publish-assets.sh`, which is new in the range.

### F3 — a `risk_paths` value that is not a list passes with no word, also with `before_release`

File: `packages/bee-rs/crates/bee/src/verbs/deep_verify.rs:334-343` (`risk_globs_of`). Cell: dvs-3.

A project that writes one glob as a string gets no protection, and the check says that all is well. `bee config set` accepts the string. The check names a wrong `release_gate`, but not a wrong `risk_paths`. CONTEXT.md does not say what must happen, so the leader decides: a warning, or exit 2 with `before_release`.

```
config: {"deep_verify":{"release_gate":"before_release","risk_paths":"risk/**"}}
$ bee deep-verify check --base 45258901679e4bcb7b383c92553929268b8f2288      (risk/r.txt changed)
bee deep-verify check: no risky path waits for a deep run, range 45258901...510997c9...
[exit 0]
```

Same family: with a `.bee/config.json` that does not parse, the gate reads as `after_release`. The check then warns and exits 0. bee prints that the file does not parse.

### F4 — `record` accepts a range with `--from` after `--to`, and the schedule goes quiet (small)

File: `packages/bee-rs/crates/bee/src/verbs/deep_verify.rs:593-610` (`record`). Cell: dvs-3.

The row moves no mark, which is right. But it counts as a finished `all` run, so the due signal is quiet for 24 hours and nothing was checked. `void` is the way out, but nothing tells the bot to use it.

```
$ bee upkeep due --kind deep
deep: due — unverified_commits, unverified_risk
[exit 10]
$ bee deep-verify record --from <HEAD> --to <baseline> --scope all --outcome clean --faults 0 --serious 0 ...
recorded row 80723842-...: schedule mark 821ca9af..., risk mark 821ca9af...
[exit 0]
$ bee upkeep due --kind deep
deep: not due (cadence 24h)
[exit 0]
```

## Notes that are not faults

- N1. `test_impact` has no rule that names the new test target `deep_verify_stage`. The rule for `packages/bee-rs/crates/bee/src/verbs/*.rs` must name it, else a change of `deep_verify.rs` or `test_impact.rs` does not run it before a merge. The targets `output_spill` and `test_impact_map` are also in no rule. `critical_signatures` is the known item p-4f65fd15.
- N2. `.bee/verify/verify-app/features/pi-runtime.md` lines 22, 23, 116 and 124 tell an agent to run plain `cargo test --release`. `LEADER.md:77` says that a plain run can use the program of another checkout. `.bee/verify/verify-app/SKILL.md:48` still says that `build` runs plain cargo.
- N3. A Windows run that does not compile gives the bug text `verify-windows: Verify chain (full suite, no exclusions)`. Two different compile errors then have one fingerprint and one bug. CONTEXT.md allows this.
- N4. After a rewritten history with no `v*` tag in the new history, `start --again` puts the risk mark at HEAD. Risky code that waited before is then no longer listed. The table in CONTEXT.md says so, and the audit row shows it.
- N5. After the tag exists, a resumed release does not run the deep check again, so its `OK` line has no deep warning. The first run printed it.
- N6. The merge door ignores a later commit of a mapped `.md` file, as the plan says. The knowledge concept of the merge door names this limit.

## Live run in a throwaway repository

Order: due, start, change, dry run, affected run, due, range, check, record, due, change, check. Shortened output of `.bee/tmp/dvs6-lab/live.out`:

```
$ bee upkeep due --kind deep --json            never_started                                   [exit 10]
$ bee deep-verify start
baseline written: schedule mark a3805d70..., risk mark a3805d70...                             [exit 0]
$ bee upkeep due --kind deep
deep: not due (cadence 24h)                                                                    [exit 0]
$ bee test --affected --base v1.0.0
scope: affected — 3 command(s) for 3 changed file(s) since a3805d7057f3f3be22f9c704e5622a946ebfa251
✓ echo ALWAYS (0.0s)
✓ echo SRC (0.0s)
✓ echo RISK (0.0s)                                                                             [exit 0]
$ bee upkeep due --kind deep
deep: due — unverified_commits, unverified_risk
  run: /bee-deep-verify                                                                        [exit 10]
$ bee deep-verify range --json
  "from": "a3805d70...", "to": "aaf80eac...", "files": ["risk/r.txt","src/a.txt"], "risk_first": ["risk/r.txt"]
$ bee deep-verify check --base v1.0.0
bee deep-verify check: warning: 1 risky path(s) changed after the risk mark with no deep run, range a3805d70...aaf80eac...:
  risk/r.txt
A later deep run takes these paths first.
Next: (the range command, the skill and the record command)                                    [exit 0]
(record: a clean run of scope all from a3805d70 to aaf80eac, 0 faults)
recorded row f2581d2b-...: schedule mark aaf80eac..., risk mark aaf80eac...                    [exit 0]
$ bee upkeep due --kind deep --json            reasons [], last_run clean                      [exit 0]
$ bee deep-verify check
bee deep-verify check: no risky path waits for a deep run, range aaf80eac...aaf80eac...        [exit 0]
(a new commit in risk/)
$ bee upkeep due --kind deep
deep: not due (cadence 24h)                                                                    [exit 0]
$ bee deep-verify check --json                 verdict warn, paths ["risk/r.txt"]              [exit 0]
$ bee upkeep due --json                        six kinds, no deep                              [exit 0]
```

## CI result script with real runs

`scripts/ci-result.sh` ran against real GitHub runs. A wrapper let only read calls through and wrote each write call to a file. No issue and no release changed.

| Run | Input | Result |
|---|---|---|
| 50067912038 | Windows, tag v2.135.0, red | one `issue create` with version, workflow and failed step, one `release edit` with `CI result, Windows: red` |
| 51233763384 | CI, nightly, red | one `issue create` that names `test_quiet_heartbeat_settle_with_block_verdict_injects_no_nudge` |
| 51170752588 | Windows, nightly, red | one `issue create` with the failed step; the log holds compile errors and no failed test |
| 51313374119 | Windows, normal push, red | `a normal push — nothing to file` |
| 50388108252 | cancelled by a newer run, given as a nightly run | the annotations were read, nothing filed |

`ci_state` of `scripts/release.sh`, run alone: v2.137.0 gives `CI green, Windows green`, v2.135.0 gives `CI red, Windows red`, an unknown commit gives `CI not finished, Windows not finished`. The job names of the real run 51457605580 are the names that the release script waits for. The key `queue: max` is in the GitHub documentation.

I read the workflows against D8, D10 and D11 and found no more faults: no CI wait before the tag, three counted builds, draft first, the macOS jobs after the publish job, and no event value inside script text.

## Installer on a simulated Mac

| Case | Proof | Result |
|---|---|---|
| file there | `a_mac_installs_the_published_file_that_matches_its_own_checksum` | installed, no build |
| file missing, cargo there | `a_mac_with_cargo_builds_the_same_version_while_the_file_is_not_published` | clear message, build of the same tag |
| file missing, no cargo | `a_mac_with_no_cargo_stops_with_three_choices_before_any_write` | stop, target unchanged |
| wrong or missing checksum | `a_mac_never_installs_a_file_whose_checksum_differs`, `..._that_has_no_checksum` | refused, source build |
| older release, only `SHA256SUMS` | `a_mac_reads_sha256sums_for_an_older_release` | installed |

I also ran the script with a fake `uname`, the real `curl` and the real GitHub releases, into a temporary target. For v2.136.1 the checksum from `SHA256SUMS` matched. The Mac program cannot run on Linux, so the script went to the source build. For the tag v0.0.404 with no cargo it stopped with the three choices. The target kept only its own file each time.

## Two checkouts

`own_profile`: 5 of 5 green. `two_checkouts_with_one_target_folder_each_run_their_own_program_and_test` builds two crates with one name in one target folder, and each checkout runs its own program and its own test.

## Rule text against the binary

`skill_command_refs`: 8 of 8 green. It compares each `bee` command and flag in `skills/` and `packages/bee/` with the registry of the built binary. By hand I checked the commands of `delivery.md`, and the flags of `waggledance dispatch` and `waggledance mail send` in the skill and in `schedule.sh`. All exist.

## Each contract and its test

New tests are marked `new`.

| Contract | Test |
|---|---|
| D1 selection, order, no repeat | `mapped_areas_run_always_and_their_commands_in_config_order`; map of this repo: `test_impact_map.rs` |
| D1 rename, delete, untracked, `--committed` | new `affected_a_rename_counts_both_paths_and_a_delete_counts_its_path`, `affected_an_untracked_and_an_uncommitted_file_count_only_without_committed` |
| D1 a commit made before the run | new `affected_a_change_that_was_committed_before_the_run_is_still_selected` |
| D2 unmapped file | `an_unmapped_code_file_runs_the_full_suite_and_is_named` |
| D2 shared path with a mapped path, the config | new `affected_a_shared_path_beside_a_mapped_path_runs_the_full_suite_and_records_why`, `a_shared_path_or_the_config_wins_over_a_matching_rule` |
| D2 no map, malformed map, unreadable base | new `affected_a_missing_or_malformed_map_...`, `a_malformed_map_is_the_full_suite_and_never_an_empty_selection`, `affected_an_unreadable_base_runs_the_full_suite` |
| D3 zero tests | `an_affected_command_that_runs_zero_tests_is_red`; new `affected_zero_tests_is_judged_on_the_total_of_one_command`. Go and Node: no test, see F1 |
| Nothing selected, dry run | new `affected_documents_and_a_dry_run_run_nothing_and_write_no_record` |
| Claim door | the `classify_red_base` test in `verbs/cells/tests.rs` |
| Merge door | `merge_full_suite.rs`; new: malformed map, rename, a branch that narrows its own map |
| D4 one tester for the feature | new `one_capped_test_cell_pairs_with_each_code_cell_that_it_depends_on` |
| D5 marks: blocked, hole, start --again | the `deep_verify_*` unit tests |
| D5 marks: serious then clean `all`, serious from the mark, void | new `deep_verify_a_clean_all_run_after_a_serious_one_...`, `deep_verify_a_serious_run_from_the_risk_mark_...`, `deep_verify_void_gives_back_the_mark_...` |
| D5 clean risk, then serious `all` | `deep_verify_a_serious_fault_takes_the_risk_mark_back_and_a_clean_risk_run_moves_it_again` |
| D5 rewritten history, risky commit after the tag | new `deep_rewritten_history_...`, `deep_run_goes_from_never_started_to_due_to_quiet_...` |
| D5 one store for all worktrees | new `deep_rows_from_a_linked_worktree_go_to_the_store_of_the_main_checkout` |
| D5 upkeep, off by default, not in the general list | `deep_verify_upkeep_names_the_debt_...`; new `deep_upkeep_is_absent_when_disabled_and_from_the_general_list`, `upkeep_group_deep_kind_is_never_due_when_it_is_off_or_not_a_boolean` |
| D5 the schedule script | new `schedule_dispatches_the_skill_only_when_a_deep_run_is_due`, `schedule_dispatches_nothing_when_the_due_signal_fails` |
| D6 check with each gate, with and without a baseline, writes nothing | new `deep_check_exit_code_follows_the_gate_with_and_without_a_baseline_and_writes_nothing` |
| D6 the list survives two releases | `deep_verify_a_risky_path_stays_first_through_releases_until_a_run_covers_it` |
| D6 warning in the release | `the_release_warns_about_risky_code_with_no_deep_run_and_goes_on`, `the_release_checks_the_deep_debt_before_it_writes_and_repeats_the_warning_at_the_end` |
| D8, D11 release and publish | `ci_check_release_sh_reads_no_ci_before_it_pushes_the_tag`, the tail tests of `proof_gate.rs`, `publish_assets.rs` |
| D10 the bug | `ci_result.rs` |
| D11 installer | the `a_mac_*` tests of `installer_contracts.rs` |
| Build profile | `own_profile.rs` |
| D7, D12 | rule text only, no program does it: `packages/bee/LEADER.md:170` and `LEADER.md:31`. Read by me, no test |

## Commands and results

Each cargo command ran as `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee ...`.

| Command | Result |
|---|---|
| `--bin bee -- test_impact deep_verify upkeep_group worktree` | 500 passed, 0 failed, 3 ignored |
| `--test deep_verify_stage` | 15 passed |
| `--test merge_full_suite` | 21 passed |
| `--test ci_result` | 18 passed |
| `--test publish_assets` | 9 passed |
| `--test installer_contracts` | 42 passed |
| `--test own_profile` | 5 passed |
| `--test proof_gate` | 20 passed |
| `--test skill_command_refs` | 8 passed |
| `--test test_impact_map` | 4 passed |
| clippy with `-D warnings` on the two changed test targets | clean |

## Not checked

- The full suite. The leader runs it.
- A real Mac, Git Bash, and the `wget` branch of the installer. `wget` is not on this machine.
- The workflows on GitHub, and a job that passed its time limit. The repo has no such run in the runs that I read.
- A real release, and a real `waggledance dispatch`.

## Recheck

Date: 2026-12-24. Checked commit: `bb7e14ecf`. Fix commits: `1050f1eae` (F1), `715959a8b` (F3, F4), `f85254ccc` (F2 and the map).

**Result: not accepted yet.** The commands of F1 to F4 now give the right answer. The fix of F1 brings one new fault (F5) and leaves two forms of zero tests green (F6, F7). All three are in dvs-1.

The program came from a new build of this commit with `scripts/own-profile.sh`. Go 1.27.4 and Node 26.13.1 are real. The lab is in `.bee/tmp/dvs6-lab2/`. Git does not track it.

### F1 to F4 again

| Fault | Command | Before | Now |
|---|---|---|---|
| F1 | `go test ./... -run Nothing` | green | red, `this command ran 0 tests` |
| F1 | `node --test 'nothing/*.test.mjs'` | green | red, `this command ran 0 tests` |
| F2 | `deep-verify check` with the config of this repo, each script changed | 3 paths | 6 paths, with `scripts/publish-assets.sh` and `scripts/ci-result.sh` |
| F3 | `check`, `risk_paths` is `"risk/**"`, `after_release` | no word, exit 0 | warning, exit 0 |
| F3 | the same with `before_release` | no word, exit 0 | `refused`, exit 2 |
| F4 | `record` with `--from` after `--to` | row written, schedule quiet | exit 1, store unchanged |

F1, the opposite error. Each of these is green, as it must be:

- `go test ./... -run TestAlpha` with three packages, where one has a match, one has no match and one has no test file. Also with `-v`, with `-v -p 1`, with `-cover` and from the Go cache.
- `node --test` with 10 tests, with the default reporter and with `--test-reporter=tap`. `npm test` with the same 10 tests.
- `go test ./... -run Nothing && node --test`: no Go test and 10 Node tests.

F3: a list with a number in it, an object and `true` also warn or refuse. An empty list and `null` stay clean. `range` and `upkeep due --kind deep` warn too. The JSON of `upkeep due` stays clean, because the warning goes to stderr. The plain `upkeep due` prints no such warning.

F4: a `--from` on a side branch is refused. A row with `--from` equal to `--to` is accepted. It never makes the due signal quiet and never shows as `last_run`, before or after a real run.

### The finish check of a cell

15 lab cells went through `bee cells finish` with `cells.cap_proof_mode` set to `enforce`. The normal cargo, pytest and npm proofs give the right answer, and the answer of 2.137.0. `bee report cap-proof` read 1113 real proofs with 2.137.0 and with the new build. The two answers are equal, with 0 `zero_tests`. One Go proof is wrong, see F5.

### F5: the finish check refuses a green Go proof (new, from `1050f1eae`)

File: `packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:204-228` (`go_tests_run`), called at line 427.

The finish check gives the whole proof line to the count: `<command> — green:unit — <reason>`. The first line of the Go output then does not start with `ok`, so it does not count. When only the first package ran a test, the total is 0.

```
verify: go test ./...
proof:  go test ./... — green:unit — ok  	x/a	0.002s
        ok  	x/b	0.002s [no tests to run]
        ?   	x/c	[no test files]
2.137.0:   capped, exit 0
new build: refused — the proof records 0 tests run, exit 1
```

With `enforce` the cap is refused. With the default `observe`, the same lab cell caps, and the audit row says `enforce would refuse: zero_tests`, which is wrong.

### F6: `go test -cover` with no test file is green (breaks D3)

File: `finish_support.rs:215`. With `-cover`, Go prints no `[no test files]` line.

```
$ go test -cover ./...
	x/c		coverage: 0.0% of statements
[exit 0]
$ bee test --affected --base HEAD
✓ go test -cover ./... (0.0s)
next: green (record: .bee/logs/test-results.json)
[exit 0]
```

### F7: Node output with colour is not counted (breaks D3)

File: `finish_support.rs:237`. With `FORCE_COLOR` in the environment, a colour code stands before `ℹ tests 0`.

```
$ FORCE_COLOR=1 node --test 'nothing/*.test.mjs'
ESC[34mℹ tests 0ESC[39m
[exit 0]
$ bee test --affected --base HEAD
✓ FORCE_COLOR=1 node --test 'nothing/*.test.mjs' (0.0s)
next: green (record: .bee/logs/test-results.json)
[exit 0]
```

The knowledge concept names three outputs that the count does not catch. F6 and F7 are not in that list. This repo uses only cargo, so its own releases do not meet F5, F6 or F7.

### Notes that are not faults

- N7. One command with a Go part that has no tests and a pytest part that ran 3 tests is red. The rule is one test target for each command, and a red result is not silent. But the concept says that zero means that no runner ran a test, and that is not true here.
- N8. The `risk_paths` warning reads the config on disk and the config at HEAD. After a fix on disk it stays until the commit, and its text does not say so.
- N9. A `.bee/config.json` that does not parse still gives exit 0 when the commit has `before_release`. bee prints that the file does not parse. The first report named this under F3.
- N10. `reports/timing.md`, a file of dvs-4, is not there. The report of dvs-4 says that the leader measures it.
- N11. A change in `verbs/cells/**` does not select `--test deep_verify_stage`. The new Go and Node cases of that file then run only in CI or in a full run.

### The skill, the rules and the release script (dvs-4, dvs-5)

- `scripts/release.sh` builds the program, then runs the deep check, before it writes a file. It stops on a non-zero exit and prints the warning again before the `OK` line. The test gate runs `bee test --affected --committed --base <last tag>`. The resume path runs the check when the tag does not exist.
- The skill can start with no other session. It takes the risk range first, works in a clone, fixes nothing, approves no gate and commits only its own files. `schedule.sh` stops on exit 0 and sends nothing on an error.
- The rule texts state the affected tests, one light tester, the separate deep run, D7, D8, D10, D11 and D12. No text asks for a full local suite when a map exists. The 22 rule markers are the same before and after.

### New tests

All are in `packages/bee-rs/crates/bee/tests/deep_verify_stage.rs` and use the built program. No assertion was removed. F5, F6 and F7 have no test yet, because such a test is red now.

- `affected_go_and_node_output_is_red_only_when_no_package_and_no_file_ran_a_test`
- `finish_reads_the_count_of_cargo_pytest_and_npm_proofs`
- `deep_a_run_of_an_equal_range_is_accepted_and_never_quiets_the_due_signal`
- `deep_record_refuses_a_from_that_is_on_a_side_branch`
- `deep_upkeep_warns_on_stderr_and_keeps_its_json_for_a_wrong_config_value`

### Commands and results

| Command | Result |
|---|---|
| `--bin bee -- test_impact deep_verify upkeep_group worktree` | 504 passed, 0 failed, 3 ignored |
| `--test deep_verify_stage` | 20 passed |
| `--test merge_full_suite` | 21 passed |
| `--test ci_result` | 18 passed |
| `--test test_impact_map` | 6 passed |
| `--bin bee -- verbs::cells::` | 569 passed, 0 failed, 10 ignored |
| `--test proof_gate` | 20 passed |
| `--test skill_triggers --test verb_doctrine_home --test rule_index_parity --test skill_command_refs` | all passed |
| clippy with `-D warnings` on `deep_verify_stage` | clean |

### Not checked again

- The full suite. The leader runs it.
- The code of dvs-2, dvs-8, dvs-9 and dvs-10 did not change after the first check. For these I use the first report, and I ran only `merge_full_suite` and `ci_result` again.
- Real jest, vitest and pytest. They are not on this machine, so only text samples show those forms.

## Second recheck

Date: 2026-12-24. Checked commit: `3a39cb45c` only.

**Result: not accepted yet.** F5, F6 and F7 are closed. Reading the new code found one false red (F8). It is in dvs-1.

The program is a new build of this commit. Go 1.27.4, Node 26.13.1, cargo and bun 1.4.5 are real. The lab is in `.bee/tmp/dvs6-lab3/`. Git does not track it.

### F1 and F5 to F7 again

| Fault | Command | Now |
|---|---|---|
| F1 | `go test ./... -run Nothing`, `node --test 'nothing/*.test.mjs'` | red, `this command ran 0 tests` |
| F5 | `cells finish` with the Go proof of F5, `enforce` | capped, exit 0 |
| F5 | the same with `observe` | capped, no wrong audit row |
| F6 | `go test -cover ./...` with no test file | red |
| F7 | `FORCE_COLOR=1 node --test 'nothing/*.test.mjs'` | red |

- All 24 commands of the last zero-test lab give the correct result.
- All 15 lab proofs of the finish check get the same answer as from 2.137.0. So a Go or Node proof with zero tests caps again, as in 2.137.0. The knowledge concept says so.
- `finish_support.rs` is equal to its state before `1050f1eae`. The one difference is `pub(crate)` on `count_before` and `libtest_tests_run`.

The opposite direction. Each of these is green, as it must be:

- `go test -cover` with one package that ran tests and one with no test file. Also with `-coverpkg` and with `-coverprofile`.
- `go test`, also with `-v` and with `-json`, on packages with a benchmark, an example, a fuzz test, a `TestMain` and no test file.
- `FORCE_COLOR=1 node --test` with 10 tests. Also a Node file whose test names and output hold `0 tests`, `# tests 0` and a broken colour code.
- `cargo test` with a library, a program, three test files (one is empty) and a doc test. Also with colour and with `--nocapture`.

### F8: a line in the output can make a green run red

File: `packages/bee-rs/crates/bee/src/verbs/test_runner.rs:577-587` (`output_ran_zero_tests`). When no counter finds a count, the function gives the raw output to `proof_ran_zero_tests`. That function looks for `0 tests`, `ran 0`, `0 passed` and more, at any place in the text. In a one-line proof that is safe. In raw output, a log line or a test name can hold these words.

This occurs with a runner that has no counter, for example bun, mocha or Playwright behind `npm test`. Only bun is on this machine.

```
$ npm test
bun test v1.4.5 (a7733435c)
Ran 0 migrations
 1 pass
 0 fail
Ran 1 test across 1 file. [3.00ms]
[exit 0]
$ bee test --affected --base HEAD
✗ npm test (0.1s, exit 0)
next: bee test: this command ran 0 tests, so it proves nothing — fix its filter in test_impact
```

A test with the name `counts 0 tests of an empty list` that logs `0 tests left` gives the same red. Without such a line the same project is green.

The record is red, and the text tells the user to correct a filter that is not wrong. The way out is a plain `bee test`, which has no zero check and was green in the lab. The code before this commit has the same fallback, and my two earlier checks did not find it. This repo uses only cargo, which always prints a count, so its own releases do not meet F8.

Proposal: when no counter finds a count, the answer is "not zero". No existing test sample needs the fallback, because each red sample has a counter. The cost is a missed zero for a runner with no counter. That is one more known limit for the concept.

### Notes that are not blockers

- N12. `go test -v ./...` is red when one package starts its own test program two times with a filter that matches nothing, and only one other package ran tests. The `warnings` count in `go_tests_run` takes that package away. In this lab Go always printed `[no tests to run]` on the `ok` line itself, so that count is possibly not necessary. The form is rare.
- N13. In the same project, `go test ./a` alone is red, because Go itself prints `[no tests to run]` for a package that ran two tests.
- N14. `cargo test` is red when the library has no tests and the only test target has `harness = false` and its own output. `cargo test --test <name>` is green. The rule "one command names one test target" covers this.
- N15. The text `running 0 tests` makes an output red for each runner. As far as I know, Deno prints it for a file with no match. Deno is not on this machine, so I tried only a text sample. The proposal for F8 removes this too.

### Tests and commands

I added no test and removed none. The unit tests of `test_runner.rs` and `cells/tests.rs` hold F5, F6 and F7. A test for F8 is red now, so it must come with the fix.

| Command | Result |
|---|---|
| `--bin bee -- test_impact deep_verify upkeep_group worktree` | 504 passed, 0 failed, 3 ignored |
| `--test deep_verify_stage` | 20 passed |
| `--test merge_full_suite` | 21 passed |
| `--test ci_result` | 18 passed |
| `--bin bee -- verbs::cells:: test_runner` | 590 passed, 0 failed, 10 ignored |
| `--test test_impact_map` | 6 passed |

Not run: the full suite. Not on this machine: jest, vitest, pytest, mocha, Playwright and Deno. The other cells did not change, so their results stay as in the two reports above.

## Third recheck

Date: 2026-12-24. Checked commit: `dc05e19b8` only.

**Result: accepted.** F8 is closed. F1 to F7 stay closed. No new fault.

The program is a new build of this commit. Go, Node, cargo and bun are real. The lab is in `.bee/tmp/dvs6-lab4/`. Git does not track it.

The change removes the call of `proof_ran_zero_tests` from `output_ran_zero_tests`. The answer is now "zero" only when at least one counter finds a count and the sum is 0. The finish check of a cell does not change.

| Fault | Command | Now |
|---|---|---|
| F8 | `npm test` and `bun test t`, the output holds `Ran 0 migrations` | green |
| F8 | `npm test`, a test logs `0 tests left` | green |
| F8 | text sample of mocha with `0 tests`, `ran 0 tests` and `0 passed` | green |
| F1 | `go test ./... -run Nothing`, `node --test 'nothing/*.test.mjs'` | red, `this command ran 0 tests` |
| F6 | `go test -cover ./...` with no test file | red |
| F7 | `FORCE_COLOR=1 node --test 'nothing/*.test.mjs'` | red |

- All 24 commands of the zero-test lab give the correct result: 12 red and 12 green.
- 26 of the 30 commands of the false-red lab give the correct result. The other 4 are the known forms N12 (two commands), N13 and N14. They are still red.
- N15 is closed: the text `running 0 tests` with 3 passed tests is green.
- A bun test that fails is red. `bun test t -t nothing_here` is red too, because bun itself exits 1.
- Known limit, by decision: a runner with no counter that exits 0 with no test is green. The knowledge concept says so.

I added no test. The fix has its own test, `zero_tests_is_never_read_from_a_runner_with_no_counter`.

| Command | Result |
|---|---|
| `--bin bee -- test_impact deep_verify upkeep_group worktree` | 504 passed, 0 failed, 3 ignored |
| `--test deep_verify_stage` | 20 passed |
| `--test merge_full_suite` | 21 passed |
| `--test ci_result` | 18 passed |
| `--bin bee -- verbs::cells:: test_runner` | 591 passed, 0 failed, 10 ignored |

Not run: the full suite. Mocha and Deno are not on this machine, so those two are text samples. I did not run F5 again, because its code did not change. The other cells did not change, so their results stay as in the reports above.
