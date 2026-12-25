# Remove the old tests: what you decide before the merge

Date: 2026-12-25. Decisions 3c8f8828 and c716efa4. The merge into main waits for your word (D8). This branch lands only after `wt/behavior-acceptance`.

## What a green CI run means now

A green run on Linux means these things and no more:

- The program builds, and clippy gives no warning.
- The repository rules hold. They check text and structure, the command spellings, the hook manifests and the release manifest.
- The two verdict contract files pass.
- The 14 cases of the core journeys pass. Each case drives the real program.
- No code file has more comment lines than its baseline.

A green run does not mean that the rest of bee works. A fault in herding, fleet, session context, records, reports, status or most commands can stay green.

On Windows, CI runs only 7 cases: `K1-outward-push`, `K1-role-guards`, `K3-worktree-removal`, `K5-onboard`, `K6-gates`, `K7-test-records` and `K9-secrets`. It runs no merge case, no claim case and no write guard case. No CI job tests macOS.

No CI run of this branch exists. No person or job ran this branch on Windows or macOS.

Before the removal, `cargo test` listed 7,729 tests. After it, 125 remain: 124 run and 1 is ignored.

## Behaviors with no automatic check

One line for each thing that can go wrong with no red check. A line says that the program does it today only where it says so. "Old" means that no test caught it before the removal either.

### Files or data can be lost

- Bash can delete the bee store, the git history or all unsaved work when no other worker is live. Old, and the program does this today.
- `worktree prune` can remove the worktree of a session that was quiet for a short time. Old.
- A pause note does not keep its worktree. Old, and the program does this today.
- An upgrade can delete your own hook that calls another bee command. Old.
- Worktree and workspace records can stop matching the disk.
- A nested checkout in the tree can go unseen.
- Holds across worktrees can fail.
- A merge with submodules, links, a companion repository or a second merge at the same time can go wrong.
- A large command output can be lost. Nothing checks the spill file.
- A claim across two machines, or a power loss during a write, can damage a store.
- A superseded decision can read back wrong.
- A session handoff can lose the next action.

### A secret can leak

- Bash can read a secret file, for example with `cat .env`. Old, and the program does this today.
- An agent can write a secret file. Old, and the program does this today.
- A secret file with capital letters in its name can be read. Old.
- The backlog and the mailbox store a secret as typed. Old, and the program does this today.
- The error log keeps a password that comes after a space. Old, and the program does this today.
- A verdict journey log keeps a password that comes after a space. Old.
- A path such as `src/../../other` reads another project. Old.
- The list of other projects that a session can read, and the supervisor grant, can grow too wide.

### Bad work can land

- A merge can land without the work of a finished cell whose commit is lost. Old.
- A merge can land the work of another branch. Old.
- A merge can land while a cell waits for your answer. Old.
- A change of a config or dependency file after the green test run can land untested. Old.
- Your approval of an old build can count for a newer build. Old.
- A journey that breaks after its first pass can still count as passed. Old.
- A link in the project can make an outside file count as proof. Old.
- A cell can close on the commit of another cell. Old.
- A claim can end early, and a second worker takes the cell. Old.
- A command inside `/bin/sh -c` can pass the write guard. Old.
- An agent can open the gate by itself while `gate_bypass` is off. Old, and the program does this today.
- A build can show as ready for release before you agree.
- A worker can change the criteria with no approver, or a build can change its own journey.
- A wrong `verified` cannot be withdrawn, or it can come back. Nothing checks `verdict revoke`.
- A verdict can accept a build with no CI run, or with a CI run that still waits.
- A merge can pass the doors for the leader check, the advisor nudge or missing proof.
- The waiver of the test-record door can accept too much.
- A feature can close with work that a door other than the tests door must stop.
- A dispatched worker can get a wrong or partial brief.
- A deep check with a serious fault can lose it. Nothing checks `deep-verify check`.
- A run of pytest, go, node or jest tests can be counted wrong.

### Other harm

- A herding worker can fail to start, lose its result, or pass the worker limit.
- The herdr and tmux backends can fail.
- A session can start with wrong or missing instructions, or close with duties left open.
- A compaction can lose the intent of the session.
- The status line can fail.
- Knowledge search, context, promote and the capture queue can give wrong results.
- Reports, scores, bench and eval figures can be wrong.
- `status`, `lead`, `upkeep`, triggers and the nightly drive can show a wrong state.
- A command can fail to parse, refuse with a wrong code, or read the wrong config layer.
- A red scheduled or release CI run can file no bug, so nobody learns of it.
- A release can publish wrong or incomplete files.
- `verdict report` can give wrong text.
- With acceptance `observe`, a merge can stop. With `off`, the policy can stay on. This repository runs `observe`.
<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->
- Review findings, the deferred queue and feedback records can be lost.
<!-- /bee:not-a-deferral -->
- A live Pi, agy, Paseo or GitHub can behave differently from the fakes. The live Paseo check is gone.
- A Pi worker can start agents, because nothing checks the Pi worker guard.
- `doctor` can miss an installed program that is older than its source.
- 26 critical lessons of the knowledge base have no guard now. See `docs/history/verify-results/reports/vr-6-review.md`.

## Rules that became weaker with the removal

- 26 critical lessons lost their test and now say `unguarded`.
- Three critical lessons quoted a line of a removed test file. They now quote their own text, so nothing checks that the program still prints that line.
- The hook manifests are only compared with the catalog. Nothing checks any more that each hook fails open with a message, or that no hook starts `node`.
- A change of documents alone ran no test in `bee test --affected` after the removal. This was found and it is repaired: `test_impact` in `.bee/config.json` has a rule for the document paths, so the commands under `always` run for them.
- `bee test --affected` runs every remaining target for any change of the program. Before, it picked a part.
- The comment baseline allows many more comment lines than the code has now. See the last section.

## Cover by group

The groups come from `docs/history/behavior-acceptance/reports/conversion-table.md`. `yes` means that the kept checks hold the behavior of the group. `partly` means that they hold a part.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->

| Group | Cover | The check that gives it | No longer checked, and the harm for a user |
|---|---|---|---|
| acceptance decision contract | partly | `verdict_acceptance_contract.rs` | Release and `eligible`, a plan change with no approver, a changed journey, two results for one case, an approval typed in a request, missing CI, a second decision after CI turns green, and an old event after the repair. A build can count as accepted when it is not. Old gaps A1, A2. |
| acceptance merge door | partly | contract case `enforce_merges_only_a_head_that_has_its_own_verified_verdict` | A merge in `observe`, the refusals of `off`, and `verdict revoke`. The mode switch can fail to do what you set. |
| verdict protocol | partly | `verdict_protocol.rs`, fixtures F01 to F15 and X cases | Nothing that the old tests held. Old gap V1: with this fault in the program, CI stays green and a late result is not marked late. A missing or waiting CI run in a verdict has no check. |
| verdict internals | partly | the two contract files | The unit tests of the decision table, evidence, request and store are gone. `verdict report` and `verdict revoke` have no check. A wrong verdict can pass in a combination that no fixture has. Old gaps V2, V3. |
| merge landing and lifecycle doors | partly | `K2-merge` | Staging, the merge queue, the capped-commit rule, the bookkeeping commit, link refusals of a new worktree, and the other doors. A merge can lose files or land unfinished work. Old gaps M1, M3, M4. |
| merge test-record door | partly | `K2-merge`, `K7-test-records` | The full-suite waiver and the rarer refusals. Untested code can land. Old gap F2. |
| merge CI decision | yes | `K8-ci-states` | The `--runs-file` input, and the rule that a release waits for no CI. GitHub is a fake, as before. |
| worktree records and pruning | partly | `K3-worktree-removal` | The checks of the workspace records and the worktree registry, and nested checkouts. Records can be wrong. Old gap W1. |
| CI failure reporting | no automatic check | none | The bug that a red run files. You may not learn that a nightly or release run failed. |
| cells, proof and reservations | partly | `K4-claims-and-caps`, `K6-gates` | Archive, sweep, the judge door, claim age and the rarer cell commands. Work can be done twice or closed without proof. Old gaps P1, P2. |
| gates, lanes, state and UAT | partly | `K6-gates`, `K2-merge` | Handoff, session release, route targets, waiting marks and plan conflict rows. A session can lose its place or act on the wrong feature. |
| planning, dispatch and feature close | partly | `K4-claims-and-caps` (tests door), `K1-role-guards` (agent with no tier) | The worker brief, prompts, intent, discovery, work commands and the other close doors. A worker can get wrong orders, and unfinished work can close. |
| declared tests and deep verify | partly | `K7-test-records` | `deep-verify check`, the test counts of pytest, go, node and jest, and the build folder of each checkout. A green record can be wrong. |
| herding workers | no automatic check | none | All of it. Workers can fail to start, lose results or run too many. |
| fleet backends | partly | `manifest_boundary.rs` only | herdr, tmux and waves. Panes can fail. Only the rule that fleet does not depend on bee is checked. |
| write and worker guards | partly | `K1-write-guard`, `K1-outward-push`, `K1-role-guards`, `K1-pi-and-agy` | Many command forms, the read size guard, the stage tool table, the allow list for other projects and the supervisor grant. A forbidden read or write can pass. Old gaps S1, S3, S5. |
| session hooks and injected context | partly | `K9-secrets` (secrets in the prompt record and the error log) | Session start context, role, close refusals, compaction and the status line. A session can work with wrong instructions. |
| other runtime belts | partly | `K1-pi-and-agy` | Pi session life, intent, messages, heartbeat and worker guard, and the live Paseo check. A Pi worker can lose its orders or start agents. |
| install, onboard and release | partly | `K5-onboard`, `K5-first-onboard`, `K5-installer`, `repository_text_rules.rs` | Doctor, version checks, the publish of release files, `install.ps1` behavior, design packs and skillstation. An upgrade or release can break. Old gaps O2, O4. |
| knowledge base | partly | `knowledge_ratchet.rs`, `pointer_integrity.rs`, `specs_fence.rs`, `K9-secrets` | Search, context, promote and the capture queue. Only the files of this repository and secret refusal are checked. |
| decisions, backlog, mailbox and reviews | partly | `K9-secrets`, `K4-claims-and-caps` | Supersede, review commands, the deferred queue and most reads. Records can be lost or wrong. |
| reports, scores and evals | partly | `critical_signatures.rs` (one `report errors` count) | All other figures. You can decide from wrong numbers. |
| status, leader and upkeep | partly | `K6-gates` reads the gates of `status` | `lead`, `upkeep`, triggers, the nightly drive and the rest of `status`. You can see a wrong state. |
| instruction and doctrine laws | partly | the static rules of D4 | The three critical regression files and the principle load tests. The end-phase guard, the no-fail-fast rule of CI and a principle load can break with no red. |
| CLI surface and config | partly | `repository_text_rules.rs`, and the cases that call commands | Parsing, refusal codes, config layer order, the audit log and help. A command or setting can behave wrong. |
| shared primitives | partly | `K4-claims-and-caps`, `K3-worktree-removal` | Output spill, path identity, shell choice and linked roots, on Windows and macOS above all. Data can be lost on one system. |

<!-- /bee:not-a-deferral -->

The acceptance journeys left the repository in their own commit. `reports/acceptance-removal.md` lists what they proved. One point of that report is old now: a skipped case, or a case that did not run, with no failure beside it, has a check since commit `3e19b15da` (`a_gap_with_no_failure_beside_it_is_unverified`).

## Faults: what was measured

I take these from `reports/faults-before.md`. 41 faults went into the 16 high groups. No fault went into the 10 other groups, so their loss is not measured. The acceptance journeys were not measured on faults. A green row says that one change is not seen; it does not say that a module has no check.

- List 1 has 16 faults that only an old test caught. 15 of them have a check now (M2, M5, P3, X1, S4, B3, Q1, Q2, Q3, O1, O3, G1, G3, G4, T2). The check of each one turned red on its fault, in the work that added it and again after the removal, by a worker who wrote none of the checks. B2 has no check and does no harm today.
- List 2 has 18 old gaps. No test caught them before, and none catches them now. After the removal all 18, and B2, went into one program: clippy and the full `cargo test` stayed green.

| Old gap | What the fault does |
|---|---|
| A1 | An approval of an older build counts for a newer build. |
| A2 | A journey that breaks after its first pass still counts as passed. |
| V1 | A late result is not marked late. |
| V2 | A link in the project makes an outside file count as evidence. |
| V3 | A password after a space stays readable in the stored journey log. |
| M1 | A merge lands without the work of a finished cell whose commit is lost. |
| M3 | A worktree on the branch of another feature lands that work. |
| M4 | A merge lands while one cell waits for your answer. |
| F2 | A config or dependency change after the green run lands untested. |
| W1 | A worktree is removed under a session that was quiet for about 22 seconds. |
| P1 | A claim ends after about 4 seconds, and another worker releases it. |
| P2 | One cell closes on the commit of another cell. |
| S1 | A secret file with capital letters can be read. |
| S3 | A command inside `/bin/sh -c` passes the write guard. |
| S5 | A path through `src/../../other` reaches another project. |
| O2 | An upgrade deletes your hook that calls another bee command. |
| O4 | The install stops when the published program cannot run, and does not build from source. |
| G2 | No harm: an earlier check refuses the same cell. |

## What the core journeys do not cover

From the two core READMEs. No case ran on Windows or macOS. The shared project has one skill and no expertise files, so no case of K1 to K4 sees a full install.

| Case | Not covered |
|---|---|
| `K1-write-guard` | A Bash command that sets the variable for the global config folder, and the gaps below |
| `K1-outward-push` | A real push and a real GitHub |
| `K1-role-guards` | The real package service and Paseo |
| `K1-pi-and-agy` | A live Pi or agy agent |
| `K2-merge` | Submodules, links, companion repositories, two merges at once |
| `K3-worktree-removal` | `WORKTREE_MERGE_CLEANUP_DIRTY`, which no command can reach, and a session that stopped long ago |
| `K4-claims-and-caps` | More than one machine, power loss during a write, a claim that is too old |
| `K5-onboard`, `K5-first-onboard` | `--skillstation`, design packs, global skills, plugin-first, a real release |
| `K5-installer` | `install.ps1` and a real download |
| `K6-gates` | An agent that says it is you |
| `K7-test-records` | `deep-verify check`, a deep check with a serious fault, test counts of pytest, go, node and jest |
| `K8-ci-states` | GitHub itself |
| `K9-secrets` | Journey logs of `verdict run`, worker notes, and the gaps below |

## Gaps of the present program

No case turns red for these, because the program behaves this way today.

1. Bash can read a secret file (`cat .env`, `source .env`, `rg x .env`).
2. Bash can delete the store, the history or unsaved work (`rm -rf .bee`, `git clean -fdx`, `git reset --hard`) when no other worker is live.
3. An agent can write a secret file.
4. The guard refuses `.env.example`, which holds no secret.
5. A refused merge can still commit the bee store files to main.
6. `worktree merge --cleanup` never gives `WORKTREE_MERGE_CLEANUP_DIRTY` for unsaved work.
7. A pause note does not keep its worktree.
8. The backlog and the mailbox store a secret as typed.
9. The error log hides a secret only when it is one word.
10. An agent can open the gate by itself while `gate_bypass` is off.

One more, seen with no fault in the program: when the commit of a finished cell is lost and main did not change that file, `worktree merge` lands with only a warning. The work of that cell is then not in main.

## Does the program act the same?

The removal commit took out test code, three constants that only tests used and one test-only branch. The old and the new program gave the same output in 52 compared runs: 31 read-only commands and 21 hook events. A second worker, who wrote none of this, compared 84 other commands and 39 other hook events and found no difference. That worker also compared the product source of both commits word by word, for every system, with another tool: nothing else is missing.

## How to bring the old tests back

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->
The removal is one commit, `1352cf61a` (D9). Three later commits change files that say or check that the tests are gone, so they go first:
<!-- /bee:not-a-deferral -->

    git revert --no-edit "$(git log -1 --format=%H --grep='^Run the text rules when only documents change$')"
    git revert --no-edit "$(git log -1 --format=%H --grep='^cell: rot-4$')"
    git revert --no-edit 81f2a57b5
    git revert --no-edit 1352cf61a

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->
The third revert also removes this file. A revert of `1352cf61a` alone conflicts in 47 documents. Later commits can add conflicts, so the undo gets harder with each change of the code.
<!-- /bee:not-a-deferral -->

This was tested in a scratch clone at `81f2a57b5`, with real reverts: no conflict, and the tree of files is the same as before the removal. The old tests build and pass there. 31 of them need the release tags of the repository, and they fail in a clone that has no tags.

The last revert also removes `core_journeys.rs`, so CI then stops running the core journeys. To keep them in CI, take that file back:

    git checkout 1352cf61a -- packages/bee-rs/crates/bee/tests/core_journeys.rs

This was tested in the same clone: the core journeys pass there beside the old tests.

The acceptance journeys come back only with a revert of their own commit: `git revert --no-edit 65245a07a`. After the reverts above it had no conflict, and `sample/check_sample.py` passed its 12 checks. The journeys themselves were not run.

## Left to do

- Done on 2026-12-26: the owner accepted this feature. `reports/after-removal.md` holds the fault table.
- A code comment in `.pi/extensions/bee-guard/index.ts` still names `pi_plugin_contracts.rs`, a removed test. Code comments in 21 Rust source files name removed tests too. These files are product code, so this work did not change them.
- Done on 2026-12-26 (feature close-accepted-features): the documents that spoke of removed tests as if they exist are corrected where a search by test name and by wording found them. A sentence in other words can remain.
- Record the new copies of six `verify-app` maps in `.bee/onboarding.json`. The copies in `.claude/skills` and `.agents/skills` were written by hand and equal their sources, but the file still holds the old hashes. If one of the six sources changes first, `bee onboard` skips that copy and calls it edited by hand. To repair: `git checkout 1352cf61a -- .claude/skills/verify-app/features .agents/skills/verify-app/features`, then `bee onboard --verify-only --apply`. I read this in the code and did not run it.
- Done on 2026-12-25: the core journeys stay (decision 7f1d93bd).
- The comment baseline still allows the old line counts of removed code, because two unmerged branches hold it. After those branches merge or go, run `bee dev comment-baseline --write`.
- Done on 2026-12-25: the owner allowed the merge and the push (decision 7f1d93bd).
