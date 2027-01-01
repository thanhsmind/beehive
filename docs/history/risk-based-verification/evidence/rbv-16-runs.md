# rbv-16: commands and outputs

Program: `control-bee build` at `7b47fc1fd`, version 2.145.0. Cargo found the program up to date for this source, so it compiled nothing. `control-bee launch` made the one throwaway repository, and `control-bee doctor` said `healthy`.

`RUN` is the run folder and `VERIFY_HOME` its root, both in the ignored `.bee/tmp/` of this checkout. Each `bee` line below ran as `bash .bee/verify/verify-app/control-bee cli -- <args>`, with `VERIFY_CWD=repo--wt--cells` for a run in the worktree. Timing lines and evidence paths are cut.

## How the cells were made

No cell file was written by hand.

- `cells add` of the recipe fixture in the started feature `demo-note` was refused: `feature "demo-note" is gated (phase "exploring") and its execution gate is not approved`. Workers may not run `bee gate`, so no gate was approved.
- `cells add` accepts a cell of a feature that was never started. The cells below have the features `cells` and `demo-free`.
- `c-split` was added by the same command just before the script, with the same fields.
- `cells claim` was tried for the four cells of the feature `cells` and refused each time, because the execution gate is not approved. It was not tried for the cells of `demo-free`. All capped cells have the lane `tiny` and went from `open` to `capped`.

## The cap cases

In case 4 the script put the newest commit of the worktree in the report, `f44aae7`, which is the commit of `c-b`. The cap finds the commit of `c-a` by its trailer.

```text
## setup
$ write check.sh: cat count.txt
$ write count.txt: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
  "status": "open",
exit=0
  "status": "open",
exit=0
  "status": "open",
exit=0
$ bee cells claim --id c-split --worker w1
{"error":"claim: CLAIM_CELL_FAILED — claimCell: gate \"execution\" is not approved — cells cannot be claimed before execution is approved. The leader records it with `bee gate --merge --approved true --actor auto --reason \"<why>\"`; standard and high-risk work needs the answer of the owner on the scope first."}
exit=1
$ bee cells claim --id c-once --worker w1
{"error":"claim: CLAIM_CELL_FAILED — claimCell: gate \"execution\" is not approved — cells cannot be claimed before execution is approved. The leader records it with `bee gate --merge --approved true --actor auto --reason \"<why>\"`; standard and high-risk work needs the answer of the owner on the scope first."}
exit=1
$ bee cells claim --id c-a --worker w1
{"error":"claim: CLAIM_CELL_FAILED — claimCell: gate \"execution\" is not approved — cells cannot be claimed before execution is approved. The leader records it with `bee gate --merge --approved true --actor auto --reason \"<why>\"`; standard and high-risk work needs the answer of the owner on the scope first."}
exit=1
$ bee cells claim --id c-b --worker w1
{"error":"claim: CLAIM_CELL_FAILED — claimCell: gate \"execution\" is not approved — cells cannot be claimed before execution is approved. The leader records it with `bee gate --merge --approved true --actor auto --reason \"<why>\"`; standard and high-risk work needs the answer of the owner on the scope first."}
exit=1

## 1 F1: run, change f after the run, commit f, commit g, list only g
$ write src/f.txt: tested
$ write src/g.txt: one
$ bee test --cell c-split   (in repo--wt--cells)
   ✓ sh check.sh (2 ms)
   next: green — cap cell c-split with this verify as the proof command
   exit=0
$ write src/f.txt: NEVER-TESTED
$ git commit src/f.txt (trailer cell: c-split) -> 46e5eec files: src/f.txt
$ git commit src/g.txt (trailer cell: c-split) -> e69462d files: src/g.txt
$ bee cells cap --id c-split --files src/g.txt --report '{"outcome": "done", "commit": "e69462d", "files": ["src/g.txt"], "tests": "sh check.sh — green:unit — touched src/g.txt", "deviations": []}' --no-mistakes --no-knowledge-used --no-principle-used --json
   REFUSED: capCell: cell "c-split" needs 1 answer(s) before it caps:
- cell files changed since the recorded run or are not committed: src/f.txt. FIX: bee test --cell c-split
   exit=1
$ bee cells finish --id c-split --files src/g.txt --report '{"outcome": "done", "commit": "e69462d", "files": ["src/g.txt"], "tests": "sh check.sh — green:unit — touched src/g.txt", "deviations": []}' --no-mistakes --no-knowledge-used --no-principle-used --json
   REFUSED: capCell: cell "c-split" needs 1 answer(s) before it caps:
- cell files changed since the recorded run or are not committed: src/f.txt. FIX: bee test --cell c-split
   exit=1

## 2 the opposite: a run after the second commit, the same short list
$ bee test --cell c-split   (in repo--wt--cells)
   ✓ sh check.sh (2 ms)
   next: green — cap cell c-split with this verify as the proof command
   exit=0
$ bee cells cap --id c-split --files src/g.txt --report '{"outcome": "done", "commit": "e69462d", "files": ["src/g.txt"], "tests": "sh check.sh — green:unit — touched src/g.txt", "deviations": []}' --no-mistakes --no-knowledge-used --no-principle-used --json
   status: capped proof_run: {"ran_at": "2027-01-01T16:49:54.039Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "72ec52cc51b601a48699481fb0366794478dc51f", "tests_run": 3}
   exit=0

## 3 one commit
$ write src/h.txt: one
$ bee test --cell c-once   (in repo--wt--cells)
   ✓ sh check.sh (2 ms)
   next: green — cap cell c-once with this verify as the proof command
   exit=0
$ git commit src/h.txt (trailer cell: c-once) -> 92d1e9e files: src/h.txt
$ bee cells cap --id c-once --files src/h.txt --report '{"outcome": "done", "commit": "92d1e9e", "files": ["src/h.txt"], "tests": "sh check.sh — green:unit — touched src/h.txt", "deviations": []}' --no-mistakes --no-knowledge-used --no-principle-used --json
   status: capped proof_run: {"ran_at": "2027-01-01T16:49:54.241Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "963ec363fe6f5f925bb998bc48fb7b13982c6da8", "tests_run": 3}
   exit=0

## 4 two cells in one worktree, c-b edits and commits after the run and the commit of c-a
$ write src/a.txt: one
$ bee test --cell c-a   (in repo--wt--cells)
   ✓ sh check.sh (2 ms)
   next: green — cap cell c-a with this verify as the proof command
   exit=0
$ git commit src/a.txt (trailer cell: c-a) -> ba1f684 files: src/a.txt
$ write src/b.txt: one
$ git commit src/b.txt (trailer cell: c-b) -> f44aae7 files: src/b.txt
$ bee cells cap --id c-a --files src/a.txt --report '{"outcome": "done", "commit": "f44aae7", "files": ["src/a.txt"], "tests": "sh check.sh — green:unit — touched src/a.txt", "deviations": []}' --no-mistakes --no-knowledge-used --no-principle-used --json
   status: capped proof_run: {"ran_at": "2027-01-01T16:49:54.502Z", "checkout": "RUN/repo--wt--cells", "inputs_tree": "deb0620e75bad3bdad9ee31aee3c993de22f146e", "tests_run": 3}
   exit=0
```

## The recipe on the fixture cell as it is (lane `small`)

The long refusal about the worker is cut after its first sentence.

```text
## setup: the fixture cell, feature renamed to demo-free, which has no gate
  "status": "open",
exit=0
exit=0
sha d3ee212

## before the new step: green:unit with no run
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — touched NOTE.md","deviations":[]} --json
   REFUSED: capCell: lane "small" cell "demo-note-1" refused — no registered execution worker: trace.worker "unknown" does not appear in state.json workers[] with cell "demo-note-1" ...
   exit=1

## lines 87-91: test --cell, then green:unit
$ control-bee cli -- test --cell demo-note-1 --json
    {'green': True, 'exit': 0, 'command': 'test -f NOTE.md', 'tests_run': None, 'error': None}
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — touched NOTE.md","deviations":[]} --json
   REFUSED: capCell: lane "small" cell "demo-note-1" refused — no registered execution worker: trace.worker "unknown" does not appear in state.json workers[] with cell "demo-note-1" ...
   exit=1

## lines 92-95: green:live with no locator
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked","deviations":[]} --json
   REFUSED: cells finish: --report key "tests" result "green:live" names no evidence locator in its scope reason. FIX without a new run of the app: save the output of the command that already ran to a file in the project under docs/history/<feature>/evidence/ (or the evidence folder the cell uses). When the cell verify is a test, claim green:unit instead.
   exit=1

## lines 96-100: green:live with the named file, then a directory and an empty file
launch-onboard.json bytes: 114623
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496/launch-onboard.json","deviations":[]} --json
   REFUSED: capCell: lane "small" cell "demo-note-1" refused — no registered execution worker: trace.worker "unknown" does not appear in state.json workers[] with cell "demo-note-1" ...
   exit=1
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496","deviations":[]} --json
   REFUSED: capCell: cell "demo-note-1" refused — the green:live evidence path "VERIFY_HOME/evidence/20270101-234849-496" does not exist or is empty, looked in VERIFY_HOME/run/20270101-234849-496/repo; the proof line ends with that path and nothing else. FIX without a new run of the app: save the output of the command that already ran to a file in the project under docs/history/<feature>/evidence/ (or the evidence folder the cell uses). When the cell verify is a test, claim green:unit instead.
   exit=1
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496/empty.txt","deviations":[]} --json
   REFUSED: capCell: cell "demo-note-1" refused — the green:live evidence path "VERIFY_HOME/evidence/20270101-234849-496/empty.txt" does not exist or is empty, looked in VERIFY_HOME/run/20270101-234849-496/repo; the proof line ends with that path and nothing else. FIX without a new run of the app: save the output of the command that already ran to a file in the project under docs/history/<feature>/evidence/ (or the evidence folder the cell uses). When the cell verify is a test, claim green:unit instead.
   exit=1

## lines 111-115: test --cell, then the exact command
$ control-bee cli -- test --cell demo-note-1 --json
    {'green': True, 'exit': 0, 'command': 'test -f NOTE.md', 'tests_run': None, 'error': None}
$ control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — file exists","deviations":[]} --json
   REFUSED: capCell: lane "small" cell "demo-note-1" refused — no registered execution worker: trace.worker "unknown" does not appear in state.json workers[] with cell "demo-note-1" ...
   exit=1
```

## The recipe on one `tiny` copy of the fixture cell, in the order of the page

```text
## add demo-tiny-1: the fixture cell with another id, feature demo-free, lane tiny
  "status": "open",
exit=0

## before the new step: green:unit with no run
$ control-bee cli -- cells cap --id demo-tiny-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — touched NOTE.md","deviations":[]} --json
   REFUSED: capCell: cell "demo-tiny-1" needs 1 answer(s) before it caps:
- no run record backs this pass. FIX: bee test --cell demo-tiny-1
   exit=1

## lines 87-91: test --cell, then green:unit
$ control-bee cli -- test --cell demo-tiny-1 --json
    {'green': True, 'exit': 0, 'command': 'test -f NOTE.md', 'tests_run': None, 'error': None}
$ control-bee cli -- cells cap --id demo-tiny-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — touched NOTE.md","deviations":[]} --json
   status: capped
   trace.verify_command: "test -f NOTE.md"
   trace.verify_output: "green:unit"
   trace.verify_passed: true
   trace.verification_evidence: "touched NOTE.md"
   trace.proof_run: {"ran_at": "2027-01-01T16:50:25.105Z", "checkout": "VERIFY_HOME/run/20270101-234849-496/repo", "inputs_tree": "ca5916a3d1a9899160c77af85b1257ba6d5e28ed", "tests_run": null}
   trace.report.tests: "test -f NOTE.md — green:unit — touched NOTE.md"
   exit=0

## lines 92-95, same cell, now capped: green:live with no locator
$ control-bee cli -- cells cap --id demo-tiny-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked","deviations":[]} --json
   REFUSED: capCell: cell "demo-tiny-1" is already capped.
   exit=1

## lines 96-100, same cell: green:live with the named file
$ control-bee cli -- cells cap --id demo-tiny-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496/launch-onboard.json","deviations":[]} --json
   REFUSED: capCell: cell "demo-tiny-1" is already capped.
   exit=1

## lines 111-115, same cell: test --cell, then the exact command
$ control-bee cli -- test --cell demo-tiny-1 --json
    {'green': True, 'exit': 0, 'command': 'test -f NOTE.md', 'tests_run': None, 'error': None}
$ control-bee cli -- cells cap --id demo-tiny-1 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — file exists","deviations":[]} --json
   REFUSED: capCell: cell "demo-tiny-1" is already capped.
   exit=1
```

## The same lines, each on a fresh cell

```text
## add demo-tiny-2: the fixture cell with another id, feature demo-free, lane tiny
  "status": "open",
exit=0

## lines 92-95 on a fresh cell
$ control-bee cli -- cells cap --id demo-tiny-2 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked","deviations":[]} --json
   REFUSED: cells finish: --report key "tests" result "green:live" names no evidence locator in its scope reason. FIX without a new run of the app: save the output of the command that already ran to a file in the project under docs/history/<feature>/evidence/ (or the evidence folder the cell uses). When the cell verify is a test, claim green:unit instead.
   exit=1

## lines 96-100 on a fresh cell
$ control-bee cli -- cells cap --id demo-tiny-2 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496/launch-onboard.json","deviations":[]} --json
   status: capped
   trace.verify_command: "test -f NOTE.md"
   trace.verify_output: "green:live"
   trace.verify_passed: true
   trace.verification_evidence: "checked, evidence VERIFY_HOME/evidence/20270101-234849-496/launch-onboard.json"
   trace.proof_run: null
   trace.report.tests: "test -f NOTE.md — green:live — checked, evidence VERIFY_HOME/evidence/20270101-234849-496/launch-onboard.json"
   exit=0

## add demo-tiny-3: the fixture cell with another id, feature demo-free, lane tiny
  "status": "open",
exit=0

## lines 111-114 on a fresh cell
$ control-bee cli -- test --cell demo-tiny-3 --json
    {'green': True, 'exit': 0, 'command': 'test -f NOTE.md', 'tests_run': None, 'error': None}
$ control-bee cli -- cells cap --id demo-tiny-3 --files NOTE.md --report {"outcome":"note added","commit":"d3ee212","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — file exists","deviations":[]} --json
   status: capped
   trace.verify_command: "test -f NOTE.md"
   trace.verify_output: "green:unit"
   trace.verify_passed: true
   trace.verification_evidence: "file exists"
   trace.proof_run: {"ran_at": "2027-01-01T16:50:33.928Z", "checkout": "VERIFY_HOME/run/20270101-234849-496/repo", "inputs_tree": "7ce53b457564ef3be8a9280141a9e3a011bed6df", "tests_run": null}
   trace.report.tests: "test -f NOTE.md — green:unit — file exists"
   exit=0
```

## The verify of this cell

`bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- test --help`: exit 0. It prints the help of `bee test`, with `--cell`.

## The copies of the changed pages

`git diff --no-index` shows no difference between the recipe in `.bee/verify/` and its copies in `.claude/skills/` and `.agents/skills/`. `expertise/behavior-acceptance.md` and `.bee/expertise/behavior-acceptance.md` are equal.
