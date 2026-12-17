# own-project-supervisor — Context

**Feature slug:** own-project-supervisor
**Date:** 2026-12-17
**Shaping session:** complete
**Scope:** Standard
**Domain types:** RUN | CALL

## Asked

The owner said on 2026-12-17 (Vietnamese, verbatim):

> Theo yêu cầu trước của tôi là những session do manula người dùng tạo sẽ
> đóng vai trò supervisor, nhận yêu cầu rồi giao cho leader giống cách
> waggledance đang làm nhưng hiện tại dùng chính tool của beehive để tạo
> leader và quản lý communication với leader đó,, nếu leader cần human thì
> sẽ báo lại supervisor giao việc cho mình

> hiện nên hỗ trợ paseo, lấy cách mà waggle dang quản lý communication
> supervisor mở các leader dùng herdring qua paseo và chỉ cần làm giống vậy
> thôi, như vậy chỉ mang supervisor về là được, chỉ là sẽ standolone không
> bị phải nhờ waggledance làm việc đó, waggledance khi này chỉ đóng vai trò
> supervisor quản lý nhiều project và kết nối giao leader cross project

## Feature Boundary

bee gives every project a standalone supervisor session: the session the
human opens takes each request, opens or reuses a leader of the same
project through Paseo, relays each leader ask to the human and each answer
back, all with bee verbs and no waggledance in the path. The feature ends
there: waggledance keeps the multi-project hub and the cross-project route.

## Found

- own-project-leader D1 (f4cdce12) made the human session the leader of
  every project other than waggledance, because "bee has no verb that opens
  a leader session in the same project without waggledance"
  (`docs/history/own-project-leader/CONTEXT.md`, Found).
- `resolve_role` gives the supervisor role only for the waggledance board
  of the waggledance project
  (`packages/bee-rs/crates/bee/src/hooks/session_role.rs:115-120`).
- `bee herding run` starts a bee-ignorant worker on one brief; inside Paseo
  it starts through `paseo run`, reads its outcome from the job mailbox and
  records `steer_to` (`docs/knowledge/areas/bee-herding/claude-session-transport.md`).
- The supervisor playbook routes only through `waggledance dispatch` and
  `waggledance task` (`packages/bee/playbooks/supervisor.md`).
- own-project-handoff D1-D5 (8d437964, ed1d0dba) removed every
  same-project leader handoff through waggledance. This feature keeps that:
  the new path has no waggledance in it.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | In every bee project, the session that the human opens is the supervisor of that project when Paseo is reachable. It gives each request that writes anything to a leader of the same project that bee opens through Paseo, with no waggledance in the path. It never builds. Supersedes own-project-leader D1 and D4 (store 9c693819). | Owner request 2026-12-17. |
| D2 | waggledance keeps two jobs only: the supervisor of the waggledance project, which manages many projects, and the route that gives work to the leader of another project. A bee supervisor sends other-project work through `waggledance dispatch`, as `cross-project.md` says (store faebfe63). | Owner request 2026-12-17. |
| D3 | The bee supervisor and its leaders use the same communication shape as waggledance: dispatch with a request id, follow-up and steer to a running leader, a board of open requests and asks, a leader ask of kind question or permission, and the answers reply, redo, accept, allow, deny. The leader reports through a bee verb, not `waggledance mail`. The transport details copy the waggledance protocol (store 0db1f7e1). | Owner: copy the waggledance way; one shape keeps one supervisor procedure. |
| D4 | A session is a leader when bee opened it as a leader, when `WAGGLEDANCE_ROLE=leader`, or when config `human_session_role=leader`. When Paseo is not reachable, the human session stays the leader of its project and the SessionStart preamble names the reason in one line (store 919cb153, auto under gate_bypass full). | A host with no Paseo must still work. |

### Agent's Discretion

Planning picks the verb names, the store layout and the Paseo argv, from the
waggledance research answer and the bee herding code. The owner delegated
the transport: "chỉ cần làm giống vậy thôi".

## Terms

| Term | Meaning in this feature |
|------|-------------------------|
| bee supervisor | The human-opened session of a bee project under D1. It routes; it never builds. |
| own leader | A leader session of the same project that bee opens through Paseo for the bee supervisor. |
| ask | A question or permission request from an own leader that waits on the human. |

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/claude-session-transport.md | confirmed @ 2026-12-13 | The Paseo route, `steer_to` and the mailbox result channel the own leader can reuse. |
| docs/knowledge/areas/bee-herding/the-paseo-channel.md | active @ 2026-11-07 | Paseo spawn, liveness, answers and steering. |
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect @ 2026-12-13 | Holds the supervisor rule row that D1 changes. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_role.rs` | The session role; D1 and D4 change it. |
| `packages/bee/playbooks/supervisor.md` | The supervisor procedure; D3 adds the bee verbs. |
| `packages/bee/AGENTS.block.md` | The Three roles bullet. |
| `packages/bee-rs/crates/bee/src/herding/run.rs` | The Paseo spawn and poll loop. |
| `packages/bee-rs/crates/bee/src/herding/paseo.rs` | The Paseo argv and agent control. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs` | The supervisor write refusal. |

## Specific Ideas And References

The waggledance protocol, from its leader (research run run-80acabf445f31ddd,
mail seq 548, 2026-12-17). bee copies it with the Paseo daemon as the only
daemon:

- Spawn: a queued run becomes one `paseo run` with labels `waggledance.role`,
  `waggledance.project`, `waggledance.run` and env `WAGGLEDANCE_ROLE`,
  `RUN_ID`, `CORR`. The first prompt is a preamble that ends with a hold line.
- New work opens a new leader. A follow-up, a reply and a redo go into the
  running leader with `paseo send --prompt-file`. A steer is a follow-up whose
  first line is `[waggledance steer]`.
- Leader to supervisor: `mail send` stores a row in an inbox. A 30 s heartbeat
  reads `paseo permit ls` and turns each pending permission into ask
  `p-<req_id>`. `allow` and `deny` run `paseo permit allow|deny <leader> <req_id>`.
- Run state comes from Paseo at turn end; `await` reads only the stored runs.
- Pitfalls the copy keeps: never send one task twice (request id), store the
  leader id as early as possible, a wait timeout never ends a run, check the
  real mode instead of trusting inspect, nudge a silent leader once.
- A steer to a busy leader waits until its turn ends.

## Open Questions

- None for shaping. Planning picks verb names, store layout and argv
  (Agent's Discretion).
