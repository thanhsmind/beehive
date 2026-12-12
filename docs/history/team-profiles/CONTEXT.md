# team-profiles — CONTEXT

Owner ask (2026-11-25, Vietnamese): "Nên thêm bộ config agy team này vào và
có thể config global". PBI p-3b770721. Brief: `docs/briefs/p-3b770721.md`.
Seed data: `.bee/team-only-agy.json` in the main checkout; the owner chose
the neon models over argon.

## Locked decisions

- D1. A team profile is data shipped inside the binary. One JSON file per
  profile under `packages/bee-rs/crates/bee/src/team_profiles/<name>.json`,
  embedded with `include_str!` and listed in one const table. The file shape
  is `{"name", "description", "team": {<runtime>: {<role>: <slot>}},
  "herding": {"agents": {<agent>: <entry>}}}`. The first profile is
  `only-agy`: its `team` and `herding.agents` are the seed file, value for
  value. A unit test checks every shipped profile: it parses, its `name`
  equals its table key, every herding slot names an agent the profile's own
  `herding.agents` defines, and the config model check finds no problem in
  it.
- D2. `bee team profiles [--json]` is read-only and open to agents. It lists
  each profile with its name, description, runtimes, role count and agent
  names.
- D3. `bee team use <profile> [--global] [--json]` applies a profile.
  Without `--global` the target is the project's `.bee/team.json` (the team
  layer). With `--global` the target is `config.json` in the user-global
  config folder that the config layers read (`BEEHIVE_CONFIG_DIR`, then
  `XDG_CONFIG_HOME/beehive`, then `~/.config/beehive`). The write replaces
  the target's `team` key with the profile's `team`, puts each profile agent
  into `herding.agents` (an agent with the same name is replaced, other
  agents stay), and keeps every other key of the target file. The folder is
  made when it is absent. A second run with the same profile changes
  nothing and says so. An unknown profile refuses and names the legal list.
  A result that the config model check finds invalid refuses and writes
  nothing.
- D4. The verb names every role a higher layer shadows. Project apply:
  roles that `.bee/config.local.json` sets to a different slot. Global
  apply run inside a bee project: roles that the project's
  `.bee/config.json`, `.bee/team.json` or `.bee/config.local.json` set to a
  different slot. The answer gives the count, the first names and a FIX
  line that names `bee team use <profile>` in that project.
- D5. Only the owner applies a profile. `bee team use` refuses, writes
  nothing and exits non-zero when it runs inside an agent: any of
  `CLAUDECODE`, `CLAUDE_CODE_SESSION_ID`, `BEE_SESSION_ID`,
  `PI_SESSION_ID`, `ANTIGRAVITY_CONVERSATION_ID`, `CODEX_THREAD_ID`,
  `BEE_HERDING_WORKER` or `PASEO_AGENT_ID` is set and non-empty. The
  refusal starts `refused, nothing changed.`, says a team profile changes
  resolved role models, a governed config key, and has a FIX line that asks
  the owner to run the exact command in their own terminal. This is the
  same boundary as the governed-key guard of `bee config set`: it stops an
  agent that follows the rules, and the write guard still stops a hand
  edit of the files.
- D6. `bee team show` reflects the applied profile by comparison, with no
  new stored key. For each shipped profile it counts the profile's
  `<runtime>.<role>` slots that equal the merged config's slot. The JSON
  result gets `profile: {name, matched, total, applied}` for the profile
  with the most matches, or `null` when no slot matches; `applied` is true
  when `matched == total`. The text output gets one line:
  `profile: only-agy (84/84 roles)` when applied, otherwise
  `profile: none applied (closest only-agy, 12/84 roles)`.
- D7. Both verbs are declared in `generated/registry_payload.json`
  (`team.profiles`, `team.use`). Docs: a rust-runtime or onboarding concept
  for team profiles, the onboarding host-project-artifacts concept and the
  agy-belt concept name `only-agy` and the two verbs, citing team-profiles
  D1-D7.

## Out of scope

- A profile authored by the owner on disk (only shipped profiles).
- A change to the config layer order or to `bee config set`.
- The seed file `.bee/team-only-agy.json` in main: it stays as it is.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/rust-runtime/command-surface.md | suspect | where verbs are declared |
| docs/knowledge/areas/onboarding/host-project-artifacts.md | suspect | team.json is a host artifact |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/config_layers.rs` | layer order, global folder, team-layer keys |
| `packages/bee-rs/crates/bee/src/verbs/config.rs` | governed refusal, model check, split-team write |
| `packages/bee-rs/crates/bee/src/verbs/models_group.rs` | `bee team show` |
| `packages/bee-rs/crates/bee/src/session_identity.rs` | agent session env names |
