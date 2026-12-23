---
artifact_contract: bee-plan/v2
mode: tiny
---

# Plan: opencode-sidecar-pin

## Summary

One test helper gets the design rows, and the committed OpenCode sidecar gets the same rows.

Mode: `tiny` — 0 risk flags: none
Why this is the least workflow that protects the work: no product code changes.

## Requirements (from CONTEXT.md)

- D1 (`d900a73f-840e-4eb1-b1f4-6f7fa85682d0`)

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | The helper reads only the skills folder | read | packages/bee-rs/crates/bee/src/onboard/skills.rs:1565 | `let entries = super::super::render::source_skill_digest_entries(source_root, "opencode");` |

## Cells (current slice)

```json
[
  {
    "id": "osp-1",
    "feature": "opencode-sidecar-pin",
    "title": "Expect the design rows in the committed OpenCode sidecar",
    "lane": "tiny",
    "role": "test",
    "deps": [],
    "decisions": [
      "d900a73f-840e-4eb1-b1f4-6f7fa85682d0"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/onboard/skills.rs",
      ".opencode/skills/.bee-render.json"
    ],
    "read_first": [
      "docs/history/opencode-sidecar-pin/CONTEXT.md",
      "packages/bee-rs/crates/bee/src/onboard/skills.rs",
      "packages/bee-rs/crates/bee/src/onboard/apply.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Change only test code in skills.rs. The helper opencode_sidecar_bytes gives rows for skills/ only. A real apply also gives one row for each configured design skill. Make the helper build the rows from the same SkillSources that the pin test uses (skills/ plus the design packs of .bee/config.json), through the product function that apply.rs uses for these rows when one exists. Use the helper in the pin test and in regen_opencode_skills_tree. First run the pin test with the new helper and the old sidecar: it must be red. Then run the ignored test regen_opencode_skills_tree to write the sidecar. The sidecar must gain exactly three rows: bee-design, bee-design-charts, bee-design-web. The pin test must then be green. Do not change product code.",
    "verify": "cargo test --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- onboard::skills",
    "must_haves": {
      "truths": [
        "The pin test compares the committed OpenCode sidecar with the rows that a real apply writes, design skills included",
        "The committed OpenCode sidecar has one row for each configured design skill"
      ],
      "prohibitions": [
        "No change to product code",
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
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "planning",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "implementation",
   "classification": "not-applicable",
   "role": "code",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "test-and-live-proof",
   "classification": "required",
   "role": "test",
   "reason": "osp-1 changes test code and one generated file."
  },
  {
   "stage": "documentation-and-capture",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "read-only-gather",
   "classification": "not-applicable",
   "role": "read",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "fact-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "generation-fallback",
   "classification": "not-applicable",
   "role": "generation",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "independent-review",
   "classification": "not-applicable",
   "role": "review",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "generic-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "supervision",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "blind-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "blind-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "blind-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "design-ui",
   "classification": "not-applicable",
   "role": "design",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "not-applicable",
   "role": "hat-facts-gaps",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "hat-alternatives",
   "classification": "not-applicable",
   "role": "hat-alternatives",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "hat-user-impact",
   "classification": "not-applicable",
   "role": "hat-user-impact",
   "reason": "A one-cell test fix does not need this stage."
  },
  {
   "stage": "writing",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "A one-cell test fix does not need this stage."
  }
 ]
}
```

## Proof

- The pin test is red with the new helper and the old sidecar, and green with the new sidecar.
- `bee test` in the worktree is green.
