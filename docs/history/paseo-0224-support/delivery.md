---
type: bee.delivery
title: paseo-0224-support — delivery
description: "Delivery record for feature paseo-0224-support: Paseo 0.22.4 support and one Paseo workspace for each checkout."
timestamp: 2026-12-23
bee:
  id: paseo-0224-support-delivery
  lifecycle: active
  areas: [bee-herding, worktree-parallelism]
  required_context: [docs/history/paseo-0224-support/CONTEXT.md, docs/history/paseo-0224-support/plan.md]
  sources: [docs/history/paseo-0224-support/CONTEXT.md, docs/history/paseo-0224-support/plan.md, cell p24-1, cell p24-2]
---

# paseo-0224-support — Delivery

## Concepts changed

- **docs/knowledge/areas/bee-herding/the-paseo-channel.md** — one workspace for each checkout, the replacement of an inactive recorded id (the one Paseo workspace call outside Paseo), background workspaces and agents, and why extras are not archived (D1-D7).
- **docs/knowledge/areas/worktree-parallelism/entering-creating-and-registering.md** — `bee worktree register` now makes the workspace record and the Paseo registration (D3).
- **docs/knowledge/areas/bee-herding/job-usage-and-cost-basis.md** — verification stamp only; `herding/run.rs` changed, the described behavior did not.
- **docs/knowledge/areas/bee-herding/thin-peer-boot.md** — verification stamp only, for the same reason.
- **docs/knowledge/areas/workflow-state/outcome-scorecard.md** — verification stamp only, for the same reason.

## What shipped

- **p24-1** — Gave each worktree one Paseo workspace (commit 96d58581f).
- **p24-2** — Consolidated the knowledge and wrote this record.
