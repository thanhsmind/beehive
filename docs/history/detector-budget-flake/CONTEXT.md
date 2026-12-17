# Detector budget test flake — Context

**Feature slug:** detector-budget-flake
**Date:** 2026-12-17
**Scope:** Tiny (one test)
**Domain types:** BUILD

## What was asked

The owner asked on 2026-12-17 to release after the own-project-supervisor uat. The release-2-135-0 suite went red on one test, so nothing was tagged. This lane makes that test deterministic so the release can run.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | `budget_rule_fires_the_ceiling_once_it_reaches_eighty_percent` takes `now` after it builds the 80s snapshot, so elapsed is at least 80s and the boundary assertion no longer depends on the millisecond tick between the two clock reads. | 6595d3c8 |

## Read set

<!-- bee:no-read-set: one test body in packages/bee-rs/crates/bee/src/verbs/detector.rs and rule_budget beside it -->
