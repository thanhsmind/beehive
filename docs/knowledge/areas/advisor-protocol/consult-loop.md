---
type: bee.area
title: Advisor Protocol — worker consult loop
description: "How a stuck worker asks the Leader for advice, and why advice never approves, overrides, or writes, and what configuration checking catches."
timestamp: 2026-07-19
bee:
  id: advisor-protocol-consult-loop
  lifecycle: active
  areas: [advisor-protocol]
  required_context: [areas/advisor-protocol/overview.md]
  decisions: [advisor D1-D3, f1ca79b9 (AO15 — attribution fields)]
  sources: ["advisor cells adv-1..adv-3 (worker consult loop, 2026-07-13)", "advisor-and-orchestration Slices 2A-i..2A-iv, 2B, 3A, 3B, 4, 5 (cells ao-2ai-1..ao-5-1, traces in .bee/cells/, reports docs/history/advisor-and-orchestration/reports/, 2026-07-17)", "docs/specs/advisor-protocol.md#B2", "docs/specs/advisor-protocol.md#B4", "docs/specs/advisor-protocol.md#R7", "docs/specs/advisor-protocol.md#P1"]
  authoritative_for: "advisor-protocol: worker consult loop"
  anchors: [skills/bee-swarming/references/worker-details.md, skills/bee-swarming/references/swarming-reference.md, skills/bee-swarming/SKILL.md, packages/bee/prompts/worker-cell.md]
  verified_at: 2026-12-18
  verified_commit: 30de7185e92e6565186c3690158bc78de4fc93c4
---

# Advisor Protocol — Worker Consult Loop

Read when: a worker hits a red test and wants a second opinion.

## Behaviors & Operations

**B2 — A stuck worker asks the Leader** (risk-owned-verification D2). The
worker opens no agent and its prompt names no advisor. The Leader prepares the
advisor and relays the reply. Advice that contradicts a locked decision converts
to a block citing both. Rejected: the in-turn consult by the worker, which
invited an agent the worker has no right to open.

**B4 — Advice is advice.** It never approves a gate, never overrides a locked
decision, never edits anything, and is never accepted as verification — the
worker runs the cell's related tests once after it applies the advised retry,
because that run is the retry's own proof, and the leader reads that cap proof
line as for any cap. No text orders a second re-run after advice: it added cost
and no gain. The mechanism meant to catch a
mistake is not allowed to make one. Configuration checking reports a
`cli-advice-slot-writable` problem when a cli-shaped `advisor` or `review` slot
carries a known write-granting sandbox token. This check is a blocklist of
known tokens. It is not a read-only guarantee, and it does not apply to a
model-shaped advisor.

## Business Rules

- **R7 —** The two-attempts rule for a red test binds with or without advice.

## Pointers (implementation)

- **P1 —** The ask and the relay: `skills/bee-swarming/references/worker-details.md`
  ("Advisor consult in full").
