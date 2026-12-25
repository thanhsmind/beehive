# beehive leader rules

Project-owned rules for leader sessions in this repo. Read after
`.bee/LEADER.md`. Dispatched workers never read this file.

## Release

When the user asks for a release, run `scripts/release.sh <VERSION>`.
That is the whole release: it bumps both plugin manifests, runs
`bee dev regen`, runs the tests of the code changed since the last `v*` tag
(`bee test --affected`) and the live smoke of the built binary
(`bash .bee/verify/verify-app/control-bee smoke`) BEFORE anything is tagged,
makes the release commit, then pushes main, tags, waits for
release-binaries and verifies the published assets. Never walk those
steps by hand — the script exists because a hand-walked checklist is a
step that gets skipped.

Flags: `--no-test --confirm` skips the tests and the smoke behind a confirmed
release checklist (interactive `--no-test` requires `--confirm`; own the
risk), and `-m <subject>` overrides the default `Release <VERSION>`
commit subject. Re-running at a version that is already committed is
idempotent — it picks the release back up, so a run that died waiting
on a build just gets run again.

The release does not wait for CI or Windows, and not for the macOS files.
GitHub CI and Windows still run the full `commands.test` on the release commit.
The release is published when the Linux and Windows files are there, and the
same workflow adds each macOS file by itself. While a macOS file is missing,
the installer on a Mac says so and builds from source, or stops with the
choices when cargo is missing; it never installs a wrong file. An upgrade of
all projects does not wait for green CI.

The release is done ONLY when the script prints its final `OK` line: the tag
is pushed, and the GitHub release is public with the Linux and Windows files
and `SHA256SUMS`. The line also gives the state of each CI workflow. Only
`green` is a pass; `not finished` and `unknown` are not. A macOS file shows
`there` or `not there yet`, never passed. A release commit without that OK is
NOT a release; never report a release as done without it.

A red CI, Windows or Release binaries run of a release tag or of a nightly run
files a `verify-red` bug by itself, with the version, the workflow and the
failed tests. One set of failures has one open bug. A red run never pulls a
release back.

When a Linux or Windows build or the upload fails, the older release stays
Latest and the script ends red with the command `gh run rerun <id> --failed`.
Run it, then run the release script again with the same version. The tag
stays, because a tag never moves; a fault in the code needs a new version. A
failed macOS build files a bug and holds back nothing.

No deep check runs before a release. The release runs `bee deep-verify check`,
which warns about risky code with no deep run, and the next `bee-deep-verify`
run takes that code first.

## Report back to waggledance

Every task that arrives from waggledance (a `t-<hex>` correlation id) closes with a completion report in the `--kind result` mail body.
Read `docs/handbook/waggledance-completion-report.md` before composing it.

## ASD-STE100 Simplified Technical English

Write every written artifact in ASD-STE100 Simplified Technical English: docs, knowledge concepts, plans, cell text and code-adjacent prose. A chat reply uses the language the owner writes in (rule agents-reply-in-owner-language).

Key rules:
- **Use approved words only.** The standard gives a word list. Each word has one meaning.
- **Use one word for one idea.** Do not use two words for the same thing.
- **Write short sentences.** Use 20 words or less for instructions.
- **Use active voice.** Write "Turn the switch", not "The switch must be turned".
- **Write short paragraphs.** Keep one topic in each paragraph.
- If a specific technical term is not in standard STE, define it clearly as a Technical Name or Technical Verb before using it.

## Build notes

- **Scoped cargo test target**: the unit tests and the ordinary integration tests were removed on 2026-12-25 (decision 3c8f8828). A scoped bee cell `verify` names one test file (`bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test <file>`) or one core case (`bash .bee/verify/core/run-core --build --only <id> --out <dir>`). Do not use `--bin bee -- <filter>`: it runs zero tests and looks green for each filter that does not match `devtools::comment_baseline`. `--lib` runs no test.
- **Release suite vs cargo workers**: never run cargo cell workers while `scripts/release.sh` runs its tests. Load made release tests flaky before, and nobody has measured the core journeys under load.
- **`.bee/bin/bee` of main holds only a published release**: download the release asset, compare its sha256 with the `SHA256SUMS` of that release, and rename it into place; never copy from the shared `$CARGO_TARGET_DIR`, and keep a build that is not released out of main.
- **Run cargo through `scripts/own-profile.sh`**: all checkouts share one `CARGO_TARGET_DIR`, so a plain `cargo test` can run the program of another checkout and pass. `bash scripts/own-profile.sh cargo <verb> …` gives each checkout its own build profile, and `--dir` prints the folder of its program. `commands.test`, the live smoke and `scripts/release.sh` use it. Never set or change `CARGO_TARGET_DIR`: the machine policy forbids it.
- **Shared `CARGO_TARGET_DIR` stale cache & dirty `timings.jsonl`**: `PI_GUARD_FILES` compile error (`error[E0080]: index.ts not found`) is a stale build-script cache (`cargo clean --release -p bee --manifest-path packages/bee-rs/Cargo.toml`); `bee test` rewrites tracked `packages/bee-rs/crates/bee/.bee/logs/timings.jsonl` — discard it before merging.
- **`registry_payload.json` / `.bee/onboarding.json` / `prompt.rs` merges**: `registry_payload.json` conflicts merge per command with three-way JSON merge; take main for `.bee/onboarding.json` and the release manifest, then `bee dev regen`; after a prompt template change, check by hand that each template carries the original request block, is equal to its disk copy, and uses only the names of `supported_vars_for` in `prompt.rs`. No automatic check does this since 2026-12-25.
- **Post-merge `install.sh` & `skillstation alias`**: commit `install.sh --skillstation` rollout with path-scoped `git commit -m … -- .claude/skills <files>`; run `scripts/install.sh` with `bash`; run `bee skillstation alias` from main (worktree guard refuses `alias`).
- **Running `scripts/release.sh` & hub republish**: plain `bash scripts/release.sh` refuses without `BEE_DISPATCH_ID`; hub republish uses `skillstation skill commit <rendered dir> --yes --json` + `bee skillstation alias <id>`; parallel skill trigger eval (`claude -p`) cannot start from a worktree session.
- **`bee dev regen` in a worktree**: re-renders hub-served skills into `.claude/skills`; restore that tree (`git restore` + `git clean -fd .claude/skills`) before each commit, and never `onboard --apply` in main for it. While main has unreleased layout changes, run it as `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`.
- **Authoring skillstation hub skills from beehive**: write `SKILL.md`, `skill.yaml`, and references under `.bee/tmp/<id>/`, preview/apply with `skillstation skill commit /abs/path/.bee/tmp/<id> --json` (`--yes` after approval), then `skillstation skill activate <id> --json`; skip `skillstation skill create` in `~`.
