---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: verify-gap-repair

## Summary

Before a merge, bee now also runs the small tests that already exist for its own program. About ten small tests return for the places where a fault stays green today: the worker guard, the wave of workers, the resume of a job and the upgrade of a project. An independent tester breaks each behavior and shows that a test turns red. The program itself does not change.

Part 2, approved on 2027-01-02: a small page change no longer asks for an extra tester, a check in the approved scope no longer asks for a new plan approval, and a worker no longer reads the whole plan. Risky work keeps each duty, and a knowledge page that changes after the tests asks for a new run.

Part 3, asked on 2027-01-02: when a script changes a plan that is approved, the next dispatch, cap or merge stops and names the two ways out.

Mode: `standard` — risk flags: harness control, and in part 2 a duty of the proof door gets narrower. A separate tester covers both parts
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: one code worker shares one build, one independent tester breaks the code one time, one writer.

## Requirements (from CONTEXT.md)

- D1 (`b9fecdad-f26a-421f-9a3f-d0f3462b74e7`): the map runs every test of the program binary.
- D2 (`15df9de8-de4b-4ef8-ae05-3b911fc4631f`): only a few small tests, each proven red.
- D3 (`dfb7bf44-6e8b-418a-9f47-cad7d5fd6989`): a small pages-only cell is judged on its own pages.
- D4 (`b63ef81e-3a88-401f-bf43-f0056d1a5210`): a mapped knowledge page is a test input.
- D5 (`4a79ab13-073c-44fe-bfe8-5b848c04fcda`): a check cell or a small page cell inside the approved scope needs no new gate.
- D6 (`e111fca2-cab1-418b-8cf1-3cf4c51bd216`): a worker does not read the whole plan.
- D7 (`028049cb-b484-460f-a7e4-7d753114878b`): bee compares the plan with the approved one at dispatch, cap and merge.

## Load-bearing claims

Each label is `read`: the file was open at that line.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The map names the program binary (at the base it had one filter, and vgr-1 removed it) | read | .bee/config.json:72 | `-p bee --bin bee` |
| 2 | The worker guard decides in a function that needs no process | read | packages/bee-rs/crates/bee/src/hooks/worker_guard.rs:125 | `pub(crate) fn evaluate_mode_a(command: &str) -> Option<String>` |
| 3 | The rolling wave takes a fake runner | read | packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs:23 | `pub(crate) fn run_rolling_with(` |
| 4 | The limit check takes the live count as an argument | read | packages/bee-rs/crates/bee/src/herding/wave.rs:1229 | `pub(crate) fn limits_refusal(` |
| 5 | The downgrade guard compares two values | read | packages/bee-rs/crates/bee/src/onboard/skills.rs:650 | `fn host_lib_downgrade_block(` |
| 6 | The hook merge tells a bee entry by its command | read | packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs:203 | `fn is_bee_hook_entry(entry: &Value) -> bool` |
| 7 | Resume takes the pane transport as an argument | read | packages/bee-rs/crates/bee/src/herding/run.rs:5257 | `fn execute_continue(opts: &Options, herdr: &dyn PaneTransport) -> ExecResult` |
| 8 | One list of words makes a path protected | read | packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs:14 | `const PROTECTED_WORDS: [&str; 34] = [` |
| 9 | Paths under docs/ are outside the test inputs, and part 2 took the knowledge pages out of that | read | packages/bee-rs/crates/bee/src/verbs/test_inputs.rs:17 | `path.starts_with("docs/") && !knowledge` |
| 10 | A cell that the packet does not hold is refused, except the two kinds of D5 | read | packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs:1029 | `was not declared in the approved gate preview packet.` |
| 11 | The brief no longer orders the whole plan | read | packages/bee/prompts/worker-cell.md:42 | `plan.md, only when the cell names it` |
| 12 | The plan freeze judges the path of a write, so it cannot see a path inside a script | read | packages/bee-rs/crates/bee/src/hooks/write_guard/checks.rs:247 | `pub(crate) fn plan_freeze_feature(normalized: &str) -> Option<String>` |

## Discovery

The audit of v2.148.0 read the map, the workflows, the tests at the tag and the removed tests at `1352cf61a~1`. Each tested function takes its inputs as arguments, so no test needs a pane, a network or a home folder.

## Approach

Change one line of the map, then add tests beside the code that they protect (D1, D2).

- Rejected: a new integration target for resume. It adds a link step to each run.
- Rejected: the write guard tests. They need a large fixture with a linked worktree.
- Rejected: a filter list in the map for each module. It must grow with each test and can go stale.
- architect skipped: no new type or interface.
- hat wave skipped: no program behavior changes and the audit already compared the options.

Part 2 rejected: fewer protected words (it also frees code); a flag that lets the Leader drop the tester (no proof stays); a cap on the list of principles in the brief (about 1 percent of the context).

Waves: vgr-1, then vgr-2, then vgr-3, then vgr-4 (added because the close door owes vgr-3 a separate check). Each one reads the result of the one before. Part 2: vgr-5, then vgr-6, then vgr-7. Part 3: vgr-8, then vgr-10 (a skill text that permitted a stamp), then vgr-9. One code worker, because all tests compile into one binary.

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
   "reason": "vgr-1 changes the map and adds tests."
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
   "reason": "vgr-2 checks with no shared context."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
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
   "stage": "documentation",
   "classification": "required",
   "role": "writer",
   "reason": "vgr-3 records the behavior."
  }
 ]
}
```

## Risk map

| Component | Risk | Reason | Lands in | Proof |
|---|---|---|---|---|
| A test that can never fail | MEDIUM | the one fact: a fault in the tested line turns it red | vgr-2 | one build with one fault for each behavior |
| Slower check before a merge | LOW | the binary was compiled for the old filter too | vgr-2 | measured times |
| A flaky test of the wave | LOW | the fake runner is ordered by channels | vgr-1, vgr-2 | repeated runs in the time measurement |
| The narrower duty frees risky work | HIGH | the one fact: only Markdown pages under docs/ that are the whole change of a cell are free | vgr-5, vgr-7 | the same case on the old and the new program |
| A new cell slips past the gate | HIGH | only a report-only check cell or pages that an approved cell names | vgr-5, vgr-7 | refusals in a sandbox |
| The check stops a feature with a legal plan | MEDIUM | only an approved packet with another digest refuses | vgr-8, vgr-9 | both ways out in a sandbox |

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The map, the tests and their proof | the gap is open in the released version | a broken guard turns the check red | — |
| 2 | The duty for pages, the added cell and the brief | the first part paid for them | the same case on two programs | — |
| 3 | The content check of a frozen plan | a script passed the guard in part 2 | a script edit, then a refusal | a release |

Three slices; the first two are accepted.

## Cells — current slice (preview)

```json
[
 {
  "id": "vgr-1",
  "feature": "verify-gap-repair",
  "title": "Run the unit tests before a merge and add the missing small ones",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "b9fecdad-f26a-421f-9a3f-d0f3462b74e7",
   "15df9de8-de4b-4ef8-ae05-3b911fc4631f"
  ],
  "files": [
   ".bee/config.json",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs",
   "packages/bee-rs/crates/bee/src/herding/wave.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/herding/run/resume_tests.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   ".bee/config.json",
   "packages/bee-rs/crates/bee/src/hooks/worker_guard.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs",
   "packages/bee-rs/crates/bee/src/herding/wave.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "(1) In .bee/config.json, test_impact.always: replace the command that ends with `-p bee --bin bee -- devtools::comment_baseline` by the same command that ends with `-p bee --bin bee`. Change nothing else there. (2) Add the tests below in inline test modules, with the old text from `git show 1352cf61a~1:<same path>` (or verbs/drivers/tests.rs for the wave) as the source of cases. Shorten them: one row for each distinct rule, not each spelling. worker_guard.rs, three tests: mode_a (git push, gh pr create, claude, bee dispatch prepare, `cargo test && git push` and the mcp create_agent tool are refused; gh pr view, git commit, cargo test and Read pass); mode_b (an allowed command passes; a command outside the list, a chained command and a redirect are refused); read_only (rg, git status and a write into the own mailbox pass; rm, sed -i, a redirect into src, `find . -delete`, `git log --output`, an Edit of src and a write into another mailbox are refused). wave_run.rs, two tests: run_rolling_with and limit 2 starts three herding items with at most two live at a time and starts the third (order the fake runner with channels or a counter, no sleep as a proof); a wave whose workers all return no exit code and no output gives state incomplete, empty_wave true and exit code 1. herding/wave.rs, one test of limits_refusal: refused at the limit, passes below it, and a depth refusal never calls the occupancy closure. onboard/skills.rs, one test of host_lib_downgrade_block: an older source is refused and forceable, equal and newer pass, an unresolved version is refused and not forceable. onboard/hooks_wiring.rs, one test: a host entry that calls `.bee/bin/bee status` stays, an old bee hook entry is replaced and not doubled, and a second merge changes nothing. herding/run/resume_tests.rs (a child module of run.rs, one `#[cfg(test)] mod` line in run.rs), at most three tests of execute_continue with a transport whose methods all panic: a cancelled job is refused; a dry run of a job paused by a limit names the result file of the SAME round; a dry run of a job with a finished round 1 names round 2. If a dry run touches the transport, say so and keep only the cases that do not. (3) Run the verify, commit, and cap with `bee test --cell vgr-1` as the run record.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "A fault in these paths stays green today, and the unit tests that exist run only after a push.",
   "truths": [
    "The affected map names the bee binary one time and with no filter",
    "Each of the worker guard, the rolling wave, the worker limit, the downgrade guard, the host hook merge and the resume has at least one test that passes",
    "No line of program code outside test modules changes"
   ],
   "out_of_scope": [
    "Write guard tests",
    "A repair of a fault that a new test finds: report it to the Leader"
   ],
   "prohibitions": [
    "No code comments",
    "No change of program behavior",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release",
    "No removed test file restored whole, no quota, no timing assertion, no new test crate or dependency"
   ],
   "owner_words": [
    "Dùng flow Beehive 2.148.0 trên Lenovo để cải thiện độ tin cậy của verify trong chính Beehive, tận dụng những gì đã có và tránh overtest."
   ]
  },
  "behavior_change": false
 },
 {
  "id": "vgr-2",
  "feature": "verify-gap-repair",
  "title": "Prove that each new test turns red and measure the cost",
  "lane": "standard",
  "role": "test",
  "deps": [
   "vgr-1"
  ],
  "decisions": [
   "b9fecdad-f26a-421f-9a3f-d0f3462b74e7",
   "15df9de8-de4b-4ef8-ae05-3b911fc4631f"
  ],
  "files": [
   "docs/history/verify-gap-repair/reports/vgr-2.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   ".bee/config.json"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Name the risks from the request and the diff before you read the report of vgr-1. Then: (a) Put ONE fault in the program code for each tested behavior, all in one edit and so one build, each in a different place: git push passes mode_a; a redirect passes mode_b; a write into src passes read_only; the rolling limit is ignored; empty_wave is never set; the limit check is off by one; an older source passes the downgrade guard; the hook merge drops a host entry that calls another bee command (see .bee/spikes/remove-old-tests/faults/O2.patch); the cancelled check of execute_continue is skipped; the paused round is one too high; the finished round does not go up. Run `--bin bee` once and list which test turned red for which fault. A fault that no test catches, or that another fault hides, is a finding; one second build is allowed to separate hidden ones. Restore the files and show that the git diff of the program code is empty. (b) Measure with a warm build: `--bin bee -- devtools::comment_baseline` and `--bin bee`, three runs each, wall time and test count. (c) Check that no line outside test modules changed in vgr-1 and that no new test needs a network, a HOME file or a real pane. (d) Run `.bee/bin/bee test --affected --base main` one time on the committed candidate and give scope, test count and duration of each command. Write reports/vgr-2.md with faults, results, measured times and what was not checked, and commit it. Add no test: name a material gap to the Leader.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "A test that never turned red proves nothing, and the writer of the tests must not be the one who says they work.",
   "truths": [
    "The report names the red test for each fault",
    "The program code is the same as the candidate after the run",
    "The report gives measured times before and after",
    "The affected run is green with its output"
   ],
   "out_of_scope": [
    "A repair of the code or the tests"
   ],
   "prohibitions": [
    "No code comments",
    "No fault committed",
    "No bee state edited by hand",
    "No full suite beyond the one affected run",
    "No merge, push or release"
   ],
   "owner_words": [
    "Khi xong báo kết quả thực tế và chi phí kiểm thử quan sát được để anh đánh giá."
   ]
  },
  "behavior_change": false
 },
 {
  "id": "vgr-3",
  "feature": "verify-gap-repair",
  "title": "Consolidate the knowledge and write the delivery",
  "lane": "standard",
  "role": "writer",
  "deps": [
   "vgr-1",
   "vgr-2"
  ],
  "decisions": [
   "b9fecdad-f26a-421f-9a3f-d0f3462b74e7",
   "15df9de8-de4b-4ef8-ae05-3b911fc4631f"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/verify-gap-repair/delivery.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   "docs/knowledge/areas/verify-pipeline/overview.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Read reports/vgr-2.md of this feature. Run `bee knowledge consolidate --feature verify-gap-repair`. Update in place, in as few lines as possible, the verify-pipeline page that says what the affected tests cover: the map now runs all tests of the bee binary, and the paths with new tests. Cite `verify-gap-repair D1` and `verify-gap-repair D2`, each on one line. In docs/knowledge/patterns, five `unguarded_reason` values still name a core case that was removed on 2026-12-27 (search `the core ` and `core merge case`); correct only the false part of each. Write delivery.md: what changed, commits, measured cost from reports/vgr-2.md, how to go back, what stays unchecked. Regenerate the knowledge index with the bee command if the check asks for it.",
  "verify": ".bee/bin/bee knowledge check",
  "must_haves": {
   "why": "The pages say that these paths have no check, and five reasons name cases that are gone.",
   "truths": [
    "A reader of the verify-pipeline page learns that the unit tests run before a merge",
    "No unguarded_reason names a core case as present"
   ],
   "out_of_scope": [
    "A new concept page",
    "Program code"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No cargo run",
    "No merge, push or release"
   ],
   "owner_words": [
    "Khi xong báo kết quả thực tế và chi phí kiểm thử quan sát được để anh đánh giá."
   ]
  },
  "behavior_change": false
 },
 {
  "id": "vgr-4",
  "feature": "verify-gap-repair",
  "title": "Check the changed pages against the code",
  "lane": "standard",
  "role": "test",
  "deps": [
   "vgr-3"
  ],
  "decisions": [
   "b9fecdad-f26a-421f-9a3f-d0f3462b74e7",
   "15df9de8-de4b-4ef8-ae05-3b911fc4631f",
   "bcc3f202-8510-492d-8d39-ed32d38b1709"
  ],
  "files": [
   "docs/history/verify-gap-repair/reports/vgr-4.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   "docs/history/verify-gap-repair/delivery.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Read the diff of docs/knowledge from beb91b8c7 to HEAD and delivery.md. Check each changed sentence one time against the code: the two lines of the verify-pipeline page against .bee/config.json and the new tests, and the five unguarded_reason values against the tests that exist now (git grep for a test that does what the value says is not checked). Check the commits and the table of delivery.md against git log and reports/vgr-2.md; the affected times are from the record of the Leader, and the last one is in .bee/logs/test-results.json of the worktree. Write reports/vgr-4.md in at most 25 lines: one row for each claim with its evidence, and a judge-verdict/1 block for vgr-3. Commit it first, then run bee test --cell vgr-4. Repair nothing and add no test.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures",
  "must_haves": {
   "why": "Pages that say a check exists or is missing steer later work, and the writer of a page must not be the one who accepts it.",
   "truths": [
    "The report names the evidence for each changed sentence",
    "Each sentence that is not true is named"
   ],
   "out_of_scope": [
    "A repair of a page",
    "Program code"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "No merge, push or release",
    "Never run the full suite"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "vgr-5",
  "feature": "verify-gap-repair",
  "title": "Judge small pages on their own risk and take a check cell without a new plan",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "dfb7bf44-6e8b-418a-9f47-cad7d5fd6989",
   "b63ef81e-3a88-401f-bf43-f0056d1a5210",
   "4a79ab13-073c-44fe-bfe8-5b848c04fcda"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/proof.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/test_inputs.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "docs/knowledge/areas/verify-pipeline/ci-check-release-and-merge-gate.md",
   "docs/knowledge/areas/workflow-state/gates.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build the three contracts of D3, D4 and D5 in CONTEXT.md. (D3) In check_duty.rs: a Markdown page under docs/ matches no protected word, and decide() judges a cell whose counted files are all such pages on its own files and its own lines (the trailer commits of the cell, or the worktree diff limited to its files, the larger one). A high-risk or unknown lane, a hard-gate flag, a rigor floor, an unreadable diff and 30 lines or more keep the duty; the merge-door reason does not apply to it. (D4) In test_inputs.rs: docs/knowledge/ paths that an impact glob matches are inputs. Check that the merge door and the auto-commit of recorded knowledge in verbs/worktree still work with that. (D5) In check_cell_matches_approved_preview: accept the two kinds of added cell of D5, and let the dispatch door and the model guard find the role of such a cell; adding it to the stored approved packet with a mark and one audit row is the simplest way, inside the same lock as the write of the lane. A later bee cells update must not widen an added cell past D5; read how update treats packet cells first and reuse it. Keep the refusal text for all else and name in it the two kinds that need no gate. Extend the tests that exist in these files; few small cases in memory. Add two or three thin lines to the two knowledge pages.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "A small page change paid for an extra agent and a second plan approval while nothing at risk changed.",
   "truths": [
    "A pages-only cell under 30 lines in standard work owes no tester, also when another cell of the feature changed a protected path",
    "A code cell, a config change, harness text, high-risk work, a hard-gate flag, a large page change and unreadable data still owe the tester",
    "A knowledge page changed after the last green run asks for a new run at the merge door",
    "A check cell or a small page cell inside the approved scope can be added and dispatched with no new gate, and each other cell is refused as before",
    "Each addition is visible in the audit log"
   ],
   "out_of_scope": [
    "The worker brief and the skill texts (vgr-6)"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release",
    "No change of a duty for code, config, harness text, high-risk work or unreadable data"
   ],
   "source_quotes": [
    "giảm chi phí context và kiểm tra lặp, để leader tự quyết mức kiểm chứng theo rủi ro, nhất là tài liệu nhỏ trong phạm vi đã duyệt không phải thêm tester và duyệt lại kế hoạch vô ích. Giữ độ tin cậy, bảo vệ việc rủi ro và bằng chứng kiểm chứng."
   ]
  },
  "behavior_change": true
 },
 {
  "id": "vgr-6",
  "feature": "verify-gap-repair",
  "title": "Shorten the worker brief and teach the new rules",
  "lane": "standard",
  "role": "code",
  "deps": [
   "vgr-5"
  ],
  "decisions": [
   "dfb7bf44-6e8b-418a-9f47-cad7d5fd6989",
   "4a79ab13-073c-44fe-bfe8-5b848c04fcda",
   "e111fca2-cab1-418b-8cf1-3cf4c51bd216"
  ],
  "files": [
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/verb-shapes.md",
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/**",
   "skills/bee-swarming/references/**",
   "packages/bee-rs/crates/bee/src/verbs/drivers/**",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".claude/skills/**",
   ".agents/skills/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".codex/**",
   ".claude/agents/**",
   ".bee/prompts/**",
   "AGENTS.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md",
   "packages/bee/prompts/worker-cell.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "D6: in worker-cell.md the input list asks for AGENTS.md only when the host did not load it, and for a section of plan.md only when the cell names it; the learned-context line that the driver builds stops listing plan.md as required reading. Then change the texts that state the tester duty and the added slice (LEADER.md rule agents-never-zero-execution-workers, bee-planning SKILL.md and references, bee-swarming references, verb-shapes.md) in as few words as possible: small pages are judged on their own risk (D3), a check cell or small page cell in scope needs no new gate (D5). Make no text longer than it was by more than two lines; cut a sentence that the new rule makes untrue. Render the copies with the program of this worktree and never by hand: dev regen does render-skill-trees, render-codex-agents, onboard --repo-root . --apply and release-manifest --write, in that order; commit the tracked copies. Measure the size in bytes of one rendered worker brief before and after with the built program and give both numbers in the report.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agents_block_render_parity --test rule_index_parity --test pointer_integrity --test skill_command_refs --test repository_text_rules --test agent_text_unhobbled --test instruction_laws --test verb_doctrine_home && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "Each worker carried the whole plan through all its calls, and the texts must not ask for what the program no longer asks.",
   "truths": [
    "A worker brief no longer orders a read of the whole plan",
    "No active text asks for a tester or a new gate where bee asks for none",
    "The duty text for risky work is unchanged in meaning"
   ],
   "out_of_scope": [
    "Rust outside verbs/drivers"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release",
    "No change of a duty for code, config, harness text, high-risk work or unreadable data"
   ],
   "source_quotes": [
    "giảm chi phí context và kiểm tra lặp, để leader tự quyết mức kiểm chứng theo rủi ro, nhất là tài liệu nhỏ trong phạm vi đã duyệt không phải thêm tester và duyệt lại kế hoạch vô ích. Giữ độ tin cậy, bảo vệ việc rủi ro và bằng chứng kiểm chứng."
   ]
  },
  "behavior_change": true
 },
 {
  "id": "vgr-7",
  "feature": "verify-gap-repair",
  "title": "Check the rules against the real case and measure before and after",
  "lane": "standard",
  "role": "test",
  "deps": [
   "vgr-5",
   "vgr-6"
  ],
  "decisions": [
   "dfb7bf44-6e8b-418a-9f47-cad7d5fd6989",
   "b63ef81e-3a88-401f-bf43-f0056d1a5210",
   "4a79ab13-073c-44fe-bfe8-5b848c04fcda",
   "e111fca2-cab1-418b-8cf1-3cf4c51bd216"
  ],
  "files": [
   "docs/history/verify-gap-repair/reports/vgr-7.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Check one time, with the built program in a throwaway sandbox repository (never the real store), the old program .bee/bin/bee of main against the new build, the same steps: (1) a standard feature with one capped code cell that changes a protected path and its tester, and one capped page cell of about 13 lines whose name holds the word guard: the close preview owes a tester with the old one and not with the new one; (2) the same with 30 lines or more, with a page cell that also changes a code file, and in a high-risk feature: still owed; (3) a knowledge page changed after a green test record: the merge door asks for a new run; (4) add a check cell to an approved plan: count the commands that each program needs; dispatch prepare accepts the cell; (5) a code cell that is not in the packet, a page that no approved cell names and a stale plan are refused; an update that widens an added cell is refused. Use a unit test that exists in place of a sandbox step when it proves the same point, and name it. Put one fault in the new duty, the new input rule and the added-cell rule, in one build, and name the test that turns red; restore the code. Write reports/vgr-7.md in at most 35 lines with a table of before and after and one judge-verdict/1 block each for vgr-5 and vgr-6. Commit it, then run bee test --cell vgr-7. Repair nothing.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "The change relaxes a duty, so a separate reader must show that only the useless part is gone.",
   "truths": [
    "The report shows old and new behavior for the same steps",
    "The report names the refusal that stays for each risky case",
    "The program code is the same as the candidate after the run"
   ],
   "out_of_scope": [
    "A repair"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release",
    "No change of a duty for code, config, harness text, high-risk work or unreadable data"
   ],
   "source_quotes": [
    "giảm chi phí context và kiểm tra lặp, để leader tự quyết mức kiểm chứng theo rủi ro, nhất là tài liệu nhỏ trong phạm vi đã duyệt không phải thêm tester và duyệt lại kế hoạch vô ích. Giữ độ tin cậy, bảo vệ việc rủi ro và bằng chứng kiểm chứng."
   ]
  },
  "behavior_change": false
 },
 {
  "id": "vgr-8",
  "feature": "verify-gap-repair",
  "title": "Refuse work on a plan that changed after its approval",
  "lane": "standard",
  "role": "code",
  "deps": [],
  "decisions": [
   "028049cb-b484-460f-a7e4-7d753114878b"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/**",
   "docs/knowledge/areas/workflow-state/gates.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Build D7. One function in plan_packets.rs answers for a feature: None, or the refusal text with PLAN_CHANGED_AFTER_APPROVAL. It reads the approved packet (not the preview), the shape gate of the lane or state record and the bytes at advisor_plan_path; reuse gates_approved_with_plan and the helpers beside it. Call it in dispatch prepare for a cell (before a claim is made), in the one place that caps a cell (so finish, cap and --from-job share it) and in bee worktree merge before anything is written. A feature with no approved packet, or with the shape gate taken back, passes at once. An unreadable record or plan refuses. Check how advisor_plan_path finds the plan while the worktree is granted, and that the merge door compares the plan of the worktree. The text names both ways out with the exact commands: git checkout of the file, or bee gate --merge --approved false, edit, bee gate --merge --approved true. Extend the in-memory test that exists in plan_packets.rs: same bytes pass, changed bytes and a missing file refuse, gate taken back passes, a new approval passes. Two thin lines in gates.md.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "A script changed a frozen plan and no door saw it: the next worker would have worked on a plan that nobody approved.",
   "truths": [
    "A cell cannot be dispatched or capped, and the worktree cannot merge, when plan.md differs from the approved plan",
    "The refusal names how to restore the file and how to change the plan with an approval, and both ways work",
    "A feature with no approved packet works as before"
   ],
   "out_of_scope": [
    "Reading scripts in the write guard",
    "The close door"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release"
   ],
   "source_quotes": [
    "Sửa nốt lỗ hổng guard plan.md khi khóa mà script đã sửa được, kiểm đúng tình huống và đường sửa hợp lệ. Tự quyết cách làm gọn, tránh overtest."
   ]
  },
  "behavior_change": true
 },
 {
  "id": "vgr-10",
  "feature": "verify-gap-repair",
  "title": "Remove the text that permits a stamp in an approved plan",
  "lane": "standard",
  "role": "code",
  "deps": [
   "vgr-8"
  ],
  "decisions": [
   "028049cb-b484-460f-a7e4-7d753114878b"
  ],
  "files": [
   "skills/bee-planning/SKILL.md",
   "skills/bee-planning/references/plan-artifact.md",
   ".claude/skills/**",
   ".agents/skills/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".bee/bin/**",
   ".bee/onboarding.json",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Two lines still permit a write into an approved plan.md: skills/bee-planning/SKILL.md (\"a stamp may follow\") and references/plan-artifact.md (the approved_gate2 stamp). Make both say in the same length or less that an approved plan takes no write and that a change goes through bee gate --merge --approved false and a new approval. Change nothing else. Then run dev regen with the program of this worktree and commit the tracked copies.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test skill_command_refs --test repository_text_rules --test agent_text_unhobbled && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check",
  "must_haves": {
   "why": "The text sends a reader into a refusal.",
   "truths": [
    "No active text permits a write into an approved plan"
   ],
   "out_of_scope": [
    "Rust"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release"
   ],
   "source_quotes": [
    "Sửa nốt lỗ hổng guard plan.md khi khóa mà script đã sửa được, kiểm đúng tình huống và đường sửa hợp lệ. Tự quyết cách làm gọn, tránh overtest."
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "The verify runs the same manifest check with the program built in this worktree."
 },
 {
  "id": "vgr-9",
  "feature": "verify-gap-repair",
  "title": "Check the frozen plan with the real way around the guard",
  "lane": "standard",
  "role": "test",
  "deps": [
   "vgr-8",
   "vgr-10"
  ],
  "decisions": [
   "028049cb-b484-460f-a7e4-7d753114878b"
  ],
  "files": [
   "docs/history/verify-gap-repair/reports/vgr-9.md"
  ],
  "read_first": [
   "docs/history/verify-gap-repair/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Check one time with the built program in a throwaway sandbox made by control-bee, never the real store. Steps: an approved plan with one open cell in a feature worktree; change plan.md with a script that opens the file (python3 script.txt), as happened in part 2; the PreToolUse hook lets it pass; then dispatch prepare --claim refuses and the cell stays open; worktree merge refuses and changes nothing; a claimed cell does not cap. Then both ways out: restore the file and dispatch works; on a second change take the gate back, edit, approve with gate --merge, and dispatch works. Run the first step also with .bee/bin/bee of main to show the gap. Put one fault in the comparison, name the red test, restore the code. Write reports/vgr-9.md in at most 25 lines with one judge-verdict/1 block for vgr-8 (a FAIL check needs failure_signature). Commit it, then run bee test --cell vgr-9. Repair nothing.",
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee",
  "must_haves": {
   "why": "The author of a guard must not be the one who accepts it.",
   "truths": [
    "The report shows the old gap and the new refusal for the same script",
    "The report shows that both ways out work",
    "The program code is the same as the candidate after the run"
   ],
   "out_of_scope": [
    "A repair"
   ],
   "prohibitions": [
    "No code comments",
    "No bee state edited by hand",
    "Never run the full suite inside the cell",
    "No merge, push or release"
   ],
   "source_quotes": [
    "Sửa nốt lỗ hổng guard plan.md khi khóa mà script đã sửa được, kiểm đúng tình huống và đường sửa hợp lệ. Tự quyết cách làm gọn, tránh overtest."
   ]
  },
  "behavior_change": false
 }
]
```

## Test matrix

| Case | Input | Pass when |
|---|---|---|
| Map | a change of a file in src | the selection holds `--bin bee` with no filter |
| Guards | one fault for each rule group | the named test is red |
| Wave | the limit is ignored | the named test is red |
| Upgrade | an older source, a host hook | the named test is red |
| Resume | a cancelled, a paused and a finished job | the named test is red |
| Pages | 13 lines, 30 lines, pages with code, high-risk | free only in the first case |
| Added cell | check cell, named page, other page, code | the first two pass with no gate |
| Frozen plan | a script edit, a restore, a new approval | refused, then dispatch works |

## Open Questions

(none)

## Out of scope

Write guard tests, CI workflows, the verdict of Waggledance, a merge, a push and a release.
