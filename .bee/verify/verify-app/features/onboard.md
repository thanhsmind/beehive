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
- `shipped-agent-texts` the texts that onboard installs for an agent ask for no
  approval, order no call that the Skill tool refuses and carry no booster phrase.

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
- **Install with the script.** Run
  `bash .bee/verify/core/run-core --build --only K5-installer --out <dir>`. It
  drives `scripts/install.sh` on temporary projects and prints
  `ok    K5-installer` and `run-core: 1 of 1 cases pass`.

```json bee-map
{
 "paths": [
  "packages/bee-rs/crates/bee/src/onboard/apply.rs",
  "packages/bee-rs/crates/bee/src/onboard/journal.rs",
  "packages/bee-rs/crates/bee/src/onboard/mod.rs",
  "packages/bee-rs/crates/bee/src/onboard/notices.rs",
  "packages/bee-rs/crates/bee/src/onboard/plan.rs",
  "packages/bee-rs/crates/bee/src/onboard/render.rs",
  "packages/bee-rs/crates/bee/src/onboard/templates.rs",
  "packages/bee-rs/crates/bee/tests/feature_map_contract/onboard.rs"
 ],
 "behaviors": [
  {
   "id": "onboard-plan",
   "line": "bee onboard --repo-root <path> --json",
   "result": "the plan names what would change and nothing is written",
   "risk": "medium",
   "paths": ["packages/bee-rs/crates/bee/src/onboard/apply.rs", "packages/bee-rs/crates/bee/src/onboard/journal.rs", "packages/bee-rs/crates/bee/src/onboard/mod.rs", "packages/bee-rs/crates/bee/src/onboard/notices.rs", "packages/bee-rs/crates/bee/src/onboard/plan.rs", "packages/bee-rs/crates/bee/src/onboard/render.rs", "packages/bee-rs/crates/bee/src/onboard/templates.rs", "packages/bee-rs/crates/bee/tests/feature_map_contract/onboard.rs", ".agents/skills/.bee-render.json", "packages/bee-rs/crates/bee/src/onboard/hooks_wiring.rs", ".claude/settings.json", ".claude/skills/.bee-render.json", ".agents/skills/bee-writing-skills/agents/openai.yaml"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "map-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract", "expect": [{"contains": "test onboard::a_first_onboard_seeds_the_map_once ... ok"}, {"contains": "test onboard::an_upgrade_seeds_and_the_write_switch_and_verify_only_do_not ... ok"}], "observe": "a preview of a temporary project shows the plan and the notices and changes no byte", "cost": {"secs": 85, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "onboard-journey", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K5-onboard --out \"${TMPDIR:-/tmp}/bee-journeys\"", "expect": [{"contains": "ok    K5-onboard  ("}, {"contains": "run-core: 1 of 1 cases pass"}], "observe": "an upgrade of a temporary project keeps the files of the user, a second run changes nothing", "cost": {"secs": 53, "starts": ["build", "install"]}, "timeout_secs": 900},
    {"id": "own-plan", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- onboard --repo-root . --json", "expect": [{"contains": "\"source\": \"source_checkout\""}, {"absent": ".agents/skills/.bee-render.json"}, {"absent": ".claude/skills/.bee-render.json"}, {"absent": ".claude/settings.json"}, {"absent": "sync_skill"}], "observe": "the plan for this repository rewrites no render record of its .claude and .agents skills, copies no shipped skill again and merges nothing into .claude/settings.json", "cost": {"secs": 61, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "onboard-apply",
   "line": "bee onboard --repo-root <path> --apply --json",
   "result": "the frame is written and a stopped run is repaired",
   "risk": "high",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "map-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract", "expect": [{"contains": "test onboard::a_first_onboard_seeds_the_map_once ... ok"}, {"contains": "test onboard::a_journal_or_a_copy_that_cannot_be_written_fails_and_names_the_file ... ok"}, {"contains": "test onboard::an_onboard_that_stopped_before_its_record_is_repaired ... ok"}, {"contains": "test onboard::a_temp_file_that_vanishes_in_the_source_does_not_stop_a_render ... ok"}], "observe": "apply writes temporary projects, names what it cannot write and repairs a stopped run", "cost": {"secs": 85, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "onboard-journey", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K5-onboard --out \"${TMPDIR:-/tmp}/bee-journeys\"", "expect": [{"contains": "ok    K5-onboard  ("}, {"contains": "run-core: 1 of 1 cases pass"}], "observe": "an upgrade of a temporary project keeps the files of the user, a second run changes nothing", "cost": {"secs": 53, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "onboard-idempotent",
   "line": "bee onboard --repo-root <path> --apply --json",
   "result": "a second run changes no byte",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "map-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract", "expect": [{"contains": "test onboard::a_first_onboard_seeds_the_map_once ... ok"}, {"contains": "test onboard::a_run_with_nothing_to_copy_repairs_the_record_of_a_stopped_run ... ok"}], "observe": "a second apply and a plan after it report up_to_date", "cost": {"secs": 85, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "onboard-journey", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K5-onboard --out \"${TMPDIR:-/tmp}/bee-journeys\"", "expect": [{"contains": "ok    K5-onboard  ("}, {"contains": "run-core: 1 of 1 cases pass"}], "observe": "an upgrade of a temporary project keeps the files of the user, a second run changes nothing", "cost": {"secs": 53, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "onboard-target",
   "line": "bee onboard --repo-root <path> --apply --json",
   "result": "the frame lands in the named repository, not in the cwd",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "map-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract", "expect": [{"contains": "test onboard::a_first_onboard_seeds_the_map_once ... ok"}], "observe": "onboard runs from the source folder and writes the temporary project of --repo-root", "cost": {"secs": 85, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "onboard-install",
   "line": "bash scripts/install.sh",
   "result": "the script installs bee into a project from files that match the release manifest",
   "risk": "high",
   "paths": ["scripts/install.sh", ".claude-plugin/skills/.bee-render.json", ".codex-plugin/skills/.bee-render.json", "scripts/code-nav/build.txt", "scripts/code-nav/gopls-modules.txt", "scripts/code-nav/package-lock.json", "scripts/code-nav/package.json", "scripts/code-nav/requirements.txt", "scripts/code-nav/rust-analyzer.txt", ".claude-plugin/skills/bee-writing-skills/agents/openai.yaml", ".codex-plugin/skills/bee-writing-skills/agents/openai.yaml"],
   "checks": [
    {"id": "installer-journey", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K5-installer --out \"${TMPDIR:-/tmp}/bee-journeys\"", "expect": [{"contains": "ok    K5-installer  ("}, {"contains": "run-core: 1 of 1 cases pass"}], "observe": "the script installs into a temporary project from a stubbed release and stops on a bad file", "cost": {"secs": 57, "starts": ["build", "install"]}, "timeout_secs": 900},
    {"id": "release-manifest", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- dev release-manifest --check", "expect": [{"contains": "file(s) match stored manifest"}], "observe": "install.sh, the pins of the code navigation setup and both plugin skill trees have the bytes that the release manifest names; a hash proves the bytes, not what a tool does with them", "cost": {"secs": 52, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "shipped-agent-texts",
   "line": "bee onboard --repo-root <path> --apply --json",
   "result": "a shipped text for an agent asks it for no approval, orders no refused call and carries no booster phrase",
   "risk": "medium",
   "paths": ["packages/bee-rs/crates/bee/tests/repository_text_rules.rs", "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs", "packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs"],
   "checks": [
    {"id": "text-rules", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules", "expect": [{"contains": "test no_text_for_an_agent_asks_it_to_approve_or_to_close_every_gap ... ok"}, {"contains": "test agent_context_surface::every_named_skill_that_the_skill_tool_refuses_is_a_listed_pair ... ok"}], "observe": "the shipped texts of this repository are read; a list entry that no text needs also fails", "cost": {"secs": 60, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "agent-text", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_text_unhobbled", "expect": [{"contains": "test agent_text_has_no_boosters_scaffolds_or_rerun_rituals ... ok"}, {"contains": "test allowlist_has_no_stale_entries ... ok"}], "observe": "the shipped texts of this repository are read; an allowed line that is gone also fails", "cost": {"secs": 60, "starts": ["build"]}, "timeout_secs": 900}
   ]
  }
 ]
}
```

## Gotchas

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
