# beehive leader rules

Project-owned rules for leader sessions in this repo. Read after
`.bee/LEADER.md`. Dispatched workers never read this file.

## Release

When the user asks for a release, run `scripts/release.sh <VERSION>`.
Never walk its steps by hand.

Flags: `--no-test --confirm` skips the tests and the smoke behind a confirmed
release checklist (interactive `--no-test` requires `--confirm`; own the
risk), and `-m <subject>` overrides the default `Release <VERSION>`
commit subject. `--wait-ci` makes the tag only after CI and Windows are green on
the release commit. Re-running at a version that is already committed is
idempotent — it picks the release back up, so a run that died waiting
on a build just gets run again.

An upgrade of all projects does not wait for green CI.

The release is done ONLY when the script prints its final `OK` line. Only
`green` is a pass; `not finished` and `unknown` are not. A release commit
without that OK is NOT a release; never report a release as done without it.

When a Linux or Windows build or the upload fails, run
`gh run rerun <id> --failed`, then run the release script again with the same
version. The tag stays, because a tag never moves; a fault in the code needs a
new version.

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

- **Cargo commands**: run cargo as `bash scripts/own-profile.sh cargo <verb> …`; `--dir` prints the folder of the program of this checkout. A scoped bee cell `verify` names one test file (`bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test <file>`) or one core case (`bash .bee/verify/core/run-core --build --only <id> --out <dir>`). `--lib` runs no test. Never set `CARGO_TARGET_DIR` or change it.
- **Release suite vs cargo workers**: never run cargo cell workers while `scripts/release.sh` runs its tests. Load made release tests flaky before, and nobody has measured the core journeys under load.
- **`.bee/bin/bee` of main holds only a published release**: download the release asset, compare its sha256 with the `SHA256SUMS` of that release, and rename it into place; never copy from the shared `$CARGO_TARGET_DIR`, and keep a build that is not released out of main.
- **Shared `CARGO_TARGET_DIR` stale cache & dirty `timings.jsonl`**: `PI_GUARD_FILES` compile error (`error[E0080]: index.ts not found`) is a stale build-script cache (`cargo clean --release -p bee --manifest-path packages/bee-rs/Cargo.toml`); `bee test` rewrites tracked `packages/bee-rs/crates/bee/.bee/logs/timings.jsonl` — discard it before merging.
- **`registry_payload.json` / `.bee/onboarding.json` / `prompt.rs` merges**: `registry_payload.json` conflicts merge per command with three-way JSON merge; take main for `.bee/onboarding.json` and the release manifest, then `bee dev regen`; after a prompt template change, check by hand that each template carries the original request block, is equal to its disk copy, and uses only the names of `supported_vars_for` in `prompt.rs`. No automatic check does this since 2026-12-25.
- **Post-merge `install.sh` & `skillstation alias`**: commit `install.sh --skillstation` rollout with path-scoped `git commit -m … -- .claude/skills <files>`; run `scripts/install.sh` with `bash`; run `bee skillstation alias` from main (worktree guard refuses `alias`).
- **Running `scripts/release.sh` & hub republish**: plain `bash scripts/release.sh` refuses without `BEE_DISPATCH_ID`; hub republish uses `skillstation skill commit <rendered dir> --yes --json` + `bee skillstation alias <id>`; parallel skill trigger eval (`claude -p`) cannot start from a worktree session.
- **`bee dev regen` in a worktree**: re-renders hub-served skills into `.claude/skills`; restore that tree (`git restore` + `git clean -fd .claude/skills`) before each commit, and never `onboard --apply` in main for it. While main has unreleased layout changes, run it as `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`.
- **Authoring skillstation hub skills from beehive**: write `SKILL.md`, `skill.yaml`, and references under `.bee/tmp/<id>/`, preview/apply with `skillstation skill commit /abs/path/.bee/tmp/<id> --json` (`--yes` after approval), then `skillstation skill activate <id> --json`; skip `skillstation skill create` in `~`.
