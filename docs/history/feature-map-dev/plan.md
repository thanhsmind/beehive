---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Feature map as the source of verification

## Summary

An agent that changes a small thing proves it with one cheap real command. The feature map of the project selects that command, and an end-to-end run waits for the time before the merge, when the map, a serious risk or the project asks for it. Nothing that was not run counts as proven. The same plan serves the command, the worker prompt, the cap and the verdict.

Mode: `high-risk` — 3 risk flags: public-contracts, covered-contract-change, multi-domain.
Why this is the least workflow that protects the work: the change decides which build passes, so one independent person writes the proof first.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the owner fixed the shape; the code extends the page reader, the test selection and the runner that exist.
tutorial skipped: the table Commands of the contract is the page of the caller.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: fmd-1, fmd-7, fmd-8
- D2: see CONTEXT.md. Cells: fmd-1, fmd-3, fmd-8
- D3: see CONTEXT.md. Cells: fmd-2, fmd-7, fmd-8
- D4: see CONTEXT.md. Cells: fmd-2, fmd-5, fmd-7, fmd-8
- D5: see CONTEXT.md. Cells: fmd-1, fmd-8
- D6: see CONTEXT.md. Cells: fmd-2, fmd-8
- D7: see CONTEXT.md. Cells: fmd-2, fmd-4, fmd-8
- D8: see CONTEXT.md. Cells: fmd-1, fmd-2, fmd-8
- D9: see CONTEXT.md. Cells: fmd-2, fmd-7, fmd-8
- D10: see CONTEXT.md. Cells: fmd-1, fmd-8
- D11: see CONTEXT.md. Cells: fmd-3, fmd-8
- D12: see CONTEXT.md. Cells: fmd-4, fmd-7, fmd-8
- D13: see CONTEXT.md. Cells: fmd-4, fmd-5, fmd-8
- D14: see CONTEXT.md. Cells: fmd-3, fmd-5, fmd-8
- D15: see CONTEXT.md. Cells: fmd-5, fmd-8
- D16: see CONTEXT.md. Cells: fmd-6, fmd-8

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The worker prompt sends each user-facing change to the fast drive. | read | packages/bee/prompts/worker-cell.md:92 | targeted fast drive. Inspect the result and confirm writes through a second, |
| 2 | The verify skill calls the fast drive the proof of a change. | read | skills/bee-verifying/SKILL.md:160 | **The FAST drive is what proves a user-facing change.** A worker runs it for |
| 3 | A project with no test map runs the full suite in affected. | read | packages/bee-rs/crates/bee/src/verbs/test_impact.rs:39 | Ok(None) => return full("the project has no test_impact map".to_string()), |
| 4 | The page reader ignores a fence, so a block does not change an entry point. | read | packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs:232 | if fenced { |
| 5 | The runner has one function for a process group with a limit. | read | packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs:217 | fn execute(mut command: Command, limit: Duration, scratch: &mut Scratch, meter: &mut Meter) -> std::io::Result<Ended> { |
| 6 | The worker template takes only names of one list. | read | packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs:99 | fn supported_vars_for(name: &str) -> Option<&'static [&'static str]> { |

## Discovery

- main at b77249fe2 has the locked plan, the scope with the page items, the runner with its scratch folder, the limits and the reclaim, the test selection and the modes.
- The page has no machine data for a check, a cost or a dependency. Nothing links a changed file to a page.
- The prompts of the implementer, the skill bee-verifying and the doctrine of the leader order a drive for each user-facing change.

## Approach

One pure planner over the page data. Rejected: a second map in JSON, because the owner wants one map in place. A verb that calls `drive --fast`, because its name says nothing about its cost. An own checkout for affected, because a clone and an install cost more than a clean checkout of the candidate that exists.

## Waves

fmd-1, fmd-5 and fmd-6 together. Then fmd-2 and fmd-3 together. Then fmd-4, then fmd-7, then fmd-8, because it checks all of them.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "fmd-1 to fmd-4"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "fmd-6 before the code, fmd-8 after it"
  },
  {
   "stage": "agent-prompts",
   "classification": "required",
   "role": "docs",
   "reason": "fmd-5, and fmd-7 before the tester"
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the contract before the build"
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Component | Risk | Lands in | Proof |
|---|---|---|---|
| A missing check that looks like a pass | HIGH | fmd-2, fmd-4 | negative cases of the matrix |
| A quick run that starts a stack | HIGH | fmd-1, fmd-2 | marker files and the process view |
| Reclaim of a scratch folder | HIGH | fmd-2 | bait folders stay byte-equal |
| Prompt text | MEDIUM | fmd-5 | rendered prompts and live agents, before and after |

## Shape

One slice.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| fmd-1 | Plan the verification of a change from the feature map, and show it with bee verify impact | packages/bee-rs/crates/bee/src/verbs/verify/mod.rs, packages/bee-rs/crates/bee/src/verbs/verify/map.rs, packages/bee-rs/crates/bee/src/verbs/verify/packages.rs | — | bee verify impact names each hit behavior with the reason direct, dependency or consumer, each selected and each deferred check with its reason, and each gap | contract cases and matrix run |
| fmd-2 | Run quick, affected and full from the one plan, and report what ran and what is missing | packages/bee-rs/crates/bee/src/verbs/verify/run.rs, packages/bee-rs/crates/bee/src/verbs/verify/judge.rs, packages/bee-rs/crates/bee/src/verbs/verify/snapshot.rs | fmd-1 | quick runs the real list command on sample data, compares the value and the old text, and starts no install, clone, worker or end-to-end run | contract cases and matrix run |
| fmd-3 | Give each worker its part of the map, and keep a cap a local result | packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs | fmd-1, fmd-5 | The rendered prompt of a code cell has the stage quick, its checks with what to observe, and what waits for the verifier; that of a test cell has the stage affected | contract cases and matrix run |
| fmd-4 | Hold a verdict to the duties of the map | packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs, packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs, packages/bee-rs/crates/bee/src/verbs/verdict/report.rs | fmd-2, fmd-3 | With two behaviors hit and one covered, the verdict is unverified and names the other one | contract cases and matrix run |
| fmd-5 | Send each role to the cheapest real check in DEV and move end-to-end proof before the merge | packages/bee/*, skills/*, expertise/* | — | No default text sends DEV to a drive, an end-to-end run, a new stack or a full suite | text parity tests and rendered prompts |
| fmd-6 | Write the H33 to H44 matrix from the contract, before the code | .bee/tmp/fm/matrix/* | — | run-matrix takes the program and an output folder and prints one line for each case | contract cases and matrix run |
| fmd-7 | Write the durable knowledge and give this repo its own map data | docs/knowledge/*, docs/config-reference.md, docs/handbook/* | fmd-1, fmd-2, fmd-3, fmd-4, fmd-5 | bee knowledge check is clean for the changed concepts | text parity tests and rendered prompts |
| fmd-8 | Verify the built program against the matrix on projects outside this repo | .bee/tmp/fm/matrix/*, packages/bee-rs/crates/bee/tests/verify_contract.rs | fmd-1, fmd-2, fmd-3, fmd-4, fmd-5, fmd-6, fmd-7 | Each case H33 to H44 has a result with evidence on the built program | contract cases and matrix run |

```json
[
 {
  "id": "fmd-1",
  "feature": "feature-map-dev",
  "title": "Plan the verification of a change from the feature map, and show it with bee verify impact",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D5",
   "D8",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/map.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/packages.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/cost.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/config.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/main.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   ".bee/config.json"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   ".bee/tmp/fm/matrix-brief.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable",
   "bee-principle-boundary-discipline"
  ],
  "action": "Build the read-only half of the contract verify-v33 in CONTEXT.md, exactly as written there: Map block, Project config, Plan, Cost scan (the static part), the commands `impact` and `upkeep`, and the item and result types of `bee-verify/1`. New module verbs/verify/: map.rs parses a page into typed data at the edge; packages.rs makes the package graph; cost.rs classifies a command; plan.rs is the pure planner over parsed values (changed files, map at base and at candidate, graph, config, stage) with no git and no process; mod.rs is the thin shell and the command. Reuse `Glob`, `page_items` and `git` of verdict/scope.rs and `changed_files`, `select` and `is_code_path` of test_impact.rs by a wider visibility or a small move; do not copy them. Read the pages of the base with git show. Expose `plan_for` for the cells that follow: the runner, the cap, the prompt and the verdict call it. Register the verb group `verify` in the router and the registry in the same way as `verdict`; `quick`, `affected` and `full` come with the next cell, so do not register a command that does nothing. Add narrow contract cases in tests/verify_contract.rs and its row in config test_impact. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "An agent that edits one JSON field cannot ask the map which cheap check shows it, so the prompts send it to a drive that builds a whole stack.",
   "out_of_scope": [
    "Running a check (fmd-2)",
    "Cap, prompt, verdict (fmd-3, fmd-4)",
    "Prompt and skill texts (fmd-5)"
   ],
   "truths": [
    "bee verify impact names each hit behavior with the reason direct, dependency or consumer, each selected and each deferred check with its reason, and each gap",
    "A shared package file reaches the behaviors of each consumer package, also at the second level, for a rename and a delete",
    "A script with a cheap name that starts a stack two levels down is not selected and the file and line are named",
    "A missing map, an invalid block or an unmapped code file is a named gap and never an empty list alone",
    "A weaker map in the same change keeps the duty of the base",
    "impact and upkeep write nothing"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No second map file, no copy of the glob, the page or the diff code",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "fmd-2",
  "feature": "feature-map-dev",
  "title": "Run quick, affected and full from the one plan, and report what ran and what is missing",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "fmd-1"
  ],
  "decisions": [
   "D3",
   "D4",
   "D6",
   "D7",
   "D8",
   "D9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/judge.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/snapshot.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/cost.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/upkeep.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/map.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_impact.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs",
   ".bee/tmp/fm/matrix-brief.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable",
   "bee-principle-make-operations-idempotent"
  ],
  "action": "Build the running half of the contract verify-v33 in CONTEXT.md, exactly as written there: the commands quick, affected and full, the judgement of `expect` and of result lines, the process view for `cost_exceeded`, the snapshot, the reuse, the storage, the conclusions, reasons, `next` and exit codes. Reuse the process group, the scratch folder, the owner record, limits, sweep, redaction and evidence code of verdict/runner.rs and scratch.rs, and the test selection and record of test_runner.rs, through functions that both callers use. Do not write a second runner. A check runs in the present checkout with a scratch TMPDIR; bee makes no clone and no install. Write owner.json before the scratch folder, so `bee verdict reclaim` handles a killed run. Each state that is not a real pass must be a separate value of a type, so that a new state cannot become a pass by default. Compare the planned list with the list that ran in one place that makes the conclusion. Extend tests/verify_contract.rs with narrow cases. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "Without a runner that knows the stage and the cost, quick is only advice, and a missing check looks like a pass.",
   "out_of_scope": [
    "Cap, prompt, verdict duties (fmd-3, fmd-4)",
    "Isolation of HOME, network or services"
   ],
   "truths": [
    "quick runs the real list command on sample data, compares the value and the old text, and starts no install, clone, worker or end-to-end run",
    "A wrong value fails; exit 0 with no expectation is unjudged and never a pass",
    "affected names each planned duty that did not run and is unverified; a confirmed failure is rejected",
    "The full suite does not start by itself when the project has no test map",
    "The same content reuses a result; one more edit does not",
    "After a cancel or a kill, reclaim leaves no scratch of the run and touches nothing else"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No second process runner, scratch type or verdict store",
    "No default that starts an end-to-end check in quick",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract --test verdict_acceptance_contract",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "fmd-3",
  "feature": "feature-map-dev",
  "title": "Give each worker its part of the map, and keep a cap a local result",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "fmd-1",
   "fmd-5"
  ],
  "decisions": [
   "D2",
   "D11",
   "D14"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/trace.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/brief.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
   "packages/bee-rs/crates/bee/src/herding/claude_session.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-single-source-of-truth"
  ],
  "action": "Build the parts Worker prompt and Cap of the contract verify-v33 in CONTEXT.md. fmd-5 put the empty variable `verify_plan` in the worker template. Fill it from `plan_for` with the files of the cell, for each transport that renders a worker prompt, so a resume, a second dispatch and another runtime get the same block. Put the text in verify/brief.rs. At the cap, make the plan of affected for the files that the cell changed, store `trace.verify` and print the one line. A plan that cannot be made is a named gap in the trace, never a refused cap. The record check of a `green:live` line that names a `bee-verify/1` record refuses as the contract says. Another cell changes the runner at the same time: do not edit run.rs, judge.rs, snapshot.rs or record.rs; read a record by its contract. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A worker that gets the whole map, or none, picks the expensive drive; and a green quick line looks like an accepted build.",
   "out_of_scope": [
    "The runner (fmd-2)",
    "The verdict and the merge door (fmd-4)",
    "Prompt wording outside the block"
   ],
   "truths": [
    "The rendered prompt of a code cell has the stage quick, its checks with what to observe, and what waits for the verifier; that of a test cell has the stage affected",
    "The block is limited to the files of the cell and to 12 items",
    "A cap after a green quick run shows acceptance unverified and the open duties",
    "A cap in a project with no map works as before and names the gap"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No new refusal of a cap except the false record",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract --test verification_contract_parity",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "fmd-4",
  "feature": "feature-map-dev",
  "title": "Hold a verdict to the duties of the map",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "fmd-2",
   "fmd-3"
  ],
  "decisions": [
   "D7",
   "D12",
   "D13"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/record.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/verify/plan.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable"
  ],
  "action": "Build the verdict and merge parts of the contract verify-v33 in CONTEXT.md: `duties` in the verdict of a locked plan, the reasons `duty_missing`, `duty_failed` and `map_gap`, the text of the report, the joint conclusion of `affected --request-id`, and the one line of the merge in the mode off. Compute the duties for the candidate commit when a verdict is made or shown, from the pages of that commit and of the base, so a stored verdict cannot hide a duty. A project whose pages have no block keeps its present verdict in each mode. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "A build can be verified today while the map says that a second entry point is affected and never ran.",
   "out_of_scope": [
    "New modes or a new default mode",
    "The DEV rule"
   ],
   "truths": [
    "With two behaviors hit and one covered, the verdict is unverified and names the other one",
    "A failed affected run of the same commit gives rejected although the journeys pass",
    "A map without data changes no verdict in off, observe or enforce",
    "The merge in off never stops because of a duty"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No changed meaning of a stored failure",
    "No weaker existing assertion",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract --test verify_contract --test verdict_protocol",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  }
 },
 {
  "id": "fmd-5",
  "feature": "feature-map-dev",
  "title": "Send each role to the cheapest real check in DEV and move end-to-end proof before the merge",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D4",
   "D13",
   "D14",
   "D15"
  ],
  "files": [
   "packages/bee/*",
   "skills/*",
   "expertise/*",
   "docs/handbook/*",
   "docs/03-workflow.md",
   "docs/history/behavior-acceptance/PRD.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/onboard/templates.rs",
   "packages/bee-rs/crates/bee/src/team_profiles/*",
   "packages/bee-rs/crates/bee/src/hooks/*",
   "packages/bee-rs/crates/bee/tests/instruction_laws.rs",
   "packages/bee-rs/crates/bee/tests/class_playbook_parity.rs",
   "packages/bee-rs/crates/bee/tests/verification_contract_parity.rs",
   "packages/bee-rs/crates/bee/tests/skill_triggers.rs",
   "packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs",
   "packages/bee-rs/crates/bee/tests/critical_signatures.rs"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "docs/history/feature-map-dev/PRD.md",
   ".bee/tmp/fm/prompt-brief.md",
   "packages/bee/prompts/worker-cell.md",
   "expertise/behavior-acceptance.md"
  ],
  "affects_skills": [
   "skills/bee-swarming",
   "skills/bee-planning",
   "skills/bee-tdd",
   "skills/bee-reviewing",
   "skills/bee-verifying",
   "skills/bee-verify-upkeep"
  ],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "action": "Read .bee/tmp/fm/prompt-brief.md in full: it holds the rule, each place to change and the checks. Change the sources only. The leader runs the regen for the rendered copies at the end of the wave, so do not run dev regen or onboard. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The prompts still send an implementer to the fast drive for each user-facing change, and that drive can start a whole stack.",
   "out_of_scope": [
    "Rust behavior other than embedded text and the empty template variable",
    "A new skill or principle",
    "The projects of users"
   ],
   "truths": [
    "No default text sends DEV to a drive, an end-to-end run, a new stack or a full suite",
    "The worker, tester and reviewer prompts carry the rule of their time once, with no line that conflicts",
    "The descriptions of bee-tdd, bee-planning and bee-swarming agree with the bodies",
    "A project rule that requires a check is named as binding",
    "The text parity tests are green, or red only for an old rendered copy that the report names"
   ],
   "artifacts": [
    {
     "path": "packages/bee/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No removal of an existing test, CI job or gate",
    "No weaker rule about data, permissions, secrets or irreversible actions",
    "No paste of the PRD into a prompt"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_text_unhobbled --test agents_block_render_parity --test class_playbook_parity --test instruction_laws --test pointer_integrity --test principle_index_parity --test repository_text_rules --test rule_index_parity --test skill_command_refs --test skill_triggers --test verb_doctrine_home --test verification_contract_parity",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": true
  },
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "fmd-6",
  "feature": "feature-map-dev",
  "title": "Write the H33 to H44 matrix from the contract, before the code",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [],
  "decisions": [
   "D16"
  ],
  "files": [
   ".bee/tmp/fm/matrix/*"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "docs/history/feature-map-dev/scenarios.json",
   ".bee/tmp/fm/matrix-brief.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "action": "You are the Verifier. Write the acceptance matrix for H33 to H44 and the program parts of P08, P09, P11 and P12 before the code exists. Never read the diff of a code cell. Read .bee/tmp/fm/matrix-brief.md in full: it gives the layout, the projects, the traps and the limits. Then run the matrix on the base program and keep that run as the before state. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The one who writes the code must not decide what counts as proof.",
   "out_of_scope": [
    "Product code",
    "Live agents: the leader runs those",
    "A check in commands.test or CI"
   ],
   "truths": [
    "run-matrix takes the program and an output folder and prints one line for each case",
    "Each of H33 to H44 is driven, or its agent part is listed with the reason",
    "The worker project has a correct build and a build that handles an event twice",
    "The base run is kept"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/fm/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No product file changes",
    "No expectation taken from the output of the program"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/tmp/fm/matrix/run-matrix --bee .bee/tmp/fm/bee-base --out /tmp/fmd-base",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 },
 {
  "id": "fmd-7",
  "feature": "feature-map-dev",
  "title": "Write the durable knowledge and give this repo its own map data",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [
   "fmd-1",
   "fmd-2",
   "fmd-3",
   "fmd-4",
   "fmd-5"
  ],
  "decisions": [
   "D1",
   "D3",
   "D4",
   "D9",
   "D12"
  ],
  "files": [
   "docs/knowledge/*",
   "docs/config-reference.md",
   "docs/handbook/*",
   "docs/codebase-overview.md",
   "docs/product-description/*",
   ".bee/verify/verify-app/*"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   "docs/config-reference.md",
   ".bee/verify/verify-app/features/README.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Run `bee knowledge consolidate --feature feature-map-dev` and write the deduped knowledge from the capped reports and the code: a concept for the plan and the stages under docs/knowledge/areas/verify-pipeline, and the changes in the verdict, cap and dispatch concepts. Document the `verify` config in docs/config-reference.md. Add `json bee-map` blocks to the pages of .bee/verify/verify-app that the changed code of this feature hits (at least cells-and-proof, orient-and-status and feature-gates), with commands that you ran with the built program, real expectations and measured cost; add one page for bee verify with the four sections. Run `bee verify upkeep` with the built program until these pages have no gap. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "The next session must find the rule without this chat, and this repository must use its own map.",
   "out_of_scope": [
    "Product code",
    "The core journeys"
   ],
   "truths": [
    "bee knowledge check is clean for the changed concepts",
    "bee verify impact on a file of the cells code selects a cheap check of this repo",
    "The config reference gives each key of verify with its default"
   ],
   "artifacts": [
    {
     "path": "docs/knowledge/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No claim without a source",
    "No expectation that was not observed"
   ],
   "open_choices": []
  },
  "verify": ".bee/bin/bee knowledge check",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 },
 {
  "id": "fmd-8",
  "feature": "feature-map-dev",
  "title": "Verify the built program against the matrix on projects outside this repo",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "fmd-1",
   "fmd-2",
   "fmd-3",
   "fmd-4",
   "fmd-5",
   "fmd-6",
   "fmd-7"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "D11",
   "D12",
   "D13",
   "D14",
   "D15",
   "D16"
  ],
  "files": [
   ".bee/tmp/fm/matrix/*",
   "packages/bee-rs/crates/bee/tests/verify_contract.rs"
  ],
  "read_first": [
   "docs/history/feature-map-dev/CONTEXT.md",
   ".bee/tmp/fm/matrix-brief.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "You are the independent tester of fmd-1 to fmd-5. Build the program of this worktree and run the matrix with it, and the matrix of harness-v32 in .bee/tmp/fm/matrix-v32 once, because H01 to H32 stay in force. Read the evidence of each case yourself, not only the pass line. Then attack: make the program start something expensive in quick, make it accept a false pass in affected, hide a duty, and make reclaim touch something foreign. Look at credible paths with a real effect only. Then run verify_contract and verdict_acceptance_contract once. If the proof is enough, add no test. A red result is [BLOCKED] with the case, expected, actual and the evidence path. Return one judge block for each of the cells fmd-1 to fmd-5. Do not edit product code. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place. Where the contract and the code cannot agree, stop and report; do not choose a weaker rule.",
  "must_haves": {
   "why": "No code cell certifies itself.",
   "out_of_scope": [
    "Live agents: the leader runs those",
    "The full suite"
   ],
   "truths": [
    "Each case H33 to H44 has a result with evidence on the built program",
    "H01 to H32 have no new red case",
    "Each code cell has one judge block"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/fm/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract verify-v33"
   ],
   "prohibitions": [
    "No product code change",
    "No changed expectation to reach a pass"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/tmp/fm/matrix/run-matrix --bee .bee/tmp/fm/bee-new --out /tmp/fmd-new",
  "trace": {
   "worker": null,
   "outcome": null,
   "files_changed": [],
   "deviations": [],
   "friction": null,
   "capped_at": null,
   "behavior_change": false
  }
 }
]
```

## Test matrix

The rows are H33 to H44 and P08 to P12 of the request; H01 to H32 run once more, because they stay in force. Pass when the verdict and the observation equal the ones the owner gave, on the built program and on sample projects outside this repo. P08 to P12 also run with live agents, before and after.

## Open Questions

(none)

## Out of scope

Merge to main, push, release, real user projects, isolation of HOME and network, a new schedule.
