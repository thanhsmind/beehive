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
| D2 | The step belongs to the account that runs the installer. The nearest existing parent of the config file and of the backend folder must belong to that account, and so must the project. When the project belongs to another account, the owner sets `BEEHIVE_CONFIG_DIR` and `--code-nav-dir`; then each program must be readable by other accounts, and the config is written only when the new file can keep the owner and the group that the file or its folder has. Else the step stops without a change and prints the exact JSON or the way to run it. | A `sudo` run must not write in the config of root or leave files of root in a home folder. The two paths can point to another account while `HOME` is correct. |
| D3 | The step does nothing in an agent session. The signs are those of `AGENT_ENV_VARS` in `verbs/team_profiles.rs`, and `BEE_DISPATCH_ID`. | An agent never installs a backend and never writes the global config. |
| D4 | The setup program, the lock files and the bee that checks (`$BEE_BIN`) come from the bee source and the checked program of this install, never from the target project. A program that is inside the project is not used, also after links are resolved. No step runs with the project as its working directory. When the bee source is inside the project, the step stops with a text. | A project file must not choose a program that runs. |
| D5 | Pins: the two git commits, the npm versions of the contract code-nav-v35, rust-analyzer release 2026-12-21 with one SHA-256 for each platform, gopls v0.25.0 with its module hash and the hash of each module in it. Each other Python package has a SHA-256 in a lock file, and each npm package has the integrity value of `package-lock.json`. npm runs no package script. The two git packages come from git at the full commit, so that `direct_url.json` proves them. | Integrity without trust in a mirror. |
| D6 | The folder is `${XDG_DATA_HOME:-$HOME/.local/share}/bee-nav`, or `--code-nav-dir`. The SWELSP venv, the npm packages of TypeScript, rust-analyzer, and gopls each have an own folder with a marker file of the maker. A folder is finished when it is built and its versions pass; this happens under the lock. An unfinished build has the marker `.unfinished`; the next run continues it, and takes a new name when it stops at the same part again. A finished folder is never changed. The program deletes no folder; `npm ci` can replace `node_modules` in an unfinished folder. | A build that stops cannot break the backend in use. |
| D7 | Reuse comes first, for each language. A key in the global config that passes the check keeps its value byte for byte. Only an absent key is added. A folder below D6 that passes the check is used before a build. | A backend with only TypeScript gets the other languages, and nothing is installed two times. |
| D8 | A key that the owner named, and that does not pass, stays as it is and the reason is printed. Only a program in a folder with the marker of the maker, or a path below the folder of D6 where nothing exists, can be replaced by the step. | The config of the user wins. |
| D9 | Before the config changes, the bee of this install asks the backend one real question for each new language in a scratch project with a scratch config. A language without a good answer gets no key, and the next run asks again and builds nothing. The check of versions also runs in the scratch project, with `BEE_NAV=off`, so that it stops no live backend. | A version check does not prove that the backend works. |
| D10 | The step writes only `code_nav.backend` in the global config, with an atomic replace, and keeps each other key, the file mode and a link. A file that is not a JSON object is not changed. The step never writes `code_nav.mode`. | Install and turn on are two decisions. |
| D11 | `--no-code-nav` (`-NoCodeNav`) skips the step. `--dry-run` says what the step would do and changes nothing. The plan is printed before the one question of the installer. | The owner knows about the download before it starts. |
| D12 | Linux and macOS have the step. On Windows, also in Git Bash, the text says that `bee nav` has no support there. | `bee nav` gives `platform` on Windows. |
| D13 | The languages are TypeScript and JavaScript, Python, Rust and Go, and only those that `bee nav capabilities` of this install names. Python uses the pyright 1.1.403 of the venv. Rust uses rust-analyzer, `cargo` and `rustc`. Go uses gopls and `go`. | The owner: "Tôi cần thêm python rust và golang". A key that bee does not read has no use. |
| D14 | The Rust and the Go toolchain belong to the user; the step never installs one. A toolchain that is absent stops only its language, and node counts as the toolchain of TypeScript, JavaScript and Python. The text names the language, the part that is absent and the retry. | One language must not stop another. |
| D15 | All downloads are in the install step. gopls is built with `GOTOOLCHAIN=auto` there, in scratch folders. The step leaves nothing that a question must download; the runtime of v3.5 keeps its own questions offline. | The contract of v3.5. |

## Languages

| Language | Files | Server | The user must have |
|---|---|---|---|
| TypeScript, JavaScript | `.ts` `.tsx` `.mts` `.cts` `.js` `.jsx` `.mjs` `.cjs` | typescript-language-server 5.1.3, typescript 5.9.3 | node 20 or newer with npm |
| Python | the files that the runtime names | pyright 1.1.403 | node 20 or newer |
| Rust | the files that the runtime names | rust-analyzer 2026-12-21 | cargo and rustc; `rust-src` for the standard library |
| Go | the files that the runtime names | gopls v0.25.0 | Go 1.21 or newer |

All need Python 3.12 to 3.14 and git for SWELSP itself. The leader of v3.5 owns the schema of the keys, agreed on 2026-12-26: `kind`, `python`, `node`, `typescript_language_server`, `tsserver`, `pyright`, `rust_analyzer`, `cargo`, `rustc`, `gopls`, `go`.

## Extension of 2026-12-26

The owner said: "Tôi cần thêm python rust và golang". The scope is the runtime (v3.5) and the install (this branch), in the same common release. This branch does not change `verbs/nav/`.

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
