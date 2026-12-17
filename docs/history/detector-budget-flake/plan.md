---
artifact_contract: bee-plan/v2
mode: small
---

# Plan: Make the detector budget boundary test deterministic

## Summary

The release-2-135-0 suite went red on
`verbs::detector::tests::budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent`:
`left: 0, right: 1` at detector.rs:1046. The test reads `now` before it builds
the snapshot with `ago(80)`, so elapsed is 80s minus the gap between the two
clock reads and falls under the 80% threshold whenever the millisecond ticks.

Mode: `small` — 0 risk flags (one test body, no product code).
Why this is the least workflow that protects the work: one test, the cause read
from the code and the failure seen in the release log.

Playbook: skills/bee-planning/playbooks/bugfix.md (situation skills/bee-planning/playbooks/bugfix/bug-fix.md)

## Requirements

- D1 (`6595d3c8`): the test takes `now` after the 80s snapshot.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | the test reads now before the snapshot | read | packages/bee-rs/crates/bee/src/verbs/detector.rs:1043 | let now = chrono::Utc::now().timestamp_millis(); |
| 2 | ago builds created_at from a second clock read | read | packages/bee-rs/crates/bee/src/verbs/detector.rs:1038 | (chrono::Utc::now() - chrono::Duration::seconds(secs)).to_rfc3339() |
| 3 | the rule fires only at elapsed >= 80% of the ceiling | read | packages/bee-rs/crates/bee/src/verbs/detector.rs:462 | if ceiling > 0.0 && elapsed >= BUDGET_THRESHOLD * ceiling { |

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "claude",
  "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
  "stages": [
    {"stage":"implementation","classification":"required","role":"code","reason":"dbb-1 changes one test body."},
    {"stage":"test-and-live-proof","classification":"not-applicable","role":"test","reason":"The test is the change; the verify runs it."},
    {"stage":"documentation-and-capture","classification":"not-applicable","role":"docs","reason":"No documentation changes."},
    {"stage":"planning","classification":"not-applicable","role":"plan","reason":"The leader wrote this plan."},
    {"stage":"deployment","classification":"not-applicable","role":"deploy","reason":"The release is its own lane."},
    {"stage":"read-only-gather","classification":"not-applicable","role":"read","reason":"Discovery is done."},
    {"stage":"fact-extraction","classification":"not-applicable","role":"extraction","reason":"Discovery is done."},
    {"stage":"generation-fallback","classification":"not-applicable","role":"generation","reason":"Every job has a specific role."},
    {"stage":"independent-review","classification":"not-applicable","role":"review","reason":"Review is user-invoked."},
    {"stage":"generic-advisor","classification":"not-applicable","role":"advisor","reason":"Small lane: no consult."},
    {"stage":"supervision","classification":"not-applicable","role":"supervisor","reason":"No unattended loop runs here."},
    {"stage":"blind-lane-1","classification":"not-applicable","role":"lane-1","reason":"One shape."},
    {"stage":"blind-lane-2","classification":"not-applicable","role":"lane-2","reason":"One shape."},
    {"stage":"blind-lane-3","classification":"not-applicable","role":"lane-3","reason":"One shape."},
    {"stage":"design-ui","classification":"not-applicable","role":"design","reason":"No rendered UI."},
    {"stage":"hat-facts-gaps","classification":"not-applicable","role":"hat-facts-gaps","reason":"Small lane: no hat wave."},
    {"stage":"hat-risks","classification":"not-applicable","role":"hat-risks","reason":"Small lane: no hat wave."},
    {"stage":"hat-value","classification":"not-applicable","role":"hat-value","reason":"Small lane: no hat wave."},
    {"stage":"hat-alternatives","classification":"not-applicable","role":"hat-alternatives","reason":"Small lane: no hat wave."},
    {"stage":"hat-user-impact","classification":"not-applicable","role":"hat-user-impact","reason":"Small lane: no hat wave."},
    {"stage":"writing","classification":"not-applicable","role":"writer","reason":"No prose is written."}
  ]
}
```

## Cells (current slice)

```json
[
  {
    "id": "dbb-1",
    "feature": "detector-budget-flake",
    "title": "Read now after the 80s snapshot in the detector budget test",
    "lane": "small",
    "role": "code",
    "deps": [],
    "decisions": ["D1", "6595d3c8-41c8-4226-b8ce-fd3896f775a5"],
    "files": [
      "packages/bee-rs/crates/bee/src/verbs/detector.rs"
    ],
    "read_first": [
      "docs/history/detector-budget-flake/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Test only; no product code. In packages/bee-rs/crates/bee/src/verbs/detector.rs, test `budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent`, move the line `let now = chrono::Utc::now().timestamp_millis();` so it comes AFTER `let hot = snapshot(...ago(80)...)` and before `let events = rule_budget(&hot, None, now);`. The cold case keeps using that same `now`. Keep every assertion unchanged. No code comments.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee budget_rule_",
    "must_haves": {
      "truths": [
        "the test reads now after it builds the 80s snapshot",
        "the budget_rule_ tests pass"
      ],
      "prohibitions": ["No assertion is weakened or removed", "No product code change", "No code comments"]
    },
    "behavior_change": false
  },
  {
    "id": "dbb-1t",
    "feature": "detector-budget-flake",
    "title": "Check the detector budget test no longer depends on the clock tick",
    "lane": "small",
    "role": "test",
    "deps": ["dbb-1"],
    "decisions": ["D1", "6595d3c8-41c8-4226-b8ce-fd3896f775a5"],
    "files": [
      "docs/history/detector-budget-flake/reports/dbb-1t.md"
    ],
    "read_first": [
      "docs/history/detector-budget-flake/plan.md",
      "packages/bee-rs/crates/bee/src/verbs/detector.rs"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Read-only check of dbb-1. Confirm in detector.rs that test `budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent` reads `now` after building the `ago(80)` snapshot and that no assertion changed (git diff against the parent of the dbb-1 commit). Run the verify five times in a row and record each result. Write the commands and their output to docs/history/detector-budget-flake/reports/dbb-1t.md and commit it with the trailer cell: dbb-1t. No edit outside the report file.",
    "verify": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee budget_rule_",
    "must_haves": {
      "truths": ["the report shows the code read and five green runs"],
      "prohibitions": ["No edit outside the report file"]
    },
    "behavior_change": false
  }
]
```

## Proof

- The cell verify green, then the full suite green inside the release script.
