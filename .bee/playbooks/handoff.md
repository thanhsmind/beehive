# Handoff

A handoff record has two
kinds — `planned-next` and `pause` — and a kindless record reads as
pause:

- A `pause` handoff is presented to the user; wait for their word —
  never auto-resume it.
- A `planned-next` handoff was written at a clean stop with
  `bee state handoff write --kind planned-next` (previous cell capped,
  the next cell's claim already owned by the writer); take its carried
  claim with `bee state handoff adopt`. Adoption fires only at the
  fresh-session boundary — a resumed or compacted session never
  adopts, it surfaces and waits.

<!-- rule: agents-context-handoff-65 -->
- Default context mark: 120000 (`handoff_context_tokens`; `0` disables).
  The mark only names when to write the handoff record. At or past the
  mark, at the next clean stop (a capped cell or a merged worktree),
  the leader writes `.bee/HANDOFF.json` with
  `bee state handoff write --kind pause --next-action`. The verb fills
  feature, phase, mode, tree, proof and key files. The leader adds
  `--gotchas`, `--ruled-out` and `--standing-orders`, probes it once with a cold
  read (`bee dispatch prepare --runtime claude --kind gather --role read --json`
  showing `bee state handoff show` and asking for the next action and
  ruled-out paths), rewrites once on a miss, and continues in the same
  session. Nothing refuses a claim, a wave, or `feature start` past the
  mark, and the leader never stops mid-cell. The record carries the
  state across a compaction or a `/clear`. A session that the human
  opens hands off to itself and never through waggledance. Never tell
  the user to open a new session or to run `/clear`, and never spawn a
  leader with `paseo create_agent`. Show the handoff and wait only when
  a user-owned gate or decision is pending. `bee state handoff send`
  always refuses and names `bee state handoff write`. Schema:
  `bee-swarming/references/swarming-reference.md`.
- After a green worktree merge, `bee feature start` opens the next
  feature in the same session. It writes one `handoff-waived` audit row
  with the note `own-project session`.
- `bee state handoff check`, which the SessionStart and Stop hooks also
  run, reads the open ledger rows and reports each unmet merge on a
  `[handoff_check]` line. It dispatches nothing. A `[handoff_check]`
  line is a report, not news for the owner: the leader finishes the
  unmet merge itself, in its own session. Only `needs-owner`, an
  owner-held merge, or a user-owned gate stops it.
<!-- /rule -->
