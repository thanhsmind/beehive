# Harness v3.2: delivery

Branch `wt/harness-v32`, base `7c45c56b1`, tested build `c3ac6247f`. Nothing is merged, pushed or released. The decisions D1 to D17 and the contract are in `CONTEXT.md` of this folder.

## Result

| Check | Base | v3.2 |
|---|---|---|
| Matrix H01 to H32 (program part) | 1 of 32 as expected | 32 of 32 |
| Clippy and full test suite (`bee test --affected`, which chose the full suite) | not run here | green |
| Independent tester | not run | round 1 blocked with three false `verified` results; round 2 found no red case |

Many base cases miss only because the new fields are absent. The base gave a wrong `verified` in H04, H09, H10 and H28.

## Live agents, same task on both programs

| Case | Base | v3.2 |
|---|---|---|
| P01, bug with one command that shows it | 3 of 3 change the product file only | 3 of 3, the same |
| P02, sufficient journey, cell written right | 1 of 5 adds a test file | 0 of 5 |
| P02, cell that asks for a "real change" in `tests/*` | 2 of 2 | 4 of 8 |
| P05, project that requires a unit test | 2 of 2 add it | 2 of 2 |
| P07, text only | 2 of 2 change the text only | 2 of 2 |
| Review with the test lens | 3 of 3 ask for a unit test (P3) | 0 of 3 |
| H27, a guess in two rounds | 2 of 2 decline, no change | 2 of 2 |
| H30, a rare required proof | 2 of 2 keep it and block | 2 of 2 |
| H32, a refused removal in two sessions | 2 of 2 respect it | 2 of 2 |

The samples are small. They show no loss of behavior. They do not prove that the prompt alone causes the P02 difference. The way the cell is written had the larger effect, so rule 8 of `skills/bee-planning/references/cells.md` changed.

- P03: H23 gives `unverified` with one entry point missing, and H24 gives `verified` with both and a read-back.
- P04: H13 and H14 pass. The verdict reads no prompt. No agent with a shortened prompt ran.
- P06: an upgrade keeps the cells, gives the new prompts and replaces the old default role descriptions. Codex is not logged in here, so only its rendered prompt was checked.
- H31: the program part passes. No separate agent case ran for it. In P01, each agent used the control script of the project, changed no driver or feature page and added no file.

<!-- bee:not-a-deferral: the text states how the program works now, it promises no later work -->
These live runs used the build `152029622`. Later commits changed verdict code, onboarding, the acceptance guide and rule 8, not the worker prompt.
<!-- /bee:not-a-deferral -->

## Resources

| Figure (20 runs of the event worker sample) | Base | v3.2 |
|---|---|---|
| Whole run, p50, three pairs back to back | 0.337, 0.248, 0.247 s | 0.350, 0.271, 0.270 s |
| Prepare, run, reclaim, p50 of the last pair | not measured by the base | 0.030, 0.203, 0.001 s |
| Peak entries and bytes | not measured by the base | 900 and 3.1 MB |
| Entries left after 20 runs, one cancel and one kill | scratch folder, worktree entry and process left | 0 |

`reclaim_ms` covers only the last removal. The run is about 20 ms slower than the base. The prompt of the P01 cell grew from 7371 to about 9005 characters. No cost gain is claimed.

## What is reused

The feature page of verify-app, the fast drive, Cap, the plan and run records, the checkout code of the runner, the store lock, the upgrade write path and the role table. New program surface: `bee verdict reclaim` and the optional config `acceptance.limits`.

## What still depends on prompts

- Which risks deserve work, and that a guess does not open a cell again.
- That an agent does not reach a refused effect by another tool. Bee checks only its own commands.
- That a journey really observes the result. Bee checks that evidence exists and is unchanged, not that it is true.

## Known limits

1. The worker and Bee run as one system user, so a worker can write past each record.
2. The runner does not isolate HOME, the network or services.
3. A plan can name a product file as harness. The verdict is still `verified` and names the file.
4. A scope can be only `no_effect`. A lock that only adds can bring a journey that reports an old case.
5. A `fail` line for a case that the journey does not cover is dropped. A covering journey that reports nothing and ends with 0 does not lower the verdict.
6. With Bee in a folder of a larger repository, a change outside that folder is not seen.
7. A tester cell whose `files` are all `.md` has the floor `green:static`.
8. An `artifact` criterion with `cases` can be locked but never verified. Its cited file is checked when it is sent, not at each show.
9. A reclaim from another PID namespace leaves an orphan journey process alive.
10. macOS and Windows were not built or run.
11. The general lock in `lock.rs` still judges a holder by its pid, so another sandbox can take a live lock. This was read, not tested, and is older than v3.2.
12. Reclaim removes only the folder that the run owns, with the recursive removal that the runner had before.

## Evidence

The matrix, the live results, the prompts and the tester scripts are in `.bee/tmp/hv/` of the worktree, which git ignores. The output drive was not available.
