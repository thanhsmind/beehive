---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: ci-result-run-name

## Summary

The CI result workflow identifies a run by the path of its workflow file. A run name with a version cannot stop it again.

Mode: `small` — 0 risk flags: none
Playbook: skills/bee-planning/playbooks/bugfix/bug-fix.md
Why this is the least workflow that protects the work: a script and a workflow file change by a few lines, and a second worker checks them.

## Requirements (from CONTEXT.md)

- D1 (`68557f33-5be6-4487-809b-f38fabed6c19`)

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The run name contains the tag | read | .github/workflows/release-binaries.yml:2 | `run-name: Release binaries ${{ inputs.tag || github.ref_name }}` |
| 2 | The workflow gives the run name to the script | read | .github/workflows/ci-result.yml:41 | `RUN_WORKFLOW: ${{ github.event.workflow_run.name }}` |
| 3 | The script accepts only the bare name | read | scripts/ci-result.sh:189 | `CI | Windows | "Release binaries") ;;` |

## Cells — current slice (preview)

```json
[
  {
    "feature": "ci-result-run-name",
    "lane": "small",
    "decisions": [
      "68557f33-5be6-4487-809b-f38fabed6c19",
      "6a93ee35-d4af-41d8-b793-3df7571070fd"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result",
    "id": "crn-1",
    "title": "Identify a watched workflow run by its file path",
    "role": "code",
    "deps": [],
    "files": [
      "scripts/ci-result.sh",
      ".github/workflows/ci-result.yml",
      "packages/bee-rs/crates/bee/tests/ci_result.rs"
    ],
    "read_first": [
      "docs/history/ci-result-run-name/CONTEXT.md",
      "scripts/ci-result.sh",
      ".github/workflows/ci-result.yml",
      "packages/bee-rs/crates/bee/tests/ci_result.rs"
    ],
    "action": "The path fix is already in commit f86643acd; keep it. Rework for a gap that crn-2 found: release_tag in scripts/ci-result.sh reads the branch first, so a manual Release binaries run with branch v1.2.0 and title 'Release binaries v1.1.0' notes v1.2.0. First add a test for this case in ci_result.rs, for red and for green, and see it fail on the wrong tag. Then change release_tag: a Release binaries run takes its tag from the last word of display_title first, and uses the branch only when that word is not a version tag. An older title such as 'Release 1.2.0' has no v and must still give the tag of the branch; add a test for it. CI and Windows never read the title. Keep one copy of the version pattern. Keep all present tests green. Run only the cell verify, never the full suite. Write no code comments. Never call the real gh and never push.",
    "must_haves": {
      "truths": [
        "A red Release binaries tag run with the name that GitHub sends files one bug named Release binaries",
        "A green Release binaries tag run writes the line '- CI result, Release binaries: green' on the release",
        "The bug and the release line of CI, Windows and Release binaries use fixed names with no version",
        "The test takes each RUN_ variable from the env lines of ci-result.yml",
        "A manual Release binaries run that starts on one tag and names another tag in its input uses the tag of the input"
      ],
      "prohibitions": [
        "No code comment",
        "No change to release-binaries.yml or release.sh"
      ]
    },
    "behavior_change": true,
    "regen_obligation_ack": "wave-barrier"
  },
  {
    "feature": "ci-result-run-name",
    "lane": "small",
    "decisions": [
      "68557f33-5be6-4487-809b-f38fabed6c19",
      "6a93ee35-d4af-41d8-b793-3df7571070fd"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test ci_result",
    "id": "crn-2",
    "title": "Check the workflow path fix independently",
    "role": "test",
    "deps": [
      "crn-1"
    ],
    "files": [
      "packages/bee-rs/crates/bee/tests/ci_result.rs"
    ],
    "read_first": [
      "docs/history/ci-result-run-name/CONTEXT.md",
      "scripts/ci-result.sh",
      ".github/workflows/ci-result.yml",
      "packages/bee-rs/crates/bee/tests/ci_result.rs"
    ],
    "action": "You did not write the fix. Read CONTEXT.md, then the diff of crn-1. Check with the test file and with direct runs of scripts/ci-result.sh against a fake gh in a throwaway folder: tag push runs of CI, Windows and Release binaries in red and green; a nightly run of CI; a manual run of Release binaries with a tag input; a manual run whose title has no tag; a path with an @ref suffix; an empty, a missing and an unknown path; a normal push to main. Check that ci-result.yml still parses as YAML and passes each variable that the script requires. Add only the missing tests. Report a contract gap as [BLOCKED] with the case; do not change product code. Write no code comments. Never call the real gh and never push. After the rework of crn-1, check again the manual run on a tag ref with another tag input. Run only the cell verify, never the full suite.",
    "must_haves": {
      "truths": [
        "Each of the three workflows is accepted with the values that GitHub sends",
        "A manual Release binaries run notes the release of its tag input"
      ],
      "prohibitions": [
        "No product code change",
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
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "crn-1 changes the script and the workflow and adds the failing test."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "crn-2 checks the fix with no shared context."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "A small workflow fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "A small workflow fix does not need this stage."
  }
 ]
}
```

## Proof

- The new tests are red on the old script and green on the new one.
- `bee test --affected --base main` in the worktree is green.
- After the push of main, the CI result runs for CI and Windows are read on GitHub.

## Not covered

- A real Release binaries run with the new file needs a rerun or the next release. A rerun writes on the release page, so the leader proposes it to the owner.
