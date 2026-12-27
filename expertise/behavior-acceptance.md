# Behavior acceptance

Read this guide when `.bee/config.json` sets `acceptance.mode` to `observe` or
`enforce`. It tells each role how to prove the result that the user needs.
Three sections apply in every mode: "Which risks count", "Correct operation
first" and "Three times to verify".

## Where to look

| Situation / goal | Entry |
|---|---|
| Find if these rules apply | When it applies |
| Decide if a risk deserves work | Which risks count |
| Find the safe way before you add a rule | Correct operation first |
| Choose the check for DEV, the merge or a release | Three times to verify |
| Write the map data or the `verify` config | The map in the feature page |
| Find who does what | The six steps |
| Select the proof for a change | Journeys first |
| Decide about a contract test | Contract tests |
| Read or give a decision | Verdicts |
| Write a task | Task template |
| Write the acceptance plan | Acceptance plan file |
| Name the entry points and the paths of a change | Scope and entry points |
| Prove a write | Read-back |
| Add proof after the lock | A lock that only adds |
| Understand a scratch folder or a limit | Scratch and limits |
| Understand an `unverified` reason | New reasons |
| Write a journey script | Journeys and result lines |
| Report to the requester | Report form |
| Release a change | Release checklist |
| Find a command | Commands |

## When it applies

| `acceptance.mode` | Effect |
|---|---|
| `off` (default) | This guide does not apply. The other test rules apply as they are. |
| `observe` | This guide applies. Bee records the decision of the policy. The policy does not stop a merge. |
| `enforce` | This guide applies. Bee stops a merge that is not `verified`. Only the owner sets this value. |

"Which risks count", "Correct operation first" and "Three times to verify"
apply in every mode.

When this guide applies:

- Prove the result that the user needs. Do not write a test for each function,
  class or branch.
- Do not use `unit`, `integration` or `coverage` as acceptance evidence.
- Keep the existing tests and the CI jobs. Keep the build, type, lint,
  architecture and security checks.
- Repair an existing test that your change breaks. Do not remove it to get a
  pass.
- A project rule that asks for unit tests or a TDD flow is binding.

## Which risks count

Look at three things: the path that can occur inside the scope of the work, the
effect if it occurs, and if you can recover. Put first the locked
requirements, the behavior of the system, the usage data, the incidents and
the evidence that shows a failure again. Do not invent a percentage. A missing
figure does not mean a low probability.

| Situation | What to do | When to stop |
|---|---|---|
| Rare, small effect, easy to recover, not a required criterion, and no real sign of it | Skip it. Add no code, test, retry, guard, ticket or review round for the guess. | Continue the main work. You do not record each guess that you drop. |
| A real path exists, or the project has seen it | Use a simple measure and the mechanism that exists. Check the effect that you must prevent. | When the evidence is sufficient for the requirement, do not go on to variants that are not related. |
| The probability is not clear, and the effect can be lost data, a wrong permission, a leaked secret, a change to a real store or a result that is hard to undo | Check with a safe observation what the failure needs. Enforce the limit where the action runs. If you cannot isolate it yet, stop only the risky action and report the missing condition. | When the safety boundary is proven, or a person with the right decides the open part. |
| A clear request of the user, an approved criterion, CI or a required constraint | Keep it, also when the case is rare. To change it, ask the person who has the right. | Never remove it or lower its proof by yourself. |

**In review.** A request for rework names the criterion that is broken, or a
credible path to a failure with its effect, or a safety boundary that is in
danger. It gives the result that a person can observe. A "what if" question
alone does not open a cell again.

**The stop rule.** A dropped guess opens again only on new evidence, a changed
requirement or a changed scope. When a record is necessary, use a decision or a
trace that exists. Do not add a scoring step to each task.

## Correct operation first

Before you add a rule, find the API, helper or tool that already does the job.
If it exists, tell the agent how to call it and which result to observe. If it
does not exist, first fix the API or the default at its source. Keep business
details in the project.

| Need | Default way | What code must guarantee |
|---|---|---|
| Prove a feature | Use the verification skill of the project. Choose the entry points from its feature map. Use the check of the time: "Three times to verify". | Each criterion is compared with the real result of each entry point. A `green:live` line that the worker wrote is not sufficient. |
| Create, reset and remove test data | The runner gives a scratch area and removes it at the end. The agent uses the run id that the runner gives. | Ownership is checked, writes are limited, and no free path is ever a target of removal. |
| A tool refuses an operation | Give the reason, the allowed scope and the nearest legal way, if one exists. | Each way to call it has the same limit on its effect. |

When a tool refuses, respect the boundary. Do not try other tools one after the
other to get the forbidden effect. If no safe way exists, stop that part, keep
the data unchanged and report the cause.

**The order of fixes for a real fault.** Use the first that is sufficient:

1. Remove the wrong path by design.
2. Reuse or improve the standard operation.
3. Set a safe default.
4. Check by machine.
5. Give guidance in a skill or a prompt, where judgment is necessary.

An easy API does not replace the minimum access right for a dangerous action.

## Three times to verify

This section applies in every mode. It is the one home of this rule.

| Time | Who | What | Stop |
|---|---|---|---|
| DEV, quick | Worker | The cheapest check that shows the changed part: the real command on sample data, one request, one action in an app that already runs, a contract, the reproduced bug, or a static check for structure and text. `bee verify quick`, or the command by hand when the map has no data. | A local result and the list of what is open. |
| Before the merge, affected | Leader and independent verifier | `bee verify affected --base <ref>` on the integrated candidate. It plans again from the real diff, shares equal checks between cells and runs the missing part. A targeted end-to-end check runs only when the map, a serious risk or the project asks for it. This duty does not wait for a nightly run. | `verified`, `rejected` or `unverified`. |
| On a schedule that exists and before a release, full | Verifier | `bee verify full`. `bee-verify-upkeep` is a different job: it corrects the map and never the verdict of a build. | A result for each feature. |

**The DEV rule.** By default, DEV runs no end-to-end check, stack start, clone,
reinstall, worker start or full suite. A missing map, a failed quick check or a
new edit does not change this. When only such a check can prove the result,
record it as open for affected. The user can ask for an early run at any time,
and a project rule for this step is binding; then record the reason, the scope
and the cost. Existing tests and mandatory checks stay. A quick pass proves only
what it showed, so also look at the old output.

### The map in the feature page

A page `.bee/verify/verify-app/features/<feature>.md` can hold one fence with
the info string `json bee-map`. The other sections of the page stay. The feature
is the file name; `README.md` is no feature. Only the behavior `id` is
necessary. A missing field is a named gap.

```json
{"paths":["src/approve/**"],"depends_on":["src/permissions/**"],
 "behaviors":[
  {"id":"list","line":"Approve button in the list","criteria":["AC-01"],"result":"one approval is stored","risk":"high",
   "entry_points":[{"file":"src/approve/list.ts","symbol":"ApproveList.approve"}],
   "e2e":{"when":["src/recover/**"],"why":"only a real crash shows the resume"},
   "checks":[
    {"id":"list-json","method":"command","run":"node bin/app.js list --json",
     "expect":[{"exit":0},{"json":"/0/id","equals":"w1"}],
     "observe":"each worker has an id and a state",
     "cost":{"secs":2,"starts":[]},"timeout_secs":10,"ready":null,"reset":"none","stage":"affected"}]}]}
```

| Field | Meaning |
|---|---|
| `paths`, `depends_on`, `e2e.when` | Globs, with the rules of `scope`. A behavior without `paths` uses those of the page. |
| `line` | The text of an entry point below `How to get to it`. |
| `entry_points` | At most 8 `file` items, each with an optional `symbol`: the full declaration name, never a line number. |
| `criteria`, `result`, `risk`, `observe` | Text for the plan and the prompt. `risk` is `low`, `medium` or `high`. |
| `method` | `command`, `request`, `ui`, `contract`, `static` or `e2e`. |
| `cost` | `secs` and `starts`; without both the cost is unknown. `starts` words: `install`, `clone`, `build`, `stack`, `worker`, `e2e`, `full_suite`, `network`. Bee also reads the command and the scripts that it calls. |
| `expect` | `exit`, `json` with `equals`, `contains`, `absent`, `same_as`. Exit 0 alone gives `unjudged`; only for `static` is the exit code the contract. |
| `ready` | A probe for an app that already runs. Bee never starts the app. |
| `reset` | Text for the agent. Bee never runs it. |
| `stage` | `affected` (default) or `full`. |

- An unknown key, method, stage or `starts` word, a double id or a bad glob
  makes the page `invalid`. The result names the page and the cause.
- A `symbol` never makes a check smaller: its whole `file` counts as a path of
  the behavior. Bee reads declarations in TypeScript, JavaScript, Python and
  Rust. An unclear symbol (none, two, an overload, an unreadable file) is not
  written, and bee names why and the candidates; when the page already has a
  symbol for that file, the action is `needs_review` and the page stays. A lost
  declaration with no proven new place stays and opens `entry_unresolved`.
- Quick does not run a check with the method `e2e`, an unknown cost, or a cost
  that starts an install, a clone, a stack, a worker, an end-to-end run or a
  full suite. A project rule for the stage quick, or `--check` with `--reason`,
  is the exception.
- Affected runs the `affected` checks of each hit behavior. It runs an `e2e`
  check when a changed file matches `e2e.when`, or when `e2e.when` is absent,
  `risk` is `high` and the changed file matches the behavior directly.
- A change that makes the map weaker does not lower its own duty
  (`map_weakened`). Only the owner can confirm a weaker or lost expectation,
  and bee has no channel for that now: a row of the decision log that names the
  token is a note, which lets `bee verify map` write the page and closes no gap.
  Show the owner the exact difference. A technical difference (paths, `run`, `cost`,
  `ready`, `timeout_secs`, a renamed expected file, a changed required item)
  closes only when the change is in the base. Only the owner gives
  `--approved-by`. `--accept-map-change` with a name records a claim of the owner
  and closes nothing: a name from a caller is no approval, and bee has no way to
  take a real one yet. So a right change
  of a check command stays `unverified`. A pure rename can also be `rejected`,
  when the old check cannot run on the new name; this alone is no fault of the
  code. Report that; do not look for a way around it. A stored run record that
  rests on such a name reads as `unverified`.
- A `green:live` proof line that names a `bee-verify/1` record is read at the
  cap, at `bee close` and at `bee worktree merge`, however the line names it.
  Only `local_pass` and `verified` pass. A record with another conclusion, or
  one that cannot be read, stops the cap, and the close and the merge count the
  cell as not proven. Reopen that cell, prove it and cap it again. A record that
  is gone at the close gives one warning. When the record rests on such a name
  and the map change is not in the base yet, a new run cannot help: state the
  result that the proof really supports.
- A behavior that is absent at the candidate, and that the change hits, keeps its
  duty. It ends only when the base itself already holds it as `deprecated:`.

**Project config.** `verify` in `.bee/config.json` is optional:
`budget.quick_secs` (default 30), `budget.affected_secs` (default 180) and
`required`, a list of `{"id","stage","run","expect","cost","timeout_secs","when"}`
with the stage `quick`, `affected` or `full`. Another key gives
`invalid_config`. A required item without `expect` is `unjudged`. Output that
shows zero tests is not a pass.

### The life cycle of the map

Bee makes and updates the map from the approved work. `bee orient`,
`bee cells add` and `bee dispatch prepare` show the map action. A good cap of
a code cell writes the page and the index; when the work is committed, they get
a commit of their own. A `test` cell writes none.
The merge combines pages by behavior ID, and close queues the open map work.

| State | Meaning |
|---|---|
| `discovered` | A trace of an entry point or an area. No approved criterion yet. |
| `mapped` | An ID, a criterion, a result or a criterion with text, paths and a line. |
| `verifiable` | Mapped, and a check with `run`, an `expect` that can pass and a `cost`. |
| `verified` | Verifiable, and the newest affected or full record passed each affected check for the present files. |
| `stale` | A path matches no file, or a file changed after the baseline with no passed record. |
| `deprecated` | A criterion that starts with `deprecated:`. |

Bee computes the state at each read and does not store it. The business data
(`criteria`, `result`, `risk`, `expect`) comes only from an approved cell or a
decision. The other fields can also come from the report of a worker or a
verifier.

The token of a change is `<feature>/<behavior>@<rev>`. A changed expectation
uses `@<old rev>><new rev>`. A `rev` is a digest of the business data. A decision that
names it allows that one change.

`feature_map.write` in `.bee/config.json` is `auto` (default) or `off`. With
`off` bee shows the same actions and writes nothing.

### Verify commands and results

| Command | Effect |
|---|---|
| `bee verify map [--cell <id>] [--proposal <file>] [--apply]` | Shows the map actions, states and gaps. Writes only with `--apply`. |
| `bee verify impact [--stage quick\|affected\|full] [--base <ref>]` | Prints the plan. Runs nothing and writes nothing. |
| `bee verify quick` | Runs the selected cheap checks in the present checkout. |
| `bee verify affected --base <ref> [--request-id <id>]` | Runs the missing duties on the committed candidate. It runs the tests of `bee test --affected` and writes the same record. |
| `bee verify full` | Runs each check of each page, and `drive --full` for the pages with no block. |
| `bee verify upkeep` | Reads the map and the newest full result. Writes nothing. |

| Result | Meaning |
|---|---|
| `local_pass`, `local_incomplete`, `local_fail` | Quick. A local result, never an acceptance. |
| `verified`, `rejected`, `unverified` | Affected and full. |
| `clean`, `regression`, `changes_needed` | Upkeep. |

- When the full suite is only the fallback of the test selection, affected does
  not start it. The duty `tests` is then missing with
  `full_suite_not_requested`. `--with-full-tests <reason>` starts it.
- A cap stores the open duties in `trace.verify` and says that the result is
  local.

## The six steps

| Step | Who | Necessary output |
|---|---|---|
| 1. Fix the request | The leader | The goal, the scope, the criteria revision and one result that a person can observe for each criterion id. Solve each contradiction before the code. |
| 2. Plan the verification | A Verifier who does not write the code | The journeys, the probable failures, the test data and the necessary contracts, from the original request. The Verifier stores the expected results before they see the code. |
| 3. Do the work | The coding agent | The change in a worktree, the commit, the start procedure and the open risks. The agent runs the quick check and lists the open duties. The agent does not give itself a `verified` result. |
| 4. Verify | The Verifier and the runner | The exact build in a clean environment, one run of the plan, the actual results and the evidence for each criterion. |
| 5. Decide | The leader | `verified`, `rejected` or `unverified` from the trusted runner, after a check of the CI result and the version. |
| 6. Accept and release | A person with that right in the project | The UAT decision, the release conditions, a gradual start, the monitoring and the decision to keep or to remove the change. |

- **A wrong result.** The Verifier sends these items to the coding agent: the
  criterion id, the way to repeat the failure, the expected result, the actual
  result and the evidence. After the fix, run the failed case and the affected
  journeys on the new commit. When the budget ends, keep the state and tell the
  leader.
- **A changed requirement.** Only the owner changes it. Show them the exact
  difference and record the reason and who asked for it after their own answer.
  Lock the plan again. Do not change an expected result to get a pass. If the test is wrong,
  the Verifier repairs it with a record and runs it again.
- **A missing environment.** Name the missing data, service or permission. Do
  not replace the part under acceptance with a mock and then report a pass.

## Journeys first

A journey is an end-to-end run through the real entry of the user: web, CLI,
API, bot or worker. It is the proof before the merge for a criterion that needs
it, not the default for each change. Each important criterion needs one result
that the user or a consumer system can check. One journey can prove many
criteria. Add failure cases for their real effect, for example a double request,
lost data or a wrong permission.

| Type of change | How to verify |
|---|---|
| Web | Sign in with the correct rights, use the interface, reload and read the stored result. A picture of a "Success" button alone is not sufficient. |
| API, CLI or worker | Call the public interface, or put an event into a test queue. Check the external result, the state after the run and the number of real effects. |
| Bug fix | Repeat the bug on the faulty build if you can, and keep the failure evidence. Run the same scenario on the fixed build. Add a regression case with an id for the bug to the journey or to the contract only when no existing case would fail for this bug. If you cannot repeat the bug, record the limit and the part that you did not prove. |
| Refactor with the same behavior | Run the existing journeys that the change affects. Do not add a test because you made a new class. When the change moves stored data, also let the new build read a store that the old build wrote. Keep the old build in the harness for that journey. |
| Document, research or plan | Verify the delivered document, its sources and its content criteria. When you plan, record why a journey does not apply. |

Run the affected journeys before the merge. Before a release, run the core
journeys of the project on the exact release build. If you do not know the
affected area, name the gap; the result is then `unverified`. Use separate data
for each run. For an
external service, use its real sandbox if one exists. Record each simulated
boundary and each part that you did not verify.

## Contract tests

A contract test checks the input, output, errors and side effects of a real
interface. Add one only when all three conditions are true.

1. **Impact.** A wrong result causes important harm to a user, to data or to a
   decision of the system.
2. **Complexity.** The rules, states or combinations are too many to check fully
   with journeys.
3. **Stable interface.** You can describe the input, output, errors and side
   effects without the code.

Do not check internal function names, call counts or call order. Do not give an
internal test a new name to keep it. Do not make a second suite that repeats the
journeys.

## Verdicts

| Situation | Decision |
|---|---|
| A confirmed failure on the exact build: wrong behavior, or a required CI check fails on that build | `rejected`. Return it for a fix and give the failure evidence. |
| Evidence is missing, the commit or the criteria revision is wrong, only a self-report exists, CI is missing or cancelled, the environment fails or a required case does not run | `unverified`. Do not let it pass. Record the cause and the next step. |
| Each required criterion passes on the exact build, the evidence is valid, the required checks pass and no blocking fault remains | `verified`. Go to the approval step. |

- A confirmed failure together with missing evidence gives `rejected`. List both.
- The verdict lists each entry point of `scope` as `passed`, `failed`, `missing`
  or `skipped`. `skipped` is only for `out_of_scope` and carries its reason.
- A changed file that matches no `paths` is in `unplanned_files`. Files in
  `.bee/` do not count, except `.bee/verify/`, and harness files do not count.
  A changed submodule counts, whatever the git settings say.
- The locked harness files replace the files of the build. The verdict lists
  each replaced or removed one in `harness_replaced`, and the report names it.
  Read that list: a product file there was not the one that ran.
- A `pass` from a run of another acceptance policy does not count; run again.
  A stored failure stays a failure.

### New reasons

| Reason | Cause |
|---|---|
| `case_no_evidence` | A `pass` has no kept evidence file that is not empty. |
| `read_back_missing` | A write criterion has no valid read-back file. |
| `state_not_reset` | The journey could not reset the state before the case. |
| `policy_changed` | The pass or the verdict comes from another policy. |
| `scope_not_planned` | A changed file matches no `paths` of `scope`. |
| `duty_missing` | A duty of the map has no case in the plan and no passed `bee verify affected` result of this commit. |
| `duty_failed` | A `bee verify affected` run of this commit shows a confirmed failure. The verdict is `rejected`. |
| `map_gap` | A gap of the map is open, and one page or more has a block. |
| `scope_unreadable` | Bee cannot compare `base` with the build. |
| `limit_reached` | The run passed a limit of `acceptance.limits`. |
| `not_reclaimed` | A scratch folder stays. No case of that run passes. |
| `too_many_runs` | `run` refuses because `max_runs` live runs exist. |

- A skipped case, or a run with zero cases, is not a pass.
- A case that passes and fails on the same build gives `unverified`. Keep both
  runs and find the cause. Do not run it again until it passes and then drop the
  history. An empty commit does not clear this state. Only a changed build or a
  new criteria revision clears it. A lock that only adds does not, and a lock
  that changes proof is for the owner to confirm with `--reason` and
  `--approved-by`. You may end with `unverified` and the list of what is missing.
- Accept evidence only from the registered runner, or from a new independent run
  by the leader.
- A late result for an old commit goes into the history only.
- Keep four states apart: the run, the verification, the UAT decision and the
  release. A verified build with an open UAT is not ready for release.
- UAT `accepted` needs an approval that the user gave for that goal, task and
  build. An automatic approval does not count.

## Task template

```text
User goal and scope
Project, task, request version and budget
Criterion AC-01: Given <condition>, when <action>, then you can observe <result>
Criterion AC-02: When <error> occurs, the system must <...> and must not <...>
Journeys, test data and how to read the result after the action
Contract to check and why it meets all three conditions, or "not applicable"
Implementer, independent Verifier and approver if necessary
Necessary evidence for each AC, build, environment and CI
Off switch, metric, alert threshold, owner and recovery, or "not given" for each
Result as Done / Proof / Left / Where
```

## Acceptance plan file

The Verifier writes this file before the code, from the task. When the task needs
a new interface, the plan fixes its name and output form, and the coding agent
builds that form.

```json
{"schema":"bee-acceptance-plan/1","request_id":"r1","project":"p","goal_id":"g","task_id":"t","feature":"approve",
 "profile":"code","goal":"one sentence for the user","author":"verifier-1",
 "criteria":[{"criterion_id":"AC-01","text":"expected result","required":true,"evidence_kind":"e2e","cases":["approve-list","approve-detail"],"read_back":true}],
 "scope":[
  {"feature":"approve","paths":["src/review/**"],"entry_points":[
   {"id":"list","line":"Approve button in the list","cases":["approve-list"]},
   {"id":"detail","line":"Approve button on the detail page","cases":["approve-detail"]}]},
  {"paths":["docs/**"],"no_effect":"text only, no program reads it"}],
 "harness":["journeys"],
 "journeys":[{"id":"J1","command":"bash journeys/approve.sh","covers":["AC-01"],"timeout_secs":120}],
 "ci":{"required":true,"checks":["CI"]},
 "uat_required":true,
 "e2e_not_applicable":null,
 "rollout":{"off_switch":"","metric":"","alert":"","owner":"","recovery":""}}
```

- `profile` is one of `research`, `audit`, `plan`, `code`, `bug`, `docs`,
  `deploy`, `maintenance` and `investigation`.
- `evidence_kind` is `e2e`, `contract` or `artifact`. `artifact` is legal only
  with the profile `docs`, `research`, `plan`, `audit` or `investigation`.
- A `contract` criterion also has
  `"contract_reason":{"impact":"","complexity":"","stable_interface":""}`. Write
  text in all three.
- Each `e2e` or `contract` criterion has one case or more, and one journey or
  more that covers it. A case id occurs once in the plan. An `artifact`
  criterion needs no case. A new lock refuses `read_back` on it and a journey
  that covers it, because no run is read for it: use `contract` or `e2e` for
  that proof. A stored plan still loads.
- `bee verdict decide` does not supply the evidence of an `artifact` criterion
  that has no case. The reviewer sends it with `bee verdict check`: the evidence
  reference is `artifact:<path>@<sha256>` and the executor is `reviewer`.
- A refactor uses `code` when the user must accept the change, for example a
  change of stored data. In other conditions it uses `maintenance`.
- A project with no CI check has no `ci` block, or `"required": false`.
- A plan with no journey has text in `e2e_not_applicable`.
- `harness` lists the files or folders of the journeys, relative to the project
  root. A plan with a journey lists one path or more. Each path exists at the
  lock and stays in the project. Bee keeps a copy, and the runner uses that
  copy.
- `feature`, `ci`, `rollout` and `e2e_not_applicable` are optional. The default
  of `uat_required` is `true` for `code`, `bug` and `deploy`, and `false` for
  the other profiles.
- A lock with changed content needs `--reason` and `--approved-by` from the
  owner, after they saw the exact difference, except a lock that only adds proof. It gives a new criteria revision. Runs of older
  revisions then do not count. After the first submitted build, the user must
  also approve the context gate of the feature again. Until then each verdict
  is `unverified`. The name in `--approved-by` is a claim and no approval
  of the owner. The
  same holds for a lock that gives a base to a plan that had none, also when it
  changes nothing else.

### Scope and entry points

`scope` links the plan to the feature map of the project. The map stays the
only source. An older plan without `scope` still loads, and relocking it
unchanged stays `unchanged`.

- A new lock with the profile `code`, `bug` or `deploy` and one journey or more
  needs `scope`. Without it the lock stops with exit 2, kind `invalid_plan`.
- A scope item is `{"feature","paths","entry_points"}` or
  `{"paths","no_effect"}`. `paths` has one glob or more. `**` crosses folders
  and `*` does not.
- An entry point has an `id` that is unique in its feature, and exactly one of
  `cases` or `out_of_scope` with the reason. Each case exists in the plan and
  belongs to a required criterion. Each feature item has at least one entry
  point with cases.
- The feature page is `.bee/verify/verify-app/features/<feature>.md`. When it
  exists, each list item below the heading that starts with `How to get to it`
  must contain the `line` of one entry point of its own, and `line` is
  necessary. Bee ignores case and joins wrapped lines and repeated spaces. If
  an item has none, the lock is `invalid_plan` and quotes the item. No page is
  not an error; the verdict then says `mapped: false`.
- The first lock stores `base`, the HEAD commit of the project, and later locks
  keep it. An older plan that gets `scope` before a build is submitted stores
  the HEAD of that lock. After a submit it needs `--base <commit>`. A lock with
  `--base` needs `--reason` and `--approved-by` from the owner and is refused
  when `base` exists.
- Bee compares from the merge base of `base` and the build. A build on a branch
  that is older than `base` thus shows all of its own changes. When the two have
  no common commit, or the merge base is the build itself, the reason is
  `scope_unreadable`.
- The verdict, the merge door in `enforce` and `bee verify affected` and `full`
  also compare with the trusted base: the merge base of the build and HEAD of
  the main checkout, joined with the merge base of the build and the default
  branch (`origin/HEAD`, else main, else master; the local branch first, then
  the remote-tracking ref when the local one is absent or holds the build). The
  base of the plan or of `--base` only adds to it. The upstream of a feature
  branch is never read.
- When the main checkout or the default branch already holds the build, bee
  takes the trusted base stored at its submit or decision. A row stores which
  bases came from the default branch, and such a base still counts after the
  merge. A row without that list counts for the default branch only when it was
  recorded with that branch as `target_branch`.
- With no base of the default branch the answer is `unverified` with
  `target_unreadable`. A project that works directly on main with no remote gets
  this answer, except from `bee verify full`, which accepts nothing. The way
  out: commit a new change on a branch that is not the default one and submit
  that commit; a second submit of the same build stores nothing. With no
  `origin/HEAD` and both main and master, the one that `origin` tracks alone is
  the default; else bee holds both and needs a base of
  each, so a name that gives none leaves `unverified`. For an unused branch or a
  default branch with another name, run `git remote set-head origin --auto`, or
  remove or rename the unused branch; a rename needs the remote-tracking name
  gone too.
- A part of a commit that is there and unclear is never read as absent: a file
  list, a page, the config, an expected file, a manifest or the changed files
  that git cannot read, that is no UTF-8, that does not parse (also a
  `Cargo.toml` or `package.json` with a dependency that bee cannot read
  reliably; a file that must stay broken needs another name on the default
  branch, such as `Cargo.toml.in`), or that is a link
  or a folder where a file belongs. So is a project whose place git cannot say
  (`core.bare`, `core.worktree`). The answer is `unverified` with
  `commit_unreadable`, the commit, the path and why. An unclear part of the
  default branch is repaired by a person on that branch; then make a new plan
  with a new request id. A store file that is
  there and unclear gives `store_unreadable` with its name. In a partial clone, bring
  the remote in reach and run again.
- A merge is judged by the same rule: the branch it goes to, HEAD of the main
  checkout, and the default branch. What that branch has ahead of the default
  one counts as a change of the build there.

### Read-back

A criterion about a write sets `"read_back": true`. Each `pass` line also names
`"read_back":"<file in the evidence folder>"`: a read-only view taken after the
write. The file is not empty, and its content differs from each file in
`evidence`.

A refused write leaves the state equal. The view after it can then be byte-equal
to a view before it that is also in `evidence`, and a right build gets
`read_back_missing`. Make the journey put a label or the time of the view in
each file.

### A lock that only adds

A lock that only adds proof needs nothing from the owner: no `--reason` and no
`--approved-by`. Its
event has `widened: true`. It counts only when each old criterion, journey,
harness file, CI rule and scope item is still there with equal content, and the
change is one of these: a new criterion with cases, new cases in a criterion, a
new journey, a new criterion in `covers`, a new harness path outside each old
one with no file at `base` and no match with a scope path, a new feature item, a
new entry point with cases, or an `out_of_scope` entry point that now has cases.
Each other change, also a new file in an old harness folder, a new `no_effect`
item or a new path in an old item, needs `--reason` and `--approved-by` from the
owner: show them the exact difference first.

## Journeys and result lines

The runner makes a clean detached worktree of the exact commit and writes the
locked harness files into it. Then it runs each journey command through the
shell. A journey that tests a built program builds it from that worktree.

| Variable | Content |
|---|---|
| `BEE_ACCEPTANCE_RESULTS` | The file to which the journey appends one JSON line for each case. |
| `BEE_ACCEPTANCE_EVIDENCE` | The directory for the evidence files. |
| `BEE_ACCEPTANCE_REVISION` | The commit under test. |
| `BEE_ACCEPTANCE_RUN_ID` | The id of the run. |

```json
{"case":"approve-list","outcome":"pass","expected":"one approval","actual":"one approval","evidence":["after.json"],"read_back":"stored.json","reproduce":"bash journeys/approve.sh"}
```

- `outcome` is `pass`, `fail` or `skip`.
- Write one line for each case that the plan names. A case with no line did not
  run. A case with two lines never passes.
- A `pass` counts only with an evidence file that is not empty and that bee
  kept. Each time a verdict is made or shown, bee compares the kept evidence
  and read-back files with the recorded sha256. A changed or missing file makes
  a `pass` missing with `dangling_evidence`; run the journeys again. A `fail`
  stays a failure.
- When the journey cannot reset the state, it writes
  `{"reset":"failed","after":"<case>","reason":"<text>"}`. Each case on a later
  line of the same journey is then missing, also a `fail`.
- Each case names its evidence. Bee does not keep a path that leaves the evidence
  folder, or a file that is not there. A `pass` that names one does not count:
  the criterion is missing with `dangling_evidence`, and also with
  `case_no_evidence` when no other file was kept. A `fail` stays a failure.
- A line for a case that the plan does not name proves nothing.
- Do not put secrets or personal data into logs or evidence.

## Scratch and limits

The runner puts the checkouts and temp files of one run in
`<temp>/bee-acceptance-<run_id>/`, records the owner of that folder in the
store, and sets `TMPDIR`, `TMP` and `TEMP` to it. It does not separate HOME,
the network or services; the journey does that.

- Optional config `acceptance.limits`: `max_entries`, `max_bytes`, `max_runs`
  and `evidence_max_bytes`, each a positive whole number. Without them bee
  measures and reports, and does not invent a limit.
- Past `max_entries` or `max_bytes`, bee stops the journey, starts no other
  journey and reclaims. With `max_runs` live runs, `run` refuses. Evidence over
  `evidence_max_bytes` is not stored.
- `bee verdict reclaim [--run-id <id>]` works in every mode and never takes a
  path. It reclaims only a folder that this store owns. With an id it refuses
  and changes nothing when the run is alive (`run_active`), the owner does not
  match (`not_owner`) or the folder is not the recorded one (`outside_scratch`).
- Each refusal of `bee verdict` in JSON has `next`: the correct way, or what is
  missing.

## Report form

The requester must know what is done, where the proof is and which risk remains.

| Heading | Content |
|---|---|
| Done | What the worker delivered, the decision, the UAT state and the release state. |
| Proof | For each criterion: the expected result, the actual result, the run id, the evidence paths and the way to repeat a failure. |
| Left | One clear sentence and one next step for each reason, never a code alone. For an open approval, the exact command. |
| Where | The project, the task, the commit, the test environment and the real evidence path. |

This example shows the form of a failure report. It is not a real run.

> **Done** — The worker delivered build B. Decision: **rejected**. Not released.
>
> **Proof** — Case E03 requires exactly one result. After the task resumed, the
> system made two results. Attached: the run id, the records before and after,
> and the link to the CI report of B.
>
> **Left** — Repair the double result. Then run E03 and the related journeys
> again on the new build.
>
> **Where** — The project, the task, the commit, the test environment and the
> evidence path.

## Release checklist

Before you open a feature, the release owner records these items: the on and off
switch, the trial group, the metric, the alert threshold, the observation time,
the person who gets the alert and the recovery method. A change that cannot use
a feature flag needs an equivalent method that you tested, for example a return
to the previous build. Do not give an agent the right to deploy.

| Time | Conditions and actions |
|---|---|
| Before you switch on | Test the on state and the off state in an isolated environment. Make sure that the old flow works after you switch off. For a data change, test the recovery or the data correction first. |
| Limited start | Open the feature to the trial project only. Count false accepts, false blocks, verification time and runner errors. Compare with the same group of tasks in the old mode. |
| You find a fault | One proven false accept, or one pass with a failed required CI check, is sufficient to stop the expansion. Switch the new policy off, keep the logs, examine the related tasks and tell the owner. |
| After you switch off | Verify the old flow again. Withdraw each wrong decision. Set the affected tasks back to not verified, and repair the written data separately. A feature flag does not undo data. |

## Commands

All commands accept `--json`. The records of a planned request are in the `.bee/`
of the main checkout, also when you work in a feature worktree.

| Command | Who | Effect |
|---|---|---|
| `bee verdict plan lock --file <plan> [--reason <text> --approved-by <name>]` | Verifier | Stores the plan and the journey files before the code. |
| `bee verdict submit --request-id <id> --revision <commit> --worker <name>` | Coding agent | Names the current candidate build. It proves nothing. |
| `bee verdict run --request-id <id> [--revision <commit>]` | Verifier | Runs each journey of the latest plan and records one run. |
| `bee verdict decide --request-id <id> [--event-id <id>]` | Leader | Decides from the newest run and prints `bee-verdict/1`. |
| `bee verdict check --request <file>` | Leader | For a request id with a plan, the plan supplies the criteria. The evidence ref is `acceptance-run:<run_id>@<sha>`. |
| `bee verdict show --request-id <id>` | Anyone | Prints the newest verdict of the current candidate. |
| `bee verdict revoke --request-id <id> --revision <commit> --reason <text> --by <name>` | Leader | Withdraws a wrong verdict. The old record stays. |
| `bee verdict report --request-id <id>` | Anyone | Prints the report with Done, Proof, Left, Where, each entry point and each unplanned file. |
| `bee verdict reclaim [--run-id <id>]` | Anyone | Removes the scratch of dead runs of this store and lists what it kept. |

With the mode `off`, `plan lock`, `submit`, `run` and `decide` stop with exit 2
and write nothing. `reclaim` works in every mode.
