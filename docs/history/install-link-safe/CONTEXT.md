# install-link-safe — Context

**Feature slug:** install-link-safe
**Date:** 2026-12-24
**Scope:** Small (two installer scripts and their contract tests)
**Domain types:** RUN

## What was asked

The supervisor of request sup-20261223-08ce asked on 2026-12-24: if bee itself writes through a linked `.bee/bin/bee`, file it as a bug with a failing test, or fix it if it is small.

## Cause

`scripts/install.sh` puts the binary in place with a plain `cp`. `bee worktree new` and `bee worktree register` make `.bee/bin/bee` of a worktree a link to the binary of the main checkout. `cp` writes through that link. An install into a worktree thus replaces the binary of main. `scripts/install.ps1` uses `Copy-Item -Force` on the same path.

This fault was not the cause of the replaced binary on 2026-12-23. That was a direct copy into main by a release session.

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| D1 | Both installers copy the binary to a new name in `.bee/bin` and rename it onto `.bee/bin/bee`. An install into a target never changes a file that a link at `.bee/bin/bee` points to. The target then has its own binary. | ded175e8 |

## Read set

<!-- bee:no-read-set: one statement in each installer; the cells name their files -->
