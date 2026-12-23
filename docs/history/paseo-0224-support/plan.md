---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Support Paseo 0.22.4 and keep one workspace for each worktree

## Summary

Many workers can start at the same time in one worktree, and Paseo shows one workspace for it. A worktree that bee registers gets its workspace at once. A worker still starts when its recorded workspace was archived.

Mode: `standard` — 2 risk flags: external-systems, multi-domain.
Why this is the least workflow that protects the work: one code cell for one mechanism, one independent tester with a real process race, one knowledge cell.

Playbook: `skills/bee-planning/playbooks/bugfix/bug-fix.md` (class index `skills/bee-planning/playbooks/bugfix.md`).

## Requirements (from CONTEXT.md)

- D1, D2: a lock with the checkout root as its key; read again inside the lock; no create without the lock.
- D3: `bee worktree register` makes the record and tries the Paseo registration.
- D4: a recorded id that is not active is replaced.
- D5: the list includes background workspaces.
- D6: extra workspaces are named, never archived.
- D7: the search after a failed spawn also finds background agents.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The record is read with no lock before the create | read | packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs:20 | `let record = ws::record_for_dir(main_root, dir);` |
| 2 | A recorded id is returned with no check | read | packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs:22 | `return Ok(id);` |
| 3 | The workspace list has no background flag | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:573 | `vec!["workspace".to_string(), "ls".to_string(), "--json".to_string()]` |
| 4 | Paseo hides background workspaces without the flag | ran | `paseo workspace ls --help` | `Include background workspaces` |
| 5 | A spawn with an archived workspace fails | ran | `paseo run --no-wait --json --workspace wks_328ab415a3d559e0 --provider claude/haiku ok` | `Workspace not found: wks_328ab415a3d559e0` |
| 6 | The register verb makes no workspace record | ran | `rg -n register_workspace packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs` | (no output) |
| 7 | A store lock with a live holder is not taken for 1 hour, so a slow Paseo call cannot lose the lock | read | packages/bee-rs/crates/bee/src/lock.rs:27 | `const HARD_STALE_MS: u128 = 3_600_000;` |

## Discovery

The leader reproduced the fault with 5 real `bee herding run` processes against a stateful copy of the Paseo CLI: 5 creates and 5 workspaces, with a record and without one. CONTEXT.md holds the comparison of each CLI call with 0.22.4. The advisor review ran before this plan and partly confirmed the cause; its corrections are in CONTEXT.md.

## Approach

Fix the mechanism in `ensure_and_record`, because each caller goes through it.

Rejected: a lock with the record id as its key (a registered worktree has no record); an archive of the extra workspaces by directory (it can archive the owner's own workspace and its agents); only a second list after the create (two processes can still both create).

Waves: serial. The writer needs the code, and the tester reads the final state of both.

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
   "reason": "p24-1 makes the fix."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "p24-3 verifies the contracts independently."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "writer",
   "reason": "p24-2 consolidates the knowledge."
  },
  {
   "stage": "stage-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "stage-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "The leader did this inline, or this work does not need it."
  }
 ]
}
```

## Risk map

- The lock stops workers that start today — MEDIUM — the one fact: a waiting process gets the lock when the first create ends, and then only lists — Lands in: p24-1 — proof: `python3 .bee/tmp/race_run.py` with 5 real processes gives 5 finished runs and 1 create.
- The active check replaces a good id — MEDIUM — the one fact: an id is replaced only when the list was read and does not hold it, background rows included — Lands in: p24-1 — proof: a test with an unreadable list and a test with a background row.

## Shape

Epic map: one epic, the Paseo workspace of a worktree. One slice: p24-1, p24-2, p24-3 in that order. Proof needed: the real process race and a live worker on 0.22.4.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| p24-1 | Give each worktree one Paseo workspace | paseo_ws.rs, registry.rs, herding/paseo.rs, herding/run.rs, two knowledge concepts | — | five workers started together share one workspace; `bee worktree register` names the workspace | the scoped tests and the real process race |
| p24-2 | Consolidate the knowledge and write the delivery | docs/knowledge/**, docs/history/paseo-0224-support/delivery.md (new) | p24-1 | the knowledge store describes the new behavior | `.bee/bin/bee knowledge check` |
| p24-3 | Test the workspace contract with races and a live worker | tests in paseo_ws.rs, registry.rs, paseo.rs, run.rs, tests/paseo_live_contract.rs | p24-1, p24-2 | each contract has a test that is red on the old code | the scoped tests, red on main and green on head, and the live contract test |
| p24-4 | Stop the upkeep version test from failing with a busy script file | upkeep_group.rs (tests only) | p24-3 | the full suite does not fail by chance | 100 green runs of the test group |

Amended 2026-12-23: p24-4 was added because the full suite failed one time in this test and the leader measured 2 red of 40 runs.

```json
[
 {
  "id": "p24-1",
  "feature": "paseo-0224-support",
  "lane": "standard",
  "role": "code",
  "title": "Give each worktree one Paseo workspace",
  "status": "open",
  "behavior_change": true,
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md"
  ],
  "read_first": [
   "docs/history/paseo-0224-support/CONTEXT.md",
   "docs/history/paseo-0224-support/plan.md"
  ],
  "action": "Implement CONTEXT D1 to D7. The helper names are your choice; the contract is this. (1) herding/paseo.rs: workspace_ls_argv adds --background. A single list helper calls it and, when the error text says the option is unknown, calls the form without the flag. ensure_workspace finds the row by canonical directory and uses a visible row before a background row. ls_label_argv adds -a (D7). (2) verbs/worktree/paseo_ws.rs ensure_and_record: target = the root of the checkout that holds dir (the root of its record, or else the nearest ancestor with a .git entry, or else dir). First, without a lock: a recorded id that is in the readable list is returned; a recorded id with an unreadable list is also returned. In all other cases take lock::acquire_store_lock on main_root with a name made from the canonical target path, and a wait budget of about 45 seconds (one holder makes at most two calls of 15 seconds). Do the project list before the lock. Inside the lock read the record and the list again, return an active recorded id, or use a row for the target, or create; then write the id to the record when a record exists, and release. A busy lock returns an error that tells the reader to run the command again; never create without the lock. When the list shows more than one row for the target, print one stderr line that names each extra id, says that an archive also archives the agents in it, and gives the command paseo workspace archive <id>. (3) herding/run.rs resolve_paseo_workspace: inside Paseo it always goes through ensure_and_record. Outside Paseo it returns the recorded id only when the list holds it or is not readable, and otherwise None. Keep the FIX text of a failure correct for a busy lock. (4) verbs/worktree/registry.rs run_register: after the bootstrap, call ws::register_workspace with the same id, kind worktree, the worktree root, the current branch when git gives it, and then paseo_ws::register. Put the result in the JSON answer under the same key that worktree new uses (paseoWorkspace) and print one text line. A Paseo error or a record error does not fail the register: it is shown. (5) Correct the existing tests that pin the old argv or the no-call fast path. (6) Update the two knowledge concepts with the behavior, in ASD-STE100 English. Prove the race with the real binary: build, copy the built binary to .bee/tmp/, check a new string in the copy, then run python3 .bee/tmp/race_run.py <copy> <new-name> none and the same with record; both must show 1 create, 1 workspace and 5 finished runs. Write no code comments.",
  "must_haves": {
   "why": "Five workers that start together in one worktree make five Paseo workspaces, and an archived workspace stops every worker.",
   "out_of_scope": [
    "An archive of an extra workspace",
    "The minimum Paseo version",
    "The new contract tests: a separate tester adds them"
   ],
   "truths": [
    "five concurrent runs in one worktree share one Paseo workspace, with a record and without one",
    "bee worktree register makes the workspace record and shows the Paseo result",
    "a recorded id that is not active is replaced; a background id and an unreadable list keep the id",
    "an extra workspace is named and not archived"
   ],
   "prohibitions": [
    "No create without the lock",
    "No archive of a workspace outside the teardown"
   ]
  },
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- paseo worktree::registry worktree::tests workspace_store",
  "decisions": [
   "d4fa93de-29d5-4310-a939-0f6be803dd4c"
  ],
  "deps": [],
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md"
  ]
 },
 {
  "id": "p24-2",
  "feature": "paseo-0224-support",
  "lane": "standard",
  "role": "writer",
  "title": "Consolidate this feature's knowledge and write its delivery",
  "status": "open",
  "files": [
   "docs/knowledge/**",
   "docs/history/paseo-0224-support/delivery.md"
  ],
  "read_first": [
   "docs/history/paseo-0224-support/CONTEXT.md",
   "docs/history/paseo-0224-support/plan.md"
  ],
  "action": "Run the writer consolidation step on this feature: run `bee knowledge consolidate --feature paseo-0224-support`. Dedupe and trim the deltas the cells wrote, anchor each concept to the code it describes, never restate code, and write docs/history/paseo-0224-support/delivery.md listing the concepts changed and why, one line each. Run `bee knowledge index` so that the index is current, then `.bee/bin/bee knowledge check` green. One commit. A tester cell follows; it adds tests only.",
  "must_haves": {
   "why": "docs/knowledge is the state layer; a concept that lags the code misleads the next reader.",
   "out_of_scope": [
    "code",
    "skills/"
   ],
   "truths": [
    "area and pattern concepts describe the feature's changes, anchored to code",
    "docs/history/paseo-0224-support/delivery.md lists every concept the feature changed"
   ],
   "artifacts": [
    {
     "path": "docs/history/paseo-0224-support/delivery.md",
     "substantive": "the feature's delivery record"
    }
   ],
   "key_links": [
    "the delivery lands in the same merge as the code"
   ],
   "prohibitions": [
    "No restating of code in area concepts"
   ]
  },
  "verify": ".bee/bin/bee knowledge check",
  "decisions": [
   "d4fa93de-29d5-4310-a939-0f6be803dd4c"
  ],
  "deps": [
   "p24-1"
  ],
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md"
  ]
 },
 {
  "id": "p24-3",
  "feature": "paseo-0224-support",
  "lane": "standard",
  "role": "test",
  "title": "Test the workspace contract with races and a live worker",
  "status": "open",
  "behavior_change": false,
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/tests/paseo_live_contract.rs"
  ],
  "read_first": [
   "docs/history/paseo-0224-support/CONTEXT.md",
   "docs/history/paseo-0224-support/plan.md"
  ],
  "action": "Read the code of p24-1 as an independent tester. Check first which rows of the plan's Test matrix the present tests already pin, and add only the missing ones. Use a stateful fake Paseo client for the concurrent rows: threads that call ensure_and_record at the same time, with a short sleep between the list and the create, and assert on the stored workspaces, not on a call list only. The live contract file gets one read-only test that workspace ls --background --json rows carry workspaceId, cwd and background. Show that each new behavior test is red on the old code: put the old body back in your own working copy for the run, record the red output, and restore it. Then run the real process race: build, copy the binary to .bee/tmp/, and run python3 .bee/tmp/race_run.py <copy> <new-name> none and record. Change product code only for a defect that a test shows, and report it. Write no code comments. Keep each test free of a dependence on environment variables of the process.",
  "must_haves": {
   "why": "The author of the fix cannot certify it.",
   "out_of_scope": [
    "New product behavior"
   ],
   "truths": [
    "each row of the Test matrix has a test or a recorded run",
    "the concurrent tests are red on the old code and green on the new code"
   ],
   "prohibitions": [
    "No test that only repeats the implementation's call list"
   ]
  },
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- paseo worktree::registry worktree::tests workspace_store",
  "decisions": [
   "d4fa93de-29d5-4310-a939-0f6be803dd4c"
  ],
  "deps": [
   "p24-1",
   "p24-2"
  ],
  "affects_skills": [],
  "affects_specs": []
 },
 {
  "id": "p24-4",
  "feature": "paseo-0224-support",
  "lane": "standard",
  "role": "test",
  "title": "Stop the upkeep version test from failing with a busy script file",
  "status": "open",
  "behavior_change": false,
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs"
  ],
  "read_first": [
   "docs/history/paseo-0224-support/CONTEXT.md",
   "docs/knowledge/patterns/20260825-a-flake-is-a-defect-in-the-tests-mechanism.md"
  ],
  "action": "The full suite of this feature failed one time in verbs::upkeep_group::tests::an_installed_binary_reporting_an_older_version_is_read_from_rs_info: left None, right Some((2.134.0, 2.135.0)). The leader measured 2 red of 40 runs of the upkeep_group tests alone. The test writes a script and runs it at once; a process that another test thread forks can hold the write handle, so the start fails with Text file busy (ETXTBSY) and binary_older_than_source gives None. First confirm that cause by a measurement. Then fix the mechanism in the test, with the method the pattern file names and the repo uses in herding/run.rs tests, not with a retry of the test. The second half of the test expects None, so a failed start also passes there: make it show that the script ran. Do not change product code. Show the result of 100 runs of the upkeep_group tests before and after. Write no code comments.",
  "must_haves": {
   "why": "The full suite must be green before the merge, and a test that fails by chance hides a real red.",
   "out_of_scope": [
    "Product code",
    "Other tests with the same weakness: name them in found"
   ],
   "truths": [
    "the upkeep_group tests are green in 100 of 100 runs",
    "the second half of the test fails when the script does not start"
   ],
   "prohibitions": [
    "No retry of the test and no ignore"
   ]
  },
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- upkeep_group::",
  "decisions": [
   "d4fa93de-29d5-4310-a939-0f6be803dd4c"
  ],
  "deps": [
   "p24-3"
  ],
  "affects_skills": [],
  "affects_specs": []
 }
]
```

## Test matrix

| Row | Scenario | Expected |
|---|---|---|
| Happy | 5 concurrent ensures, no record | Pass when the fake Paseo has 1 workspace |
| Happy | 5 concurrent ensures, record without an id | Pass when the fake has 1 workspace and the record holds its id |
| Happy | register inside Paseo | Pass when the record exists and holds the workspace id |
| Edge | recorded id not in the list | Pass when the new id is returned and recorded |
| Edge | recorded id in the list as a background row | Pass when the same id is returned and no create ran |
| Edge | the list is not readable | Pass when the recorded id is returned |
| Edge | Paseo does not know `--background` | Pass when the call without the flag ran and its answer is used |
| Edge | two workspaces for one directory | Pass when the message names the extra id and no archive ran |
| Error | a live process holds the lock | Pass when an error says to run again and no create ran |
| Error | a create that timed out left a workspace | Pass when the next ensure uses that workspace |
| Behavior change | 5 real processes on main and on head | Pass when main gives 5 creates and head gives 1 create |

## Open Questions

(none)

## Out of scope

- The archive of the 4 extra workspaces of project anphabe-goglbe.
- A release.
- The minimum Paseo version.
