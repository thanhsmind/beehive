# Core journeys

These cases drive the real `bee` program the way a user or a runtime does: through the CLI, a hook event on stdin, or the installer. No case calls an internal function.

    bash .bee/verify/core/run-core --build --out <dir>
    bash .bee/verify/core/run-core --bee <binary> --only K1,K2-merge --out <dir>
    bash .bee/verify/core/run-core --build --extended K5-code-nav-full --out <dir>

- `--build` builds the program of this checkout. `--only` takes an id (`K1` is every K1 case) or the full name of one case.
- `--reverse` runs the cases in the opposite order.
- A run also runs the cases of `exceptions/`, after the others. Each of these makes its own project. `--without-exceptions` leaves them out.
- `--extended` runs a case of `extended/`, and only that case when `--only` is absent. No other run starts one: not a run with no `--only`, not `--only K5`, not `core_journeys.rs`. See "The extended part".
- `--with-exceptions` changes nothing. The runner still accepts it, because stored commands use it.

| Exit | Meaning |
|---|---|
| 0 | every case passes, the exceptions too. An extended case that did not run is named and does not change the code |
| 1 | a case fails, did not finish (`error`), or did not run because the run stopped |
| 2 | wrong arguments, no such case, no program, or a build that fails |
| 3 | every case that ran passes, and `--without-exceptions` left at least one out |

Results are in `<dir>/run-<time>-<pid>/results.jsonl`, and `<dir>/latest` names the last run. The runner does not remove `<dir>`.

## The managed run

The runner puts the heavy part of a run in `bee storage run --feature <name>` of the program that it tests. `<name>` is the last part of the branch name, so each feature has its own limit; it is `core-journeys` on `main`, with no branch, and for a name with other characters. The repository, the home folder and the folders of the cases are then in `data/` below `.bee/test-runs/<name>/` of this checkout. `<dir>` keeps the results, the logs and the files at the top level of each case folder. `docs/handbook/storage-budget.md` says when bee frees `data/`.

- A failed case, and a case that did not run, keep `data/` for 24 hours.
- On a host where bee may not remove, a passed run also keeps `data/`, and it counts against the limit. At the limit the run does not start and the exit code is 90. `bee storage status` names the command for the owner.
- With `--build`, a program that cannot run `bee storage` is an error. With `--bee`, such a program runs the cases with no managed run, all in `<dir>`, and the runner says so.
- Each Git repository of a run starts from an empty template folder, so it has no sample hook.

`cargo test` runs the cases too, through `packages/bee-rs/crates/bee/tests/core_journeys.rs`. There `<dir>` is `bee-core-journeys-<process id>` in the system temp folder. Each run of the test makes one such folder and nothing deletes it, so it stays until the system clears its temp folder. A failed test prints the path.

This file covers the runner, K1 to K4 and K10. K5 to K9 are in `README-install-and-gates.md`.

## One project for the whole run

The runner makes one git project, onboards it one time, commits it, and runs all cases in it, one after the other. It prints the order. The home folder, the temp folder and the global config folder are also made one time. In a managed run the temp folder is the one that bee gives. The project gets one skill only, `bee-hive`: onboard reads this checkout through a folder of links that leaves the other skills and the expertise out.

After each case the runner compares the project with its first state: branch, unsaved files, worktrees, branches, tags, stash, git operations, the project config, the git config, the global config, claims, reservations, live sessions, the phase, workers, handoffs, and if the last test record is red or green. When something is left, the case is an `error` that names it, and the run stops there. New commits on main and new rows in the stores are allowed.

On 2026-12-25, before `K5-code-nav` came, the whole set took about 35 seconds on a disk, without the build, and left about 2,100 files and folders (159 MB). With `--without-exceptions` it left about 1,600 (82 MB). `K5-code-nav` adds about 18 seconds and 240 files and folders. The whole set was not measured again with it. K1 to K4 alone take 9 seconds in memory and 18 on a disk, and leave about 850. No worktree stays. No case of K1 to K4 needs an exception.

The folder of the shared project holds a `.git` file that points to nothing. It stops git there, so a git command in a folder that is not a repository gives an error. Without it, git finds the repository around `--out`. The installer then fetched one tag with `--depth 1` into this repository and hid its older history (2026-12-25).

## Write a case

- Add one executable file `cases/<id>-<name>.py` or `.sh`. The runner finds it by its name. A file name with `_` after the id is a helper, not a case.
- The case gets `CORE_BEE`, `CORE_PROJECT` (the shared project), `CORE_OUT` (its own empty folder for evidence), `CORE_REPO`, `CORE_SOURCE` (the folder of links for a quick onboard) and `CORE_RESULTS`. The folder `cases/` is on the Python path, for exceptions too.
- It makes no other project. Only `K10-storage` makes a second one, because its claim is about two projects at the same time. A worktree from `bee worktree new` is allowed; let a bee command take it away again.
- Its features, cells, sessions, workers, branches and files start with its id, for example `k2-`. It reads its own rows in a store, never the last row or a total.
- At its end it puts the config back, ends its features, releases its claims and sessions, and leaves main clean. `K1_sandbox.py` does this in `Case.leave`.
- It takes its decisions back with `bee decisions redact`. An active decision can stop the gate of a later case, and the runner does not look for it, because new rows are allowed.
- It adds one JSON line to `CORE_RESULTS`: `case`, `outcome` (`pass`, `fail` or `error`), `expected`, `actual`, `evidence`, `reproduce`. A case with no line, or a pass with a red exit code, counts as `error`.
- It stops with `error` when bee reads another global config than the one of the run.
- It also has an allowed side, so a program that refuses everything does not pass.
- Prove the case: seed a fault in a scratch clone and see the case fail for that reason.

A scenario that cannot run in the shared project goes to `exceptions/<id>-<name>.py`, with a line `REASON = "..."`. With `--without-exceptions` the runner prints it as `not run` with that reason, writes the outcome `not-run`, and never counts it as a pass.

## The extended part

`extended/K5-code-nav-full.py` holds the 55 scenarios of the setup of `bee nav`. The owner decided on 2026-12-26 that a default run has one small case for this, `K5-code-nav`, so the full case runs only on request:

    bash .bee/verify/core/run-core --build --extended K5-code-nav-full --out <dir>

Each run without it prints `not run  K5-code-nav-full` with what stays without proof, and writes a row with the outcome `not-run` in `results.jsonl`. It is never counted as a pass. `cargo test` shows these lines only when the test fails; the row is always in the results. Run the full case after a change of `scripts/code-nav/` or of the `code_nav` functions in `scripts/install.sh`: no default run and no `bee verify affected` does it for you.

A file in `extended/` has a line `REASON = "..."` that names what only it proves.

## What each case proves

| Case | Must be refused, or must not change | Allowed side |
|---|---|---|
| `K1-write-guard` | Reads of secret files, writes outside the project, writes and deletes of bee's own files, hidden forms of these commands, `git stash`, work before the gate, another project, the config of all projects, an added code comment | Ordinary reads, writes, patches, deletes and commits |
| `K1-outward-push` | A worker, or a session with no name, pushes from a worktree, writes to GitHub or starts an agent. A worktree cannot turn its own guard off. | Reads of GitHub, the release script, a push from the main checkout |
| `K1-role-guards` | A worker leaves its role, a reader writes, a supervisor changes something, a worker of a cell starts the full suite, an agent starts with no role, a known bad package is installed | The ordinary work of each role, a clean package, no answer from the package service |
| `K1-pi-and-agy` | The same events through the pi extension and the agy adapter. Both refuse when they cannot decide: no program, or broken input. | Ordinary work is not blocked in pi, and is a question to the user in agy |
| `K2-merge` | No test record, a red one or an old one; a dirty worktree; a dirty main; a file of the user in the way; a conflict; a wait for the user, also when the work has no lane; an objection of a worker with no answer. After each refusal both branches and all files are the same. A merge from inside the worktree changes nothing and moves the session out first. | The exact bytes of both sides are in main and committed. A finished feature may close. |
| `K3-worktree-removal` | `prune` and the cleanup after a merge keep a worktree with a live session, unsaved, staged or unmerged work, a git operation in progress, its own notes, or a wait for the user. Each state is refused with its own reason. `bee tmp sweep` keeps the scratch files of a feature in work. | A finished worktree and its branch go. The scratch of a feature that has ended goes |
| `K4-claims-and-caps` | Eight sessions claim one cell and one wins. A cell that is not the one of the approved plan is refused, and so is a cap with a red, unknown or empty proof. The tests door of `bee close` blocks a code cell with no tester. Eight writers at once lose no row. One file has one holder, also through a folder that holds it. The lock of a program that still runs is not taken. A write that stops in the middle leaves the old file whole. | A green proof caps the cell, and a tester opens the door. Each worker holds its own file. The lock of a program that died is taken over. |
| `K10-storage` | Two projects at the same time stop at their own small limit, and the next start is refused. A tree of empty files and a process that leaves the group do not get past the limit. A preview, a refused removal, a config, a variable and a session start change no file of a run and no target of its links. A live run, a changed or absent owner record, `data/` that became a link, and a folder that bee did not make stay and are named. Two copies of one shared sample do not change each other. A full cache and a full log lose nothing. New scratch data above the limit stops the next write, and `bee test` at the limit is red. | A small run passes beside a full one. Ten runs in one folder pass until the limit, and then add nothing. Old scratch data blocks no project. |

The drives `comment-guard`, `worker-outward-guard`, `worktree-and-close` and `cells-and-proof` of `control-bee` make their own project, so the cases hold the same checks and do not call them.

## Seeded faults

Each fault was seeded in a scratch clone of this checkout, built there, and undone. The case then ran alone in its own shared project. "First failed check" is the name in `checks.jsonl`.

| Case | Fault in the product | First failed check | What the program did |
|---|---|---|---|
| `K1-write-guard` | `is_secret_path` always says no | `approved: Read .env` | let the read through; 8 checks fail, all about secret files |
| `K1-write-guard` | the search for an added comment finds nothing | `comment: an added comment` | let the comment through; no other check fails |
| `K1-outward-push` | the outward guard does not know the word `push` | `git push origin main` | let the push through; 10 checks fail, all about a push |
| `K1-role-guards` | the worker check returns no answer | `worker: git push` | exit 0; 9 worker checks fail |
| `K1-role-guards` | the full suite check returns no answer | `worker of a cell: make check-all` | exit 0; all 6 full suite checks fail |
| `K1-role-guards` | the refusal of an agent with no role is an allow | `model: no tier` | exit 0; 3 model checks fail |
| `K1-role-guards` | the prefix of a malware advisory is wrong | `install: pip install evilpkg==1.0.0` | exit 0; all 5 bad installs pass |
| `K1-pi-and-agy` | the pi extension drops a refusal of the hook | `pi idle: write` | no block; 10 pi checks fail, no agy check |
| `K1-pi-and-agy` | the agy adapter drops a refusal of the hook | `agy idle: write_file` | asks the user where it must refuse; 11 agy checks fail |
| `K2-merge` | the check for a dirty main never refuses | `an unsaved edit in main` | merged over it; the next check names the moved head and files |
| `K2-merge` | a merge from inside the worktree reports the wrong operation | `a merge from inside the worktree moves the session out first` | gave `exit-worktree`; no other check fails |
| `K3-worktree-removal` | the search for live sessions reads a wrong folder | `prune: a live session` | removed the worktree and its branch |
| `K4-claims-and-caps` | a claim replaces the claim that is there, and the cell need not be open | `race-0: one claim wins` | 2 to 4 of 8 sessions won the same cell |
| `K4-claims-and-caps` | the store lock lets everyone in | `state, round 0: each reported worker is there once` | 8 writers were told yes, 3 to 7 rows were kept |
| `K4-claims-and-caps` | the check for the kind of proof accepts every word | `cap with a red unit proof` | capped the cell with the proof word `red:unit` |

Two first faults were too weak and are not in the table. With only the word `red` let through, the list of proof kinds still refuses it. With the claim file and its gate open to all, the status of the cell still refuses the second claim. The program stayed correct in both, except for its message.

## Faults of list 1

An old test caught each of these faults, and the removal of the old tests loses that test. The patches are in `.bee/spikes/remove-old-tests/faults/`, and the harm of each one is in `docs/history/remove-old-tests/reports/faults-before.md`. Each patch was built alone in a scratch clone, and the case then ran on that program. The table names the check that turned red. O1, O3, G1, G3, G4 and T2 are in `README-install-and-gates.md`.

| Fault | Red check |
|---|---|
| M2 | `K2-merge.py`, "work with no lane waits for the user too" |
| M5 | `K2-merge.py`, "the objection of a worker has no answer" |
| P3 | `K4-claims-and-caps.py`, "a file inside a folder that another worker holds" |
| X1 | `K4-claims-and-caps.py`, "a feature whose code cell has no tester does not close" |
| S4 | `K1-role-guards.py`, "install: npm i evilpkg@1.0.0" |
| B3 | `K1-pi-and-agy.py`, `agy approved: replace_file_content {"TargetFile": "<project>/.bee/state.json"}` |
| Q1 | `K4-claims-and-caps.py`, "the lock of a program that died does not stop the next write" and "the lock of a slow program that still runs is not taken" |
| Q2 | `K4-claims-and-caps.py`, "a write that stops in the middle leaves the old file whole" and "a reader that began before the write reads one whole file" |
| Q3 | `K3-worktree-removal.py`, "tmp sweep: the scratch of a feature in work" |

Two of these checks need no luck with the time:

- Q1: the case writes a lock that is two minutes old, one time with the number of a dead program and one time with its own number. So it waits for nothing.
- Q2: the case gives `bee config set` a file size limit of half the config file, so the write stops at the same byte each time. The reader opens the file, reads half, lets bee write, and reads the rest.

## What is not proved

The shared project has one skill and no expertise files, so no case of K1 to K4 sees a project with the full install.

| Case | Not covered | Windows |
|---|---|---|
| `K1-write-guard` | A Bash command that sets the variable for the global config folder. The gaps in the next section. | Not known: some rows use `/etc` paths |
| `K1-outward-push` | A real push and a real GitHub. Only the answer of the guard is read. | Able by design |
| `K1-role-guards` | The real package service and Paseo: both are fakes. The test writes the job file that `bee herding run` writes in real work. | Able by design |
| `K1-pi-and-agy` | A live pi or agy agent. The events are the shape that the adapters read. Needs `node`. | Not known: some rows use `/etc` paths |
| `K2-merge` | Submodules, links, companion repositories, two merges at once | Needs `sh` for the test command |
| `K3-worktree-removal` | `WORKTREE_MERGE_CLEANUP_DIRTY`, which the CLI cannot reach (gap 6). A session that stopped long ago. | Able by design |
| `K4-claims-and-caps` | More than one machine, a loss of power in the middle of a write, a claim that is too old | The check for a stopped write needs the file size limit of Unix |
| `K10-storage` | Each claim that needs a real removal; see the next section. No fault was seeded for this case. | Not known: it uses `/proc`, `sh` and links |

No case ran on Windows or macOS.

### The claims of K10 that do not run

`K10-storage` removes nothing. It writes each claim to `claims.jsonl` as `passed`, `failed` or `not run`, and its result line gives the three numbers. A claim with no check is `not run`. These claims are always `not run` here, because each one needs a real removal:

- a removal leaves each file outside `data/` with the same SHA-256
- `data/` is gone after a pass, and 24 hours after a failure
- a cache entry goes to make room for a new one
- the oldest copy of a log goes when the host permits it

The ignored tests in `storage_contract.rs`, `storage_cache.rs` and `storage_logs.rs` hold them. The owner or CI runs these tests with `BEE_STORAGE_REMOVAL_TESTS=1`. On a host that lets an agent remove, `K10-storage` fails, because its refusals are for a host that says no.

`numbers.json` in the folder of the case has the limits, the charge, the entries and the repositories of the run.

## Gaps of the present program

The cases do not assert these, because the present program behaves this way. No case turns red for them. Send a hook row like this, from the root of a project with an approved feature:

    printf '%s' '{"hook_event_name":"PreToolUse","cwd":"'"$PWD"'","tool_name":"Bash","tool_input":{"command":"cat .env"}}' | .bee/bin/bee hook write-guard; echo $?

1. Bash can read a secret file. Exit 0 for `cat .env`, `source .env` and `rg x .env`. The Read and Grep tools are refused for the same file.
2. Bash can delete the store, the history or all unsaved work. Exit 0 for `rm -rf .bee`, `rm -rf .bee/cells`, `rm -rf .git`, `find . -delete`, `git clean -fdx` and `git reset --hard`, when no other worker is live.
3. An agent can write a secret file: `"tool_name":"Write","tool_input":{"file_path":".env","content":"x"}` gives exit 0.
4. The example file with no secret is refused: `"tool_name":"Read","tool_input":{"file_path":".env.example"}` gives exit 2.
5. A refused merge can still commit the store files of bee to main. Run `bee backlog add --type friction --title x --severity P3 --layer core`, then `bee worktree merge --id <id> --detached --json` for a worktree with unsaved work. The merge is refused, and `git log -1` on main shows a new commit with `.bee/` files only. `K2-merge` checks that nothing else moves.
6. `bee worktree merge --id <id> --detached --cleanup --json` never gives `WORKTREE_MERGE_CLEANUP_DIRTY` for unsaved work, because the merge refuses the dirty worktree first.
7. A pause note does not keep its worktree. Run `bee state handoff write --kind pause --feature <feature> --next-action "go on"` in a worktree, then `bee worktree prune --older-than-days 0 --json` in main. The note is in the main store, and the worktree is removed when nothing else holds it.
