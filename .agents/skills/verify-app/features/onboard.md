# Onboard a project

Onboard is bee's front door: it installs or upgrades the whole bee frame into a
target repository — the AGENTS.md block, the `.bee/` runtime store, the vendored
expertise layer, the hook wiring, and the rendered skills for each runtime. It is
idempotent, and without `--apply` it is a read-only plan that changes nothing.

## Sub-features

- `onboard-plan` reports what would change and mutates nothing.
- `onboard-apply` writes the frame and reports what it wrote.
- `onboard-idempotent` a second run over an unchanged repo needs no changes.
- `onboard-target` `--repo-root` installs into a repo other than the cwd.
- `onboard-skillstation` `--skillstation` also publishes `bee-deploying` to the
  skillstation hub, or reports one skipped entry with target `skillstation`.
- `onboard-install` `scripts/install.sh` installs bee into a project.

## How to get to it (user POV)

- Run `bash scripts/install.sh --directory <path> --yes` from a bee checkout to
  install into a project.
- Run `bee onboard --repo-root <path> --json` from a bee source checkout to see
  the plan.
- Run `bee onboard --repo-root <path> --apply --json` to install.
- Run `bee onboard --json` with no `--repo-root` to target the current directory.
- Run `bee onboard --repo-root <path> --apply --skillstation --json` to also
  publish `bee-deploying` to the skillstation hub. Without the `skillstation` CLI
  on PATH, `skills.skipped` carries one entry with target `skillstation`.
- Run `bee onboard --verify-only [--apply] --json` on an already-onboarded repo
  to verify or re-render `.bee/verify/` skills only (refuses
  `blocked_not_onboarded` on a virgin repo).

## Driving it with control-bee

Preconditions:

- The binary is built (`control-bee build`) and a run is live (`control-bee launch`).
- A **virgin** target repo: `control-bee newrepo target`. `launch`'s sandbox is
  already onboarded and cannot show the plan-to-apply transition.
- Onboard is driven with `control-bee host`, not `control-bee cli`. `cli` sets cwd
  to the sandbox, where onboard finds no engine to vendor and returns
  `blocked_no_engine`. `host` runs with cwd set to the real checkout and refuses
  any command whose `--repo-root` is not under `$VERIFY_HOME/run`.
- Read the binary path once: `control-bee bin`.

- **Plan is read-only.** Ask what would change without changing it. Run
  `VERIFY_CWD=target control-bee sh -- git status --porcelain` and keep the
  output, then
  `control-bee host -- <binary> onboard --repo-root <target> --json`, then repeat
  the `git status` call. The payload carries `"status": "changes_needed"`, a
  non-empty `plan[]`, `repo_root`, `source`, `bee_version`, `skills` and
  `notices`. The notices also carry the Claude settings baseline, and the
  top-level `design_offer` key is a boolean (whether the offer is due; the
  offer text itself is a line in `notices`). The two
  `git status` outputs are identical.
- **The verification notice says which of four states the repo is in.** Read the
  `notices` array, not just its presence. `stale_advisor_notices` picks ONE
  verification line in strict priority order
  (`onboard/notices.rs`, constants at `onboard/templates.rs`):
  1. a legacy `commands.verify` key wins outright — the retirement warning, in
     its with-test or no-test form;
  2. else the skill file `.bee/verify/verify-app/SKILL.md` EXISTS — the upkeep
     pointer, whether or not a test command is declared;
  3. else a test command is declared — the tested-repo offer, which opens by
     saying the tests check the code but nothing drives the product;
  4. else — the no-test offer, which opens "This project has no command that
     proves it works".
  A top-level `advisor` key adds its own stale-key warning independently.
  Drive the states by creating or removing that one skill file and by editing
  `commands.test`; the branch reads the SOURCE path only, never a rendered
  skill home.
- **Apply installs the frame.** Run
  `control-bee host -- <binary> onboard --repo-root <target> --apply --json`. The
  payload carries `"status": "applied"`, `"bee_version"` equal to the version in
  `.claude-plugin/plugin.json`, a non-empty `applied[]`, `"recheck": "up_to_date"`
  and `"recheck_plan": []`. There is **no** `plan` key on an apply payload.
- **Confirm what landed.** Run `VERIFY_CWD=target control-bee sh -- ls -a .` and
  `VERIFY_CWD=target control-bee sh -- ls .bee`. The tree gains `AGENTS.md`,
  `CLAUDE.md`, `.gitignore`, `.gitattributes`, `.bee/`, `.claude/`, `.agents/`,
  `.pi/` and `docs/`. `.bee/` holds `onboarding.json`, `config.json`,
  `state.json`, `reservations.json`, `decisions.jsonl`, `backlog.jsonl`,
  `config-sample.json`, `LEADER.md`, `playbooks/`, `cells/`, `logs/`,
  `expertise/` and `bin/`.
  `.claude/` holds `settings.json` (with `statusLine` present),
  `statusline-command.sh` and `agents/`.
- **Confirm the store agrees.** Run
  `VERIFY_CWD=target control-bee cli -- status --json`. It reports
  `onboarding.installed: true`, `onboarding.bee_version` equal to the manifest
  version, and `onboarding.drift: false`.
- **Re-running changes nothing.** Run
  `control-bee host -- <binary> onboard --repo-root <target> --json` again. The
  payload reports `"status": "up_to_date"` with `"plan": []`.
- **Aiming onboard at the real checkout is refused by the harness.** Run
  `control-bee host -- <binary> onboard --repo-root . --json`. `control-bee`
  refuses before running anything, because `--repo-root` is not under
  `$VERIFY_HOME/run`.
- **Proof.** Run `VERIFY_CWD=target control-bee snapshot onboard`. The snapshot's
  `onboarding.json` names the bee version, and `git-status.txt` shows the tree
  bee produced.
- **This repository stays rendered.** Run
  `bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- onboard --repo-root . --json`.
  The plan holds no `sync_skill` action, does not name a `.bee-render.json` of
  `.claude/skills/` or `.agents/skills/` and does not name
  `.claude/settings.json`.
- **The shipped texts.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules --test agent_text_unhobbled`.
  Each file ends with `test result: ok.`.
- **Install with the script.** No automatic check runs `scripts/install.sh`.

## Gotchas

- `onboard-install` has no check of its result. `release-manifest` proves the
  bytes of the files and not what the script does with them.
- **Engine location is not what it looks like.** The marker onboard hunts for is
  `packages/bee/AGENTS.block.md` (`onboard/source.rs`), not a Cargo manifest.
  It tries candidates in order: `BEE_JS_ENTRY`, then the `--repo-root` path
  itself, then a walk up from cwd that **stops at the first `.git` it crosses**.
  A sandbox is a git repo, so a cwd inside one ends the walk immediately and
  onboard returns `status: "blocked_no_engine"`. That is why `control-bee host`
  exists.
- A `blocked_*` status means zero mutations happened. The set is
  `blocked_no_engine`, `blocked_no_source`, `blocked_not_onboarded` (the
  `--verify-only` refusal), `blocked_downgrade`, `blocked_render`,
  `blocked_hooks_merge`, `blocked_worktree_migration_conflict` and a bare
  `blocked`. `versions` is present for the version and downgrade
  blocks only, not for migration or hook-merge conflicts. Do not retry with
  `--force-downgrade` unless that is the behavior under test.
- The plan/apply split is the only dry-run here. Prove it by diffing
  `git status --porcelain` before and after, not by trusting the missing
  `--apply`.
- Hook wiring is **not** written by default. It lands only when `--repo-hooks` is
  passed or a previous run already recorded it (resolved in
  `onboard/mod.rs`, applied in `onboard/plan.rs`). When it
  does land, those hooks fire for an agent session opened inside that repo, never
  for this harness, so they cannot be verified from here.
- Status display is **written by default**, the opposite of hook wiring: when
  `.claude/settings.json` has no `statusLine` key, onboarding adds the canonical
  project-level entry and vendors `.claude/statusline-command.sh`. A target repo
  already carrying its own `statusLine` is never rewritten (treated as
  preference), and `--no-statusline` (or `.bee/config.json` `"statusline": false`)
  skips the step.
- Installing over an existing store preserves state. A test that expects a
  pristine `state.json` must launch a new sandbox, not re-onboard an old one.
