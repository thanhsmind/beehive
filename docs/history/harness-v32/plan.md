---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Harness v3.2

## Summary

Every project that installs bee gets one policy for proof. Bee stops calling a build verified when the result was not shown, when an entry point did not run, or when the change reached code that nobody planned to check. A stopped run no longer leaves files, and bee can only remove what the run made. Agents stop making tests by default and stop reopening work for unlikely guesses. Existing tests and CI of a project stay.

Mode: `high-risk` — 4 risk flags: public-contracts, data-loss, covered-contract-change, multi-domain.
Why this is the least workflow that protects the work: the code changes who may delete files and which build passes, so one independent person writes the proof first.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the shape extends the present verdict module and adds two files to it.
tutorial skipped: the commands exist; one verb is new and its help is the tutorial.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: hv32-1, hv32-6, hv32-7
- D2: see CONTEXT.md. Cells: hv32-1, hv32-6
- D3: see CONTEXT.md. Cells: hv32-1, hv32-6
- D4: see CONTEXT.md. Cells: hv32-1, hv32-6
- D5: see CONTEXT.md. Cells: hv32-1, hv32-6
- D6: see CONTEXT.md. Cells: hv32-1, hv32-6
- D7: see CONTEXT.md. Cells: hv32-2, hv32-6, hv32-7
- D8: see CONTEXT.md. Cells: hv32-2, hv32-6
- D9: see CONTEXT.md. Cells: hv32-4, hv32-6, hv32-7
- D10: see CONTEXT.md. Cells: hv32-4, hv32-6, hv32-7
- D11: see CONTEXT.md. Cells: hv32-3, hv32-6
- D12: see CONTEXT.md. Cells: hv32-5, hv32-6
- D13: see CONTEXT.md. Cells: hv32-3

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A pass with no evidence counts today. | read | packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs:335 | CaseOutcome::Pass => {} |
| 2 | The runner owns a scratch folder that only a normal end removes. | read | packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs:128 | impl Drop for Scratch { |
| 3 | One git worktree helper serves the runner. | read | packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs:253 | pub(super) fn add(repo: &Path, sha: &str) -> Option<TempWorktree> { |
| 4 | A changed plan after the first build needs the user today, also when it only adds. | read | packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs:248 | fn criteria_unconfirmed(&self) -> bool { |
| 5 | The tester is ordered to add tests. | read | skills/bee-swarming/references/execute.md:105 | independently and adds the missing tests. One light tester serves one |
| 6 | The cap checks only the form of a live proof. | read | packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs:652 | if result == "green:live" && !proof_reason_names_evidence(&reason) => |

## Discovery

- main at 7c45c56b1 has the locked plan, the runner, three verdicts, the CI result, the merge door and the revoke. H02 to H08, H13, H14, H19, H20 and H30 have a mechanism already.
- The missing parts are D1 to D8 and D11. The prompts miss D9 and D10.
- The feature map has no stable id for an entry point. The plan quotes the list item instead, so the map format does not change.

## Approach

Extend the locked plan and the one decision path. Rejected: a map in JSON, because the pages are the source. A default limit on files, because the figure of this repo says nothing about another project. A test that searches the prompts for words, because the owner asks for observed behavior.

## Waves

hv32-1, hv32-3, hv32-4 and hv32-5 together. Then hv32-2, because it shares the runner with hv32-1. Then hv32-7. Then hv32-6, because it checks all of them.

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
   "reason": "hv32-1 to hv32-3"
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
   "reason": "hv32-5 before the code, hv32-6 after it"
  },
  {
   "stage": "agent-prompts",
   "classification": "required",
   "role": "docs",
   "reason": "hv32-4, and hv32-7 after the tester"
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
| Reclaim of a scratch folder | HIGH | hv32-2 | bait folders of another run and of a link stay byte-equal |
| Verdict rules | HIGH | hv32-1 | correct and faulty builds of three sample projects |
| Prompt text | MEDIUM | hv32-4 | rendered prompts and live agents, before and after |

## Shape

One slice.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| hv32-1 | Make the verdict refuse a pass that shows no result or misses an entry point | packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs, packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs | — | A pass line with no kept evidence never gives verified | judge verdict and matrix run |
| hv32-2 | Reclaim only what an acceptance run owns, and hold it to its limits | packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs, packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs, packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs | hv32-1 | After a kill -9 of bee, the next run or bee verdict reclaim leaves no scratch folder and no git worktree entry of the dead run | judge verdict and matrix run |
| hv32-3 | Refuse a live proof with no file, and let a tester cap without a new test | packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md | — | A test cell caps with green:live and an evidence path, with no new test file | judge verdict and matrix run |
| hv32-4 | Ask for proof of behavior, not for new tests, in every agent prompt | packages/bee/prompts/worker-cell.md, packages/bee/prompts/reviewer.md, packages/bee/LEADER.md | — | The rendered worker prompt of a code cell and of a test cell carries the short common rule and the rule of its role, once | text parity tests and rendered prompts |
| hv32-5 | Write the H01 to H32 matrix from the contract, before the code | .bee/tmp/hv/matrix/* | — | run-matrix takes the program and an output folder and prints one line for each case | judge verdict and matrix run |
| hv32-6 | Verify the built program against the matrix on projects outside this repo | .bee/tmp/hv/matrix/*, packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs | hv32-1, hv32-2, hv32-3, hv32-4, hv32-5, hv32-7 | Each case H01 to H32 has a result with evidence on the built program | judge verdict and matrix run |
| hv32-7 | Write the durable knowledge of the new policy | docs/knowledge/* | hv32-1, hv32-2, hv32-3, hv32-4 | bee knowledge check is clean for the changed concepts | text parity tests and rendered prompts |

```json
[
 {
  "id": "hv32-1",
  "feature": "harness-v32",
  "title": "Make the verdict refuse a pass that shows no result or misses an entry point",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/request.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/fixtures/verdict-acceptance/*",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable",
   "bee-principle-boundary-discipline"
  ],
  "action": "Implement these parts of the contract acceptance-v32 in CONTEXT.md, exactly as written there: Plan field scope, Lock that only adds, Verdict, Result lines, Policy. Put the scope type, its parse, the feature page check, the changed-file check and the only-adds comparison in the new file scope.rs, as pure functions over parsed values with a thin shell for git and files. The entry points: plan.rs `parse`, `lock`, `latest`; runner.rs `Collected::read`, `run`; acceptance.rs `Record::parse`, `from_run`, `assess`, `view`, `Ledger::criteria_unconfirmed`; report.rs `advice`, `markdown`; fields.rs `Reason`. The rule that a new lock of a code, bug or deploy plan needs scope is a rule of `lock`, not of `parse`, so stored plans still load. Treat the unplanned files as one more required result beside the CI result, so a confirmed failure still gives rejected. A failure in a run with an older policy still counts as a failure. The runner lifecycle, limits and reclaim are another cell. Change the fixtures and the existing cases that the contract forces. Add only narrow contract cases for the new public rules to verdict_acceptance_contract.rs. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "A build can be called verified today with no evidence, or with one of two entry points unproven, or when the change reached code that the plan never named.",
   "out_of_scope": [
    "Runner lifecycle, limits, reclaim (hv32-2)",
    "Agent prompts and guides (hv32-4)",
    "A second feature map or a page format change"
   ],
   "truths": [
    "A pass line with no kept evidence never gives verified",
    "A plan with two entry points and one that did not run gives unverified and names the missing one",
    "A changed file outside the planned paths gives unverified and is named; with a failed case it gives rejected",
    "A lock that only adds needs no approval; every weaker lock does",
    "A pass from an older policy shows policy_changed",
    "The contract test file is green"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No new verdict store, no schema rename, no removed field",
    "No weaker existing assertion that the contract does not force",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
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
  "id": "hv32-2",
  "feature": "harness-v32",
  "title": "Reclaim only what an acceptance run owns, and hold it to its limits",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "hv32-1"
  ],
  "decisions": [
   "D7",
   "D8"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "docs/knowledge/areas/workflow-state/verdict-protocol.md"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-operations-idempotent"
  ],
  "action": "Implement the part Runner of the contract acceptance-v32 in CONTEXT.md, exactly as written there: the one scratch folder for each run, owner.json in the store, TMPDIR for each journey, resources, limits, reclaim, the sweep at the start of a run, and `next` in each JSON refusal of bee verdict. Put the lifecycle in the new file scratch.rs: one type owns the folder, and the same drop path serves a normal end, an error and a reclaim, so there is one way to remove. Reuse the removal that `Scratch` and `TempWorktree` have now; do not add a second one. Decide ownership from the owner record, the pid with its start time, the marker file in the folder and `symlink_metadata`, before any write. Register the verb reclaim in the same registry as the other verdict verbs. A journey that leaves a process: end only a process group whose pid and start time equal the record. Count entries with a walk that does not follow links. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "A killed run leaves checkouts and temp files that nothing owns, and nothing stops a run that fills the disk.",
   "out_of_scope": [
    "Isolation of HOME, network or services",
    "The verify-app driver and the core journeys",
    "A schedule or a daemon"
   ],
   "truths": [
    "After a kill -9 of bee, the next run or bee verdict reclaim leaves no scratch folder and no git worktree entry of the dead run",
    "reclaim of a live run, a foreign run or a linked folder refuses, changes nothing and says the correct way",
    "A run that passes max_entries or max_bytes stops, reclaims and is unverified with limit_reached",
    "The record shows peak and left entries and bytes",
    "With no limits in the config bee only measures"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No option or field that takes a path to remove",
    "No removal by name pattern",
    "No limit value of this repo as a default",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract",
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
  "id": "hv32-3",
  "feature": "harness-v32",
  "title": "Refuse a live proof with no file, and let a tester cap without a new test",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D11",
   "D13"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Implement the part Cap of the contract acceptance-v32 in CONTEXT.md. Today `proof_reason_names_evidence` in finish_support.rs (line 652 region: `if result == \"green:live\" && !proof_reason_names_evidence(&reason)`) only looks at the form of the locator. When the scope reason has the form `<feature>@<entry> — <path>` and the path is not a URL, the file or folder must exist, resolved against the worktree of the cell and the main checkout, or as an absolute path. Every other form acts as before. Also D13: where the floor is green:red-first, a cell with the role test also accepts green:live (see `class_proof_floor`, `cell_proof_floor` and `proof_meets_floor` in finish_support.rs); correct the help text and every text in packages, skills and docs/handbook that gives the old floor, except the files of hv32-4. Use the refusal style of that file with a FIX part. Show the refusal and the accepted case with a real run of the built program in a throwaway repository under /tmp. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "A worker can write green:live with a path that was never made, and the cap accepts it.",
   "out_of_scope": [
    "The verdict module",
    "A check of the evidence content"
   ],
   "truths": [
    "A test cell caps with green:live and an evidence path, with no new test file",
    "A test cell of a bug fix with green:unit is still refused; the floor of each other cell stays",
    "A cap with green:live approve@list and a path that does not exist is refused and names the path",
    "The same line with a real file caps",
    "A green:live line of another form acts as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No change to other proof kinds",
    "No code comment"
   ],
   "open_choices": []
  },
  "verify": "bash .bee/verify/core/run-core --build --only K4 --out .bee/tmp/hv/k4",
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
  "id": "hv32-4",
  "feature": "harness-v32",
  "title": "Ask for proof of behavior, not for new tests, in every agent prompt",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [],
  "decisions": [
   "D9",
   "D10"
  ],
  "files": [
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/prompts/reviewer.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   ".bee/LEADER.md",
   ".bee/playbooks/leader-detail.md",
   "skills/bee-swarming/*",
   "skills/bee-planning/*",
   "skills/bee-tdd/SKILL.md",
   "skills/bee-principle-red-before-green/SKILL.md",
   "skills/bee-principle-subtract-before-you-add/SKILL.md",
   "skills/bee-principle-encode-lessons-in-structure/SKILL.md",
   "skills/bee-reviewing/*",
   "skills/bee-verifying/SKILL.md",
   "expertise/*",
   ".bee/expertise/*",
   ".bee/bin/prompts/*",
   ".claude/*",
   ".agents/*",
   "packages/bee-rs/crates/bee/src/*",
   "packages/bee-rs/crates/bee/tests/*",
   "docs/handbook/*",
   "docs/knowledge/*",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   "packages/bee/prompts/worker-cell.md",
   "skills/bee-swarming/references/execute.md",
   "expertise/behavior-acceptance.md"
  ],
  "affects_skills": [
   "skills/bee-swarming",
   "skills/bee-planning",
   "skills/bee-tdd",
   "skills/bee-reviewing"
  ],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "action": "Read .bee/tmp/hv/prompt-brief.md in full: it holds the exact rules, the places to change and the checks. Change the sources only. The leader runs the regen for the rendered copies at the end of the wave, so do not run dev regen or onboard. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "The prompts still order a tester to add the missing tests and tie each bug to a new test file, so an agent makes tests when proof already exists, and a reviewer can reopen work for an unlikely guess.",
   "out_of_scope": [
    "Rust behavior other than embedded prompt text",
    "A new skill, principle or prompt file",
    "The projects of users"
   ],
   "truths": [
    "The rendered worker prompt of a code cell and of a test cell carries the short common rule and the rule of its role, once",
    "No default text orders a new test when existing proof is enough",
    "A project rule that requires tests is named as binding",
    "The rule about unlikely risks has one full home and short pointers",
    "The text parity tests are green"
   ],
   "artifacts": [
    {
     "path": "packages/bee/prompts/worker-cell.md",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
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
  "id": "hv32-5",
  "feature": "harness-v32",
  "title": "Write the H01 to H32 matrix from the contract, before the code",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [],
  "decisions": [
   "D12"
  ],
  "files": [
   ".bee/tmp/hv/matrix/*"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   ".bee/tmp/hv/scenarios.json"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "action": "You are the Verifier. You write the acceptance matrix from CONTEXT.md and .bee/tmp/hv/scenarios.json (the owner's cases H01 to H32), before the code exists, and you never read the diff of the code cells. Read .bee/tmp/hv/matrix-brief.md in full: it gives the layout, the sample projects, the output form and the limits. Then run the matrix on the base program and keep that run as the before state. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "The one who writes the code must not decide what counts as proof.",
   "out_of_scope": [
    "Product code",
    "Live agent runs: the leader does those",
    "A check in commands.test or CI"
   ],
   "truths": [
    "run-matrix takes the program and an output folder and prints one line for each case",
    "Each of H01 to H32 is driven, or is listed as agent-only with the reason",
    "Each sample project has a correct build and a build with a planted fault",
    "The base run is kept"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/hv/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No product file changes",
    "No assertion that repeats what the program printed as its own expectation"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/tmp/hv/matrix/run-matrix --bee .bee/tmp/hv/bee-base --out /tmp/hv32-base",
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
  "id": "hv32-6",
  "feature": "harness-v32",
  "title": "Verify the built program against the matrix on projects outside this repo",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "hv32-1",
   "hv32-2",
   "hv32-3",
   "hv32-4",
   "hv32-5",
   "hv32-7"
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
   "D12"
  ],
  "files": [
   ".bee/tmp/hv/matrix/*",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md",
   ".bee/tmp/hv/matrix-brief.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "You are the independent tester of hv32-1 to hv32-4. Build the program of this worktree and run the matrix with it. Read the evidence of each case yourself, not only the pass line. Try to make the program accept a false pass and remove something it does not own. Then run the text parity tests and verdict_acceptance_contract once. If the existing proof is enough, add no test. A red result is [BLOCKED] with the case, expected, actual and the evidence path. Return one judge block for each of the cells hv32-1 to hv32-4. Do not edit product code. Build and test only through `bash scripts/own-profile.sh cargo ...`; never set CARGO_TARGET_DIR. Never delete a folder tree in a script or a shell command; leave scratch files in place.",
  "must_haves": {
   "why": "No code cell certifies itself.",
   "out_of_scope": [
    "Live agent runs: the leader does those",
    "The full suite"
   ],
   "truths": [
    "Each case H01 to H32 has a result with evidence on the built program",
    "Each code cell has one judge block"
   ],
   "artifacts": [
    {
     "path": ".bee/tmp/hv/matrix/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No product code change",
    "No changed expectation to reach a pass"
   ],
   "open_choices": []
  },
  "verify": "python3 .bee/tmp/hv/matrix/run-matrix --bee .bee/tmp/hv/bee-new --out /tmp/hv32-new",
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
  "id": "hv32-7",
  "feature": "harness-v32",
  "title": "Write the durable knowledge of the new policy",
  "lane": "high-risk",
  "role": "docs",
  "status": "open",
  "deps": [
   "hv32-1",
   "hv32-2",
   "hv32-3",
   "hv32-4"
  ],
  "decisions": [
   "D1",
   "D7",
   "D9",
   "D10"
  ],
  "files": [
   "docs/knowledge/*"
  ],
  "read_first": [
   "docs/history/harness-v32/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Run `bee knowledge consolidate --feature harness-v32` and write the deduped knowledge from the capped reports and the code. The leader writes the delivery note after the test.",
  "must_haves": {
   "why": "The next session must find the policy without this chat.",
   "out_of_scope": [
    "Product code"
   ],
   "truths": [
    "bee knowledge check is clean for the changed concepts",
    "The verdict concept describes scope, read_back, reclaim and limits as the program does them"
   ],
   "artifacts": [
    {
     "path": "docs/knowledge/*",
     "substantive": "the behavior of the truths, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md contract acceptance-v32"
   ],
   "prohibitions": [
    "No claim without a source"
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
 }
]
```

## Test matrix

The rows are H01 to H32 and P01 to P07 of the request. Pass when the verdict and the observation of the case equal the ones the owner gave, on the built program and on sample projects outside this repo. H27, H30 to H32 and P01, P02, P05 and P07 also run with live agents, before and after.

## Open Questions

(none)

## Out of scope

Merge, push, release, real user projects, isolation of HOME and network, a new schedule.
