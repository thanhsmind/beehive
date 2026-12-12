# own-project-handoff — context

Lane: standard. Class: feature.
Follows: own-project-leader (D1-D9, closed on main). Changes: the handoff
paths of auto-handoff-on-due, parallel-session-unblock D2-D3,
leader-self-handoff D1-D7 and handoff-done-follow-up D1-D3.

## Asked

The owner said on 2026-12-12: to open a leader or to talk to a leader, the
session goes through waggledance now, and the owner does not want this. The
session that the owner opens in beehive must do and manage the work of
beehive. It uses waggledance only to give work to another project.

own-project-leader made the human session in beehive a leader. The leader
still opens its successor leader through waggledance. This feature closes
that gap.

## Found

- Every same-project waggledance path reads one function:
  `handoff_door::probe_door`. It gives `Present` when the `waggledance`
  binary lists this main root (`packages/bee-rs/crates/bee/src/verbs/handoff_door.rs:293-315`).
- With `Present` and `handoff_auto` on, these paths use waggledance:
  - the context-mark refusal `[handoff_due]` on claim, wave and
    `feature start` (`handoff_door.rs:61-91`, `feature_group.rs:310-330`);
  - the second-feature refusal after a merge and the dispatch of
    `--handoff-task` (`feature_group.rs:208-258`);
  - `bee state handoff send` (`state_group/sessions.rs:872-878`);
  - the follow-up leader of `bee state handoff check`, also run by the
    SessionStart and Stop hooks (`handoff_ledger.rs:288-300`,
    `session_init.rs:174-198`, `session_close/mod.rs:203-215`);
  - the Stop net that blocks a reply that asks the owner to open a
    session or run `/clear` (`session_close/owner_ask_net.rs:160-163`).
- With `Absent`, each path already has a no-waggledance branch:
  no `[handoff_due]` refusal on claims, `handoff send` refuses,
  `handoff check` reports only, and the Stop net is advisory.
  `feature start` after a merge still refuses a second feature without
  `--same-session "<reason>"` (`feature_group.rs:288-303`).
- The doctrine sends the same-project handoff through
  `waggledance dispatch --project <id> --leader --follow-up-of <run>
  --handoff` (`packages/bee/playbooks/handoff.md:19-72`), and the
  cross-project rule carries `--handoff` for a handoff
  (`packages/bee/playbooks/cross-project.md:11-17`).
- `session_role::resolve_role` already reads `WAGGLEDANCE_ROLE=leader` as
  the mark of a leader that waggledance started
  (docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md:721).

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md | confirmed @ 2026-12-12 | It states the handoff door, the context-mark refusal and the ledger check; D1-D5 change them. |
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | confirmed @ 2026-12-12 | It states the prompt handoff line; D2 changes it. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/handoff_door.rs` | The waggledance handoff door and dispatch. |
| `packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs` | The handoff ledger and the follow-up check. |
| `packages/bee-rs/crates/bee/src/verbs/feature_group.rs` | The second-feature refusal after a merge. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs` | The Stop owner-ask net. |
| `packages/bee/playbooks/handoff.md` | The handoff doctrine. |

## Decisions

- D1: The owner chose option B on 2026-12-13. No session hands off to
  another session of the same project through waggledance. bee drops the
  waggledance handoff door: `probe_door`, `execute_handoff` and the
  follow-up dispatch of `handoff check` go. The rejected option A kept
  the door for a leader that waggledance started.
- D1a: The deletion runs in this feature, not in a later one. With the
  door gone, the dispatch code has no caller, and the declared test
  (`cargo clippy -- -D warnings`) refuses dead code.
- D2: A leader at or past the context mark is not refused and opens no
  successor. At the next clean stop (a capped cell or a merged worktree)
  it writes `.bee/HANDOFF.json` with `bee state handoff write`
  (`planned-next` or `pause`, with `--verified`, `--tree`, `--key-files`,
  `--gotchas`, `--standing-orders`, `--ruled-out`) and continues in the
  same session. The record carries the state across a compaction or a
  `/clear`. The `handoff_context_tokens` mark stays; it only names when
  to write the record.
- D3: `bee feature start` after a merge opens the next feature in the
  same session. It writes one `handoff-waived` audit row with the note
  `own-project session`. The flags `--handoff-task` and `--same-session`
  go.
- D4: `bee state handoff send` stays as a verb that always refuses. Its
  refusal names the remedy: write the handoff with
  `bee state handoff write` and continue in this session. Host projects
  with older vendored doctrine still call it. `bee state handoff check`
  reads the open ledger rows and reports unmet merges; it dispatches
  nothing. The SessionStart and Stop hooks print the same report.
- D5: The Stop net that matches a reply asking the owner to open a
  session or run `/clear` gives an advisory line and never blocks. Its
  remedy names the handoff record, not `handoff send`.
- D6: `packages/bee/playbooks/handoff.md` (rule
  agents-context-handoff-65) says: a session that the human opens hands
  off to itself through the handoff record and never through
  waggledance; only a leader that waggledance started hands off through
  waggledance. It drops "dispatch the fresh leader through the host's
  leader door" for the human session.
- D7: `packages/bee/playbooks/cross-project.md` drops `--handoff` and
  `handoff: true`: the rule covers only work that belongs to another
  project. A follow-up of the same cross-project work keeps
  `--follow-up-of`.
- D8: The rendered copies (`.bee/playbooks/handoff.md`,
  `.bee/playbooks/cross-project.md`, the AGENTS block where it quotes
  the rule) change through `bee dev regen` in the same cell.
- D9: The knowledge concepts that state the waggledance handoff change in
  the same feature: `workflow-state/sessions-lanes-and-identity.md`
  (near lines 707-711), `workflow-state/dispatch.md`,
  `workflow-state/error-ledger.md`,
  `hook-runtime/token-economy-of-injected-context.md` and
  `doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`.
  The memory pointer "Context-limit self handoff" changes to point at
  the new rule.

## Out of scope

- A bee verb that opens a second leader session in the same project.
  D2 makes it unneeded: the session continues itself.
- A change to waggledance or its hub skill.
- The handoff ledger files under `.bee/handoffs/`; they stay as a record.
