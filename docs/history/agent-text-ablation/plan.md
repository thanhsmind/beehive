---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Agent text ablation

## Summary

Programs refuse three faults that only text forbids today. Dead copies of text go away. Then nine blinded runs decide about the rest, by a rule that is fixed first.

Mode: `standard` — 2 risk flags: covered-contract-change, multi-domain.
Why this is the least workflow that protects the work: three code cells, three text cells and one tester; the evaluation runs outside the tree.
Playbook: skills/bee-planning/playbooks/refactor/refactoring.md.
architect skipped: each guard is one function in a file that exists or one test file.
tutorial skipped: no new command.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: ata-1, ata-2, ata-3
- D2: see CONTEXT.md. Cells: ata-1, ata-3
- D3: see CONTEXT.md. Cells: ata-2, ata-4
- D4: see CONTEXT.md. The evaluation, outside the tree
- D5: see CONTEXT.md. The evaluation, outside the tree. Cells: ata-4, ata-6, ata-3
- D6: see CONTEXT.md. The evaluation, outside the tree
- D7: see CONTEXT.md. Cells: ata-1
- D8: see CONTEXT.md. The report

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The build step watches the variable of the shared folder. | read | packages/bee-rs/crates/bee/build.rs:55 | CARGO_TARGET_DIR |
| 2 | A size limit on instruction text is forbidden. | read | packages/bee-rs/crates/bee/tests/instruction_laws.rs:592 | fn no_size_ceiling_on_instruction_text_survives_in_any_shipped_tooling_tree() { |

## Discovery

- The machine sets CARGO_TARGET_DIR for all checkouts. CI does not set it, and scripts/install.sh sets a folder inside the repository.
- Nine creation logs hold 57 KB in skills and ship in four more trees.

## Approach

Refuse at the place where the fault starts. Rejected: a lint that searches prompts for words, because it checks text with text.

## Waves

ata-1, then ata-2. After the evaluation: ata-4, then ata-5 and ata-6, then ata-7, which repairs what the tester found, then ata-3.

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
   "reason": "ata-1, ata-5, ata-7"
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
   "reason": "ata-3"
  },
  {
   "stage": "agent-prompts",
   "classification": "required",
   "role": "docs",
   "reason": "ata-2, ata-4, ata-6"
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
   "stage": "advisor-check",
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

| Component | Risk | Lands in | Proof |
|---|---|---|---|
| build.rs | MEDIUM | ata-1 | three env cases: shared, inside the repository, unset |

## Shape

Two slices. ata-1 and ata-2 came before the evaluation. ata-4 to ata-7 and ata-3 are the second slice, after the result: C stays, B gains 0.25 and A gains -0.25 points.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ata-1 | Refuse stale builds, empty test runs and stray agent text with programs | packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs, packages/bee-rs/crates/bee/tests/repository_text_rules.rs, packages/bee-rs/crates/bee/build.rs | — | A plain cargo build with a shared CARGO_TARGET_DIR outside the repository stops and names own-profile.sh | bash scripts/tests/own-profile-guards.sh |
| ata-2 | Move creation logs out of every skill tree and delete the second copy of the root rules | skills/*, docs/history/skill-creation-logs/*, .claude/skills/* | ata-1 | No skill tree holds a creation log | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check && .bee/bin/bee dev release-manifest --check |
| ata-4 | Remove the text that failed the registered rule | packages/bee/AGENTS.block.md, packages/bee/LEADER.md, packages/bee/playbooks/leader-detail.md | ata-2 | AGENTS.md is the minimal root of the evaluation plus the one line that a test pins | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml --no-fail-fast -p bee && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json |
| ata-5 | Refuse a repeated sentence and a dead pointer in the leader text | packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs, scripts/tests/own-profile-guards.sh | ata-4 | A sentence that is in both leader files turns a test red | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface |
| ata-6 | Delete two pointer stubs that only their own target names | docs/specs/porcelain.md, docs/specs/prompt-files.md, docs/knowledge/areas/rust-runtime/command-surface.md | ata-2 | The two pointer stubs are gone and no live file points at them | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test specs_fence --test pointer_integrity --test knowledge_ratchet |
| ata-7 | Repair the citations of removed root rules and refuse new ones | packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs, packages/bee/prompts/peer-boot.md, docs/knowledge/areas/bee-herding/thin-peer-boot.md | ata-4, ata-5 | A citation of a missing root section turns a test red | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json |
| ata-3 | Prove each guard red and green on the built program | scripts/tests/own-profile-guards.sh | ata-1, ata-2, ata-4, ata-5, ata-6, ata-7 | Each guard has a red and a green observation with output | bash scripts/tests/own-profile-guards.sh |

```json
[
 {
  "id": "ata-1",
  "feature": "agent-text-ablation",
  "title": "Refuse stale builds, empty test runs and stray agent text with programs",
  "lane": "standard",
  "role": "code",
  "status": "open",
  "deps": [],
  "decisions": [
   "D2",
   "D7",
   "2274227c-6c7a-457b-9480-df07e500ecf9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "packages/bee-rs/crates/bee/build.rs",
   "scripts/own-profile.sh",
   "scripts/tests/own-profile-guards.sh",
   "docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "packages/bee-rs/crates/bee/build.rs",
   "scripts/own-profile.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Three guards. (1) build.rs: when the env CARGO_TARGET_DIR is set, points outside the repository root, and OUT_DIR has no path part that starts with wt-, stop the build with a message that names `bash scripts/own-profile.sh cargo <verb>`. A CARGO_TARGET_DIR inside the repository (scripts/install.sh) and an unset one (CI) must still build. Add rerun-if-env-changed. Let own-profile.sh also accept the verb check. Check scripts/codex-parity-canary.sh line 23: it must still work. (2) own-profile.sh: a `test` call that names a filter (a word after `--` that does not start with a dash, or a free word before `--` that is not the value of a flag) and runs zero tests in total exits 1 with a clear line; a test call with no filter keeps its exit code; the output of cargo still streams. (3) agent_context_surface.rs, with pure detector functions and one negative control for each: (a) every tracked file with a name that an agent runtime loads by itself (CLAUDE.md, CLAUDE.local.md, AGENTS.md, AGENTS.override.md, GEMINI.md, LLM.md, .cursorrules, .windsurfrules, copilot-instructions.md, any *.mdc) is on a short list in the test, and the list has no stale entry; (b) no skill tree (skills, .claude/skills, .agents/skills, .claude-plugin/skills, .codex-plugin/skills) has a tracked CREATION-LOG*.md; (c) no paragraph of 160 or more characters is the same, after folding white space, in two hand-written agent files (AGENTS.block.md, packages/bee/LEADER.md, LEADER.md, packages/bee/playbooks, packages/bee/prompts, skills without CREATION-LOG), code fences left out; pairs that exist today go in a list with a reason and a stale check. Case (b) and LLM.md are red until ata-2 lands: write them so, and report that. Change the pattern concept to signature_kind and evidence that the critical_signatures test accepts, now that a guard exists. Do not touch .bee/config.json: another feature holds it. scripts/tests/own-profile-guards.sh drives (1) and (2) with a tiny crate in a mktemp folder and a stub, in under a minute.",
  "must_haves": {
   "why": "Agents obey these rules today only when they read a paragraph; a program can refuse the fault.",
   "out_of_scope": [
    "Changes to the write guard",
    "A size limit on instruction text: instruction_laws.rs forbids it"
   ],
   "truths": [
    "A plain cargo build with a shared CARGO_TARGET_DIR outside the repository stops and names own-profile.sh",
    "A filtered test run that runs zero tests exits 1 through own-profile.sh",
    "A stray rule file, a shipped creation log and a copied paragraph each turn a test red"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/tests/own-profile-guards.sh"
 },
 {
  "id": "ata-2",
  "feature": "agent-text-ablation",
  "title": "Move creation logs out of every skill tree and delete the second copy of the root rules",
  "lane": "standard",
  "role": "docs",
  "status": "open",
  "deps": [
   "ata-1"
  ],
  "decisions": [
   "D3"
  ],
  "files": [
   "skills/*",
   "docs/history/skill-creation-logs/*",
   ".claude/skills/*",
   ".agents/skills/*",
   ".claude-plugin/skills/*",
   ".codex-plugin/skills/*",
   "LLM.md",
   "README.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "LLM.md",
   "README.md",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "git mv each skills/<name>/CREATION-LOG.md to docs/history/skill-creation-logs/<name>.md. Change skills/bee-writing-skills so a new log goes there. Delete LLM.md after a check that each of its rules lives in AGENTS.md, .bee/LEADER.md or a program; repair its references. Run bee dev regen through own-profile.sh so the copies follow.",
  "must_haves": {
   "why": "The logs are human records that ship five times, and LLM.md repeats the root rules.",
   "out_of_scope": [
    "Any text that waits for the evaluation"
   ],
   "truths": [
    "No skill tree holds a creation log",
    "The nine logs are byte-equal in docs/history/skill-creation-logs",
    "LLM.md is gone and no live file points at it"
   ],
   "artifacts": [
    {
     "path": "skills/*",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check && .bee/bin/bee dev release-manifest --check"
 },
 {
  "id": "ata-4",
  "feature": "agent-text-ablation",
  "title": "Remove the text that failed the registered rule",
  "lane": "standard",
  "role": "docs",
  "status": "open",
  "deps": [
   "ata-2"
  ],
  "decisions": [
   "D3",
   "D5"
  ],
  "files": [
   "packages/bee/AGENTS.block.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   "AGENTS.md",
   "CLAUDE.md",
   "LEADER.md",
   ".bee/LEADER.md",
   ".bee/playbooks/leader-detail.md",
   "skills/bee-recall/SKILL.md",
   "skills/bee-reflect/SKILL.md",
   ".claude/skills/*",
   ".agents/skills/*",
   ".claude-plugin/skills/*",
   ".codex-plugin/skills/*",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "packages/bee/AGENTS.block.md",
   "packages/bee/LEADER.md",
   "packages/bee/playbooks/leader-detail.md",
   "AGENTS.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The evaluation is done and the minimal root stays. Remove the text that points 1 to 8 of docs/history/agent-text-ablation/prereg-removal.md list, point by point, and nothing else. Point 9 is cell ata-6. Edit sources only; then run bee dev regen through own-profile.sh so the copies follow, and restore .claude/skills folders that regen adds and git does not track. A pinned test that turns red wins over a removal: put that one sentence back and report it. Do not change a test.",
  "must_haves": {
   "why": "The nine runs gave no gain of two points for this text, so by the rule it goes.",
   "out_of_scope": [
    "Shipped features, guards, permissions and human records",
    "A claim that no program checks and that LEADER.md does not say: it stays"
   ],
   "truths": [
    "AGENTS.md is the minimal root of the evaluation plus the one line that a test pins",
    "leader-detail.md holds only what LEADER.md does not say",
    "bee-recall and bee-reflect start only when the user names them"
   ],
   "artifacts": [
    {
     "path": "packages/bee/AGENTS.block.md",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml --no-fail-fast -p bee && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json"
 },
 {
  "id": "ata-5",
  "feature": "agent-text-ablation",
  "title": "Refuse a repeated sentence and a dead pointer in the leader text",
  "lane": "standard",
  "role": "code",
  "status": "open",
  "deps": [
   "ata-4"
  ],
  "decisions": [
   "D2",
   "D7",
   "2274227c-6c7a-457b-9480-df07e500ecf9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "scripts/tests/own-profile-guards.sh"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "scripts/tests/own-profile-guards.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Two guards in agent_context_surface/mod.rs, each a pure detector function with one negative control. (1) A sentence of 60 or more characters, after folding of white space, case and list marks, that is in both packages/bee/LEADER.md and packages/bee/playbooks/leader-detail.md is a fault; name the sentence. Code fences do not count. (2) Each pointer `leader-detail` + section sign + name in LEADER.md names a heading of leader-detail.md, also when the pointer wraps over a line end, and each heading of leader-detail.md has a pointer or a line that starts with `Read when:`. Also delete the EXIT trap with rm -rf in scripts/tests/own-profile-guards.sh: the machine policy forbids a folder delete in a script. Print the scratch folder at the end instead.",
  "must_haves": {
   "why": "The detail file repeated a third of the short file, and only a reader could see it.",
   "out_of_scope": [
    "A size limit on instruction text",
    "Changes to the leader text"
   ],
   "truths": [
    "A sentence that is in both leader files turns a test red",
    "A pointer to a missing section turns a test red",
    "The guard script deletes no folder"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface"
 },
 {
  "id": "ata-6",
  "feature": "agent-text-ablation",
  "title": "Delete two pointer stubs that only their own target names",
  "lane": "standard",
  "role": "docs",
  "status": "open",
  "deps": [
   "ata-2"
  ],
  "decisions": [
   "D5"
  ],
  "files": [
   "docs/specs/porcelain.md",
   "docs/specs/prompt-files.md",
   "docs/knowledge/areas/rust-runtime/command-surface.md",
   "docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "docs/specs/porcelain.md",
   "docs/specs/prompt-files.md",
   "docs/knowledge/areas/rust-runtime/command-surface.md",
   "docs/knowledge/areas/rust-runtime/prompt-files-and-learned-context.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Point 9 of docs/history/agent-text-ablation/prereg-removal.md. Delete docs/specs/porcelain.md and docs/specs/prompt-files.md. Remove the lines and the source entries of the two knowledge concepts that name them. History files and plans/ stay as they are. Change nothing else.",
  "must_haves": {
   "why": "Two files that hold only a pointer cost a read and give no fact.",
   "out_of_scope": [
    "Other stubs",
    "Other knowledge"
   ],
   "truths": [
    "The two pointer stubs are gone and no live file points at them"
   ],
   "artifacts": [
    {
     "path": "docs/specs/porcelain.md",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test specs_fence --test pointer_integrity --test knowledge_ratchet"
 },
 {
  "id": "ata-7",
  "feature": "agent-text-ablation",
  "title": "Repair the citations of removed root rules and refuse new ones",
  "lane": "standard",
  "role": "code",
  "status": "open",
  "deps": [
   "ata-4",
   "ata-5"
  ],
  "decisions": [
   "D2",
   "D7",
   "2274227c-6c7a-457b-9480-df07e500ecf9",
   "2086ea24-2179-4fe7-b812-80839da3a5a9"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "packages/bee/prompts/peer-boot.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "skills/bee-researching/references/port-protocol.md",
   "expertise/review.md",
   "skills/bee-swarming/references/swarming-reference.md",
   "skills/bee-planning/references/cells.md",
   "skills/bee-hive/references/scout-and-ticks.md",
   "skills/bee-herdr/SKILL.md",
   "skills/bee-wayfinding/references/wayfinding-reference.md",
   ".bee/expertise/*",
   ".claude/skills/*",
   ".agents/skills/*",
   ".claude-plugin/skills/*",
   ".codex-plugin/skills/*",
   "docs/history/codex-harness-hardening/release-manifest.json",
   ".bee/onboarding.json"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
   "packages/bee/prompts/peer-boot.md",
   "docs/knowledge/areas/bee-herding/thin-peer-boot.md",
   "skills/bee-researching/references/port-protocol.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "The root file is short now, and some live files cite rules that it no longer has. (1) Guard in agent_context_surface/mod.rs, a pure detector with one negative control: in packages/bee/prompts, packages/bee/playbooks, packages/bee/LEADER.md, skills and expertise, each quoted name that a text cites right after AGENTS.md, in the forms `AGENTS.md` (\"Name\", \"Name\") and (AGENTS.md, \"Name\"), also over a line end, is text of AGENTS.md. The message names the file and the quoted name. (2) Repair what it finds, and also these: peer-boot.md line 8 and thin-peer-boot.md line 55 say that AGENTS.md holds the rules for search tools, comments and secrets; let the prompt say only what is true: read AGENTS.md first, it holds the short rules of this project. port-protocol.md line 88 cites Guardrails; keep the rule in full there and drop the citation. Citations of worktree exemptions, the dispatch door, the relation flag, the environment-fact check, Judgment and deviation, Done means done, and Prove, then say so point to .bee/LEADER.md, where that text is; check each one there. Change no rule. Run bee dev regen through own-profile.sh so the copies follow. Code files that name AGENTS.md in a comment stay.",
  "must_haves": {
   "why": "The tester found prompts that point at removed text.",
   "out_of_scope": [
    "Restoring a removed rule",
    "History files",
    "Rust comments"
   ],
   "truths": [
    "A citation of a missing root section turns a test red",
    "No live prompt, skill or guide sends an agent to a rule that AGENTS.md no longer has"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/tests/agent_context_surface/mod.rs",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules -- agent_context_surface && .bee/bin/bee dev release-manifest --check && .bee/bin/bee onboard --repo-root . --json"
 },
 {
  "id": "ata-3",
  "feature": "agent-text-ablation",
  "title": "Prove each guard red and green on the built program",
  "lane": "standard",
  "role": "test",
  "status": "open",
  "deps": [
   "ata-1",
   "ata-2",
   "ata-4",
   "ata-5",
   "ata-6",
   "ata-7"
  ],
  "decisions": [
   "D2",
   "D5",
   "2274227c-6c7a-457b-9480-df07e500ecf9",
   "2086ea24-2179-4fe7-b812-80839da3a5a9",
   "bb10698a-2809-46a8-a815-29596118c343"
  ],
  "files": [
   "scripts/tests/own-profile-guards.sh"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "scripts/tests/own-profile-guards.sh"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Drive the affected paths on the candidate. (1) Each guard with a fault and without one, in a scratch copy: a build with a shared folder, a filtered run with zero tests, a stray rule file, a creation log in a skill tree, a copied paragraph, a repeated leader sentence, a dead leader pointer. (2) Read each removed sentence of commit ata-4 with git show, and name each one that no program checks and that no other live file says. (3) Run bee test --affected against base b77249fe223791796398e2ad93f83c7170843185 and bash .bee/verify/verify-app/control-bee smoke. Edit no product code and never delete a folder tree.",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "New guards"
   ],
   "truths": [
    "Each guard has a red and a green observation with output",
    "Each removed rule has a home or is named as lost"
   ],
   "artifacts": [
    {
     "path": "scripts/tests/own-profile-guards.sh",
     "substantive": "the behavior of the truths"
    }
   ],
   "key_links": [],
   "prohibitions": [
    "Write no code comment.",
    "Change no existing test.",
    "Never set CARGO_TARGET_DIR in a command that builds this checkout."
   ]
  },
  "verify": "bash scripts/tests/own-profile-guards.sh"
 }
]
```

## Test matrix

Each guard: one fault that turns it red, one clean case that stays green.

## Open Questions

(none)

## Out of scope

Merge, push, release, installed projects, the files of feature-map-dev.
