# ci-green-rust-1101 — Context

**Feature slug:** ci-green-rust-1101
**Date:** 2026-12-25
**Scope:** Small (four files)

## What was asked

After the push of main at 892b946c9 (request sup-20261225-787d), two GitHub runs are red. Issue 198 is about the first one.

## Cause

| Run | Cause |
|---|---|
| CI 51721244897 | The workflow installs the newest stable Rust. Between the run of 2026-12-24 and the run of 2026-12-25 it moved from 1.100.1 to 1.101.0. The new clippy refuses seven old lines. The commit before the push was red for the same lines. |
| Windows 51721244560 | A test of principles-full-text expects `/.bee/bin/bee`. Windows prints the same path with a backslash. The prompt is correct. |

## Locked Decisions

None. The change has no new behavior.

## Read set

<!-- bee:no-read-set: four files; the cells name them -->
