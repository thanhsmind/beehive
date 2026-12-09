# supervisor-session-role — context

Lane: standard. Class: feature. Corr: sup-20261209-8aa6.
Peer run: waggledance run-0257747d43a5a2e7 (request sup-20261209-8aa6-wd).

## Asked

The owner said on 2026-12-09 (Vietnamese, verbatim in the spec drop): a
session that the human opens and chats in is ALWAYS a supervisor. It takes
requests and gives each one to a leader. Work that fits a running leader goes
to that leader. The supervisor coordinates, checks the running work, reports,
and relays leader questions and approval asks to the human. The human can
clear the session context at any time, so the supervisor must rebuild its
picture of leaders, requests and asks from durable records.

This is framework doctrine for every host (rule
agents-feedback-changes-framework).

## Found

- `packages/bee/AGENTS.block.md:8` says "Every other session is a leader".
  No doctrine names a supervisor session.
- The SessionStart preamble is the same for every session:
  `hooks/session_preamble/budget.rs:590` `build_session_preamble_within`
  pushes `LEADER_DOCTRINE_LINE` (`budget.rs:521`) when `.bee/LEADER.md`
  exists. The renderer is pure; `hooks/session_init.rs:93` `run` does the
  impure work.
- `hooks/session_init.rs` writes `.bee/sessions/<id>.json` in
  `create_session` and restamps it in `heartbeat_session`.
- No bee code reads a `WAGGLEDANCE_*` env var. A human-opened session and a
  waggledance leader both carry `PASEO_AGENT_ID`; this leader session has no
  `WAGGLEDANCE_*` var.
- `waggledance` has `mail send`, `task <corr> reply|redo|accept|allow|deny`,
  `runs`, `state`, `dispatch`, `hold`. It has no verb that lists the asks
  that wait on the human.
- `bee supervisor …` verbs and `.bee/supervisor/` belong to the herding
  observer (`verbs/supervisor.rs:1-42`). The slp-supervisor-heartbeat
  CONTEXT rejected the router meaning of the word "supervisor" for that
  observer.
- Playbooks ship from `packages/bee/playbooks/` and onboarding copies each
  file to `.bee/playbooks/` (`onboard/apply.rs` `copy_playbook`).

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/the-supervisor-observer-and-its-interventions.md | suspect @ 2026-11-07 | The word "supervisor" already names the herding observer; D1 keeps the two roles apart. |
| docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md | suspect @ 2026-11-23 | The session record and the waggledance handoff door that D2 and D3 build on. |
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect @ 2026-12-01 | The preamble budget; D4 keeps the supervisor preamble short. |
| docs/knowledge/patterns/20260714-a-fail-open-host-swallows-fail-closed-throws.md | active | The D8 guard returns a typed refusal and never throws. |
| docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md | active | The board parse needs a test through real JSON, not a faked struct. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_init.rs` | SessionStart entry, session record create and heartbeat. |
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs` | The leader preamble and its doctrine line. |
| `packages/bee-rs/crates/bee/src/hooks/prompt_context.rs` | The UserPromptSubmit phase line. |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs` | The write guard order of checks. |
| `packages/bee-rs/crates/bee/src/verbs/handoff_door.rs` | The waggledance binary and project lookup. |
| `packages/bee/AGENTS.block.md` | The role line every host reads first. |

## Terms

| Term | Meaning |
|------|---------|
| supervisor session | A session the human opens in a project that waggledance manages. It routes work to leaders and never builds. |
| leader | A session that waggledance starts for one request, or any session when no supervisor session is possible. It runs the bee chain. |
| worker | A session a leader dispatches for one brief. |
| supervisor observer | The herding control-loop role behind `bee supervisor …`. Its name and verbs do not change. |
| board | The JSON that `waggledance board --json` returns: role, project_id, open requests, asks that wait on the human. |

## Decisions

- D1: There are three session roles: worker, leader, supervisor session.
  The word "supervisor" alone in doctrine means the supervisor session; the
  herding role keeps the full name "supervisor observer". This supersedes the
  slp-supervisor-heartbeat term row only for the session role.
- D2: bee resolves the role at SessionStart with one pure function, in this
  order:
  1. `BEE_HERDING_WORKER` set: worker.
  2. env `WAGGLEDANCE_ROLE=leader`: leader.
  3. config `human_session_role` is `"leader"`: leader (the owner opts a
     project out). The default is `"supervisor"`.
  4. Run `waggledance board --json --cwd <control root>` (add
     `--agent-id <PASEO_AGENT_ID>` when that env var is set) with a 3 s
     timeout. Board `role` is `"supervisor"` and `project_id` is not null:
     supervisor session. Board `role` is `"leader"`: leader.
  5. Any other result (no binary, unknown verb, non-zero exit, timeout, bad
     JSON, null `project_id`): leader. That is the behavior of today, so bee
     can ship before waggledance ships the board.
- D3: SessionStart stamps the resolved role as `role` in
  `.bee/sessions/<id>.json`, on create and on each SessionStart heartbeat.
  `/clear` starts a new SessionStart, so the role and the board come back
  after a clear.
- D4: A supervisor session gets a short preamble in place of the leader
  preamble, for every SessionStart source, compact included: the version
  line, the onboarding line, the supervisor doctrine line that points to
  `.bee/playbooks/supervisor.md`, and a `### Supervisor board` block. The
  block lists open requests (corr, run_id, project, status, summary) and
  every ask that waits on the human (kind, corr, project, summary, the
  `answer_with` line). It shows at most 20 rows of each kind and names the
  rest as "+N more — run `waggledance board`". An empty board says so.
- D5: The UserPromptSubmit line for a supervisor session is one fixed line
  with no process call: `bee: supervisor session — route work through
  waggledance; read waggledance board before you report.`
- D6: The supervisor doctrine ships as the playbook
  `packages/bee/playbooks/supervisor.md`, copied by onboarding like every
  playbook. `packages/bee/AGENTS.block.md` and `AGENTS.windows.md` name the
  three roles and tell a supervisor session to read that playbook and not
  `.bee/LEADER.md`. `packages/bee/LEADER.md` lists the playbook in its index.
- D7: The playbook rules: route every request that writes anything to a
  leader through `waggledance dispatch --leader`, same project included,
  with the three tiers (follow-up of the owning leader, new leader plus a
  steer note, new leader). Answer a plain question with read-only reads.
  Relay each board ask to the human; send the answer back with
  `waggledance task <corr> reply|accept|allow|deny`. After a clear, trust
  only the board. Never edit source, claim cells, approve or run gates,
  merge, or release.
- D8: The write guard refuses Edit, Write, MultiEdit and apply_patch in a
  session whose record says `role: supervisor`, for every path except under
  `.bee/tmp/`. The refusal names the remedy: hand the work to the leader with
  `waggledance dispatch --project <id> --leader`, or set
  `human_session_role` to `"leader"`. Shell commands are not parsed for this
  rule; the doctrine covers them.
- D9: waggledance owns W1 (env `WAGGLEDANCE_ROLE=leader`,
  `WAGGLEDANCE_RUN_ID`, `WAGGLEDANCE_CORR` on each leader it starts), W2 (the
  `waggledance board --json [--cwd] [--agent-id]` verb and its JSON shape) and
  W3 (the waggledance-supervisor skill as the standing role). The contract
  text is `waggledance-contract.md` in this folder, as sent; beehive never edits waggledance.

## Out of scope

- A bee verb that wraps the board. The supervisor runs `waggledance board`.
- Refusing bee CLI verbs (cells claim, gate) in a supervisor session.
- Changes to the herding supervisor observer.
