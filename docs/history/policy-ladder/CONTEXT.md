# Policy ladder — Context

**Feature slug:** policy-ladder
**Date:** 2026-12-10
**Scope:** Standard
**Domain types:** BUILD

## What was asked

The owner read the post "Our PRs doubled every 45 days" (claude.dev, 2026-12-08).
That post describes five layers: generation, signals (review, security scan,
classifiers), a deterministic policy, merge readiness, and a daily outer loop.
The outer loop reads outcomes (reverts, fix-forwards, incidents) and updates
the classifiers. Each team overrides the default policy per folder.

The owner said: the verify layers of bee work (they are the review layer).
The part that is missing is a flow where each project learns its own policy
from its outcomes and moves forward step by step. The owner does not feel that
part in beehive.

## What bee has today

- A deterministic policy: `rigor_floor` rows in `.bee/config.json`. A row maps
  a path glob to a minimum lane, route flags and `owner_first`. Cells that
  touch the path refuse a lower route. An `owner_first` path refuses an
  auto-approved gate.
- An outcome record: `bee report outcomes --by-feature` counts fix-first cells,
  gate reopens and rework per feature.
- No link between the two. No outcome changes a row. A row never loosens. No
  session shows a policy change. This is the gap.

## What will be done

The policy ladder closes the loop. It reads outcomes per path, gives each
policy row a verdict, tightens the policy by itself after an incident, and
proposes a loosen step after a clean streak. Only the owner can approve a
loosen step. Each session start shows the ladder when it has work.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The policy row stays the `rigor_floor` row. A row may carry three new optional fields: `permanent` (bool), `since` (ISO time of the last floor change) and `reason` (text). Rows without them keep their old meaning. A built-in row and an `owner_first` row are permanent. | see store (policy-ladder D1-D9) |
| D2 | An incident is derived at read time, never stored. It has a time and paths. Sources: (a) a fix-first cell (`fixes_feature` set): paths are its `files`, time is its `trace.capped_at`, else its creation time; (b) a review finding with `severity` `P1` in `.bee/reviews/*.json` (flat in `findings`, or nested one level in a `findings` entry): the path is its `file` before the first `:`, time is the review `created_at`; (c) a git commit whose subject starts with `Revert`: paths are its changed files, time is its commit time. A source that is absent gives no incidents, and the report names it `not recorded`. | see store (policy-ladder D1-D9) |
| D3 | A clean run for a row is a closed feature (close record `.bee/usage/<feature>.json` `closed_at` at or after the row `since`) with at least one cell whose `files` match the row glob. A row with no `since` counts from the epoch. | see store (policy-ladder D1-D9) |
| D4 | Each repo row gets one verdict: `tighten` (an incident on a matching path at or after `since`; one rank up, capped at `high-risk`), `loosen` (clean runs at or above `policy_loosen_after`, default 10, no incident, not permanent), `hold` (clean runs below the threshold), or `not-measurable` (no closed feature touched it). An incident path that no row matches gives an `add` proposal: glob `<parent dir>/**`, lane one rank above the lane of the feature it hit, at least `small`. | see store (policy-ladder D1-D9) |
| D5 | `bee policy report [--json]` prints the verdicts. It is read-only and never refuses on missing data. | see store (policy-ladder D1-D9) |
| D6 | `bee policy apply --tighten` writes every `tighten` and `add` proposal to `rigor_floor`, sets `since` and `reason`, and logs one audit row each. The agent runs it without a gate: a floor can be raised, never lowered by the agent. | see store (policy-ladder D1-D9) |
| D7 | `bee policy apply --loosen <glob> --owner-said "<owner words>"` lowers one row one rank (at `tiny`, it removes the row) and logs a decision with the owner words. It refuses without `--owner-said`, refuses a permanent row, refuses a row whose verdict is not `loosen`, and no `gate_bypass` level skips it. | see store (policy-ladder D1-D9) |
| D9 | An incident counts only inside the window `policy_window_days` (config, default 30) and at or after the row `since`. An `add` glob is the incident file's parent directory plus `/**`; a file at the repo root is its own glob. One `add` per glob. | see store (policy-ladder D1-D9) |
| D8 | The SessionStart preamble prints one `### Policy ladder` block when any proposal is open: the counts and the next command. It prints nothing when the ladder has no work. | see store (policy-ladder D1-D9) |

## Out of scope

- Per-area slow verify commands (the owner said the verify layers work).
- An LLM risk classifier. The ladder is deterministic over recorded outcomes.
- A schedule. The loop runs when a session starts and when the agent runs the verb.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/workflow-state/outcome-scorecard.md | confirmed | the outcome sources the ladder reads |
| docs/knowledge/areas/bee-herding/presence-wake-reports-and-earned-autonomy.md | suspect | autonomy is earned and the human flips the switch (66c4c251) |
| docs/knowledge/areas/workflow-state/gates.md | suspect | where the rigor floor and owner-first gates are described |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs` | the policy rows and the refusals |
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | the outcome sources |
| `packages/bee-rs/crates/bee/src/verbs/reviews.rs` | the P1 finding shape |
| `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs` | the preamble blocks |
