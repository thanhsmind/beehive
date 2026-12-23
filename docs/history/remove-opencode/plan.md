---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: Remove OpenCode

## Summary

bee stops its support for OpenCode. The test chain and a release no longer depend on it. A project that upgrades loses only the old bee files in `.opencode/` that nobody changed and that its last commit holds. bee keeps each other file and names it. Claude, Codex, Pi and agy keep the same behavior.

Mode: `high-risk` — 4 risk flags: public-contracts, cross-platform, covered-contract-change, external-systems. The work also deletes files in other projects.
Why this is the least workflow that protects the work: one cell for each part that can go red alone, one independent tester with live upgrades, one writer.

Playbook: `skills/bee-planning/playbooks/refactor/refactoring.md` (class index `skills/bee-planning/playbooks/refactor.md`).

## Requirements (from CONTEXT.md)

- D1: OpenCode support goes away.
- D2: a test that proves a rule for another runtime stays and runs.
- D3: a `team.opencode` key stays and gives no error.
- D4: an upgrade removes only unchanged and committed bee files, and names the others.
- D5: one Linux verify job, no OpenCode install.
- D6: the worker guards keep the word.
- D7: history stays.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The parity test is parked today | read | packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs:1821 | `#[ignore = "opencode support parked: decision 8c2fe638, resume with PBI p-f892c9f4"]` |
| 2 | Onboard installs a third skill root for OpenCode | read | packages/bee-rs/crates/bee/src/onboard/templates.rs:467 | `("repo-opencode", &[".opencode", "skills"]),` |
| 3 | An existing function reads blobs from git by id | read | packages/bee-rs/crates/bee/src/onboard/unmarked.rs:449 | `fn read_blobs(plugin_root: &Path, oids: String, count: usize) -> Option<Vec<Vec<u8>>> {` |
| 4 | An existing function proves a skill from its sidecar row | read | packages/bee-rs/crates/bee/src/onboard/unmarked.rs:346 | `fn proven_by_sidecar(dir: &Path, skill: &str, sidecar: Option<&HashMap<String, String>>) -> bool {` |
| 5 | Earlier rows of the verify-skill ledger carry over | read | packages/bee-rs/crates/bee/src/onboard/apply.rs:1489 | `let mut verify_skills = prior_verify;` |
| 6 | The CI matrix has only OpenCode versions | read | .github/workflows/ci.yml:45 | `- opencode-ai@1.18.16` |
| 7 | The release manifest refuses a missing plugin folder | read | packages/bee-rs/crates/bee/src/devtools/release_manifest.rs:264 | `"release_manifest: expected directory missing: {}",` |

## Discovery

CONTEXT.md holds the counts and the CI baseline. The plugin has 5 released contents and each agent file has 1 to 4 without its model line, so a short checksum list is a full proof. The skill trees have a sidecar since v2.4.5. `packages/bee-rs/crates/bee/src/onboard/unmarked.rs` already proves a skill unchanged and reads blobs from git. The herding steer code has no OpenCode branch.

## Approach

Pin first, with CI (rmoc-1); then the install and its pin test (rmoc-2); the cleanup alone (rmoc-6); the rest of the code and the tree of this repo, which the product itself cleans (rmoc-3); the docs (rmoc-5); the independent check last (rmoc-4). So the parts that can stop a release go first. No release goes out between them.

The proof functions of `unmarked.rs` are used again, not copied.

Rejected:
- Keep the files and only stop updates: the owner chose the cleanup.
- Remove by name with no proof: it can lose an edit.
- `git status` as the git proof: index flags can hide a change, so bee compares the content of `HEAD`.
- Compare with `HEAD` after a change of line ends: D4 asks for the same content, so bee compares raw bytes.
- Drop the release-tag proof for skills: sidecars from before 2.136.2 have no rows for design skills, so the tag still has a use.
- One kept row for each file: a project with an uncommitted install would show about 90 lines.

Waves: serial. The code cells share one crate and one build folder, rmoc-3 needs the cleanup of rmoc-6 for this repo, and rmoc-4 also checks what the docs say.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "rmoc-2, rmoc-3 and rmoc-6 change the product code."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "rmoc-1 moves the parity test; rmoc-4 verifies independently."
  },
  {
   "stage": "writing",
   "classification": "required",
   "role": "writer",
   "reason": "rmoc-5 updates docs and skills."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "High-risk plan check."
  },
  {
   "stage": "hat-risks",
   "classification": "required",
   "role": "hat-risks",
   "reason": "High-risk plan check; the work deletes files in projects."
  },
  {
   "stage": "hat-value",
   "classification": "required",
   "role": "hat-value",
   "reason": "High-risk plan check."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "High-risk plan check."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "High-risk plan check."
  },
  {
   "stage": "deployment",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "The leader did this inline, or this work does not need it."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "The leader did this inline, or this work does not need it."
  }
 ]
}
```

## Risk map

- The cleanup deletes content that git cannot give back — HIGH — the one fact: each deleted file has the same content in `HEAD` — Lands in: rmoc-6 — proof: rmoc-4 compares sha256 lists in each live case.
- The cleanup follows a link into a live skill folder — HIGH — the one fact: no link in the path, and the real folder is no live root — Lands in: rmoc-6 — proof: two link cases in rmoc-4.
- A delete that fails leaves half a skill that no later run can prove — HIGH — the one fact: the proof reads `HEAD`, not the disk — Lands in: rmoc-6 — proof: the read-only folder case in rmoc-4.
- The parity test is red after it is on again — MEDIUM — the one fact: its first run in rmoc-1 — Lands in: rmoc-1 — proof: the run output; a red stops the chain.
- A test for another runtime is lost with the OpenCode rows — MEDIUM — the one fact: the test names before and after — Lands in: rmoc-3 — proof: the leader compares both lists.
- A merge conflict with deep-verify-stage — MEDIUM — the one fact: both change 7 shared files — Lands in: the merge — proof: the full suite after the second merge.

## Shape

One slice. SMALLER PATH: to remove only the tests and CI installs leaves an option that nobody tests. PASS.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| rmoc-1 | Move the belt parity test off OpenCode, turn it on, and give CI one verify job | belt_parity_contracts.rs, opencode_plugin_contracts.rs, pi_plugin_contracts.rs, registry_contracts.rs, ci.yml, windows.yml | — | The guard check of Claude, Codex and Pi runs again in each test run | `cargo test` |
| rmoc-2 | Stop the OpenCode install and its pin test | mod.rs, agents.rs, apply.rs, plan.rs, render.rs, skills.rs, source.rs, templates.rs and 8 more | rmoc-1 | A new project gets no OpenCode files, and no OpenCode pin test can stop a release | `cargo test` |
| rmoc-3 | Remove OpenCode from the other commands and the repo tree | session_identity.rs, router.rs, doctor.rs, tests.rs, control_loop.rs, wave.rs, model_guard.rs, session_init.rs and 25 more | rmoc-6 | The test chain runs one time on Linux, and no OpenCode install can fail it | `cargo test` |
| rmoc-6 | Clean the unchanged OpenCode files of a project on upgrade | retired_opencode.rs, mod.rs, apply.rs, plan.rs, notices.rs, skills.rs, templates.rs, unmarked.rs and 5 more | rmoc-2 | An upgrade cleans old unchanged OpenCode files and names each file it keeps | `cargo test` |
| rmoc-4 | Verify the removal and the upgrade independently | tests.rs, tests.rs, tests.rs, belt_parity_contracts.rs, live-upgrade.md | rmoc-2, rmoc-3, rmoc-5, rmoc-6 | A table shows each upgrade case with no lost file | `cargo test` |
| rmoc-5 | Remove OpenCode from the live docs and skills | README.md, LLM.md, WORKSPACE_PROTOCOL.md, docs/*.md, docs/product-description/**, docs/knowledge/**, skills/**, .bee/verify/** and 7 more | rmoc-3 | No doc offers OpenCode as a bee runtime, and one page tells what to do | `cargo test` |

```json
[
 {
  "id": "rmoc-1",
  "feature": "remove-opencode",
  "title": "Move the belt parity test off OpenCode, turn it on, and give CI one verify job",
  "lane": "high-risk",
  "role": "test",
  "deps": [],
  "decisions": [
   "81d0fa3f-b015-4275-ad91-6716bd3d88ed",
   "87bf385a-eb21-42f6-adaa-e0fa59fcdcca"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/belt_parity_contracts.rs",
   "packages/bee-rs/crates/bee/tests/opencode_plugin_contracts.rs",
   "packages/bee-rs/crates/bee/tests/pi_plugin_contracts.rs",
   "packages/bee-rs/crates/bee/tests/registry_contracts.rs",
   ".github/workflows/ci.yml",
   ".github/workflows/windows.yml"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Make tests/belt_parity_contracts.rs from the parity test in tests/opencode_plugin_contracts.rs (fn three_belt_parity_every_blocking_rule_hits_helper_claude_codex_and_opencode) and only the helpers that it needs. Keep the derived rule inventory, the derived verdict shapes, the helper, Claude, Codex and Pi signals, and the unparseable-verdict check for each belt that parses the output of bee. Remove each OpenCode signal. Give the test a name with no OpenCode and no ignore mark. Read each other test in the old file: when one also proves a rule for Claude, Codex or Pi that no other test proves, move it too. One is known: the Pi half of advisory_gaps_the_plugin_does_not_wire_are_named_not_silent must move, because no Pi test checks it. List your verdict for each test in the report. Then delete tests/opencode_plugin_contracts.rs with git rm. In tests/pi_plugin_contracts.rs and tests/registry_contracts.rs change only the text that names the old file. When the parity test is red for Claude, Codex or Pi after it is on, do not weaken it: report [BLOCKED] with the exact rule, shape and belt. Prove the test: in a copy under .bee/tmp, remove the write-guard route of the Pi belt and see it go red. CI, in the same commit: in ci.yml remove the matrix, the OpenCode install step and its comment, and the matrix part of the condition of the issue step; the result is one job named verify. In windows.yml remove the install step and its comment. The new file carries no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test belt_parity_contracts --test pi_plugin_contracts --test registry_contracts",
  "must_haves": {
   "why": "The parity check of three live runtimes is off today.",
   "out_of_scope": [
    "Any product code"
   ],
   "truths": [
    "The parity test for the helper, Claude, Codex and Pi runs with no ignore mark",
    "A Pi test names each advisory hook that the Pi belt does not wire",
    "The Linux CI file has one verify job, with the issue filer and no OpenCode install"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rmoc-2",
  "feature": "remove-opencode",
  "title": "Stop the OpenCode install and its pin test",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rmoc-1"
  ],
  "decisions": [
   "d47382b2-0810-417a-b5ed-8386dc1eac7a",
   "491b9599-6684-41fa-8674-2f3fc8acc48d"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/agents.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/render.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/source.rs",
   "packages/bee-rs/crates/bee/src/onboard/templates.rs",
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/store.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/render.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Read CONTEXT.md first. Remove the OpenCode target from REPO_SKILL_TARGETS and RENDER_RUNTIMES, the plugin copy, the agent-file render, its model seed and permission table, the plugin folder of Engine, the OpenCode record of the agents sync, the projection pin test and the regen entry point in skills.rs, and in status_full the seed, the model line and the agent-file check of OpenCode. Keep each test that also covers another runtime and take the OpenCode rows out of it. In verbs/worktree/tests.rs change only the expected list of skills_version_stamp_paths. Keep each .opencode row of managed.verify_skills in .bee/onboarding.json, because rmoc-6 uses it as proof. A sidecar with target_runtime opencode in a folder that a live root (.claude/skills or .agents/skills) links to still counts as proof for that live root. In this cell an upgrade does not touch an existing .opencode folder. A team.opencode or models.opencode key stays byte-identical and gives no error, notice or drift. Write the tests for these rules first and see them fail. Write no code comments in new code, and remove the comments that name OpenCode in code you touch.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard status_full skills_version_stamp",
  "must_haves": {
   "why": "The OpenCode pin test stopped a release.",
   "out_of_scope": [
    "The .opencode tree of this repo",
    "The cleanup of old files (rmoc-6)"
   ],
   "truths": [
    "A new project gets no .opencode folder",
    "A project with a team.opencode key upgrades with no error and keeps the key byte for byte",
    "No test pins a file under .opencode/"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "rmoc-3",
  "feature": "remove-opencode",
  "title": "Remove OpenCode from the other commands and the repo tree",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rmoc-6"
  ],
  "decisions": [
   "d47382b2-0810-417a-b5ed-8386dc1eac7a",
   "491b9599-6684-41fa-8674-2f3fc8acc48d",
   "2a7cf304-a0a0-4e58-b9ee-2743f7454dc3"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/session_identity.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/doctor.rs",
   "packages/bee-rs/crates/bee/src/doctor/tests.rs",
   "packages/bee-rs/crates/bee/src/herding/control_loop.rs",
   "packages/bee-rs/crates/bee/src/herding/wave.rs",
   "packages/bee-rs/crates/bee/src/hooks/model_guard.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_init.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/models_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/protocol.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/models.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
   "packages/bee-rs/crates/bee/src/devtools/mod.rs",
   "packages/bee-rs/crates/bee/src/devtools/skill_trees.rs",
   "packages/bee-rs/crates/bee/src/devtools/plugin_distribution.rs",
   "packages/bee-rs/crates/bee/src/devtools/install_support.rs",
   "packages/bee-rs/crates/bee/src/devtools/hook_manifests.rs",
   "packages/bee-rs/crates/bee/src/devtools/release_manifest.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee-rs/crates/bee/tests/verification_contract_parity.rs",
   ".opencode/**",
   ".pi/extensions/bee-guard/index.ts",
   ".pi/extensions/bee-guard/hooks.ts",
   ".bee/config-sample-herding-agents.json",
   ".bee/config-sample-cli-executors.json",
   ".bee/config-sample-herding-tmux.json",
   ".bee/onboarding.json",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Remove OpenCode from each listed file. RUNTIMES in drivers/models.rs loses it; a config that still names it must behave like any other extra runtime key, with no error, in team show, status, dispatch prepare for claude, and config reads. The doctor loses its row; the distribution and merge-plugin-state flags lose the value; the marker label opencode is refused like any unknown label. dead_chain_keys in drivers/models.rs today reads only the runtimes in RUNTIMES, so a chain key that only team.opencode uses would get a new warning: count the roles and models of each runtime key in the raw team config, and add a test. The skill-root search lists lose .opencode/skills, but SKILL_PROJECTION_PREFIXES in hooks/write_guard/guards.rs is a permission to stage files, not a search list: rmoc-6 set it to .opencode/ so that a project can commit the cleanup; keep it and its tests. The worktree move text for OpenCode goes; an unknown runtime gets the general text. Keep the word opencode in hooks/worker_guard.rs, in OUTWARD_AGENTS of hooks/write_guard/checks.rs and in their tests (D6); do not edit these. In a test that uses opencode only as a sample runtime name, use another runtime and keep the assertion. In release_manifest.rs drop the .opencode/plugins root. Clean this repo with the product: run the built binary as bee dev regen (it runs onboard), so that the cleanup of rmoc-6 removes the unchanged files and the .opencode rows of .bee/onboarding.json. Put the output in the report. Use git rm only for a tracked file that stays, and name each one with the kept reason. Never edit .bee/onboarding.json by hand. The two .pi files: change only the text that names OpenCode; keep each NAMED EXCLUSION line. Config samples: remove the entries that start the opencode program and keep valid JSON; no slot may name a removed agent, so point models.claude.generation of the herding sample and the review slot of the executor sample at another agent in the same file. Keep pi-opencode-free: it is a Pi agent. A herding.agents entry or a cli slot of a project that names the opencode program must resolve as before, because bee passes any program through; add a test for it in drivers/tests.rs. registry_payload.json: change only the text of the --runtime flag. Commit only what this work changes; restore any other change in .claude/skills. Finish with rg -n -i opencode over src, tests, .github, .pi, scripts and packages/bee and explain each hit that stays. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee --test pi_plugin_contracts --test registry_contracts --test verification_contract_parity --test belt_parity_contracts",
  "must_haves": {
   "why": "A red OpenCode test or install must not stop this repo again.",
   "out_of_scope": [
    "docs",
    "skills text"
   ],
   "truths": [
    "No product code outside the worker guards, the staging permission and the cleanup module names OpenCode",
    "A fallback chain key that only team.opencode uses gives no new warning",
    "The repo tracks no file under .opencode/"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "rmoc-6",
  "feature": "remove-opencode",
  "title": "Clean the unchanged OpenCode files of a project on upgrade",
  "lane": "high-risk",
  "role": "code",
  "deps": [
   "rmoc-2"
  ],
  "decisions": [
   "e97b5471-6203-42a1-a796-f661253a447c"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/retired_opencode.rs",
   "packages/bee-rs/crates/bee/src/onboard/mod.rs",
   "packages/bee-rs/crates/bee/src/onboard/apply.rs",
   "packages/bee-rs/crates/bee/src/onboard/plan.rs",
   "packages/bee-rs/crates/bee/src/onboard/notices.rs",
   "packages/bee-rs/crates/bee/src/onboard/skills.rs",
   "packages/bee-rs/crates/bee/src/onboard/templates.rs",
   "packages/bee-rs/crates/bee/src/onboard/unmarked.rs",
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs",
   "packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs",
   "scripts/install.sh",
   "packages/bee-rs/crates/bee/tests/installer_contracts.rs"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Read CONTEXT.md first; D4 and its proof sources are the contract. Add onboard/retired_opencode.rs. It makes plan items with action remove_retired_opencode, and kept rows. UNITS: a folder in .opencode/skills with a bee name or a row in managed.verify_skills; the file plugins/bee-guard.ts; an agent file agent/bee-<name>.md with a present or retired bee name; and last the sidecar and the version stamp of the skill root. A unit goes only when ALL hold. (1) LINKS: no path part from .opencode to a file is a link; no live skill root (each root in REPO_SKILL_TARGETS) resolves into or above the real .opencode; and no first-level entry of a live root is a link whose target is in the unit. (2) HEAD: read the project content with git ls-tree of HEAD and the blob reader in unmarked.rs. Each file on disk in the unit has a HEAD blob with the same raw bytes, and disk holds no other file. No git, no commit, a failed call or a read error means keep. (3) NO EDIT: prove the HEAD content of the whole unit, not the disk content. For a skill: the sidecar row, or the tag of the recorded version, with the functions in unmarked.rs and the literal runtime opencode (never runtime_for_target_kind, which gives claude for an unknown kind); for a verify skill: the hashes in managed.verify_skills; for the plugin and an agent file: a const list of released sha256 values, for an agent file without its model line. This proof may compare with line ends as LF; check (2) may not. Because the proof reads HEAD, a unit that a failed run removed only in part is still proven, and the next run finishes it. Make the const lists from the release tags with a script in .bee/tmp and give its output in the report. The sidecar and the stamp go only when no bee skill stays in that root. APPLY: directly before the first delete of a unit run (1), (2) and (3) again; keep the unit when one fails. Delete file by file with Writes::remove_file. Add Writes::remove_empty_dir on std::fs::remove_dir; a folder that is not empty stays and is no error. Remove empty folders from the inside out, up to .opencode. Never call remove_tree, remove_dir_all or apply_remove_skill. Run the cleanup only when the skill sync is not blocked. A row of managed.verify_skills for .opencode goes when its folder is gone, also when .opencode was already gone before the run. OUTPUT: kept units go to skills.skipped as {skill, target: retired-opencode, reason}, ONE row for each reason, with all names in the text. Each text holds the words: it stays untouched (onboard/mod.rs prints only such a row as kept, and the installers show only that). One remedy for each reason: not in the last commit: commit it and upgrade again, or delete it; edited or no proof: keep it as your own file, or delete it; link: remove the link yourself; no git: delete it by hand. In a run that removes or keeps a unit, add ONE notice, in the plan and in the apply: bee no longer supports OpenCode; the number of files that go and their folder; OpenCode sessions in this project run without bee guards; a file that you restore from git goes again on the next upgrade; when the config has a team.opencode key, that bee does not read it; and the names of other entries in .opencode (first two levels) that stay because they are not from bee. The present tense differs: the plan says will remove, the apply says removed. No unit means no row, no notice and no plan item. scripts/install.sh: the filter in preview_plan must also show this notice, so that a person sees it before the question. scripts/install.ps1 has no preview; its last filter already shows notices. hooks/write_guard/guards.rs: change the prefix .opencode/skills/ of SKILL_PROJECTION_PREFIXES to .opencode/, so that a project with no open work can commit the cleanup. TESTS first, in tests.rs, and see them fail: unchanged and committed goes, with the fixture bytes from tag v2.136.2 and its sidecar, not from helpers of this branch; each keep reason; a link in the path; a live root linked to .opencode/skills; one live skill linked into .opencode; HEAD moves or a file changes between plan and apply; one delete fails and the next run finishes; an extra file that comes after the plan survives; a second apply is empty; .opencode already gone with ledger rows left; a user file beside bee files; the printed line starts with kept. Write no code comments.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee --test installer_contracts -- onboard install write_guard",
  "must_haves": {
   "why": "The owner chose the cleanup, and no content of a project can be lost.",
   "out_of_scope": [
    "The legacy global skill home"
   ],
   "truths": [
    "An upgrade removes each unchanged and committed bee file in .opencode/ and nothing else",
    "Each kept file is named with its reason, and a second upgrade changes nothing",
    "retired_opencode.rs has no recursive delete, and an upgrade after a failed delete finishes the unit",
    "The person sees the end of OpenCode support and the removal before the question of the installer"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier"
 },
 {
  "id": "rmoc-4",
  "feature": "remove-opencode",
  "title": "Verify the removal and the upgrade independently",
  "lane": "high-risk",
  "role": "test",
  "deps": [
   "rmoc-2",
   "rmoc-3",
   "rmoc-5",
   "rmoc-6"
  ],
  "decisions": [
   "d47382b2-0810-417a-b5ed-8386dc1eac7a",
   "81d0fa3f-b015-4275-ad91-6716bd3d88ed",
   "491b9599-6684-41fa-8674-2f3fc8acc48d",
   "e97b5471-6203-42a1-a796-f661253a447c",
   "87bf385a-eb21-42f6-adaa-e0fa59fcdcca",
   "2a7cf304-a0a0-4e58-b9ee-2743f7454dc3",
   "3912d766-779b-4ca7-a270-e4a7e5d4397c"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/onboard/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
   "packages/bee-rs/crates/bee/tests/belt_parity_contracts.rs",
   "docs/history/remove-opencode/reports/live-upgrade.md"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "You did not write the code. Read CONTEXT.md, then the diff of rmoc-2, rmoc-3 and rmoc-6. First run a live upgrade with the built binary in throwaway git projects under .bee/tmp: install from tag v2.136.2 (and one from v2.120.0), commit, then upgrade with this branch. Cases: unchanged and committed; an edited skill, plugin and agent file; an uncommitted install; an ignored .opencode; no git; a project in a subfolder of a git repo; .opencode as a link; .opencode/skills linked to .agents/skills and the reverse; one skill in .agents/skills linked into .opencode/skills; a read-only folder that makes one delete fail, then a second run; a retry.fallbackChains key that only team.opencode uses; a user opencode.json, a user plugin and a user skill beside the bee files; a team.opencode key with models; a herding.agents entry and a cli slot that name the opencode program; a dirty file that is staged only; CRLF files. For each case compare a sha256 list of the whole project before and after: only the named units go, all else has the same bytes, exit 0, and a second apply changes nothing. Do the unchanged case and the edited case also through scripts/install.sh with --dry-run and with --yes, and check that both show the notice and the kept line. In the unchanged case stage and commit the removal in an idle session with the write guard on. After each case run bee status, bee doctor, bee team show and bee dispatch prepare --explain for claude. Check that Claude, Codex, Pi and agy files after the upgrade equal those of a new install by this branch. Write the table of cases to reports/live-upgrade.md in Simplified Technical English. Then add only the missing regression tests. Break each contract of D2, D3 and D4 one time in a copy and see a test go red. Run clippy with -D warnings. Compare the statements in delivery.md and in the onboarding concept with what you saw; name each false one. Fix nothing outside the listed files; report a contract gap as [BLOCKED] with the case. Write no code comments. Delete nothing at the end.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee --test belt_parity_contracts -- onboard status_full drivers parity",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "Product code changes"
   ],
   "truths": [
    "Each upgrade case has a before and after comparison with no lost file",
    "D2, D3 and D4 each have at least one test that fails when the contract breaks"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": false
 },
 {
  "id": "rmoc-5",
  "feature": "remove-opencode",
  "title": "Remove OpenCode from the live docs and skills",
  "lane": "high-risk",
  "role": "writer",
  "deps": [
   "rmoc-3"
  ],
  "decisions": [
   "d47382b2-0810-417a-b5ed-8386dc1eac7a",
   "81d0fa3f-b015-4275-ad91-6716bd3d88ed",
   "491b9599-6684-41fa-8674-2f3fc8acc48d",
   "e97b5471-6203-42a1-a796-f661253a447c",
   "87bf385a-eb21-42f6-adaa-e0fa59fcdcca",
   "2a7cf304-a0a0-4e58-b9ee-2743f7454dc3",
   "3912d766-779b-4ca7-a270-e4a7e5d4397c"
  ],
  "files": [
   "README.md",
   "LLM.md",
   "WORKSPACE_PROTOCOL.md",
   "docs/*.md",
   "docs/product-description/**",
   "docs/knowledge/**",
   "skills/**",
   ".bee/verify/**",
   ".claude/skills/**",
   ".agents/skills/**",
   ".claude-plugin/skills/**",
   ".codex-plugin/skills/**",
   "docs/history/codex-harness-hardening/release-manifest.json",
   "docs/history/remove-opencode/delivery.md",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/remove-opencode/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "action": "Find each live text with rg -n -i opencode over the listed paths. State the present behavior: bee runs on Claude, Codex, Pi and agy. A herding.agents entry or a cli slot can still start any external program, opencode too: keep one short section for that use in docs/config-reference.md or docs/model-presets.md, and correct the text around the links to the config samples. Do not touch docs/history (except delivery.md of this feature and the generated manifest), docs/decisions, docs/backlog.md, docs/briefs, cells or lanes. In knowledge concepts remove the rules that are only about OpenCode and keep each rule for another runtime; keep decision ids in frontmatter as provenance. Add to docs/knowledge/areas/onboarding/release-identity-and-version-parity.md the rules of D3 and D4, cited as remove-opencode D3 and remove-opencode D4, each on one line. State D2 in the belt concept and D5 in the verify-pipeline area, D6 in the worker outward guard concept. A pattern whose lesson is general stays, with its OpenCode story as history. Change the skills only in skills/ and .bee/verify, then run bee dev regen; commit the trees that it makes and restore a hub render that this work did not change in .claude/skills. Add a short part, OpenCode support ended, to docs/config-reference.md: the unused key, the cleanup, the kept reasons and the external program. Add the release-note text for the next version to delivery.md. State one limit: a checkout that git gives other line ends keeps its files. delivery.md: what a project sees on upgrade, the kept reasons, what to do, and that a herding.agents entry or cli slot that names the opencode program still works. Use Simplified Technical English. Finish with the list of each hit that stays and why.",
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pointer_integrity --test principle_index_parity --test class_playbook_parity --test rule_index_parity --test verification_contract_parity --test skill_command_refs",
  "must_haves": {
   "why": "A reader must not find an option that is gone.",
   "out_of_scope": [
    "docs/history of other features"
   ],
   "truths": [
    "No live doc or skill offers OpenCode as a runtime",
    "The onboarding concept states D3 and D4",
    "docs/config-reference.md tells an owner what the end of support means"
   ],
   "prohibitions": [
    "No code comments",
    "No edit outside the listed files",
    "No commit on main"
   ]
  },
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier"
 }
]
```

## Test matrix

- Happy: installed from v2.136.2, committed, not edited. Pass when no bee file is in `.opencode/` and exit is 0.
- Edge: edited, uncommitted, ignored, staged only, no git, CRLF. Pass when each kept file has the same sha256 and the output names it.
- Edge: a link in either direction. Pass when the target folder has the same sha256 list.
- Edge: a second apply. Pass when the applied list is empty.
- Edge: a `team.opencode` key. Pass when the config file has the same sha256 and exit is 0.
- Error: a file changes, or `HEAD` moves, between the plan and the apply. Pass when the unit stays.
- Error: one delete fails. Pass when the next upgrade finishes the unit.
- Output: `scripts/install.sh --dry-run`. Pass when it shows the notice and each kept line.
- Main and head: the suite test names. Pass when each lost name is about OpenCode only.
- Time: the Linux and Windows jobs before and after. Pass when the numbers are in the result.

## Leader steps

- After the last cell: compare the test names with `.bee/tmp/tests-before.txt`; each lost name is about OpenCode only.
- `bee test` one time in the worktree: the whole suite.
- Push the work branch, and record the Linux and Windows CI runs on that commit with their job times beside the baseline in CONTEXT.md.
- Retire the parked backlog item p-f892c9f4 with the bee CLI, and cite D1.

## Open Questions

(none)

## Out of scope

- A release; the owner has not approved one.
- An edit in any other project.
- OpenCode text in history.
