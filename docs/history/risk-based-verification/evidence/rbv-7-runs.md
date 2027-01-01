# rbv-7: commands and short outputs

Program: built one time from this checkout at `1c8a9b710`, version 2.145.0. `RUN` is the run folder of the one throwaway repository. `repo` in it is the main checkout; `repo--wt--cells`, `repo--wt--door` and `repo--wt--ign` are its worktrees, made by `bee worktree new`.

Each call is `bash .bee/verify/verify-app/control-bee cli -- <bee args>`, with `VERIFY_CWD=<worktree>` to run in a worktree. The helper sets a session of its own and a global config folder of its own.

Limits of the setup:

- The worker guard refused `bee gate` for this worker, so no gate was approved. The cells of the fixture were written as JSON test data into the throwaway repository. No bee state of this project was edited.
- The same guard names `bee dispatch`, `bee herding run` and `bee worktree merge`. None of them was run, also not in the throwaway repository. The merge door was read with `bee orient --json`, whose `proof` facts come from the same function `verdict` in `worktree/full_suite.rs`.
- The delete guard refused the first place of the throwaway repository in `/tmp`, so it is in the ignored `.bee/tmp/` of this checkout.
- The test command of the fixture is `sh check.sh`. It prints the tracked file `count.txt`, and with `MUTATE=1` it also edits `src/b.txt`.

## Cell verify

`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- upkeep verification status --json`: exit 0. It lists one cause, `UC-527e129372`, `confirmed`, `cells/handlers_close.rs`, `cap_cell_with_origin`, with 3 pieces of evidence.

## Test record and merge door

Commands: edit, `bee test`, `git commit`, `bee orient --json`.

```text
--- A1 run on diff one, commit diff two
   ✓ sh check.sh (0.0s)
   next: green (record: .bee/logs/test-results.json) — back to what you were doing
   [bee] test 72ms
   door: old - the worktree has a bee test record older than a later code change (src/a.txt)

--- A1b two uncommitted diffs on one HEAD give two trees
   trees: 5b9d9da1e4fcb004bc3cd564d75185dd1ee28755 6908b5f997eb1041432f58573d553b2fd2f20a3a

--- A2 the tested uncommitted content is committed with no change
   door: fresh - the record is green and no code changed after it

--- A3 a page in docs changes after the run
   door: fresh - the record is green and no code changed after it

--- A7 the same record without the new fields
   door: old - the worktree has a bee test record that does not name the checkout and the content that ran

--- A4 a true green record of the main checkout is copied in
   door: old - the worktree has a bee test record of another checkout (RUN/repo)

--- A4b an unreadable tree
   door: old - the worktree has a bee test record whose content cannot be compared: git diff failed: fatal: bad object 00000000000000000000000000000000000000ff

--- A9 a record written by hand with the true tree, no run
   door: fresh - the record is green and no code changed after it

--- A3b a mapped prompt changes after the run
   door: fresh - the record is green and no code changed after it
   door: old - the worktree has a bee test record older than a later code change (prompts/p.md)

--- A5 an input changes during the run
   ✓ sh check.sh (0.0s)
   ✗ inputs changed during the run: src/b.txt
   next: run bee test again with no edit during the run — fix before capping
   [bee] test 40ms
   door: red - the worktree has a bee test record that is not green

--- A6 a full run of zero tests
   ✗ sh check.sh (0.0s, exit 0)
   next: bee test: this command ran 0 tests, so it proves nothing — fix its filter in commands.test or test_impact — fix before capping
   [bee] test 49ms
   door: red - the worktree has a bee test record that is not green

--- A6b output with no count is not a zero-test run
   ✓ sh check.sh (0.0s)
   next: green (record: .bee/logs/test-results.json) — back to what you were doing
   [bee] test 42ms

--- index of the checkout is untouched and no temp index is left
   none left
```

## Cell run and cap

Commands: `bee test --cell <id>` in the worktree, then from the main checkout `bee cells cap --id <id> --files <list> --report <json> --no-mistakes --no-knowledge-used --no-principle-used --json`.

```text
--- B1 green:unit with no run
   REFUSED: capCell: cell "c-none" needs 1 answer(s) before it caps:
- no run record backs this pass. FIX: bee test --cell c-none

--- B2 red run
   ✗ sh check.sh && false (3 ms)
   test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
   next: fix the red, then bee test --cell c-red
   REFUSED: capCell: cell "c-red" needs 1 answer(s) before it caps:
- the recorded run is red. FIX: bee test --cell c-red

--- B2 zero tests
   ✗ echo 'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out' (1 ms)
   bee test: this command ran 0 tests, so it proves nothing — fix the filter in the verify of the cell
   next: fix the red, then bee test --cell c-zero
   REFUSED: capCell: cell "c-zero" needs 1 answer(s) before it caps:
- the recorded run ran zero tests. FIX: bee test --cell c-zero

--- B2 a run in the main checkout
   REFUSED: capCell: cell "c-none" needs 1 answer(s) before it caps:
- the run record is of another checkout, RUN/repo and not RUN/repo--wt--cells. FIX: bee test --cell c-none

--- B2 the verify changed after the run
   REFUSED: capCell: cell "c-none" needs 1 answer(s) before it caps:
- the run record is of another command, "sh check.sh". FIX: bee test --cell c-none

--- B1 true run, then cap
   ✓ sh check.sh (2 ms)
   next: green — cap cell c-none with this verify as the proof command
   CAPPED c-none proof_run = {"ran_at": "2027-01-01T16:39:03.270Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "1a5a51022752e5348718c5171c4b5249f264124b", "tests_run": 3}

--- B3 run record written by hand, no run
   CAPPED c-forge proof_run = {"ran_at": "2027-01-01T00:00:00.000Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "d21e453ac37a740062f0caf30539a1dd1e23179f", "tests_run": 3}

--- B4 + B8 two workers in one worktree: c-one runs and commits, c-two then edits and commits a skill at HEAD
   CAPPED c-one proof_run = {"ran_at": "2027-01-01T16:39:03.620Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "02953a0b9f95e21ffd50d87f8db2b6a87e207cfd", "tests_run": 3}

--- B8 the cell that owns the skill commit is asked for it
   REFUSED: capCell: cell "c-two" needs 1 answer(s) before it caps:
- capCell: SYNC_DOOR — cell "c-two" affects_skills prediction does not match touched skills/** paths. Difference: touched but unpredicted: skills/two/SKILL.md. FIX: update affects_skills with `bee cells update --id c-two --stdin` (or touch the predicted skills), or pass --sync-ack "<reason>" to cap anyway (the reason is recorded on trace.sync_ack and trace.devia

--- B8 a short list does not hide the skill
   REFUSED: capCell: cell "c-two" needs 1 answer(s) before it caps:
- capCell: SYNC_DOOR — cell "c-two" affects_skills prediction does not match touched skills/** paths. Difference: touched but unpredicted: skills/two/SKILL.md. FIX: update affects_skills with `bee cells update --id c-two --stdin` (or touch the predicted skills), or pass --sync-ack "<reason>" to cap anyway (the reason is recorded on trace.sync_ack and trace.devia

--- B5 two trailer commits: run, commit f (changed after the run), commit g, list only g
   CAPPED c-split proof_run = {"ran_at": "2027-01-01T16:39:04.123Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "1421297338822917eeef3fe374504e060b536a12", "tests_run": 3}

--- B6 green:live with a missing file, an empty file, a real file
   REFUSED: capCell: cell "c-live" refused — the green:live evidence path "docs/evidence/none.txt" does not exist or is empty, looked in RUN/repo--wt--cells and RUN/repo; the proof line ends with that path and nothing else. FIX
   REFUSED: capCell: cell "c-live" refused — the green:live evidence path "docs/evidence/empty.txt" does not exist or is empty, looked in RUN/repo--wt--cells and RUN/repo; the proof line ends with that path and nothing else. FIX
   CAPPED c-live proof_run = null

--- B7 a test verify capped as green:static with no run
   REFUSED: capCell: cell "c-static" needs 1 answer(s) before it caps:
- its proof result "green:static" is weaker than this cell's floor green:unit. Run the proof that green:unit asks for, or say why in a deviation and ask the leader. Never write a result that no run showed: the cell may stay open as unverified with the list of what is missing.

--- a cell file that changed after the run
   REFUSED: capCell: cell "c-other" needs 1 answer(s) before it caps:
- cell files changed since the recorded run or are not committed: src/a.txt. FIX: bee test --cell c-other
```

## The finish path, the worker guard, an ignored config

Commands: `bee cells finish` with a commit sha; `bee hook worker-guard` with a tool request on stdin; `bee test` and `bee orient` in a repository that ignores `.bee/config.json`. The last `door` line follows an edit of the ignored config.

```text
--- B5 again through cells finish
    "src/g.txt"
  "status": "capped",
    "files_changed": [
      "src/g.txt"
    "proof_run": {
      "tests_run": 3
        "src/f.txt"
        "src/g.txt"

--- what the capped record of c-fin lists
   capped files_changed: ['src/g.txt'] capped

--- B9 the guard of the built program in a cell job
   [.bee/bin/bee test --cell c-static] exit=0
bee worker-guard denied this shell command: `bee test --cell c-two` runs the verify of another cell, and this job works cell c-static. FIX: bee test --cell c-static
   [.bee/bin/bee test --cell c-two] exit=2
bee worker-guard denied this shell command: it starts the full suite (`sh check.sh`). The affected tests run once per feature, before the merge, as `bee test --affected --base <ref>`, not inside a cell. FIX: run the cell verify in
   [.bee/bin/bee test] exit=2

--- A8 a project that ignores .bee/config.json
-rw-r--r-- 1 ai-worker ai-worker 932 Jan  1 23:39 /srv/ai-workspaces/goglbe/beehive/.claude/worktrees/risk-based-verific
✓ sh check.sh (0.0s)
   door: ('fresh', 'the record is green and no code changed after it')
   record: True ignored_config c0937fdac220d9a65cd7cf661e93f131bb8daa92 tree a8da537d184e267ea91baa1165712b401f4beb2f
   door: ('old', 'the worktree has a bee test record older than a later code change (.bee/config.json)')
```

## Build folders

Commands: `CARGO_TARGET_DIR=RUN/targets/own bee worktree caches [--json]` on made folders, one of them under `flock`; `own-profile.sh cargo build` on a crate that does not compile. In a first run the folder `.claude/worktrees` did not exist, and the three folders with an absent owner in it were `unknown (the parent of the owner cannot be read)`.

```text
--- C1 seven kinds of folder, one with an open lock held by flock
[bee] worktree caches 18ms
folders beside RUN/targets/own that hold a wt- folder with no owner, not listed: 1.
build folders in RUN/targets/own
  RUN/targets/own/wt-00000001 unknown (the folder name does not fit the owner path) — 2 files, 24.0 KB — RUN/repo/.claude/worktrees/bad
  RUN/targets/own/wt-00000002 unknown (no readable owner file) — 1 files, 12.0 KB — no owner
  RUN/targets/own/wt-00000003 unknown (the folder is a link) — 0 files, 0 B — no owner — lock state unknown
  RUN/targets/own/wt-108018c7 gone — 2 files, 24.0 KB — RUN/repo/.claude/worktrees/old
  RUN/targets/own/wt-1ffd091d unknown (a build lock is open) — 3 files, 24.0 KB — RUN/repo/.claude/worktrees/locked
  RUN/targets/own/wt-4b443513 active — 2 files, 24.0 KB — RUN/repo--wt--cells
  RUN/targets/own/wt-b90805f8 unknown (the owner is outside this repository) — 2 files, 24.0 KB — /nowhere/else
  RUN/targets/beside/wt-8949ad81 gone — 2 files, 24.0 KB — RUN/repo/.claude/worktrees/worker
active: 1 folders, 2 files, 24.0 KB
gone: 2 folders, 4 files, 48.0 KB
unknown: 5 folders, 8 files, 84.0 KB
   nothing written or deleted
--- C1b the lock is free again
[bee] worktree caches 7ms
   {'active': {'folders': 1, 'files': 2, 'bytes': 24576}, 'gone': {'folders': 3, 'files': 7, 'bytes': 73728}, 'unknown': {'folders': 4, 'files': 5, 'bytes': 61440}} reclaimable 73728
--- C2 a build that fails leaves the owner
   build exit=101
   RUN/failing
```

## Verification upkeep

Commands: `bee upkeep due --kind verification`, `bee upkeep verification run|status|fixed|checked`. The role `generation` was a stub script that saves its prompt, counts its calls, sleeps or fails on request, and prints a prepared reply. No model was called.

```text
--- D7 the switch is off
         "invoke": "bee upkeep verification run",
         "present": false,
         "due": false,

--- D7 on, with unread evidence
   verification: due — unread_evidence
     run: bee upkeep verification run

--- D1 + D5 kill -9 in the model turn; other verbs during the turn
   model calls so far: 1
   no verification lock is held in the turn
   no causes
   cells list exit=0
   both verbs took 90 ms
   state: runs ['started'] marks {} causes []

--- the source grows, then a turn that fails
   bee upkeep verification run: the model call failed:
   state: runs ['started', 'started', 'failed'] marks {} causes []
   model calls so far: 2

--- D1 the next run reads all of it
   model_calls: 1
   saved up: 1 accepted, 0 refused; causes: UC-5f230ed968
   state: runs ['started', 'started', 'failed', 'started', 'saved'] marks {'s1': 324, 's2': 160} causes [('UC-5f230ed968', 'confirmed', 2)]
   model calls so far: 3
   in packet: the run was green but = 1
   in packet: green again while = 1
   in packet: a later line about = 1

--- D2 a waiting cause: no model call, also with new evidence
   model_calls: 0
   cause UC-5f230ed968 waits for its repair: the helper hides the exit code
   source: src/a.txt (base)
   keep: output stays
   state: runs ['started', 'started', 'failed', 'started', 'saved'] marks {'s1': 324, 's2': 160} causes [('UC-5f230ed968', 'confirmed', 2)]
   model calls so far: 3

--- D6 fixed by a commit that does not touch the source, checked before a repair
   bee upkeep verification fixed: commit HEAD does not touch src/a.txt. FIX: pass the commit that changes the source of cause UC-5f230ed968
   bee upkeep verification checked: cause UC-5f230ed968 has no repair. FIX: run bee upkeep verification fixed first
   cause UC-5f230ed968 is fixed by 668e0d932b7c273070f765d0b7192113dd01313f
   bee upkeep verification checked: job j-old did not start after the repair landed in main. FIX: pass an ended job that started after the repair

--- D2 fixed: the line that waited is read one time, older lines are not sent again
   model_calls: 1
   saved up: 0 accepted, 0 refused; causes:
   in packet: new line 1, old line 0
   state: runs ['started', 'started', 'failed', 'started', 'saved', 'started', 'saved'] marks {'s1': 324, 's2': 321} causes [('UC-5f230ed968', 'fixed', 2)]
   model calls so far: 4

--- D3 no new source
   nothing_new; model_calls: 0
   nothing_new; model_calls: 0
   the store did not change
   model calls so far: 4
   verification: not due

--- D4 a later session with the same source opens the same cause again
   model_calls: 1
   saved up: 1 accepted, 0 refused; causes: UC-5f230ed968
   state: runs ['started', 'started', 'failed', 'started', 'saved', 'started', 'saved', 'started', 'saved'] marks {'s1': 324, 's2': 321, 's3': 317} causes [('UC-5f230ed968', 'confirmed', 4)]
   model calls so far: 5

--- D6 a later job closes it
   cause UC-5f230ed968 is fixed by 0a677752dde240bcefd2c94095a3344cd78de6e9
   nothing_new; model_calls: 0
   cause UC-5f230ed968 is checked
   state: runs ['started', 'started', 'failed', 'started', 'saved', 'started', 'saved', 'started', 'saved'] marks {'s1': 324, 's2': 321, 's3': 317} causes [('UC-5f230ed968', 'checked', 4)]
   model calls so far: 5

--- what changed outside logs, locks, cache and sessions
   299a300,303
   > ./.bee/mailbox/j-new/job.json
   > ./.bee/mailbox/j-new/result-1.json
   > ./.bee/mailbox/j-old/job.json
   > ./.bee/mailbox/j-old/result-1.json
   597c601
   < ./src/a.txt
   ---
   > ./src/a.txt
```

## Sentences of the pages

```text
--- P1 a check order when the evidence is from cells
   model_calls: 1
   saved up: 1 accepted, 0 refused; causes: UC-211414184e
   cause UC-211414184e is fixed by aeaea52d7472f2a701ef9e0f4b2421f1482827b0
   nothing_new; model_calls: 0
   check order: compare job j-cmp with cause UC-211414184e, then run bee upkeep verification checked --cause UC-211414184e --job j-cmp --held yes|no --note <text>
   verification: due — comparable_job
     run: bee upkeep verification run
   cause UC-211414184e is confirmed
   UC-5f230ed968 checked src/a.txt:base — the helper hides the exit code
   UC-211414184e confirmed src/b.txt:base — second helper

--- P2 a diff that selects no command runs nothing and writes no record
On branch wt/cells
nothing to commit, working tree clean
scope: affected — 0 command(s) for 1 changed file(s) since bcebbc21922823d7657f83340dfe0bd66824d452
next: nothing to test — no changed code file and no matching rule; nothing ran, no record written
[bee] test 18ms
ls: cannot access 'RUN/repo--wt--cells/.bee/logs/test-results.json': No such file or directory

--- P3 an uncommitted edit after the run does not void a cell run; a listed file that was tested and not committed does
   capped
   capCell: cell "c-p4" needs 1 answer(s) before it caps:
- cell files changed since the recorded run or are not committed: src/h.txt. FIX: bee test --cell c-p4

--- P4 a closed checkout beside the repository, in the calling target
  RUN/targets/own/wt-b1e6ed54 unknown (the owner is outside this repository) — 1 files, 4.0 KB — RUN/repo--wt--closed
```

## Checks of the project

- `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- test_inputs cell_run build_caches verification feature_page cell_check_command sync_door record_target_dir`: 34 passed, 0 failed, 1 filtered out.
- `bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`: exit 0. Cargo reused an earlier check of the same content.
- `bee test --affected --base main --dry-run`: `scope: full`, 2 commands, because the shared path `router.rs` changed.
