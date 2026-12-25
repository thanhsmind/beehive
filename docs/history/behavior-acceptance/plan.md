---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Behavior acceptance

## Summary

Today a worker can show a file from an old build and bee can call the new build verified. After this change, bee takes the user journeys that were fixed before the code, runs them on the exact build, and gives verified, rejected or unverified with the proof of each criterion. Agents stop writing one test for each function in a project that turns this on. In this repo the new policy only watches: merges, CI and old tests stay as they are until the owner decides.

Mode: `high-risk` — 5 risk flags: audit-security, public-contracts, data-model, covered-contract-change, multi-domain.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the shape copies patterns of this repo, the verdict store and the CI merge door.

## Requirements

| Decision | Cells |
|---|---|
| D1 extend bee verdict | bac-2, bac-3 |
| D2 three modes, default off | bac-2, bac-4 |
| D3 plan before code, changes need a reason and an approver | bac-2, bac-3 |
| D4 submit names the candidate | bac-2, bac-3 |
| D5 registered runner | bac-2 |
| D6 decision table | bac-3 |
| D7 unstable case | bac-3 |
| D8 four states apart | bac-3 |
| D9 revoke | bac-3 |
| D10 refused evidence kinds | bac-2 |
| D11 agent rules | bac-6 |
| D12 journeys before the code | bac-5, bac-8 |
| D13 web trial | bac-9, bac-8 |
| D14 four sample tasks | bac-6, bac-8 |
| PRD 7 inventory | bac-7 |
| CI is red today | bac-1 |

## Load-bearing claims

A `read` row quotes the line at its anchor. A `ran` row quotes output of the command.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | One function decides each request, so a planned request can use it too. | read | packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs:154 | fn decide_request(root: &Path, req: &Request) -> Value { |
| 2 | An artifact carries no build sha, so an old file can pass on a new build. | read | packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs:20 | fn found(outcome: Outcome, reason: Option<&'static str>) -> Seen { |
| 3 | A late result is found by its issue time only, never by the build. | read | packages/bee-rs/crates/bee/src/verbs/verdict/store.rs:159 | pub fn is_late(root: &Path, req: &Request) -> bool { |
| 4 | A detached worktree at one sha exists and can be used again. | read | packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs:248 | impl TempWorktree { |
| 5 | The merge has a door with off, observe and enforce to copy. | read | packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs:13 | pub(crate) fn decide(mode: MergeMode, id: &str, head: &str, verdict: &Result<Report, String>) -> Decision { |
| 6 | The write guard has one list of store files, and the verdict files are not in it. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs:76 | pub(crate) fn direct_edit_verb(normalized: &str) -> Option<&'static str> { |
| 7 | The UAT rule reads one resolver for both doors. | read | packages/bee-rs/crates/bee/src/uat.rs:58 | pub(crate) fn uat_gate_applies_to_lane(mode: Option<&str>) -> bool { |
| 8 | Bee 2.138.0 lets a replay of build B hide build C. | ran | bash docs/history/behavior-acceptance/reports/baseline-probe.sh | H2 a replay of old build B with a new event id hides C / {'event_id': 'e2', 'verification': 'rejected' |
| 9 | Bee 2.138.0 verifies a command that ran zero cases. | ran | bash docs/history/behavior-acceptance/reports/baseline-probe.sh | H4 a green command that ran zero cases passes / {'event_id': 'e1', 'verification': 'verified' |

## Discovery

- `bee verdict` of 2026-12-18 already has the three verdicts, the criteria lock, duplicates and the UAT scope. The runner, the candidate build, the case result and the mode are missing.
- The four gaps H1 to H4 are real on the installed binary (reports/baseline-probe.md).
- The verdict store files can be edited by hand today, because the write guard does not name them.
- `bee test --affected`, `bee deep-verify` and the pairing rule of test cells stay as they are.
- Five reviewers read revision 1. Their blockers are in CONTEXT.md and the cells now. Main points: the build under test must not supply its own journey, a typed name must not change criteria after the code, observe must also see merges that the old doors refuse, a verdict must not stick after CI turns green, and P0-01 had no cell. Not taken: dropping the web sample, because the owner asked for its preparation; bac-10 after bac-8, because the gate wants the tester last.
- The waggledance CLI has `result ingest`, which reads `bee-verdict/1`. Added fields must not break it.

## Approach

One decision path. `decide` builds a request from the locked plan, the current candidate and the newest run, and gives it to the function that `check` uses. The runner is a verb, not a service. The mode is one config key.

Waves: bac-1, bac-5, bac-6, bac-7 and bac-9 together. Then bac-2, bac-3 and bac-4 in a row, because they share the verdict module and the registry, and because the journeys of bac-5 must exist first. Then bac-10. Then bac-8, because the one tester reads the final documents too. The merge into main comes after the report to the supervisor.

Rejected: a new `bee acceptance` group with its own store, because two verdicts would exist. A signature on each run record, because a worker of the same user can read the key. Enforce at once, because the PRD asks for an observed trial.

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
   "reason": "bac-1 to bac-4 change Rust code."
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
   "reason": "bac-5 writes the journeys before the code, bac-8 proves the build, bac-9 prepares the web trial."
  },
  {
   "stage": "rules-and-records",
   "classification": "required",
   "role": "docs",
   "reason": "bac-6 writes the agent rules, bac-7 the inventory."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The owner did not approve a release for this job."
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
   "reason": "Independent review is user-invoked."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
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
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-risks",
   "classification": "required",
   "role": "hat-risks",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-value",
   "classification": "required",
   "role": "hat-value",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "High-risk work opens all five seats."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "consolidation",
   "classification": "required",
   "role": "writer",
   "reason": "bac-10 writes the knowledge and the delivery."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof needed |
|---|---|---|---|---|
| The waggledance protocol breaks | HIGH | the one fact: a request id with no plan takes the r3 path with no change | bac-3 | fixtures F01 to F15 with no edit |
| A wrong build is verified | HIGH | the one fact: only a run record of the current candidate at the current criteria revision can pass a planned criterion | bac-3, bac-8 | E02, E04 and the contract cases |
| The build under test brings a false journey | HIGH | the one fact: the runner overlays the locked harness bytes | bac-2, bac-5 | P03 with a changed journey file |
| A journey never ends | MEDIUM | the one fact: the runner kills the process group at the time limit | bac-2, bac-8 | a journey that sleeps |
| A merge stops by mistake | MEDIUM | the one fact: observe has no refuse arm | bac-4 | E06 and a merge in observe |
| A worker writes its own run record | MEDIUM | the one fact: the guard refuses the edit and the digest shows a change; one user can still write both files, and CONTEXT.md says so | bac-3, bac-4 | contract case for a changed record |
| Other projects change at the next release | MEDIUM | the one fact: an absent key is off, and the rules name the mode | bac-2, bac-6 | E06 and instruction_laws |

## Shape

Epic map: runner (bac-2), decision (bac-3), door (bac-4), proof written first (bac-5, bac-8), agent rules (bac-6), inventory (bac-7), web trial (bac-9), knowledge (bac-10), red CI (bac-1). One slice.

## Cells (current slice)

```json
[
 {
  "id": "bac-1",
  "feature": "behavior-acceptance",
  "title": "Clear the seven clippy findings that keep CI red",
  "lane": "high-risk",
  "role": "code",
  "deps": [],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/scores.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/supervisor.rs"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-laziness-protocol"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "The scheduled CI run 51712557245 is red. Clippy of Rust 1.101 reports seven findings. Two are needless borrows: `map_err(&fail)` at scores.rs:237 and :238 (`the borrowed expression implements the required traits`). Five are unnecessary_lazy_evaluations at verbs/report_context.rs:343 and verbs/supervisor.rs:3024, :3042, :3075 and :3091. Pass the closure by value where the borrow checker allows it; `fail` is used two times, so check that it is Copy. Change each closure form `cond.then(|| a as f64 / b as f64)` to `then_some`. A float division by zero does not panic, so the eager form is safe; check that no changed site can panic in integer work. Search both crates for more sites of the same shape and change them too. This machine has clippy 1.100, which does not report them, so say that in the result. Run clippy too and put its last line in the report.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- scores:: report_context supervisor::",
  "must_haves": {
   "why": "A required CI job is red on main, and no work stands on a red base.",
   "truths": [
    "None of the seven reported sites keeps the reported form",
    "The values of the reports do not change"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/scores.rs",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Other clippy findings",
    "The toolchain version"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-2",
  "feature": "behavior-acceptance",
  "title": "Lock an acceptance plan, submit a build and run its journeys",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "bac-1",
   "bac-5"
  ],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   "packages/bee-rs/crates/bee/src/catalog.rs",
   "docs/config-reference.md",
   ".gitignore"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs",
   "packages/bee-rs/crates/bee/src/errors.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-make-illegal-states-unrepresentable",
   "bee-principle-boundary-discipline"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Build config `acceptance.mode` and the verbs `verdict plan lock`, `verdict submit` and `verdict run` exactly as the section Contract: acceptance-cli of CONTEXT.md states (D1 to D5, D10). Parse the plan once into types that cannot hold an invalid plan. Take the detached worktree from TempWorktree in evidence.rs; do not write a second one. A journey that passes its time limit is killed with its whole process group. Results of one journey are read only for the criteria it covers. Evidence paths stay inside the evidence directory; a path that leaves it is dropped and named. Replace text that looks like a secret before a log or a result is stored: use the detector `has_secret` of feedback.rs word by word and keep all line breaks. Do not use redact_detail of errors.rs, because it cuts the text to 200 characters. Write the run event only after run.json is complete. Overlay the locked harness bytes before a journey starts. Appends to the store take the lock that other stores use. Register each verb in registry_payload.json with description and examples, and let the parser of mod.rs accept them. Put `.bee/verdict-runs/` in .gitignore. Document `acceptance` in docs/config-reference.md. Do not write a test for each function: the journeys of bac-5 and the contract fixtures of bac-8 prove this cell. Drive the three verbs by hand in a temp repository and put the output in the proof. Repair an existing test only when this change forces it.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict",
  "must_haves": {
   "why": "Today no bee record says which user journey ran on which build, so a verdict can stand on a file of another build.",
   "truths": [
    "A plan lock, a submit and a run give the outputs and store rows of the contract",
    "A changed plan with no reason and approver is refused and writes nothing",
    "A run executes in a clean checkout of the exact commit and leaves no worktree behind",
    "With the mode off the new verbs write nothing and `verdict check` acts as before"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "The decision verbs",
    "The merge door",
    "Any daemon or schedule"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "bac-3",
  "feature": "behavior-acceptance",
  "title": "Decide, show, revoke and report from the runner record",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "bac-2"
  ],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/evidence.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/request.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   "packages/bee-rs/crates/bee/src/catalog.rs"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/decide.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/request.rs",
   "packages/bee-rs/crates/bee/src/uat.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-single-source-of-truth",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Build `verdict decide`, `revoke` and `report`, and change `check`, `show` and `criteria lock` for a planned request id, exactly as the section Contract: acceptance-cli states (D4, D6 to D9). There is one decision path: decide builds a request and calls the function that check calls. When the build is done, run `.bee/verify/acceptance/run-journeys --only E01,E02,E03,E04,E05,P03` on it. When a journey differs from the contract, stop with [BLOCKED]; never edit a journey. For a planned request the plan supplies the criteria, the CI block and the UAT rule, the request supplies none of them. A verdict on a build that is not the current candidate is stored stale with `superseded_candidate`. A run record whose digest differs from its index row gives `run_record_changed`. UAT acceptance and the approval of a late criteria change need a gate record with actor user. The bool reader of uat.rs has no actor: read `gates.<name>.actor` and its time from the workflow record of the feature, and refuse when it is absent. Write one plain sentence and one next step for each reason code in report.rs, in one table that the compiler keeps complete. Every r3 field and each result for a request id with no plan stay as they are: fixtures F01 to F15 stay green with no edit. Do not write a test for each function.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol && bash .bee/verify/acceptance/run-journeys --build --only E01,E02,E03,E04,E05,P03 --out .bee/tmp/bac-3-journeys",
  "must_haves": {
   "why": "The owner needs a decision that a worker report, an old result or a skipped case cannot turn green.",
   "truths": [
    "Each reason code of the contract is reachable from the CLI",
    "A late or repeated event of an old build never changes the current verdict",
    "A verified build with a pending UAT shows release state blocked",
    "The fixtures F01 to F15 pass with no edit"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "The merge door",
    "waggledance code"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "bac-4",
  "feature": "behavior-acceptance",
  "title": "Observe or enforce the verdict at the merge, and guard the store",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "bac-3"
  ],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
   ".bee/config.json",
   "docs/config-reference.md"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/ci_door.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Add the merge door of the contract beside ci_door.rs and use one pure decide function and one thin check. Two arms differ from ci_door: enforce refuses when the worktree, the head or the store cannot be read, and a row that cannot be written is only a warning in observe. In observe, look before the full suite door and the CI door, and write the row with their result, also when they refuse. In enforce, refuse after them. The old doors keep their force in each mode. In direct_edit_verb of guards.rs, name the verdict verbs as the owner of .bee/verdict-events.jsonl, .bee/verdicts.jsonl, .bee/verdict-criteria.jsonl and of each file under .bee/verdict-runs/ and .bee/verdict-plans/. Set acceptance.mode of this repo to observe with `bee config set`; when the installed binary refuses, stop and report. Do not touch ci.merge_mode.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- ci_door write_guard && bash .bee/verify/acceptance/run-journeys --build --only E06,P05 --out .bee/tmp/bac-4-journeys",
  "must_haves": {
   "why": "The observe mode must show where the new policy and the old rules differ before the owner decides about the merge right.",
   "truths": [
    "In observe a merge goes through and one audit row names the verdict and the head",
    "In enforce a merge with no verified verdict on the exact head is refused with WORKTREE_MERGE_ACCEPTANCE",
    "With the mode off the merge acts as before",
    "A merge that an old door refuses still leaves the observe row",
    "A failed audit write never stops a merge in observe",
    "A direct edit of a verdict store file is refused and names the verb"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "ci.merge_mode",
    "scripts/release.sh",
    "Branch protection"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": true
 },
 {
  "id": "bac-5",
  "feature": "behavior-acceptance",
  "title": "Write the journeys for E01 to E06 before the code",
  "lane": "high-risk",
  "role": "test",
  "deps": [],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   ".bee/verify/acceptance/run-journeys",
   ".bee/verify/acceptance/lib.sh",
   ".bee/verify/acceptance/sample/**",
   ".bee/verify/acceptance/journeys/**",
   ".bee/verify/acceptance/README.md",
   "docs/history/behavior-acceptance/acceptance-plan.json"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "docs/history/behavior-acceptance/PRD.md",
   ".bee/verify/verify-app/control-bee"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works",
   "bee-principle-test-behavior-not-structure"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "You are the Verifier (D12). Work from PRD.md and CONTEXT.md only. Do not read packages/bee-rs/crates/bee/src/verbs/verdict or any worktree diff: the expected results come from the PRD table of section 5 and the contract. Write `.bee/verify/acceptance/run-journeys (--bee <binary> | --build) --out <dir> [--only E03,E04]`. With --build it builds the program with scripts/own-profile.sh from its own checkout and never takes an installed one. It makes one isolated onboarded git project per run under <dir>, with a small sample task runner that a user drives from a CLI: resume of an interrupted task must create exactly one result. Commits A (correct), B (creates two results) and C (repair) are real commits. The journeys use the real binary through its public verbs and nothing else: plan lock, submit, run, decide, check, show, report, revoke and worktree merge. CI comes from a fake `gh` on PATH, and the README says so. Add P03 (self-reported proof, criteria changed after the code, CI failed, CI cancelled, UAT missing, UAT by an auto actor, a journey file changed inside the build under test, a case with two result lines, CI that turns green after the first decide), P04 (replay the four known defects H1 to H4 of reports/baseline-probe.md, first on the old binary given with --old-bee, then on the new one) and P05 (turn on, alarm on a proved wrong verdict, turn off, revoke, old flow works, history is whole). Each case writes one JSON line {case, expected, actual, pass, evidence} from a comparison with a literal expected value. The script ends non-zero when a case differs, when a case did not run, or when zero cases ran. It also runs as a journey itself: when BEE_ACCEPTANCE_RESULTS is set it appends the result lines of the contract, one case id for each of E01 to E06, P03, P04 and P05. For each labelled build compute the figures that CONTEXT.md names, for the old and the new policy, into figures.json. Write acceptance-plan.json, the plan for this feature itself, with this script as its journey, before the code exists, and give it a time limit for a cold build of 30 minutes. Keep every sandbox; delete nothing. The scripts must pass `bash -n`. With no binary that has the new verbs, the run must fail and say which verb is missing: record that red run.",
  "verify": "bash -n .bee/verify/acceptance/run-journeys && bash -n .bee/verify/acceptance/lib.sh && python3 .bee/verify/acceptance/sample/check_sample.py",
  "must_haves": {
   "why": "An expectation that is written after the code only repeats the code.",
   "truths": [
    "Each of E01 to E06 has the action and the result of PRD section 5 as literal expected values",
    "A skipped or missing case makes the script fail",
    "The script run on bee 2.138.0 is red and names the missing verb"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/acceptance/run-journeys",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code",
    "A second set of tests that copies E01 to E06"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "Do not read the implementation"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-6",
  "feature": "behavior-acceptance",
  "title": "Give agents the behavior-first rules and the task template",
  "lane": "high-risk",
  "role": "docs",
  "deps": [],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   ".bee/expertise/behavior-acceptance.md",
   ".bee/expertise/INDEX.md",
   ".bee/expertise/README.md",
   ".bee/expertise/tests.md",
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/LEADER.md",
   ".bee/LEADER.md",
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-planning/references/plan-artifact.md",
   "skills/bee-swarming/references/execute.md",
   "skills/bee-tdd/SKILL.md",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "docs/history/behavior-acceptance/PRD.md",
   "packages/bee-rs/crates/bee/tests/instruction_laws.rs"
  ],
  "affects_skills": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-swarming/SKILL.md",
   "skills/bee-tdd/SKILL.md"
  ],
  "affects_specs": [],
  "skills": [
   "bee-principle-one-fact-one-home"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Write .bee/expertise/behavior-acceptance.md in ASD-STE100: when it applies (config acceptance.mode is observe or enforce, D11), the six steps of PRD section 2 with who does each, the table of PRD section 3.1, the three conditions for a contract test, the verdict table of section 4, the task template of section 9, the report form Done, Proof, Left, Where with the example of section 5, the release checklist of section 6, and the exact bee verdict commands of the contract. Then make the other files point to it in one or two lines each, at the place where they send a worker to unit or integration tests: tests.md (levels), execute.md (Tester contract: the tester is the Verifier and works from the locked plan), cells.md (Test scoping), plan-artifact.md (Test matrix), bee-planning SKILL.md (tester cell), bee-tdd (a bug gets one regression case at the journey or the contract), LEADER.md (rule agents-never-zero-execution-workers) and worker-cell.md (one line: a worker never certifies its own cell; no test for each function when the mode is on). Do not repeat the content. With the mode off each old rule keeps its words. Check first how .bee/expertise files and .bee/LEADER.md are rendered, and edit the source and the rendered copy as the repo rule says. Change prompt.rs only when a template test needs it. Keep each character budget that instruction_laws.rs holds.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test pointer_integrity --test rule_index_parity --test skill_command_refs --test agents_block_render_parity",
  "must_haves": {
   "why": "Agents follow the template. A policy that only the binary knows still gives one test for each function.",
   "truths": [
    "A worker in a project with the mode on is told to prove the user result and not to write a test for each function",
    "A project with the mode off gets its old rules",
    "The task template of the PRD is in one file and other files point to it"
   ],
   "artifacts": [
    {
     "path": ".bee/expertise/behavior-acceptance.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Rewriting the whole test guide",
    "Rules of other projects"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-7",
  "feature": "behavior-acceptance",
  "title": "Record the present tests and rules and the conversion table",
  "lane": "high-risk",
  "role": "docs",
  "deps": [],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "docs/history/behavior-acceptance/reports/current-state.md",
   "docs/history/behavior-acceptance/reports/conversion-table.md",
   ".bee/spikes/behavior-acceptance/inventory.py"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "docs/history/behavior-acceptance/PRD.md",
   ".github/workflows/ci.yml",
   ".github/workflows/windows.yml"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-explain-the-number"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Write .bee/spikes/behavior-acceptance/inventory.py, a read-only script that counts the tests of packages/bee-rs by file: tests inside src, files under tests/, tests that start the real binary, tests that call an internal function only. Run it and write reports/current-state.md: agent rules, task templates, runner commands, CI jobs, branch protection and reports that depend on the two old levels, each with path:line, and the baseline numbers with their source or the words `not measured`. Search .bee/backlog.jsonl, docs/knowledge/patterns and the git log for real faults that the tests found, and list them with the test name and the source. Write reports/conversion-table.md with about 20 rows, one for each behavior group, each with path globs. The script checks that each file under tests/ and each source file with tests matches exactly one row. Give detail for the verdict and merge groups; a group that is not clear stays with target `not clear yet`. Columns: name, behavior it protects, risk, target (journey, contract, keep, propose to remove, not clear yet), replacement evidence or `none`, owner. A group with no replacement evidence stays. Propose no deletion with no named replacement. Never delete a test.",
  "verify": "python3 .bee/spikes/behavior-acceptance/inventory.py --check docs/history/behavior-acceptance/reports/conversion-table.md",
  "must_haves": {
   "why": "The owner decides about CI and old tests from this table.",
   "truths": [
    "Each file under packages/bee-rs/crates/bee/tests and each source module with tests matches exactly one row",
    "Each number has a source or says not measured",
    "No test is deleted"
   ],
   "artifacts": [
    {
     "path": "docs/history/behavior-acceptance/reports/current-state.md",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Any test change",
    "A CI change"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-8",
  "feature": "behavior-acceptance",
  "title": "Prove the build with E01 to E06 and the contract cases",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "bac-1",
   "bac-2",
   "bac-3",
   "bac-4",
   "bac-5",
   "bac-6",
   "bac-7",
   "bac-9",
   "bac-10"
  ],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/fixtures/verdict-acceptance/**",
   ".bee/verify/acceptance/README.md",
   "docs/history/behavior-acceptance/reports/p01/**",
   "docs/history/behavior-acceptance/reports/e01-e06.md",
   ".bee/config.json"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "docs/history/behavior-acceptance/PRD.md",
   ".bee/verify/acceptance/README.md",
   "packages/bee-rs/crates/bee/tests/verdict_protocol.rs",
   ".bee/expertise/behavior-acceptance.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "You are the Verifier. Build the binary with scripts/own-profile.sh and run .bee/verify/acceptance/run-journeys on it, with --old-bee .bee/bin/bee. A difference is a finding: return [BLOCKED] with the case, the expected and the actual text and the way to repeat it. Never change an expected value to match the code. A fault of the journey script itself is repaired with a line in the README that shows old and new. Then write one contract test file for the interface that takes evidence and returns the decision. It meets the three conditions of PRD 3.2. It drives the real binary and covers only combinations that E01 to E06 do not reach: right build with a wrong criteria revision, an unregistered executor, a failure beside a gap, a repeated run id, a reused event id after a new candidate, a changed and a missing run record, an unstable case and an empty commit after it, a timeout, an evidence path that leaves its directory, a merge in enforce on another head and with no plan, and the refusals of plan lock. For P0-01, write four plans under reports/p01 for four small sample tasks (a feature, a bug, a refactor, a document) from the template in .bee/expertise/behavior-acceptance.md only, and lock each with the new binary; none may name unit, integration or coverage. Run the plan of .bee/verify/acceptance-web through `verdict run` and `decide`, once good and once with one seeded fault. Write reports/e01-e06.md for a reader who did not see the code: for each case what was done, what should be seen, what was seen, the decision and the evidence path, then the figures, then what did not run. Say first that CI was a fake `gh`. Put a Vietnamese summary at the top and the whole report of E03 in it. Commit all files. Only then lock acceptance-plan.json with the new binary, submit HEAD, run and decide it, and give the run id and the verdict in your result, not in a new commit. Call that last run a demonstration, because the build under test also decides. Add the test_impact rule of the new test file.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract && bash .bee/verify/acceptance/run-journeys --build --out .bee/tmp/bac-8-journeys",
  "must_haves": {
   "why": "A code worker never certifies its own work.",
   "truths": [
    "All of E01 to E06, P03, P04 and P05 give the decision of the PRD on a named build",
    "The contract cases pass through the real binary",
    "The report names the SHA, the run ids and what did not run"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Product code",
    "The full suite"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow",
    "Do not edit product code"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-9",
  "feature": "behavior-acceptance",
  "title": "Prepare the isolated web trial with a real browser",
  "lane": "high-risk",
  "role": "test",
  "deps": [],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   ".bee/verify/acceptance-web/**"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md",
   "docs/history/behavior-acceptance/PRD.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-prove-it-works"
  ],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Prepare wave 2 of the PRD as an isolated sample (D13). Under .bee/verify/acceptance-web write a small web application with the Python standard library and sqlite: an employee submits work, the CEO returns it, the employee submits again, the CEO approves. It has two test accounts, a login, versions, an approval history and an outbox that stores each notice and sends nothing. Listen on 127.0.0.1 and a free port only. Write the journey in Node with no package install: drive /usr/bin/google-chrome-stable headless through its debugging port, click the real page, reload, and read the person, the version, the state and the history back from the page and from the database. Add three seeded faults behind a start flag: the approval lands on the old version, the employee can approve, and the state is lost after a reload. Write plan.json in the form bee-acceptance-plan/1 and append the result lines of the contract when BEE_ACCEPTANCE_RESULTS is set. The script `run-web-journey --out <dir> [--fault <name>]` ends 0 only when all cases pass; each seeded fault must fail its own case. Save screenshots and the read-back text. The README says what a real application project must supply (test accounts, a test address, blocked notices, the owner who approves) and that this sample is no proof about that project. If the browser cannot start in this sandbox, report the exact error and mark the browser part as not run; never replace it with plain HTTP and call it passed.",
  "verify": "bash .bee/verify/acceptance-web/run-web-journey --self-check --out .bee/tmp/ba9",
  "must_haves": {
   "why": "Wave 2 needs a journey that is ready before a real project lends its accounts.",
   "truths": [
    "The good build passes all web cases in a real browser",
    "Each of the three seeded faults fails its own case",
    "No request leaves this machine"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/acceptance-web/**",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "Any other project",
    "A new dependency"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "bac-10",
  "feature": "behavior-acceptance",
  "title": "Write the knowledge and the delivery",
  "lane": "high-risk",
  "role": "writer",
  "deps": [
   "bac-1",
   "bac-2",
   "bac-3",
   "bac-4",
   "bac-5",
   "bac-6",
   "bac-7",
   "bac-9"
  ],
  "decisions": [
   "9fd147c0-0ddd-44e9-b2b3-1698fa1ab9b0",
   "e8c99f51-ec22-49db-991a-d6c24c874d74"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/behavior-acceptance/delivery.md"
  ],
  "read_first": [
   "docs/history/behavior-acceptance/CONTEXT.md",
   "docs/history/behavior-acceptance/plan.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "judge_obligation_ack": "the leader records a judge verdict",
  "action": "Run `bee knowledge consolidate --feature behavior-acceptance`. Bring docs/knowledge/areas/workflow-state/verdict-protocol.md up to date with the acceptance policy, the runner and the reason codes, and link the deep-verify concept where the tester rule changed. Anchor each concept to code and never restate code. Write delivery.md with the concepts that changed and why, one line each.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "docs/knowledge is the state layer; a concept that lags the code misleads the next reader.",
   "truths": [
    "The verdict concept describes the planned request path",
    "delivery.md lists each changed concept"
   ],
   "artifacts": [
    {
     "path": "docs/knowledge/**",
     "substantive": "complete, no stub"
    }
   ],
   "key_links": [],
   "out_of_scope": [
    "code",
    "skills/"
   ],
   "prohibitions": [
    "No code comments",
    "No assertion weakened or removed",
    "No bee state edited by hand",
    "No push, no release, no change of a CI workflow"
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

| Dimension | Probe | Pass when |
|---|---|---|
| Wrong build | green run of A while B is the candidate | `unverified` with a reason that names the old build |
| Confirmed fault | journey fails on B, CI green | `rejected` with expected, actual and the way to repeat |
| Order | two replays of B after C | the current verdict stays C, no added row for the same event |
| Zero cases | exit 0 with no result line, and with skip | `case_not_run`, `case_skipped`, never verified |
| Switch | mode off and one more task | old result on main and on head, history is whole |
| Authority | self-report, criteria change, CI red or cancelled, UAT by auto | no path to verified or eligible |
| Compatibility | F01 to F15 on main and on head | the same result |

## Open Questions

- Which application project takes the real web trial, and who approves there. The owner decides after this report.

## Out of scope

- A CI change, branch protection, deletion of old tests, a release, enforce mode, and any change in waggledance or another project.
