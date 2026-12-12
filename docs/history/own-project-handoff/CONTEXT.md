# own-project-handoff — context

Lane: standard. Class: feature.
Follows: own-project-leader (D1-D9, closed on main). Changes: the handoff
paths of auto-handoff-on-due, parallel-session-unblock D2-D3,
leader-self-handoff D1-D7 and handoff-done-follow-up D1-D3, for a session
that the human opens.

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

## Decisions

- D1: The waggledance handoff door is present only for a leader that
  waggledance started (`WAGGLEDANCE_ROLE=leader`) and whose main root
  waggledance lists. For a session that the human opens, `probe_door`
  gives `Absent` in every project. One seam changes; the callers do not.
  **Open for the owner — option A (recommended).** Option B: the door is
  absent for every session, and a later feature deletes the waggledance
  handoff path (send, ledger, check, `--handoff-task`).
- D2: A human-opened leader at or past the context mark is not refused
  and opens no successor. At the next clean stop (a capped cell or a
  merged worktree) it writes `.bee/HANDOFF.json` with
  `bee state handoff write` (`planned-next` or `pause`, with
  `--verified`, `--tree`, `--key-files`, `--gotchas`,
  `--standing-orders`, `--ruled-out`) and continues in the same session.
  The record carries the state across a compaction or a `/clear`.
- D3: In a human-opened session, `bee feature start` after a merge opens
  the next feature in the same session with no `--same-session` reason.
  bee writes one `handoff-waived` audit row with the note
  `own-project session`. The refusal and `--handoff-task` stay for a
  leader that waggledance started.
- D4: `bee state handoff send` in a human-opened session refuses and
  names the remedy: write the handoff with `bee state handoff write` and
  continue here. `bee state handoff check` reports open ledger rows and
  dispatches nothing; the human-opened leader merges the work itself.
- D5: The Stop net stays advisory for a human-opened session (Absent
  door). It still blocks for a leader that waggledance started.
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
- D9: The knowledge concept
  `docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md`
  (the handoff paragraphs near lines 707-711) changes in the same
  feature. The memory pointer "Context-limit self handoff" changes to
  point at the new rule.

## Out of scope

- A bee verb that opens a second leader session in the same project.
  D2 makes it unneeded: the session continues itself.
- A change to waggledance or its hub skill.
- Deleting the waggledance handoff path (only under option B, in a
  later feature).
