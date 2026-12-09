# supervisor-session-role — plan

Source: CONTEXT.md in this folder. Playbook:
skills/bee-planning/playbooks/feature/feature.md. Corr: sup-20261209-8aa6.

## Summary

Give bee a third session role, the supervisor session (CONTEXT D1). bee
resolves the role at SessionStart (D2), stamps it in the session record (D3),
shows a supervisor session a short preamble with the waggledance board (D4)
and a fixed prompt line (D5), ships the supervisor doctrine as a playbook
(D6, D7), and refuses file writes in a supervisor session (D8). waggledance
ships the role env, the board verb and the skill (D9) in run
run-0257747d43a5a2e7.

## Data shape

`SessionRole { Worker, Leader, Supervisor }` and the `Board` record of
contract W2 (requests and asks). One pure fn `resolve_role` decides the role
from typed inputs; one impure shell runs the board command with a 3 s timeout.
The session record field `role` is the one shared state; SessionStart is its
only writer, the write guard and the prompt hook only read it.

architect skipped: one data shape, fixed by the waggledance contract; the
open choice (playbook against a new SUPERVISOR.md) is recorded in decision
7a007e77.

tutorial skipped: no other code calls these functions; the caller is the
SessionStart hook.

## Throughput checkpoint

- Blocking first steps: ssr-1 (role resolver) before ssr-2 and ssr-3.
- Independent workstreams: ssr-4 (docs) runs beside ssr-1. ssr-2 and ssr-3
  touch disjoint files and run in parallel after ssr-1.
- Shared mutable state: the session record `role` field has one writer
  (session_init); the readers never write it.
- Smallest safe decomposition: three code cells, each with its own tester
  cell (ssr-5, ssr-6, ssr-7), and one docs cell with its checker (ssr-8).

## Waves

1. ssr-1, ssr-4
2. ssr-2, ssr-3, ssr-5
3. ssr-6, ssr-7, ssr-8

## Proof

Each cell proves itself with its scoped verify. The full suite runs once with
`bee test` before `bee worktree merge`. The live proof drives the installed
binary's SessionStart hook with a fake `waggledance board` on PATH, because
the real verb ships later from waggledance.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | session_init's run is the impure SessionStart entry | read | packages/bee-rs/crates/bee/src/hooks/session_init.rs:93 | `pub fn run(argv: &[String], stdin: &str) -> Outcome {` |
| 2 | The leader doctrine line is pushed only when .bee/LEADER.md exists | read | packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs:624 | `if root.join(".bee").join("LEADER.md").is_file() {` |
| 3 | create_session writes .bee/sessions/<id>.json | read | packages/bee-rs/crates/bee/src/hooks/session_init.rs:547 | `fn create_session(` |
| 4 | handoff_door already finds the waggledance project for a root | read | packages/bee-rs/crates/bee/src/verbs/handoff_door.rs:293 | `pub fn probe_door(main_root: &Path) -> HandoffDoor {` |
| 5 | Onboarding copies each shipped playbook to .bee/playbooks/ | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:776 | `"copy_playbook" => {` |
| 6 | The AGENTS block has a 3000-byte thin limit | read | packages/bee-rs/crates/bee/tests/rule_index_parity.rs:42 | `const THIN_BLOCK_LIMIT: usize = 3000;` |
| 7 | waggledance has no board verb yet | ran | `waggledance board --json` | `error: unrecognized subcommand 'board'` |

## Cells

The full cell JSON is the current slice; `bee cells show <id>` prints each one.

- **ssr-1** (code, deps none) — Resolve the session role from env, config and the waggledance board.
- **ssr-2** (code, deps ssr-1) — Stamp the session role and render the supervisor preamble and prompt line.
- **ssr-3** (code, deps ssr-1) — Refuse file writes in a supervisor session.
- **ssr-4** (docs, deps none) — Ship the supervisor session doctrine and the three roles.
- **ssr-5** (test, deps ssr-1) — Test the session role resolver against its contract.
- **ssr-6** (test, deps ssr-2) — Test the supervisor preamble, role stamp and prompt line.
- **ssr-7** (test, deps ssr-3) — Test the supervisor write refusal.
- **ssr-8** (test, deps ssr-4) — Check the supervisor doctrine against its contract.

```json
[
  {
    "id": "ssr-1",
    "feature": "supervisor-session-role",
    "title": "Resolve the session role from env, config and the waggledance board",
    "lane": "standard",
    "role": "code",
    "behavior_change": true,
    "deps": [],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/mod.rs",
      "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md",
      "docs/history/supervisor-session-role/waggledance-contract.md",
      "packages/bee-rs/crates/bee/src/verbs/handoff_door.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Create packages/bee-rs/crates/bee/src/hooks/session_role.rs and register it in hooks/mod.rs. Data shape first (CONTEXT D2, contract W2): `pub(crate) enum SessionRole { Worker, Leader, Supervisor }` with `as_str()` -> \"worker\"|\"leader\"|\"supervisor\" and a `from_record_str`; serde-Deserialize structs `Board { role: String, project_id: Option<String>, run_id: Option<String>, requests: Vec<BoardRequest>, asks: Vec<BoardAsk> }`, `BoardRequest { corr, run_id, project_id, summary, status, updated_at }`, `BoardAsk { id, corr, run_id, project_id, kind, summary, req_id: Option<String>, sent_at, answer_with }` — every field #[serde(default)] so a partial board parses; a JSON value that is not an object fails. A pure fn `resolve_role(inputs: &RoleInputs, board: impl FnOnce() -> Option<Board>) -> (SessionRole, Option<Board>)` where RoleInputs { worker_marker: bool, waggledance_role_env: Option<String>, human_session_role: Option<String> } follows D2 steps 1-5 exactly; the board closure runs only at step 4; a supervisor result returns the board. An impure `resolve_for_session(control_root: &Path) -> (SessionRole, Option<Board>)` reads crate::hooks::herding_worker_marker_set(), env WAGGLEDANCE_ROLE, config key human_session_role (read the merged config fail-open, the same way session_init reads its hooks config), and runs `<waggledance binary> board --json --cwd <control_root> [--agent-id <PASEO_AGENT_ID>]` using verbs::handoff_door::waggledance_binary_for_root (make it pub(crate) if needed) with a 3 s timeout: spawn with piped stdout and null stdin, poll try_wait, kill on timeout; non-zero exit, timeout or bad JSON -> None. Add `pub(crate) fn read_role_for_session(control_root: &Path, session_id: &str) -> Option<SessionRole>` that reads `role` from .bee/sessions/<id>.json with the existing read_session_record. Unit tests in the same file cover every D2 branch through the pure fn with a fake board closure (the closure is not called for worker, env leader or config leader; null project_id -> leader; board role leader -> leader; None -> leader; supervisor with project_id -> supervisor plus board), and Board parsing of a full and a minimal JSON. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role",
    "must_haves": {
      "truths": [
        "resolve_role returns leader on every board failure, so a host without waggledance board keeps today's behavior",
        "the board command runs only when steps 1-3 of D2 do not decide the role",
        "the board call cannot block longer than about 3 s"
      ],
      "artifacts": [
        "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
      ],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit to session_init.rs, the preamble or the write guard (ssr-2, ssr-3)"
      ],
      "why": "The role decides which doctrine a session reads; a wrong default would turn every leader into a supervisor before waggledance ships the board.",
      "out_of_scope": [
        "the preamble, prompt line and write guard (ssr-2, ssr-3)",
        "a bee verb that wraps the board"
      ]
    }
  },
  {
    "id": "ssr-2",
    "feature": "supervisor-session-role",
    "title": "Stamp the session role and render the supervisor preamble and prompt line",
    "lane": "standard",
    "role": "code",
    "behavior_change": true,
    "deps": [
      "ssr-1"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/mod.rs",
      "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "CONTEXT D3, D4, D5. In hooks/session_init.rs `run`: call session_role::resolve_for_session(control root) once, before register_acting_session; pass the role into create_session and heartbeat_session so both write `role` (SessionRole::as_str) into .bee/sessions/<id>.json — the heartbeat overwrites it. When the role is Supervisor, compose the output with the new pure renderer instead of compose_output_budgeted, for every event source (compact included); keep the belt line prefix; skip handoff_check_lines. Leader and worker output stays byte-identical to today. New pure renderer hooks/session_preamble/supervisor.rs `build_supervisor_preamble(onboarding_line: &str, board: &Board) -> String` with these lines: `## bee v{BEE_VERSION}`; the onboarding line; `Supervisor session: read .bee/playbooks/supervisor.md in full now; do not read .bee/LEADER.md. Route every request that writes anything to a leader through waggledance; answer questions with read-only reads.`; `- Project: <project_id>`; `### Supervisor board`; `Open requests (N):` then rows `- <corr> | <run_id> | <project_id> | <status> | <summary>`; `Asks waiting on the human (M):` then rows `- [<kind>] <corr> | <project_id> | <summary> — answer: <answer_with>`; at most 20 rows of each, then `- +K more — run waggledance board`; `- none` when a list is empty; last line `Board source: waggledance board — re-read it before you report, never from memory.` Reuse the existing onboarding_line helper. In hooks/prompt_context.rs: when the session record's role is supervisor (session_role::read_role_for_session), print exactly `bee: supervisor session — route work through waggledance; read waggledance board before you report.` in place of the phase lines; no process call. Tests: create and heartbeat stamp role; renderer output for an empty board, a full board and more than 20 rows; prompt line for a supervisor record and unchanged output for a leader record. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_init session_preamble prompt_context session_role",
    "must_haves": {
      "truths": [
        "a leader or worker session's SessionStart and prompt output does not change",
        "a supervisor session's preamble names .bee/playbooks/supervisor.md and lists the board requests and asks",
        "the session record carries role after SessionStart"
      ],
      "artifacts": [
        "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs"
      ],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit to the write guard",
        "No call to waggledance from the prompt hook"
      ],
      "why": "After /clear the supervisor knows only what SessionStart prints; the board in the preamble is how it keeps its requests and asks.",
      "out_of_scope": [
        "the write guard (ssr-3)",
        "a board call on each prompt"
      ]
    }
  },
  {
    "id": "ssr-3",
    "feature": "supervisor-session-role",
    "title": "Refuse file writes in a supervisor session",
    "lane": "standard",
    "role": "code",
    "behavior_change": true,
    "deps": [
      "ssr-1"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "CONTEXT D8. Add write_guard/supervisor_session.rs with a pure `supervisor_write_refusal(role: Option<SessionRole>, tool_name: &str, rel_paths: &[String]) -> Option<String>`: Some only when role is Supervisor, the tool is Edit|Write|MultiEdit|apply_patch|ApplyPatch, and at least one target path is not under `.bee/tmp/`. The text: `bee write guard denied <tool>: this is a supervisor session, which routes work and never edits files. FIX: hand the work to the project's leader with waggledance dispatch --project <id> --leader --task-file <file under .bee/tmp/>; or, if the owner wants this session to build, set human_session_role to \"leader\" in .bee/config.json and start a new session.` Wire it in main.rs run_native_with_roots right after the global_config_write_denial check, for write tools and apply_patch only: read the payload session_id, look the role up with session_role::read_role_for_session on the control root (ctx.control_root, else the store root), compute the target paths with the helpers the guard already uses for Edit/Write/apply_patch targets, and emit code 2. A missing session id or record means no refusal. Tests: a refusal for each write tool on a source path, allow under .bee/tmp/, no refusal for leader, worker or no record, and Bash is never refused by this rule. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "a supervisor session cannot Edit or Write a file outside .bee/tmp/",
        "leader and worker sessions see no new refusal",
        "the refusal names both remedies"
      ],
      "artifacts": [
        "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs"
      ],
      "key_links": [],
      "prohibitions": [
        "No code comments",
        "No edit to session_init.rs or the preamble"
      ],
      "why": "The owner asked that the supervisor never builds; doctrine alone has failed before, so the guard enforces it for file writes.",
      "out_of_scope": [
        "parsing Bash commands for writes",
        "refusing bee CLI verbs"
      ]
    }
  },
  {
    "id": "ssr-4",
    "feature": "supervisor-session-role",
    "title": "Ship the supervisor session doctrine and the three roles",
    "lane": "standard",
    "role": "docs",
    "behavior_change": true,
    "deps": [],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee/playbooks/supervisor.md",
      "packages/bee/AGENTS.block.md",
      "packages/bee/AGENTS.windows.md",
      "packages/bee/LEADER.md",
      "AGENTS.md",
      ".bee/LEADER.md",
      ".bee/playbooks/supervisor.md",
      ".bee/onboarding.json",
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md",
      "docs/history/codex-harness-hardening/release-manifest.json"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md",
      "docs/history/supervisor-session-role/waggledance-contract.md",
      "packages/bee/playbooks/cross-project.md",
      "packages/bee/AGENTS.block.md"
    ],
    "affects_skills": [],
    "affects_specs": [
      "docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md"
    ],
    "action": "CONTEXT D1, D6, D7, in ASD-STE100 Simplified Technical English. (a) New packages/bee/playbooks/supervisor.md: first line `# Supervisor session`, a `Read when:` line (the SessionStart preamble names this a supervisor session), then one marked rule block `<!-- rule: agents-human-session-is-supervisor -->` ... `<!-- /rule -->` that holds D7: route every request that writes anything to a leader through `waggledance dispatch --project <id> --leader --request-id <corr>` with --task-file under .bee/tmp/, same project included; before each dispatch run `waggledance state <id>` and pick a tier: same work -> --follow-up-of <a run of the current leader>; same area but another feature -> a new leader with a `Running nearby:` line, then a steer note (--follow-up-of <its run> --steer); not related -> a new leader; answer a plain question with read-only reads (waggledance state, waggledance runs, bee status, file reads); at session start and after a clear, read `waggledance board` and trust only it; relay each ask to the human in the human's language and send the answer with `waggledance task <corr> reply|accept|allow|deny` (allow and deny take --req-id); report from the board; never edit source, claim cells, approve or run gates, merge, or release; the write guard refuses file writes outside .bee/tmp/; the owner opts a project out with config human_session_role = \"leader\". Say that the supervisor observer of bee herding is a different role. (b) packages/bee/AGENTS.block.md and packages/bee/AGENTS.windows.md: replace the `Leader or worker.` bullet with three roles — a worker (dispatched, or BEE_HERDING_WORKER=1) does its one brief and never reads .bee/LEADER.md or .bee/playbooks/; a supervisor session (its SessionStart preamble says so) reads .bee/playbooks/supervisor.md in full and never .bee/LEADER.md; every other session is a leader and reads .bee/LEADER.md in full, then the project's LEADER.md. Keep the block under the 3000-byte thin limit and free of rule markers. (c) packages/bee/LEADER.md § Playbooks: add `.bee/playbooks/supervisor.md` with read when: the SessionStart preamble names this a supervisor session. (d) Run `.bee/bin/bee dev regen`, then put .claude/skills back to HEAD (the beehive LEADER.md build note on regen in a worktree). Check that AGENTS.md, .bee/LEADER.md and .bee/playbooks/supervisor.md now carry the text. (e) Add the `agents-human-session-is-supervisor` row to `## AGENTS.md rule homes` in the doctrine-layer concept, home packages/bee/playbooks/supervisor.md, with a spoken line. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test rule_index_parity --test agents_block_render_parity --test pointer_integrity --test verb_doctrine_home && .bee/bin/bee knowledge index --check && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json",
    "must_haves": {
      "truths": [
        "AGENTS.md names three roles and sends a supervisor session to .bee/playbooks/supervisor.md",
        "the supervisor playbook carries the routing tiers, the board, the ask relay and the never-build rules",
        "the rule index carries agents-human-session-is-supervisor"
      ],
      "artifacts": [
        "packages/bee/playbooks/supervisor.md"
      ],
      "key_links": [],
      "prohibitions": [
        "No edit under packages/bee-rs/crates",
        "No edit to the waggledance repo"
      ],
      "why": "Every host reads AGENTS.md first; it must send a human-opened session to the supervisor doctrine and not the leader doctrine.",
      "out_of_scope": [
        "the waggledance skill template (waggledance W3)",
        "Rust code"
      ]
    }
  },
  {
    "id": "ssr-5",
    "feature": "supervisor-session-role",
    "title": "Test the session role resolver against its contract",
    "lane": "standard",
    "role": "test",
    "behavior_change": false,
    "deps": [
      "ssr-1"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_role.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md",
      "docs/history/supervisor-session-role/waggledance-contract.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for ssr-1. Read CONTEXT D2 and contract W2, then the code. Add the tests ssr-1 lacks: the board timeout path with a fake waggledance script that sleeps past 3 s (resolve must return leader within about 4 s); a fake script that exits non-zero; a fake script that prints a supervisor board with a project_id; the argv carries --cwd and, when PASEO_AGENT_ID is set, --agent-id. Reach the fake binary only through a seam the code already has (waggledance_binary_for_root's lookup or an injected binary path); if there is none, test the timed runner fn directly. Fix nothing in production code; report any contract break as a finding. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_role",
    "must_haves": {
      "truths": [
        "every D2 branch and the timeout have a green test"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No production code change"
      ],
      "why": "A resolver that hangs or picks supervisor on a failure breaks every session start.",
      "out_of_scope": [
        "production code changes"
      ]
    }
  },
  {
    "id": "ssr-6",
    "feature": "supervisor-session-role",
    "title": "Test the supervisor preamble, role stamp and prompt line",
    "lane": "standard",
    "role": "test",
    "behavior_change": false,
    "deps": [
      "ssr-2"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/session_preamble/supervisor.rs",
      "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
      "packages/bee-rs/crates/bee/src/hooks/prompt_context.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for ssr-2. Check CONTEXT D3-D5 against the code. Add the tests ssr-2 lacks: a clear-source and a compact-source SessionStart for a supervisor session both render the supervisor preamble; the preamble of a leader session is byte-identical to build_session_preamble_within's output; a heartbeat flips role from leader to supervisor and back. Fix nothing in production code; report breaks as findings. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- session_init session_preamble prompt_context",
    "must_haves": {
      "truths": [
        "D3, D4 and D5 each have a green test"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No production code change"
      ],
      "why": "A leader preamble that changes by one byte breaks the existing leader flow.",
      "out_of_scope": [
        "production code changes"
      ]
    }
  },
  {
    "id": "ssr-7",
    "feature": "supervisor-session-role",
    "title": "Test the supervisor write refusal",
    "lane": "standard",
    "role": "test",
    "behavior_change": false,
    "deps": [
      "ssr-3"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/hooks/write_guard/supervisor_session.rs",
      "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs"
    ],
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Independent tester for ssr-3. Check CONTEXT D8 against the code. Add end-to-end guard tests through run_native_with_roots with a temp repo that has .bee/onboarding.json and a .bee/sessions/<id>.json with role supervisor: a Write to src/x.rs is refused with exit 2 and the FIX text; a Write to .bee/tmp/x.md is allowed; a MultiEdit outside .bee/tmp/ is refused; the same payload with role leader is allowed; a Bash payload is never refused by this rule. Fix nothing in production code; report breaks as findings. Write no code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- write_guard",
    "must_haves": {
      "truths": [
        "D8 has green end-to-end guard tests"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No production code change"
      ],
      "why": "A guard that refuses a leader stops all work in the repo.",
      "out_of_scope": [
        "production code changes"
      ]
    }
  },
  {
    "id": "ssr-8",
    "feature": "supervisor-session-role",
    "title": "Check the supervisor doctrine against its contract",
    "lane": "standard",
    "role": "test",
    "behavior_change": false,
    "deps": [
      "ssr-4"
    ],
    "decisions": [
      "7a007e77-c251-48be-8f3f-44b86e012ab8"
    ],
    "files": [
      "packages/bee/playbooks/supervisor.md",
      "packages/bee/AGENTS.block.md",
      "AGENTS.md",
      ".bee/playbooks/supervisor.md"
    ],
    "regen_obligation_ack": "read-only checker cell; ssr-4 runs the regen",
    "read_first": [
      "docs/history/supervisor-session-role/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only. Check the playbook text against CONTEXT D1, D6 and D7 line by line; check AGENTS.md and .bee/playbooks/supervisor.md match their packages/bee sources; check each command the playbook names exists with the named flags (waggledance dispatch --help, waggledance task --help, waggledance state --help); `waggledance board` ships from waggledance later and is expected to be missing now. Run the verify. Report findings; edit nothing.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test rule_index_parity --test agents_block_render_parity --test pointer_integrity && .bee/bin/bee dev release-manifest --check",
    "must_haves": {
      "truths": [
        "the shipped doctrine says what D1, D6 and D7 say"
      ],
      "artifacts": [],
      "key_links": [],
      "prohibitions": [
        "No edits"
      ],
      "why": "Doctrine that drifts from the decision teaches every host the wrong role.",
      "out_of_scope": [
        "Rust code"
      ]
    }
  }
]
```
