---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: bee as light as pstack

## Summary

`bee verify`, `bee verdict` and `bee nav` go, with their tests and each order to run them. The feature map stays as prose that an agent reads and drives.

Mode: `high-risk` — 2 risk flags: public-contracts, covered-contract-change.
Why this is the least workflow that protects the work: the change edits the cap, the merge and the onboarding, so a second person proves that the other doors hold.
Playbook: skills/bee-planning/playbooks/refactor/refactoring.md.
No hat wave: the owner chose the exact parts. The independent plan check gave ten findings; the cells hold the corrections.

## Requirements (from CONTEXT.md)

- D1: bee verify goes. Cells: lps-2, lps-3, lps-4
- D2: bee verdict goes. Cells: lps-2, lps-3, lps-4
- D3: bee nav goes. Cells: lps-1, lps-4
- D4: tests and orders go, nothing new comes. Cells: lps-1, lps-2, lps-3
- D5: the map stays as prose. Cells: lps-3, lps-4
- D6: everything else stays. Cells: lps-1, lps-2, lps-4
- D7: old data does not break. Cells: lps-1, lps-2, lps-4
- D8: Waggledance first. No cell; it stops the release, not the build.

## Load-bearing claims

A `read` row quotes the line at its anchor. A `ran` row quotes the output.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The acceptance door is one call around the older doors. | read | packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs:1362 | if let Err(message) = acceptance_door::check(&main_root, &id, old_doors) { |
| 2 | The merge door reads the record of bee test, not of bee verify. | read | packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs:7 | const RECORD_RELATIVE: &str = ".bee/logs/test-results.json"; |
| 3 | The uat door needs one function of the verdict module. | read | packages/bee-rs/crates/bee/src/uat.rs:103 | match crate::verbs::verdict::live_workflow(main_root, feature) { |
| 4 | No release holds bee nav. | ran | git ls-tree -r --name-only v2.140.0 -- packages/bee-rs/crates/bee/src/verbs/nav \| wc -l | 0 |

## Discovery

The three modules hold 26,703 of 221,509 Rust source lines. Their tests are 317 of 574. The release 2.140.0 has bee verify with no automatic map, so its files show the shape without it.

## Approach

Remove the parts one after the other, and move the few shared helpers first. Rejected: a git revert of the merges, because main got fixes in the same commits that stay. Rejected: a switch that turns the parts off, because the owner asked for the removal.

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
   "reason": "lps-1, lps-2 and lps-3"
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "lps-4"
  },
  {
   "stage": "advisor-check",
   "classification": "required",
   "role": "advisor",
   "reason": "One read-only consult on the plan before the build"
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-generation",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Risk | Where | Answer |
|---|---|---|
| A door of the merge goes with the acceptance door | verbs/worktree/handlers.rs | The older doors are called directly; lps-4 sends a merge with no test record |
| An old project does not load | config, cells, settings, map pages | D7; lps-4 upgrades one such project |
| A saved line of a person is lost at a render | onboard | The protection stays, with its helper |
| Waggledance waits for a verdict that does not come | waggledance | D8; its leader has the request, and no release goes out first |
| False done with no machine verdict | the cap | The owner chose this; affected tests, CI and the acceptance of the owner stay |

## Shape

lps-1, lps-2, lps-3, then lps-4. All of them share the config, the manifests and the registry, so they do not run together.

## Cells — current slice (preview)

```json
[
 {
  "id": "lps-1",
  "feature": "lean-like-pstack",
  "title": "Remove bee nav and its installer step",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D3",
   "D4",
   "D6",
   "D7"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/**",
   "packages/bee-rs/crates/bee/tests/**",
   "packages/bee/**",
   "scripts/**",
   ".github/workflows/ci.yml",
   "docs/handbook/**",
   "docs/knowledge/**",
   "docs/*.md",
   "README.md",
   "INSTALL.md",
   "skills/**",
   "expertise/**",
   ".bee/config.json",
   ".bee/onboarding.json",
   ".bee/comment-baseline.json",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/expertise/**",
   ".bee/bin/prompts/**",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/lean-like-pstack/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/nav/mod.rs",
   "packages/bee-rs/crates/bee/src/hooks/nav_annotate.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Remove bee nav: src/verbs/nav, hooks/nav_annotate.rs and its hook registration in packages/bee/hooks and each generated hook manifest, the agent text in hooks/session_init.rs and herding/mailbox.rs, the config checks and the code_nav keys, the router and registry entries, the use in drivers/verify_brief.rs, scripts/code-nav, the code-nav step and flags of scripts/install.sh and install.ps1, the step in ci.yml, the tests nav_contract, nav_go, nav_map and nav_rust with their test_impact rows, docs/handbook/code-navigation.md, the knowledge area code-navigation and the patterns that only describe a backend of bee nav, the page code-navigation.md of verify-app, and each other mention. An installer of 2.140.0 has no code-nav step: compare with `git show v2.140.0:scripts/install.sh`, and keep each later change that is not nav. A host settings file that holds the nav-annotate hook must not fail: an upgrade drops the entry, and `bee hook nav-annotate` of an old settings file must exit 0 with no output: today hooks/mod.rs:203 fails on an unknown name, so let this one retired name pass before that check. .codex/hooks.json also names the hook. Keep verify and verdict: lps-2 removes them. At the end `git grep -E 'bee nav|code_nav|code-nav|nav_annotate|nav-annotate|swelsp'` outside history, decisions and .bee state gives only what the compatibility needs; list those lines in the report. Write no code comment. Work offline. Follow the root LEADER.md for cargo and `bee dev regen` (run it with the program of this checkout; restore .claude/skills changes that are not yours). MACHINE POLICY: remove files by explicit path with git rm or rm, never `rm -rf` or a script that deletes folders, and clean up nothing. Never touch docs/history except this feature and the release manifest, docs/decisions, .bee/cells, .bee/lanes, .bee/*.jsonl. Commit one time on wt/lean-like-pstack with the trailer `cell: lps-1`.",
  "must_haves": {
   "why": "The owner wants bee light like pstack.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer"
   ],
   "truths": [
    "bee nav is an unknown command and no help, hook, session text or installer names it",
    "A config with code_nav still loads",
    "An old settings file with the nav-annotate hook does not break a session"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/mod.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No guard becomes weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs --test verb_doctrine_home --test knowledge_ratchet --test pointer_integrity --test test_impact_map"
 },
 {
  "id": "lps-2",
  "feature": "lean-like-pstack",
  "title": "Remove bee verify, bee verdict and their doors",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "lps-1"
  ],
  "decisions": [
   "D1",
   "D2",
   "D4",
   "D6",
   "D7"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/**",
   "packages/bee-rs/crates/bee/tests/**",
   ".github/workflows/ci.yml",
   "scripts/**",
   "docs/knowledge/**",
   ".bee/config.json",
   ".bee/onboarding.json",
   ".bee/comment-baseline.json",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/expertise/**",
   ".bee/bin/prompts/**",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/lean-like-pstack/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
   "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
   "packages/bee-rs/crates/bee/src/verbs/worktree/dead_merge.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Remove src/verbs/verify and src/verbs/verdict, cells/duties.rs, cells/proof_records.rs, drivers/verify_brief.rs, worktree/acceptance_door.rs, worktree/map_merge.rs, worktree/dead_merge.rs, and each call: the map seed at onboard, the draft in dispatch, the map write at a cap, the map part of close, orient and merge, the kind `verify` of bee upkeep, the acceptance and feature_map config checks, the registry and router entries. Move first what other code needs: verdict::live_workflow (uat.rs, rigor_floor.rs) and the strict reader verdict::value and object go to a home beside their users; keep only the parts that a caller uses. The merge keeps each older door that acceptance_door wrapped: call it directly in worktree/handlers.rs, and keep the strict read of the config layers (config_is_clear) in front of them with a text that names no acceptance. Compare with `git show v2.140.0:<file>` for the shape without the automatic map, but do not copy it blindly: phases.rs keeps child_stdin() on the merge, the commit and the abort. Replace map_merge::abort with a plain `git merge --abort` that has child_stdin(); drop the kept argument, stays_in and the Recording; the dirty-main refusal names `git merge --abort` only. Keep the refusal WORKTREE_MERGE_OUTPUT_UNWRITABLE and the single read of the git folder of 26b6e7c96. integration_queue.rs keeps request_is_gone and take_the_lease_of_the_dead. The render of verify-app copies keeps its protection (8bc2624f7, f20fdf8ed, 00d439e96): move verify/lifecycle/swap.rs with complete_writes, link_in and Saved to src/onboard/ and drop only what has no caller. Callers of the proof records and duties also stand in cells/proof.rs, cells/handlers_close.rs, cells/finish_support.rs (LIVE_PROOF_FIX loses `bee verify quick`), drivers/proof_pointers.rs, cells/validate.rs, cells/handlers_write.rs, onboard/notices.rs, onboard/templates.rs, verbs/config.rs, drivers/close.rs, drivers/prepare.rs; the refusal of a proof that names a red run record goes with D1. Remove `map` from UPDATE_FIELDS and its match arm together; cells add accepts any `map` value and ignores it. The write guard of the stored verdict files stays, and its remedy says that they are old data of a removed feature; the gitignore line .bee/verdict-runs/ stays. A stored deferred row `Feature map work is open` is ignored on read. A config with the key `verify` loads too. The JSON answer to a removed command keeps kind unknown_command, and the cell fields verify and trace.tests stay, because Waggledance reads them. A cell with the key `map`, a trace with `map` and a stored verdict file still load. Remove the tests trust_round_contract, verdict_acceptance_contract, verdict_protocol, verify_contract, verify_cap_contract, verify_plan_contract, feature_map_contract and verification_contract_parity with their fixtures and test_impact rows; when one of their cases proves a behavior that stays (for example the queue fix or the render protection), name it in the report and keep that case in the kept test file nearest to it. Remove each helper that has no caller now; clippy with -D warnings is clean. Leave prose of skills, prompts and handbook to lps-3, except what a compile or a kept test needs. Write no code comment. Work offline. Follow the root LEADER.md for cargo and `bee dev regen` (run it with the program of this checkout; restore .claude/skills changes that are not yours). MACHINE POLICY: remove files by explicit path with git rm or rm, never `rm -rf` or a script that deletes folders, and clean up nothing. Never touch docs/history except this feature and the release manifest, docs/decisions, .bee/cells, .bee/lanes, .bee/*.jsonl. Commit one time on wt/lean-like-pstack with the trailer `cell: lps-2`.",
  "must_haves": {
   "why": "The owner wants bee light like pstack.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer"
   ],
   "truths": [
    "bee verify and bee verdict are unknown commands",
    "A cap, a close and a worktree merge work with no map and no verdict",
    "The merge door still refuses a missing or red record of bee test",
    "Old cells, configs and pages still load"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No guard becomes weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test integration_queue_contract --test critical_signatures --test test_impact_map --test skill_command_refs --test verb_doctrine_home && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "id": "lps-3",
  "feature": "lean-like-pstack",
  "title": "Make the map a prose page in each skill, prompt and document",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "lps-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D4",
   "D5"
  ],
  "files": [
   "skills/**",
   "expertise/**",
   "packages/bee/**",
   "docs/**",
   "README.md",
   "INSTALL.md",
   "LEADER.md",
   "scripts/**",
   "packages/bee-rs/crates/bee/src/**",
   "packages/bee-rs/crates/bee/tests/**",
   ".bee/config.json",
   ".bee/onboarding.json",
   ".bee/comment-baseline.json",
   ".bee/LEADER.md",
   ".bee/playbooks/**",
   ".bee/expertise/**",
   ".bee/bin/prompts/**",
   ".bee/verify/verify-app/**",
   ".agents/**",
   ".claude/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".codex/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/lean-like-pstack/CONTEXT.md",
   "skills/bee-verifying/SKILL.md",
   "expertise/behavior-acceptance.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "Take each order to use the removed commands out of the sources: skills, expertise, packages/bee (LEADER.md, playbooks, prompts), LEADER.md, the handbook, README, INSTALL, docs/config-reference.md and docs/knowledge. The order before a merge is again `bee test --affected --base <ref>` one time per feature, as in `git show v2.139.0:.bee/LEADER.md`. bee-verifying and bee-verify-upkeep stay as skills that a person starts: they write and correct prose pages that an agent reads and drives, with no `json bee-map`, no due check, no recorded run and no check per behavior. expertise/behavior-acceptance.md becomes a short text on how to observe a behavior, or goes when nothing is left; then remove its index rows and links. Take the `json bee-map` blocks and the rules about them out of the pages of verify-app and of the feature-map example, and remove map-check. The page verify.md of verify-app goes. Knowledge concepts that describe only removed parts go (feature-map-lifecycle, feature-map-plan, verdict-protocol) with their index lines; other concepts lose the sentences. Shorten; add no replacement rule. Then regenerate the copies. At the end `git grep -E 'bee verify|bee verdict|bee-map|acceptance\\.mode|feature_map|map_gaps'` outside history, decisions, backlog and .bee state gives only what the compatibility needs; list those lines. Write no code comment. Work offline. Follow the root LEADER.md for cargo and `bee dev regen` (run it with the program of this checkout; restore .claude/skills changes that are not yours). MACHINE POLICY: remove files by explicit path with git rm or rm, never `rm -rf` or a script that deletes folders, and clean up nothing. Never touch docs/history except this feature and the release manifest, docs/decisions, .bee/cells, .bee/lanes, .bee/*.jsonl. Commit one time on wt/lean-like-pstack with the trailer `cell: lps-3`.",
  "must_haves": {
   "why": "The owner wants bee light like pstack.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer"
   ],
   "truths": [
    "No live text orders bee verify, bee verdict, a map block or a check for each behavior",
    "The skills say that an agent reads a page and drives the product",
    "Rendered copies equal their sources"
   ],
   "artifacts": [
    {
     "path": "skills/bee-verifying/SKILL.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No guard becomes weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test skill_command_refs --test skill_triggers --test pointer_integrity --test knowledge_ratchet --test agents_block_render_parity --test repository_text_rules --test rule_index_parity --test verb_doctrine_home"
 },
 {
  "id": "lps-4",
  "feature": "lean-like-pstack",
  "title": "Prove that the parts are gone and the rest holds",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "lps-1",
   "lps-2",
   "lps-3"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D5",
   "D6",
   "D7"
  ],
  "files": [
   "docs/history/lean-like-pstack/CONTEXT.md"
  ],
  "read_first": [
   "docs/history/lean-like-pstack/CONTEXT.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [
   "bee-principle-subtract-before-you-add",
   "bee-principle-migrate-callers-then-delete"
  ],
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. On the committed candidate run `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` one time. Then, with the program of this checkout in ONE throwaway repo: `bee nav`, `bee verify` and `bee verdict` are unknown; onboard an old project whose config holds acceptance.mode enforce, verify, feature_map and code_nav, whose settings hold the nav-annotate hook and whose page holds a json bee-map block: it loads and the page keeps its bytes; add, claim and cap one cell that holds a `map` key; with commands.test in the config and a changed code file the first merge is refused with WORKTREE_MERGE_FULL_SUITE_MISSING, and after a green `bee test --affected` it passes; a read of .env and a push of a worker are refused. Read the diff against main and name each removed line that belongs to a guard or a door that must stay. Report counts of tests and lines before and after, the seconds of the affected run, and each entry point as passed, failed, missing or skipped. Change no product code and write no test. If a test is red, say if it is red on main too. MACHINE POLICY: remove no folder and clean up nothing.",
  "must_haves": {
   "why": "The owner wants bee light like pstack.",
   "out_of_scope": [
    "a release",
    "a new test, limit or check layer"
   ],
   "truths": [
    "The three commands are unknown",
    "An old project upgrades with no error and no edited page",
    "A merge still needs a green record of bee test",
    "The secret and push guards still refuse"
   ],
   "artifacts": [
    {
     "path": "docs/history/lean-like-pstack/CONTEXT.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D8"
   ],
   "prohibitions": [
    "No guard becomes weaker",
    "No kept test is skipped or made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main"
 }
]
```

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| lps-1 | Remove bee nav and its installer step | see the JSON | — | bee nav is an unknown command and no help, hook, session text or installer names it | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs --test verb_doctrine_home --test knowledge_ratchet --test pointer_integrity --test test_impact_map` |
| lps-2 | Remove bee verify, bee verdict and their doors | see the JSON | lps-1 | bee verify and bee verdict are unknown commands | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test integration_queue_contract --test critical_signatures --test test_impact_map --test skill_command_refs --test verb_doctrine_home && bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| lps-3 | Make the map a prose page in each skill, prompt and document | see the JSON | lps-2 | No live text orders bee verify, bee verdict, a map block or a check for each behavior | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test instruction_laws --test skill_command_refs --test skill_triggers --test pointer_integrity --test knowledge_ratchet --test agents_block_render_parity --test repository_text_rules --test rule_index_parity --test verb_doctrine_home` |
| lps-4 | Prove that the parts are gone and the rest holds | see the JSON | lps-1, lps-2, lps-3 | The three commands are unknown | `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main` |

## Test matrix

| Criterion | Check |
|---|---|
| D1, D2, D3 | Pass when the three commands print `unknown command` and `git grep` finds no live order to run them |
| D6 | Pass when the affected tests are green, a merge with no test record is refused, and a read of `.env` and a worker push are refused |
| D7 | Pass when a project with the old config, hook, cell and page upgrades with exit 0 and the page keeps its bytes |

## Open Questions

(none for these cells)

## Out of scope

A release, `bee deep-verify`, the gates, the cells and the other hooks, the removal of data on disk.
