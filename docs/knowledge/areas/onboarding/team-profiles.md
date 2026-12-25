---
type: bee.area
title: Onboarding — shipped team profiles and bee team use
description: "What a shipped team profile is, the only-agy profile and its role-to-agent map, bee team profiles, bee team use with and without --global, the shadow report, the owner-only refusal, and how bee team show names the applied profile."
timestamp: 2026-11-25
bee:
  id: onboarding-team-profiles
  lifecycle: active
  areas: [onboarding]
  required_context: [areas/onboarding/overview.md]
  decisions: ["team-profiles D1-D7 (shipped team profiles, only-agy, bee team profiles, bee team use [--global], shadow report, owner-only refusal, bee team show profile match; docs/history/team-profiles/CONTEXT.md, d2b7654d-7738-473e-989b-e89f81f4137e)", harness-v32 D16 (an upgrade renews a role description that bee shipped before)]
  sources: [docs/history/team-profiles/CONTEXT.md, docs/history/team-profiles/plan.md]
  authoritative_for: "onboarding: shipped team profiles, bee team profiles, and bee team use"
  anchors: [packages/bee-rs/crates/bee/src/config_layers.rs, packages/bee-rs/crates/bee/src/verbs/models_group.rs, packages/bee-rs/crates/bee/src/verbs/mod.rs, packages/bee-rs/crates/bee/src/generated/registry_payload.json, packages/bee-rs/crates/bee/src/session_identity.rs, packages/bee-rs/crates/bee/src/onboard/templates.rs, packages/bee-rs/crates/bee/src/onboard/plan.rs, packages/bee-rs/crates/bee/src/onboard/apply.rs]
  verified_at: 2026-11-25
---

# Onboarding — Shipped Team Profiles and `bee team use`

Read when: listing or applying a shipped team profile (`bee team profiles`, `bee team use`), checking which file `--global` writes, diagnosing a shadowed role or owner-only refusal, reading the `profile:` line in `bee team show`, changing a default role description, or finding that `bee team show` still gives an old description such as "author or repair tests, red-first" after an upgrade.

## What a Team Profile Is

A team profile is static JSON data shipped inside the `bee` binary (team-profiles D1). Each profile lives as a JSON file under `packages/bee-rs/crates/bee/src/team_profiles/<name>.json`, embedded with `include_str!` and listed in one const table. Its shape is `{"name", "description", "team": {<runtime>: {<role>: <slot>}}, "herding": {"agents": {<agent>: <entry>}}}`. Owner-authored profiles on disk are out of scope.

Every shipped profile must hold these rules (D1). The unit test of them was removed on 2026-12-25, so check them by hand: it parses cleanly, its `name` matches its table key, every herding slot names an agent defined in its own `herding.agents`, and the config model check finds no problem in it.

## The `only-agy` Profile

`only-agy` is the first shipped profile (D1). It routes every role across all four runtimes (`claude`, `codex`, `pi`, `agy` — 21 roles per runtime, 84 slots total) to four `agy` herding agents (`paseo` provider `antigravity`, `mode: "full-access"`):

| Agent | Model | Roles (identical across `claude`, `codex`, `pi`, `agy`) |
|---|---|---|
| `agy-hydrogen` | `gemini-4-hydrogen-medium` | `code`, `docs`, `generation`, `lane-3`, `writer` (5) |
| `agy-carbon` | `gemini-4-carbon-medium` | `read`, `deploy`, `extraction`, `supervisor`, `lane-2`, `hat-value`, `hat-alternatives` (7) |
| `agy-neon` | `gemini-4-neon-medium` | `test`, `hat-facts-gaps`, `hat-user-impact`, `design` (4) |
| `agy-neon-high` | `gemini-4-neon-high` | `plan`, `review`, `advisor`, `lane-1`, `hat-risks` (5) |

## Behaviors & Operations

**List shipped profiles (`bee team profiles [--json]`).** Read-only and open to agents (D2). Lists each shipped profile with its name, description, runtimes, role count, and agent names. Both `team.profiles` and `team.use` are declared in `packages/bee-rs/crates/bee/src/generated/registry_payload.json` (D7).

**Apply a profile (`bee team use <profile> [--global] [--json]`).** Applies a shipped profile to either the project or user-global config (D3):

- **Without `--global`:** writes the project's `.bee/team.json` (the team layer).
- **With `--global`:** writes `config.json` in the user-global config folder (`BEEHIVE_CONFIG_DIR`, then `XDG_CONFIG_HOME/beehive`, then `~/.config/beehive`), creating the folder if absent.

The write replaces the target's `team` key with the profile's `team`, puts each profile agent into `herding.agents` (replacing any agent with the same name while keeping other agents), and preserves every other key in the target file. A second run with the same profile changes nothing and reports that nothing changed. An unknown profile refuses and names the legal profile list. If the apply newly introduces a config model problem, `bee team use` refuses and writes nothing (D3).

**Shadow report.** `bee team use` names every role that a higher config layer shadows (D4):

- **Project apply:** roles that the machine-local `config.local.json` in `.bee` sets to a different slot.
- **Global apply inside a bee project:** roles that `.bee/config.json`, `.bee/team.json`, or the machine-local `config.local.json` in `.bee` sets to a different slot.

The answer reports the shadowed count, the first shadowed role names, and a `FIX` line naming `bee team use <profile>` in that project (D4).

**Owner-only refusal.** Only the owner may apply a profile (D5). `bee team use` refuses, writes nothing, and exits non-zero whenever any agent session environment variable is set and non-empty: `CLAUDECODE`, `CLAUDE_CODE_SESSION_ID`, `BEE_SESSION_ID`, `PI_SESSION_ID`, `ANTIGRAVITY_CONVERSATION_ID`, `CODEX_THREAD_ID`, `BEE_HERDING_WORKER`, or `PASEO_AGENT_ID`. The refusal starts with `refused, nothing changed.`, explains that a team profile changes resolved role models (a governed config key), and ends with a `FIX` line asking the owner to run the exact command in their own terminal. This enforces the same boundary as `bee config set`'s governed-key guard, while the write guard continues to block hand edits to those files (D5).

**Profile detection in `bee team show`.** `bee team show` identifies the applied profile by comparison without storing any extra key (D6). For each shipped profile, it counts how many `<runtime>.<role>` slots match the merged config: a role counts as matched when every key the profile slot sets holds the same value in the merged slot. In JSON output, it adds `profile: {name, matched, total, applied}` for the profile with the most matches (or `null` when no slot matches), with `applied` set to `true` when `matched == total`. In text output, it adds one line: `profile: only-agy (84/84 roles)` when applied, or `profile: none applied (closest only-agy, 12/84 roles)` otherwise (D6).

## An Upgrade Renews a Shipped Role Description

A project keeps the role descriptions that its first install wrote, and the leader picks a role by that text. So a new default did not reach an onboarded project: after an upgrade `bee team show` still said that the role `test` authors tests red-first (harness-v32 D16). Onboarding replaces a description only when the role and the whole text are both equal to a default that bee shipped before. A text that differs in one letter, or a shipped text on a role that a person named, is the person's and stays. Rejected: writing the current text over each known role, which erases what a person wrote.

Unlike the Pi table and the design role, this step is not offered only once. The equal text is the whole guard, so an old default that a person puts back by hand is replaced again.

It edits only the table that onboarding edits: `.bee/team.json`, or `.bee/config.json` when the project never split it. The user-global config is not touched, so a table that `bee team use --global` wrote there keeps its old texts.

When you change a default description, add the old text to the list of retired descriptions in `packages/bee-rs/crates/bee/src/onboard/templates.rs`; without it, onboarded projects keep the old text.
