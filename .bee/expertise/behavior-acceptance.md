# Behavior acceptance

Read this guide when `.bee/config.json` sets `acceptance.mode` to `observe` or
`enforce`. It tells each role how to prove the result that the user needs.

## Where to look

| Situation / goal | Entry |
|---|---|
| Find if these rules apply | When it applies |
| Find who does what | The six steps |
| Select the proof for a change | Journeys first |
| Decide about a contract test | Contract tests |
| Read or give a decision | Verdicts |
| Write a task | Task template |
| Write the acceptance plan | Acceptance plan file |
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

When this guide applies:

- Prove the result that the user needs. Do not write a test for each function,
  class or branch.
- Do not use `unit`, `integration` or `coverage` as acceptance evidence.
- Keep the existing tests and the CI jobs. Keep the build, type, lint,
  architecture and security checks.
- Repair an existing test that your change breaks. Do not remove it to get a
  pass.

## The six steps

| Step | Who | Necessary output |
|---|---|---|
| 1. Fix the request | The leader | The goal, the scope, the criteria revision and one result that a person can observe for each criterion id. Solve each contradiction before the code. |
| 2. Plan the verification | A Verifier who does not write the code | The journeys, the probable failures, the test data and the necessary contracts, from the original request. The Verifier stores the expected results before they see the code. |
| 3. Do the work | The coding agent | The change in a worktree, the commit, the start procedure and the open risks. The agent can try the change. The agent does not give itself a `verified` result. |
| 4. Verify | The Verifier and the runner | The exact build in a clean environment, one run of the plan, the actual results and the evidence for each criterion. |
| 5. Decide | The leader | `verified`, `rejected` or `unverified` from the trusted runner, after a check of the CI result and the version. |
| 6. Accept and release | A person with that right in the project | The UAT decision, the release conditions, a gradual start, the monitoring and the decision to keep or to remove the change. |

- **A wrong result.** The Verifier sends these items to the coding agent: the
  criterion id, the way to repeat the failure, the expected result, the actual
  result and the evidence. After the fix, run the failed case and the affected
  journeys on the new commit. When the budget ends, keep the state and tell the
  leader.
- **A changed requirement.** Record the reason and the approver. Lock the plan
  again. Do not change an expected result to get a pass. If the test is wrong,
  the Verifier repairs it with a record and runs it again.
- **A missing environment.** Name the missing data, service or permission. Do
  not replace the part under acceptance with a mock and then report a pass.

## Journeys first

A journey is an end-to-end run through the real entry of the user: web, CLI,
API, bot or worker. It is the default proof. Each important criterion needs one
result that the user or a consumer system can check. One journey can prove many
criteria. Add failure cases for their real effect, for example a double request,
lost data or a wrong permission.

| Type of change | How to verify |
|---|---|
| Web | Sign in with the correct rights, use the interface, reload and read the stored result. A picture of a "Success" button alone is not sufficient. |
| API, CLI or worker | Call the public interface, or put an event into a test queue. Check the external result, the state after the run and the number of real effects. |
| Bug fix | Repeat the bug on the faulty build if you can, and keep the failure evidence. Run the same scenario on the fixed build. Add one regression case to the journey or to the contract, with an id for the bug. If you cannot repeat the bug, record the limit and the part that you did not prove. |
| Refactor with the same behavior | Run the existing journeys that the change affects. Do not add a test because you made a new class. When the change moves stored data, also let the new build read a store that the old build wrote. Keep the old build in the harness for that journey. |
| Document, research or plan | Verify the delivered document, its sources and its content criteria. When you plan, record why a journey does not apply. |

Run the affected journeys on each change. Before a release, run the core
journeys of the project on the exact release build. If you do not know the
affected area, run all core journeys. Use separate data for each run. For an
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
- A skipped case, or a run with zero cases, is not a pass.
- A case that passes and fails on the same build gives `unverified`. Keep both
  runs and find the cause. Do not run it again until it passes and then drop the
  history. An empty commit does not clear this state. Only a changed build or a
  new criteria revision clears it.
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
{"schema":"bee-acceptance-plan/1","request_id":"r1","project":"p","goal_id":"g","task_id":"t","feature":"f",
 "profile":"code","goal":"one sentence for the user","author":"verifier-1",
 "criteria":[{"criterion_id":"AC-01","text":"expected result","required":true,"evidence_kind":"e2e","cases":["resume-once"]}],
 "harness":["journeys"],
 "journeys":[{"id":"J1","command":"bash journeys/resume.sh","covers":["AC-01"],"timeout_secs":120}],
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
  criterion needs no case and no journey.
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
- A lock with changed content needs `--reason` and `--approved-by`. It gives a
  new criteria revision. Runs of older revisions then do not count. After the first submitted
  build, the user must also approve the context gate of the feature again. Until
  then each verdict is `unverified`.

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
{"case":"resume-once","outcome":"pass","expected":"one result","actual":"one result","evidence":["after.json"],"reproduce":"bash journeys/resume.sh"}
```

- `outcome` is `pass`, `fail` or `skip`.
- Write one line for each case that the plan names. A case with no line did not
  run. A case with two lines never passes.
- Each case names its evidence, and a path that leaves the evidence folder fails
  the case.
- A line for a case that the plan does not name proves nothing.
- Do not put secrets or personal data into logs or evidence.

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
| `bee verdict report --request-id <id>` | Anyone | Prints the report with Done, Proof, Left and Where. |

With the mode `off`, `plan lock`, `submit`, `run` and `decide` stop with exit 2
and write nothing.
