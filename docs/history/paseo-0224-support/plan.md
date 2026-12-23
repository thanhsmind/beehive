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

Waves: serial. The tester needs the code, and the writer needs both.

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
   "reason": "p24-2 verifies the contracts independently."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "writer",
   "reason": "p24-3 consolidates the knowledge."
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
| p24-2 | Test the workspace contract with races and a live worker | tests in paseo_ws.rs, registry.rs, paseo.rs, run.rs, tests/paseo_live_contract.rs | p24-1 | each contract has a test that is red on the old code | the scoped tests, red on main and green on head, and the live contract test |
| p24-3 | Consolidate the knowledge and write the delivery | docs/knowledge/**, docs/history/paseo-0224-support/delivery.md (new) | p24-1, p24-2 | the knowledge store describes the new behavior | `.bee/bin/bee knowledge check` |

```json
[
 {
  "id": "p24-1",
  "title": "Give each worktree one Paseo workspace",
  "role": "code",
  "deps": [],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "docs/knowledge/areas/bee-herding/the-paseo-channel.md",
   "docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md"
  ],
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- paseo worktree::registry worktree::tests workspace_store"
 },
 {
  "id": "p24-2",
  "title": "Test the workspace contract with races and a live worker",
  "role": "test",
  "deps": [
   "p24-1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/worktree/paseo_ws.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/registry.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/src/herding/paseo.rs",
   "packages/bee-rs/crates/bee/src/herding/run.rs",
   "packages/bee-rs/crates/bee/tests/paseo_live_contract.rs"
  ],
  "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- paseo worktree::registry worktree::tests workspace_store"
 },
 {
  "id": "p24-3",
  "title": "Consolidate this feature's knowledge and write its delivery",
  "role": "writer",
  "deps": [
   "p24-1",
   "p24-2"
  ],
  "files": [
   "docs/knowledge/**",
   "docs/history/paseo-0224-support/delivery.md"
  ],
  "verify": ".bee/bin/bee knowledge check"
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
