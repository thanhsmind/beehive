# opencode-sidecar-pin — Context

**Feature slug:** opencode-sidecar-pin
**Date:** 2026-12-23
**Scope:** Tiny (test code and one generated file)
**Domain types:** RUN

## What was asked

The owner approved release 2.136.2 on 2026-12-23 (request sup-20261223-71c4). The first run of `scripts/release.sh 2.136.2` stopped: `onboard::skills::tests::opencode_projection_matches_the_committed_tree` was red after the regen step.

## Cause

`keep-edited-skills` D3 lets the sidecar list the design skills that bee owns. A real apply thus adds the rows `bee-design`, `bee-design-charts` and `bee-design-web` to `.opencode/skills/.bee-render.json`. The test helper `opencode_sidecar_bytes` gives rows for `skills/` only. The test was green before the regen because the committed sidecar was from the old engine.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | The pin test and the committed OpenCode sidecar hold the rows that a real apply writes, design skills included. | d900a73f |

## Read set

<!-- bee:no-read-set: one test helper; the cell names its files -->
