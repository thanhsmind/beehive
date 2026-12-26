# Feature map as the source of verification — Context

**Feature slug:** feature-map-dev
**Date:** 2026-12-26
**Shaping session:** complete
**Scope:** Deep (map data, proof plan, runner entry, cap, verdict, agent prompts for all host projects)
**Request:** waggledance corr beehive-feature-map-dev-v33-20261226, run-f06082fd646e88c7. The owner gave the PRD v3.3 with 12 cases (H33 to H44) and 5 prompt cases (P08 to P12). `PRD.md` and `scenarios.json` in this folder hold them.
**Base:** main at b77249fe2, release 2.139.0. It holds harness-v32.

## Feature Boundary

An agent that changes code proves the changed part with the cheapest real observation, and the feature map of the project selects it. End-to-end proof moves to the time before the merge, and only when the map, the risk or the project asks for it. No merge to main, push, release or upgrade of a real project is part of this work. The rules of harness-v32 stay in force.

## What exists already and stays

`bee verdict` with its locked plan, runner, scratch folder, limits, reclaim and three decisions; the modes `off`, `observe` and `enforce`; the feature pages of verify-app; `bee test --affected`; `bee deep-verify`; `bee upkeep due`; the proof floors of the cap. This work adds no second map, no second verdict store, no schedule and no second process runner.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | The map data is one fenced block `json bee-map` in the feature page. The four sections of the page stay. Each field except the behavior id is optional, and a missing field is a named gap. | PRD: one map, extended in place, filled step by step. |
| D2 | One pure function makes the proof plan from the changed files, the map, the package graph, the project config and the stage. The cap, the prompt, the verdict and the command all read that plan. | PRD: one plan. H44: the plan does not depend on a prompt. |
| D3 | `bee verify impact, quick, affected, full, upkeep` is the one entry. It is a thin layer on the selection of `bee test --affected`, the scratch folder and process code of `bee verdict`, and the due check of upkeep. | PRD: one call path, no parallel runner. |
| D4 | Quick never runs a check with the method `e2e`, an unknown cost, or a cost that starts an install, a clone, a stack, a worker, an end-to-end run or a full suite. It defers the check with the reason. The only exceptions are a project rule for the stage quick and an explicit `--check` with `--reason`. | PRD: the DEV rule. H33, H34. |
| D5 | A declared cost counts only when a scan of the command and of the scripts that it calls finds no sign against it. The name of a script proves nothing. | PRD: check the cost before a start, also of nested scripts. H34. |
| D6 | A check passes only when a stated expectation held on its output, or when it wrote a result line with evidence. Exit 0 alone gives `unjudged`. | H39. |
| D7 | Affected plans again from the final diff on the committed candidate, compares the planned list with the list that ran, and names each part that is missing. Missing proof is `unverified`; a confirmed failure is `rejected`. | H35, H36, H37, H39. |
| D8 | A missing or old map never starts a full run and never gives an empty pass. The gap is in the result, and affected is `unverified`. | H38. |
| D9 | A result counts again only for the same content of the checkout, the same check and the same policy. The same command runs once in one run. | H41. |
| D10 | A change that makes the map weaker does not lower the duty of the same change. Bee reads the map at the base and at the candidate and uses both. | H43: nobody passes by editing the expected result. |
| D11 | The cap records the open duties and says that the result is local. No cap turns a quick result into an acceptance. | H35, P12. |
| D12 | With a locked plan, a verdict is `verified` only when each duty of the map is covered by a case of the plan or by a passed affected result of the same commit. A project whose map has no data keeps its present result. | H35 to H37 in `observe` and `enforce`; an upgrade changes nothing by itself. |
| D13 | The mode `off`, `observe` or `enforce` decides who may stop a merge. It does not change the DEV rule. | PRD part 4. |
| D14 | Each worker prompt carries only the part of the map for the files of its cell: the stage, the checks, what to observe and what waits for the verifier. | PRD: prompts. |
| D15 | The old sentences that order a fast drive or an end-to-end run for each change are replaced at the source. No list of bans is added beside them. | PRD: prompts; P11. |
| D16 | The acceptance matrix stays outside the shipped tree and outside each DEV turn. Only narrow contract cases enter the repository. | The owner: no harness matrix in a DEV turn. |

## Contract: verify-v33

### Map block

A page `.bee/verify/verify-app/features/<feature>.md` has at most one fence with the info string `json bee-map`. The feature is the file name without `.md`; `README.md` is no feature.

```json
{"paths":["packages/ui/approve/**"],"depends_on":["packages/permissions/**"],
 "behaviors":[
  {"id":"list","line":"Approve button in the list","criteria":["AC-01"],"result":"one approval is stored","risk":"high",
   "paths":["packages/ui/approve/list/**"],
   "e2e":{"when":["packages/worker/recover/**"],"why":"only a real crash shows the resume"},
   "checks":[
    {"id":"list-json","method":"command","run":"node bin/app.js list --json --data fixtures/w.json",
     "expect":[{"exit":0},{"json":"/0/id","equals":"w1"},{"same_as":"fixtures/list.txt"}],
     "observe":"each worker has an id and a state; the text output is as before",
     "cost":{"secs":2,"starts":[]},"timeout_secs":10,"ready":null,"reset":"none","stage":"affected"}]}]}
```

- `paths`, `depends_on` and `when` are globs with the rules of `scope` in `CONTEXT.md` of harness-v32. A behavior without `paths` uses those of the page.
- `line` is the text of an entry point below `How to get to it`. `criteria`, `result`, `risk` (`low`, `medium`, `high`) and `observe` are text for the plan and the prompt.
- `method` is `command`, `request`, `ui`, `contract`, `static` or `e2e`.
- `cost.starts` holds words of `install`, `clone`, `build`, `stack`, `worker`, `e2e`, `full_suite`, `network`. A `cost` needs `secs` and `starts`; without both the cost is unknown.
- `ready` is a probe command for an app that must already run. Bee never starts the app for it. The cost scan covers `run` and `ready`.
- `reset` is text for the agent. Bee never runs it; the scratch folder is its own reset.
- `stage` is `affected` (default) or `full`. A check with `full` runs only in full.
- `expect` items: `{"exit":n}`; `{"json":"<pointer>","equals":v}` on stdout; `{"contains":"text"}`; `{"absent":"text"}`; `{"same_as":"<file in the project>"}`, equal to stdout. With no `exit` item, exit 0 is expected. A pass needs one held `json`, `contains` or `same_as` item, or a `pass` result line. An `exit` or `absent` item alone gives `unjudged`, except for the method `static`, whose contract is the exit code.
- An unknown key, method, stage or `starts` word, a double id, or a bad glob makes the page `invalid`, and the result names the page and the cause. The other pages stay usable.

### Project config

`verify` in `.bee/config.json`, all optional: `budget.quick_secs` (default 30), `budget.affected_secs` (default 180), and `required`: a list of `{"id","stage","run","expect","cost","timeout_secs","when"}`. `stage` is `quick`, `affected` or `full`. `when` holds globs; without it the item applies to each change with a code file. Another key or value is `invalid_config`. A required item states its `expect`; a stated `{"exit":0}` is sufficient for it, because the owner says so. Without `expect` it is `unjudged`. Output that shows zero tests is never a pass.

### Plan

Input: the changed files since the merge base of `--base` and HEAD, with both names of a renamed file and each deleted file; in quick also the files that are not committed. Files in `.bee/` do not count, except `.bee/verify/`.

A behavior is hit when a changed file matches its `paths` (`direct`), the `depends_on` of its page or its own `e2e.when` (`dependency`), or belongs to a package that a package with one of its files needs, through one step or more (`consumer`, with the path of packages). The package graph comes from `package.json` names with `dependencies`, `devDependencies` and `peerDependencies`, and from `path` dependencies of `Cargo.toml`. Another ecosystem uses `depends_on`.

A changed code file (the rule of `is_code_path`) that hits nothing is in `unmapped`.

Gap kinds: `map_missing` (no page with a block), `page_invalid`, `no_data` (a page without a block), `stale_path` (a glob of a hit page matches no file at the candidate and the base), `unmapped`, `no_check`, `no_cost`, `no_e2e_check`, `map_weakened`. A gap is `{kind, feature, behavior, file, detail, open}`. `open` is false for `no_data`, for `no_cost`, and for `map_missing` when no code file changed; these are advice for upkeep. Each other gap is open. A hit behavior that has no duty in affected gives `no_check` with the cause, for example when each check waits for full or its only `e2e` check is not needed: nothing proves that behavior.

Quick selects from each hit behavior the checks that D4 permits, direct hits first, then the lowest `secs`, while the sum stays in the budget. Each other check is in `deferred` with one reason: `needs_e2e`, `cost_unknown`, `cost_high`, `cost_contradicted`, `over_budget`, `not_ready`, `full_only`. `cost_high` means a word of `starts` other than `build`, or a `secs` above the whole budget. When more than one reason fits, the first one of this order counts: `full_only`, `needs_e2e`, `cost_unknown`, `cost_contradicted`, `cost_high`, `over_budget`. The time limit of a quick check is the lower one of `timeout_secs` and the budget that is left. In affected and full a check with no `timeout_secs` has 900 seconds. Affected never cuts a duty for its cost: when the planned sum is above `budget.affected_secs`, it runs and prints the reason `over_affected_budget` with both numbers.

Affected and full select all duties. The duties of affected for a hit behavior are its checks of the stage `affected` whose method is not `e2e`, and its `e2e` checks when a changed file matches `e2e.when`, or when `e2e.when` is absent, `risk` is `high` and the hit is `direct`. When `e2e.when` matches and there is no `e2e` check, the gap is `no_e2e_check`. An `e2e` check that is not selected is listed with `e2e_not_needed`. Full selects each check of each page.

D10: when a behavior, a check, an `expect` item or an `e2e` rule of the base map is absent or different at the candidate, the plan keeps the duty of the base and adds the gap `map_weakened`, except when no file at the candidate matches the paths of that behavior. That exception holds also when the behavior stays in the page with new paths: when no file at the candidate matches the paths of the base behavior, its checks of the base are no duty. The gap stays for what a move does not explain: a check id, an `expect` item, an `e2e` rule or a criterion of the base that the moved behavior no longer has gives `map_weakened`; another `run`, another `paths` or another file name in `same_as` does not. The renames that `git diff -M` gives between the merge base and the candidate decide what moved, not the text of the globs: (a) each new `paths` and each new `when` of a moved behavior matches the new name of each file that the old one matched and that has a new name; an old glob that still matches a file at the candidate stays; (b) the new `same_as` file has the same bytes as the file at the base; (c) a behavior that is absent on its page is compared with the behavior of the same id in another page, first the one whose paths match the new names; when its files did not move, the full comparison holds and an equal behavior gives no gap; (d) a behavior with no counterpart gives `map_weakened` when one of its files has a new name. It is removed with no gap only when git shows each of its files as deleted. An approval drops the kept checks of the base; the paths of the base still count as hits for a file that the change deleted or moved. A file that a `same_as` of the base names and that the change edits or deletes is a changed expectation and gives `map_weakened`. A block that only adds is no weakening. In affected the gap needs `--accept-map-change "<reason>" --approved-by <name>`; the result records both, and the approval also drops the kept duty of the base. The same rule holds for a `verify.required` item of the config at the base that is absent or different at the candidate. Full uses `--base` with the main branch as the default.

### Cost scan

The scan reads the command and follows, to a depth of 5: shell scripts, `package.json` scripts run by npm, pnpm, yarn or bun, `make` targets with `-f`, `--file` and `include` also with a wildcard, conditional lines, a recipe on the line of its target and a variable with a plain assignment, and a script file that node, python, ruby or deno runs. It looks for the signs of each word of `starts`, for example `npm ci`, `git clone`, `git worktree add`, `docker compose up`, `playwright test`, `cypress run`, `bee onboard`, `bee verify affected`, `bee verdict run`, `drive --full`. A sign that `cost.starts` does not declare gives `cost_contradicted` with the file and the line. While a quick check runs, bee looks at the processes of its group on Linux. A process with such a sign ends the check with `cost_exceeded`.

### Commands

| Command | Effect |
|---|---|
| `bee verify impact [--stage quick\|affected\|full] [--base <ref>] [--files <a,b>]` | Prints the plan. Runs nothing and writes nothing. |
| `bee verify quick [--base <ref>] [--files <a,b>] [--check <feature>/<check> --reason <text>]` | Runs the selected cheap checks in the present checkout. |
| `bee verify affected --base <ref> [--request-id <id>] [--with-full-tests <reason>] [--fresh]` | Runs the missing duties on the committed candidate. |
| `bee verify full [--base <ref>] [--fresh]` | Runs each check of each page, and `drive --full` of the one `control-*` script for the pages with no block. |
| `bee verify upkeep` | Reads the map and the newest full result. Writes nothing. |

All accept `--json`. `--base` defaults to the main branch in impact and quick. Exit 0: `local_pass` or `verified` or `clean`. Exit 1: `local_fail`, `rejected` or `regression`. Exit 3: `local_incomplete`, `unverified` or `changes_needed`. Exit 2: usage or config. `impact` exits 0 when it can print a plan.

`affected` needs a checkout with no uncommitted file outside `.bee/`, and none in `.bee/config.json` or `.bee/verify/`; otherwise the result is `unverified` with `dirty_candidate` and nothing runs. When a check changes the checkout, bee stops with `candidate_changed`. Outside `verdict run`, which has its own checkout, it makes no clone and no install. It runs the tests that `bee test --affected` selects through the same code and writes the same record. `impact --stage affected` prints the selection of that same code. When the project itself asks for the full suite, because a path of `test_impact.shared` or the config changed, it starts and the reason is printed. When the full suite is only the fallback (no map, a malformed map, a code file with no rule, an unreadable base), it does not start: the duty `tests` is missing with `full_suite_not_requested`, the cause and the command. `--with-full-tests` starts it. With `--request-id`, bee also runs `verdict run` and `verdict decide` for HEAD; a duty whose behavior id is an entry point with cases in the locked scope is proven by those cases and does not run twice; the conclusion is the lower one of both.

### Result `bee-verify/1`

`{schema, stage, run_id, project, base, commit, snapshot, files, map:{state,gaps}, planned:[item], deferred:[item], tests, missing:[item], cost:{planned_secs, actual_ms, environments}, conclusion, reasons, next, resources, limits, policy, bee_version}`.

A required item of the config has `feature` null and its id in `behavior` and `check`. An item: `{feature, behavior, entry, criteria, check, method, run, observe, why, cost:{secs,starts,basis}, state, reason, actual_ms, exit, evidence:[{path,sha256}], reused_from}`. `state` is `planned`, `passed`, `failed`, `unjudged`, `missing` or `deferred`.

- `failed` needs a stated expectation that did not hold, or a `fail` result line. A timeout, a cancel, a signal, a start error or a missing program is `missing`. A limit of the scratch folder gives `limit_reached`, the word of harness-v32. A run whose scratch folder is not reclaimed is no pass: quick gives `local_incomplete`, affected and full give `unverified`, with the reason `not_reclaimed`. For an item whose contract is the exit code, a nonzero exit is `failed`.
- A check can also write result lines to `BEE_ACCEPTANCE_RESULTS` with evidence in `BEE_ACCEPTANCE_EVIDENCE`, in the form of harness-v32, with the behavior id as `case`. Then these lines count together with `expect`.
- `local_pass`: one selected check or more ran, each passed. `local_incomplete`: nothing ran, or one is `unjudged` or `missing`. The deferred list and the gaps are always printed beside a `local_pass`.
- `verified`: each duty passed, the tests are green or not needed, and no gap is open. A code change with no hit and no gap cannot occur. A change with no code file and no hit is `verified` with the reason `nothing_to_verify` only when no required item applies.
- `environments` counts the processes that match each word of `starts`, from the scan of what ran and from the process view.

### Snapshot, reuse, storage

`snapshot` is a hash over the path, the mode and the content id of each tracked or not ignored file, without `.bee/` except `.bee/verify/`. The same content gives the same snapshot before and after a commit. Making it leaves no object in the repository. A passed item counts again when the snapshot, the check with its `expect`, and the policy are the same and its evidence file still has its sha256. An item of a behavior with `risk` `high` that passed only in quick runs again in affected. `--fresh` turns reuse off.

A run uses `.bee/verdict-runs/<run_id>/` of the main store with the owner record, scratch folder, limits, sweep and reclaim of harness-v32. `record.json` holds the result. The output of a check is cut to 64 KB for each stream, and secrets are hidden. `bee verdict reclaim` handles these runs too.

### Cap, verdict, merge

- `cells finish` and `cells cap` of a cell with code files store `trace.verify`: `{acceptance:"unverified", duties:[{feature,behavior,check,reason}], quick:{run_id,conclusion}|null}` (the `reason` of a duty is the word that quick deferred it with, or `not_run` when quick could run it), and print one line with the number of open duties and `bee verify affected`. When the map has no data, `duties` is empty and `gap` names the cause. This never refuses a cap by itself. A `green:live` proof whose evidence path is a `record.json` of `bee-verify/1` is refused when its conclusion is not `local_pass` or `verified`.
- The verdict of a locked plan adds `duties` from the plan of affected. A duty that no entry point with cases covers and that no passed item of a `bee verify affected` run of that commit covers gives `unverified` with the reason `duty_missing`. A confirmed failure of such a run gives `rejected` with `duty_failed`. A gap that is open gives `unverified` with `map_gap` only when one page or more has a block. The verdict plans from the locked `base` with the changed files of the verdict, and matches an item by commit, feature, behavior and check. A file that an item of the locked scope matches is no gap. An affected record of the same commit with an approved map change also counts for the verdict: the kept duty of the base and the gap `map_weakened` fall away, and the verdict shows the reason, the name and the run. It does not count when the name is the author of the locked plan or the worker of the candidate, or when the record was made with another base than an ancestor of the candidate that holds the same map as the locked base.
- `bee worktree merge` in the mode `off` prints one line with the open duties when the map has data. It does not stop.

### Worker prompt

`dispatch prepare` puts one block `verify_plan` in the worker prompt of a cell, from the `files` of the cell: the stage (`quick` for each role except `test`, `affected` for `test`, because the one tester of a feature works on the committed candidate after the implementers), each selected check with its command and what to observe, each deferred duty with its reason, and each gap. It has at most 12 items and then the number of the others with the `impact` command. With no map data it is a short text: DEV selects a cheap real command, leaves the costly proof to the tester and names the gap; the tester drives the changed entry points now and names the gap.

### Limits that the report must state

- Bee and the worker are one system user. A worker can write past each record.
- The cost scan knows the signs of a list. A program that starts a stack in compiled code is seen only while it runs, and only on Linux. A process that leaves the group of the check under another name is not seen and can stay.
- The package graph knows JavaScript and Rust manifests.
- A project that ignores `.bee/verify/` in git has no map at the base, so bee cannot see that its map got weaker.
- A file that a change moves and also rewrites by more than half reads as deleted and new in git, so a behavior that is lost with it gives no gap.
- Code that a change moves into a file that was there before also reads as deleted and changed. When the page is removed with it and a viewer approves the map change, a wrong build can be `verified`. Bee cannot tell this from a real removal.
- Git pairs files by content. Two moved packages with an equal `tsconfig.json`, or a new package that is like a deleted one, can give `map_weakened` for a right build. An approval of the map change gives `verified`.
- When a change renames a file that the `run` of a check names, while the paths of the behavior still match, the old check of the base runs and fails: `rejected` for a right build. An approval of the map change gives `verified`.
- After an approved removal, a wide locked scope can cover a new file that `bee verify affected` still calls `unmapped`.
- The scan of a make file does not follow a pattern rule, `define`, a variable of one target, `$(shell)` or a value from outside the file.
- `.bee/config.local.json` is a file of one machine that git ignores. When it changes `commands`, `test_impact` or `verify`, the result says so with the reason `local_config`, and does not stop.
- The snapshot does not hold ignored build output. A check on a built program must build it or name `build`; `--fresh` runs it again.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/verdict-protocol.md | unverified | the decision rules, the runner and the reason codes |
| docs/knowledge/areas/verify-pipeline/overview.md | suspect | the test selection and the proof rules |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs` | globs, page items and changed files |
| `packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs` | process group, evidence and redaction |
| `packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs` | the owner record, limits and reclaim |
| `packages/bee-rs/crates/bee/src/verbs/test_impact.rs` | the changed files and the test selection |
| `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` | the variables of the worker prompt |
| `packages/bee/prompts/worker-cell.md` | what each worker reads first |
