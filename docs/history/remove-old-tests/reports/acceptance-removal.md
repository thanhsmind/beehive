# What the removal of the acceptance journeys changes

Written 2026-12-25 for cell rot-7, before the removal (D10). The folder is `.bee/verify/acceptance`, 25 tracked files. This cell did not remove it and did not run its journeys.

**Short answer.** No kept check proves any of the nine cases in full. E01 to E05, P03 and P04 are covered `partly`, and so are E06 and P05. These have no automatic check after the removal:

- `verdict report` and `verdict revoke`;
- the `release` field of a verdict, and an approval of the user that makes a build `eligible`;
- the refusals of `off`, and a merge in `observe`;
- a plan that changes with no approver, a build that changes its own journey, and one case with two different results;
- a skipped case with no failure beside it.

The contract tests use a journey that prints lines which the test wrote. So no kept check judges a build by what a user of that build sees.

## Who uses the folder

Found with `rg --hidden 'verify/acceptance([^-]|$)|run-journeys'` over the tracked files. `.bee/verify/acceptance-web` is another folder and stays.

### Must change

The first two are done. The last two belong to the removal (rot-8).

| File | How it uses the folder | Change |
|---|---|---|
| `.bee/verify/core/run-core` | loaded `lib.sh` of the folder | Done in the commit of this report. The three functions are in `core/lib.sh`. During three runs of `run-core`, a watch on the folder saw no file opened |
| `.bee/verify/core/README-install-and-gates.md`, the K8 paragraph | said that the acceptance journeys use `verdict decide` for five CI states | Done in the same commit. It names the kept checks: F05 (failed) and F14 (cancelled). A missing or waiting run in a verdict has no check |
| `docs/knowledge/areas/workflow-state/verdict-protocol.md`, `anchors` | anchors `run-journeys` and `journeys/cases.py` | Take out both. Else `bee upkeep due` counts the concept as an orphan and `bee knowledge` reports `anchor path missing on disk` |
| the same file, "What the policy does not prove" | says what the journeys prove with a fake `gh` | Say that no automatic check covers the list at the top of this report |

### May change

| File | How it names the folder | Advice |
|---|---|---|
| `.gitignore`, `.claude/skills/acceptance/` and `.agents/skills/acceptance/` | hides the copies that onboard makes of each folder in `.bee/verify` | Keep both lines. Onboard never removes a copy, so an old checkout can still have one, and it would show as an unsaved file |
| `.bee/backlog.jsonl`, the finding "Onboard copies a verify folder with no SKILL.md" | names the folder as an example | No change. The finding is still true for `acceptance-web` and `core` |

### No change: records of finished work

They tell what was done on their date. Their commands work again on a commit that has the folder, or after a revert of the removal.

| File | What stops working |
|---|---|
| `docs/history/behavior-acceptance/acceptance-plan.json` | the plan itself; see the next section |
| `docs/history/behavior-acceptance/plan.md`, `.bee/lanes/behavior-acceptance.json`, `.bee/cells/bac-3`, `-4`, `-5`, `-8`, `-9`, `-11`, `-12` | the stored `verify` commands. A request that cites `rerun:bac-8` for a build after the removal gets a failure |
| `docs/history/behavior-acceptance/reports/e01-e06.md` | the command that repeats the report |
| `docs/history/behavior-acceptance/reports/p01/lock-plans.sh`, `p01-fresh/lock-plans.sh`, `p01-fresh/probe-repair.sh` | all three load `lib.sh`, and use `sample/` as their project |
| `docs/history/behavior-acceptance/reports/p01-fresh/NOTES.md` | nothing; it lists the files that an agent read |
| `docs/history/behavior-acceptance/reports/conversion-table.md` | nothing runs. Its row "acceptance merge door" has the target `journey`, and that journey is E06 and P05, which leave |
| `docs/history/remove-old-tests/CONTEXT.md`, `plan.md`, `.bee/cells/rot-*`, `.bee/wave-ledger.jsonl`, and `.bee/decisions.jsonl` of the main checkout | nothing |

### Looked at, and no use found

- **Product text and code:** `packages/bee-rs`, `skills`, `expertise`, `.bee/expertise`, `README.md` and `docs/*.md` do not name the folder. The word `acceptance` there is the product feature, which stays.
- **Contract tests:** `verdict_protocol.rs` and `verdict_acceptance_contract.rs` read only `tests/fixtures/verdict` and `tests/fixtures/verdict-acceptance`.
- **Config:** the test map in `.bee/config.json` has `.bee/verify/**`, which still matches `core`, `verify-app` and `acceptance-web`.
- **Scripts and CI:** `scripts/` and `.github/` do not name it.

## The stored plan `acceptance-plan.json`

Its only journey is `bash .bee/verify/acceptance/run-journeys --build ...`, its `harness` is the folder, and all nine required criteria rest on it.

- **Where the plan was never locked**, `bee verdict plan lock` refuses it after the removal: exit 2, kind `invalid_plan`, "harness path `.bee/verify/acceptance` does not exist". The kept test `plan_lock_refuses_a_plan_that_cannot_prove_its_criteria` has this case: `("a harness path that does not exist", set("/harness", json!(["journeys", "absent"])))`, with `(2, Some("invalid_plan"))`. The main checkout has no `.bee/verdict-events.jsonl`, so the plan is not locked there.
- **Where it was locked before**, the lock holds a copy of the folder. From reading `overlay` in `verbs/verdict/runner.rs`: `verdict run` writes that copy into its own checkout, so the journeys run and `harness_replaced` lists every file. This was not tried.
- **So a new `verified` for behavior-acceptance needs** a commit that has the folder, an old lock, or a new plan with other journeys. The result in `e01-e06.md` is for commit `a39b297f9` only.
- The mode of this repository is `observe`, so a missing verdict stops no merge.

## What each case proves, and what is left

Files: **contract** is `verdict_acceptance_contract.rs`, **protocol** is `verdict_protocol.rs`, both in `packages/bee-rs/crates/bee/tests`. An `F` name is a fixture that protocol compares through `verdict_protocol_every_fixture_produces_its_expected_result`. **core** is a case in `.bee/verify/core/cases`. Both test files passed on this checkout on 2026-12-25: 13 of 13 and 10 of 10.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->

| Case | What it proves | Kept check that proves the same | What nothing else proves, and the harm for a user |
|---|---|---|---|
| **E01** | A correct build that ran all its journeys and has green CI is `verified`. Each proof opens with the right sha256. The build still waits for the user: release `blocked`, `uat_pending`. The report has its four parts and gives the approval command | **Partly.** contract `enforce_merges_only_a_head_that_has_its_own_verified_verdict`: `expect(&p.decide(), "verified", &[])`. contract `evidence_that_leaves_its_folder_is_never_stored`: the kept path is in the `evidence` folder. F01: `"verification":"verified"`, `"acceptance":{"state":"pending_human"...}`, for a request with no plan | `release` and `uat_pending`; the sha256 of the proof; a green CI beside a journey in one verdict; the whole text of `verdict report`. **Harm:** a build shows as ready for release before the user agreed, or the user gets a report with no result and no next step |
| **E02** | Build B stays `unverified` when the green run or the old event of A is sent for it. The report names A and says that its result does not count. Release stays `blocked` | **Partly.** contract `an_event_id_that_was_used_for_an_old_build_does_not_judge_the_new_one`: `expect(&reused, "unverified", &["superseded_candidate"])`, then `expect(&p.show(), "unverified", &["evidence_missing"])`. F03: `"reasons":["wrong_revision"]`, for a test record. contract `enforce_merges_only...`: the merge of B is refused while only A is verified | A journey run of A cited for B in a new event; the list `refused_results`; the sentence in the report. **Harm:** old green proof confirms a new faulty build, or the user is not told why the build is not confirmed |
| **E03** | The real program gives two results, all other checks are green, and the build is `rejected`. The verdict and the report show the expected and the actual text and how to repeat it | **Partly.** contract `a_run_that_is_sent_again_counts_once`: `expect(..., "rejected", &["case_failed"])`. The journey there prints a line that the test wrote | That a journey which drives an application finds its fault; that a failure wins over green CI; that `expected`, `actual` and `reproduce` reach the user. **Harm:** the user reads "rejected" and cannot see what is wrong or repeat it |
| **E04** | The repaired build C is `verified` only after its own run. The old event of B, sent two times, and a late request for B do not replace C and add no row | **Partly.** contract `an_unstable_case_stays_unverified_until_the_files_of_the_build_change`: the repaired build gives `expect(&p.decide(), "verified", &[])`. contract `an_event_id...`: `(duplicate, stale)` are both true and `assert_eq!(p.stored("verdicts.jsonl"), rows)`. contract `a_run_that_is_sent_again...`: `times_in_history(&second, &run)` is 1. F09: `"show_event_id":"evt-new"`, with no plan | An old event, or a new request that cites B, sent **after** C is verified under a plan. The contract test sends the old event before the new build is judged. **Harm:** a late message turns the verdict of the repaired build back |
| **E05** | A skipped case gives `case_skipped`, and zero cases with exit 0 give `case_not_run`. Both are `unverified`, and the report names the criterion | **Partly, only beside a failure.** contract `a_failure_beside_a_gap_is_rejected_and_lists_both`: `expect(&verdict, "rejected", &["case_failed", "case_not_run"])`, `assert_ne!(outcome(&verdict, "AC-02"), "pass")`, and `&["case_failed", "case_skipped"]` | A gap with **no** failure beside it. In the kept test the failure alone already stops `verified`. A skip that counts as a pass, but still gives its reason, stays green there. **Harm:** bee confirms a build whose important case never ran. This is the most serious gap |
| **E06** | In `observe` the merge lands, with one audit row and the line "would block". In `off` the new verbs refuse with `acceptance_off` and write nothing, the old check and the test door work, and old verdicts still open | **Partly, the old policy only.** Protocol runs with no mode set, which is `off`: F01 is `verified`, F05 is `rejected` with `ci_failed`. core `K2-merge` also has no mode: `stopped(case, root, tree, "no test record", "WORKTREE_MERGE_FULL_SUITE_MISSING")`, and a green record lands | A merge in `observe`; the refusals of `off`; a stored verdict and its report after the switch. The unit tests of `acceptance_door.rs` leave too (D1). **Harm:** `observe` stops the merges of a team that only wanted to watch, or the off switch does not turn the policy off. This repository runs in `observe` |
| **P03**, own proof | A submit alone, a self-reported proof, and a self-reported name on a real run stay `unverified` | **Partly.** protocol `verdict_protocol_x2_a_claimed_pass_from_a_self_reported_executor_stays_unverified`: `verdict["verification"], "unverified"` and the reason `self_reported`. contract `a_real_run_from_an_unregistered_executor_is_unverified`: `&["untrusted_executor"]` for four other names | A verdict after a submit alone, and the name `self-reported` on a real run. **Harm:** small, the kept checks are close |
| **P03**, changed criteria | A change with no approver is refused. After a change the old run does not count, and the build waits until the user approves the context gate | **Partly.** contract `the_right_build_with_another_criteria_revision_is_unverified`: `assert_eq!(locked["criteria_revision"], 2)` and `&["wrong_criteria_revision"]` | `plan_change_needs_approval` and `criteria_change_unconfirmed`. **Harm:** a worker makes the criteria easier after the code is written, and the user is not asked |
| **P03**, CI | Failed CI is `rejected`. Cancelled and missing CI are `unverified`. CI that turns green later gives a new event and `verified` | **Partly.** F05: `"rejected"`, `["ci_failed"]`. F14: `"unverified"`, `["ci_cancelled"]`. core `K8-ci-states` has a missing, a waiting and a wrong-commit run, but for `bee ci check` and the merge door, not for a verdict | `ci_missing` in a verdict, and a second decision after CI turned green. **Harm:** a build with no CI run is confirmed, or a good build stays blocked |
| **P03**, approval | An automatic approval is refused, and one typed in a request does not count. Only the gate of the user makes the build `accepted` and `eligible` | **Partly.** core `K6-gates`: `case.check(f"{who} is refused", ...)` for an agent at four levels, and "the user can give the user acceptance". F11: a declined approval stays `"declined"` | A typed approval in a request, and the way from the gate to `accepted` and `eligible`. **Harm:** a worker writes the approval of the user into a file, and the build counts as accepted |
| **P03**, journeys | A build that changes its own journey is judged by the locked one. Two different lines for one case give `conflicting_results` | **No.** The test for the lock covers paths that leave the project, not a changed journey | Both. **Harm:** a build brings a journey that always says "pass", and bee confirms it |
| **P04** | The four known defects show on the old program and not on the new one. H1: a file with no build. H2: a replay of B hides C. H3: criteria change with no reason. H4: a command with zero cases | **Partly.** H1: contract `plan_lock_refuses...` has `("a file as proof of code", ...)`, exit 2. H2: contract `an_event_id...`, see E04. H3: none. H4: contract `a_failure_beside_a_gap...`, see E05 | The reason `wrong_evidence_kind` in a request; H3; that the old lock verb refuses a planned request; the comparison with the old program. `e01-e06.md` keeps that comparison as a dated result. **Harm:** a defect that was repaired comes back, H3 with no sign |
| **P05** | `enforce` refuses an unverified merge. After a wrong verdict the mode goes to `off`, the verdict is withdrawn, the old flow merges, and no record is lost. The wrong verdict does not come back when the mode is on again | **Partly, the refusal only.** contract `enforce_merges_only...`, in `refused_merge`: `text.contains("WORKTREE_MERGE_ACCEPTANCE")` and main has not moved | `verdict revoke` and the whole way back. The alarm is a rule of the script, not of bee, so its loss takes no product check away. **Harm:** a wrong `verified` cannot be withdrawn, or it comes back later. The user needs this on a bad day, and no check runs it before |

<!-- /bee:not-a-deferral -->

## Cheapest way to close the serious gaps

A proposal for the owner. Nothing here is done. Each point fits the contract test file, which has a small project and no build of its own:

1. A skip alone, and zero cases with exit 0, are `unverified` (E05).
2. A plan change with no approver is refused, and a build that changes its journey gets the locked one (P03).
3. `off` refuses the new verbs, `observe` lets a merge land, and `revoke` holds after the mode is on again (E06, P05).
4. An approval typed in a request is not `accepted`; the gate of the user is (P03).

## How this was checked

- The nine cases were read in `journeys/cases.py` and `journeys/expected.json`. The quotes come from the two test files, their fixtures and the core cases.
- For each reason and field named as not proved, a search over both test files and both fixture folders found nothing: `release`, `revoke`, `report`, `conflicting_results`, `harness_replaced`, `plan_change_needs_approval`, `criteria_change_unconfirmed`, `uat_pending`, `wrong_evidence_kind`, `acceptance_off`, `ci_missing`, `accepted`, `sha256`.
- No fault was seeded for this report. "Stays green" in the row E05 comes from reading the assertion.
- The inline unit tests of `verbs/verdict` and `acceptance_door.rs` cover some of these points today. D1 removes them, so they are not counted as kept.
