---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Storage budget for the test data, the cache and the logs of bee

## Summary

Each project that uses bee gets fixed limits. A test runs in a folder that bee owns, stops at the limit, and gives its space back.

Mode: `high-risk` — 3 risk flags: public-contracts, cross-platform, covered-contract-change.
Why this is the least workflow that protects the work: the feature removes files, so a second person proves what it does not remove.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
architect skipped: the run folder of the verdict runner already gives the shape (owner, lock, meter).
tutorial skipped: docs/handbook/storage-budget.md is the page of the caller.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: sb-1, sb-2, sb-3, sb-6
- D2: see CONTEXT.md. Cells: sb-1, sb-2, sb-6, sb-7
- D3: see CONTEXT.md. Cells: sb-1, sb-5, sb-6, sb-7
- D4: see CONTEXT.md. Cells: sb-1, sb-4, sb-6, sb-8
- D5: see CONTEXT.md. Cells: sb-1, sb-5, sb-6, sb-7
- D6: see CONTEXT.md. Cells: sb-1, sb-6, sb-7
- D7: see CONTEXT.md. Cells: sb-4, sb-6, sb-9
- D8: see CONTEXT.md. Cells: sb-2, sb-6, sb-8
- D9: see CONTEXT.md. Cells: sb-1, sb-2, sb-6
- D10: see CONTEXT.md. Cells: sb-3, sb-6
- D11: see CONTEXT.md. Cells: sb-1, sb-2, sb-6
- D12: see CONTEXT.md. Cells: sb-4, sb-5, sb-6
- D13: see CONTEXT.md. Cells: sb-1, sb-6

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | A file lock proves life across sandboxes; the code has it. | read | docs/knowledge/areas/workflow-state/verdict-protocol.md:104 | The kernel says who is alive: a run holds an exclusive lock on `alive.lock` in its run folder |
| 2 | The test runner starts each declared command in one place, so one call can hold the limit. | read | packages/bee-rs/crates/bee/src/verbs/test_runner.rs:9 | (runDeclaredTests: run each declared command through a POSIX sh, capture |
| 3 | The old sweep skips a folder with no feature record. | read | packages/bee-rs/crates/bee/src/verbs/tmp_group.rs:408 | (false, Some("absent_no_before")) |

## Approach

One module holds limits, charge, run and reclaim, and each entry point calls it. Rejected: a longer `bee tmp sweep`, because it works after the damage and knows no owner. A file system quota, because it needs rights that an account does not have. A service, because the function must work without waggledance.

## Waves

sb-1. Then sb-7 and sb-3. Then sb-2 and sb-5. Then sb-4 and sb-8. Then sb-9. Then sb-6 on the committed candidate.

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
   "reason": "sb-1 to sb-5 and sb-7 to sb-9"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "sb-6"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the contract before the build"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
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
| A removal of a file that bee did not make | HIGH | sb-1 | sb-6 with a link, a foreign file and a live run |
| A limit that hides a test | HIGH | sb-1, sb-4 | sb-6 reads the exit code and the record |
| A project blocked after an upgrade | HIGH | sb-4 | sb-6 with old data above the limit |

## Cells

```json
[
 {
  "id": "sb-1",
  "feature": "storage-budget",
  "title": "Give each test run a managed folder with limits, reclaim, status and audit",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D9",
   "D11",
   "D13"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/*",
   "packages/bee-rs/crates/bee/src/main.rs",
   "packages/bee-rs/crates/bee/src/verbs/storage_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/registry.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/storage_contract.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   "docs/handbook/storage-budget.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Build the module src/storage (limits, charge, run, reclaim, audit) and the verbs `bee storage status|clean|audit|run` from D1 to D6, D9 and D11. For a simulated 24 hours, a test clock works only when the owner record of the run was made with it; status and each audit row then say test_clock. Expose a small Rust interface for sb-4: start a run, execute a command in it, end it. Record the interface in docs/handbook/storage-budget.md. Reserve the subcommand name `cache` for sb-2. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "The defaults apply with no config; a config makes a limit lower and never higher",
    "Two runs of one feature in two worktrees count together, and the run that passes the limit is stopped with its own exit code and the result storage_limit",
    "A pass removes data/ and keeps kept/; a failure, a stop and a crash keep data/ until 24 hours after the end",
    "A run whose lock is held is never reclaimed, also when its process id is not visible",
    "A link, a mount, a path outside the root, a changed owner record and a foreign entry are refused and named; a bad --feature or --keep is refused",
    "bee tmp sweep --all cannot reach a managed run",
    "With D13 false an agent session removes nothing, marks waits_for_owner and gives the command for the owner",
    "Many small files reach the limit through the charge of 4,096 bytes for each entry"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/*",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4, D5, D6, D9, D11, D13"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test verdict_acceptance_contract"
 },
 {
  "id": "sb-2",
  "feature": "storage-budget",
  "title": "Share unchanging runtimes one time for the machine inside the cache limits",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-1",
   "sb-7"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D1",
   "D2",
   "D8",
   "D9",
   "D11"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/cache.rs",
   "packages/bee-rs/crates/bee/src/storage/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/storage_group.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/storage_cache.rs",
   "docs/handbook/storage-budget.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Build `bee storage cache path|put|release|list` from D8 and D9 on the interface of sb-1. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "Two projects that ask for one key at the same time get one read-only entry and one build",
    "200 MB for a project and 2 GB for the machine count one time for each inode, not for each agent",
    "An entry with a live user is never removed; the least recently used free entry goes first",
    "A build that stops leaves no entry that looks complete",
    "status says machine, account or degraded with the reason"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/cache.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D8, D9, D11"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit",
    "No change of a right or of a cache that bee did not make"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_cache"
 },
 {
  "id": "sb-3",
  "feature": "storage-budget",
  "title": "Turn the logs of bee at 10 MB and read the old copies",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-1"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D1",
   "D10"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/fsutil.rs",
   "packages/bee-rs/crates/bee/src/storage/logs.rs",
   "packages/bee-rs/crates/bee/src/storage/mod.rs",
   "packages/bee-rs/crates/bee/src/lock.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_*.rs",
   "packages/bee-rs/crates/bee/src/verbs/timings.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/*",
   "packages/bee-rs/crates/bee/src/herding/*",
   "packages/bee-rs/crates/bee/src/hooks/*",
   "packages/bee-rs/crates/bee/src/verbs/blind/*",
   "packages/bee-rs/crates/bee/tests/storage_logs.rs"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Turn only a named list of logs; test-results.json never turns. First list each writer and reader of .bee/logs. Then turn a log in one shared place, and give the readers one shared way to read the old copies and the current file. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "Two processes that append at the limit lose no line and make one turn",
    "Two old copies stay at most",
    "Each reader that proves a cap, a dispatch or a cost finds a row in an old copy",
    "decisions, cells, backlog and audit records never turn"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/fsutil.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D10"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_logs --test verdict_protocol"
 },
 {
  "id": "sb-4",
  "feature": "storage-budget",
  "title": "Use the limits in bee test, the cell and merge tests, the write guard and the session start",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-1",
   "sb-7"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D4",
   "D7",
   "D12"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/*",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/storage/growth.rs",
   "packages/bee-rs/crates/bee/src/storage/mod.rs",
   "packages/bee-rs/crates/bee/tests/storage_entry_points.rs",
   "packages/bee/LEADER.md",
   ".bee/LEADER.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Connect the interface of sb-1 to the entry points of D12 and build the growth check of D7. Add one short rule to the leader doctrine: a test that makes data runs through `bee storage run`. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "bee test and the declared tests of a cell and of a merge run in a managed folder; a storage limit is red with a clear text",
    "Old data from before an upgrade does not block a project; growth above the limit refuses a shell command that names a scratch path and names the way out",
    "bee storage commands and plain reads always pass the guard",
    "The guard measures with a time limit and a stored result, so a normal command stays fast",
    "A session start reclaims finished runs and never blocks on a failure"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D4, D7, D12"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_entry_points && bash .bee/verify/core/run-core --build --only K1-write-guard,K2-merge,K7-test-records --out .bee/tmp/storage-budget/core-4"
 },
 {
  "id": "sb-5",
  "feature": "storage-budget",
  "title": "Run the core journeys inside a managed folder with an empty Git template",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-1",
   "sb-7"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D3",
   "D5",
   "D12"
  ],
  "files": [
   ".bee/verify/core/run-core",
   ".bee/verify/core/lib.sh",
   ".bee/verify/core/README.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Put the heavy part of a run in the managed run of sb-1 and set GIT_TEMPLATE_DIR in lib.sh. Set both variables after clean_environment, which removes BEE_* and GIT_*. With --build a missing storage verb is a failure. After a pass --out holds no project tree when D13 permits a removal. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "No sample hook is copied into a test repository",
    "After a pass only the results, the transcripts and the small logs stay; after a failure the project of the case stays 24 hours",
    "Ten passes in a row do not grow the used space without an end",
    "The verdict and the exit code of run-core are the same as before for a pass, a failure and a case that did not run"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/run-core",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D3, D5, D12"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash .bee/verify/core/run-core --build --only K6-gates --out .bee/tmp/storage-budget/core"
 },
 {
  "id": "sb-6",
  "feature": "storage-budget",
  "title": "Prove the storage limits on isolated projects",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "sb-1",
   "sb-2",
   "sb-3",
   "sb-4",
   "sb-5",
   "sb-7",
   "sb-8",
   "sb-9"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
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
   "D13"
  ],
  "files": [
   ".bee/verify/core/cases/K10-storage.py",
   ".bee/verify/core/README.md",
   ".bee/tmp/storage-budget/*"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. Read CONTEXT.md, write the case from it before you read the implementation, then run it on the committed candidate and run `bee verify affected --base main`. Use the link shape of lib.sh make_source and compare the SHA-256 of the link targets. Report each entry point as pass, fail, missing or skipped. Measure a representative set before (base e3da8979e) and after. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "Two isolated projects at the same time stay inside small limits",
    "Pass, failure, simulated 24 hours, crash and a live run each give the state of D5",
    "A file outside the scope has the same SHA-256 before and after each reclaim",
    "Repeated runs do not grow without an end; the numbers before and after are in the result"
   ],
   "artifacts": [
    {
     "path": ".bee/verify/core/cases/K10-storage.py",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4, D5, D6, D7, D8, D9, D10, D11, D12, D13"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit",
    "No change of the code under test"
   ],
   "open_choices": []
  },
  "verify": "bash .bee/verify/core/run-core --build --only K10-storage --out .bee/tmp/storage-budget/core"
 },
 {
  "id": "sb-7",
  "feature": "storage-budget",
  "title": "Remove by folder handle, see a process that left the group, and give a short temp path",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-1"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D2",
   "D3",
   "D5",
   "D6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/reclaim.rs",
   "packages/bee-rs/crates/bee/src/storage/run.rs",
   "packages/bee-rs/crates/bee/src/storage/record.rs",
   "packages/bee-rs/crates/bee/src/storage/shared.rs",
   "packages/bee-rs/crates/bee/src/storage/status.rs",
   "packages/bee-rs/crates/bee/src/storage/charge.rs",
   "packages/bee-rs/crates/bee/src/storage/audit.rs",
   "packages/bee-rs/crates/bee/tests/storage_contract.rs",
   "docs/handbook/storage-budget.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/storage/reclaim.rs",
   "packages/bee-rs/crates/bee/src/storage/run.rs",
   "packages/bee-rs/crates/bee/src/storage/record.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Repair four points that the leader found in commit d3cc62441. (1) reclaim.rs remove_entry_by_entry works by path, so a parent folder that becomes a link during the walk leads outside. On unix open data/ and each folder with openat, O_DIRECTORY and O_NOFOLLOW, compare device and inode of the handle with what was checked, and remove with unlinkat relative to that handle. On another system keep the path walk and check each parent again before each removal. (2) A process that calls setsid leaves the group, so a pass can free data/ while it still works there. Let the child inherit the lock file handle, so each descendant that keeps it holds the lock also in another sandbox; after the end of the group, free data/ only when a new handle can take the lock. On Linux also look in /proc for a visible process with its working folder, root, an open file or BEE_RUN_DIR in this data/. When one is found, keep data/ for 24 hours, name the process id, and never stop it. (3) data/tmp is longer than the 108 bytes that a unix socket path permits in a normal checkout. Set TMPDIR, TMP and TEMP to a short link that bee makes in the system temp folder with an exclusive create and that points to data/tmp; when it cannot be made, use the long path and say so in the record. Remove only that one link at the end, after a check that it still points there; the record names it, so a later command can remove it after a crash. Set GIT_CEILING_DIRECTORIES to the real data/ folder, so a test does not find the repository around it. (4) `bee storage status --physical` gives Exclusive plus Set shared from `btrfs filesystem du -s --raw` when that program and file system are present, else `not measured`. The audit row of a removal has the free bytes of the file system before and after, and says that other programs change this number too. Keep each present test and add a test for each point; the swap of a parent folder and the free after a descendant can be proved without a removal by a refusal. Another worker changes fsutil.rs, lock.rs and storage/logs.rs at the same time: a compile error there is not yours; wait and try again. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer. The release manifest is generated and another worktree holds it: do not write it, and name it in the report as work for the integration.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "A parent folder that becomes a link during a removal never leads outside data/",
    "A pass with a live descendant outside the group keeps data/ and names the process",
    "A test can make a unix socket below TMPDIR in a checkout with a long path",
    "A git command in data/ does not find the repository around it",
    "status --physical gives a number on btrfs and not measured elsewhere"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/reclaim.rs",
     "substantive": "removal by handle, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4, D5, D6, D9, D11, D13"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test verdict_acceptance_contract"
 },
 {
  "id": "sb-8",
  "feature": "storage-budget",
  "title": "Stop each process of a run at the limit, bound a cache build, and register the storage tests",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-7",
   "sb-2"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D4",
   "D8",
   "D14",
   "D15"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/run.rs",
   "packages/bee-rs/crates/bee/src/storage/shared.rs",
   "packages/bee-rs/crates/bee/src/storage/cache.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   ".bee/config.json",
   "packages/bee-rs/crates/bee/tests/storage_contract.rs",
   "packages/bee-rs/crates/bee/tests/storage_cache.rs",
   "docs/handbook/storage-budget.md"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/storage/run.rs",
   "packages/bee-rs/crates/bee/src/storage/shared.rs",
   "packages/bee-rs/crates/bee/src/storage/cache.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Close the open points of sb-2, sb-5 and sb-7. (1) Close one gap of D4 in storage/run.rs and storage/shared.rs: at the limit bee ends only the process group of its child with SIGKILL. A command that `timeout` starts is in its own group (run-core does this for each case), so it goes on and writes after the stop. At the limit, end each descendant of the child of this run too, also one in its own group; find it from the child before the kill, and never signal a process that is not a descendant of this run. Test it with one tiny writer below `timeout`, in one folder with a small limit: after exit 90 it writes no more bytes. (2) Known from sb-7: with piped output Run::execute waits until the pipe closes, so a descendant that left the process group and keeps the pipe blocks it. An entry point that captures output must not hang on that: end the wait after the command has ended, report the process that still holds the data as in_use, and test it with a descendant that ends by itself. (3) `bee storage cache put -- <command>` has no limit while the command runs. Measure staging during the build with the Meter of run.rs, stop the build at the smaller cache limit, make no entry and give storage_limit. (4) The eviction of a cache entry and the sweep of a stopped build have no test. Add ignored tests for them in the form of D14; you do not run them. (5) test_impact_map is red: give storage_contract, storage_logs, storage_cache and storage_entry_points (another worker makes the last file now) a rule in the test_impact of .bee/config.json, in the form of the present rules, and change nothing else there. (6) router.rs usage list: add the storage cache lines and --physical. Another worker changes storage/mod.rs, storage/growth.rs, hooks and verbs at the same time: a compile error there is not yours; wait and try again. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer. The release manifest is generated and another worktree holds it: do not write it, and name it in the report as work for the integration. SMALLEST TEST (order of the owner, 2026-12-26, before any older text here): use the fewest throwaway folders that prove the claim, use them again in place, and make no repository for each case. Run again only the step that failed or that a change touches. Do not run the whole core set or K5 for numbers. A check that needs one more isolated place gives its reason first. Keep each check that protects data from loss.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "At the limit a descendant in its own process group stops too, and a process outside the run gets no signal",
    "Captured output does not hang on a descendant that keeps the pipe",
    "A cache build stops at the cache limit and leaves no entry",
    "Each storage test file has a rule in test_impact"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/run.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4, D5, D6, D9, D11, D13"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache"
 },
 {
  "id": "sb-9",
  "feature": "storage-budget",
  "title": "Show the growth of the scratch areas, keep the growth check alive for a large area, and make the knowledge checks green",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "sb-4",
   "sb-8"
  ],
  "decisions": [
   "6bdc434e-8702-4b1e-9a15-2e65ce4fcf7e",
   "D7",
   "D11",
   "D13",
   "D15"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/storage/growth.rs",
   "packages/bee-rs/crates/bee/src/storage/status.rs",
   "packages/bee-rs/crates/bee/src/verbs/storage_group.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/tests/storage_entry_points.rs",
   "docs/handbook/storage-budget.md",
   "docs/knowledge/*"
  ],
  "read_first": [
   "docs/history/storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/storage/growth.rs",
   "packages/bee-rs/crates/bee/src/storage/status.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/scratch_growth.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-boundary-discipline",
   "bee-principle-make-operations-idempotent"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Finish D7, which sb-4 left open. (1) `bee storage status` measures .bee/tmp and .bee/spikes again with no time limit and shows baseline, charge, growth, limit, the time of the measurement, `unmeasured`, `baseline_lost`, and that a write through a hidden target is not seen by the guard. (2) An area that takes more than 1.5 s to measure never gets a baseline, so the guard never works for the large areas that this feature is about. Let `bee storage status` and `bee storage clean` (the session start already runs clean as its own process) store the measurement and the first baseline with no time limit. When the guard cannot measure in its time, it judges the last stored charge and says how old it is; with no stored charge it stays unmeasured and says so. (3) Give a person a way to set a new baseline after baseline_lost or after the owner removed old data: one flag on `bee storage clean`, with a preview, one audit row, and the D13 rule that an agent session is refused, because an agent that sets its own baseline has no limit. (4) Update registry_payload.json, the usage list, the handbook and R17d. (5) The test knowledge_ratchet is red: the generated indexes are stale and not_canonical is 62 against 60. Run `bee knowledge index` of the built program (this brief permits it), and repair the two concepts of this feature, rust-runtime/shared-cache.md and workflow-state/log-turning.md, so that the count goes back; do not raise the baseline and do not mark something as proven that is not. Rules: no code comment except a SAFETY line. No new dependency. Work offline. Write docs in Simplified Technical English. Reuse lock, kill_group and Meter ideas of src/verbs/verdict/scratch.rs; do not make a second copy of logic that can be shared. MACHINE POLICY: you must not remove a folder tree or clean up, also after a test, and you write no script that does it. The product code of D5 removes entry by entry through one function; its tests that remove a file run only with BEE_STORAGE_REMOVAL_TESTS=1, which you never set, and your report names them as not run. On this machine D13 answers false. Test only with throwaway folders that the test makes, with small limits; never point a test or a command at .bee/tmp/nav, .bee/tmp/cni or another worktree. Do not touch verbs/nav/*, verbs/verify/mod.rs, verbs/verify/lifecycle/*, verbs/worktree/phases.rs, onboard/apply.rs, onboard/mod.rs, K5-code-nav.py, K5_host.py or scripts/code-nav/*. Commit one time on wt/storage-budget with the cell trailer. The release manifest is generated and another worktree holds it: do not write it, and name it in the report as work for the integration. SMALLEST TEST (order of the owner, 2026-12-26, before any older text here): use the fewest throwaway folders that prove the claim, use them again in place, and make no repository for each case. Run again only the step that failed or that a change touches. Do not run the whole core set or K5 for numbers. A check that needs one more isolated place gives its reason first. Keep each check that protects data from loss.",
  "must_haves": {
   "why": "Two features left 1,018,441 test files because no limit and no reclaim exists.",
   "out_of_scope": [
    "a release",
    "an upgrade of other repositories",
    "the removal of existing test data"
   ],
   "truths": [
    "status shows the growth of the scratch areas and names unmeasured and baseline_lost",
    "The guard refuses growth above the limit also when the area is too large to measure in its time",
    "An agent session cannot set a new baseline",
    "knowledge_ratchet passes with its present baseline"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/storage/growth.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4, D5, D6, D9, D11, D13"
   ],
   "prohibitions": [
    "No removal outside data/ of a run that has the owner record of this store",
    "No test is skipped or made weaker to stay in a limit"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_entry_points --test storage_contract --test knowledge_ratchet"
 }
]
```
