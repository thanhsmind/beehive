# tp-4 — team profiles docs check

Checker for tp-3 (commit b31c47539) against tp-1 (commit 619c691e8).

## Method

- Source read: `packages/bee-rs/crates/bee/src/verbs/team_profiles.rs`, the
  `models_group.rs` and `mod.rs` hunks of 619c691e8, `team_profiles/only-agy.json`,
  `generated/registry_payload.json`, `config_layers.rs` (`Layer::ORDER`,
  `merge_layers`) and `state.rs` (`merge_config_overlay`).
- Binary: `packages/bee-rs/target/release/bee`, up to date with HEAD
  (`cargo build --release -p bee` rebuilt nothing).
- Scratch repo: `/tmp/tp4scratch/repo` (`git init` plus an empty `.bee/`).
  Owner runs used `env -u` on all eight D5 variables. Agent runs kept the
  session env, where `CLAUDECODE` is set.
- Limit: the bee config guard refused every command that set
  `BEEHIVE_CONFIG_DIR` to a scratch folder. It also refused a read of the user
  global `config.json`. So no `--global` apply ran live: those rows rest on
  source and unit tests and say so. Without the override, the scratch runs
  read the real user-global layer read-only. That layer explains row 22.

## Rows

| # | Statement | File:line | Evidence | Verdict |
|---|-----------|-----------|----------|---------|
| 1 | A profile is JSON under `src/team_profiles/<name>.json`, embedded with `include_str!`, listed in one const table | onboarding/team-profiles.md:24 | `team_profiles.rs:15-18` `PROFILES` const with `include_str!("../team_profiles/only-agy.json")` | PASS |
| 2 | Shape `{name, description, team{runtime{role:slot}}, herding{agents}}` | onboarding/team-profiles.md:24 | `TeamProfile::parse` `team_profiles.rs:48-81` requires exactly these keys; `only-agy.json` has them | PASS |
| 3 | A unit test checks parse, name equals table key, herding slots name defined agents, model check clean | onboarding/team-profiles.md:26 | `team_profile_shipped_profiles_pass_d1_checks` `team_profiles.rs:489-515` asserts all four | PASS |
| 4 | `only-agy` covers claude, codex, pi, agy; 21 roles each, 84 slots | onboarding/team-profiles.md:30 | live `bee team profiles`: `runtimes: claude, codex, pi, agy; roles: 84`; jq on `only-agy.json`: 21 per runtime | PASS |
| 5 | Four agy agents, `paseo` provider `antigravity`, `mode: "full-access"` | onboarding/team-profiles.md:30 | jq: every `herding.agents.*.paseo` is `{provider: antigravity, mode: full-access}` | PASS |
| 6 | Agent/model/role table (hydrogen 5, carbon 7, neon 4, neon-high 5), the same in every runtime | onboarding/team-profiles.md:32-37 | jq group-by-agent on each runtime of `only-agy.json` gives exactly these role lists; all four runtimes give one identical map | PASS |
| 7 | `bee team profiles [--json]` is read-only and open to agents | onboarding/team-profiles.md:41 | live with `CLAUDECODE` set: exit 0, lists profile; `run_profiles` writes nothing | PASS |
| 8 | It lists name, description, runtimes, role count, agent names | onboarding/team-profiles.md:41 | live `--json`: `name, description, runtimes, role_count, agents` plus `count` | PASS |
| 9 | `team.profiles` and `team.use` are declared in `registry_payload.json` | onboarding/team-profiles.md:41 | rg finds `{"name":"team.profiles",...}` and `{"name":"team.use",...}` | PASS |
| 10 | Without `--global` it writes the project's `.bee/team.json` | onboarding/team-profiles.md:45 | live owner run: `team use only-agy: applied to .bee/team.json.` exit 0; file holds `team` and `herding` | PASS |
| 11 | With `--global` it writes `config.json` in `BEEHIVE_CONFIG_DIR`, then `XDG_CONFIG_HOME/beehive`, then `~/.config/beehive` | onboarding/team-profiles.md:46 | source only: `run_use` `team_profiles.rs:356-363` joins `global_config_dir()` with `config.json`; live run refused by the config guard | PASS (source) |
| 12 | `--global` creates the folder when absent | onboarding/team-profiles.md:46 | source only: `create_dir_all(parent)` `team_profiles.rs:402-405`; live run refused by guard | PASS (source) |
| 13 | Replaces `team`, merges `herding.agents` (same name replaced, others kept), keeps other keys | onboarding/team-profiles.md:48 | live: prior `team.json` with `ship_visibility`, `herding.transport`, `custom-agent`, an old `agy-neon` → after apply `ship_visibility` and `transport` kept, `custom-agent` kept, `agy-neon` replaced by the profile entry, `team` = four profile runtimes | PASS |
| 14 | A second run changes nothing and says so | onboarding/team-profiles.md:48 | live: `team use only-agy: .bee/team.json already matches; nothing changed.`; `--json` gives `"changed": false` | PASS |
| 15 | An unknown profile refuses and names the legal list | onboarding/team-profiles.md:48 | live: `unknown team profile "nope". Legal profiles: only-agy.` exit 1, `.bee/` unchanged | PASS |
| 16 | A merged result that fails the config model check refuses and writes nothing | onboarding/team-profiles.md:48 | source: `model_refusal` `team_profiles.rs:232-246` refuses only on problems the apply *introduces* (it subtracts problems present before). A merged result that fails on an existing problem still writes. Not run live. | WRONG (minor: should say "a result that adds a config model problem") |
| 17 | Project apply names roles `.bee/config.local.json` sets to a different slot | onboarding/team-profiles.md:52 | live: local layer with 7 claude roles and `codex.code` → `warning: 8 role(s) shadowed by higher config layers: claude.code, claude.design, claude.docs, claude.plan, claude.read, and 3 more.` | PASS |
| 18 | Global apply inside a project names roles set by `.bee/config.json`, `.bee/team.json`, `.bee/config.local.json` | onboarding/team-profiles.md:53 | source only: `higher_layers_team` `team_profiles.rs:254-273` picks `Tracked | Team | Local` when global; live run refused by guard | PASS (source) |
| 19 | The answer gives count, first names, a FIX line naming `bee team use <profile>` in that project | onboarding/team-profiles.md:55 | live text above: count 8, first 5 names, `FIX: run \`bee team use only-agy\` in that project.`; JSON carries `shadowed`, `shadowed_count` | PASS |
| 20 | Refuses, writes nothing, exits non-zero when any of the eight env vars is set and non-empty | onboarding/team-profiles.md:57 | live with `CLAUDECODE` set: project and `--global` both exit 1, `.bee/` unchanged; `AGENT_ENV_VARS` `team_profiles.rs:20-29` lists exactly the eight; unit test `team_profile_d5_refuses_for_each_env_name_and_passes_with_none` covers each var and blank values | PASS |
| 21 | Refusal starts `refused, nothing changed.`, names governed key, FIX asks the owner to run the exact command | onboarding/team-profiles.md:57 | live: `bee team use: refused, nothing changed. A team profile changes resolved role models, a governed config key (detected CLAUDECODE). FIX: ask the owner to run \`bee team use only-agy --global\` in their own terminal.` The message body starts as stated; the CLI adds its usual `bee team use: ` prefix | PASS |
| 22 | `bee team show` counts profile `<runtime>.<role>` slots equal to the merged slot; JSON `profile: {name, matched, total, applied}` or `null` | onboarding/team-profiles.md:59 | source `best_match` `team_profiles.rs:165-197`; live JSON `{"name":"only-agy","matched":16,"total":84,"applied":false}` before apply. After a clean project apply with no local layer, live gives `69/84`, not 84/84: `merge_config_overlay` (`state.rs:134-152`) deep-merges slot objects, so a lower global slot such as `{model, description}` adds keys to the profile slot (merged `claude.read` = `{model: haiku, description, kind: herding, agent: agy-carbon}`) and equality fails. The statement is accurate for the code. The reader takeaway "apply then show says applied" does not hold when a lower layer has object slots. | PASS (finding below) |
| 23 | Text line `profile: only-agy (84/84 roles)` when applied, else `profile: none applied (closest only-agy, 12/84 roles)` | onboarding/team-profiles.md:59 | live: `profile: none applied (closest only-agy, 16/84 roles)` and later `69/84`; `profile_line` in `models_group.rs` formats both shapes; the 84/84 shape is covered by unit test `team_profile_best_match_reports_84_of_84_for_only_agy_applied`, not reached live (see row 22). With no match the line is `profile: none applied`, which the doc leaves out | PASS |
| 24 | `team.json` can be written by `bee team use <profile>` and global `config.json` by `--global`; owner-only; replaces `team`, merges `herding.agents`, keeps other keys | onboarding/host-project-artifacts.md:342 | rows 10, 11, 13, 20 | PASS |
| 25 | `only-agy` puts every role across all runtimes (`claude`, `codex`, `pi`, `agy`) on agy agents | hook-runtime/the-agy-belt.md:103 | live `bee team show` lists a fifth known runtime, `opencode`, which `only-agy` does not cover. The parenthetical names the four runtimes correctly. "all runtimes" overstates it. | WRONG (minor: "all four profile runtimes") |
| 26 | Owners apply it with `bee team use only-agy` or `--global` | hook-runtime/the-agy-belt.md:103 | rows 10, 11, 20 | PASS |
| 27 | Team profile verbs sit beside `team show` in `registry_payload.json` | rust-runtime/command-surface.md:180 | rg: `team.show`, `team.profiles`, `team.use` entries all present | PASS |
| 28 | `team show` reports which shipped profile matches | rust-runtime/command-surface.md:181-182 | row 22 | PASS |
| 29 | `team profiles` read-only and open to agents; `team use` owner-only, writes `.bee/team.json` or user-global `config.json` | rust-runtime/command-surface.md:183-186 | rows 7, 10, 11, 20 | PASS |
| 30 | Index entries: onboarding index line, areas count 11→12, root count 147→148 | onboarding/index.md:24, areas/index.md, knowledge/index.md | `.bee/bin/bee knowledge check` (cell verify) | see verify |

## Findings

1. Row 16 (WRONG, minor): the model-check refusal fires only on a problem the apply
   introduces. The doc says any failing merged result refuses.
2. Row 25 (WRONG, minor): the agy-belt says "all runtimes", but bee knows `opencode`
   too and the profile does not cover it.
3. Row 22 (code behavior, docs accurate): `bee team show` can never report
   `applied` after a project apply when a lower layer (the user-global config)
   holds object slots for the same roles. The deep merge adds keys to the
   profile slot. The shadow report says nothing about lower layers, so the
   owner sees `shadowed: []` and still gets `none applied (closest only-agy,
   69/84 roles)`. Seen live in this run with the real user-global layer.
4. Row 19 (code behavior): on a project apply, the shadow FIX line says to run
   `bee team use only-agy` in that project. That is the command just run, and
   it does not clear a `.bee/config.local.json` override.
5. Proof command (clippy -D warnings): two `collapsible_if` errors in the tp-1 code,
   `verbs/team_profiles.rs:154` and `:217`. The brief's proof chain stops there.
   `cargo test --release --no-fail-fast`, run on its own: 6404 passed, 0 failed,
   with the six `team_profile_*` unit tests among them.

## Verify

- `.bee/bin/bee knowledge check`: `332 concept(s) in 353 file(s), 0 OKF error(s), 0 profile error(s), 612 profile warning(s) — OK`.
