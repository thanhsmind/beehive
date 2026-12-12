---
type: bee.area
title: "Bee Herding — what the herded job cost number means: 1.76 billion tokens, $19.51, and `cost_basis`"
description: "Why the $19.51 total over 257 costed jobs is the price of one cheap model and not the cost of herded work, how the 1.76 billion tokens split by model, what `cost_basis` (subscription, provider, zero-priced) says about `cost_usd`, and why bee compares tokens, never mixed dollars."
timestamp: 2026-12-12
bee:
  id: bee-herding-job-usage-and-cost-basis
  lifecycle: active
  areas: [bee-herding]
  required_context: [areas/bee-herding/overview.md]
  decisions: ["factory-p0-numbers D2 (docs/history/factory-p0-numbers/CONTEXT.md, 2026-12-12 — bee never invents a price: a Claude transcript gives tokens and cost_usd null with cost_basis subscription; a billed provider figure is cost_basis provider; a zero figure over tokens is zero-priced)", "factory-p0-numbers D8 (docs/history/factory-p0-numbers/CONTEXT.md, 2026-12-12 — the cost explanation lives in a bee-herding knowledge concept)"]
  sources: [docs/history/factory-p0-numbers/CONTEXT.md, docs/history/factory-p0-numbers/plan.md, packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs]
  authoritative_for: "bee-herding: the meaning of job.json usage.cost_usd and usage.cost_basis, and why the historical $19.51 is not a herding cost"
  anchors: [packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs]
  verified_at: 2026-12-12
  verified_commit: 1d15fa0313b15f72e0d30040a301f3814d3a39ba
---

# Bee Herding — what the herded job cost number means: 1.76 billion tokens, $19.51, and `cost_basis`

Read when: someone quotes a dollar figure for herded work, `bee report outcomes` shows `cost_usd` next to `total_tokens`, or a job's `usage.cost_usd` is `null` or `0` and you need to know whether that is free, unknown or unbilled.

## Purpose & Boundaries

This concept explains one number and the field that qualifies it. It does not describe how usage is captured per transport (see [the-paseo-channel.md](the-paseo-channel.md)) or how the scorecard sums it (see [outcome-scorecard.md](../workflow-state/outcome-scorecard.md)).

## The $19.51 number

A count of the real store on 2026-12-12: 2092 job records, of which 257 carry `usage.cost_usd`. Those 257 hold 1.76 billion tokens and $19.51. They split by the model the paseo agent ran (`paseo_model_observed`):

| Model | Jobs | Tokens | `cost_usd` |
|---|---|---|---|
| `antigravity/gemini-3.8-flash` | 72 | 655 million | $19.51 |
| `hive/deepseek-ai/deepseek-v4.1-flash` | 185 | 1110 million | $0.00 |

So the $19.51 is the cost of one cheap model, about $0.03 per million tokens because most tokens are cached reads. It is not the cost of herded work: the deepseek rows are priced at zero by their provider, not free, and 1835 jobs carry no cost at all. All 257 costed jobs are paseo jobs from 2026-10-12 to 2026-11-17; after that the paseo jobs ran on provider `claude`, which had no usage source until factory-p0-numbers D1. The counts are a snapshot: recount from `.bee/mailbox/*/job.json` rather than trust them.

## `cost_basis` — what `cost_usd` means

bee never invents a price (factory-p0-numbers D2). `usage.cost_basis` says which of three cases a row is:

| `cost_basis` | `cost_usd` | Case |
|---|---|---|
| `subscription` | `null` | A Claude transcript. It holds tokens, not money, and bee keeps no price table. |
| `provider` | a billed figure | The provider reported a cost and bee keeps it. |
| `zero-priced` | `0` | A provider row of `0` over more than zero tokens. Not free work: the provider did not price it. |

`null` means unknown. `0` with `zero-priced` means unpriced. Neither is a saving.

## Why tokens are the comparable number

A dollar total over mixed bases adds a billed figure to zeros and nulls, so it compares nothing. Token totals are comparable across providers, which is why the scorecard shows `total_tokens` beside `cost_usd` and why `bee report outcomes --outliers` flags on tokens (factory-p0-numbers D6).

## Rejected Options

- **A Claude price table so every job gets dollars:** rejected for now (factory-p0-numbers deferred idea). A wrong price is worse than `null`. Trigger to revisit: the owner gives a dollar budget that needs a dollar figure for Claude jobs (`the-owner-gives-a-dollar-budget-that-nee__0f17cc0d`).
- **Writing `cost_usd: 0` for jobs with no price:** rejected because it reads as free. `null` plus `cost_basis` keeps unknown and unpriced apart.

## Pointers (implementation)

- Where `cost_basis` is stamped: `packages/bee-rs/crates/bee/src/herding/run.rs` (`stamp_provider_cost_basis`, `claude_transcript_usage`).
- Where the scorecard sums `cost_usd` and `total_tokens`: `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs`.
