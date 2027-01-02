---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: verify-gap-repair

## Summary

Before a merge, bee now also runs the small tests that already exist for its own program. About ten small tests return for the places where a fault stays green today: the worker guard, the wave of workers, the resume of a job and the upgrade of a project. An independent tester breaks each behavior and shows that a test turns red. The program itself does not change.

Mode: `standard` — 1 risk flag: harness control (`.bee/config.json`)
Playbook: skills/bee-planning/playbooks/feature/feature.md
Why this is the least workflow that protects the work: one code worker shares one build, one independent tester breaks the code one time, one writer.

## Requirements (from CONTEXT.md)

- D1 (`b9fecdad-f26a-421f-9a3f-d0f3462b74e7`): the map runs every test of the program binary.
- D2 (`15df9de8-de4b-4ef8-ae05-3b911fc4631f`): only a few small tests, each proven red.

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

## Discovery

The audit of v2.148.0 read the map, the workflows, the tests at the tag and the removed tests at `1352cf61a~1`. Each tested function takes its inputs as arguments, so no test needs a pane, a network or a home folder.

## Approach

Change one line of the map, then add tests beside the code that they protect (D1, D2).

- Rejected: a new integration target for resume. It adds a link step to each run.
- Rejected: the write guard tests. They need a large fixture with a linked worktree.
- Rejected: a filter list in the map for each module. It must grow with each test and can go stale.
- architect skipped: no new type or interface.
- hat wave skipped: no program behavior changes and the audit already compared the options.

Waves: vgr-1, then vgr-2, then vgr-3, then vgr-4 (added because the close door owes vgr-3 a separate check). Each one reads the result of the one before. One code worker, because all tests compile into one binary.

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

## Shape

| Phase | What changes | Why now | Demo | Unlocks |
|---|---|---|---|---|
| 1 | The map, the tests and their proof | the gap is open in the released version | a broken guard turns the check red | — |

One slice.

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

## Open Questions

(none)

## Out of scope

Write guard tests, CI workflows, the verdict of Waggledance, a merge, a push and a release.
