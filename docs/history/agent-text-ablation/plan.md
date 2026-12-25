---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: Agent text ablation

## Summary

Programs refuse three faults that only text forbids today. Dead copies of text go away. Then nine blinded runs decide about the rest, by a rule that is fixed first.

Mode: `standard` — 2 risk flags: covered-contract-change, multi-domain.
Why this is the least workflow that protects the work: one code cell, one text cell and one tester; the evaluation runs outside the tree.
Playbook: skills/bee-planning/playbooks/refactor.md.
architect skipped: each guard is one function in a file that exists or one test file.
tutorial skipped: no new command.

## Requirements (from CONTEXT.md)

- D1: see CONTEXT.md. Cells: ata-1, ata-2, ata-3
- D2: see CONTEXT.md. Cells: ata-1, ata-3
- D3: see CONTEXT.md. Cells: ata-2
- D4: see CONTEXT.md. The evaluation, outside the tree
- D5: see CONTEXT.md. The evaluation, outside the tree
- D6: see CONTEXT.md. The evaluation, outside the tree
- D7: see CONTEXT.md. Cells: ata-1
- D8: see CONTEXT.md. The report

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | No guard stops a plain cargo call in a shared target folder. | read | docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md:18 | signature_kind: unguarded |
| 2 | A size limit on instruction text is forbidden. | read | packages/bee-rs/crates/bee/tests/instruction_laws.rs:592 | fn no_size_ceiling_on_instruction_text_survives_in_any_shipped_tooling_tree() { |

## Discovery

- The machine sets CARGO_TARGET_DIR for all checkouts. CI does not set it, and scripts/install.sh sets a folder inside the repository.
- Nine creation logs hold 57 KB in skills and ship in four more trees.

## Approach

Refuse at the place where the fault starts. Rejected: a lint that searches prompts for words, because it checks text with text.

## Waves

ata-1, then ata-2, then ata-3.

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
   "reason": "ata-1"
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
   "reason": "ata-2"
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

One slice. The removal after the evaluation is a second slice.

## Cells — current slice (preview)

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| ata-1 | Refuse stale builds, empty test runs and stray agent text with programs | packages/bee-rs/crates/bee/tests/agent_context_surface.rs, packages/bee-rs/crates/bee/build.rs, scripts/own-profile.sh | — | A plain cargo build with a shared CARGO_TARGET_DIR outside the repository stops and names own-profile.sh | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_context_surface |
| ata-2 | Move creation logs out of every skill tree and delete the second copy of the root rules | skills/*, docs/history/skill-creation-logs/*, .claude/skills/* | ata-1 | No skill tree holds a creation log | bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_context_surface && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check && .bee/bin/bee dev release-manifest --check |
| ata-3 | Prove each guard red and green on the built program | scripts/tests/own-profile-guards.sh | ata-1, ata-2 | Each guard has a red and a green observation with output | bash scripts/tests/own-profile-guards.sh |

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
   "packages/bee-rs/crates/bee/tests/agent_context_surface.rs",
   "packages/bee-rs/crates/bee/build.rs",
   "scripts/own-profile.sh",
   "scripts/tests/own-profile-guards.sh",
   "docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md",
   ".bee/config.json"
  ],
  "read_first": [
   "docs/history/agent-text-ablation/CONTEXT.md",
   "packages/bee-rs/crates/bee/build.rs",
   "scripts/own-profile.sh",
   "scripts/tests/own-profile-guards.sh",
   "docs/knowledge/patterns/20261224-a-shared-cargo-target-dir-runs-another-checkouts-program.md"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "action": "Three guards. (1) build.rs: when the env CARGO_TARGET_DIR is set, points outside the repository root, and OUT_DIR has no path part that starts with wt-, stop the build with a message that names `bash scripts/own-profile.sh cargo <verb>`. A CARGO_TARGET_DIR inside the repository (scripts/install.sh) and an unset one (CI) must still build. Add rerun-if-env-changed. Let own-profile.sh also accept the verb check. Check scripts/codex-parity-canary.sh line 23: it must still work. (2) own-profile.sh: a `test` call that names a filter (a word after `--` that does not start with a dash, or a free word before `--` that is not the value of a flag) and runs zero tests in total exits 1 with a clear line; a test call with no filter keeps its exit code; the output of cargo still streams. (3) agent_context_surface.rs, with pure detector functions and one negative control for each: (a) every tracked file with a name that an agent runtime loads by itself (CLAUDE.md, CLAUDE.local.md, AGENTS.md, AGENTS.override.md, GEMINI.md, LLM.md, .cursorrules, .windsurfrules, copilot-instructions.md, any *.mdc) is on a short list in the test, and the list has no stale entry; (b) no skill tree (skills, .claude/skills, .agents/skills, .claude-plugin/skills, .codex-plugin/skills) has a tracked CREATION-LOG*.md; (c) no paragraph of 160 or more characters is the same, after folding white space, in two hand-written agent files (AGENTS.block.md, packages/bee/LEADER.md, LEADER.md, packages/bee/playbooks, packages/bee/prompts, skills without CREATION-LOG), code fences left out; pairs that exist today go in a list with a reason and a stale check. Case (b) and LLM.md are red until ata-2 lands: write them so, and report that. Change the pattern concept to signature_kind and evidence that the critical_signatures test accepts, now that a guard exists. Add the new test target to test_impact.always in .bee/config.json in the form of its neighbours. scripts/tests/own-profile-guards.sh drives (1) and (2) with a tiny crate in a mktemp folder and a stub, in under a minute.",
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
     "path": "packages/bee-rs/crates/bee/tests/agent_context_surface.rs",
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
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_context_surface"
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
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test agent_context_surface && bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev release-manifest --check && .bee/bin/bee dev release-manifest --check"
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
   "ata-2"
  ],
  "decisions": [
   "D2"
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
  "action": "Drive the affected paths on the candidate: each guard with a fault and without one, in a scratch copy. Run bee test --affected. Edit no product code.",
  "must_haves": {
   "why": "A code cell never certifies itself.",
   "out_of_scope": [
    "New guards"
   ],
   "truths": [
    "Each guard has a red and a green observation with output"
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
