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

## Part 2: fewer repeated checks and less context

- D3: a cell that changes only Markdown pages under `docs/`, under 30 lines, is judged on its own pages. Code, config, harness text and high-risk work keep the tester.
- D4: a mapped page under `docs/knowledge/` that changes after the last green run asks for a new run at the merge door.
- D5: a check cell, or a page cell that an approved cell names, is added with one command, no new gate and one audit row.
- D6: a worker no longer reads the whole plan.

Commits: `d5f6bc4ed`, `2b4a59573`, `c411dc9a1`, `63677a7e4`. Proof on the old and the new program: `reports/vgr-7.md`. The tester found one real gap (a page declared with a glob), which `63677a7e4` repairs.

| First part under the new rules | Before | After |
|---|---|---|
| Tester for the 13 lines of vgr-3 | 2 worker runs, 0.17M of 0.58M tokens of new input and output | none owed |
| Adding a check cell | 2 gates taken back, a plan revision, a plan edit, 20 verdicts, an approval | 1 command |
| Plan text that the brief orders | 19.7 KB at that time | only a section that the cell names |

The After column for tokens is a calculation from the first part. No second real feature has run under the new rules.

Final check at `63677a7e4`: `bee test --affected --base main`, full scope, green, 95.4 s (clippy 13.7 s, tests 81.6 s). Part 2 used six worker runs: 0.58M tokens of new input, 0.12M of output and 9.5M of cached reads.

Limits:

- The tester of the first part found two untrue sentences in those 13 lines. Under D3 no separate reader looks for that; the static tests see only form.
- The program on this host is still 2.148.0. The new rules work only after a merge and a new build.
- A rigor floor and a hard-gate flag at the close door were read in the code only. Windows and macOS were not run.

To go back: revert `63677a7e4`, `c411dc9a1`, `2b4a59573`, `d5f6bc4ed` in that order.

One more result on the real store: `close --dry-run` of 2.148.0 blocks on vgr-3, because its glob `docs/knowledge/**` also counts the pages that part 2 changed. The pages of vgr-3 did not change. The new build does not block there; only the acceptance of the owner stays open.

## Part 3: a frozen plan that a script changed

- D7: `dispatch prepare` for a cell, the cap of a cell and `worktree merge` compare `plan.md` with the approved plan and refuse with `PLAN_CHANGED_AFTER_APPROVAL`. The write guard still sees only paths, so the script itself runs; the next of these three steps stops.
- Ways out: restore the file, or take the gate back, edit and approve again.
- Four texts that permitted an approval stamp in the file are corrected.

Commits: `a8a37747f`, `1d5d6ba19`, `48e332da5`. Proof with the same script on the old and the new program: `reports/vgr-9.md`.

Final check at `48e332da5`: `bee test --affected --base main`, full scope, green, 98.7 s.

Limits: when the changed plan is already committed, `git checkout` of the file restores nothing; take the gate back. The refusal text of the write guard still says "stamp a revision"; it means `bee state plan-rev bump`.

To go back: revert `48e332da5`, `1d5d6ba19`, `a8a37747f` first, then the list of part 2.
