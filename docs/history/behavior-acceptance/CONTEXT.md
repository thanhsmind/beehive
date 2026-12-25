# Behavior acceptance — Context

**Feature slug:** behavior-acceptance
**Date:** 2026-12-25
**Shaping session:** complete
**Scope:** Deep (acceptance decision, new runner, agent rules)
**Domain types:** RUN | READ
**Request:** waggledance corr beehive-testing-v2-20261225-2ff56ca4. The full request is `docs/history/behavior-acceptance/PRD.md`, verbatim.

## Feature Boundary

Bee can lock an acceptance plan before the code, run its user journeys on one exact build, and decide verified, rejected or unverified from that run only. In this repo the policy only observes. No CI job, no existing test and no other project changes.

## Locked Decisions

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | Extend `bee verdict`. Do not build a second verdict system, service or schedule. `bee-verdict/1` and `bee-verify-request/1` change only by added fields, added evidence kinds and added reason codes. | PRD sections 1 and 4; the r3 protocol is agreed with waggledance. |
| D2 | Config `acceptance.mode` is `off` (the default), `observe` or `enforce`. Off restores the old behavior and keeps every stored row readable. Observe records what the policy would do and never stops a merge. Enforce stops the merge. This repo is set to `observe`. Only the owner moves it to `enforce`. | PRD section 7, E06. |
| D3 | The Verifier writes the acceptance plan, and `bee verdict plan lock` stores it, before the code. A change to a locked plan needs a reason and the name of the approver, gives a new criteria revision, and makes all runs of older revisions count for nothing. A change after the first submitted build also needs the user: until the context gate of the feature is approved again by actor `user`, each verdict is `unverified` with `criteria_change_unconfirmed`. The lock keeps the bytes of the journey files, and the runner uses those bytes, not the files of the build under test. | PRD section 2. |
| D4 | A worker reports done with `bee verdict submit`. That names the current candidate build and proves nothing. A verdict on a build that is not the current candidate never becomes the current verdict. | E02, E04. |
| D5 | `bee verdict run` is the registered runner. It takes the journeys from the locked plan, checks out the exact commit in a clean detached worktree, and stores one run record with logs and a digest. A criterion passes only when each case that the plan names for it reports `pass` in that run. A `pass` with a dropped evidence path does not count: the criterion is missing with `dangling_evidence`. Open limit: a case that names no evidence at all still passes. | PRD section 4, E05. |
| D6 | A confirmed failure gives `rejected`. A missing case, a skipped case, zero cases, a runner error, a timeout, a wrong build or a wrong criteria revision gives `unverified`. A failure beside a gap gives `rejected` and lists both. | PRD section 4. |
| D7 | When one case both failed and passed on the same build and criteria revision, the verdict is `unverified` with `unstable_result`, and both runs are listed. Builds with the same git tree count as one build, so an empty commit clears nothing. A build with another tree or a new criteria revision is the only way out. | PRD section 4. |
| D8 | The four states stay apart in the verdict: run state, verification, acceptance (UAT) and release eligibility. A verified build with a pending UAT is not eligible. The verdict never deploys. | PRD sections 4 and 6. |
| D9 | `bee verdict revoke` withdraws a wrong verdict with a reason. The old row stays. The build counts as unverified until a later run. | PRD section 6. |
| D10 | An acceptance plan refuses the evidence kinds `unit`, `integration` and `coverage`. A `contract` criterion must state all three conditions of PRD section 3.2. A document task needs no journey but states why. | PRD section 3, P0-01. |
| D11 | The agent rules send new behavior work to the journey first, in every project that sets `acceptance.mode` to `observe` or `enforce`. With the mode off the old rules hold. Existing tests stay and CI stays as it is. | PRD section 9 wave 1; no other project changes. |
| D12 | The author of the journeys for E01 to E06 works from this file and PRD.md only, before the code exists, and is not the code worker. | PRD section 2. |
| D14 | The four sample tasks of P0-01 (feature, bug, refactor, document) are planned by a fresh agent that has only the new template. The new binary locks the four plans. | Plan review, two seats. |
| D13 | The web trial is prepared in this repo as an isolated sample application with a real browser. It is not proof about a real application project. | The task forbids changes to other projects. |

<!-- /bee:not-a-deferral -->

## Contract: acceptance-cli

This is the text that the journeys and the code both obey. All verbs take `--json`. All records of a planned request are in the `.bee/` of the main checkout, also when a verb runs in a feature worktree, so evidence stays when a worktree goes. There is one new append-only file, `.bee/verdict-events.jsonl`, with `kind` `plan`, `submit`, `run` or `revoke` and one `seq`. The files `verdicts.jsonl` and `verdict-criteria.jsonl` stay. The `.jsonl` files are tracked by git; `.bee/verdict-runs/` is not, so `report` says when an evidence file is not on this machine.

**Config.** `acceptance.mode`: `off`, `observe`, `enforce`. Absent is `off`. Any other value is an error that names the three words. With `off`, `plan lock`, `submit`, `run` and `decide` exit 2, print `{"error": ..., "kind": "acceptance_off"}` and write nothing. `show`, `report` and `revoke` still work. `check` acts exactly as r3.

**Plan file** `bee-acceptance-plan/1`:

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

- `evidence_kind` is `e2e`, `contract` or `artifact`. A `contract` criterion carries `"contract_reason":{"impact":"","complexity":"","stable_interface":""}`, all non-empty. `artifact` is legal only with profile docs, research, plan, audit or investigation.
- Each `e2e` and `contract` criterion has at least one case and at least one journey that covers it. Case ids are unique in the plan. An `artifact` criterion needs neither, and a plan with no journey needs a non-empty `e2e_not_applicable`.
- `harness` lists files or folders, relative to the root of the project, that hold the journeys. Each path must exist at the lock and stay inside the project. The lock stores a copy and the sha256 of each file under `.bee/verdict-plans/<request_id>/<criteria_revision>/`. A plan with a journey needs at least one harness path.
- `ci`, `rollout`, `feature` and `e2e_not_applicable` are optional. `uat_required` defaults to true for code, bug and deploy, and to false for the others.

**`bee verdict plan lock --file <plan> [--reason <text> --approved-by <name>]`** appends a `plan` event and prints `{schema, request_id, criteria_revision, plan_sha256, unchanged}`. First lock is revision 1. The same content is `unchanged: true` and writes nothing. Changed content without both flags exits 2 with kind `plan_change_needs_approval` and writes nothing. An invalid plan exits 2 with kind `invalid_plan` and `problems: [...]`.

**`bee verdict submit --request-id <id> --revision <commit> --worker <name>`** resolves the commit to a full sha, appends a `submit` event, and prints `{request_id, revision, seq, unchanged, verification:"unverified"}`. The newest submission is the current candidate. Submitting the current candidate again is `unchanged: true`. No plan gives exit 2, kind `no_plan`.

**`bee verdict run --request-id <id> [--revision <commit>]`** runs every journey of the latest plan on the current candidate, or on the named commit. Each command runs through the shell in a clean detached worktree. The runner first writes the locked harness files over the checkout and lists in `harness_replaced` each file that differed in the build. The commands get these variables: `BEE_ACCEPTANCE_RESULTS` (a file to append JSON lines to), `BEE_ACCEPTANCE_EVIDENCE` (a directory), `BEE_ACCEPTANCE_REVISION`, `BEE_ACCEPTANCE_RUN_ID`. A result line is `{"case":"resume-once","outcome":"pass|fail|skip","expected":"...","actual":"...","evidence":["file-in-evidence-dir"],"reproduce":"..."}`. The record is `.bee/verdict-runs/<run_id>/run.json` beside `<journey>.stdout.log`, `<journey>.stderr.log` and `evidence/`. One `run` event holds the digest of run.json. It prints the record. Exit 0 when a run was recorded, whatever its result; exit 2 for usage, no plan or no candidate.

- Run record keys: `schema` `bee-acceptance-run/1`, `run_id`, `request_id`, `project`, `task_id`, `revision`, `criteria_revision`, `executor` `runner:bee-acceptance`, `environment`, `started_at`, `finished_at`, `journeys` `[{id, exit_code, timed_out, duration_ms, stdout, stderr}]`, `cases` `[{case, criterion_id, journey_id, outcome, expected, actual, reproduce, evidence:[{path, sha256}]}]`.
- `cases` holds every case the plan names. One with no result line has outcome `not_run`. An unknown case id in the results is listed in `unknown_cases` and proves nothing. A case with more than one result line has outcome `conflict` and never passes. The record also has `tree` (the git tree hash) and `harness_replaced`. A word that looks like a secret is replaced before it is stored; line breaks and length of the other text stay. A journey that tests a built program builds it from its own checkout, so the program is the submitted build.

<!-- bee:not-a-deferral: the text states how the program works or what was seen, it promises no later work -->
**`bee verdict decide --request-id <id> [--event-id <id>]`** builds the request from the latest plan, the current candidate and the newest run of that build and criteria revision, decides it through the same function as `check`, stores it and prints `bee-verdict/1`. The default event id is a digest of the candidate, the criteria revision, the run, the CI result and the UAT state, so a later CI result or approval gives a new verdict. The same event returns the stored verdict with `duplicate: true`. When that stored verdict is for a build that is no longer the candidate, the output is `unverified`, `stale: true`, with `superseded_candidate`. `decide` reads the uat gate itself.
<!-- /bee:not-a-deferral -->

**`bee verdict check`** on a request id that has a plan: evidence ref `acceptance-run:<run_id>@<sha>`, executor `runner:bee-acceptance`. The plan supplies the criteria, the CI block and the UAT rule. A `runs_file` in such a request is ignored. An optional `criteria_revision` in the request must equal the latest one. For an e2e or contract criterion no other evidence kind can pass. `verdict criteria lock` refuses such a request id.

**Added verdict fields:** `criteria_revision`, `current_candidate`, `release` `{state: "eligible"|"blocked", reasons: [...]}`, `history` `[{run_id, revision, criteria_revision, outcome}]`, `refused_results` `[{event_id, revision, run_id, reason}]` (results that came for another build), and per criterion `text`, `cases` `[{case, outcome, expected, actual, reproduce, evidence}]`.

**Added reason codes:** `case_not_run`, `case_skipped`, `case_failed`, `runner_error` (a non-zero exit with no failed case), `runner_timeout`, `wrong_criteria_revision`, `wrong_evidence_kind`, `superseded_candidate`, `no_candidate`, `unstable_result`, `conflicting_results`, `criteria_change_unconfirmed`, `run_record_changed`, `run_record_missing`, `revoked`. Release reasons: `not_verified`, `uat_pending`, `uat_declined`.

**UAT.** `accepted` on a planned request needs a human approval for exactly that goal, task and revision, and a `confirmation_ref` `gate:uat:<feature>` that names an approved uat gate whose recorded actor is `user`. The actor comes from the workflow record of the feature; an absent record or actor is a refusal. An auto approval never counts.

**`bee verdict show`** returns the newest verdict of the current candidate. With a candidate and no verdict it prints an `unverified` verdict with `evidence_missing`, exit 0. A revoked verdict shows `unverified` with `revoked`.

**`bee verdict revoke --request-id <id> --revision <commit> --reason <text> --by <name>`** appends a `revoke` event.

**`bee verdict report --request-id <id>`** prints Markdown with the four headings Done, Proof, Left, Where. Proof names, for each criterion, the expected and actual text, the run id, the evidence paths and the way to repeat a failure. Done states the decision, the UAT state and the release state apart. Left gives one plain sentence and one next step for each reason, never a bare code, and the exact command for a pending approval. A result that came for another build is named: which build it proves and that it does not count for the candidate. With `--json` the same text is in `report`.

**Merge door.** `bee worktree merge` finds the latest plan whose `feature` is the feature of the worktree. Observe looks before the old doors run. It appends one audit row, kind `merge`, that starts with `acceptance observe:` and names the verification, the reasons, the head and the result of the old doors, also when an old door refuses the merge. It prints one line that says `would pass` or `would block`, why, and the report command. In observe nothing about this door can stop a merge; a row that cannot be written is a warning. Enforce refuses with `WORKTREE_MERGE_ACCEPTANCE` unless the current verdict is verified on exactly the head of the worktree. It runs after the old doors and refuses when the worktree, the head or the store cannot be read. No plan is refused in enforce and recorded in observe.

**Figures.** The journey script computes, for its labelled builds, false accepts and false blocks as numerator and denominator for the old and the new policy, environment errors apart, unstable cases, and median and p95 of the seconds from submit to verdict. A figure with denominator zero or with no source is `not measured`.

## Limits that the report must state

- Bee and the worker run as one system user. The digest and the write guard catch an edit of a run record. They do not stop a process that writes both the record and the index row.
- `bee gate` takes `--actor user` as its default, so the record says that a user approval was entered, not that a person typed it.
- `bee` cannot prove who wrote a plan. The dispatch record shows the worker, and D12 keeps the roles apart.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/verdict-protocol.md | unverified | the present decision rules and the surprises |
| docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md | suspect | the CI decision and the merge door pattern |
| docs/knowledge/areas/workflow-state/deep-verify.md | suspect | affected tests and the one-tester rule |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs` | the verbs and the one decision path |
| `packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs` | evidence resolution and the detached worktree |
| `packages/bee-rs/crates/bee/src/verbs/verdict/store.rs` | locks, duplicates and late results |
| `packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs` | the off, observe, enforce door to copy |
| `packages/bee-rs/crates/bee/tests/verdict_protocol.rs` | the contract fixtures F01 to F15 |
| `.bee/verify/verify-app/control-bee` | the sandbox driver for journeys |

## Baseline (measured 2026-12-25 on 54f807260, before any change)

| Item | Value | Source |
|---|---|---|
| Branch protection on main | none | `gh api repos/{owner}/{repo}/branches/main/protection`: 404 |
| Scheduled CI on main | red: 7 clippy findings with Rust 1.101; this machine has 1.100.1 | run 51712557245 |
| False accept and false block rate of the old policy | not measured | no labelled set existed |
