---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: release-regen-build

## Summary

The release script runs its regen step with a build of the release tree and leaves the installed binary as it was.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: one step of one script changes, and a second worker runs the real step.

## Requirements (from CONTEXT.md)

- D1 (`4ac98be8-62f4-43a9-8cc0-321f6b46013e`)

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The regen step runs the installed binary | read | scripts/release.sh:275 | `"$BEE_BIN" dev regen >&2` |
| 2 | The onboard step replaces a binary with other bytes | read | packages/bee-rs/crates/bee/src/onboard/plan.rs:1430 | `plan.push(plan_item("copy_binary", binary_rel));` |

## Cells — current slice (preview)

```json
[
  {
    "feature": "release-regen-build",
    "lane": "small",
    "decisions": [
      "4ac98be8-62f4-43a9-8cc0-321f6b46013e"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "bash scripts/tests/release-regen-build.sh && bash scripts/tests/release-temp-cleanup.sh",
    "regen_obligation_ack": "wave-barrier",
    "id": "rrb-1",
    "title": "Run the release regen with a build of the release tree",
    "role": "code",
    "deps": [],
    "files": [
      "scripts/release.sh",
      "scripts/tests/release-regen-build.sh",
      "docs/knowledge/areas/onboarding/release-identity-and-version-parity.md",
      "LEADER.md"
    ],
    "read_first": [
      "docs/history/release-regen-build/CONTEXT.md",
      "scripts/release.sh",
      "scripts/tests/release-temp-cleanup.sh"
    ],
    "action": "First write scripts/tests/release-regen-build.sh in the style of scripts/tests/release-temp-cleanup.sh: take the functions out of release.sh with sed, run them in a throwaway folder under .bee/tmp with a stub cargo first on PATH and a stub .bee/bin/bee, and take the script path as an optional first argument. Cases: (1) the regen runs cargo run --release with --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen and never runs the installed bee; (2) the stub cargo replaces .bee/bin/bee and exits 0: after the step .bee/bin/bee has its old bytes and stays executable; (3) the stub replaces it and exits 1: the step returns non-zero and .bee/bin/bee has its old bytes; (4) the stub does not touch .bee/bin/bee and it is a symlink: it stays the same symlink. See the test red on the old script. Then change scripts/release.sh as little as possible: one function for the regen step that copies the installed bee into BACKUP_DIR, runs the build of this tree with dev regen, and puts the old bytes back through a new name and a rename when they changed. Call the put-back part from restore_tree too, so an abort during the regen also puts it back. Keep the log line and the fail text of the step true. Do not call rm outside drop_temp. Do not change another step of the script. In the knowledge concept, correct each sentence that says the regen step uses the installed binary, and add two short sentences with the reason. In LEADER.md, add to the build note on bee dev regen: while main has unreleased layout changes, run it as cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen. Write no code comments; correct a present comment in release.sh only when your change makes it false.",
    "must_haves": {
      "truths": [
        "The regen step of release.sh runs a bee built from the release tree",
        ".bee/bin/bee has the same bytes after the regen step, also when the step fails"
      ],
      "prohibitions": [
        "No new code comment",
        "No change to another step of release.sh or to a workflow file"
      ]
    },
    "behavior_change": true
  },
  {
    "feature": "release-regen-build",
    "lane": "small",
    "decisions": [
      "4ac98be8-62f4-43a9-8cc0-321f6b46013e"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "bash scripts/tests/release-regen-build.sh && bash scripts/tests/release-temp-cleanup.sh",
    "regen_obligation_ack": "wave-barrier",
    "id": "rrb-2",
    "title": "Check the release regen step independently",
    "role": "test",
    "deps": [
      "rrb-1"
    ],
    "files": [
      "scripts/tests/release-regen-build.sh"
    ],
    "read_first": [
      "docs/history/release-regen-build/CONTEXT.md",
      "scripts/release.sh"
    ],
    "action": "You did not write the fix. Read CONTEXT.md, then the diff of rrb-1. Never run scripts/release.sh itself and never push or tag. (a) Take the real regen function out of release.sh and run it with the real cargo in this worktree: expect exit 0, no .opencode folder, only expected changed files, and the same .bee/bin/bee. (b) Do the same in a throwaway copy of the tracked tree under .bee/tmp whose .bee/bin/bee is a regular copy of the published binary: expect the published bytes after the step, and show that the new build did replace it during the step (log the regen output). (c) Run the installed 2.136.2 dev regen in a second throwaway copy and show the old fault. (d) Break the fix in a scratch copy of the script: old binary call, no put-back, no put-back on failure; the test must go red for each. Add only missing cases to the test. Change no product code; report a contract gap as [BLOCKED]. Write no code comments. Delete nothing at the end.",
    "must_haves": {
      "truths": [
        "The real regen step exits 0 on the tree without OpenCode and writes no .opencode folder",
        "Each part of D1 has a case that goes red when the part breaks"
      ],
      "prohibitions": [
        "No product code change",
        "No run of release.sh as a whole",
        "No code comment"
      ]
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
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "rrb-1 changes the release script and adds the failing test."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "rrb-2 checks the fix with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "A small release script fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "A small release script fix does not need this stage."
  }
 ]
}
```

## Proof

- The new shell test is red on the old script and green on the new one.
- The real regen step runs to the end in a throwaway copy, with the published binary unchanged.
- `bee test` in the worktree is green.

## Not covered

- A full run of `scripts/release.sh`. It publishes, and a release needs the approval of the owner.
