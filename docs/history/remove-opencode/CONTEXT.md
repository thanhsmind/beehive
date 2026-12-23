# Remove OpenCode — Context

**Feature slug:** remove-opencode
**Date:** 2026-12-23
**Shaping session:** complete (owner request sup-20261223-08ce; the owner chose option A for D4 on 2026-12-23)
**Scope:** High-risk (removes a public runtime option, changes the upgrade of each host project, changes CI)
**Domain types:** RUN

## Feature Boundary

bee stops its support for OpenCode. The code, the runtime option, the plugin, the render, the CI jobs and the live docs go away. Claude, Codex, Pi and agy keep the same behavior. A project with a `team.opencode` key or an `.opencode/` folder upgrades with no error.

## Facts checked on 2026-12-23 (main 0fb036aa8)

- `.opencode/` holds 391 tracked files: 385 in the skill tree (sidecar and version stamp included), 5 agent files and 1 plugin.
- `scripts/` does not name OpenCode. The installers get it only through `bee onboard`.
- `skills/` and `packages/bee/` hold no `bee:only opencode` block. No commit ever added one.
- The waggledance and skillstation binaries hold no OpenCode path.
- 17 tests in `opencode_plugin_contracts.rs` are parked by decision 8c2fe638. The parity test is one of them. It also covers Claude, Codex and Pi, so its parked state hides those runtimes too.
- The plugin has 5 different contents in 214 release tags. Each agent file, without its `model:` line, has 1 to 4.
- 14 other projects on this machine have an `.opencode/` folder with the three bee subfolders.

## CI baseline (run 51340085426 and 51340085422, main, 2026-12-23)

| Job | Duration |
|-----|----------|
| verify (@opencode/cli@2.2.5) | 7 min 28 s |
| verify (opencode-ai@1.18.16) | 6 min 44 s |
| verify-windows | 15 min 46 s, with 28 s for the OpenCode install |

## Locked Decisions

| ID | Decision | Store id |
|----|----------|----------|
| D1 | bee does not support OpenCode. The product code, the runtime option, the plugin, the render, the tests of OpenCode only and the live docs are removed. This replaces 8c2fe638. | d47382b2 |
| D2 | A test that also proves a rule for another runtime stays and runs. The parity test moves to a file with no OpenCode name, without the parked mark, and covers Claude, Codex and Pi. | 81d0fa3f |
| D3 | A `team.opencode` or `models.opencode` key stays in the project config. bee does not edit it, does not seed it and does not fail on it. | 491b9599 |
| D4 | An upgrade removes a bee file in `.opencode/` only when two facts hold: bee proves the file unchanged, and the `HEAD` commit of the project holds the same bytes. Each other file stays, and bee names it with the reason. bee follows no link. | e97b5471 |
| D5 | CI has one verify job with no OpenCode install. The unattended red-chain issue filer stays in that job. | 87bf385a |
| D6 | The guard that stops a worker from the start of another agent CLI keeps the word `opencode`. It is a safety rule, not support. | 2a7cf304 |
| D7 | History stays: `docs/history`, cells, lanes, decisions and release notes. | 3912d766 |

## Proof sources for D4

- Git: each file on disk has the same raw bytes as its blob in `HEAD`, and the unit holds no other file. An untracked, ignored, only staged or changed file stays. A project with no git, no commit or a failed git call keeps all files. A checkout that git gives other line ends keeps its files.
- Proof of no edit: it reads the `HEAD` content of the whole unit, so a unit that a failed run removed in part is still proven.
- Skill: its row in `.opencode/skills/.bee-render.json`, or the engine tag of the installed version.
- Verify skill: its hashes in `managed.verify_skills` of `.bee/onboarding.json`.
- Plugin and agent file: a fixed list of the released checksums. For an agent file the `model:` line does not count, because the config sets it.
- A skill is one unit: when one of its files fails a check, the whole skill folder stays.
- A unit that a live skill root links to stays.
- The sidecar and the version stamp go last, with the same git check, and only when no bee skill stays.
- Apply makes each check again directly before the first delete of a unit. bee deletes file by file, and a folder only when it is empty.
- A second upgrade changes nothing.
- The output tells the end of support, the removal and the lost guards of OpenCode sessions, before the question of the installer.

## Overlap with deep-verify-stage

Both features edit `onboard/templates.rs`, `verbs/worktree/tests.rs`, `router.rs`, `registry_payload.json`, `docs/config-reference.md`, the release manifest and `docs/knowledge`. The merge order goes through the supervisor.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/onboarding/release-identity-and-version-parity.md | suspect | R31 to R33 state how an upgrade keeps edited files. |
| docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md | suspect | States the belts and the parity test. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/onboard/agents.rs` | Renders the agent files of both runtimes. |
| `packages/bee-rs/crates/bee/src/onboard/unmarked.rs` | Proves that a skill is unchanged. |
| `packages/bee-rs/crates/bee/src/onboard/plan.rs` | Plans the plugin, the agent files and the skills. |
| `packages/bee-rs/crates/bee/src/verbs/status_full/store.rs` | Seeds the OpenCode models and checks agent files. |
| `packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs` | Holds the OpenCode fixtures and the shared parity test. |
| `.github/workflows/ci.yml` | Runs the verify chain two times, one for each OpenCode version. |
