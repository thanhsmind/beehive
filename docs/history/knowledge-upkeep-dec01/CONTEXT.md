# knowledge-upkeep-dec01 — brief

Lane: docs. Class: docs.

## Asked

Run the knowledge upkeep pass (`bee-knowledge-upkeep`) on the bundle.

## Found

`bee upkeep due --kind knowledge` reported a run due: 2 suspect concepts
loaded 5 or more times. No concept had a wrong report and none graded orphan.
The pass picked five suspect concepts that work loaded:
`areas/decision-memory/audit-log.md`,
`areas/doctrine-layer/situation-layer-class-index-session-group-and-parity-fence.md`,
`areas/hook-runtime/token-economy-of-injected-context.md`,
`areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`,
`areas/workflow-state/sessions-lanes-and-identity.md`.

Five read-only readers ran through the gather door. Three held: audit-log,
situation-layer and token-economy. Router-triage drifted. The
sessions-lanes reader stopped when a guard refused one read-only search. The
leader then proved two anchor drifts in that concept.

## Will write

Revise in place, inside `docs/knowledge/` only:

- `router-triage-and-the-agents-md-duplication-boundary.md`: lane triage
  lives in `skills/bee-planning/SKILL.md` `## Route`, not in a router block.
  The router `skills/bee-hive/SKILL.md` `## Route` picks Main or Discovery
  flow only. The source word for the uncertainty direction is "upward"
  (`skills/bee-hive/references/scout-and-ticks.md:61`). The parity fence
  pins the markers in `packages/bee/LEADER.md` and `packages/bee/playbooks/`,
  not in `AGENTS.block.md`.
- `token-economy-of-injected-context.md`: the `LEADER.md` size figure.
- `sessions-lanes-and-identity.md`: the route-less claim anchors in
  `handlers_write.rs` and the home of the bind/unbind lock
  (`verbs/state_group/sessions.rs`, `acquire_sessions_lock` in
  `verbs/state_group/store.rs`). This concept stays unconfirmed: the rest of
  its claims were not checked.

## Proof

`bee knowledge check --strict` and `bee knowledge index --check`.
