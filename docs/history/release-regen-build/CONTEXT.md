# release-regen-build — Context

**Feature slug:** release-regen-build
**Date:** 2026-12-24
**Scope:** Small (one step of the release script and its shell test)
**Domain types:** RUN

## What was asked

The leader of request sup-20261223-08ce found this fault while it prepared the release question of remove-opencode. The next release cannot start without the fix.

## Cause

`scripts/release.sh` runs the regen chain with the installed `.bee/bin/bee`. That file is the last published release, by the rule in `LEADER.md`. Its layout is the old one. After remove-opencode, `bee dev regen` of 2.136.2 writes the `.opencode/` folder back. It then stops with exit 1 at the release manifest, because `.opencode/plugins` is missing. Reproduced on 2026-12-24 in the worktree install-link-safe.

A new binary that runs the regen chain has a side effect: its onboard step replaces `.bee/bin/bee` of the checkout with itself.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | `scripts/release.sh` runs the regen chain with a bee built from the release tree, never with the installed `.bee/bin/bee`. `.bee/bin/bee` has the same bytes after the regen as before it, on a good run and on an abort. | 4ac98be8 |

## Read set

<!-- bee:no-read-set: one step of one script; the cells name their files -->
