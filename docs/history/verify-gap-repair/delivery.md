# Delivery: verify-gap-repair

## What changed

- The affected map (`.bee/config.json`, `test_impact.always`) runs every unit test of the bee binary, not only `devtools::comment_baseline` (D1).
- New small tests cover the worker guard, the rolling wave, the worker limit, the downgrade guard, the host hook merge and resume, including the paseo resume path (D2).
- No program line outside test modules changed.
- The verify-pipeline page says what now runs before a merge. Five `unguarded_reason` values no longer name removed core cases.

## Commits

Base `beb91b8c7`.

- `edf8692a2` plan
- `a897e5830` map and tests
- `d3c1fd30f` first red proof and cost
- `b20ad8269` two paseo resume tests
- `92064d4cb` red proof of those two
- `b6d64ddeb`, `a4aa6a8d3` and the later commits: knowledge, plan and reports only

## Measured cost

From `reports/vgr-2.md`: warm build on `b20ad8269`, 16 cores, load average 3.6, three runs each.

| Command | Tests | Wall time |
|---|---|---|
| Before: `--bin bee -- devtools::comment_baseline` | 1 | 81 to 83 ms |
| Now: `--bin bee` | 84 | 251 to 257 ms |

A rebuild after a source change plus the run took 23.5 to 26.5 s. The old command compiled the same binary but was not timed after a change.

Each of the 13 planned faults turned its new test red, and so did one extra fault (an `Edit` of `src/` in a read-only job).

## Final check before a merge

Run by the Leader with `bee test --affected --base main`. The scope was full each time, because `.bee/config.json` changed.

| Commit | Clippy | All tests | Total | Result |
|---|---|---|---|---|
| `d3c1fd30f` | 16.5 s | 81.8 s | 98.6 s | green |
| `b6d64ddeb` | 14.0 s | 77.1 s | 91.3 s | red: four `unguarded_reason` values had fewer than 12 words |
| `a4aa6a8d3` | 0.1 s | 26.3 s | 26.7 s | green |

The last run is short because only documents changed after the run before it.

## How to go back

Revert `b20ad8269`, then `a897e5830`. That restores the one-filter map and removes the new tests. Then remove by hand the two lines that name verify-gap-repair in the verify-pipeline page, or the page will claim checks that no longer run. The knowledge commits do not revert cleanly out of order.

## What stays unchecked

- The other rows of the table tests were not broken one by one, nor were the depth refusal, an unresolved version or a doubled old bee hook entry.
- The other refusals of the paseo resume: an old paseo version, an agent that is not idle, a missing agent id and a job with no earlier result.
- The two paseo tests were not run without network and home folder.
- Write guard tests, CI workflows and the verdict of Waggledance are out of scope. Nothing was merged, pushed or released.
