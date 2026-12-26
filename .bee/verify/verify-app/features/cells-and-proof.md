# Cells and the proof line

A cell is one unit of approved work. A user adds cells, a worker claims one, does
it, and caps it with a **proof line** — `<command> — <result> — <scope reason>`.
The proof line is bee's core promise: a cap whose result segment reads `red` is
refused outright, so "done" can never mean "I said so".

## Sub-features

- `cell-add` adds one cell, or a whole slice, from stdin or a file.
- `cell-add-validate` `--dry-run` reports every schema problem and writes nothing.
- `cell-claim` claims an open cell for a named worker.
- `cell-claim-gated` refuses a claim while the execution gate is unapproved.
- `cell-cap-red` refuses a cap whose proof line result is `red`.
- `cell-cap-green` caps the cell and stores the proof line on its trace. The
  result segment is a CLOSED set of four values — `green:live`, `green:unit`,
  `green:static`, `green:red-first` (`cells/finish_support.rs`). A bare
  `green` is refused on write; the read path stays tolerant of caps recorded
  before that rule.
- `cell-cap-live-evidence` refuses a `green:live` cap whose scope reason names no
  evidence locator (a run URL, an absolute path, or a path containing
  `evidence/`); the refusal names the three shapes.
- `cell-cap-proof-match` refuses a cap whose proof line command does not match the
  approved cell verification command (`verify`). Descriptive proof prose is
  refused before disk writes. On success, trace records four structured fields:
  `verify_command`, `verify_output`, `verify_passed`, and `verification_evidence`.
  Historical bare-green caps remain readable.
- `cell-claim-contract` checks a claim on contract grounds
  (`cells/handlers_write.rs`): claiming a `test`-role cell that cites
  no `contract:<name>` decision refuses `CONTRACT_UNCITED` once any contract
  decision exists (and warns about the missing decision when none exist yet),
  `CONTRACT_UNSETTLED` fires when a cited decision carries an open revisit
  trigger, and `CONTRACT_RETIRED` when one has left the active set.
- `cell-cap-duties` a cap of code files says the result is local: it stores
  `trace.verify` with `unverified` and the open duties.
- `cell-self-cap` a dispatched execution worker finishes its work, commits with cell trailer, and self-caps via `cells finish` using the terminal composed prompt instruction.
- `cell-cap-map` bee cells cap

## How to get to it (user POV)

- Pipe a cell object to `bee cells add --stdin --json`.
- Point at a file with `bee cells add --file <path> --json`.
- Run `bee cells claim --id <id> --worker <name> --json`.
- Run `bee cells cap --id <id> --files <list> --report '<json>' --json`, or its
  porcelain spelling `bee cells finish` / `bee finish`.
- Run `bee cells list --json` and `bee cells show --id <id> --json` to read back.
- Run `bee dispatch prepare --runtime <rt> --kind cell --cell <id> --worker <name> --claim --json` to prepare execution worker dispatch.

## Driving it with control-bee

Preconditions:

- A launched sandbox, `control-bee doctor` fully `ok`.
- Feature `demo-note` started and the merged gate approved from the
  `fixtures/demo-note-plan.md` plan — see [feature-gates](./feature-gates.md) and
  the Fixtures section of [README](./README.md). `cells add` accepts only the
  packet the preview approved, so the cell comes from `fixtures/demo-note-1.json`.

- **Validation refuses an incomplete cell.** Pipe a cell missing `action` and
  `verify`. Run
  `printf '{"id":"demo-note-1","feature":"demo-note","title":"Add a note file","lane":"small","role":"code","affects_skills":[],"affects_specs":[]}' | control-bee cli -- cells add --stdin --dry-run --json`.
  The payload reports `dry_run: true`, `ok: false`, and problems at
  `cells[].problems` naming `action` and `verify` by name; it also names the
  packet mismatch against the approved preview.
  `control-bee cli -- cells list --json` shows no cell was written.
- **A cell that differs from the approved packet is refused.** Run
  `printf '{"id":"demo-note-1","feature":"demo-note","title":"Add a note file","action":"Write NOTE.md","verify":"test -f NOTE.md","lane":"small","role":"code","affects_skills":[],"affects_specs":[]}' | control-bee cli -- cells add --stdin --json`.
  The `.exit` file holds a non-zero code and the payload's `error` contains
  `differs from approved preview packet (files mismatch)`.
- **Add the approved cell.** Run
  `control-bee cli -- cells add --stdin --json < .bee/verify/verify-app/fixtures/demo-note-1.json`.
  The payload echoes the cell with `status: "open"` and an empty `trace`.
- **Claim it.** Run
  `control-bee cli -- cells claim --id demo-note-1 --worker verify-w1 --json`.
  The payload reports `status: "claimed"` and `trace.worker: "verify-w1"`.
- **Register the worker.** A `small`-lane cap requires the claiming worker to
  appear in the state record. Run
  `control-bee cli -- state worker add --nickname verify-w1 --cell demo-note-1 --tier generation --status working --json`.
- **Do the work the cell describes.** Run
  `printf 'a note\n' | control-bee put NOTE.md`, then
  `control-bee sh -- git add -A` and
  `control-bee sh -- git commit -m "add NOTE.md"`. Read the commit with
  `control-bee sh -- git rev-parse --short HEAD`.
- **A red proof line is refused.** Cap with a `red` result segment. Run
  `control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report '{"outcome":"note added","commit":"<sha>","files":["NOTE.md"],"tests":"test -f NOTE.md — red — touched NOTE.md","deviations":[]}' --json`.
  The `.exit` file holds `1` and the payload's `error` reads
  `result segment is "red" — a red is fix-first, never a cap`.
  `control-bee cli -- cells show --id demo-note-1 --json` still reports
  `status: "claimed"`.
- **A green proof line caps it.** Re-run the same command with the result segment
  changed to `green:unit`. The payload reports `status: "capped"` and
  `trace.report.tests` holding the proof line verbatim.
- **A `green:live` proof line with no evidence locator is refused.** Run
  `control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report '{"outcome":"note added","commit":"<sha>","files":["NOTE.md"],"tests":"test -f NOTE.md — green:live — checked","deviations":[]}' --json`.
  The `.exit` file holds a non-zero code and the payload's `error` contains
  `names no evidence locator`. The message names the three locator shapes.
- **A `green:live` proof line that names the evidence dir caps it.** Read the
  evidence dir from `control-bee paths`. Re-run the same command with the reason
  segment changed to `checked, evidence $VERIFY_HOME/evidence/<run-id>`, the
  path written out in full. The payload reports `status: "capped"`.
- **A bare `green` is NOT accepted.** Run it once with the result segment as
  plain `green`. The `.exit` file holds `1` and the payload's `error` reads
  `result segment is "green" — a cap records HOW the change was shown to work`,
  naming the four legal values. Drive this: the older form is still written
  from memory, and this is the check that catches it.
- **A mismatched proof command or descriptive prose is refused.** Attempt to cap with a command differing from `test -f NOTE.md` or with descriptive prose:
  `control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report '{"outcome":"note added","commit":"<sha>","files":["NOTE.md"],"tests":"ran verification manually — green:unit — manual check","deviations":[]}' --json`.
  The `.exit` file holds `1` and the payload reports:
  `capCell: cell "demo-note-1" refused — proof command "ran verification manually" does not match approved cell verify command "test -f NOTE.md".`
  `control-bee cli -- cells show --id demo-note-1 --json` confirms the cell remains `claimed`.
- **A matching proof command populates structured trace fields.** Cap with exact command `test -f NOTE.md`:
  `control-bee cli -- cells cap --id demo-note-1 --files NOTE.md --report '{"outcome":"note added","commit":"<sha>","files":["NOTE.md"],"tests":"test -f NOTE.md — green:unit — file exists","deviations":[]}' --json`.
  The payload reports `status: "capped"`. `trace.verify_command` holds `"test -f NOTE.md"`, `trace.verify_output` holds `"green:unit"`, `trace.verify_passed` holds `true`, and `trace.verification_evidence` holds `"file exists"`.
  The core case `K4-claims-and-caps` checks at the command line that a cap with a
  wrong or missing proof is refused and that a cap with a green proof is accepted.
  It does not read the trace fields and does not go through Pi: no automatic check
  for those.
- **Dispatched execution worker self-caps its cell.**
  With feature `demo-cap` started, `plan.md` previewed, merged gate approved, and cell `demo-cap-1` added in worktree `repo--wt--demo-cap`, configure `team.<runtime>.code` to a herding worker (`agy-flash`).
  Run `VERIFY_CWD=repo--wt--demo-cap control-bee cli -- dispatch prepare --runtime claude --kind cell --cell demo-cap-1 --worker w1 --json`.
  The payload returns `tool: "Bash"` and a herding run command whose stdin carries the task text with the runnable `.bee/bin/bee cells finish` instruction as the terminal action:
  `Finish with: .bee/bin/bee cells finish --id demo-cap-1 --outcome "<one line>" --files <a,b> --report '<json>'`.
  Execute the prepared dispatch through the returned command with `--task-file -`:
  `control-bee cli -- herding run --task-file - --json --cwd "$VERIFY_HOME/run/<run-id>/repo--wt--demo-cap" --agent "agy-flash"`.
  The worker executes, creates `DUMMY.txt`, commits with trailer `cell: demo-cap-1`, runs verification, and calls `cells finish` itself.
  Inspect the cell state from the main checkout without manual capping:
  `control-bee cli -- cells show --id demo-cap-1 --json`.
  The cell reports `status: "capped"`, `trace.outcome: "Created DUMMY.txt with hello"`, `trace.capped_at` populated (`"2026-09-19T05:32:10.615Z"`), `trace.verify_command: "test -f DUMMY.txt"`, `trace.verify_output: "green:live"`, and `trace.report.tests` holding `"test -f DUMMY.txt — green:live — DUMMY.txt created with hello"`.
- **Proof.** Run `control-bee snapshot capped`. The snapshot's
  `cells/demo-note-1.json` shows `status: "capped"` with the green proof line on
  `trace.report.tests`, `git-log.txt` shows the commit the report names, and the
  earlier refusal's `.exit` file is still `1` in the evidence dir.
  Snapshot `self-cap-drive` confirms `cells/demo-cap-1.json` capped by worker `w1`
  with zero manual intervention.
- **Map check.** Run `bash .bee/verify/verify-app/map-check cells-and-proof`. It builds
  the program, onboards a new sandbox under `TMPDIR`, drives this page and
  prints each payload. It removes nothing. The block below states what must
  be in that output.

```json bee-map
{
 "paths": ["packages/bee-rs/crates/bee/src/verbs/cells/**"],
 "behaviors": [
  {
   "id": "cell-add",
   "line": "bee cells add",
   "criteria": ["cell-add", "cell-add-validate"],
   "result": "an incomplete cell is reported and the approved cell is stored as open",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check cells-and-proof", "expect": [{"contains": "\"dry_run\": true"}, {"contains": "missing required field"}, {"contains": "\"status\": \"open\""}], "observe": "a sandbox project adds, claims and caps one cell; a red proof line is refused", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "cell-claim",
   "line": "bee cells claim",
   "criteria": ["cell-claim"],
   "result": "the cell is claimed by the named worker",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check cells-and-proof", "expect": [{"contains": "\"status\": \"claimed\""}, {"contains": "\"worker\": \"verify-w1\""}], "observe": "a sandbox project adds, claims and caps one cell; a red proof line is refused", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "cell-cap",
   "line": "bee cells cap",
   "paths": ["packages/bee-rs/crates/bee/src/verbs/cells/**", "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs"],
   "criteria": ["cell-cap-red", "cell-cap-green", "cell-cap-live-evidence"],
   "result": "a red proof is refused, a green proof caps the cell and the open duties are stored",
   "risk": "high",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check cells-and-proof", "expect": [{"contains": "a red is fix-first, never a cap"}, {"contains": "\"status\": \"capped\""}, {"contains": "\"verify_output\": \"green:unit\""}], "observe": "a sandbox project adds, claims and caps one cell; a red proof line is refused", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900},
    {"id": "verify-cap-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_cap_contract", "expect": [{"contains": "test a_cap_after_a_green_quick_run_stays_unverified_with_the_open_duties ... ok"}, {"contains": "test a_live_proof_that_names_a_record_that_is_not_green_is_refused ... ok"}], "observe": "the program prepares and caps cells of a temporary project", "cost": {"secs": 60, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
     "symbol": "cap_cell_from_flags"
    }
   ]
  },
  {
   "id": "cell-list",
   "line": "bee cells list",
   "criteria": ["cell-add"],
   "result": "the stored cell is read back",
   "risk": "low",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "flow", "method": "command", "run": "bash .bee/verify/verify-app/map-check cells-and-proof", "expect": [{"contains": "[\n  {\n    \"id\": \"demo-note-1\""}], "observe": "a sandbox project adds, claims and caps one cell; a red proof line is refused", "cost": {"secs": 50, "starts": ["build", "install"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "dispatch-prepare",
   "line": "bee dispatch prepare",
   "criteria": ["cell-self-cap"],
   "result": "the worker prompt carries the verify plan of the files of the cell",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/verbs/drivers/**", "packages/bee-rs/crates/bee/src/herding/mailbox.rs", "packages/bee/prompts/worker-cell.md", "packages/bee-rs/crates/bee/tests/verify_cap_contract.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-cap-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_cap_contract", "expect": [{"contains": "test the_prompt_has_the_stage_of_the_role_and_the_checks_of_the_cell_files ... ok"}, {"contains": "test a_deferred_duty_is_named_and_the_block_stops_at_twelve_items ... ok"}, {"contains": "test a_herded_brief_names_the_cell_verify_and_the_verify_commands_of_the_role ... ok"}], "observe": "the program prepares and caps cells of a temporary project", "cost": {"secs": 60, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/drivers/verify_brief.rs",
     "symbol": "verify_block"
    }
   ]
  },
  {
   "id": "cell-cap-map",
   "line": "bee cells cap",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs",
    "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
    "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/**",
    "packages/bee-rs/crates/bee/tests/feature_map_contract/cell_flow.rs"
   ],
   "checks": [
    {
     "id": "lint",
     "method": "static",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
     "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
     "cost": {
      "secs": 20,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 600
    },
    {
     "id": "map-contract",
     "method": "contract",
     "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract",
     "expect": [
      {
       "contains": "test cell_flow::a_code_cell_gets_its_behavior_and_the_cap_commits_the_page ... ok"
      },
      {
       "contains": "test cell_flow::a_dirty_page_a_read_only_folder_or_write_off_leaves_the_cap_good_and_names_the_pending_work ... ok"
      },
      {
       "contains": "test cell_flow::the_map_of_a_report_is_written_at_the_cap ... ok"
      },
      {
       "contains": "test cell_flow::a_test_cell_writes_nothing_at_its_cap ... ok"
      }
     ],
     "observe": "the program caps cells of temporary projects and writes and commits their pages",
     "cost": {
      "secs": 60,
      "starts": [
       "build"
      ]
     },
     "timeout_secs": 900
    }
   ],
   "criteria": [
    "H47: the cap of a code cell writes its approved behavior on one page with no skill and no question",
    "P15: the cap of a tester names each behavior that has no passed check"
   ],
   "result": "the page of the feature is there after the cap and the cap never fails because of the map",
   "risk": "high",
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
     "symbol": "cap_map_started"
    },
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/cells/duties.rs",
     "symbol": "cap_map"
    },
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
     "symbol": "apply_for_cell"
    }
   ]
  }
 ]
}
```

## Gotchas

- `bee cells show` works inside a granted feature worktree; `bee cells cap`
  refuses there with `refused inside a granted feature worktree`, so cap from the
  main sandbox checkout.
- The `--report` value is a JSON **string** with five required keys: `outcome`,
  `commit`, `files`, `tests`, `deviations`. An unknown or missing key is refused
  by name. The optional keys are `mistakes`, `knowledge_used`, `principles_used`,
  `knowledge_wrong`, `baseline`, `reaction`, `skipped`, `unknowns`, `found` and
  `stopped`. `mistakes` is an
  array whose items each carry
  THREE parts — `"<what went wrong> — <what would have been better> — <fix-at>"`
  or `{wrong, better, fix_at}`. The fix-at layer is one of `architecture`,
  `check`, `doctrine`, `none`, and an item without it is refused by name.
- The command segment of the proof line in `--report` must match the cell's approved
  `verify` command using exact trimmed bytes. Descriptive summaries (e.g.,
  `"all tests pass"`) are rejected.
- The proof line has three segments split on the first two ` — ` separators, and
  the separator is an em dash surrounded by spaces, not a hyphen.
- A bare `bee cells cap --no-mistakes` caps the cell and writes
  `trace.no_mistakes: true`. The other ways to settle the mistakes answer are
  `bee mailbox reflect --no-mistakes` (bare) or a `mistakes` array in `--report`
  whose items carry all three parts, the fix-at layer included.
- A `small`-lane cap refuses without a registered execution worker. `tiny` lanes
  run inline and skip that requirement only while at most one counted file
  changed, and `--inline-reason` is the audited escape on the higher lanes.
- Closing `demo-note` needs the dependent tester cell `demo-note-2`
  (`fixtures/demo-note-2.json`) capped too.
- `bee cells finish` additionally requires a `cell: <id>` trailer on the commit
  the report names; `bee cells cap` does not check for one. A recipe that swaps
  the porcelain in for the plumbing must add the trailer.
- A cap needs non-empty `--files` from the `small` lane up. A cell that changed
  nothing is a drop or a NOOP, not a cap.
- Claiming without a recorded route warns the first time and **refuses the
  second** time in the same session. Record the route before claiming.
- A claim on a repo with no `.bee/logs/test-results.json` warns that it cannot
  tell whether the base is green. That warning goes to stderr and is not a
  failure.
- With `--json`, a refusal body goes to **stdout** and the shell may still look
  successful. Assert on the recorded `.exit` file.
