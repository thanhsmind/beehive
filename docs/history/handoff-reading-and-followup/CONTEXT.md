# handoff-reading-and-followup — CONTEXT

## Asked
Spec-drop sup-20261202-c3a0 from waggledance (2026-12-02). The owner said
"Ok gửi leader beehive làm đi". Fix two defects in the leader handoff.
Keep `handoff_context_tokens` at 120000. Keep the mark advisory.

- Defect A: 9 of 96 handoff tasks read "context 0k tokens past 120k mark".
  11 more fired below 120k with the same label.
- Defect B: the "deliverables unmet" follow-up orders a merge that the owner
  holds, and follow-ups chain after a lost run.

## Found
- The context reading comes from the write guard. It reads the transcript
  through `devtools/statusline.rs:302` `context_and_turns` and writes
  `context.tokens` into the session record
  (`hooks/write_guard/main.rs:234-282`). It writes only after a Bash bee verb.
- `bee state handoff send` (`verbs/state_group/sessions.rs:898-904`) reads
  that record and uses `.unwrap_or(0)` when no reading exists. It always
  builds `HandoffReason::ContextMark` (`sessions.rs:923`). Every send is
  labeled "past the mark", also a send after a merge or below the mark.
- `handoff_door.rs:27` `session_context_tokens` accepts a 0 reading as
  valid.
- Waggledance runs: the jarvis burst run-99acbfbdfc721cf6 to
  run-c2c2aa0ea5ec8bae (2026-11-28) and the anphabe-goglbe burst
  (2026-11-29) are all `handoff send` tasks with "context 0k".
- The follow-up text comes from bee, not the waggledance daemon:
  `verbs/handoff_ledger.rs:317` `dispatch_followup`. `check_all` runs from
  `hooks/session_init.rs:164`, `hooks/session_close/mod.rs:198` and
  `bee state handoff check`.
- `handoff_ledger.rs:142` `decide` sends a follow-up for any unmet branch
  when the run is done or lost, up to 3 follow-ups. It does not read the
  carried task, the `uat_stop` config, or the parent run status.

## Will do (locked)
- D1 (reading origin): a context reading of 0 is not a reading.
  `session_context_tokens` returns None for 0. The write guard does not
  record a 0 reading. `context_mark_due` is then None, so a 0 or missing
  reading never counts as past the mark and never refuses a verb.
- D2 (send label): `bee state handoff send` picks the reason from facts.
  A reading at or past the mark gives the ContextMark label. Else, when
  this session merged a feature (`integration_queue::merged_feature_of`),
  the task reads "Handoff from previous leader session (after merging
  feature <x>)". Else it reads "Handoff from previous leader session
  (requested below the <m>k mark; context <n>k)" or "(requested; no
  context reading)". No send path writes "past" for a reading below the
  mark. The body keeps its current feature and open cell lines.
- D3 (merge held for owner): `decide` returns a new verdict
  `WaitingOnOwner { unmet }` when `uat_stop` is "merge", or when the
  carried task text holds the merge for the owner (a sentence that names
  merge and an owner approval phrase, case-insensitive, for example
  "merge the worktree on the owner's ok"). No follow-up is sent. The
  ledger row closes as needs-owner. The report line reads
  "waiting on owner: branch <b> waits for the owner's merge approval".
- D4 (lost chain): each follow-up row records its parent run status
  (`parent_status`, serde default None for old rows). When the checked
  run ended lost and it is a follow-up of a lost run, `decide` returns
  `NeedsOwner` with no new follow-up. The report line names the lost
  chain, so the session start surfaces the failure to the owner.
- Tests: each defect gets a regression test that fails on main before
  the fix.
- Order: D1+D2 in one cell (handoff_door.rs, sessions.rs,
  write_guard/main.rs). D3+D4 in one cell (handoff_ledger.rs). The files
  do not overlap, so the two cells run in parallel.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | confirmed | It states the context mark and the handoff advisory that D1 keeps advisory. |
| docs/knowledge/patterns/20260818-a-green-count-is-not-evidence-that-your-new-test-ran.md | confirmed | Each regression test must be seen red before the fix, by name. |
| docs/knowledge/patterns/20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused.md | confirmed | The `unwrap_or(0)` in handoff send is this pattern: an absent reading became 0. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/handoff_door.rs` | The reading parse, the mark check, and the handoff task first line. |
| `packages/bee-rs/crates/bee/src/verbs/state_group/sessions.rs` | `bee state handoff send`: the reason and the token count it passes. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs` | Where the session context reading is written. |
| `packages/bee-rs/crates/bee/src/verbs/handoff_ledger.rs` | The follow-up verdict and the follow-up task text. |
| `packages/bee-rs/crates/bee/src/uat.rs` | The `uat_stop` value that holds a merge for the owner. |

## Out of scope
- The 120k value and the advisory nature of the mark.
- The waggledance daemon.

## Open questions
None.
