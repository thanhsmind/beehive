# ci-result-wait-limit — Context

**Feature slug:** ci-result-wait-limit
**Date:** 2026-12-25
**Scope:** Small (one test file)

## What was asked

Backlog item p-dd22e101. It is also the first real task on the new bee build (request sup-20261225-787d), and it checks the principle texts in a real worker prompt.

## Cause

`World::output` sets `CI_RESULT_WAIT_SECS=1`. `note_release` in `scripts/ci-result.sh` compares whole seconds. When the clock changes second just after the start, the limit is over after some milliseconds and the release is not found. The real limit is 1800 seconds, so real runs are not affected.

## Locked Decisions

None. The test file changes and the script does not.

## Read set

<!-- bee:no-read-set: two files; the cells name them -->
