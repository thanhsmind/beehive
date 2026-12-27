---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Undo the storage budget and all core journeys

## Summary

bee loses its storage limits and the check that stops work because of them. All core journeys go. Every other guard stays, but no end-to-end run checks it.

Mode: `high-risk` — 2 risk flags: public-contracts, covered-contract-change.
Why this is the least workflow that protects the work: the change edits the write guard and the test runner, so a second person proves that the other guards hold.
Playbook: skills/bee-planning/playbooks/refactor/refactoring.md.
No hat wave: the request is a clear removal, and the shape is the undo of one known merge.

## Requirements (from CONTEXT.md)

- D1: the storage limits go in full. Cells: usb-1, usb-3
- D2: nothing else changes. Cells: usb-1, usb-3
- D3: all core journeys go. Cells: usb-2, usb-3
- D4: history and data stay. Cells: usb-1
- D5: no unit test comes back. Cells: usb-1, usb-2

## Load-bearing claims

A `read` row quotes the line at its anchor. A `ran` row quotes the output.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The growth check blocks a shell command from one place in the write guard. | read | packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs:428 | match scratch_growth(&root_pb, command) |
| 2 | bee test enters the managed run through one helper. | read | packages/bee-rs/crates/bee/src/verbs/test_runner.rs:701 | let mut managed = start_run(root); |
| 3 | The session start spawns the reclaim from one function. | read | packages/bee-rs/crates/bee/src/hooks/session_init.rs:107 | reclaim_finished_runs(&root); |
| 4 | The log turn hangs on one line of the append helper. | read | packages/bee-rs/crates/bee/src/fsutil.rs:197 | crate::storage::logs::turn_if_full |
| 5 | No release holds the storage merge. | ran | git merge-base --is-ancestor 2820bfa76 v2.140.0 && echo storage-released || echo storage-NOT-released | storage-NOT-released |

## Discovery

`git merge-tree` of the undo on main gives 69 files, 196 lines added and 6,599 removed, with conflicts in 11 files. The tree has no other caller of the storage module.

The independent plan check found three faults, now corrected: file scopes that missed nested folders, the loss of the code-navigation mirror pages, and an end condition that hit an older rule.

## Approach

Undo the merge, then solve the 11 conflicts by hand. Rejected: keep the limits behind a switch, because the owner asked for the removal. Rejected: a full `git revert`, because it also removes history records.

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
   "reason": "usb-1 and usb-2"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "usb-3"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the plan before the build"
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

| Risk | Where | Answer |
|---|---|---|
| The undo takes out later work of main | session_init.rs, registry_payload.json, docs/knowledge | The conflicts are solved by hand, and usb-3 compares the diff with the storage merge |
| Another guard gets weaker | hooks/write_guard/main.rs | Only the growth block goes; usb-3 sends a secret read and a push |
| The verdict runner loses its lock and its stop | verbs/verdict/scratch.rs used storage/shared.rs | The undo puts both back in scratch.rs; verdict_protocol tests it |
| Guards lose their only end-to-end check | .bee/verify/core | The owner chose this. usb-3 drives the main guards one time by hand |
| A log grows with no limit | .bee/logs | Release 2.140.0 has the same behavior; the owner asked for no limits |

## Shape

usb-1, then usb-2, then usb-3. The first two share the config, the feature map and the manifests, so they do not run together.

## Cells — current slice (preview)

```json
[
 {
  "id": "usb-1",
  "feature": "undo-storage-budget",
  "title": "Remove the storage limits and everything that uses them",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D4"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/storage/**",
   "packages/bee-rs/crates/bee/src/verbs/storage_group.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/**",
   "packages/bee-rs/crates/bee/src/hooks/**",
   "packages/bee-rs/crates/bee/src/verbs/**",
   "packages/bee-rs/crates/bee/src/fsutil.rs",
   "packages/bee-rs/crates/bee/src/lock.rs",
   "packages/bee-rs/crates/bee/src/main.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/storage_*.rs",
   "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt",
   ".bee/config.json",
   ".bee/onboarding.json",
   ".bee/LEADER.md",
   "packages/bee/LEADER.md",
   ".bee/verify/verify-app/**",
   ".agents/skills/verify-app/**",
   ".claude/skills/verify-app/**",
   "docs/handbook/storage-budget.md",
   "docs/knowledge/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/undo-storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Undo the merge 2820bfa76 (first parent 2820bfa76^1) and the later storage edits in f282c2b25, ac7633c0c and 5168f621d. Start from `git diff --binary 2820bfa76 2820bfa76^1 -- <the files of this cell>` and apply it with `git apply --3way`; a dry run found conflicts only in .bee/onboarding.json, .bee/verify/verify-app/features/storage.md, docs/handbook/storage-budget.md, release-manifest.json, registry_payload.json, session_init.rs, storage/growth.rs, storage_group.rs, storage_contract.rs and storage_logs.rs. In session_init.rs keep the `.filter(...)` on nav agent_text and drop only reclaim_finished_runs. In registry_payload.json take out only the storage commands and keep the later nav and verify text. For the release manifest and onboarding.json run `bee dev regen` as LEADER.md says, from this worktree with the program of this checkout. The patch would also delete the mirror pages .agents and .claude skills/verify-app/features/code-navigation.md and the nav line in both mirror features/README.md: keep these four out of it. Keep each later change of main, also trust_round_contract in config.json, the cap and git_in edits, and the verdict-protocol index line. When the storage page goes, put verbs/feedback.rs and hooks/tools_logger.rs and any other file that only it mapped on the page where they fit. The regen rules are in the root LEADER.md, not in .bee/LEADER.md. Do not touch docs/history/storage-budget/ or any other docs/history file, .bee/cells, .bee/lanes, .bee/*.jsonl or code-navigation files. Leave .bee/verify/core alone: usb-2 removes it. In cells-completion-judge-and-archive.md correct the one sentence that names `bee storage clean`: the owner removes old runs by hand. Remove R17c and R17d of lane-and-working-discipline.md, shared-cache.md and log-turning.md, with their index lines. At the end `git grep` finds no `bee storage`, `storage::`, `scratch_growth`, `.bee/test-runs` or `storage-budget` (the older feature name test-runs-lean in R16c stays) outside docs/history, .bee/verify/core, .bee state and docs/decisions. Write no code comment. Work offline. MACHINE POLICY: remove single files by explicit path with git rm or rm, never a folder tree, and clean up nothing. Commit one time on wt/undo-storage-budget with the cell trailer.",
  "must_haves": {
   "why": "The limits block work and the journeys are heavy.",
   "out_of_scope": [
    "a release",
    "the return of the unit tests",
    "the removal of data on disk"
   ],
   "truths": [
    "bee storage is an unknown command and no help text names it",
    "A shell write to .bee/tmp is never refused for its size",
    "bee test runs its commands with no managed folder",
    "The nav text filter for a read-only job still works",
    "The comment, secret and outward guards of main are unchanged"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/test_runner.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4"
   ],
   "prohibitions": [
    "No guard that is not a storage guard becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs --test verb_doctrine_home --test knowledge_ratchet --test pointer_integrity --test verdict_protocol --test feature_map_contract"
 },
 {
  "id": "usb-2",
  "feature": "undo-storage-budget",
  "title": "Remove all core journeys and each order to run them",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "usb-1"
  ],
  "decisions": [
   "D3"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
   "packages/bee-rs/crates/bee/tests/test_impact_map.rs",
   "packages/bee-rs/crates/bee/tests/core_journeys.rs",
   ".bee/verify/core/**",
   ".bee/verify/verify-app/**",
   ".agents/skills/verify-app/**",
   ".claude/skills/verify-app/**",
   ".bee/config.json",
   ".bee/onboarding.json",
   ".bee/comment-baseline.json",
   ".gitignore",
   "LEADER.md",
   "scripts/probes/worktree-new-rollback.py",
   "docs/06-runtime-integration.md",
   "docs/codebase-overview.md",
   "docs/product-description/**",
   "docs/knowledge/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/undo-storage-budget/CONTEXT.md",
   "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
   "packages/bee-rs/crates/bee/tests/test_impact_map.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Remove each tracked file of .bee/verify/core by its explicit path, and tests/core_journeys.rs. In .bee/config.json take the core_journeys path and command out of test_impact and keep the integration_queue_contract command for the same paths. In test_impact_map.rs keep the claims of the test and use integration_queue_contract as the selected command. In critical_signatures.rs remove the `core:` form; each pattern with `regression_test: core:...` gets an honest `unguarded_reason`. In the feature map remove each check that runs run-core (onboard-journey, installer-journey, the K2-merge check, the K5-code-nav check) and invent no replacement; where a behavior then has no check of its result, say so in its page in the form that `bee verify` accepts. Remove each other mention in the files of this cell. A sentence of docs/knowledge that says a core case covers something now says that no automatic check covers it. Remove the --full step of the probe script that ran K2 and K3. Leave .bee/verify/acceptance-web alone. Update the mirrors, the hashes of .bee/onboarding.json and the release manifest with `bee dev regen` as the root LEADER.md says; keep the mirror pages code-navigation.md. At the end `git grep -E 'run-core|verify/core|core_journeys|core case|[Cc]ore .K[0-9]'` finds nothing outside docs/history, docs/decisions, .bee state and .bee/spikes. Write no code comment. Work offline. MACHINE POLICY: remove single files by explicit path with git rm or rm, never a folder tree, and clean up nothing. Commit one time on wt/undo-storage-budget with the cell trailer.",
  "must_haves": {
   "why": "The limits block work and the journeys are heavy.",
   "out_of_scope": [
    "a release",
    "the return of the unit tests",
    "the removal of data on disk"
   ],
   "truths": [
    "No command, config, test or live document starts or names a core journey",
    "The contract tests keep each check",
    "A page or pattern that lost its check says so"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/tests/critical_signatures.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4"
   ],
   "prohibitions": [
    "No guard that is not a storage guard becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test test_impact_map --test knowledge_ratchet --test pointer_integrity --test feature_map_contract"
 },
 {
  "id": "usb-3",
  "feature": "undo-storage-budget",
  "title": "Prove that the limits are gone and the other guards hold",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "usb-1",
   "usb-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3"
  ],
  "files": [
   "docs/history/undo-storage-budget/CONTEXT.md"
  ],
  "read_first": [
   "docs/history/undo-storage-budget/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. On the committed candidate run `bee verify affected --base main` with the program of this checkout, one time. Then, with that program: `bee storage status` must be an unknown command; feed the write guard a shell write to .bee/tmp and read exit 0; feed it a read of .env through the Read tool and a git push from a worker and read a refusal. Also send a write of an added code comment and read a refusal. In a throwaway onboarded project run a merge of a dirty worktree and read a refusal. Compare the diff of src/ with the storage merge and name each line that is not part of it. Report the seconds of the affected run, the MB and files it leaves in the temp folder, and each entry point as passed, failed, missing or skipped. Change no product code. If a test is red, check if it is red on main too and say so. MACHINE POLICY: remove no folder and clean up nothing.",
  "must_haves": {
   "why": "The limits block work and the journeys are heavy.",
   "out_of_scope": [
    "a release",
    "the return of the unit tests",
    "the removal of data on disk"
   ],
   "truths": [
    "bee storage is unknown",
    "A write to .bee/tmp passes",
    "Secret and push guards still refuse",
    "The affected tests pass on the candidate"
   ],
   "artifacts": [
    {
     "path": "docs/history/undo-storage-budget/CONTEXT.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1, D2, D3, D4"
   ],
   "prohibitions": [
    "No guard that is not a storage guard becomes weaker",
    "No test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol --test test_impact_map"
 }
]
```

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| usb-1 | Remove the storage limits and everything that uses them | see the JSON | — | bee storage is an unknown command and no help text names it | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs --test verb_doctrine_home --test knowledge_ratchet --test pointer_integrity --test verdict_protocol --test feature_map_contract` |
| usb-2 | Remove all core journeys and each order to run them | see the JSON | usb-1 | No command, config, test or live document starts or names a core journey | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures --test test_impact_map --test knowledge_ratchet --test pointer_integrity --test feature_map_contract` |
| usb-3 | Prove that the limits are gone and the other guards hold | see the JSON | usb-1, usb-2 | bee storage is unknown | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol --test test_impact_map` |

## Test matrix

| Criterion | Check |
|---|---|
| D1 | Pass when `bee storage status` prints `unknown command` and a shell write to `.bee/tmp` gives exit 0 |
| D2 | Pass when the affected tests are green, and a Read of `.env` and a worker push are refused with exit 2 |
| D3 | Pass when `git grep` finds no live order to run a core journey and `test_impact_map` is green |

## Open Questions

(none for these cells)

## Out of scope

The return of the unit tests, the web trial in `.bee/verify/acceptance-web`, the removal of data on disk, a release.
