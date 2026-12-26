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
  decisions: [feature-map-dev D1, feature-map-dev D2, feature-map-dev D3, feature-map-dev D4, feature-map-dev D5, feature-map-dev D6, feature-map-dev D7, feature-map-dev D8, feature-map-dev D9, feature-map-dev D10, feature-map-dev D11, auto-feature-map D1, auto-feature-map D3, auto-feature-map D4, auto-feature-map D5, auto-feature-map D6, auto-feature-map D7, auto-feature-map D11]
  sources: [docs/history/feature-map-dev/CONTEXT.md, docs/history/auto-feature-map/CONTEXT.md, .bee/verify/verify-app/features/verify.md]
  authoritative_for: "verify-pipeline: the feature map plan, its gaps and the cost scan"
  anchors: [packages/bee-rs/crates/bee/src/verbs/verify/run.rs, packages/bee-rs/crates/bee/src/verbs/verify/judge.rs, packages/bee-rs/crates/bee/src/verbs/verify/snapshot.rs, packages/bee-rs/crates/bee/src/verbs/verify/record.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs, packages/bee-rs/crates/bee/src/verbs/test_runner.rs, packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/src/verbs/verify/plan.rs, packages/bee-rs/crates/bee/src/verbs/verify/decided.rs, packages/bee-rs/crates/bee/src/verbs/verify/cost.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs, packages/bee-rs/crates/bee/src/verbs/verify/config.rs, packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs, packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs, packages/bee-rs/crates/bee/src/verbs/cells/duties.rs, packages/bee-rs/crates/bee/src/verbs/test_impact.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/draft.rs, packages/bee-rs/crates/bee/src/verbs/drivers/close.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/proposal.rs, packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/edit.rs, .bee/verify/verify-app/map-check]
---

# Verify Pipeline — the plan and the stages of a change from the feature map

Read when: `bee verify impact` defers a check you expected, a `bee verify quick` run ends `local_incomplete`, a plan shows `map_weakened`, `cost_contradicted`, `unmapped`, `no_data` or `stale_path`, `upkeep` says `changes_needed` on a project with few blocks, or you build a caller of `plan_for`.

## Why

- One planner over parsed values feeds every caller, so no prompt or cap can hold a second opinion about what a change owes. The planner starts no process and reads no git; the shell gives it both sides of the map, the file lists, the package graph and the rename pairs of `git diff -M`.
- A declared cost is a claim, and a script name proves nothing, so the scan follows what the command calls. A false sign only defers a check in quick; a missed sign starts a stack in a DEV turn. Where the scan can read a line two ways, it takes the expensive one.
- The duties of the base and the candidate map are joined, and a base check is kept beside a changed one as `<check>@base`. Rejected: compare the two maps and report only, because then an edited expected value passes the change that made it.
- A behavior that is gone from the candidate keeps its duty when the change hits it, also when git shows its files as deleted, until a decision names it (auto-feature-map D7). The earlier exception for deleted files let a removed permission check pass as verified once its code had moved into a file that was there before. A behavior that is gone still covers only its own paths, not a shared file it merely depended on, or that file would get neither a duty nor a gap.
- A folder that moves together with its page leaves no file at the old paths, so the old checks of the base are no duty even though the behavior keeps its id. Rejected: drop them only when the behavior is gone, because a right build was then `rejected` by a command that reads a moved file. The old paths still count as hits for a deleted or moved file, also after an approval, or each approved move ended `unmapped`.
- A moved behavior goes through the same comparison as one that stays. Which glob may change is read from the rename pairs of git: each new name must be matched by the new list, and an old glob that still matches a file stays. Rejected: guess the move from the glob texts, which failed in three rounds, each time with a false pass or with a right build refused. When in doubt the answer is the gap.
- A behavior that is gone from its page is compared with the same id in another page, so a page that only gets a new name gives no gap. Under `quick`, a plain `mv` that is not staged reads as a delete, because git pairs tracked files only.
- The expected file of a `same_as` item is part of the expectation. An edit or a delete of it is `map_weakened`, or a wrong output passes together with its new expected file. It stays a difference that `--accept-map-change` closes: the revision in a token holds the file name, not the file content, so a decision could not fit one version of it.
- Differences from the base have two kinds. `--accept-map-change` closes a changed way to prove (paths, `run`, `cost`, `ready`, `timeout_secs`). A weaker duty (criterion, result, risk, expectation, e2e rule, a gone check or behavior) closes only with an active decision that holds the exact token of the gap, because an approval of the map is not an approval to drop a duty (auto-feature-map D6). Until then the base check stays planned. A changed `run` beside a changed expectation needs both.
- A `run` or `ready` that acts outside the project is `run_refused` and does not start, unless the base has the same check of the same behavior. Rejected: refuse each such check, because an upgrade would then change the verdict of a project that already runs one.
- A page without a block is a `no_data` gap for every change, so a half-filled map never reads as complete. The gap is advice and does not stop a result; `map_missing` for a code change does.

- The prompt and the cap are callers, not planners. The prompt block holds only the files of the cell and at most 12 items, because a whole map makes a worker pick the expensive drive. Gaps that are only advice go last, so the cut drops them first.
- With no map data, or with no plan, the block says who does the costly proof: a `code` worker leaves it to the tester, the `test` worker drives the entry points now. Rejected: only "pick one cheap real command"; in two live runs the worker saw the right value and then also ran `control-* drive` of the project's old verify skill, which started a stack.
- A cap stores the duties and says `unverified`, also after a green quick run. It never refuses for a plan it cannot make; the gap is in `trace.verify`. The one refusal is a `green:live` line that names a `bee-verify/1` record that did not pass.
- A quick run is shown at the cap only when its record covers the code files of the cell and is newer than the claim and the last edit of those files, so an old green run is not read as proof of new code.
- The cap writes the map, never dispatch (auto-feature-map D3, D4). The commit holds only files that bee wrote and that were clean before; a dirty file or a failed commit puts the bytes back and `trace.map.pending` names the cause, because a cap is never refused for its map. Read `pending` when a capped cell has no page.
- `request_missing` looks only at the cells of the features that the commits of `base..HEAD` or the active feature name. Rejected: each cell of the store, because a criterion that an older feature removed with a decision would be asked again. Its token comes from the last commit that held the criterion, so a page that was never committed gives a gap with no token.
- The store reads each JSON number as a float, so a proposal with `"secs": 2` arrived as `2.0` and was `invalid_proposal: expected u64`. Whole numbers are made integers both where a proposal is read and where an expectation is digested, or a page and a proposal with the same value would give two tokens.
- The cap holds a kernel lock of its own around write and commit. Its name is not the map lock, which the write inside it takes again. With a store lock, a killed cap made the next one wait and left its map pending.
- A map lock that cannot be taken, busy or in a project only for reading, is a failed write and not a refused command: the caller still needs the actions that wait. Rejected: the bare `{error, kind: write_failed}`, which named none of them.
- A `blocked` upkeep record also digests the content of the files that the open behaviors name, because the repair of a driver or of product code changes no map file. Files of other behaviors stay out, or any commit would make upkeep due again.
- `orient` computes the map beside the rest of its packet. The map step alone took about 125 ms on this repository (14 pages, git calls for the files and the baseline), over the 100 ms of the contract when run in line.

## The three stages

- DEV proves the changed part with the cheapest real observation, and end-to-end proof waits for the time before the merge. So `quick` never runs an `e2e` check, an unknown cost, or a cost that starts an install, a clone, a stack, a worker, an end-to-end run or a full suite. The exceptions are a project rule of the stage `quick` and a forced `--check` with `--reason`.
- `affected` never drops a duty for its cost, because a dropped duty reads like a passed one. Over `affected_secs` it says `over_affected_budget` and runs.
- `affected` plans again from the diff of the committed candidate. A plan made while writing the code does not show what the final diff hits.
- Exit 0 alone is `unjudged`: a command that prints nothing about the behavior proves nothing. A `static` check is the one method whose contract is the exit code.
- A missing map never starts a full run and never gives an empty pass.
- A pass counts again only for the same content, check and policy. A `high` risk behavior that passed only in `quick` runs again in `affected`.
- The config keys of `verify` and their defaults are in `docs/config-reference.md`. The exact rules are the contract `verify-v33` in `docs/history/feature-map-dev/CONTEXT.md`.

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
- Two forms of a move are known holes of the rename pairs: equal files in two packages can refuse a right build, and a renamed file that the `run` of a check names gives `rejected` for a right build. An approved map change clears both. Code that moves into an existing file reads as a removal, which only a decision clears.

## This repository's own map

- A rebuild of the program after one source edit takes about a minute here, because the release profile has no incremental build. No check that runs the program fits the quick budget then. So `quick` gets only the clippy run (`lint`), which proves that the code compiles and nothing about its behavior; the behavior checks are duties of `affected`.
- The sandbox checks of the pages are `.bee/verify/verify-app/map-check`. It onboards a new folder under `TMPDIR` and removes nothing. Rejected: the sandbox of `control-bee`, because its launch and cleanup delete folder trees, and a machine whose safe `rm` refuses a delete outside the workspace stops the launch with `SAFE-RM BLOCKED`.
- A map block does not see into `map-check` or a test file. A weaker script or test raises no `map_weakened`; only a changed block does.
