---
artifact_contract: bee-plan/v2
mode: high-risk
---

# Plan: repair the drift after 2.143.0

## Summary

Claude gets the malware check for package installs that Codex already has. The Codex agent files follow their templates again, because the generator now writes them. Workers open paths that exist, copy commands that work, and read shorter check limits. A closing session gets a reflect command that works at the first try.

Mode: `high-risk` — 2 risk flags: audit-security, public-contracts. The first one is a hard gate.
Why this is the least workflow that protects the work: a guard changes its entry point, so a second person proves that no deny is lost.
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md.
Hats: five of five answered one time on the sketch, before this plan. See `hat-synthesis.md`.

## Requirements (from CONTEXT.md)

- D1: one guard on both runtimes. Cells: rd-1, rd-3
- D2: generated files come from regen. Cells: rd-2, rd-3
- D3: paths resolve. Cells: rd-2, rd-3
- D4: flags are real. Cells: rd-2, rd-3
- D5: short check limits. Cells: rd-2, rd-3
- D6: a reflect example that works. Cells: rd-2, rd-3

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The joined entry has no supply-chain part. | read | packages/bee-rs/crates/bee/src/hooks/combined.rs:42 | &[(Part::Activity, EVERY_TOOL)], |
| 2 | A refusal of any part wins in the join. | read | packages/bee-rs/crates/bee/src/hooks/combined.rs:147 | let refused = replies.iter().any(\|reply\| reply.code == 2); |
| 3 | The guard still runs in a herded pane under this exact name. | read | packages/bee-rs/crates/bee/src/hooks/mod.rs:193 | && name != "supply-chain" |
| 4 | Regen has three steps and no Codex agent step. | read | packages/bee-rs/crates/bee/src/devtools/mod.rs:144 | fn chain() -> [Step; 3] { |
| 5 | A lookup with a hub fallback exists. | read | packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs:755 | const PLANNING_SKILL_DIRS: [&str; 3] = [ |
| 6 | The worker prompt holds the hard path. | read | packages/bee/prompts/worker-cell.md:49 | - skills/bee-swarming/references/execute.md — the full worker contract |
| 7 | The flag error in worker-details.md is a known offender. | read | packages/bee-rs/crates/bee/tests/fixtures/skill_command_refs_allow.txt:6 | skills/bee-swarming/references/worker-details.md :: bee finish --report |
| 8 | Reflect needs three parts. | read | packages/bee-rs/crates/bee/src/verbs/mailbox.rs:888 | let missing: Vec<&str> = [("--wrong", wrong), ("--better", better), ("--fix-at", fix_at)] |

## Discovery

`evaluate` branches on the event, so one part serves both phases. Its `Output` has the three fields of `Reply`. `silent()` would drop its answer.

## Approach

Add one lane to each phase and one render step to regen. Reuse the lookup of `playbook_ref`. Rejected: change `hooks_wiring.rs`, because its other lists serve only programs without `pre-tool`. Rejected: copy the Codex files one time, because the drift comes back.

Waves: rd-1, then rd-2, then rd-3. They share one build folder, and rd-2 generates the copies for all.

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
   "reason": "rd-1 and rd-2 change Rust code and agent texts."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "rd-3 proves the result with the real program."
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
   "reason": "The owner did not approve a release for this job."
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
   "reason": "Independent review is user-invoked."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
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
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-risks",
   "classification": "required",
   "role": "hat-risks",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-value",
   "classification": "required",
   "role": "hat-value",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "High-risk work asks all five seats one time. Done before this plan: see hat-synthesis.md."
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
| A deny is lost in the join | combined.rs | rd-3 sends one payload that two guards refuse |
| A snapshot stays behind | combined.rs, post phase | the part runs after the tool too; the rest is a named limit |
| An older program meets the new template | prompt.rs | an unknown variable makes it use its built-in text |
| A check limit disappears | worker-cell.md | rd-2 maps each clause and rd-3 compares again |

## Shape

rd-1, rd-2, rd-3 in one line.

## Cells — current slice (preview)

```json
[
 {
  "id": "rd-1",
  "feature": "runtime-drift",
  "title": "Run the supply-chain guard in the joined Claude tool hooks",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/hooks/combined.rs",
   "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs",
   "docs/knowledge/areas/hook-runtime/supply-chain-hook.md",
   "docs/knowledge/areas/hook-runtime/catalog-projections-and-activation.md"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/hooks/combined.rs",
   "packages/bee-rs/crates/bee/src/hooks/supply_chain/mod.rs"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "(1) supply_chain/mod.rs: add `pub(crate) fn reply(stdin: &str) -> Reply` that calls evaluate with CurlClient and now_secs and moves code, stdout and stderr into Reply; `run` prints through that same function and hooks::deliver, so one code path makes both answers. evaluate and decide do not change. (2) combined.rs: add Part::SupplyChain with the exact name `supply-chain` and a const SUPPLY_CHAIN_MATCHER = \"Bash\", as its own lane in PreTool (after worker-guard, before activity) and in PostTool. reply() returns Ok(supply_chain::reply(stdin)), never through silent(), which drops the answer. It takes no sessions lock: confirm that record_guard_deny and the cache write take none, and say so in the report. join() does not change. hooks_wiring.rs and the manifests do not change. (3) Knowledge: supply-chain-hook.md `Registration` says that the joined Claude entries run the guard too and names its limits (a snapshot stays when another guard refuses or the command fails; plugin plus settings runs it two times, with the same verdict); B14 in catalog-projections-and-activation.md no longer gives supply-chain as a difference of the plugin manifest. Do not run bee dev regen; rd-2 does. Write prose in ASD-STE100 Simplified Technical English. Add no code comment, no test file and no unit test. Do not run the full suite. One commit on wt/runtime-drift with the cell trailer; no push, no merge. Remove no folder.",
  "must_haves": {
   "why": "A Claude session installs a package that is known malware, and only Codex is stopped.",
   "out_of_scope": [
    "a sweeper for old snapshots",
    "hooks_wiring.rs"
   ],
   "truths": [
    "bee hook pre-tool denies a pinned package with a MAL- advisory with exit 2 and the same reason as bee hook supply-chain",
    "bee hook pre-tool allows a clean install and gives the same additionalContext as bee hook supply-chain",
    "When write-guard and supply-chain both refuse, stderr holds both reasons and the exit code is 2",
    "bee hook post-tool reads and removes the snapshot of the same tool_use_id"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/hooks/combined.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D6",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, limit or test becomes weaker",
    "No file of wt/task-names changes"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test pointer_integrity --test critical_signatures"
 },
 {
  "id": "rd-2",
  "feature": "runtime-drift",
  "title": "Repair the drifted agent texts and render the Codex agents in regen",
  "lane": "high-risk",
  "role": "code",
  "status": "open",
  "deps": [
   "rd-1"
  ],
  "decisions": [
   "D2",
   "D3",
   "D4",
   "D5",
   "D6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/devtools/**",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee/prompts/worker-cell.md",
   "packages/bee/prompts/reviewer.md",
   "packages/bee/AGENTS.block.md",
   "skills/bee-swarming/references/worker-details.md",
   "skills/bee-herding/references/spawn-proof.md",
   "packages/bee-rs/crates/bee/tests/fixtures/skill_command_refs_allow.txt",
   "docs/knowledge/**",
   ".codex/agents/**",
   ".bee/bin/prompts/**",
   ".bee/onboarding.json",
   ".agents/skills/**",
   ".claude/skills/**",
   ".claude/agents/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   "AGENTS.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/devtools/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "packages/bee/prompts/worker-cell.md",
   "skills/bee-herding/references/spawn-proof.md"
  ],
  "affects_skills": [
   "skills/bee-swarming/references/worker-details.md",
   "skills/bee-herding/references/spawn-proof.md"
  ],
  "affects_specs": [],
  "skills": [],
  "behavior_change": true,
  "regen_obligation_ack": "wave-barrier",
  "action": "(1) D2: a small module devtools/codex_agents.rs renders .codex/agents/<name>.toml from each packages/bee/agents/*.md.tmpl: keys name, description, developer_instructions, in that order and in the byte form of the present files (bee-guard.toml is already equal and must stay byte-identical). Use textutil::split_frontmatter. Refuse a body that holds a backslash or three double quotes rather than write broken TOML; escape the description as a TOML basic string. Write only when the bytes differ. Add it to the regen chain after render-skill-trees and before onboard, so the chain has four steps; correct the texts that say three steps, also in registry_payload.json and its source. It runs only in the bee source checkout. (2) D3: generalise the lookup behind playbook_ref in orient.rs into one shared helper that takes the skill, the file and an ordered list of roots; playbook_ref keeps its result. In prepare.rs give prompt_body_for the runtime and fill a new variable `execute_contract`: search the tree where the worker works (worktree when there is one, else root) for bee-swarming/references/execute.md in `skills`, then the skill folder of the runtime (.claude/skills for claude, .agents/skills for codex, pi and agy), then the other of the two; print a path relative to that tree. When the worktree has none, try the control root and print an absolute path. When nothing is found, print: skill bee-swarming: references/execute.md — load bee-swarming with skill_get and open this file under its local.path; when that does not open it, go on from this prompt. Declare the variable in supported_vars_for; render-prompt needs nothing more. In worker-cell.md replace `skills/bee-swarming/references/execute.md` with {{execute_contract}} on the same line. In reviewer.md change `follow review.md` to `follow .bee/expertise/review.md`. (3) D4: worker-details.md: the command `finish` in `Expanded Commands` becomes `cells finish`, because `finish` alone does not declare --report or --deviation; remove the line `skills/bee-swarming/references/worker-details.md :: bee finish --report` from the allowlist fixture. spawn-proof.md teardown: the command loses `--force`; above the block or below it add a short quoted note in the style of the `--ratio` note: recorded as run with `--force`, that flag is retired, the plain command refuses a tree with unsaved work and that refusal is the reason to look. Leave the observed result line as history. (4) D5: replace the seven bullets under `Check limits` in worker-cell.md with these six, and keep the header line as it is:\n- One smallest reliable check for each product criterion, then stop. Reuse the project's feature map, drivers, applicable contracts and evidence that still holds; run again only what changed, failed or is missing. A successful command alone proves no user outcome.\n- The action, a brief, a notes file, a truth or a plan line adds, deepens or widens a check only when you can quote the user, the PRD, a mandatory project rule or CI asking for that same check; a criterion about the same subject is no quote. Search the whole request or PRD and the project rules before you leave an order out, then name it as not run in `deviations`. A check of the test itself proves no product criterion.\n- High risk and an independent check do not widen the scope. Use one folder or project again.\n- A failure blocks only when it breaks a criterion in its own words, a credible path leads to a material effect, or a safety boundary is exposed. Do not search for rare cases; leave a speculative case, or a rare, small, reversible one, out of the result unless required. After a repair, check the effect that was seen and what the repair touches, not its variants.\n- Never drop a check that those sources or `bee test --affected` require, even for a rare trigger. Protect data, permissions and irreversible actions also when failure is rare: prove that boundary one time, in a safe place.\n- Require no new unit tests, routine integration tests, coverage quotas or new E2E file per change, unless the user or a project rule asks; a rule for unit tests or a TDD flow is binding. Never silently remove tests, weaken assertions or relax CI. Report missing evidence and skipped entry points.\nMap each old clause to its bullet in the report; restore a clause that has no home. (5) D6: in packages/bee/AGENTS.block.md replace the line `A closing session answers for its cells ...` with: - A closing session answers for its capped cells before `bee close`; put your cell ids in place of `auth-3`. A mistake: `.bee/bin/bee mailbox reflect --cell auth-3 --wrong \"The cap named the wrong test file\" --better \"Read the verify line of the cell first\" --fix-at check` (`--fix-at`: `architecture`, `check`, `doctrine` or `none`). No mistake: `.bee/bin/bee mailbox reflect --cell auth-3,auth-4 --no-mistakes`. Never run reflect to try it out: it writes a real entry. (6) Knowledge: repo-local-guardrails.md line 141 now says that regen renders the Codex profiles; prompt-files-and-learned-context.md gets one line on execute_contract. (7) Generate with `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`, run it a second time and compare `git status --porcelain` and `git diff | sha256sum` of both runs. Commit under .claude/skills only files that git tracks and that this change needs; restore the others by explicit path with `git restore`, and leave untracked ones uncommitted. Write prose in ASD-STE100 Simplified Technical English. Add no code comment, no test file and no unit test. Do not run the full suite. One commit on wt/runtime-drift with the cell trailer; no push, no merge. Remove no folder.",
  "must_haves": {
   "why": "An agent opens a path that does not exist, runs a flag that the CLI refuses, or loses a turn at close.",
   "out_of_scope": [
    "other hard paths in skill texts: name them in found",
    "the hat rules and the tester rule"
   ],
   "truths": [
    "bee dev regen writes the six Codex agent files from their templates and a second run changes nothing",
    "A prepared worker prompt for claude and for codex names an execute.md path that opens in the checkout and in an installed project",
    "worker-details.md names the command `cells finish`, and spawn-proof.md removes the worktree without --force",
    "Check limits has six bullets and every old limit has a home",
    "The reflect example in AGENTS.md is accepted by the validator as printed"
   ],
   "artifacts": [
    {
     "path": "packages/bee/prompts/worker-cell.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D6",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, limit or test becomes weaker",
    "No file of wt/task-names changes"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs --test agents_block_render_parity --test pointer_integrity --test agent_text_unhobbled --test instruction_laws --test rule_index_parity --test verb_doctrine_home --test knowledge_ratchet"
 },
 {
  "id": "rd-3",
  "feature": "runtime-drift",
  "title": "Prove equal verdicts, resolved paths and a stable regen",
  "lane": "high-risk",
  "role": "test",
  "status": "open",
  "deps": [
   "rd-1",
   "rd-2"
  ],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6"
  ],
  "files": [
   "docs/history/runtime-drift/delivery.md"
  ],
  "read_first": [
   "docs/history/runtime-drift/CONTEXT.md",
   "docs/history/runtime-drift/hat-synthesis.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "behavior_change": false,
  "regen_obligation_ack": "wave-barrier",
  "action": "You did not write the code. Build the program of this checkout. Use ONE tiny throwaway project under .bee/tmp/rd-proof (git init, onboarded with this program); copy no repo, history or cache. Never run an install: the package commands exist only as text inside hook JSON on stdin. Send no OSV request to the internet: point BEE_SUPPLY_CHAIN_OSV_BASE at a local fake that answers from a fixed table, or seed .bee/cache/supply-chain-osv.json. (a) D1: send the same PreToolUse payload to `hook pre-tool` and `hook supply-chain` for: a pinned package with a MAL- id (deny), a clean pinned package (allow), an unpinned one with a MAL- id (allow with note), a command that installs nothing (silence), OSV not reachable (allow with note), guards.supply_chain off. Compare exit code, reason and additionalContext. Send one payload that write-guard also refuses, and see both reasons once and exit 2. Repeat the deny with BEE_HERDING_WORKER=1. Run the wired command of .claude/settings.json one time with the deny payload. See that post-tool removes the snapshot. (b) D3: prepare a claude and a codex worker prompt in this checkout and in the throwaway project, and open the path that each prints; one time with the skill folder absent, by moving it aside inside the throwaway project. Do not claim or dispatch a real cell of this repo: use a cell of the throwaway project. (c) D4: `bee cells finish --help` declares --report and --deviation, `bee finish` does not; in a tiny git worktree of the throwaway project the plain `git worktree remove` works when clean and refuses when a file is unsaved. (d) D5: compare the seven old bullets with the six new ones clause by clause. (e) D6: run both reflect examples exactly as printed, only inside the throwaway project with its own store, and see that `bee close` there no longer asks for the answer, if this is cheap; else show the validator accepts them and say what is open. Never write to the mailbox of this repo. (f) D2: compare the six TOML files with their templates, then run regen one time and see no change. Then run `bee test --affected --base main` one time with this program. If a check is red, look if it is red on main too. Compare the diff with main and name each changed source line outside D1 to D6. Change no product code and add no test. Write docs/history/runtime-drift/delivery.md in ASD-STE100 English: each step with its command and output line, and what is not proven. Keep each script under about one minute and run independent steps side by side. Remove no folder; report the path of the throwaway project. Commit delivery.md one time with the cell trailer.",
  "must_haves": {
   "why": "The writer of the code does not accept the work, and no existing check covers the joined verdict.",
   "out_of_scope": [
    "a new test file",
    "a full suite run"
   ],
   "truths": [
    "Each pass criterion of CONTEXT.md has a command and its output, or is named as not proven",
    "The affected checks pass on the candidate, or each red one is named with its state on main"
   ],
   "artifacts": [
    {
     "path": "docs/history/runtime-drift/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D6",
    "hat-synthesis.md"
   ],
   "prohibitions": [
    "No guard, limit or test becomes weaker",
    "No file of wt/task-names changes"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --affected --base main"
 }
]
```
