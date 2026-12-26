# The installer sets up the SWELSP backend — Context

**Feature slug:** code-nav-installer
**Date:** 2026-12-26
**Shaping session:** complete
**Scope:** the two install scripts, one setup program, the lock files, the owner page
**Request:** waggledance corr bee-installer-swelsp-20261226, run-64464975ac9dc77c.
**Base:** wt/swelsp-navigation at 959a0a217 (run-9d6abeca496db6e2). The leader of v3.5 integrates this branch. The release is run-c7315ec3fa17abc1.

## Feature Boundary

An owner runs the standard install command. A new install and an upgrade then also set up the backend of `bee nav` for the account of that owner. No second script is necessary. The mode stays as it is, and its default is `off`. `bee`, `bee onboard`, a hook and an agent still never install or download a backend.

## Locked Decisions

| ID | Decision | Rationale |
|----|----------|-----------|
| D1 | `scripts/install.sh` runs the step after the check of the installed bee. A failure of the step never changes the exit code, and the text says how to try again. | Basic bee does not depend on code navigation. |
| D2 | The step belongs to the account that runs the installer. It stops without a change when `HOME` belongs to another account, or when the project belongs to another account and `BEEHIVE_CONFIG_DIR` is not set. With `BEEHIVE_CONFIG_DIR` set, the owner names the config of the other account; then each program must be readable by other accounts. | A `sudo` run must not write in the config of root or leave files of root in a home folder. |
| D3 | The step does nothing in an agent session. The signs are those of `AGENT_ENV_VARS` in `verbs/team_profiles.rs`, and `BEE_DISPATCH_ID`. | An agent never installs a backend and never writes the global config. |
| D4 | The setup program and the lock files come from the bee source that the installer uses, never from the target project. A program that is inside the project is not used, also after links are resolved. No step runs with the project as its working directory. | A project file must not choose a program that runs. |
| D5 | Pins: the two git commits and the two npm versions of the contract code-nav-v35. Each other Python package has a SHA-256 in a lock file, and each npm package has the integrity value of `package-lock.json`. npm runs no package script. The two git packages come from git at the full commit, so that `direct_url.json` proves them. | Integrity without trust in a mirror. |
| D6 | The folder is `${XDG_DATA_HOME:-$HOME/.local/share}/bee-nav`, or `--code-nav-dir`. Each build has its own folder with `venv` and `node`. An unfinished build has the marker `.unfinished`; the next run continues it. A finished folder is never changed. The program deletes no folder. | A build that stops cannot break the backend in use. |
| D7 | Reuse comes first. A backend in the global config that passes the check stays, and nothing is installed. If the config has none, a folder below D6 that passes the check is used. | No second install when the pins agree. |
| D8 | A backend that the owner named, and that does not pass, stays as it is and the reason is printed. Only a backend whose Python, language server and tsserver are all below the folder of D6 can be replaced by the step. | The config of the user wins. |
| D9 | Before the config changes, the installed bee asks the new backend one real question in a scratch project with a scratch config. Without a good answer the config does not change. | A version check does not prove that the backend works. |
| D10 | The step writes only `code_nav.backend` in the global config, with an atomic replace, and keeps each other key, the file mode and a link. A file that is not a JSON object is not changed. The step never writes `code_nav.mode`. | Install and turn on are two decisions. |
| D11 | `--no-code-nav` (`-NoCodeNav`) skips the step. `--dry-run` says what the step would do and changes nothing. The plan is printed before the one question of the installer. | The owner knows about the download before it starts. |
| D12 | Linux and macOS have the step. On Windows, also in Git Bash, the text says that `bee nav` has no support there. | `bee nav` gives `platform` on Windows. |

## Languages

`bee nav` reads TypeScript and JavaScript: `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`. The step installs the server of these only.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/onboarding/installer-entrypoints-and-source-staging.md | suspect | where the installer takes its source |
| docs/knowledge/areas/code-navigation/overview.md | unverified | the trust rule of the backend |

### Code

| Path | What it decides |
|------|-----------------|
| `scripts/install.sh` | the order of the install |
| `scripts/install.ps1` | the same for Windows |
| `packages/bee-rs/crates/bee/src/verbs/nav/config.rs` | the check of each path |
| `packages/bee-rs/crates/bee/src/verbs/nav/model.rs` | the pins |
| `packages/bee-rs/crates/bee/src/verbs/team_profiles.rs` | the signs of an agent session |
