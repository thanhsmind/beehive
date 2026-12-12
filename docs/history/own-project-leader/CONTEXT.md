# own-project-leader — context

Lane: standard. Class: feature. Corr: sup-20261212-7d00.
Changes: supervisor-session-role D1 (the same-project clause) and board-own-project D1.

## Asked

The owner said on 2026-12-12 (Vietnamese, verbatim in the spec drop):

> Tôi thấy hiện giờ mở leader hay giao tiếp leader đều phải chạy qua
> waggledance noa không đúng yêu cầu về tính độc lập là superviosr beehive
> nên làm cà quản lý toàn bộ project của chính mình. Chứ hiện tại lại đung
> waggledance. Chỉ khi nào yêu cầu dùng waggledance để giao việc hay gửi việc
> cho các project khác thôi.

The session that the human opens in beehive must do and manage the work of
its own project. It uses waggledance only to give work to another project.

## Found

- `session_role::resolve_role` gives the supervisor role to every project
  when `waggledance board --json` says `supervisor` with a project id
  (`packages/bee-rs/crates/bee/src/hooks/session_role.rs:127-131`).
- The supervisor playbook routes every writing request to a leader through
  `waggledance dispatch`, "This holds for the same project too"
  (`packages/bee/playbooks/supervisor.md:19-22`).
- The write guard refuses every file write of a supervisor session outside
  `.bee/tmp/` (`hooks/write_guard/supervisor_session.rs`).
- bee has no verb that opens a leader session in the same project without
  waggledance. `bee herding run` starts a worker, and `bee state handoff
  send` hands off through waggledance.
- The leader doctrine already sends other-project work through waggledance
  (`packages/bee/playbooks/cross-project.md`, rule
  agents-other-project-to-its-leader).
- `Board::keep_own_project` filters board rows for a supervisor outside the
  waggledance project (`session_role.rs:57-65`).

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md | suspect @ 2026-11-23 | It states the role order of `resolve_role`; D1 changes it. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | active | It holds the supervisor rule row and the board filter bullet; D4 and D6 change them. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_role.rs` | The session role and the board filter. |
| `packages/bee/playbooks/supervisor.md` | The supervisor doctrine. |
| `packages/bee/AGENTS.block.md` | The Three roles bullet. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs` | The supervisor write refusal; it does not change. |

## Decisions

- D1: `resolve_role` gives the supervisor role only when the board says
  `supervisor` and its `project_id` is `waggledance`. A board that says
  `supervisor` for any other project gives the leader role. bee decides
  this on its side; it does not wait for a waggledance change.
- D2: In every project other than waggledance, the session that the human
  opens is the leader of that project. It builds and manages its own
  project's work through the bee chain and `LEADER.md`. It sends work for
  another project through waggledance (cross-project.md, unchanged).
- D3: The supervisor session stays the role of the waggledance hub only:
  it routes work to project leaders, relays their asks and reports from
  the board. Its write guard, Stop path, preamble and prompt line do not
  change.
- D4: `Board::keep_own_project` and its tests go. After D1 the only
  supervisor board is the waggledance board, which keeps every row
  (deletion test). This supersedes board-own-project D1.
- D5: The config key `human_session_role = "leader"` stays. It now opts
  only the waggledance project out of the supervisor role. No new value.
- D6: `packages/bee/playbooks/supervisor.md` says that the supervisor
  session is the role of the waggledance project only. It drops the
  "same project too" sentence and the "project other than waggledance"
  lines. Its examples run in the waggledance project. Every
  `--follow-up-of` command keeps `--leader` (supervisor-steer-leader-flag
  D1).
- D7: The Three roles bullet in `packages/bee/AGENTS.block.md` says that
  a supervisor session exists only in the waggledance project.
- D8: `docs/knowledge/` concepts that describe the role resolution, the
  board filter and the supervisor rule row change in the same feature.
- D9: The `waggledance-supervisor` hub skill belongs to the waggledance
  project. This feature does not change it. The result report names the
  follow-up for the waggledance leader.

## Out of scope

- A bee verb that opens a second leader session in the same project.
- A change to the `waggledance board` CLI.
