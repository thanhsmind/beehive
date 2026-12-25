---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: ci-green-rust-1101

## Summary

The two GitHub runs of main can be green again, with no change of behavior.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: one test changes, the lint repair is the finished commit of cell bac-1 of behavior-acceptance, and a second worker checks both.

## Requirements (from CONTEXT.md)

- CI and Windows are green for the branch commit.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | CI takes the newest stable Rust | read | .github/workflows/ci.yml:52 | `dtolnay/rust-toolchain@stable` |
| 2 | The test expects a slash path | read | packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs:13428 | `/.bee/bin/bee' principle show` |

## Cells — current slice (preview)

```json
[
 {
  "feature": "ci-green-rust-1101",
  "lane": "small",
  "decisions": [
   "00967a93-511b-46bb-8b0e-f06e9bef8623"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verbs::drivers::",
  "regen_obligation_ack": "wave-barrier",
  "id": "crr-1",
  "title": "Make the prompt path test pass on Windows",
  "role": "code",
  "deps": [],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs",
   "docs/history/ci-green-rust-1101/CONTEXT.md"
  ],
  "action": "One repair, no change of behavior. The test a_principles_arm_cell_prompt_carries_the_class_principles in drivers/tests.rs expects \"/.bee/bin/bee\", but on Windows the path has a backslash. Build the expected path the way the product does (join on the root path), as the contract of the decision says, and keep the whole command in the check: principle show <id> --cell c-1. Change no product text. Write no code comments. Never push.",
  "must_haves": {
   "truths": [
    "The prompt test expects the path of the platform and still checks the whole command"
   ],
   "why": "Windows is red on main.",
   "prohibitions": [
    "No allow attribute",
    "No code comment",
    "No assertion weakened",
    "No change of behavior"
   ],
   "out_of_scope": []
  },
  "behavior_change": false
 },
 {
  "feature": "ci-green-rust-1101",
  "lane": "small",
  "decisions": [
   "00967a93-511b-46bb-8b0e-f06e9bef8623"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- scores:: verbs::report_context:: verbs::report_scores:: verbs::supervisor:: verbs::drivers::",
  "regen_obligation_ack": "wave-barrier",
  "id": "crr-2",
  "title": "Check the CI repair independently",
  "role": "test",
  "deps": [
   "crr-1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/scores.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_context.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_scores.rs",
   "packages/bee-rs/crates/bee/src/verbs/supervisor.rs",
   "packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs",
   "docs/history/ci-green-rust-1101/CONTEXT.md"
  ],
  "action": "You did not write the change. Read CONTEXT.md, then the diff of crr-1 and of the commit that carries the trailer of cell bac-1. Check that each lint line of that commit gives the same value as before, also when the condition is false (zero counts), that the prompt test fails when the command or the path is wrong, and that its expected path is right for a Windows root such as C:\\x. Look for another test of the principles feature (drivers/tests.rs, principle_group.rs, tests/worker_skills_block.rs, tests/knowledge_outcomes.rs) that expects a slash path or a unix tool and can fail on Windows. Run the cell verify. Report a gap as [BLOCKED]. Change no product code. Write no code comments. Never push.",
  "must_haves": {
   "truths": [
    "Each changed line gives the same value as before",
    "No other test of the principles feature expects a path with a slash only"
   ],
   "why": "The writer does not certify the change.",
   "prohibitions": [
    "No product code change",
    "No code comment"
   ],
   "out_of_scope": []
  },
  "behavior_change": false
 }
]
```

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "deployment",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "crr-1 changes the test."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "crr-2 checks the fix with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "This small fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "This small fix does not need this stage."
  }
 ]
}
```

## Proof

- The cell verify is green on this machine with Rust 1.100.
- The branch is pushed, and CI (Rust 1.101) and Windows are green for its commit.
