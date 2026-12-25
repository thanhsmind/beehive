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
| `a_live_run_is_known_by_its_lock_and_not_by_the_process_table` | The last line calls the external `kill` with a negative group number. This machine has the util-linux program; the CI machine has a different one. The call failed there. The product code is not in question. |
| `a_folder_that_stays_is_named_and_no_case_of_the_run_passes` | A real defect. The cleanup stops at the first entry that it cannot remove. The order of a folder decides if the git checkout goes or stays. The verdict is right in the two cases: it says `not_reclaimed`. |

## Locked Decisions

| ID | Decision | Store id |
|---|---|---|
| C1 | One entry that stays does not stop the cleanup of the other entries. The owner marker stays while an entry stays. The two tests do not depend on the machine. | a67cd370 |

## Read set

<!-- bee:no-read-set: three files; the cells name them -->
