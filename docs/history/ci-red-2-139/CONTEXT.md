# ci-red-2-139 — Context

**Feature slug:** ci-red-2-139
**Date:** 2026-12-25
**Scope:** Small (three source files)

## What was asked

The owner ordered the push and the release of v3.2. The CI run 51802082433 of the release commit is red (issue 199). This feature repairs it.

## Cause

| Test | Cause |
|---|---|
| `the_committed_release_manifest_names_each_shipped_file` | The checkout of CI has no `.bee/bin/bee`, because git ignores it. The test accepted this only while the stored manifest was stale. A release makes the manifest match, so the test fails on each release commit, on Linux and on Windows. |
| `a_live_run_is_known_by_its_lock_and_not_by_the_process_table` | The last line kills a process group. First cause: it called the external `kill` with a negative number, and the program differs between machines. Second cause, seen after the first repair: the test named the group with the pid that the journey script prints. On Ubuntu `sh` is dash and can start the script as a child of the group leader, so that pid is not a group. The product code is not in question. |
| `a_folder_that_stays_is_named_and_no_case_of_the_run_passes` | The test expected the checkout to be gone, but the standard recursive removal stops at the first entry that it cannot remove, and the order of the folder decides if the checkout goes or stays. The verdict is right in the two cases: it says `not_reclaimed`. The first repair (C1) walked on by path and could delete files outside the scratch folder. |

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| C2 | The cleanup of the released 2.139.0 stays as it is. When one entry cannot be removed, other entries and the git checkout can stay; bee reports `not_reclaimed`, and `bee verdict reclaim` removes all of it when the entry is free. The folder test does not depend on the folder order. The manifest test passes with a matching manifest and no `.bee/bin/bee`. The lock test takes the process group from the owner record. Replaces C1. | 2cd346ab |

## Read set

<!-- bee:no-read-set: three files; the cells name them -->
