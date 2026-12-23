# beehive leader rules

Project-owned rules for leader sessions in this repo. Read after
`.bee/LEADER.md`. Dispatched workers never read this file.

## Release

When the user asks for a release, run `scripts/release.sh <VERSION>`.
That is the whole release: it bumps both plugin manifests, runs
`bee dev regen`, runs the declared test suite BEFORE anything is
tagged, runs the live smoke of the built binary
(`bash .bee/verify/verify-app/control-bee smoke`) between the suite and
the tag, makes the release commit, then tags, pushes, waits for
release-binaries and verifies the published assets. Never walk those
steps by hand — the script exists because a hand-walked checklist is a
step that gets skipped.

Flags: `--no-test --confirm` skips the suite behind a confirmed release
checklist (interactive `--no-test` requires `--confirm`; own the
risk), and `-m <subject>` overrides the default `Release <VERSION>`
commit subject. Re-running at a version that is already committed is
idempotent — it picks the release back up, so a run that died waiting
on CI just gets run again.

The release is done ONLY when the script prints its final `OK` line —
tag pushed, release-binaries CI green, GitHub release carrying the
binaries. A release commit without that OK is NOT a release; never
report a release as done without it.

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

- **Scoped cargo test target**: a scoped bee cell `verify` names the bin target (`cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- <filter>` or `--test <file>`); `--lib` runs the fleet lib and 0 bee tests (vacuous green).
- **Release suite vs cargo workers**: never run cargo cell workers while `scripts/release.sh` runs its suite (the load flakes `front_door` and `installer_contracts`).
- **`.bee/bin/bee` of main holds only a published release**: download the release asset, compare its sha256 with the `SHA256SUMS` of that release, and rename it into place; never copy from the shared `$CARGO_TARGET_DIR`, and keep a build that is not released out of main.
- **Private `CARGO_TARGET_DIR` for `bee test` and `release.sh`**: run `bee test` and `scripts/release.sh` with a private `CARGO_TARGET_DIR` (e.g. `~/.cache/cargo-target-vct`) so concurrent worktree builds in the shared target do not swap test binaries.
- **Shared `CARGO_TARGET_DIR` stale cache & dirty `timings.jsonl`**: `PI_GUARD_FILES` compile error (`error[E0080]: index.ts not found`) is a stale build-script cache (`cargo clean --release -p bee --manifest-path packages/bee-rs/Cargo.toml`); `bee test` rewrites tracked `packages/bee-rs/crates/bee/.bee/logs/timings.jsonl` — discard it before merging.
- **`registry_payload.json` / `.bee/onboarding.json` / `prompt.rs` merges**: `registry_payload.json` conflicts merge per command with three-way JSON merge; take main for `.bee/onboarding.json` and the release manifest, then `bee dev regen`; prompt template changes need `every_template_carries_the_original_request_block_and_matches_disk` and `supported_vars_for` in `prompt.rs`.
- **Post-merge `install.sh` & `skillstation alias`**: commit `install.sh --skillstation` rollout with path-scoped `git commit -m … -- .claude/skills <files>`; run `scripts/install.sh` with `bash`; run `bee skillstation alias` from main (worktree guard refuses `alias`).
- **Running `scripts/release.sh` & hub republish**: plain `bash scripts/release.sh` refuses without `BEE_DISPATCH_ID`; hub republish uses `skillstation skill commit <rendered dir> --yes --json` + `bee skillstation alias <id>`; parallel skill trigger eval (`claude -p`) cannot start from a worktree session.
- **`bee dev regen` in a worktree**: re-renders hub-served skills into `.claude/skills`; restore that tree (`git restore` + `git clean -fd .claude/skills`) before each commit, and never `onboard --apply` in main for it. While main has unreleased layout changes, run it as `cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`.
- **Authoring skillstation hub skills from beehive**: write `SKILL.md`, `skill.yaml`, and references under `.bee/tmp/<id>/`, preview/apply with `skillstation skill commit /abs/path/.bee/tmp/<id> --json` (`--yes` after approval), then `skillstation skill activate <id> --json`; skip `skillstation skill create` in `~`.
