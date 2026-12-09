# supervisor-small-model — context

Lane: standard. Class: feature. Corr: sup-20261209-8aa6 (follow-up 2).
Follows: supervisor-session-role (merged at 07711659a).

## Asked

The owner said on 2026-12-09 (Vietnamese, verbatim in the spec drop):

> Tôi nghĩ khi đó supervisor sẽ load Supervisor.md giống leader nhưng sẽ nhẹ
> nhàng hơn rất nhiều và đủ để dùng các mô hình nhỏ như haku đểu hiểu và làm

> release bản mới rồi báo waggledance upgrade toàn bộ project khác

A supervisor session loads one small playbook, like a leader loads
LEADER.md. A small model (Haiku) must understand that playbook and act on it
alone. After the merge, release the next bee version and upgrade bee in every
other registered project.

## Found

- `packages/bee/playbooks/supervisor.md` is 36 lines of rule prose. It names
  the commands, but it gives no steps, no task template and no examples.
- The `waggledance-supervisor` skill (297 lines) also claims "the standing
  role of every session a human opens". Two sources describe one role.
- The skill uses relay mode as the default. The owner request of
  sup-20261209-8aa6 says the supervisor gives work to leaders to do.
- The skill provenance line uses the waggledance HEAD sha. A supervisor in
  another repo cannot read that sha. `waggledance version` prints
  `waggledance 0.5.7`. No bee code parses `spec-drop` lines
  (`rg "spec-drop" packages/bee-rs/crates` finds none).
- The supervisor preamble is already short: version, onboarding, doctrine
  line, project, board, board-source line
  (`hooks/session_preamble/supervisor.rs`).
- The Stop hook does not know the session role
  (`hooks/session_close/mod.rs:116-275`). A supervisor session gets the
  leader nudges: the citation block, the handoff check, the gate-bypass
  continue block and the phase advisory.
- `AGENTS.md` (the bee block) gives a supervisor 12 bullets; only the role
  bullet applies to it.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect @ 2026-12-01 | What each hook injects; D8 and D9 cut what a supervisor loads. |
| docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md | suspect @ 2026-11-23 | The session record that holds `role`; D9 reads it. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | active | The rule-index row for agents-human-session-is-supervisor; D2 keeps the rule markers. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee/playbooks/supervisor.md` | The supervisor doctrine. |
| `packages/bee/AGENTS.block.md` | The role bullet every host reads first. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs` | The Stop hook flow. |
| `packages/bee-rs/crates/bee/src/hooks/session_role.rs` | `read_role_for_session`. |

## Decisions

- D1: `.bee/playbooks/supervisor.md` is the one complete source for the
  supervisor role. The waggledance skill points to it (waggledance leader
  work, steered through waggledance).
- D2: The playbook is a closed procedure in STE: five numbered parts (start,
  new request, leader ask, plain question, never) with one worked example
  each. A small model needs no other file to act.
- D3: Request id: `sup-<yyyymmdd>-<4 hex>`, made with one shell command. A
  follow-up keeps the id of the first request.
- D4: Provenance line: `spec-drop <corr> from waggledance@<version>`, with
  the version from `waggledance version`.
<!-- bee:not-a-deferral: D5 describes the relay mode test, not a promise to act later -->
- D5: Mode test: when the human asks only to file, note or keep a request
  for later, use relay mode. In all other cases use execute mode. This
  changes the skill default (relay) to execute, because the owner asked that
  the supervisor give work to leaders to do.
<!-- /bee:not-a-deferral -->
- D6: Tier test, from `waggledance state <project>` leader runs (skip runs
  with `steer: true`): a run on the same feature, file or bug is a
  follow-up; a run in the same directory or module is "nearby" (new leader
  plus steer note); else a new leader.
- D7: The task file is `.bee/tmp/<corr>.md` from one fixed template:
  provenance line, the owner words verbatim with the date, an optional
  `Running nearby:` line, the mode contract, and the report line that names
  `waggledance mail send --to wd --corr <corr> --kind question|result`.
- D8: The AGENTS block tells a supervisor session to read only the role
  bullet and the playbook; the other bullets are for leaders and workers.
- D9: In a supervisor session the Stop hook prints nothing and never blocks.
  It still sets the turn-end mark.
- D10: Proof is a live run: Haiku (`claude -p --model haiku`) in an empty
  sandbox that holds only the playbook, with a fake `waggledance` on PATH
  that logs each call. One run takes a sample request, one run answers a
  sample board ask. A script checks the logged calls. The harness stays as
  `.bee/verify/supervisor-haiku/run.sh`.
- D11: After the merge: `scripts/release.sh <next>` to its final OK line,
  then `waggledance bee upgrade` dry run, then `--apply`, and a table of
  each project result.

## Out of scope

- The waggledance skill text and the board verb: waggledance leader work.
- The herding supervisor observer (`bee supervisor …`).
