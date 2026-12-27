---
type: bee.area
title: "Verify Pipeline — the plan and the stages of a change from the feature map: bee verify"
description: "Why bee verify quick, affected and full select, defer or refuse a check: the json bee-map block, cost_high, cost_contradicted, over_budget, unmapped, map_weakened, no_check, local_incomplete, and this repository's own map with map-check."
timestamp: 2026-12-26
bee:
  id: verify-pipeline-feature-map-plan
  lifecycle: active
  areas: [verify-pipeline]
  required_context: [areas/verify-pipeline/overview.md]
  decisions: [feature-map-dev D1, feature-map-dev D2, feature-map-dev D3, feature-map-dev D4, feature-map-dev D5, feature-map-dev D6, feature-map-dev D7, feature-map-dev D8, feature-map-dev D9, feature-map-dev D10, feature-map-dev D11, auto-feature-map D6, auto-feature-map D7]
  sources: [docs/history/feature-map-dev/CONTEXT.md, docs/history/auto-feature-map/CONTEXT.md, .bee/verify/verify-app/features/verify.md]
  authoritative_for: "verify-pipeline: the feature map plan, its gaps and the cost scan"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/run.rs, packages/bee-rs/crates/bee/src/verbs/verify/judge.rs, packages/bee-rs/crates/bee/src/verbs/verify/snapshot.rs, packages/bee-rs/crates/bee/src/verbs/verify/record.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs, packages/bee-rs/crates/bee/src/verbs/test_runner.rs, packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/src/verbs/verify/plan.rs, packages/bee-rs/crates/bee/src/verbs/verify/decided.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs, packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs, packages/bee-rs/crates/bee/src/verbs/verify/cost.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs, packages/bee-rs/crates/bee/src/verbs/verify/config.rs, packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs, packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs, .bee/verify/verify-app/map-check, .bee/verify/verify-app/features/cells-and-proof.md, .bee/verify/verify-app/features/onboard.md, .bee/verify/verify-app/features/verify.md, .bee/verify/verify-app/features/worktree-and-close.md]
---

# Verify Pipeline — the plan and the stages of a change from the feature map

Read when: `bee verify impact` defers a check you expected, a `bee verify quick` run ends `local_incomplete`, a plan shows `map_weakened`, `cost_contradicted`, `unmapped`, `no_data` or `stale_path`, `upkeep` says `changes_needed` on a project with few blocks, or you build a caller of `plan_for`.

## Why

How bee writes the map is in `feature-map-lifecycle.md`. This concept holds how a change reads it.

- One planner over parsed values feeds every caller, so no prompt or cap can hold a second opinion about what a change owes. The planner starts no process and reads no git; the shell gives it both sides of the map, the file lists, the package graph and the rename pairs of `git diff -M`.
- A declared cost is a claim, and a script name proves nothing, so the scan follows what the command calls. A false sign only defers a check in quick; a missed sign starts a stack in a DEV turn. Where the scan can read a line two ways, it takes the expensive one.
- `affected` and `full` join the duties and gaps of the trusted base of main to those of the base of the caller, so a later `--base` removes none. See the trusted base in `docs/knowledge/areas/workflow-state/verdict-protocol.md`.
- Known limit of that base: where main and the branch merged each other there are several merge bases and all are held, so a check that main changed after one of them reads as `map_weakened` of the branch, although the branch changed nothing in it.
- The duties of the base and the candidate map are joined, and a base check is kept beside a changed one as `<check>@base`. Rejected: compare the two maps and report only, because then an edited expected value passes the change that made it.
- A behavior that is gone from the candidate keeps its duty when the change hits it, also when git shows its files as deleted, until the base holds it as `deprecated:`; a logged decision ends no duty (auto-feature-map D7, `feature-map-lifecycle.md`). The earlier exception for deleted files let a removed permission check pass as verified once its code had moved into a file that was there before. A behavior that is gone still covers only its own paths, not a shared file it merely depended on, or that file would get neither a duty nor a gap.
- A folder that moves together with its page leaves no file at the old paths, so the old checks of the base are no duty even though the behavior keeps its id. Rejected: drop them only when the behavior is gone, because a right build was then `rejected` by a command that reads a moved file. The old paths still count as hits for a deleted or moved file, or a move ended `unmapped`.
- A moved behavior goes through the same comparison as one that stays. Which glob may change is read from the rename pairs of git: each new name must be matched by the new list, and an old glob that still matches a file stays. Rejected: guess the move from the glob texts, which failed in three rounds, each time with a false pass or with a right build refused. When in doubt the answer is the gap.
- A behavior that is gone from its page is compared with the same id in another page, so a page that only gets a new name gives no gap. Under `quick`, a plain `mv` that is not staged reads as a delete, because git pairs tracked files only.
- The expected file of a `same_as` item is part of the expectation. An edit or a delete of it is `map_weakened`, or a wrong output passes together with its new expected file. No logged decision closes it. The token holds the digests of the base content and of the candidate content, so a confirmation fits one version of the file, once a channel for it exists (auto-feature-map D6).
- Differences from the base have two kinds. A weaker duty (criterion, result, risk, expectation, e2e rule, a gone check or behavior) needs a confirmation bound to the exact token of the gap (auto-feature-map D6), from a channel that an agent cannot write. Bee has no such channel now, so it closes only when the base holds the change, and a row of the decision log is a note. A changed way to prove (paths, `run`, `cost`, `ready`, `timeout_secs`), a renamed expected file and a changed or edited `verify.required` item close only when the change is in the base. Until then the base check stays planned. `--accept-map-change` with `--approved-by` is read and closes nothing. Rejected: take the name as the approval, because an agent gave the name of the owner and bee said `verified` (session h64-4, commit 7cb99efae). Also rejected: compare the name with the plan author and the workers, because any other string passed. The cost is that a right change of a check command stays `unverified`, and a moved file that a base check reads gives `rejected`; a way to prove a real approval waits for the owner.
- A stored record with `map_approval` or a `map_change_accepted:` reason rests on a self-given name (contract:map-approval). Every reader takes its conclusion through `conclusion_of`, so a passing word reads `unverified`, and the map takes neither `verified` nor a baseline from it. The file is never rewritten. Its single passed checks still count: a weakened check is planned beside the `<id>@base` check of the base, so a pass of the new one never clears the old duty, and a proof is reused only for the same spec. Rejected: keep `verified` for the behaviors the approval did not touch, because a stored item holds no expectation and the record cannot show which ones those are.
- A verdict reads the failed checks of each affected and each full record of the commit, and a failed one stays failed for that commit, also when the present plan defers or does not hold that check, so a repair is a new commit and a new affected run. A pass counts from an affected record only. A logged decision takes no check out of the plan. Rejected: drop the failure of a base check that the present plan only defers, because a run against another base then left no trace in the verdict. Also rejected: read affected records only, because a `full` check that failed left the commit `verified`.
- Manifests and pages of a commit are read through one `git cat-file --batch`. Rejected: one `git cat-file` for each file, because with 60 packages and several plans for one command a dispatch, a cap and a merge each cost some 300 to 500 ms more than 2.140.0.
- A `run` or `ready` that acts outside the project is `run_refused` and does not start, unless the base has the same check of the same behavior. Rejected: refuse each such check, because an upgrade would then change the verdict of a project that already runs one.
- A page without a block is a `no_data` gap for every change, so a half-filled map never reads as complete. The gap is advice and does not stop a result; `map_missing` for a code change does.

- The prompt and the cap are callers, not planners. The prompt block holds only the files of the cell and at most 12 items, because a whole map makes a worker pick the expensive drive. Gaps that are only advice go last, so the cut drops them first.
- With no map data, or with no plan, the block says who does the costly proof: a `code` worker leaves it to the tester, the `test` worker drives the entry points now. Rejected: only "pick one cheap real command"; in two live runs the worker saw the right value and then also ran `control-* drive` of the project's old verify skill, which started a stack.
- A cap stores the duties and says `unverified`, also after a green quick run. It never refuses for a plan it cannot make; the gap is in `trace.verify`. The one refusal is a `green:live` line that names a `bee-verify/1` record that did not pass or cannot be read; how the name is found is in `docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md`.
- A quick run is shown at the cap only when its record covers the code files of the cell and is newer than the claim and the last edit of those files, so an old green run is not read as proof of new code.
- `request_missing` looks only at the cells of the features that the commits of `base..HEAD` or the active feature name. Rejected: each cell of the store, because a criterion that an older feature removed would be asked again. A criterion that the default branch held in its first-parent history and holds no more asks for nothing: close, upkeep and overview read the default branch tip, a committed candidate reads its trusted base and never the base of the caller. A criterion that the default branch never held, a shallow clone or a page of that tip that cannot be read leaves it open. Its token comes from the last commit that held the criterion, so a page that was never committed gives a gap with no token.

## The three stages

- DEV proves the changed part with the cheapest real observation, and end-to-end proof waits for the time before the merge. So `quick` never runs an `e2e` check, an unknown cost, or a cost that starts an install, a clone, a stack, a worker, an end-to-end run or a full suite. The exceptions are a project rule of the stage `quick` and a forced `--check` with `--reason`.
- `affected` never drops a duty for its cost, because a dropped duty reads like a passed one. Over `affected_secs` it says `over_affected_budget` and runs.
- `affected` plans again from the diff of the committed candidate. A plan made while writing the code does not show what the final diff hits.
- Exit 0 alone is `unjudged`: a command that prints nothing about the behavior proves nothing. A `static` check is the one method whose contract is the exit code.
- A missing map never starts a full run and never gives an empty pass.
- A pass counts again only for the same content, check and policy. A `high` risk behavior that passed only in `quick` runs again in `affected`.
- The config keys of `verify` and their defaults are in `docs/config-reference.md`. The exact rules are the contract `verify-v33` in `docs/history/feature-map-dev/CONTEXT.md`, with the changes of `verify-v34` in `docs/history/auto-feature-map/CONTEXT.md`.

## Running a check

- A check reuses the process group, scratch folder, owner record, limits and reclaim of the verdict runner, and the tests go through the code of `bee test --affected`. Rejected: a second runner, because a killed run would then need its own reclaim.
- Every way of not passing is its own `State` value, and one function, `conclude`, makes the conclusion. A state that is new cannot read as a pass by default.
- `contains` and `absent` look at stdout and stderr, because many test tools print their summary on stderr. `json` and `same_as` look at stdout only.
- A full suite that is only the fallback stays unstarted also for a change with no code file, so a project with no test map reads `unverified` until `--with-full-tests`.
- `full` runs the checks of the pages and the `control-*` driver, not the declared test commands.
- A hit behavior with no duty in `affected` gives the open gap `no_check`, also when a `full` check or an `e2e` check that no rule asks for is listed: nothing would prove the behavior.
- A run whose scratch folder is not reclaimed is no pass (`not_reclaimed`).
- A second `--check` is a usage error. Rejected: keep the last one, because the earlier forced check then silently does not run.
- An uncommitted `.bee/config.json` or `.bee/verify/` file makes the `affected` candidate dirty, although the rest of `.bee/` does not count. Rejected: skip all of `.bee/`, because an edit of the test command in the checkout then turned `rejected` into `verified` with no reason printed.
- The test selection of `impact --stage affected` is the one of `bee test --affected`, which matches `test_impact` globs on repository paths, also for a project in a subfolder. Rejected: a second selection on project paths, because `impact` then printed tests that `affected` did not run.
- SIGINT and SIGTERM mark the running and the remaining checks `cancelled` and still write the record. SIGKILL leaves the scratch folder to `bee verdict reclaim`.

## Boundaries

- `impact` and `upkeep` write nothing, also no timing line.
- A base is compared only where the pages are tracked by git. A project that ignores `.bee/verify/` gets no weakening check.
- The local config overlay (`config.local.json`) is ignored by git, so no dirty rule sees it. When it changes `commands`, `test_impact` or `verify`, the plan carries the reason `local_config` and goes on. Rejected: stop the run, because one machine may need another command.
- A required item of `verify` at the base that is absent or different now is kept as a duty and raises `map_weakened`, like a base check.
- The scan reads a make file without running make: it takes each branch of a conditional and each combination of the values that the variables get; above the combination limit it takes each value alone and beside the first values of the others, so two dear halves there can be missed. A value from the command line or the environment, `$(shell ...)`, another make function and a `?` in an `include` are not followed; this is a known hole, not a safe case.
- `bee verify affected` and `bee verdict run` count as an `e2e` start, because either one can start the end-to-end checks of the map.
- The scan sees text. A script whose path comes from a variable, an import of another module, and compiled code are not followed.
- `upkeep` reads the pages of the checkout, so an edit counts before its commit. `affected` and `full` plans read HEAD.
- The snapshot does not hold ignored build output, so a check on a built program must build it or name `build` in `starts`.
- bee and the worker are one system user, so a worker can write past each record.
- Two forms of a move are known holes of the rename pairs: equal files in two packages can refuse a right build, and a renamed file that the `run` of a check names gives `rejected` for a right build. Both clear only when the change is in the base. Code that moves into an existing file reads as a removal, which only a decision clears.

## This repository's own map

- A rebuild of the program after one source edit takes about a minute here, because the release profile has no incremental build. No check that runs the program fits the quick budget then. So `quick` gets only the clippy run (`lint`), which proves that the code compiles and nothing about its behavior; the behavior checks are duties of `affected`.
- The sandbox checks of the pages are `.bee/verify/verify-app/map-check`. It onboards a new folder under `TMPDIR` and removes nothing. Rejected: the sandbox of `control-bee`, because its launch and cleanup delete folder trees, and a machine whose safe `rm` refuses a delete outside the workspace stops the launch with `SAFE-RM BLOCKED`.
- A map block does not see into `map-check` or a test file. A weaker script or test raises no `map_weakened`; only a changed block does.
- A test file is linked to each behavior that one of its tests proves, and a generated file or the verb allowlist to a check that reads or compares it. Rejected: a page or a behavior made only to cover a file, because its hit reads as proof while no behavior of a user is proven. The registry and the allowlist hold every verb and are linked to `verify map`, so a change there for another verb runs the reference checks but names that behavior.
- Three links are thinner than they look. `close-map-work` runs `deferred_queue.rs`, but no test reads the queued row, and the `claim`, `list` and `release` verbs of that queue are not proven by it. The installer case does not read the help text of `scripts/install.sh`. The release manifest does not hold the `.agents` skill tree, so its render record is compared only through the onboard plan of this repository (`own-plan`).
