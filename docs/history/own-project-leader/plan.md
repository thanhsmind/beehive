---
mode: standard
---

# Plan: Give the supervisor role to the waggledance project only

Playbook: skills/bee-planning/playbooks/feature/feature.md

Mode: `standard`. One code cell, one docs cell, one independent test cell.

## Summary

`resolve_role` gives the supervisor role only to the waggledance project.
A human session in any other project is that project's leader. It builds
its own work and uses waggledance only for another project. The playbook,
the AGENTS role bullet and the knowledge bundle say so.

## Data shape

`SessionRole` and `Board` do not change. The rule is one match arm in
`resolve_role`: `(role == "supervisor", project_id == "waggledance")`.
`Board::keep_own_project` goes (deletion test: after D1 its only input is
the waggledance board, which keeps every row).

architect skipped: one match arm on an existing enum; no new type.
tutorial skipped: no other code calls a new API.
statechart skipped: no event-order flow changes.

## Throughput checkpoint

- Blocking first steps: the merged gate.
- Independent workstreams: opl-a (code, playbook) and opl-b (knowledge)
  touch disjoint files and run in parallel.
- Shared mutable state: n/a — no shared file between opl-a and opl-b.
- Smallest safe decomposition: opl-c depends on opl-a; it is the
  independent tester.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Any supervisor board with a project id gives the supervisor role | read | `packages/bee-rs/crates/bee/src/hooks/session_role.rs:128-129` | `Some(b) if b.role == "supervisor" && b.project_id.is_some() => {` |
| 2 | The playbook routes same-project work through waggledance | read | `packages/bee/playbooks/supervisor.md:21` | `This holds for the same project too.` |
| 3 | bee state handoff send hands off only through waggledance | ran | `bee state handoff send --help --brief` | `Hand off the current leader session through waggledance` |

## Cells

- opl-a (code): role resolution, tests, playbook, AGENTS block, regen.
- opl-b (docs): knowledge concepts.
- opl-c (test): independent check of opl-a and opl-b.

```json
[
 {
  "id": "opl-a",
  "title": "Give the supervisor role to the waggledance project only and make every other human session its project's leader",
  "feature": "own-project-leader",
  "role": "code",
  "lane": "standard",
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee/playbooks/supervisor.md",
   ".bee/playbooks/supervisor.md",
   "packages/bee/AGENTS.block.md",
   "AGENTS.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "action": "Implement docs/history/own-project-leader/CONTEXT.md D1, D3-D7. (1) session_role.rs resolve_role: a board whose role is supervisor gives SessionRole::Supervisor only when project_id is Some(\"waggledance\") (use the WAGGLEDANCE_PROJECT const); a supervisor board for any other project gives (SessionRole::Leader, None). Keep the worker, WAGGLEDANCE_ROLE and human_session_role=leader order unchanged. (2) Delete Board::keep_own_project and its call; the waggledance board keeps every row. Update the session_role.rs tests: supervisor boards in tests that expect Supervisor use project_id waggledance; add tests that a supervisor board for beehive and for goglbe-tools resolves to Leader with no board, and that human_session_role=leader still gives Leader for the waggledance project. Delete tests that only pinned keep_own_project filtering for a non-waggledance project. (3) session_init.rs tests: move the supervisor preamble fixtures (SUPERVISOR_BOARD and the heartbeat role flip) to project waggledance; replace a_beehive_supervisor_hook_names_no_other_project with a test that a beehive session whose board says supervisor gets the leader preamble and the role leader in its session record; keep a_waggledance_supervisor_hook_keeps_every_project; rewrite the_supervisor_playbook_states_the_own_project_rule_with_one_project_examples so it pins the new rule (the playbook says the supervisor session is the waggledance project's role only and no longer says 'This holds for the same project too'); keep the_supervisor_playbook_gives_every_steer_command_the_leader_flag green. (4) packages/bee/playbooks/supervisor.md, in ASD-STE100: the role bullet and Part 1 say a supervisor session exists only in the waggledance project; a session the human opens in any other project is that project's leader, builds its own work through the bee chain, and uses waggledance only to give work to another project. Drop 'This holds for the same project too.', the 'In a project other than waggledance...' bullet and the Part 1 text about other-project rows, and the Part 5 line 'This holds for this project too.'. Set the examples in the waggledance project (the supervisor dispatches to goglbe-tools); keep every --follow-up-of command with --leader. Keep the opt-out bullet: human_session_role = \"leader\" makes the waggledance project's session a leader. (5) packages/bee/AGENTS.block.md Three roles bullet: say a supervisor session exists only in the waggledance project; keep the rest. (6) Run the full regen chain inside this cell (bee dev regen: render-skill-trees, onboard --repo-root . --apply, release-manifest --write) and sync the rendered copies .bee/playbooks/supervisor.md and the bee block in AGENTS.md through bee dev regen (or the render path the onboard tests name); after regen restore .claude/skills with git restore and git clean -fd .claude/skills before commit, per LEADER.md build notes; do not commit packages/bee-rs/crates/bee/.bee/logs/timings.jsonl. No code comments.",
  "goal": "A human session in beehive (or any project other than waggledance) resolves to leader even when waggledance board says supervisor; the supervisor role, playbook and its rendered copies describe the waggledance project only.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role session_init supervisor && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
  "read_first": [
   "docs/history/own-project-leader/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
   "packages/bee/playbooks/supervisor.md"
  ],
  "must_haves": {
   "why": "Owner request sup-20261212-7d00: a project's own session must do and manage its own project and use waggledance only for other projects.",
   "out_of_scope": [
    "docs/knowledge concepts (cell opl-b)",
    "the waggledance-supervisor hub skill",
    "write guard, Stop path and preamble code"
   ],
   "truths": [
    "resolve_role returns Leader for a supervisor board whose project_id is not waggledance",
    "resolve_role returns Supervisor with every row for a supervisor board whose project_id is waggledance",
    "Board::keep_own_project no longer exists",
    "the playbook no longer says the same project routes through waggledance"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Never hand-edit .bee/*.json(l)",
    "Do not weaken the supervisor write guard"
   ]
  },
  "deps": [],
  "decisions": [
   "f4cdce12-62e1-4c2e-9dd6-4bb2a9c05a94"
  ]
 },
 {
  "id": "opl-b",
  "title": "Say in the knowledge bundle that only the waggledance project has a supervisor session",
  "feature": "own-project-leader",
  "role": "docs",
  "lane": "standard",
  "files": [
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "docs/knowledge/index.md",
   "docs/knowledge/areas/workflow-state/index.md",
   "docs/knowledge/areas/doctrine-layer/index.md"
  ],
  "action": "Revise in place in ASD-STE100; never append a correction. Source: docs/history/own-project-leader/CONTEXT.md D1-D7 and decision f4cdce12. (1) sessions-lanes-and-identity.md: the three-roles paragraph (near line 717) says a supervisor session is the session a human opens in the waggledance project; in every other project the human session is that project's leader and uses waggledance only to give work to another project. The resolve_role paragraph (near 719) adds that board role supervisor gives supervisor session only when project_id is waggledance, and leader for every other project (own-project-leader D1); human_session_role=leader opts the waggledance project out. (2) router-triage-and-the-agents-md-duplication-boundary.md: replace the keep_own_project bullet (near line 204) with the rule that only the waggledance project has a supervisor board and it keeps every row (own-project-leader D4, supersedes board-own-project D1); rewrite the agents-human-session-is-supervisor row (near 260) so it says the supervisor session is the waggledance project's role and drops 'same project included'; check the line near 703 and change it only if it states the same-project rule. Then run .bee/bin/bee knowledge index.",
  "goal": "The knowledge bundle states the new role rule and no concept says a same-project request routes through waggledance.",
  "affects_skills": [],
  "affects_specs": [
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
  ],
  "verify": ".bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! rg -n 'keep_own_project|same project included' docs/knowledge",
  "read_first": [
   "docs/history/own-project-leader/CONTEXT.md"
  ],
  "must_haves": {
   "why": "The knowledge bundle is the state layer and must move with the role rule.",
   "out_of_scope": [
    "product code",
    "other concepts"
   ],
   "truths": [
    "no concept names keep_own_project",
    "the role concept says supervisor exists only in the waggledance project"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Revise in place; never append a correction",
    "Never hand-edit generated index.md files"
   ]
  },
  "deps": [],
  "decisions": [
   "f4cdce12-62e1-4c2e-9dd6-4bb2a9c05a94"
  ]
 },
 {
  "id": "opl-c",
  "title": "Check independently that the role resolution and playbook follow own-project-leader D1-D7",
  "feature": "own-project-leader",
  "role": "test",
  "lane": "standard",
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs"
  ],
  "action": "You did not write opl-a. Read docs/history/own-project-leader/CONTEXT.md and the opl-a diff (git log -1 --grep 'cell: opl-a' -p). Check each of D1-D7 against the code and the playbook. Add the tests you find missing: at least one SessionStart test with a fake waggledance board that says supervisor for project beehive and asserts the session record role is leader and the hook prints the leader preamble, and one that the waggledance project still gets the supervisor preamble with rows of every project. Also check that the opl-b knowledge edits (git log -1 --grep 'cell: opl-b' -p) state D1, D2 and D4 and that no concept says a same-project request routes through waggledance. Run the scoped tests and report each D with its evidence. No code comments.",
  "goal": "An independent tester confirms D1-D7 and adds the tests that pin them.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role session_init supervisor && .bee/bin/bee knowledge check",
  "read_first": [
   "docs/history/own-project-leader/CONTEXT.md"
  ],
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "changing product code other than tests; report a broken D as BLOCKED"
   ],
   "truths": [
    "a beehive session with a supervisor board records role leader",
    "the waggledance session keeps the supervisor preamble with every row"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  },
  "deps": [
   "opl-a",
   "opl-b"
  ],
  "decisions": [
   "f4cdce12-62e1-4c2e-9dd6-4bb2a9c05a94"
  ]
 }
]
```
