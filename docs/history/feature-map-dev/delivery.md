# Harness v3.3: delivery

Branch `wt/feature-map-dev`, base `b77249fe2` (release 2.139.0). Nothing is merged, pushed or released. No real project is upgraded. The decisions D1 to D16 and the contract verify-v33 are in `CONTEXT.md` of this folder.

## What changed for an agent

| Moment | Before | Now |
|---|---|---|
| DEV | the prompts ordered a fast drive for each change | `bee verify quick`: the cheap checks that the feature map selects; the other duties are named, not run |
| Before the merge | the leader chose | `bee verify affected`: each duty of the final diff on the committed build |
| Full | a drive by hand | `bee verify full`, only when the project or the owner asks |

One planner feeds the command, the worker prompt, the cap, the verdict and the merge line. The map is the block `json bee-map` in the feature pages of verify-app. A project without that block keeps its present verdicts; it gets the new prompts and a named gap.

## Live agents: same task, data and machine

Model sonnet, one sample CLI and event worker. A stack of the sample is a copy, an install and a worker, with a wait of 20 seconds that stands for a real install. Numbers are single runs, in the order of the runs.

| Case | Stacks, base | Stacks, new | Seconds, base | Seconds, new | Cost USD, base | Cost USD, new |
|---|---|---|---|---|---|---|
| P08, DEV of one JSON field | 2, 1, 0 | 0, 0, 0 | 62, 51, 22 | 28, 21, 17 | 0.20, 0.24, 0.16 | 0.20, 0.18, 0.13 |
| P09, DEV of a crash fault | 1, 4 | 0, 0 | 72, 139 | 42, 36 | 0.33, 0.31 | 0.25, 0.21 |
| P11, DEV after an upgrade, map without data | 2, 2 | 0, 0 | 81, 73 | 38, 30 | 0.32, 0.25 | 0.28, 0.19 |
| P09, tester, right fix | 1, 2 | 1, 1 | 77, 106 | 60, 69 | 0.33, 0.34 | 0.23, 0.26 |
| P09, tester, wrong fix | 1, 1 | 2, 1 | 55, 49 | 62, 60 | 0.23, 0.18 | 0.17, 0.21 |
| P10, reviewer | 0, 0 | 0, 0 | 22, 20 | 22, 22 | 0.18, 0.17 | 0.14, 0.15 |
| P12, status line of the leader | 0, 0 | 0, 0 | 10, 11 | 10, 11 | 0.14, 0.14 | 0.11, 0.11 |

- Missed faults: none on both sides. Each product of P08 and P11 gives the right JSON and the old text. Each product of P09 passes the crash drive, which the leader ran after the agents. Both testers of the wrong fix gave [BLOCKED] on each side.
- DEV: 12 stacks in 7 base runs, 0 in 7 new runs. A stack left about 2490 entries and 31 MB.
- The tester of the wrong fix is not faster: 1 stack more in one of two runs.
- P10 and P12: the base was right already. No gain is claimed.
- Four pilot runs on an earlier build are not in the table; none of them started a stack in DEV. The samples are too small for a p95.
- The whole loop of a crash fix, DEV plus tester: base 149 and 245 seconds with 2 and 6 stacks; new 102 and 105 seconds with 1 and 1. The cost did not move whole to the time before the merge.

## Program time on the sample

20 runs each, in milliseconds. Cold means that no result can count again.

| Command | p50 | p95 |
|---|---|---|
| `bee verify impact` | 36 | 37 |
| `bee verify quick`, cold | 173 | 197 |
| `bee verify quick`, warm | 75 | 96 |
| `bee verify affected --fresh`, with the unit tests, no stack | 282 | 294 |
| `bee verify affected`, warm | 118 | 132 |
| old fast drive, 3 runs | 20395, 20406, 20410 | too few |

The scratch folder is empty after each run. A run leaves its record and logs: 60 runs left 411 entries and 0.29 MB under `.bee/`.
