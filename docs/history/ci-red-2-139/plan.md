---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: ci-red-2-139

## Summary

CI of `main` can be green again. A cleanup that meets one locked entry removes all other entries.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: one source file and two test files change, and a second worker checks them.

## Requirements (from CONTEXT.md)

- C1 (`a67cd370-df31-4cae-a0f4-d7d45e6e27c5`): the cleanup goes on after a locked entry, and the tests do not depend on the machine.
- CI and Windows are green for the branch commit.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The cleanup stops at the first error | read | packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs:297 | `remove_any(&entry.path())?;` |
| 2 | The manifest test accepts a failure only with this text | read | packages/bee-rs/crates/bee/tests/repository_text_rules.rs:217 | `said.contains("(0 missing, 0 added,")` |

## Cells — current slice (preview)

```json
[
 {
  "feature": "ci-red-2-139",
  "lane": "small",
  "decisions": [
   "a67cd370-df31-4cae-a0f4-d7d45e6e27c5"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract --test repository_text_rules",
  "regen_obligation_ack": "wave-barrier",
  "behavior_change": false,
  "id": "cir-1",
  "title": "Remove each entry that can go and make the red tests independent of the machine",
  "role": "code",
  "deps": [],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/history/ci-red-2-139/CONTEXT.md"
  ],
  "action": "Three repairs. (1) scratch.rs: remove_any and empty_out stop at the first entry that they cannot remove, so a checkout can stay because of a locked neighbour. Make them go on with the other entries and give back the first error at the end. Follow no symbolic link: remove the link itself. Keep the marker file of empty_out until all other entries are gone. Keep the meaning of NotFound. Keep the code small. (2) verdict_acceptance_contract.rs: make a_folder_that_stays_is_named_and_no_case_of_the_run_passes fail on the old code in each folder order, for example with many free files beside the locked folder, and check that only the locked folder, its file and its parents stay. Show the red run on the old code first. In a_live_run_is_known_by_its_lock_and_not_by_the_process_table send the signal to the process group in a form that works with util-linux and with procps, for example the built-in kill of bash with `-s KILL -- -<group>`; still check that it succeeded. (3) repository_text_rules.rs: the manifest test must pass when the stored manifest matches and only the file .bee/bin/bee is not in the checkout, as in CI. It must still fail for each missing or added shipped file and for each other MISSING line. Prove (3) with a run in which .bee/bin/bee is not visible, for example a git archive or a clone of the tree under .bee/tmp. Write no code comments. Commit with the trailer cell: cir-1. Never push.",
  "must_haves": {
   "truths": [
    "A locked entry does not keep a free neighbour or a git checkout",
    "The manifest test passes in a checkout with no .bee/bin/bee and a matching manifest",
    "The stricter folder test fails on the old code"
   ],
   "why": "CI is red on the release commit.",
   "prohibitions": [
    "No code comment",
    "No assertion weakened",
    "No push"
   ],
   "out_of_scope": []
  }
 },
 {
  "feature": "ci-red-2-139",
  "lane": "small",
  "decisions": [
   "a67cd370-df31-4cae-a0f4-d7d45e6e27c5"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract --test repository_text_rules",
  "regen_obligation_ack": "wave-barrier",
  "behavior_change": false,
  "id": "cir-2",
  "title": "Check the CI repair independently",
  "role": "test",
  "deps": [
   "cir-1"
  ],
  "files": [
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"
  ],
  "read_first": [
   "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs",
   "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs",
   "packages/bee-rs/crates/bee/tests/repository_text_rules.rs",
   "docs/history/ci-red-2-139/CONTEXT.md"
  ],
  "action": "You did not write the change. Read CONTEXT.md and the diff of cir-1. Check that the cleanup cannot leave the scratch folder: a symbolic link to a folder outside is removed as a link and its target stays; a missing entry is no error; the marker stays while an entry stays; the first error comes back. Check that the manifest test still fails for a missing or an added shipped file. Run the cell verify one time, and then the test verdict_acceptance_contract three more times to look for an unstable result. Run also a check in a copy with no .bee/bin/bee. Report a gap as [BLOCKED]. Change no product code. You may add a contract test only for a material gap. Write no code comments. Never push.",
  "must_haves": {
   "truths": [
    "The cleanup never follows a link out of the scratch folder",
    "The repeated runs give the same result"
   ],
   "why": "The writer does not certify the change.",
   "prohibitions": [
    "No product code change",
    "No code comment"
   ],
   "out_of_scope": []
  }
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
   "reason": "cir-1 changes the code."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "cir-2 checks the fix with no shared context."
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
