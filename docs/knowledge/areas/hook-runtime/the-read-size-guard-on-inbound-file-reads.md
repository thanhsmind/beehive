---
type: bee.area
title: "Hook Runtime — the read guard: one limit for each role, and a refusal with an outline"
description: "Why an unranged Read or cat of a long file is refused with 'bee read guard', which limit applies to a leader and to a worker, why the refusal carries an outline, and why a secret file gets the privacy refusal."
tags: [hook-runtime, guards, context-budget]
timestamp: 2026-07-23
bee:
  id: hook-runtime-read-size-guard
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md, areas/hook-runtime/write-guard-request-shapes.md]
  decisions: [better-hard-reminders D2, better-hard-reminders D7, leader-context-thrift D4, router-cost D1, router-cost D2, router-cost D3, router-cost D4, router-cost D10]
  sources: [docs/history/better-hard-reminders/CONTEXT.md, docs/history/router-cost/CONTEXT.md, "docs/history/router-cost/ (cell rc-1, capped)"]
  authoritative_for: "hook-runtime: the read-size guard on inbound file reads"
  anchors: [packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs]
  verified_at: 2026-12-28
  verified_commit: 06a600bf8c2d3c8a28cc9c4a2f5feb779adcf327
---

Read when: a Read with no range, or a bare `cat` of a long file, is refused with "bee read guard".

## Why the guard exists

A long file that a leader reads whole stays in the context and is read again on each later call.
The prose rule to read ranges did not hold: an assistant delegated a search and then read a
1601-line file in the same turn. A soft warning was rejected for that reason (router-cost D1).

## One guard, two limits

There were two guards with two texts, and a leader could meet both. Now one guard holds both
limits and gives one refusal (better-hard-reminders D7). The two limits are separate, and both
apply to a leader.

- The leader limit is `leader_read_max_lines` (default 400, 0 turns it off). It stops a leader
  above that value, for a `Read` with no range or a `cat`, inside and outside the repo.
- The general limit is `guards.max_read_lines` (default 800). It stops a leader and a worker at
  that value or more, only for a `Read` with no range, and only inside the repo root of the
  session, with links resolved. A worker is a session with the herding marker or with
  `PASEO_AGENT_ID`.
- The refusal names the limit that stopped the read. When both stop it, it names the lower one.
- Do not let one limit take the place of the other. A first merge of the two guards used only the
  general limit when the leader value was 800 or more. Then a long `cat`, or a long `Read`
  outside the repo, passed although it was refused before.
- The general limit keeps the reach of the guard it replaced, because better-hard-reminders D11
  allows no new limit.
- A herded worker pane (`BEE_HERDING_WORKER`) runs the reduced guard and does not run this one.
- The default 800 comes from one measurement of 2092 tracked files of this repository: it stops
  7.3 percent of them. No second repository was measured (router-cost D2).

## The refusal

The refusal costs one retry, so it gives the information for that retry (D2): the size, the limit,
where each part of the file starts, and one ranged Read to copy. A long outline keeps the largest
section of each equal slice of the file, so that no region of the file disappears from it. Several
files get their line counts and no outline. The dispatch command is for a leader with a file that
ranges cannot cover cheaply.

The guard runs before the privacy check. An outline is file content. So a secret file, or a link
to a secret file, gets the privacy refusal and no line of it.

## What passes

A ranged Read passes at each size (router-cost D4). A target that the guard cannot measure passes:
a missing file, a directory, a binary file, a file above 25 MiB (router-cost D1). A command that
the parser does not recognize passes, because a wrong refusal stops work and a miss costs only
context.

## Pointers (implementation)

- `packages/bee-rs/crates/bee/src/hooks/write_guard/leader_read.rs` — the limits, the outline and
  the text of the refusal. The full guard calls it before the privacy check.
- `resolve_max_read_lines` in `packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs` reads `guards.max_read_lines`.
- `hooks.write-guard` in `.bee/config.json` turns off this guard with the whole family.
- No automatic check covers this guard.
