---
mode: standard
---

# Plan: A leader hands off to itself, never through waggledance

Playbook: skills/bee-planning/playbooks/feature/feature.md

Mode: `standard`. One code cell, one docs cell, one independent test cell.

## Summary

bee drops the waggledance handoff door (CONTEXT.md D1, D1a). A leader past
the context mark writes `.bee/HANDOFF.json` at a clean stop and continues
in the same session (D2). `feature start` opens the next feature in the
same session (D3). `handoff send` always refuses with that remedy, and
`handoff check` only reports (D4). The Stop owner-ask net is advisory
only (D5). Doctrine, skills and knowledge say so (D6-D9).

## Requirements

CONTEXT.md D1-D9. No same-project handoff or leader contact runs
waggledance; cross-project dispatch keeps it.

## Data shape

`HandoffDoor`, `HandoffRequest` and `HandoffOutcome` go. The ledger row
type stays for the read-only report of the 71 open rows under
`.bee/handoffs/`. `CheckOutcome` keeps only the report variants.
`OwnerAskOutcome` keeps `Pass` and `Advisory`; `Block` goes.

architect skipped: a deletion of one door type; no new type.
tutorial skipped: no new API.
statechart skipped: the event-order flow gets shorter; no new state.

## Throughput checkpoint

- Blocking first steps: the merged gate.
- Independent workstreams: n/a: oph-b regenerates the registry that
  oph-a changes, so oph-b runs after oph-a.
- Shared mutable state: `registry_payload.json` (regen output); oph-b
  owns the regen after oph-a.
- Smallest safe decomposition: one code worker; the deletion is coupled
  across its callers, and a split breaks the build between cells.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Every same-project waggledance path reads `probe_door` | read | `packages/bee-rs/crates/bee/src/verbs/handoff_door.rs:293` | `pub fn probe_door(main_root: &Path) -> HandoffDoor {` |
| 2 | Claim and wave verbs refuse through `context_mark_refusal` | read | `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:4497` | `crate::verbs::handoff_door::context_mark_refusal(` |
| 3 | The merge directive and the prompt line send the leader to a fresh session | read | `packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs:1022` | `continue in a fresh leader session` |

## Approach

Delete the door, then let each caller keep only its no-door branch.
Change the no-door branches that still stop the leader (feature start
after a merge, the merge directive, the prompt line) so the leader
continues in the same session.

## Role assignments

- oph-a: code worker.
- oph-b: docs worker.
- oph-c: test worker; it shares no context with oph-a.

## Risk map

- Host projects with older vendored doctrine still call
  `handoff send`: the verb stays and refuses with the remedy (D4).
- The 71 open ledger rows: `handoff check` still reports them.
- A long session without a successor relies on compaction: the handoff
  record carries the state (D2).

## Cells

```json
[
 {
  "id": "oph-a",
  "title": "Drop the waggledance handoff door so a leader continues its own project in the same session",
  "feature": "own-project-handoff",
  "role": "code",
  "lane": "standard",
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs",
   "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_select.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/handlers_write.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs",
   "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
   "packages/bee-rs/crates/bee/src/errors.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/tests.rs",
   "packages/bee-rs/crates/bee/tests/handoff_self_drive.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
  ],
  "action": "Implement docs/history/own-project-handoff/CONTEXT.md D1-D5. (1) handoff_door.rs: delete HandoffDoor, probe_door, HandoffRequest, HandoffOutcome, build_request, is_deduped_run, dispatch_argv, find_follow_up, execute_handoff, parse_dispatch_run_id and their tests; delete context_mark_refusal and its three callers (drivers/prepare.rs:4497 and :4927, cells/handlers_select.rs:688, cells/handlers_write.rs:987) so no claim, wave or feature start refuses [handoff_due] for the context mark. Keep handoff_mark, session_context_tokens and context_mark_due only if a caller stays (the prompt line); delete what has no caller. Keep compose_task_text only if a caller stays. (2) feature_group.rs: after a merge, feature start opens the next feature in the same session with no refusal and writes one handoff-waived audit row with note 'own-project session'; delete the --handoff-task and --same-session flags, the context-mark branch and their tests; replace the handoff_after_merge_door_* tests with a test that a second feature after a merge opens in the same session and writes the audit row. (3) state_group/sessions.rs: bee state handoff send always refuses with exit non-zero and the text 'state handoff send: refused — bee hands off to the same session: write the record with bee state handoff write (see .bee/playbooks/handoff.md) and continue here'; keep its flags so old callers get the refusal and not a flag error. bee state handoff check reads open ledger rows and reports unmet merges with no dispatch. (4) handoff_ledger.rs: check_all loses the door argument and the dispatch branch; delete follow-up dispatch, needs-owner counting by follow-ups and the DispatchFailed and FollowUpSent variants if no caller stays; keep read_open_rows and the report line. session_init.rs and session_close/mod.rs call the report-only check. (5) owner_ask_net.rs: delete the Block outcome and the door probe; a match gives Advisory; the advisory line names 'write the handoff with bee state handoff write and continue in this session', never handoff send. (6) worktree/phases.rs:1022 and prompt_context.rs:379: replace 'continue in a fresh leader session' with 'continue in this session' (merge directive keeps 'write the handoff'); update the tests that pin the text (worktree/tests.rs, prompt_context transcript_past_handoff_mark_carries_warning_line). (7) errors.rs and status_full/tests.rs: keep handoff_due as a parsed code only if a producer stays; else update the fixtures. (8) tests/handoff_self_drive.rs: delete the waggledance dispatch tests; keep or add one integration test that handoff send refuses with the remedy and writes no ledger row, and one that handoff check with an open row and a fake waggledance on PATH reports and dispatches nothing (assert the fake argv log is empty). (9) Run bee dev regen for registry_payload.json; restore .claude/skills with git restore and git clean -fd .claude/skills before commit; do not commit packages/bee-rs/crates/bee/.bee/logs/timings.jsonl. No code comments.",
  "goal": "No bee code path opens or contacts a leader of the same project through waggledance; a leader past the mark or after a merge continues in its own session.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff feature_group owner_ask session_init session_close prompt_context worktree errors status_full && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test handoff_self_drive && ! rg -n 'probe_door|execute_handoff|HandoffDoor' packages/bee-rs/crates/bee/src",
  "read_first": [
   "docs/history/own-project-handoff/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs",
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md"
  ],
  "must_haves": {
   "why": "Owner request 2026-12-12, option B chosen 2026-12-13: the session the owner opens manages its own project; waggledance only gives work to another project.",
   "out_of_scope": [
    "doctrine, skills and knowledge text (cell oph-b)",
    "the cross-project write guard and the waggledance board role resolution",
    "the .bee/handoffs ledger files"
   ],
   "truths": [
    "no claim, wave or feature start refuses handoff_due for the context mark",
    "feature start after a merge opens the next feature in the same session",
    "bee state handoff send refuses and names bee state handoff write",
    "bee state handoff check never runs waggledance",
    "the Stop owner-ask net never blocks"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Never hand-edit .bee/*.json(l)",
    "Do not change session_role.rs or the cross-project write guard"
   ]
  },
  "deps": [],
  "decisions": [
   "8d437964"
  ],
  "full_suite_reason": "clippy -D warnings over the crate is the proof that the deleted handoff door leaves no dead code; the cargo tests stay filtered"
 },
 {
  "id": "oph-b",
  "title": "Say in doctrine, skills and knowledge that a leader hands off to itself and uses waggledance only for another project",
  "feature": "own-project-handoff",
  "role": "docs",
  "lane": "standard",
  "files": [
   "packages/bee/playbooks/handoff.md",
   "packages/bee/playbooks/cross-project.md",
   ".bee/playbooks/handoff.md",
   ".bee/playbooks/cross-project.md",
   "skills/bee-swarming/SKILL.md",
   "skills/bee-swarming/references/swarming-reference.md",
   "skills/bee-hive/references/routing-and-contracts.md",
   "skills/bee-hive/references/go-mode.md",
   "docs/handbook/stages/swarming.md",
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md",
   "docs/knowledge/areas/workflow-state/dispatch.md",
   "docs/knowledge/areas/workflow-state/error-ledger.md",
   "docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md",
   "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
   "AGENTS.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "action": "Implement CONTEXT.md D6-D9 in ASD-STE100; revise in place, never append a correction. (1) packages/bee/playbooks/handoff.md rule agents-context-handoff-65: at or past the mark, at the next clean stop, the leader writes .bee/HANDOFF.json with bee state handoff write (the six fields), probes it once with a cold read, and continues in the same session; nothing refuses; never hands off through waggledance; never tells the owner to open a session or run /clear. bee feature start after a merge opens the next feature in the same session. Delete every handoff send, --handoff-task, --same-session, [handoff_sent], [handoff_deduped], follow-up dispatch and 'leader door' step; a [handoff_check] line is a report of unmet merges the leader finishes itself. (2) cross-project.md: drop 'Add --handoff for a handoff.' and 'handoff: true'; keep --follow-up-of for the same cross-project work. (3) skills and handbook files in the list: same change wherever they name handoff send, --handoff-task, --same-session or a fresh leader through waggledance. (4) knowledge concepts in the list: revise the handoff paragraphs (sessions-lanes-and-identity.md near 707-711) to the D1-D5 behavior with own-project-handoff D-numbers; mark the removed behavior as superseded in place. Run .bee/bin/bee knowledge index. (5) Run bee dev regen and bee onboard --repo-root . --apply so .bee/playbooks/*, AGENTS.md and the release manifest match; restore .claude/skills (git restore + git clean -fd .claude/skills) before commit.",
  "goal": "No doctrine, skill or knowledge text tells a leader to hand off or contact a leader of its own project through waggledance.",
  "affects_skills": [
   "skills/bee-swarming/SKILL.md",
   "skills/bee-hive/SKILL.md"
  ],
  "affects_specs": [
   "docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md"
  ],
  "verify": ".bee/bin/bee onboard --repo-root . --json && .bee/bin/bee dev release-manifest --check && .bee/bin/bee knowledge check && .bee/bin/bee knowledge index --check && ! rg -n 'handoff send --task|--handoff-task|--same-session|handoff: true|Add `--handoff`' packages/bee skills docs/handbook .bee/playbooks",
  "read_first": [
   "docs/history/own-project-handoff/CONTEXT.md",
   "packages/bee/playbooks/handoff.md"
  ],
  "must_haves": {
   "why": "Doctrine and knowledge must move with the code; an old line sends the leader back through waggledance.",
   "out_of_scope": [
    "product code",
    "docs/history of earlier features"
   ],
   "truths": [
    "handoff.md says the leader continues in the same session",
    "cross-project.md has no handoff flag"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments",
    "Never hand-edit generated index.md files"
   ]
  },
  "deps": [
   "oph-a"
  ],
  "decisions": [
   "8d437964"
  ]
 },
 {
  "id": "oph-c",
  "title": "Check independently that no same-project handoff or leader contact goes through waggledance",
  "feature": "own-project-handoff",
  "role": "test",
  "lane": "standard",
  "files": [
   "packages/bee-rs/crates/bee/tests/handoff_self_drive.rs",
   "packages/bee-rs/crates/bee/src/verbs/feature_group.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs"
  ],
  "action": "You did not write oph-a or oph-b. Read docs/history/own-project-handoff/CONTEXT.md and their diffs (git log --grep 'cell: oph-a' -p, git log --grep 'cell: oph-b' -p). Check each of D1-D9. Add the tests you find missing, at least: with a fake waggledance on PATH that lists this repo and logs its argv, (a) a claim past the context mark succeeds, (b) feature start after a merge opens the second feature with no flag and writes the handoff-waived audit row, (c) handoff send refuses naming bee state handoff write, (d) handoff check dispatches nothing, (e) the Stop hook on a reply that asks the owner to run /clear does not block; assert the fake argv log has no dispatch line in every case. Run the scoped tests and report each D with its evidence. No code comments.",
  "goal": "An independent tester confirms D1-D9 and pins them with tests.",
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- handoff feature_group owner_ask && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test handoff_self_drive",
  "read_first": [
   "docs/history/own-project-handoff/CONTEXT.md"
  ],
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "product code other than tests; report a broken D as BLOCKED"
   ],
   "truths": [
    "no same-project path runs waggledance dispatch"
   ],
   "artifacts": [],
   "key_links": [],
   "prohibitions": [
    "No code comments"
   ]
  },
  "deps": [
   "oph-a",
   "oph-b"
  ],
  "decisions": [
   "8d437964"
  ]
 }
]
```

After oph-c: `bee test` (full suite, private CARGO_TARGET_DIR), `bee worktree merge`, reinstall `.bee/bin/bee`, supersede the replaced handoff decisions (3e5312e2, 09f34000, 01efdfee, 5380068f, e27e1ba7, 86f0832c, 4f8fdbe1, 3e5dfeaf, c6780b5a, 4f81f583, c3e67d31, 0d69d183, 63211c56, 3eddff18), update the memory pointer, close.
