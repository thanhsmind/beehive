# Verification of bee nav: matrix N01 to N11, break attempts and numbers

**Result of round 2, commit e22f45be4: rejected.** All six faults of round 1 are repaired. Own cases found three other faults against the contract. Fault 7 alone is enough to reject: it gives `empty` with the coverage `complete` for a symbol that has a use.

| Round | Commit | Program, SHA-256 | Result |
|---|---|---|---|
| 2 | e22f45be4 | `abacd8af…e8dd` | rejected, faults 7 to 9 |
| 1 | e7770d5f6 | `fd6ef1a2…eeb1` | rejected, faults 1 to 6 |

Both rounds: 2026-12-26, Linux, the real SWELSP, built with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml`. The writer of this page did not write the product code. Each number in the part "Round 2" is from e22f45be4, unless the line names e7770d5f6.

## Round 2, commit e22f45be4

### The matrix

The matrix as the leader gave it has no failed part (exit 3, 25 s). With one part for each new symptom, N05 and N06 fail (exit 1, 68 s).

| Case | Result | Parts that pass | What does not pass |
|---|---|---|---|
| N01 | not_run | 3 of 4 | `entry_from_old_map` needs the map of v3.4 |
| N02 | pass | 4 of 4 | |
| N03 | not_run | 4 of 5 | `same_id_one_write` needs the map of v3.4 |
| N04 | pass | 7 of 7 | |
| N05 | **fail** | 15 of 18 | `frozen_backend_and_a_full_line` (fault 8), `start_frozen_in_its_first_moment` and `stop_in_the_first_moment` (fault 9) |
| N06 | **fail** | 6 of 8 | `default_export_outside_the_config` (fault 7); `old_checks_stay` is not_run, it needs slice 2 |
| N07 | pass | 6 of 6 | |
| N08 | pass | 6 of 6 | |
| N09 | pass | 7 of 7 | |
| N10 | not_run | 1 of 2 | `live_application` needs an application with permitted test data |
| N11 | not_run | 7 of 8 | `map_is_readable` needs the map of v3.4 |

### New faults

#### 7. `empty` and `complete` for a default export that the project config does not cover (N06)

The contract says: when no project config lets the server follow a default export, the answer is `ok` with `no_project_config`, and never `empty`. The code looks only for the absence of each config in the project (`references.rs:204`). A config that exists and leaves the importing file out has the same effect on the server.

`src/a.ts` has `export default function makeThing()`. The importing file has `import build from "./a.ts"` and a call of `build()`.

| Project | Expected | Actual |
|---|---|---|
| no config | `ok`, `partial` | `ok`, `partial`, `no_project_config` |
| `tsconfig.json` with `include: ["src"]`, the import is in `scripts/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |
| `tsconfig.json` with `files: ["src/a.ts"]`, the import is in `src/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |
| the only config is `tools/tsconfig.json`, both files are in `src/` | `ok`, `partial` | **`empty/no_reference`, `complete`** |

Tests or scripts outside `include` are common, so an agent can meet this in daily work. The fallback searches for `makeThing`, and that name is not in the importing file, so it does not help. Reproduction: `attack.py exports`.

#### 8. No end, also for `stop`, when a frozen backend has a full line (N05)

`UnixStream::connect` has no time limit (`backend.rs`, `Lines::send`), and the backend listens with a line of 32. A connection stays in the line after its caller is gone. When the backend process is frozen (SIGSTOP) and the line is full, the next connect waits for ever.

| Case | Result |
|---|---|
| 4, 8, 14, 24 or 28 callers at the same time | each ends with `timeout/start` after at most 16.2 s; the next query is `ok` |
| 32 callers | 1 has no end in 45 s, and `bee nav stop` has no end |
| 40 callers | 8 have no end in 45 s, and `bee nav stop` has no end |
| 25 searches one after the other, then one query | the query ends with `timeout/start` after 16.2 s |
| 40 searches one after the other, then one query | the query and `bee nav stop` have no end in 45 s |

The last case needs no parallel work. The hook connects at each search, keeps its 400 ms, and never ends the frozen backend. e7770d5f6 has the same fault, so the repair did not bring it in. Reproduction: `attack.py queue`, `queuemore` and `filled`.

#### 9. A backend with no record cannot be stopped, and now it blocks the worktree (N05)

The backend holds `backend.lock` from its first moment, but its record comes some 30 ms later. In that time `bee nav stop`, the mode `off` and a new start find no process to end.

| Case, the caller is gone in each | e7770d5f6 | e22f45be4 |
|---|---|---|
| The process is frozen before its record, then 3 queries | `ok`, 3 of 3 | `timeout/start` after 8 s, 3 of 3; also after `bee nav stop` |
| Caller killed 8 to 25 ms after the start, then `bee nav stop` | the backend lives, 5 of 5 | the backend lives, 5 of 5 |
| The same, then a query with the mode `off` | the backend lives, 5 of 5 | the backend lives, 5 of 5 |

The first line is new with the lock: `stop` answers `ok` with nothing stopped, each query fails, and only a kill by hand helps. The window is short, so this is rare. In the other two lines the backend is usable and has its normal idle time. Reproduction: `attack.py stopped` and `halted`. The stand-in writes the record in the caller, directly after the start of the process, and passes these parts.

### The six repairs

Each was checked with the probe that found the fault.

| Fault of round 1 | Result on e22f45be4 |
|---|---|
| 1. The fallback search waits for stdin | repaired: with an open pipe as stdin each command ends with the right text |
| 2. `empty` for a tracked file that is ignored | repaired: 2 of 2 uses, with and without a config, and a `git grep` command joins the fallback |
| 3. `ok` with the version of other bytes | repaired: 0 of 201 `ok` answers in 3801 queries on a file that changes all the time |
| 4. Text from outside through a swapped folder | repaired: 24 queries with a forced swap, all `stale`; 3856 queries during 96174 swaps by chance, no outside text or digest |
| 5. A caller killed early breaks the next query | repaired: 40 of 40 next queries `ok` |
| 6. A start that hangs has no end | repaired: 3 of 3 end by themselves, at most 8.3 s after the kill with `start_secs` 8 |

The new contract lines: the query limit holds over all requests (with 1.5 s for each request and a limit of 3 s, `definition` and `references` give `timeout/query` after 3.4 and 5.2 s, the cleanup included). One read holds. The default export holds only without any config, see fault 7.

### Attacks that the product held

| Attack | Runs | Result |
|---|---|---|
| Kill of the caller, 0.02 to 2.05 s after the start | 30 | 30 next queries `ok`, one backend |
| Kill of the caller and Python; also with a server that ignores its end | 44 | nothing stays after at most 2.1 s, or after the next `bee nav` |
| Kill of Python, its watcher, the language server or `tsserver` at 5 moments of a start, the caller lives | 20 | the next query is `ok` and one backend lives, each time |
| 48 first queries at the same time in two worktrees | 1 | 48 `ok` with the bytes of the own worktree, two backends; only the two Python processes hold the lock |
| 8 first queries at the same time | 6 | 48 of 48 `ok`, one backend each time |
| `stop` 4 to 900 ms after a start, the caller lives | 12 | nothing breaks; up to 30 ms `stop` finds nothing and the query is `ok`, later the query gives `backend_failed` |
| A frozen backend with a record, one caller | 2 | `timeout/start` after 14 to 16 s, then `ok` |
| A query during the end of a backend whose query hung | 30 | `ok`, one backend |
| A server that is ready before, near and after `start_secs` + 1 | 12 | `ok` or an honest `timeout/start`, never two backends |
| The hook with a frozen or a busy backend | 2 | silent after 0.40 s, exit 0 |
| Fallback commands from a subfolder, a sister folder and a linked folder; names with quotes, spaces, a line end, `$(…)`, `*`, `[id]`, a first `-`, `:(top)`, `$`, and a name that is not ASCII | 45 | each command finds the name; no name was run as a command |
| References over 1502 files, a symbol with uses in 375 files, the default limits | 16 | all `ok`; `references` cold 2.3 to 3.0 s with the start, warm 0.6 to 0.8 s |
| Fresh onboard and upgrade, mode off | 2 | no text, no process, no log |

### A risk in the contract: 3 s for the whole command on a busy machine

The code does what the contract says. The effect is large when other work slows the machine:

| Warm `references` on the beehive snapshot | e7770d5f6 | e22f45be4 |
|---|---|---|
| Load near 31 from other work, both programs in turn | 5 of 5 `ok`, p50 3.1 s | 0 of 5 `ok`, `timeout/query` after 7.1 to 9.2 s |
| 16 and 32 busy loops, both programs in turn | 49 of 49 `ok` | 49 of 49 `ok` |

A timeout also stops the warm backend, so the next query starts cold and is slower. In one run of 100 queries this gave two timeouts in sequence, and the session was paused: 67 more queries got `backend_paused`. Raising the default of `query_secs` would lower this risk. That is a choice for the contract.

### Numbers

Wall time of the `bee` command, one caller. The machine has 16 cores, and other work gave a load of 8 to 36, more than in round 1. So compare the programs only in the table where they ran in turn.

| Milliseconds, e22f45be4 | Runs | beehive snapshot, p50 / p95 / max | zustand, p50 / p95 / max |
|---|---|---|---|
| First query with the start | 10 | 1580 / 1851 / 1851 | 1670 / 1802 / 1802 |
| Warm `overview` | 100 | 15 / 17 / 18 | 16 / 19 / 22 |
| Warm `definition` | 100 | 18 / 19 / 34 | 18 / 21 / 22 |
| Warm `references` | 100 | 712 / 2223 / 3070 | 46 / 53 / 100 |

The beehive numbers are from two runs. The first run had more load: start 4244 / 4439, `overview` 47 / 59, `definition` 60 / 80. The second run is the one with the pause above, so its `references` line has no meaning, and the table takes that line from the first run.

| Milliseconds, both programs in turn, p50 / p95 | Runs for each | e7770d5f6 | e22f45be4 |
|---|---|---|---|
| First query with the start | 10 | 1583 / 2102 | 1587 / 2868 |
| Warm `overview` | 60 | 121 / 225 | 121 / 248 |
| Warm `definition` | 60 | 20 / 46 | 20 / 39 |
| Warm `references` | 60 | 283 / 539 | 278 / 526 |

The repair did not make a warm query slower. With 10 starts, p95 is the slowest one.

| Memory after 310 queries, RSS, e22f45be4 | beehive | zustand |
|---|---|---|
| `bee nav status`, 4 processes | 768 MB | 460 MB |
| `tsserver` | 510 MB | 251 MB |
| language server | 137 MB | 90 MB |
| Python and its watcher | 120 MB | 117 MB |

### `bee verify affected --base main`

Conclusion `unverified`, exit 3. All 8 planned duties passed, none was deferred. Clippy and the full test suite are green on e22f45be4. The reason is 39 gaps of the feature map, as in round 1.

### Judgment on the matrix

- The change of the leader at `cases.py:666` is right. `rg` prints files in any order, and the part asks if the command ends and finds the same lines. The order says nothing about that.
- That part had a hole: two empty outputs were equal. It now also needs exit 0 and some output. The product passes.
- Four new parts: three in N05, one in N06. The stand-in passes them.
- `prove-matrix <out dir> 8`: all 39 deliberate faults are caught and 10 of 11 controls are right. The control N06 hit a `timeout/query` at a load near 45. Alone it has no failed part.

### Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine. The repair of fault 4 has its own code there (`F_GETPATH`), and nothing has run it.

### Question for the contract

`rg` skips what `.ignore` and `.rgignore` name, and git lists those files. In such a project the fallback finds no use in them. The contract does not say if the fallback must.

### Where the evidence is

`.bee/tmp/nav/live/out/r2-*.txt` has the results. The new probes are `attack.py <group>`, `load.py`, `tail.py` and `pair.py` in `.bee/tmp/nav/live/`. `PROBE_BEE=bee.e7770d5f6` runs the old program, which is kept in `bin/`. The matrix before this round is in `.bee/tmp/nav/matrix/before-round-2/`.

## Round 1, commit e7770d5f6

Program: commit e7770d5f6, built with `bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml`, SHA-256 `fd6ef1a2…eeb1`, with the real SWELSP. Date: 2026-12-26, on Linux. The writer of this page did not write the product code.

**Result: rejected.** The matrix that the leader handed over has no failed part in three runs. Own cases then found six faults against the contract. Each is now a part of the matrix, so N05, N06, N08 and N09 fail until the product changes.

### The matrix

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

### Faults in the product

#### 1. The fallback search never ends in the shell of an agent (N05)

The contract says that a user can run the fallback commands as they are. For a symbol the command is `rg -n -w -F -- 'name'`, with no path. Then `rg` reads its stdin when that is a pipe or a socket, as it is in the Bash tool of an agent.

| stdin | Expected | Actual |
|---|---|---|
| a socket, in the Bash tool of this session | the matches | no output, stopped by a 4 s limit |
| an empty closed pipe | the matches | exit 1 and no match, which reads as "no use" |
| `/dev/null` | the matches | the matches |
| any, with the path `.` added | the matches | the matches |

The command is made at `verbs/nav/model.rs:388`. The matrix gave each command `/dev/null`, so it did not see this.

#### 2. `empty` for a symbol that has uses (N06, D5)

`empty` is allowed only when the text of the project has no other use of the name. In a project without a TypeScript config, a file that git tracks although `.gitignore` matches it holds an import and a call.

- Expected: not `empty`, and the file named in the answer.
- Actual: `empty/no_reference`, `total` 0, `unconfirmed` empty, coverage `partial` with only `no_project_config`.
- Cause, from the code: the files come from `git ls-files -co --exclude-standard`, which lists that file. The text search is `git grep --untracked` (`definition.rs`, `holders`), which skips it.
- The fallback `rg` skips it too. With a `tsconfig.json` both uses are found.

#### 3. `ok` with the version of other bytes (N08)

`document.version` comes from a first read. The outline and the text come from a second read, and only the second read is checked again at the end.

- Reproduction: start `overview` with no backend and change the file after 0.4 s.
- Expected: `stale/content_changed`, or the version of the bytes that the symbols come from.
- Actual: `ok`, `complete`, the symbols of the new bytes and the version of the old bytes.
- With a warm backend and a file that is replaced each 4 to 14 ms, 423 of 1269 `ok` answers had the version of other content.

#### 4. Text from outside the root when a folder becomes a link (N09)

Rust opens the file and then checks its path. Python checks the path and then opens it. Neither ties the check to the open file.

| Schedule | Result |
|---|---|
| forced: the folder is a link at each open and a folder at each check | `definition` gives `ok`, `complete` and the text of the file outside |
| by chance: 49531 swaps in 35 s, 2000 queries | no answer had the outside text; 18 had the digest of the outside file, 3 of them `ok` |
| the file itself is swapped, not its folder | no outside text and no digest, forced or by chance |

The forced case uses a preload library that swaps two names around each open. It changes no byte of `bee`. The swap needs a program with the rights of the user, so this is a race and not an open door. The contract still says that Bee never reads such a file.

#### 5. A caller killed early makes the next query fail (N05)

A kill in the first 30 ms of a start leaves a Python process that no record names yet. The next query starts a second one, the two share one folder, and the query gives `error/backend_failed`.

- Kills each 4 ms from 6 to 82 ms: 8 of 40 next queries failed, all after a kill at 6 to 26 ms. The query after that was `ok` each time, and no process stayed.
- Expected: `ok`. The failure also counts toward the pause of the session, which needs two in sequence.

#### 6. A start that hangs has no end when its caller is gone (N05)

Only the caller holds the start limit. The idle time counts only after the start. So when the caller is killed while the server hangs in its start, nothing ends the processes.

- Reproduction: a language server that never answers, `idle_secs` 3, SIGKILL of the caller after the server appears.
- Expected: the backend ends itself.
- Actual: two Python processes and the server were alive after 60 s, in 3 of 3 runs. The probe stopped there, so the real end is not known.
- The next `bee nav` command ends them, also with the mode `off`.

### Break attempts that the product held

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

### The other checks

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

### Numbers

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

### `bee verify affected --base main`

Conclusion `unverified`, exit 3. All 8 planned duties passed, none was deferred. Clippy and the full test suite are green on e7770d5f6. The reason is 39 gaps of the feature map: 10 pages have no `bee-map` block and 29 changed files belong to no behavior.

### Judgment on the matrix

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

### Not run

- The map of v3.4, the duties of slice 2, a live application and the A/B run: none is available in this base.
- macOS: no machine.

### Questions for the contract

- `query_secs` counts for each request to the backend, not for the command. With a server that takes 1.5 s for each request, `references` took 7.6 s with a limit of 3 s and gave `ok`. The contract does not say which one it means.
- A default export that is used under another name, in a project without a config, gives `empty`. The text has no other use of the name, so the rule holds, but the symbol has a use.

### Where the evidence is

Outside the shipped tree, on this machine: `.bee/tmp/nav/live/` has the programs and `out/` their results. Run one with `bash .bee/tmp/nav/live/run <file> <group>`: `kills.py client|python|hung|early|abandoned`, `race.py natural|forced folder|file`, `limits.py`, `semantics.py`, `mix.py`, `onboard.py`, `perf.py bee|zustand`. The matrix before this round is in `.bee/tmp/nav/matrix/before-snav-6/`.
