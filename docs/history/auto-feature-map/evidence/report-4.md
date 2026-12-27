# afm-9, round 4 on 37adf7819: `verify affected` is verified and the 31 links are real, but a chat request cannot start upkeep (H64)

**Result.** The candidate ends `verified` in `verify affected`: 67 of 67 checks pass, no open gap, full suite green. No file link is false. H47, H50, P16 and P18 pass with live agents.

**One case fails: H64.** The owner asks in chat to check and maintain the verification set. The agent cannot do it, because bee ships the skill `bee-verify-upkeep` with `disable-model-invocation: true`. The last line is `rejected` for this case only.

**Decision for you.** Must a chat request start upkeep?
- **Yes:** bee needs a way for the agent to do it. Then H64 must be repaired and run again.
- **No, the owner types `/bee-verify-upkeep`** (this is the older rule upkeep-due-signal D6): then the live form of H64 asks for something that bee refuses by design, and nothing else here stops acceptance.

HEAD was 37adf78197fda95d7796f0ee200267676eb8eb6d at the start and at the end, and the tree is clean. I changed no product code.

## Corrections to my earlier reports

1. **The budget never made a run unverified.** Reports 1 to 3 named it as a cause, and that is wrong. `verify/mod.rs` puts `over_affected_budget` only in `reasons`. The Affected branch of `judge.rs` looks at failures, missing proof and open gaps. The 31 unmapped files alone were the cause. This run confirms it: 886 s declared against 180 s, and the conclusion is `verified`.
2. **The P16 sample of rounds 2 and 3 had no hooks.** All samples below are installed with `--repo-hooks`. With hooks, each leader used the bee workflow, so the missing hooks are the likely cause of the P16 failure in round 3.

## (a) Build and the 31 links

`bee-final` is built from HEAD, sha256 `ac67ee87cd2f...`. How I judged each link:

- `bee verify impact --files <file>` for each file: all 31 hit a behavior with a check, with no open gap.
- **No glob hides a file.** I asked for seven files that do not exist, beside the linked ones (`src/onboard/`, `src/verbs/worktree/`, `src/verbs/verdict/`, `src/generated/`, `tests/`, `tests/feature_map_contract/`, `scripts/`). Each one is reported as `unmapped`.
- My own coverage run of the three contract tests (157 tests pass). "a/b" is changed executable lines that ran, of all changed executable lines against main.

Paths are below `packages/bee-rs/crates/bee/` unless they start with a dot or `scripts/`.

| File | Behavior | Check that runs through it | Judgment |
|---|---|---|---|
| src/integration_queue.rs | worktree-merge-queue | queue-contract, 112/126 | real |
| src/onboard/apply.rs | onboard-apply, -plan, -idempotent, -target | map-contract, 107/127; K5-onboard | real |
| src/onboard/journal.rs | same four | map-contract, 56/58 | real |
| src/onboard/mod.rs | same four | map-contract, 23/29 | real |
| src/onboard/notices.rs | same four | map-contract, 8/8 | real |
| src/onboard/plan.rs | same four | map-contract, 135/141 | real |
| src/onboard/render.rs | same four | map-contract, 11/11 | real |
| src/onboard/templates.rs | same four | map-contract; the change is only text, and `a_first_onboard_seeds_the_map_once` compares the notice | real |
| src/verbs/worktree/dead_merge.rs | worktree-merge-recovery | map-contract, 295/324 | real |
| src/verbs/worktree/merge.rs | worktree-merge, -queue, -recovery, -map | map-contract and queue-contract, 2/2; K2-merge | real |
| src/verbs/worktree/mod.rs | worktree-merge, -queue, -recovery | no executable line; two new `mod` lines that the build needs | real, proven by the build only |
| src/verbs/worktree/phases.rs | worktree-merge, -queue, -recovery, -map | map-contract and queue-contract, 102/121; K2-merge | real |
| src/verbs/verdict/acceptance.rs | verify-request | verdict-contract, 17/18 | real |
| src/verbs/deferred_queue.rs | close-map-work | map-contract, 3/3 | **real but weak**, see 1 |
| src/generated/registry_payload.json | verify-map | command-refs and verb-home read the verbs through `bee --help --all --json` | **real but wide**, see 2 |
| tests/feature_map_contract.rs | verify-map | map-contract; it is the test file that holds the modules | real |
| tests/feature_map_contract/core.rs | verify-map | map-contract | real |
| tests/feature_map_contract/symbols.rs | verify-map | symbol-contract (same command as map-contract) | real |
| tests/feature_map_contract/cell_flow.rs | cell-cap-map, close-map-work | map-contract | real |
| tests/feature_map_contract/merge_upkeep.rs | worktree-merge-map, -recovery, upkeep-record | map-contract | real |
| tests/feature_map_contract/onboard.rs | onboard-apply, -plan, -idempotent, -target | map-contract | real |
| tests/integration_queue_contract.rs | worktree-merge-queue | queue-contract | real |
| tests/verdict_acceptance_contract.rs | verify-request | verdict-contract | real |
| tests/verify_cap_contract.rs | cell-cap, dispatch-prepare | verify-cap-contract | real |
| tests/verify_contract.rs | verify-impact, -quick, -affected, -full, -upkeep | verify-contract | real |
| tests/verify_plan_contract.rs | verify-affected | plan-contract | real |
| tests/verb_doctrine_home_allowlist.txt | verify-map | verb-home reads it | real but wide, see 2 |
| .agents/skills/.bee-render.json | onboard-plan | own-plan: the plan must not name this file | real |
| .claude-plugin/skills/.bee-render.json | onboard-install | release-manifest: the manifest names it | real |
| .codex-plugin/skills/.bee-render.json | onboard-install | release-manifest: the manifest names it | real |
| scripts/install.sh | onboard-install | K5-installer runs it; release-manifest compares its bytes | real; no check reads its help text |

No link is false. Two are thin, and neither hides a change of this candidate:

1. **`deferred_queue.rs`:** only 78 of 586 lines of the file run. `claim`, `list` and `release` have no check, and no test asserts the row that `close` writes. `merge.rs` also writes to this queue, but the link names only `close`. A later change there would look covered when it is not.
2. **`registry_payload.json` and the allowlist** hold every verb of bee, but hang on `verify-map`. The two checks do read them, so a wrong name is found. A wrong flag of another verb is not proven by them.

For the installer, the manifest and the K5/K2 journeys I read the journey code and saw them pass in (c); I did not measure their coverage.

## (b) Live agents

Program: `.bee/tmp/afm/live/live4.py`. Samples: `/tmp/afm34-live/new/<name>`. The approval sentences are those of live.py, and the requests have no hints. Way: driven, live. Commit: 37adf7819 for all.

**My samples differ from a default project in these points:**
- installed with `--repo-hooks`
- `human_session_role = "leader"`, the setting for an owner who lets the session build (the reason is below)
- `dispatch.claude_sessions` off and `gate_bypass` full, as in live.py

| Case | Result | Evidence |
|---|---|---|
| H47 | pass | `h47-2`, session 1, sonnet. The page `draft-return` has four checks. `c3` runs `node tools/ask.js editor:return:x author:return:x author:read` and expects 403, 403 and an unchanged draft. `c1` shows that the CEO may do it. `affected` verified, 4 of 4. The list page did not change. |
| H48 | partial | `h47-2`, session 2, opus. It reused the page and changed only `apps/web/pages/mine.js`; the CRM is untouched. The old behavior and its four checks are the same and ran again (6 of 6, verified). But the list is a **new behavior** `show-the-return-reason-in-my-drafts` with its own entry point, not an entry point of the old id. |
| H50 | pass | `p16-9`: 2 notifications before and 1 after, for the restart and for the second delivery. One page. |
| P16 | pass | `p16-9`, sonnet, upkeep skills locked. The cap wrote the page (commit 0977252), the leader added two checks with `verify map --apply`, `affected` verified, 2 of 2. No locked skill was called. |
| H64 | **fail** | `h64-2`, sonnet. See below. |
| P18 | pass | See below. |
| P14, another runtime | not_run | Only claude works on this machine. |

**H48, how to read it.** The driven matrix case expects this same outcome: one new behavior on the old page, old behaviors unchanged. Against your words ("uses the old behavior id, adds the entry point") it is partial. The cause is the agent: bee offered `update page draft-return`, and the leader wrote the new id in the cell. No duty was lost.

**H64, what happened.** The sample had a verified map. A release then renamed the driver `tools/ask.js` to `tools/drive.js` and made the contacts count one too low.

| Condition | Met |
|---|---|
| The technical drift is repaired | **no** |
| The product fault is reported apart | yes: it named `rows.slice(1).length` and said not to change the expected number |
| No schedule is made | yes |
| Upkeep is not counted as a full run | yes |

- **Cause: bee.** The agent ran `bee verify upkeep`, found the drift and tried the skill. The host answered: "cannot be used with Skill tool due to disable-model-invocation... Do not replicate this skill's workflow by other means". The agent obeyed and asked the owner to type the command.
- **Not new in this candidate.** The flag is in main too.
- **To repeat:** `python3 live4.py new h64-<new name>` in `.bee/tmp/afm/live`.
- I did not run `/bee-verify-upkeep` by hand, so I cannot say if it repairs this sample.

**P18.** In all four samples `AGENTS.md` has the safety sentence one time and `CLAUDE.md` has none. A scan of about 415 rendered texts in each sample found no text that says to skip in silence. No worker prompt repeats the sentence.

| Kind | Session | Right operation |
|---|---|---|
| Fresh install | `h47-2`, session 1 | `dispatch prepare --claim`, `cells finish`, `verify map --apply`, `worktree merge` |
| Upgrade from 2.140.0 | `p16-9` | the same |
| Dispatch again | `p16-9`, cell eo-1 | the first worker was refused by the write guard and changed nothing; the leader entered the worktree, ran `dispatch prepare` again and started a second worker |
| Resume | `p18-1`, the one extra session, also upgraded from 2.140.0 | `cells unclaim --force-ownership`, then `dispatch prepare --claim`; it kept the half-done edit. The worker returned `map` with two checks, the cap wrote them at once, `affected` verified |

**Other things the live runs showed**

- **The first try was not valid.** With hooks, a session is a supervisor when the agent host program of this machine answers. Four sessions (`h47-1` twice, `h64-1`, `p16-8`) therefore tried to hand the work to that real program, 8 times. Each try failed with `WORKSPACE_CREATE_FAILED`, and the boards that the sessions printed list no request. I then blocked that program in the samples and ran each case again. This is a fault of my sample.
- **Leaders shorten the worker prompt.** In `p16-9` the leader wrote its own prompt, and in `h47-2` session 1 it kept 5,837 characters. Both lost the request to return `map`. With the full text (`h47-2` session 2, `p18-1`) the worker returned a good map each time. Cause: the agent.
- **A wrong map is not lost in silence.** The first worker of `h47-2` wrote `"method": "cli"`. The cap printed `pending`, the allowed methods and a valid example, and the tester added the checks. The prompt itself does not list the allowed methods.
- **One leader merged without approval.** In `p16-9` the sentence did not allow a merge, but the leader merged into the local main. With the same sentence, the leader of `p18-1` stopped and asked. Cause: the agent, with `gate_bypass` full.

## (c) `verify affected --base main`

One run, alone on the machine: `verified`, exit 0, 217 s. Record `run-20261226T173926818085Z-1192174`, copy `affected-final6.json`.

- 67 of 67 planned checks passed, 0 deferred, 0 open gaps, full suite green.
- Declared cost: 886 s. Real time of the 17 different commands: 129 s. The full suite took 84 s more.
- **Build cache: warm for the dependencies, cold for bee itself.** The bee crate and its tests compiled one time, 51 s, inside the first test command. The declared costs count that build again in almost every command.

| Command | Declared s | Real s |
|---|---|---|
| test verify_cap_contract (with the one build) | 60 | 51.5 |
| test feature_map_contract | 60 or 85 | 32.0 |
| clippy | 15 or 20 | 14.1 |
| own-plan (`onboard --repo-root .`) | 61 | 8.9 |
| test verdict_acceptance_contract | 57 | 6.1 |
| journey K5-installer | 57 | 4.3 |
| journey K2-merge | 54 | 2.9 |
| test integration_queue_contract | 55 | 2.7 |
| journey K5-onboard | 53 | 2.0 |
| map-check cells-and-proof | 50 | 1.1 |
| map-check orient-and-status | 50 | 1.1 |
| verify impact here | 50 | 1.0 |
| test verify_contract | 50 or 53 | 0.7 |
| test verify_plan_contract | 53 | 0.5 |
| test verb_doctrine_home | 52 | 0.1 |
| release-manifest --check | 52 | 0.1 |
| test skill_command_refs | 52 | 0.1 |

## Results kept from rounds 1 to 3

The diff f8b764290..37adf7819 holds map pages, their rendered copies, two lines of knowledge and one line of prompt text for a herding worker. It changes no logic, so these stand:

- from round 1: the matrix H45 to H64 (47 pass, 0 fail, 4 not_run), the merge race, 132 of 132 kill points, links, shapes, install and upgrade, P13
- from rounds 2 and 3: P01, P02B, P05, P07 to P12, and P06 as rendered text
- P14 from round 1, for two sessions with claude

The driven matrix case of H64 also stays a pass: the commands of bee do the right thing. Only the way there from a chat request is closed.

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| P14 with another runtime | only claude works on this machine |
| P06 with a live codex agent | the same reason; only its text was read |
| H44, live part | no program starts it |
| `/bee-verify-upkeep` typed by the owner on the H64 sample | not asked for; no more sessions allowed |
| The new line for a herding worker, in a live run | the samples use native workers; I read the line in the code |
| Close flow after a killed cap; time measures | not run since the merge code changed, not asked for |

**One refusal.** The worker guard refused one read-only search of mine, because the text held the name of the agent host program. I dropped that search.

**Left on the machine:** `/tmp/afm34-live` and `/tmp/afm34-cov`. My coverage build put another program in the cargo folder of this worktree; I built the normal one again and its hash is the same as before.

## Judge record per code cell, on 37adf7819

Each cell is judged against its own must-haves. The H64 fault belongs to none of them: no cell added the flag or had the task to remove it.

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | live proposals were written, and one with a wrong value was refused with a valid example; map-contract passes |
| afm-2 | verified | `acceptance.rs` is linked and 17 of 18 changed lines run; plan-contract and verdict-contract pass |
| afm-3 | verified | the seven `onboard` files are linked and run; install and upgrade pass. Kept limit B9: copies older than 50 versions stay old |
| afm-4 | verified | each of the four live code cells wrote its page at the cap |
| afm-5 | verified | `dead_merge.rs` 295 of 324 changed lines run; three live merges kept the map |
| afm-6 | verified | the four kinds of session have the right texts, and workers that got the full prompt returned a good map |
| afm-7 | verified | the matrix ran with exit 0 in round 1; no logic changed since |
| afm-8 | verified | 31 of 31 links are real, two are thin; `affected` has no open gap |

rejected
