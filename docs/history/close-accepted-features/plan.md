---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: close-accepted-features

## Summary

The two features that the owner accepted are closed, and the live documents tell the truth about the removed tests.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/docs/docs.md
Why this is the least workflow that protects the work: only documents and bee records change, and the text checks of the repository read them.

## Requirements (from CONTEXT.md)

- D1: record the acceptance of the two features only.
- D2, D3: repair the citations and the live documents.
- `bee close` ends green for each feature.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The owner ordered the removal of the old tests | read | docs/history/remove-old-tests/CONTEXT.md:6 | `Recorded as decision 3c8f8828.` |

## Cells — current slice (preview)

```json
[
 {
  "feature": "close-accepted-features",
  "lane": "small",
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test knowledge_ratchet --test specs_fence --test critical_signatures --test instruction_laws --test repository_text_rules",
  "regen_obligation_ack": "wave-barrier",
  "behavior_change": false,
  "id": "caf-1",
  "title": "Repair the documents that stop the close of the two accepted features",
  "role": "docs",
  "deps": [],
  "files": [
   "WORKSPACE_PROTOCOL.md",
   "docs/06-runtime-integration.md",
   "docs/07-contracts.md",
   "docs/codebase-overview.md",
   "docs/specs/onboarding.md",
   "docs/product-description/README.md",
   "docs/product-description/goal.md",
   "docs/product-description/cross-cutting/failure.md",
   "docs/product-description/foundations/invocation.md",
   "docs/product-description/verification/foundations.md",
   "docs/product-description/reviews/reviewing.md",
   "docs/product-description/memory/feedback.md",
   "docs/knowledge/",
   "docs/history/remove-old-tests/",
   "docs/history/behavior-acceptance/",
   "docs/history/close-accepted-features/",
   ".bee/verify/core/README-install-and-gates.md"
  ],
  "read_first": [
   "docs/history/close-accepted-features/CONTEXT.md",
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/behavior-acceptance/CONTEXT.md"
  ],
  "action": "Correct each live document that speaks of a removed test as if it exists. Cite the D-numbers of the two features where a knowledge document cites a raw decision id. Give the missing D-numbers a home in the knowledge bundle. Mark descriptive lines that the close reads as a promise. Change no product code.",
  "must_haves": {
   "truths": [
    "No live document says that a removed test checks something today",
    "The close of each of the two features shows no blocking door"
   ],
   "why": "The owner accepted the two features and asked for their close.",
   "prohibitions": [
    "No product code change",
    "No push of main",
    "No release and no tag"
   ],
   "out_of_scope": []
  }
 },
 {
  "feature": "close-accepted-features",
  "lane": "small",
  "decisions": [
   "3c8f8828-7c4e-4b4f-82e8-2a6530303b1b"
  ],
  "affects_skills": [],
  "affects_specs": [],
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test pointer_integrity --test knowledge_ratchet --test specs_fence --test critical_signatures --test instruction_laws --test repository_text_rules",
  "regen_obligation_ack": "wave-barrier",
  "behavior_change": false,
  "id": "caf-2",
  "title": "Check the repaired documents independently",
  "role": "test",
  "deps": [
   "caf-1"
  ],
  "files": [
   "docs/history/close-accepted-features/check.md"
  ],
  "read_first": [
   "docs/history/close-accepted-features/CONTEXT.md",
   "docs/history/remove-old-tests/CONTEXT.md",
   "docs/history/remove-old-tests/delivery.md"
  ],
  "action": "You did not write the change. Read the diff of caf-1 against its base. Check that each changed sentence is true in the tree: a test that is called removed is not there, a test that is called kept is there, each named core case exists, and each cited D-number says what the sentence says. Search the live documents for more text that speaks of a removed test as if it exists. Check that no product code changed. Run the cell verify one time. Change no other file; you may write your findings to the cell file. Report a wrong sentence as [BLOCKED].",
  "must_haves": {
   "truths": [
    "Each changed sentence is true in the tree",
    "No product code changed"
   ],
   "why": "The writer does not certify the change.",
   "prohibitions": [
    "No product code change",
    "No push"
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
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "not-applicable",
   "role": "code",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "caf-2 checks the documents with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "required",
   "role": "docs",
   "reason": "caf-1 repairs the documents."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "This documents-only fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "This documents-only fix does not need this stage."
  }
 ]
}
```

## Proof

- The cell verify is green.
- `bee close --dry-run` shows no blocking door for the two features.
