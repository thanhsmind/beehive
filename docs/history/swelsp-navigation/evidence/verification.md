# Verification of bee nav: matrix N01 to N11, break attempts and numbers

Program: commit e7770d5f6, built with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml`, SHA-256 `fd6ef1a2…eeb1`, with the real SWELSP. Date: 2026-12-26, on Linux. The writer of this page did not write the product code.

**Result: rejected.** The matrix that the leader handed over has no failed part in three runs. Own cases then found six faults against the contract. Each is now a part of the matrix, so N05, N06, N08 and N09 fail until the product changes.

## The matrix

Command: `python3 -I .bee/tmp/nav-plan/realmatrix.py .bee/tmp/nav/live/bin/bee snav6-7 --jobs 4`. Exit 1, 49 s.

| Case | Result | Parts that pass | What does not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | `entry_from_old_map` needs the map of v3.4 |
| N02 | pass | 4 of 4 | |
| N03 | not_run | 4 of 5 | `same_id_one_write` needs the map of v3.4 |
| N04 | pass | 7 of 7 | |
| N05 | **fail** | 12 of 15 | `fallback_in_an_agent_shell` (fault 1), `start_after_an_early_kill` (fault 5), `abandoned_hanging_start` (fault 6) |
| N06 | **fail** | 5 of 7 | `listed_but_ignored` (fault 2); `old_checks_stay` is not_run, it needs slice 2 |
| N07 | pass | 6 of 6 | |
| N08 | **fail** | 5 of 6 | `edit_during_the_start` (fault 3) |
| N09 | **fail** | 6 of 7 | `folder_becomes_a_link` (fault 4) |
| N10 | not_run | 1 of 2 | `live_application` needs an application with permitted test data |
| N11 | not_run | 7 of 8 | `map_is_readable` needs the map of v3.4 |

## Faults in the product

### 1. The fallback search never ends in the shell of an agent (N05)

The contract says that a user can run the fallback commands as they are. For a symbol the command is `rg -n -w -F -- 'name'`, with no path. Then `rg` reads its stdin when that is a pipe or a socket, as it is in the Bash tool of an agent.

| stdin | Expected | Actual |
|---|---|---|
| a socket, in the Bash tool of this session | the matches | no output, stopped by a 4 s limit |
| an empty closed pipe | the matches | exit 1 and no match, which reads as "no use" |
| `/dev/null` | the matches | the matches |
| any, with the path `.` added | the matches | the matches |

The command is made at `verbs/nav/model.rs:388`. The matrix gave each command `/dev/null`, so it did not see this.

### 2. `empty` for a symbol that has uses (N06, D5)

`empty` is allowed only when the text of the project has no other use of the name. In a project without a TypeScript config, a file that git tracks although `.gitignore` matches it holds an import and a call.

- Expected: not `empty`, and the file named in the answer.
- Actual: `empty/no_reference`, `total` 0, `unconfirmed` empty, coverage `partial` with only `no_project_config`.
- Cause, from the code: the files come from `git ls-files -co --exclude-standard`, which lists that file. The text search is `git grep --untracked` (`definition.rs`, `holders`), which skips it.
- The fallback `rg` skips it too. With a `tsconfig.json` both uses are found.

### 3. `ok` with the version of other bytes (N08)

`document.version` comes from a first read. The outline and the text come from a second read, and only the second read is checked again at the end.

- Reproduction: start `overview` with no backend and change the file after 0.4 s.
- Expected: `stale/content_changed`, or the version of the bytes that the symbols come from.
- Actual: `ok`, `complete`, the symbols of the new bytes and the version of the old bytes.
- With a warm backend and a file that is replaced each 4 to 14 ms, 423 of 1269 `ok` answers had the version of other content.

### 4. Text from outside the root when a folder becomes a link (N09)

Rust opens the file and then checks its path. Python checks the path and then opens it. Neither ties the check to the open file.

| Schedule | Result |
|---|---|
| forced: the folder is a link at each open and a folder at each check | `definition` gives `ok`, `complete` and the text of the file outside |
| by chance: 49531 swaps in 35 s, 2000 queries | no answer had the outside text; 18 had the digest of the outside file, 3 of them `ok` |
| the file itself is swapped, not its folder | no outside text and no digest, forced or by chance |

The forced case uses a preload library that swaps two names around each open. It changes no byte of `bee`. The swap needs a program with the rights of the user, so this is a race and not an open door. The contract still says that Bee never reads such a file.

### 5. A caller killed early makes the next query fail (N05)

A kill in the first 30 ms of a start leaves a Python process that no record names yet. The next query starts a second one, the two share one folder, and the query gives `error/backend_failed`.

- Kills each 4 ms from 6 to 82 ms: 8 of 40 next queries failed, all after a kill at 6 to 26 ms. The query after that was `ok` each time, and no process stayed.
- Expected: `ok`. The failure also counts toward the pause of the session, which needs two in sequence.

### 6. A start that hangs has no end when its caller is gone (N05)

Only the caller holds the start limit. The idle time counts only after the start. So when the caller is killed while the server hangs in its start, nothing ends the processes.

- Reproduction: a language server that never answers, `idle_secs` 3, SIGKILL of the caller after the server appears.
- Expected: the backend ends itself.
- Actual: two Python processes and the server were alive after 60 s, in 3 of 3 runs. The probe stopped there, so the real end is not known.
- The next `bee nav` command ends them, also with the mode `off`.

## Break attempts that the product held

| Attempt | Runs | Result |
|---|---|---|
| N05: kill of the caller, 0.02 to 2.05 s after the start | 30 | 29 next queries `ok`, 1 is fault 5; one backend, nothing stays |
| N05: caller and Python killed, 0 to 1.15 s after Python appears | 24 | each process gone after at most 0.11 s; 7 of the kills met a live server |
| N05: the same with SIGKILL, SIGTERM or SIGINT for Python and a server that ignores its end | 18 | each process gone after at most 2.13 s; 13 met a live server |
| N05: Python and its watcher both killed, the server ignores its end | 2 | the server stays, and the next `bee nav stop` ends it, as the contract says |
| N05: the starting caller is killed while another waits for the lock | 6 | the waiting one gets `ok`, one backend |
| N05: `bee nav stop` during a start | 6 | nothing stays; the starting query gives `error/backend_failed` |
| N04: eight first queries at the same time | 6 | 48 of 48 `ok`, one backend each time |
| N04: `GIT_DIR` or `GIT_INDEX_FILE` of another worktree in the environment | 2 | the answer of the own worktree |
| N04: `GIT_DIR` and `GIT_WORK_TREE` of another worktree | 1 | `error/outside_root` |
| N04: the working folder is a link to the worktree | 1 | right answer, the same backend |
| N04: a re-export file changes just before the query | 14 | the new target each time |

## The other checks

| Check | Result |
|---|---|
| Grep on one file, relative or absolute path, with context lines | the hook names the right method; it is silent for other text and for the count mode |
| Alias chain through two files, `references` from the declaration | 2 uses; the later names are left out with `position_mismatch`, or `no_project_config` without a config |
| Alias chain, `definition` from the last name | `ok`, no declaration, `partial`; Bee does not follow the chain |
| Default start limit, 8 s | `timeout/start`, exit 6, after 10.0 s with the cleanup |
| Default query limit, 3 s | `timeout/query`, exit 6, after 4.9 s with the start and the cleanup |
| `timeout` and `stale` as text and as JSON | exit 6 and exit 4, with the reason |
| A line of six callers, 1.5 s each, limit 2 s | 2 `ok`, 4 `timeout/busy`, the backend stays |
| Fresh onboard, and upgrade from 2.140.0 of main, mode off | no text for a leader or a worker, no process, no log, nothing in the runtime folder |
| Control of that: mode auto with programs | the text is there for the leader and the worker; it has 78 words |

## Numbers

Wall time of the `bee` command, one caller, one run for each project. The machine has 16 cores and other work ran on it, with a load of 4 to 9, so the highest values can hold noise.

| Milliseconds | Runs | beehive snapshot, no tsconfig, p50 / p95 / max | zustand, p50 / p95 / max |
|---|---|---|---|
| First query with the start | 10 | 2068 / 2943 / 2943 | 1892 / 3381 / 3381 |
| Warm `overview` | 100 | 14 / 16 / 18 | 17 / 19 / 95 |
| Warm `definition` | 100 | 18 / 20 / 23 | 19 / 20 / 21 |
| Warm `references` | 100 | 341 / 621 / 766 | 47 / 50 / 92 |

No query in these runs failed. With 10 starts, p95 is the slowest one.

| Memory after 310 queries, RSS | beehive | zustand |
|---|---|---|
| `bee nav status`, 4 processes | 713 MB | 465 MB |
| `tsserver` | 456 MB | 257 MB |
| language server | 135 MB | 89 MB |
| Python and its watcher | 119 MB | 118 MB |

## `bee verify affected --base main`

Conclusion `unverified`, exit 3. All 8 planned duties passed, none was deferred. Clippy and the full test suite are green on e7770d5f6. The reason is 39 gaps of the feature map: 10 pages have no `bee-map` block and 29 changed files belong to no behavior.

## Judgment on the matrix

The three changes of the leader agree with the contract:

- Empty coverage reasons for a state that is not `ok` or `empty`: the contract says this.
- The reason `no_declaration`: it is in the closed list.
- The watcher is not a second backend: it is a child of the first Python process, and a real second backend is not.

Repairs in this round:

- One part for each of the six faults above.
- `complete` coverage with reasons is now a fault. The product passes.
- `text_match_through_link` now needs `ok`. It accepted any state before, so `stale` passed.
- The stand-in reads a file only when the open file is the checked path, gives `stale` when the file changed, and ends a start that hangs.

`prove-matrix <out dir> 6` on the finished matrix: all 39 deliberate faults are caught, all 11 controls on the stand-in are right, 0 wrong verdicts.

## Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine.

## Questions for the contract

- `query_secs` counts for each request to the backend, not for the command. With a server that takes 1.5 s for each request, `references` took 7.6 s with a limit of 3 s and gave `ok`. The contract does not say which one it means.
- A default export that is used under another name, in a project without a config, gives `empty`. The text has no other use of the name, so the rule holds, but the symbol has a use.

## Where the evidence is

Outside the shipped tree, on this machine: `.bee/tmp/nav/live/` has the programs and `out/` their results. Run one with `bash .bee/tmp/nav/live/run <file> <group>`: `kills.py client|python|hung|early|abandoned`, `race.py natural|forced folder|file`, `limits.py`, `semantics.py`, `mix.py`, `onboard.py`, `perf.py bee|zustand`. The matrix before this round is in `.bee/tmp/nav/matrix/before-snav-6/`.
