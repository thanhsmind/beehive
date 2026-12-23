# Remove OpenCode — Live upgrade report

**Cell:** rmoc-4
**Date:** 2026-12-24
**Code under test:** commit af524a1cd

## Result

No case lost a file that must stay. Three cases break the contract. They are in the section "Contract gaps". The product code is not changed.

## Method

- New binary: built from the branch, sha256 `000c26a65eeea8f35177c54041ea08eae6c87f627ae274f3c1a5ee61d1f8c65e`. It refuses the runtime `opencode` in the plugin-distribution flags, and it prints the end-of-support notice.
- Old binaries: the published files of 2.136.2 and 2.120.0. Each checksum agrees with `SHA256SUMS`.
- Each old install used the binary and a source clone of its own tag. Each project was a new git repo with a plain file as `.bee/bin/bee`, and each run used a throwaway `HOME`.
- Each case compared a sha256 list of the full project, without `.git`, before and after the upgrade. The list also has the links and the executable bits.
- Each case ran the check first. The check wrote nothing in all cases of the main table and the second table.
- The files outside `.opencode/` were compared with a control upgrade: the same project with no `.opencode/` folder.
- After each case of the main table and the second table, these commands had the same exit code and the same doctor status as in the control project: `bee status`, `bee doctor` for claude and codex, `bee team show`, and `bee dispatch prepare --explain` for claude.

## Main cases

The first number is for 2.136.2 and the second number is for 2.120.0. "Units" are skills, agent files and the plugin.

| Case | Files before | Files removed | What stays, and the reason | Exit | Second apply |
|---|---|---|---|---|---|
| Unchanged and committed | 259 / 257 | 259 / 257 | nothing | 0 | no change |
| Edited skill, plugin and agent file | 259 / 257 | 247 / 245 | 3 units, `not-committed`, and the 2 marks | 0 | no change |
| The same edits, committed | 259 / 257 | 247 / 245 | 3 units, `edited`, and the 2 marks | 0 | no change |
| Install not committed | 259 / 257 | 0 | 82 / 81 units, `not-committed` | 0 | no change |
| `.opencode` ignored by git | 260 / 258 | 0 | 82 / 81 units, `not-committed` | 0 | no change |
| Dirty skill and plugin, staged only | 259 / 257 | 248 / 246 | 2 units, `not-committed`, and the 2 marks | 0 | no change |
| No git | 259 / 257 | 0 | 82 / 81 units, `no-git` | 0 | no change |
| Project in a subfolder of a git repo, with a space in its path | 259 / 257 | 259 / 257 | the `.opencode/` folder of the outer repo has the same bytes | 0 | no change |
| `.opencode/skills` is a link to `.agents/skills` | — | 6 / 6 | 76 / 75 skills, `linked`; the live skills are equal to the control | 0 | no change |
| `.agents/skills` is a link to `.opencode/skills` | — | 0 | 82 / 81 units, `linked`; the live skills are equal to the control | 0 | no change |

The marks are the sidecar `.bee-render.json` and the version stamp.

## Second table: cases on 2.136.2

| Case | Files removed | What stays, and the reason | Exit |
|---|---|---|---|
| `.opencode` is a link to a folder outside the project | 0 | 82 units, `linked`; the 259 files behind the link have the same bytes | 0 |
| One link in `.agents/skills` to a skill in `.opencode/skills` | 249 | that skill, `linked` | 0 |
| One skill in `.opencode/skills` is a link to `.agents/skills` | 249 | that skill, `linked` | 0 |
| Read-only folder, first run | 251 | 6 files of the skill and the 2 marks; the output names each failed file | 1 |
| Read-only folder made writable, second run | 8 | nothing; a third run changes nothing | 0 |
| `retry.fallbackChains` key that only `team.opencode` uses | 259 | `config.json` has the same bytes; a dispatch prints no warning for this key, and prints one for a key that nothing uses | 0 |
| `team.opencode` with models and a `models.opencode` table | 259 | `config.json` has the same bytes; the notice names the key | 0 |
| `team.opencode` in `config.local.json` | 259 | the file has the same bytes; the notice names the key | 0 |
| `herding.agents` entry and `cli` slot with the program `opencode` | 259 | `config.json` has the same bytes; the dispatch gives `opencode run` and the herding agent | 0 |
| User files: `opencode.json` in 2 places, a plugin, a skill, an agent file, a command, a `bee-own-skill` | 257 | each user file; the notice names each one in `.opencode/`; `bee-own-skill` is `edited` | 0 |
| CRLF checkout of LF files | 0 | 82 units, `not-committed` | 0 |
| CRLF files that are committed as CRLF | 259 | nothing | 0 |
| Unreadable file in a skill | 249 | that skill, `edited` | 0 |
| Unreadable folder in a skill | 249 | that skill, `edited` | 0 |
| Missing blob in the git store | 249 | that skill, `no-git` | 0 |
| Lost branch, so `HEAD` does not resolve | 0 | 82 units, `no-git` | 0 |
| FIFO in a skill | 249 | that skill, `not-committed` | 0 |
| Link in `.agents/skills` to nothing | 259 | nothing | 0 |
| Link in `.agents/skills` that points to itself | 0 | 82 units, `linked` | 0 |
| Dirty sidecar only | 258 | the sidecar, `not-committed` | 0 |
| Dirty stamp only | 258 | the stamp, `not-committed` | 0 |
| Sidecar names another runtime, the tag of the stamp exists | 259 | nothing | 0 |
| Sidecar names another runtime, no such tag | 6 | 76 skills, `edited` | 0 |

## More cases

- **Old contents.** The plugin and all agent files with the bytes of v2.4.5, v2.41.0, v2.52.0 and v2.113.0 are removed. This includes `bee-build`, `bee-gather`, `bee-extract` and `bee-review`. With one added line, each of them stays as `edited`.
- **Verify skill.** An unchanged skill and its committed CRLF copy are removed together with the ledger row. An edited skill and its row stay.
- **Edit, then two upgrades.** A skill and a verify skill were edited on 2.120.0 and upgraded with 2.136.2. The upgrade with this branch kept both.
- **Linked git worktree.** The project files are removed. The main worktree keeps its files.
- **Odd content.** A file with a name that is not UTF-8, a file with a Vietnamese name, and a `.git` folder in a skill each keep that skill.
- **Blocked downgrade.** With no force, the project has the same bytes.
- **New install.** It writes no `.opencode/` folder and no `opencode` key.
- **Other runtimes.** The Claude, Codex, Pi and agy files of an upgraded project are equal to those of a new install by this branch. The differences are the project name in `AGENTS.md`, the time in the ledger, a cache file, a log and a `.bak` file. From 2.120.0, `team.json` also has no `agy` table. The old binary 2.136.2 gives the same `team.json`, so this branch did not cause it.

## scripts/install.sh

- The unchanged case and the edited case ran from 2.136.2 and from 2.120.0. `--dry-run` wrote nothing. `--dry-run` and `--yes` each showed the notice. In the edited case, both also showed the `kept` line. The exit code was 0.
- With a terminal, the notice came before the question. The answer `n` changed nothing.
- A second `--yes` run changed only a cache file and the timing log.
- In the unchanged case the session phase was `idle`. The write guard allowed `git add -u -- .opencode`, `git add -A -- .opencode`, `git rm -r --cached .opencode` and `git commit -m ... -- .opencode`. The commit held 259 deleted files. The guard still refused `git add -A` and a write to `src/app.txt`.

## Contract gaps

1. **A forced downgrade needs two runs.** `bee onboard --apply --force-downgrade` applied 15 items, removed 0 files, printed no OpenCode notice and gave `recheck: changes_needed`. The same command a second time removed 259 files. The contract says that a second upgrade changes nothing. The old binary 2.136.2 gives `recheck: up_to_date` on the same project. Cause: `onboard/plan.rs` uses an empty scan when the skill sync is blocked, and the force path in `onboard/apply.rs` restores only the skill items.
2. **An unreadable `.opencode/skills` folder stays with no name.** With mode 000 on that folder, its 253 files stay, no row names them, and the notice says only that 6 files go. With no plugin and no agent file, there is no notice. D4 says that bee names each file that stays, with the reason. Cause: `scan` and `foreign` in `onboard/retired_opencode.rs` drop the read error.
3. **A folder in the place of the plugin or of an agent file stays with no name.** The user file `.opencode/plugins/bee-guard.ts/mine.txt` stays, but no row and no notice names it. Cause: `check` returns `Gone`, and `foreign` counts the path as a bee file.

Smaller points of the same kind:

- When `.opencode` or `.opencode/agent` is a file or is unreadable, the rows name up to 11 bee files as `edited`, although those files do not exist or bee did not see them.
- When a skill stays, the marks also stay, and no row names them.

## Statements that are false

| Where | Statement | What happened |
|---|---|---|
| `delivery.md`, `docs/config-reference.md` | "A second upgrade changes nothing." | False with `--force-downgrade` (gap 1). |
| `delivery.md` | "The check run and the apply run print a notice when the project has bee files in `.opencode/`." | False for a blocked downgrade, for the first forced run, and when only an unreadable `.opencode/skills` stays. |
| `delivery.md`, `docs/config-reference.md`, `release-identity-and-version-parity.md` | Each kept unit or file is named with its reason. | False for gaps 2 and 3. |
| The notice, `delivery.md`, `docs/config-reference.md` | "A file that you restore from git goes again on the next upgrade." | True only while `HEAD` holds the file. After the removal is committed, a file that comes from an older commit stays as `not-committed` until it is committed again. |

## Tests

The new tests cover the cases that had no test: the subfolder, the unreadable file and folder, the missing blob, the FIFO, the live links that do not resolve, the contents of four old releases, the dirty marks, the sidecar of another runtime, the CRLF verify skill, the config bytes, the seed of a new project, the malformed `opencode` table and the parked mark.

D2, D3 and D4 were broken in 24 ways in the source, one at a time. A test went red each time, and the source got its exact bytes back:

| Broken contract | Red tests | First red test |
|---|---|---|
| D4: HEAD bytes not compared | 4 | `a_change_between_the_plan_and_the_apply_keeps_the_unit` |
| D4: no proof of no edit | 5 | `a_change_between_the_plan_and_the_apply_keeps_the_unit` |
| D4: link in the path followed | 1 | `a_link_in_the_path_keeps_the_unit_and_its_target` |
| D4: live skill root not checked | 2 | `a_live_skill_linked_into_the_folder_keeps_that_unit_only` |
| D4: unresolved live link ignored | 1 | `a_live_link_to_nothing_blocks_no_removal_and_a_link_loop_keeps_every_unit` |
| D4: apply does not check again | 1 | `a_change_between_the_plan_and_the_apply_keeps_the_unit` |
| D4: marks go while a skill stays | 7 | `a_change_between_the_plan_and_the_apply_keeps_the_unit` |
| D4: failed git call read as an empty HEAD | 3 | `a_blob_that_git_cannot_read_keeps_its_skill` |
| D4: kept unit not named | 16 | `a_blob_that_git_cannot_read_keeps_its_skill` |
| D4: special file skipped | 1 | `a_pipe_in_a_skill_keeps_the_skill` |
| D4: unreadable file skipped | 1 | `an_unreadable_file_or_folder_keeps_its_skill` |
| D4: git paths from the outer root | 1 | `a_project_in_a_subfolder_leaves_the_folder_of_the_outer_repo` |
| D4: retired agent name lost | 1 | `the_plugin_and_agents_of_each_older_release_go_and_an_edited_one_stays` |
| D4: old plugin checksum lost | 1 | `the_plugin_and_agents_of_each_older_release_go_and_an_edited_one_stays` |
| D4: sidecar of any runtime proves | 1 | `a_sidecar_that_names_another_runtime_proves_no_skill` |
| D4: ledger without LF hashes | 1 | `a_committed_crlf_verify_skill_is_proven_by_its_lf_hashes` |
| D3: key edited by the upgrade | 3 | `an_upgrade_keeps_an_opencode_roster_key_byte_for_byte` |
| D3: key seeded | 3 | `a_new_project_config_names_no_opencode` |
| D3: dispatch fails on the key | 2 | `a_malformed_opencode_table_does_not_stop_a_claude_dispatch` |
| D3: retry key of team.opencode called dead | 1 | `a_chain_key_only_an_extra_runtime_table_uses_is_live` |
| D2: Codex belt unwired | 1 | `every_blocking_rule_and_verdict_shape_reaches_the_helper_claude_codex_and_pi` |
| D2: Claude belt unwired | 2 | `every_advisory_hook_the_pi_belt_does_not_wire_is_a_named_exclusion` |
| D2: Pi belt lets a bad verdict pass | 1 | `every_blocking_rule_and_verdict_shape_reaches_the_helper_claude_codex_and_pi` |
| D2: parity test parked | 1 | `no_parity_test_is_parked` |

The cell's test command runs `belt_parity_contracts` with the name filter `parity`. Before this cell, no test name in that file had this word, so the command ran none of them. The file must run with no filter.

## Not checked

- Windows and macOS, and a real run of `scripts/install.ps1`.
- A real Claude or Codex session with the write guard. The guard got the hook event on its standard input.
- A user that is root, a file system with no executable bit, and a git submodule in `.opencode/`.
- The full test suite.
