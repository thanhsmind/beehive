# own-project-supervisor — Plan

Playbook: skills/bee-planning/playbooks/feature.md (situation skills/bee-planning/playbooks/feature/feature.md)

Lane: standard. Class: feature. Decisions: CONTEXT.md D1–D4.

## Summary

The session the owner opens in a project becomes its supervisor again. It
hands each request to a leader of the same project that bee opens in Paseo,
shows the owner what the leaders ask, and sends the owner's answer back.
waggledance is not in this path; it stays the hub for many projects and for
work that goes to another project. A project with no Paseo keeps today's
behavior: the owner's session is the leader.

Mode: `standard` — 3 risk flags: external systems (Paseo CLI), changes
behavior an existing test asserts (session role tests), public contracts
(new verb group and the AGENTS role bullet).
Why this is the least workflow that protects the work: one new verb group
on the Paseo helpers that exist, one role change, one playbook; no daemon.

## Requirements (from CONTEXT.md)

- D1: in every bee project the human-opened session is the supervisor when
  Paseo is reachable; it gives each writing request to a same-project leader
  that bee opens through Paseo; it never builds.
- D2: waggledance keeps the waggledance-project hub and the cross-project
  route; a bee supervisor sends other-project work through `waggledance dispatch`.
- D3: same communication shape as waggledance: dispatch with a request id,
  follow-up and steer, a board of requests and asks, asks of kind question or
  permission, answers reply, redo, accept, allow, deny; the leader reports
  through a bee verb.
- D4: a session is a leader when bee opened it as a leader, when
  `WAGGLEDANCE_ROLE=leader`, or when `human_session_role=leader`; with no
  Paseo the human session stays the leader and the preamble names the reason.

## Load-bearing claims

Labels are `read` or `ran`; evidence is a verbatim substring of the anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | Today only the waggledance project gets the supervisor role. | ran | `git show main:packages/bee-rs/crates/bee/src/hooks/session_role.rs \| sed -n 116p` | `Some(b) if b.role == "supervisor" && b.project_id.as_deref() == Some(WAGGLEDANCE_PROJECT) => {` |
| 2 | SessionStart resolves the role and the board in one call. | ran | `git show main:packages/bee-rs/crates/bee/src/hooks/session_init.rs \| sed -n 117p` | `let (role, board) = resolve_for_session(&control_root_for(&root));` |
| 3 | bee already builds a non-blocking `paseo run` argv with labels and env. | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:219 | `"--no-wait".to_string(),` |
| 4 | bee already builds the paseo permit allow and deny argv. | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:644 | `pub fn permit_argv(agent: &str, allow: bool, request: Option<&str>, all: bool) -> Vec<String> {` |
| 5 | bee already reads pending permissions from inspect output. | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:790 | `pub fn parse_pending_permissions(stdout: &str) -> Vec<(String, String)> {` |
| 6 | bee already has a cheap Paseo daemon reachability probe. | read | packages/bee-rs/crates/bee/src/herding/paseo.rs:903 | `pub fn daemon_reachable() -> bool {` |
| 7 | A new playbook file ships to every host with no list edit. | read | packages/bee-rs/crates/bee/src/onboard/plan.rs:320 | `list_files_by_suffix(&engine.playbooks_dir, ".md")` |
| 8 | The supervisor prompt line names waggledance only. | read | packages/bee-rs/crates/bee/src/hooks/prompt_context.rs:107 | `const SUPERVISOR_PROMPT_LINE: &str = "bee: supervisor session — route work through waggledance; read waggledance board before you report.";` |
| 9 | Paseo has every verb the protocol needs. | ran | `paseo send --help` | `--behavior <behavior>  From an agent (PASEO_AGENT_ID set): steer (default)` |
| 11 | Paseo send takes a prompt file and a queue behavior. | ran | `paseo send --help` | `--prompt-file <path>   Read the message from a UTF-8 text file` |
| 10 | The waggledance leader runs Claude in bypassPermissions mode. | ran | `paseo inspect d67dca5d --json` | `'Mode': 'bypassPermissions'` |

## Discovery

Read set extends CONTEXT.md with `herding/paseo.rs` (argv builders, permit,
inspect parser, reachability), `hooks/prompt_context.rs` (supervisor prompt
line), `hooks/write_guard/supervisor_session.rs` (refusal text names only
waggledance), `hooks/session_preamble/supervisor.rs` (board render), and
`onboard/plan.rs` (playbooks ship by directory). The waggledance protocol
facts come from research run run-80acabf445f31ddd (CONTEXT.md § Specific
Ideas). A read-only gather (job-1797472500717-1535586-1) was partly refused
by the worker guard; the leader read the anchors itself.

## Approach

Recommended path: a new verb group `bee lead` mirrors the waggledance agent
verbs, with the Paseo daemon as the only daemon (D3):

- `bee lead dispatch --request-id <corr> (--task-file <f> | --task <t>)
  [--follow-up-of <corr>] [--steer]`. NEW opens a leader with `paseo run
  --no-wait --json`, labels `bee.role=leader`, `bee.project=<id>`,
  `bee.corr=<corr>`, env `BEE_LEAD_ROLE=leader`, `BEE_LEAD_CORR=<corr>`,
  `BEE_LEAD_SUPERVISOR=<PASEO_AGENT_ID of the caller>`, cwd the main
  checkout, provider, model, mode and thinking from config `lead.*`
  (defaults `claude`, unset model, `bypassPermissions`, unset thinking). The
  request row is written with the agent id right after the spawn. A repeat
  request id prints the stored row and spawns nothing. FOLLOW-UP sends the
  task file into the leader of the parent request with `paseo send
  --behavior queue --no-wait --prompt-file` (one new builder in
  `herding/paseo.rs`; the herding callers do not change), row id `<corr>:r<n>`. STEER is a
  follow-up whose first line is `[bee steer]`.
- `bee lead mail --kind question|result (--text <t> | --body-file <f>)
  [--corr <corr>]` runs in a leader; corr defaults to `BEE_LEAD_CORR`. It
  writes one mail file and, when the request names a supervisor agent, sends
  that agent one queued note: `[bee lead] <corr> <kind>: <first line> — run
  bee lead board`.
- `bee lead board [--json]` prints the same `Board` shape the waggledance
  board has, `project_id` the control root directory name: requests with
  live status from `paseo inspect --json` of each stored agent id, and asks: open questions, unaccepted results, and
  each pending permission of a live leader (`paseo inspect --json`) as
  `p-<req_id>`. Each ask carries its `answer:` command.
- `bee lead task <corr> reply|redo|accept|allow|deny|dismiss [--text]
  [--req-id]`: reply and redo send `[owner reply]` / `[owner redo]` plus the
  text into the leader; accept closes the request and archives its leader; allow and deny run
  `paseo permit`; dismiss closes an ask. Each answer writes an answered mark.
- Store under the control root `.bee/lead/`: `requests/<corr>.json` (written
  by the supervisor verbs), `mail/<corr>/<seq>-<kind>.json` (written by the
  leader), `answered/<ask-id>.json` (written by the supervisor). One writer
  per file kind; the board merges at read time.
- Role (D1, D4): `resolve_role` order becomes worker; `WAGGLEDANCE_ROLE=leader`;
  `BEE_LEAD_ROLE=leader`; `human_session_role=leader`; the waggledance board
  for the waggledance project; for any other project, Paseo reachable gives
  the bee supervisor with the bee board, else leader with the reason line
  `Supervisor off: the Paseo daemon is not reachable.` The probe runs only
  on that path. Resume and compact keep a recorded role. The bee hub
  prompt line names the open-ask count from the store, so a session outside
  Paseo still sees leader asks at each prompt. The `Board` carries
  its hub (waggledance or bee); the preamble, the prompt line and the write
  guard refusal name the verbs of that hub.
- Doctrine: new playbook `packages/bee/playbooks/project-supervisor.md` (the
  bee hub procedure, Haiku-sized, same five parts as `supervisor.md`);
  `supervisor.md` and the AGENTS Three roles bullet say which hub reads
  which playbook; `packages/bee/LEADER.md` tells a leader with
  `BEE_LEAD_CORR` set to ask the owner with `bee lead mail`; the config
  reference documents `lead.*`.

Rejected alternatives:
- A bee daemon with a delivery loop like waggledance: the Paseo daemon
  already queues sends and owns agent state; a second daemon is a second
  source of truth.
- Reuse `bee herding run` for the leader: it starts a bee-ignorant worker
  with `BEE_HERDING_WORKER`, a thin boot and a one-brief mailbox; a leader
  needs the full doctrine and a long life.
- Put the bee hub into `supervisor.md`: one file with two verb sets breaks
  the one-procedure rule a small model needs (decision 7289aa2e).

Risk map:

| Component | Risk | Lands in | Proof needed |
|---|---|---|---|
| Role change for every host | MEDIUM — the one fact: the bee supervisor needs a reachable Paseo daemon, and every other path keeps today's leader (claim 6) | ops-3 | role tests for each input order row, run on head |
| Leader spawn argv | MEDIUM — the one fact: the run argv comes from the unchanged `run_argv` and the only new builder is the queued file send (claims 3, 11) | ops-1 | argv unit tests on a fake PaseoCli |
| Double send | LOW | ops-1 | a repeat request id spawns nothing |

Waves: ops-1 → ops-2 → ops-3 serial (one verb file, then the board type the
role uses); ops-4 docs runs beside ops-2 and ops-3; testers after each
implementer; ops-6 writer last.

## Hat wave synthesis

Seats: hat-facts-gaps, hat-alternatives, hat-user-impact (reports in
`.bee/mailbox/` of this feature's jobs). Taken: reuse `run_argv` labels and
add one queued file-send builder (facts B1, alternatives W1, W3); board from
stored agent ids, no project id or global label scan (facts B2, alternatives
W2); `Board` hub field moves to ops-2 (facts W4); open-ask count at each
prompt for a session outside Paseo (user-impact B1, facts W3); recorded role
kept on resume and compact (user-impact W4); opt-out line in the preamble
(user-impact W2); accept archives the leader (user-impact W5); FIX lines for
unknown corr, missing corr and a gone leader (user-impact N7); playbook text
for worktrees and the permission path (user-impact W3, N6). Kept as is: D1
gates on a reachable daemon, not on PASEO_AGENT_ID, because the owner asked
for the supervisor whenever Paseo is supported; the prompt-time count closes
the gap. Live proof: the leader runs one real `bee lead dispatch` in a
sandbox after ops-3t (`green:live`), not a cell.

## Shape

Epic map.

| Epic | Capability/Risk Area | Why It Exists | Slices | Proof Needed |
|---|---|---|---|---|
| Lead verbs | dispatch, mail | D3 | ops-1 | unit tests on a fake PaseoCli |
| Board and answers | board, task | D3 | ops-2 | unit tests on a fake PaseoCli |
| Role | supervisor in every project, fallback | D1, D4 | ops-3 | role and preamble tests |
| Doctrine | playbook, AGENTS, LEADER, config | D1–D4 | ops-4 | parity and pointer checks |
| Live proof | one real leader through Paseo | D1, D3 | leader, after ops-3t | `green:live` run in a sandbox |

Current slice: all cells below.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ops-1 | Add bee lead dispatch and mail on the Paseo helpers | verbs/lead_group.rs (new), herding/paseo.rs, verbs/mod.rs, generated/registry_payload.json | — | `bee lead dispatch` opens a leader in Paseo; a leader's `bee lead mail` reaches the supervisor | cargo test --bin bee -- lead |
| ops-1t | Test bee lead dispatch and mail | verbs/lead_group.rs tests | ops-1 | — | cargo test --bin bee -- lead |
| ops-1f | Fix the leader prompt bee path and the dangling knowledge path (fix-first) | verbs/lead_group.rs, the-paseo-channel.md | ops-1t | a leader can run .bee/bin/bee lead mail; the knowledge ratchet is green | lead_group tests, knowledge_ratchet |
| ops-1ft | Pin the leader prompt bee path | verbs/lead_group.rs tests | ops-1f | — | lead_group tests |
| ops-2 | Add bee lead board and bee lead task | verbs/lead_group.rs, hooks/session_role.rs, generated/registry_payload.json | ops-1t | `bee lead board` lists requests and asks; `bee lead task` answers them | cargo test --bin bee -- lead |
| ops-2t | Test bee lead board and task | verbs/lead_group.rs tests | ops-2 | — | cargo test --bin bee -- lead |
| ops-2f | Fix the board answer prefix, the send temp-file race and closed-leader permission asks (fix-first) | verbs/lead_group.rs | ops-2t | a supervisor can run each board answer line as written | lead_group tests |
| ops-2ft | Pin the board answer prefix, unique temp names and live-only permission asks | verbs/lead_group.rs tests | ops-2f | — | lead_group tests |
| ops-3 | Make the human session the supervisor of its own project when Paseo is up | hooks/session_role.rs, hooks/session_init.rs, hooks/session_preamble/supervisor.rs, hooks/prompt_context.rs, hooks/write_guard/supervisor_session.rs | ops-2t | a new session in beehive opens with the bee supervisor board | cargo test --bin bee -- session_role supervisor |
| ops-3t | Test the role order and the bee hub preamble | the same files' tests | ops-3 | — | cargo test --bin bee -- session_role supervisor |
| ops-3f | Keep a waggledance-project session a leader when its board says leader (fix-first) | hooks/session_role.rs | ops-3t | the waggledance hub keeps its leaders | session_role tests |
| ops-3ft | Pin the waggledance-project leader row | hooks/session_role.rs tests | ops-3f | — | session_role tests |
| ops-4 | Write the project supervisor playbook and the role doctrine | packages/bee/playbooks/project-supervisor.md (new), packages/bee/playbooks/supervisor.md, packages/bee/AGENTS.block.md, packages/bee/LEADER.md, docs/config-reference.md, regen outputs | ops-2t | a supervisor session reads one playbook with the bee lead verbs | bee dev regen; parity tests |
| ops-4c | Check playbook parity and pointers | packages/bee/playbooks/project-supervisor.md | ops-4 | — | cargo test --bin bee -- playbook supervisor agents_block |
| ops-5 | Show open requests with their task summary and gitignore the lead store (live-proof fix) | verbs/lead_group.rs, onboard/templates.rs, .gitignore | ops-3ft | the board shows what each leader was asked; a host's git status stays clean | lead_group and onboard tests |
| ops-5t | Pin the task summary, the open-only board and the gitignore | tests | ops-5 | — | lead_group and onboard tests |
| ops-6 | Consolidate knowledge and write delivery.md | docs/knowledge/, docs/history/own-project-supervisor/delivery.md | all | — | bee knowledge check |
| ops-6c | Check the consolidated knowledge and delivery record | delivery.md | ops-6 | — | bee knowledge check |

```json
[
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/herding/paseo.rs",
      "packages/bee-rs/crates/bee/src/verbs/bench_group.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-1",
    "title": "Add bee lead dispatch and mail on the Paseo helpers",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/herding/paseo.rs",
      "packages/bee-rs/crates/bee/src/verbs/mod.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "decisions": [
      "D1",
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [],
    "must_haves": {
      "truths": [
        "bee lead dispatch --request-id c1 runs one paseo run built by paseo::run_argv with job_id c1 and agent leader (labels bee_job=c1, bee_agent=leader) and env BEE_LEAD_ROLE=leader and BEE_LEAD_CORR=c1, plus BEE_LEAD_SUPERVISOR when PASEO_AGENT_ID is set",
        "provider, model, mode and thinking come from config lead.* with defaults claude, none, bypassPermissions, none",
        ".bee/lead/requests/c1.json under the control root holds agent_id right after the spawn",
        "a repeat request id spawns nothing and prints the stored row",
        "Paseo unreachable refuses with a FIX line and writes no file",
        "--follow-up-of c1 sends the task into the c1 leader with paseo send --behavior queue --no-wait and stores c1:r2; --steer prefixes [bee steer]",
        "bee lead mail --kind question|result writes .bee/lead/mail/<corr>/<seq>-<kind>.json, takes corr from BEE_LEAD_CORR, and sends one queued [bee lead] note to the supervisor agent when the request names one",
        "a new paseo.rs builder emits send <agent> --behavior queue --no-wait --prompt-file <path>; run_argv and the herding callers do not change",
        "bee lead mail with no --corr and no BEE_LEAD_CORR refuses with a FIX line; a follow-up of an unknown corr refuses with a FIX line"
      ],
      "why": "D3: the supervisor opens and feeds a same-project leader with bee verbs only.",
      "out_of_scope": [
        "bee lead board",
        "bee lead task",
        "session role"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Add one send builder to herding/paseo.rs; build verbs/lead_group.rs on the herding/paseo.rs helpers behind the PaseoCli trait so tests use a fake. Add dispatch and mail per contract 9fb819e6-2913-4c22-8f9d-ded3074433c3. Register bee lead dispatch and bee lead mail in the registry. Write the existing-test edits the change forces only. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Every truth holds; clippy clean."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-1t",
    "title": "Pin bee lead dispatch and mail with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [
      "ops-1"
    ],
    "must_haves": {
      "truths": [
        "each ops-1 truth has a named test that fails when its change is reverted"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first, then add tests for the gaps against contract 9fb819e6-2913-4c22-8f9d-ded3074433c3 with a fake PaseoCli and a temp control root.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Named tests for every ops-1 truth; green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "docs/knowledge/areas/bee-herding/the-paseo-channel.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-1f",
    "title": "Fix the leader prompt bee path and the dangling knowledge path",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "docs/knowledge/areas/bee-herding/the-paseo-channel.md"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [
      "ops-1t"
    ],
    "must_haves": {
      "truths": [
        "the leader first prompt names .bee/bin/bee lead mail, because bee is not on PATH in a host",
        "tests/knowledge_ratchet knowledge_check_findings_never_exceed_the_baseline is green: the-paseo-channel.md names packages/bee-rs/crates/bee/src/verbs/lead_group.rs, not a relative path",
        "the existing lead_group tests that pin the prompt text follow the change"
      ],
      "why": "Fix-first: ops-1 left a red ratchet and a prompt command no host can run.",
      "out_of_scope": [
        "board",
        "task"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Change the leader prompt to .bee/bin/bee lead mail; give the knowledge section the full code path; update the prompt-text tests the change forces.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group && PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test knowledge_ratchet",
    "acceptance": "Both proofs green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-1ft",
    "title": "Pin the leader prompt bee path",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [
      "ops-1f"
    ],
    "must_haves": {
      "truths": [
        "a named test fails when the leader prompt loses .bee/bin/bee"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first; add the one missing test.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Named test green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/herding/paseo.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-2",
    "title": "Add bee lead board and bee lead task",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/generated/registry_payload.json"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [
      "ops-1t"
    ],
    "must_haves": {
      "truths": [
        "bee lead board --json prints the Board shape of hooks/session_role.rs (role supervisor, project_id = the control root directory name, requests, asks); Board gains a hub field (waggledance or bee) that the waggledance JSON parse sets to waggledance",
        "a request status comes from paseo inspect --json of its stored agent_id, with no global label scan; an accepted request shows done",
        "asks list unanswered questions, unaccepted results and each pending permission of a live leader as p-<req_id>, each with its answer command",
        "bee lead task c1 reply|redo --text sends [owner reply]/[owner redo] plus the text into the c1 leader and writes an answered mark",
        "accept closes the request and archives its leader agent; dismiss closes an ask; allow|deny run paseo permit allow|deny <agent> <req_id>",
        "a pub(crate) function returns the bee Board for a control root so the session role can call it",
        "task on an unknown corr refuses with a FIX line; reply to a leader that Paseo reports gone refuses with a FIX line naming bee lead dispatch",
        "a pub(crate) function returns the count of open question and result asks from the store alone, with no Paseo call"
      ],
      "why": "D3: the board and the answers close the loop to the owner.",
      "out_of_scope": [
        "session role",
        "dispatch"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Add the hub field to Board in hooks/session_role.rs; add board and task to verbs/lead_group.rs per contract 9fb819e6-2913-4c22-8f9d-ded3074433c3, reusing paseo::permit_argv, parse_pending_permissions, inspect_argv and archive_argv. Expose the board builder and the open-ask count for ops-3. Register both verbs. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Every truth holds; clippy clean."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-2t",
    "title": "Pin bee lead board and task with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3"
    ],
    "deps": [
      "ops-2"
    ],
    "must_haves": {
      "truths": [
        "each ops-2 truth has a named test that fails when its change is reverted",
        "a full loop on a fake PaseoCli (dispatch, mail question, board, reply, board) ends with 0 asks"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first, then add tests for the gaps against contract 9fb819e6-2913-4c22-8f9d-ded3074433c3.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Named tests for every ops-2 truth; green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-2f",
    "title": "Fix the board answer prefix, the send temp-file race and closed-leader permission asks",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3",
      "fc1f6006-89ed-46cf-bc3d-8bf68198f841"
    ],
    "deps": [
      "ops-2t"
    ],
    "must_haves": {
      "truths": [
        "every answer_with command that bee lead board prints starts with .bee/bin/bee lead task",
        "every FIX line in lead_group.rs that names a bee command names .bee/bin/bee",
        "the existing tests that pin answer or FIX text follow the change",
        "send_text names its temp prompt file with a process-wide counter as well as pid and time, so two calls in one process never share a file",
        "bee lead board lists permission asks only for a leader that paseo inspect reports live"
      ],
      "why": "Fix-first: bee is not on PATH in a host, so a supervisor that runs a board answer line as written fails (decision fc1f6006-89ed-46cf-bc3d-8bf68198f841). ops-2t also found the temp-file race and the closed-leader permission asks.",
      "out_of_scope": [
        "new behavior"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Prefix the bee commands in answer_with and FIX lines with .bee/bin/; add an AtomicU64 counter to the send_text temp name; skip permission asks of a closed leader; update the text pins the change forces.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "lead_group tests green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding"
    ],
    "id": "ops-2ft",
    "title": "Pin the board answer prefix, unique temp names and live-only permission asks",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs"
    ],
    "decisions": [
      "D3",
      "fc1f6006-89ed-46cf-bc3d-8bf68198f841"
    ],
    "deps": [
      "ops-2f"
    ],
    "must_haves": {
      "truths": [
        "a named test fails when a board answer command loses the .bee/bin/bee prefix",
        "a named test fails when two send_text calls share one temp path",
        "a named test fails when a closed leader's pending permission shows on the board"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first; add the one missing test.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group",
    "acceptance": "Named test green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
      "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer",
      "hook-runtime"
    ],
    "id": "ops-3",
    "title": "Make the human session the supervisor of its own project when Paseo is up",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
      "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs"
    ],
    "decisions": [
      "D1",
      "D2",
      "D4",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b"
    ],
    "deps": [
      "ops-2t"
    ],
    "must_haves": {
      "truths": [
        "resolve_role follows the order of contract 769f0cc3-1515-45b1-841f-ad74a26c9d9b",
        "a project other than waggledance with the Paseo daemon reachable resolves to supervisor with the bee hub board",
        "with Paseo down that project resolves to leader and the leader preamble holds 'Supervisor off: the Paseo daemon is not reachable.'",
        "BEE_LEAD_ROLE=leader resolves to leader",
        "the bee hub preamble names .bee/playbooks/project-supervisor.md and bee lead board; the prompt line and the write-guard refusal name bee lead dispatch",
        "the waggledance hub preamble, prompt line and refusal text do not change",
        "the Paseo probe runs only on the non-waggledance path, after the three leader checks",
        "on SessionStart source resume or compact, a session with a recorded role keeps it",
        "the bee hub preamble holds one line naming the opt-out human_session_role = \"leader\"",
        "in a bee hub supervisor session the UserPromptSubmit line names the open-ask count from the store when it is above 0, so a session outside Paseo still sees leader asks"
      ],
      "why": "D1 and D4: the owner's session routes; the leader bee opens builds.",
      "out_of_scope": [
        "lead verbs",
        "playbook text"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Add the bee lead env input, a Paseo reachability input (lazy, paseo::daemon_reachable) and a hub field on Board; build the bee board through the ops-2 function; make the preamble, prompt line and refusal pick text by hub; carry the Paseo-down reason into the leader preamble. Keep the recorded role on resume and compact; put the open-ask count into the bee hub prompt line. Update the existing role tests the change forces. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_role hooks::session_preamble hooks::write_guard::supervisor_session hooks::prompt_context",
    "acceptance": "Every truth holds; clippy clean."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer",
      "hook-runtime"
    ],
    "id": "ops-3t",
    "title": "Pin the role order and the bee hub texts with independent tests",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs",
      "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs"
    ],
    "decisions": [
      "D1",
      "D4",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b"
    ],
    "deps": [
      "ops-3"
    ],
    "must_haves": {
      "truths": [
        "each row of the role order in contract 769f0cc3-1515-45b1-841f-ad74a26c9d9b has a named test",
        "a test runs the same beehive-like inputs that gave leader on main and asserts supervisor with Paseo up",
        "rows for Paseo up with PASEO_AGENT_ID unset, resume keeping the role, and the opt-out line have named tests"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first, then add tests for the gaps against contract 769f0cc3-1515-45b1-841f-ad74a26c9d9b.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_role hooks::session_preamble hooks::write_guard::supervisor_session hooks::prompt_context",
    "acceptance": "Named tests for every row; green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer",
      "hook-runtime"
    ],
    "id": "ops-3f",
    "title": "Keep a waggledance-project session a leader when its board says leader",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
    ],
    "decisions": [
      "D2",
      "D4",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b",
      "e848b1aa-9797-405d-ad7a-381f851be997"
    ],
    "deps": [
      "ops-3t"
    ],
    "must_haves": {
      "truths": [
        "a waggledance board that answers with project_id waggledance and a role other than supervisor resolves to leader, with no Paseo probe",
        "a board for another project, or no board, still follows the Paseo rule"
      ],
      "why": "Fix-first: ops-3t found the waggledance project fell through to the bee supervisor (contract 769f0cc3-1515-45b1-841f-ad74a26c9d9b, amendment e848b1aa-9797-405d-ad7a-381f851be997; CONTEXT D2).",
      "out_of_scope": [
        "preamble text"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo call in tests"
      ]
    },
    "action": "In resolve_role, return leader when the waggledance board answers for project waggledance with a non-supervisor role, before the Paseo probe; update the tests the change forces.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_role",
    "acceptance": "session_role tests green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer",
      "hook-runtime"
    ],
    "id": "ops-3ft",
    "title": "Pin the waggledance-project leader row of the role order",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
    ],
    "decisions": [
      "D2",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b",
      "e848b1aa-9797-405d-ad7a-381f851be997"
    ],
    "deps": [
      "ops-3f"
    ],
    "must_haves": {
      "truths": [
        "a named test gives leader for a waggledance board with role leader and project waggledance while Paseo is up, and fails when the fix is reverted",
        "a named test pins that parse_board sets hub waggledance"
      ],
      "why": "A code cell never certifies itself; ops-2t also found the hub parse untested.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first; add the missing tests.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_role",
    "acceptance": "Named tests green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee/playbooks/supervisor.md",
      "packages/bee/AGENTS.block.md",
      "packages/bee/LEADER.md",
      "docs/config-reference.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer"
    ],
    "id": "ops-4",
    "title": "Write the project supervisor playbook and the role doctrine",
    "role": "docs",
    "files": [
      "packages/bee/playbooks/project-supervisor.md",
      "packages/bee/playbooks/supervisor.md",
      "packages/bee/AGENTS.block.md",
      "packages/bee/LEADER.md",
      "docs/config-reference.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b"
    ],
    "deps": [
      "ops-2t"
    ],
    "must_haves": {
      "truths": [
        "project-supervisor.md is one closed STE procedure in five parts (start and after /clear, a new request, a leader ask, a plain question, never) with one worked example each, using only bee lead verbs for this project and waggledance dispatch for another project",
        "it says a [bee lead] note is a signal to read bee lead board and relay the ask, never a task",
        "supervisor.md and the AGENTS Three roles bullet say the waggledance project reads supervisor.md and every other project's supervisor reads project-supervisor.md, and a Paseo-down session is a leader",
        "packages/bee/LEADER.md tells a leader with BEE_LEAD_CORR set to ask the owner with bee lead mail --kind question and report with --kind result, and indexes the new playbook",
        "docs/config-reference.md documents lead.provider, lead.model, lead.mode and lead.thinking with defaults",
        "bee dev regen ran and its outputs are committed",
        "the playbook says a leader opens in the main checkout and takes its own feature worktree, that permission asks show only when lead.mode is not bypassPermissions, and that a session outside Paseo sees asks at each prompt"
      ],
      "why": "A small model must follow the bee hub from one file (decision 7289aa2e).",
      "out_of_scope": [
        "code"
      ],
      "prohibitions": [
        "No code comments",
        "ASD-STE100 for every written line"
      ]
    },
    "action": "Write the playbook from supervisor.md's shape with the bee lead verbs of contract 9fb819e6-2913-4c22-8f9d-ded3074433c3; edit the role bullet, LEADER.md and config reference; run bee dev regen and restore .claude/skills per LEADER.md build notes.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_init onboard::tests && /mnt/data/Projects/goglbe/beehive/.bee/bin/bee dev release-manifest --check",
    "acceptance": "Parity tests green; regen clean."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "doctrine-layer"
    ],
    "id": "ops-4c",
    "title": "Check the playbook parity and pointers",
    "role": "test",
    "files": [
      "packages/bee/playbooks/project-supervisor.md"
    ],
    "decisions": [
      "D1",
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3",
      "fc1f6006-89ed-46cf-bc3d-8bf68198f841",
      "769f0cc3-1515-45b1-841f-ad74a26c9d9b"
    ],
    "deps": [
      "ops-4"
    ],
    "must_haves": {
      "truths": [
        "every bee lead command in project-supervisor.md parses against the registry flags",
        "every path the AGENTS bullet and LEADER.md name exists in a rendered host"
      ],
      "why": "A docs cell gets a separate parity check.",
      "out_of_scope": [
        "edits"
      ],
      "prohibitions": [
        "Do not edit files"
      ]
    },
    "action": "Run each backticked bee lead command in the playbook with --help --brief and check the flags; run the parity tests.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- hooks::session_init onboard::tests",
    "acceptance": "No mismatch.",
    "tester_rule": true,
    "regen_obligation_ack": "check-only cell; ops-4 owns the regen chain and the manifest"
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "onboarding"
    ],
    "id": "ops-5",
    "title": "Show open requests with their task summary and gitignore the lead store",
    "role": "code",
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs",
      ".gitignore"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3",
      "dd9ba725-e5c7-4440-8826-0e5b40a1deb6"
    ],
    "deps": [
      "ops-3ft"
    ],
    "must_haves": {
      "truths": [
        "a request summary on bee lead board is the first line of its dispatched task and does not change when the leader mails",
        "bee lead board omits an accepted request",
        "onboarding writes .bee/lead/ into the host gitignore beside .bee/mailbox/, and this repo's .gitignore holds it"
      ],
      "why": "The live run showed all three gaps (run 20261217-152246-4088919).",
      "out_of_scope": [
        "role order"
      ],
      "prohibitions": [
        "No code comments",
        "No live Paseo or model call in tests"
      ]
    },
    "action": "Store the task first line on the request row at dispatch and read it for the summary; skip accepted requests on the board; add .bee/lead/ to the onboarding gitignore list and to .gitignore; update the pins the change forces.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group onboard::",
    "acceptance": "Both test groups green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "onboarding"
    ],
    "id": "ops-5t",
    "title": "Pin the task summary, the open-only board and the lead store gitignore",
    "role": "test",
    "tester_rule": true,
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/lead_group.rs",
      "packages/bee-rs/crates/bee/src/onboard/templates.rs"
    ],
    "decisions": [
      "D3",
      "9fb819e6-2913-4c22-8f9d-ded3074433c3",
      "dd9ba725-e5c7-4440-8826-0e5b40a1deb6"
    ],
    "deps": [
      "ops-5"
    ],
    "must_haves": {
      "truths": [
        "each ops-5 truth has a named test that fails when its change is reverted"
      ],
      "why": "A code cell never certifies itself.",
      "out_of_scope": [
        "production code changes"
      ],
      "prohibitions": [
        "No code comments",
        "Do not change production code"
      ]
    },
    "action": "Judge existing coverage first; add the missing tests.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- verbs::lead_group onboard::",
    "acceptance": "Named tests green."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "doctrine-layer"
    ],
    "id": "ops-6",
    "title": "Consolidate knowledge and write delivery.md",
    "role": "writer",
    "files": [
      "docs/knowledge/areas/bee-herding/own-project-supervisor.md",
      "docs/knowledge/index.md",
      "docs/history/own-project-supervisor/delivery.md"
    ],
    "decisions": [
      "D1",
      "D2",
      "D3",
      "D4"
    ],
    "deps": [
      "ops-1ft",
      "ops-1t",
      "ops-2ft",
      "ops-2t",
      "ops-3ft",
      "ops-3t",
      "ops-4c",
      "ops-5t"
    ],
    "must_haves": {
      "truths": [
        "bee knowledge consolidate ran for the feature",
        "a concept page explains the bee lead verbs, the store and the role order, citing D1-D4",
        "delivery.md names what shipped and the live proof"
      ],
      "why": "Knowledge is the state layer.",
      "out_of_scope": [
        "code"
      ],
      "prohibitions": [
        "No code comments"
      ]
    },
    "action": "Run bee knowledge consolidate --feature own-project-supervisor, write the deduped concept and delivery.md, update the router-triage supervisor row.",
    "verify": "/mnt/data/Projects/goglbe/beehive/.bee/bin/bee knowledge check",
    "acceptance": "Check clean."
  },
  {
    "feature": "own-project-supervisor",
    "lane": "standard",
    "read_first": [
      "docs/history/own-project-supervisor/CONTEXT.md",
      "docs/history/own-project-supervisor/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "bee-herding",
      "doctrine-layer"
    ],
    "id": "ops-6c",
    "title": "Check the consolidated knowledge and delivery record",
    "role": "test",
    "tester_rule": true,
    "files": [
      "docs/history/own-project-supervisor/delivery.md"
    ],
    "decisions": [
      "D1",
      "D3"
    ],
    "deps": [
      "ops-6"
    ],
    "must_haves": {
      "truths": [
        "every file:line the new concept cites exists",
        "delivery.md names the live proof run"
      ],
      "why": "A writer cell gets a separate check.",
      "out_of_scope": [
        "edits"
      ],
      "prohibitions": [
        "Do not edit files"
      ]
    },
    "action": "Open each anchor the concept cites and run bee knowledge check.",
    "verify": "/mnt/data/Projects/goglbe/beehive/.bee/bin/bee knowledge check",
    "acceptance": "Check clean; anchors exist."
  }
]
```

## Test matrix

- Happy: `bee lead dispatch --request-id c1 --task t` on a fake PaseoCli runs
  one `paseo run` with the three labels and three env values and stores the
  agent id. Pass when the stored row has `agent_id` and the argv holds
  `bee.corr=c1`.
- Happy: `bee lead mail --kind question --text q` with `BEE_LEAD_CORR=c1`
  writes one mail file and sends one queued note to the supervisor agent.
  Pass when the board lists ask kind question for c1 with `answer: bee lead task c1 reply --text`.
- Happy: `bee lead task c1 reply --text a` sends `[owner reply] a` into the
  leader and the ask leaves the board. Pass when the board shows 0 asks.
- Edge: a repeat `--request-id c1` spawns nothing. Pass when the fake records
  one `run` call.
- Edge: a pending permission on a live leader shows as ask `p-<req>`, and
  `allow` runs `paseo permit allow <agent> <req>`. Pass when the fake records that argv.
- Edge: follow-up of c1 sends into the leader of c1 with `--behavior queue`
  and stores row `c1:r2`. Pass when the row exists.
- Error: Paseo unreachable on dispatch refuses with a FIX line and stores no
  row. Pass when the exit code is non-zero and no file is written.
- Role: each order row (worker; WAGGLEDANCE_ROLE; BEE_LEAD_ROLE; config;
  waggledance board; Paseo up; Paseo down) gives the expected role. Pass when
  each test asserts its row. Same scenario on main and head: a beehive
  session with Paseo up is leader on main and supervisor on head.
- Role: Paseo up with PASEO_AGENT_ID unset gives supervisor, and the prompt
  line names 1 open ask after one leader question. Pass when the line holds
  `1`.
- Role: resume of a session recorded as supervisor stays supervisor with
  Paseo down. Pass when the role is supervisor.
- Error: `bee lead task` on an unknown corr and `bee lead mail` with no corr
  refuse with a FIX line. Pass when each exits non-zero with `FIX:`.
- Preamble: the bee hub preamble names `project-supervisor.md` and `bee lead
  board`; the Paseo-down leader preamble holds the reason line.

## Open Questions

(none)

## Out of scope

- Any change to waggledance.
- Cross-project routing (unchanged, D2).
- A bee daemon.
