# Worktree and close

Feature work happens in its own git worktree so the user's main checkout stays
clean, and lands through `bee worktree merge`. `bee close` is the separate
question of whether the feature is finished: it reports a list of named doors and
which of them still block.

## Sub-features

- `worktree-new` creates and registers a sibling worktree on its own branch, emitting enter transition intent.
- `worktree-enter` enters an existing verified and granted worktree with zero mutation, emitting enter transition intent.
- `worktree-exit` exits an existing linked worktree back to main with zero mutation and no merge, keeping the worktree and emitting exit transition intent.
- `worktree-linked-enter` enters an existing granted worktree B directly from linked worktree A, resolving main through git metadata and emitting A as sourceCwd.
- `worktree-linked-exit` emits zero-mutation exit-before-merge transition intent with typed continuation when merge runs inside a worktree.
- `worktree-merge-detect-main` intercepts a merge from main when the caller session still sits in that worktree, emitting exit-before-merge intent unless `--detached` is passed.
- `worktree-relocate-pi` relocates the active Pi session across worktree boundaries without mutating process cwd.
- `worktree-relocate-recovery` handles post-exit merge refusal in Pi, keeping the worktree and reporting the re-entry command.
- `worktree-list` reports the grants and which are pending a merge.
- `worktree-merge` merges the branch back into main and records the merge.
- `close-dry-run` reports the close doors and runs nothing.
- `close-doors` names each blocking door and what settles it.
- `close-green` reports no blocking doors once every door is settled.
- `worktree-merge-map` bee worktree merge
- `worktree-merge-queue` runs merges of one project one at a time, also when one of them is killed.
- `worktree-merge-recovery` undoes a killed merge and lands the branch with the same command.
- `close-map-work` names the open feature map work at close.
- `worktree-merge-door` keeps the merge shut for a build with no verified
  verdict in enforce, for an unreadable config and for a user test that the
  workflow record does not give, also under git variables of the caller.

## How to get to it (user POV)

- Run `bee worktree new --feature <slug> --json` from the main checkout.
- Run `bee worktree enter --id <id> --json` from the main checkout or another linked worktree.
- Run `bee worktree exit [--id <id>] --json` inside a linked worktree (or from main with `--id <id>`).
- Run `bee worktree list --json`.
- Inside a linked worktree, run `bee worktree merge [--id <id>] --json` to emit exit intent before merge.
- Run `bee worktree merge --id <id> [--detached] --json` from the main checkout to execute the merge (pass `--detached` to bypass session relocation interception).
- In Pi, run `/bee-worktree-new --feature <slug>`, `/bee-worktree-enter --id <id>`, `/bee-worktree-exit [--id <id>]`, or `/bee-worktree-merge [--id <id>]`.
- In Pi, run ordinary CLI `bee worktree new`, `bee worktree enter`, `bee worktree exit`, or `bee worktree merge` in shell; the Pi belt intercepts `@@BEE_SESSION_TRANSITION@@` and relocates the session automatically after `agent_settled`.
- Run `bee close --feature <slug> --dry-run --json`, then without `--dry-run`.

## Driving it with control-bee

Preconditions:

- A launched sandbox, `control-bee doctor` fully `ok`.
- A feature started — see [feature-gates](./feature-gates.md).

- **Create the worktree.** Run
  `control-bee cli -- worktree new --feature wt-demo --json`. The payload reports
  `id: "repo--wt--wt-demo"`, a `worktreeRoot` that is a **sibling** of the
  sandbox inside the run dir, `branch: "wt/wt-demo"`, top-level `sessionRuntime`
  and `instruction` fields, and a `sessionTransition`
  object with `operation: "enter-worktree"`, canonical `sourceCwd: main_root`,
  `targetCwd: worktreeRoot`, and `continuation: null`. When `PI_SESSION_ID` is set,
  `@@BEE_SESSION_TRANSITION@@` is emitted on stderr. When a `PASEO_*` variable is
  set, bee also registers a paseo workspace — `control-bee` strips them, so a
  sandbox drive registers none. Confirm with
  `control-bee sh -- ls ..` — the run dir now holds `repo` and
  `repo--wt--wt-demo`.
- **The grant is registered.** Run `control-bee cli -- worktree list --json`. It
  reports `grants` with `"repo--wt--wt-demo": true`, `merged_pending` `false`,
  and a `main_root` pointing at the sandbox.
- **Enter an existing worktree.** Run
  `control-bee cli -- worktree enter --id repo--wt--wt-demo --json`. The payload
  reports `ok: true`, `id: "repo--wt--wt-demo"`, top-level `sessionRuntime` and `instruction`
  fields, and identical `sessionTransition`
  metadata. Confirm zero mutation: `control-bee sh -- git status --porcelain` and
  `VERIFY_CWD=repo--wt--wt-demo control-bee sh -- git status --porcelain` both
  remain completely clean.
- **Enter worktree B from linked worktree A.** Create a second worktree:
  `control-bee cli -- worktree new --feature wt-second --json`. Inside the first worktree,
  run `VERIFY_CWD=repo--wt--wt-demo control-bee cli -- worktree enter --id repo--wt--wt-second --json`.
  The payload reports `ok: true`, `id: "repo--wt--wt-second"`, and `sessionTransition` with
  `operation: "enter-worktree"`, `sourceCwd` pointing at `repo--wt--wt-demo`, and `targetCwd`
  pointing at `repo--wt--wt-second`. Same-worktree entry (`--id repo--wt--wt-demo`)
  exits 1 with `{"error":"cannot enter worktree \"repo--wt--wt-demo\": target directory is identical to source directory"}`
  before transition marker emission; there is no `same_worktree` kind.
- **Exit a worktree without merging (`worktree exit`).** Run
  `VERIFY_CWD=repo--wt--wt-demo control-bee cli -- worktree exit --json`. The payload
  reports `ok: true`, top-level `sessionRuntime` and `instruction` fields, and `sessionTransition`
  with `operation: "exit-worktree"`, canonical `sourceCwd: worktreeRoot`, `targetCwd: main_root`,
  and `continuation: null`. Confirm zero mutation: the worktree is kept intact without merging.
  In Pi, `/bee-worktree-exit [--id <id>]` relocates the session to main with no merge.
- **Work inside the worktree.** Aim the harness at it with `VERIFY_CWD`. Run
  `printf 'work\n' | VERIFY_CWD=repo--wt--wt-demo control-bee put WORK.md`, then
  `VERIFY_CWD=repo--wt--wt-demo control-bee sh -- git add -A` and
  `VERIFY_CWD=repo--wt--wt-demo control-bee sh -- git commit -m "add WORK.md"`.
- **Exit intent from linked worktree merge.** Run
  `VERIFY_CWD=repo--wt--wt-demo control-bee cli -- worktree merge --json`
  inside the worktree (omitted `--id` defaults to current verified id). The payload
  reports `ok: true`, top-level `sessionRuntime` and `instruction` fields, and `sessionTransition` with `operation: "exit-worktree-before-merge"`,
  canonical `sourceCwd: worktreeRoot`, `targetCwd: main_root`, and typed
  `continuation: { operation: "merge-worktree", noCleanup: false, skipUat: false, queueWaitMs: null }`.
  Confirm zero mutation on exit: `control-bee sh -- ls WORK.md` fails (unmerged),
  and `control-bee sh -- ls ../repo--wt--wt-demo` proves the worktree is intact and kept.
- **Merge-from-main detection intercepts caller session in worktree.** When
  `control-bee cli -- worktree merge --id repo--wt--wt-demo --json` runs from main while
  the caller session's record cwd sits inside that worktree, bee emits `exit-worktree-before-merge`
  transition intent along with `sessionRuntime` and `instruction`, merging nothing so the session
  moves first (D2). For Codex callers, bee marks a waiting-on question mark (D3).
- **Direct merge from main with `--detached`.** Run
  `control-bee cli -- worktree merge --id repo--wt--wt-demo --detached --json`.
  `--detached` bypasses caller session cwd detection and executes the merge directly on main,
  allowing sessionless runners such as herding to merge and clean up.
- **Merge it back from main.** Run
  `control-bee cli -- worktree merge --id repo--wt--wt-demo --json` — from the
  main checkout. The payload reports
  `ok: true`, `merged: true`, the branch, and a `verify` field reading
  `"proven (<N> cell(s))"`, `"unchecked (no capped cells)"` or `"skipped"`. The payload also carries
  `cleanup_suggested_command`. When
  bee committed `.bee` bookkeeping first, a `bookkeeping_commit` object carries
  `committed: true` and its sha.
- **Confirm the merge landed.** Run `control-bee sh -- ls WORK.md` and
  `control-bee sh -- git log --oneline -n 4`. The file exists in the main
  sandbox and the log's newest entry is a merge commit naming the worktree and
  the branch. `control-bee cli -- worktree list --json` now reports
  `merged_pending` `true` for that id.
- **The worktree is KEPT by default.** Teardown runs only when `--cleanup` is
  passed for that merge, or the repo sets `worktree_cleanup_on_merge: true`;
  `--no-cleanup` is an explicit keep and beats both
  (`worktree/handlers.rs`, where an absent config key reads `false`).
  A non-boolean config value refuses the merge rather than guessing.
- **A merge refuses on recorded debt, before git runs.** The zero-mutation
  merge-debt checks fire ahead of `git merge` (`worktree/phases.rs`) and come as
  five codes plus `WORKTREE_MERGE_UAT_PENDING`:
  `WORKTREE_MERGE_PROOF_DEBT` when a capped cell carries no proof line,
  `WORKTREE_MERGE_DISSENT_DEBT`, `WORKTREE_MERGE_ADVISOR_NUDGE_DEBT`,
  `WORKTREE_MERGE_LEADER_CHECK_DEBT`, and
  `WORKTREE_MERGE_PARKED_CELL` while a cell is parked on a human question
  (drive it: `cells park --id <cell> --question "<q>"`, merge, see the
  refusal, then `cells answer --id <cell> --answer "<a>"` and merge again).
  A `standard`/`high-risk`
  feature with an unapproved uat gate refuses too only when `uat_stop` resolves
  to `"merge"` (the default is `"close"`), unless `--skip-uat` is passed or
  config `uat_before_merge` is `false`.
- **Reclaim dead worktrees.** `control-bee cli -- worktree prune --json` removes
  worktrees whose branch is fully merged and whose tree holds nothing precious;
  every probe fails CLOSED, so an unreadable file keeps the worktree
  (`worktree/prune.rs`). It must run from MAIN.
- **Close reports its doors without running anything.** Run
  `control-bee cli -- close --feature demo-note --dry-run --json`. The payload is
  a `doors[]` array; each entry has `door`, `blocking` and `detail`. Snapshot
  before and after and confirm the state is unchanged.
- **Count the doors, do not assume them.** A dry run on a `small` lane lists 13
  doors, including `leader-check`: `tests`, `scribing-debt`, `capture-queue`,
  `mistakes`, `dissent-debt`, `advisor-nudge-debt`, `uat`, `pattern-check`,
  `knowledge-freshness`, `impact`, `routing`, `doc-deferral`, `leader-check`.
  `judge-debt` is lane-gated to
  `standard`/`high-risk`. A `parked-cell` door
  joins the list only while the feature has a parked cell, so a clean
  feature's count does not change. The builder is
  `build_close_report_doors`; the remaining doors are added by `close_handler`.
  A recipe that names only the door it cares about goes stale the next time one
  is added — read the array.
- **A blocking door names its remedy.** With one capped cell and no reflection,
  the `mistakes` door reports `blocking: true` and a `detail` naming
  `bee mailbox reflect`. With only `demo-note-1` capped, the `tests` door
  reports `blocking: true` with detail naming
  `stamped cell(s) have no capped dependent tester or checker on the test role`
  until tester cell `demo-note-2` is capped. On this `small` lane the `uat` door
  reports `blocking: false` with `clear — this lane is exempt from the
  close-time uat door`, whatever the uat gate says.
- **Settle it and close green.** Add, claim, and cap the tester cell
  `demo-note-2` from `.bee/verify/verify-app/fixtures/demo-note-2.json`
  (`grep -q note NOTE.md — green:unit — note present`, `--no-mistakes`). For a
  `behavior_change` cell, `scribing-debt` and `leader-check` block too. Clear
  `leader-check` with `bee cells leader-check`
  or `bee audit log --kind leader-check-deferral`, and `scribing-debt` with
  bee-capturing or `bee audit log --kind capture-deferral`. Run
  `control-bee cli -- mailbox reflect --no-mistakes --json`, then
  `control-bee cli -- close --feature demo-note --json`. No entry of `doors[]`
  has `blocking: true`.
- **A mechanizable mistake files its backlog row at close.** Settle the door
  with a real reflection instead: `control-bee cli -- mailbox reflect --wrong
  "ran the wrong test target" --better "read the cell's verify first" --fix-at
  check --json`, then close. With `--json` close prints no `Filed for` line; the payload carries
  `fix_at_rows: {"filed": 1, "skipped": 0}`, and
  `control-bee cli -- backlog findings --feature demo-note --json` shows the
  row with `type: "finding"`, `severity: "P3"` and `layer: "fix-at:check"`.
  Close a second time: `fix_at_rows` reports `skipped: 1` and the backlog grows
  by nothing.
- **Merge refusal recovery names re-entry in Pi.** In Pi, when a post-exit
  merge reconstructed on main refuses (due to uncommitted dirt, recorded proof
  debt, dissent debt, or an unapproved uat gate), the session remains on main,
  the worktree remains kept and granted, and the notification explicitly names
  the recovery re-entry command: `/bee-worktree-enter --id <id>`. Direct CLI
  `bee worktree merge` invocations from main refuse with standard typed error
  payloads without re-entry formatting; the operator or agent uses
  `bee worktree enter --id <id>` directly to return to the kept worktree.
- **Pi session relocation driving and fallback.** In a live Pi session with
  interactive TUI context (`ExtensionCommandContext`), direct commands
  (`/bee-worktree-new`, `/bee-worktree-enter`, `/bee-worktree-merge`) and
  deferred agent transitions fork the active conversation via
  `SessionManager.forkFrom` and switch via `ctx.switchSession`, preserving
  history without changing `process.cwd()`.
  Interactive extension command execution requires an interactive TUI context.
  If interactive TUI automation is absent in the driving environment (e.g. headless
  CI or non-interactive batch runners), record this environment limitation and
  report the relocation as not driven. No automatic check covers it:
  `K1-pi-and-agy` calls only the tool-call handler of the extension.
- **Proof.** Run `control-bee snapshot closed`. `git-log.txt` shows the merge
  commit, `cells/archive/demo-note/` holds the retired cell, and the `close`
  call's recorded `.out` file shows every door with `blocking: false`.

- **The merge door.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract`.
  A refused merge of a temporary repository leaves the head of main as it was,
  and the file ends with `test result: ok.`.

```json bee-map
{
  "paths": [
    "packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs",
    "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
    "packages/bee-rs/crates/bee/src/verbs/worktree/git.rs",
    "packages/bee-rs/crates/bee/src/uat.rs",
    "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
  ],
  "behaviors": [
    {
      "id": "worktree-merge-map",
      "line": "bee worktree merge",
      "paths": [
        "packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
        "packages/bee-rs/crates/bee/tests/feature_map_contract/merge_upkeep.rs"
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
              "contains": "test merge_upkeep::two_branches_with_different_behaviors_and_pages_merge_with_each_index_line_once ... ok"
            },
            {
              "contains": "test merge_upkeep::one_criterion_with_two_values_aborts_and_names_both ... ok"
            },
            {
              "contains": "test merge_upkeep::a_product_conflict_beside_a_map_conflict_aborts ... ok"
            },
            {
              "contains": "test merge_upkeep::an_untracked_seed_in_main_does_not_stop_the_first_merge ... ok"
            }
          ],
          "observe": "the program merges feature worktrees of temporary projects that changed the map",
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
        "H52: two branches that add different behaviors to one page merge without a loss",
        "H53: two different values for one business field stop the merge and name both"
      ],
      "result": "main has the behaviors of both branches, or the merge names the conflict",
      "risk": "high",
      "entry_points": [
        {
          "file": "packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs",
          "symbol": "resolve"
        },
        {
          "file": "packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs",
          "symbol": "render_clean"
        },
        {
          "file": "packages/bee-rs/crates/bee/src/verbs/worktree/map_merge.rs",
          "symbol": "abort"
        }
      ]
    },
    {
      "id": "worktree-merge",
      "line": "bee worktree merge",
      "result": "the branch lands on main, or the refusal leaves main as it was",
      "risk": "high",
      "paths": [
        "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs"
      ],
      "checks": [
        {
          "id": "lint",
          "method": "static",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
          "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
          "cost": {
            "secs": 15,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 600
        },
        {
          "id": "merge-journey",
          "method": "command",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash .bee/verify/core/run-core --build --only K2-merge --out \"${TMPDIR:-/tmp}/bee-journeys\"",
          "expect": [
            {
              "contains": "ok    K2-merge  ("
            },
            {
              "contains": "run-core: 1 of 1 cases pass"
            }
          ],
          "observe": "one project merges worktrees: a clean branch lands and each refusal changes nothing",
          "cost": {
            "secs": 54,
            "starts": [
              "build",
              "install"
            ]
          },
          "timeout_secs": 900
        }
      ]
    },
    {
      "id": "worktree-merge-queue",
      "line": "bee worktree merge",
      "result": "merges of one project run one at a time and a killed one does not block the others",
      "risk": "high",
      "paths": [
        "packages/bee-rs/crates/bee/src/integration_queue.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
        "packages/bee-rs/crates/bee/tests/integration_queue_contract.rs"
      ],
      "checks": [
        {
          "id": "lint",
          "method": "static",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
          "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
          "cost": {
            "secs": 15,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 600
        },
        {
          "id": "queue-contract",
          "method": "contract",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test integration_queue_contract",
          "expect": [
            {
              "contains": "test two_merges_with_the_running_one_killed_let_the_other_land ... ok"
            },
            {
              "contains": "test five_merges_with_one_waiting_merge_killed_run_each_living_one_once_in_order ... ok"
            },
            {
              "contains": "test a_dead_processor_keeps_its_place_while_its_git_runs_and_then_loses_the_lease_at_once ... ok"
            }
          ],
          "observe": "the program queues merges of temporary projects while some of them are killed",
          "cost": {
            "secs": 55,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 900
        }
      ]
    },
    {
      "id": "worktree-merge-recovery",
      "line": "bee worktree merge",
      "result": "the next merge undoes a killed one and lands the branch, and keeps each line of a person",
      "risk": "high",
      "paths": [
        "packages/bee-rs/crates/bee/src/verbs/worktree/dead_merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/merge.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/phases.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/mod.rs",
        "packages/bee-rs/crates/bee/tests/feature_map_contract/merge_upkeep.rs"
      ],
      "checks": [
        {
          "id": "lint",
          "method": "static",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
          "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
          "cost": {
            "secs": 15,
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
              "contains": "test merge_upkeep::a_dead_merge_of_bee_is_undone_and_the_same_command_lands_the_branch ... ok"
            },
            {
              "contains": "test merge_upkeep::a_merge_killed_at_each_git_write_lands_by_the_named_way ... ok"
            },
            {
              "contains": "test merge_upkeep::a_kill_in_the_undo_is_recovered_by_the_next_merge ... ok"
            },
            {
              "contains": "test merge_upkeep::an_index_lock_is_removed_only_when_the_git_that_made_it_is_proved_dead ... ok"
            },
            {
              "contains": "test merge_upkeep::a_line_of_a_person_in_any_changed_file_stops_the_undo ... ok"
            }
          ],
          "observe": "the program recovers killed merges of temporary projects",
          "cost": {
            "secs": 85,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 900
        }
      ]
    },
    {
      "id": "close-map-work",
      "line": "bee close",
      "result": "close names the state of each map behavior of the feature and what is still open",
      "risk": "medium",
      "paths": [
        "packages/bee-rs/crates/bee/src/verbs/deferred_queue.rs",
        "packages/bee-rs/crates/bee/tests/feature_map_contract/cell_flow.rs"
      ],
      "checks": [
        {
          "id": "lint",
          "method": "static",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
          "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
          "cost": {
            "secs": 15,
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
              "contains": "test cell_flow::close_json_names_the_state_of_each_behavior_and_a_present_page_gets_no_heading ... ok"
            }
          ],
          "observe": "the program closes a feature of a temporary project that has open map work",
          "cost": {
            "secs": 85,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 900
        }
      ]
    },
    {
      "id": "worktree-merge-door",
      "line": "bee worktree merge",
      "result": "the merge opens only for what the records really say, and a part that cannot be read shuts it",
      "risk": "high",
      "paths": [
        "packages/bee-rs/crates/bee/src/verbs/worktree/acceptance_door.rs",
        "packages/bee-rs/crates/bee/src/verbs/worktree/git.rs",
        "packages/bee-rs/crates/bee/src/uat.rs",
        "packages/bee-rs/crates/bee/tests/trust_round_contract.rs"
      ],
      "checks": [
        {
          "id": "lint",
          "method": "static",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings",
          "observe": "clippy ends with no warning; it proves the program compiles, not what it does",
          "cost": {
            "secs": 15,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 600
        },
        {
          "id": "trust-round",
          "method": "contract",
          "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract",
          "expect": [
            {
              "contains": "test no_variable_of_the_caller_takes_a_duty_away_or_opens_the_door ... ok"
            },
            {
              "contains": "test a_right_build_is_merged_under_each_variable_of_the_caller ... ok"
            },
            {
              "contains": "test the_door_refuses_a_config_layer_that_is_there_and_unclear ... ok"
            },
            {
              "contains": "test a_workflow_record_that_says_no_user_test_is_never_passed_by_the_lane_file ... ok"
            },
            {
              "contains": "test a_usual_workflow_record_opens_the_user_gate_and_the_owner_first_guard_as_before ... ok"
            }
          ],
          "observe": "the program merges temporary repositories under git variables of the caller, with unreadable config layers and workflow records",
          "cost": {
            "secs": 90,
            "starts": [
              "build"
            ]
          },
          "timeout_secs": 900
        }
      ]
    }
  ]
}
```

## Gotchas

- `bee worktree merge` needs `--id`, not `--feature`. The id is the directory
  basename (`repo--wt--<slug>`), and `bee worktree list` is where to read it.
- `bee worktree merge` inside a linked worktree does NOT merge in place. It
  emits zero-mutation `exit-worktree-before-merge` transition intent with typed continuation
  parameters (`noCleanup`, `skipUat`, `queueWaitMs`). The merge itself executes
  only from main (or is reconstructed by the Pi belt after replacement on main).
- `bee worktree merge` from main intercepts when the caller session sits in the target worktree,
  emitting `exit-worktree-before-merge` instead of merging. Sessionless callers pass `--detached`
  to merge directly.
- `bee worktree exit` exits the current worktree back to main with zero mutation and without
  merging, keeping the worktree. From main, it requires `--id <id>` and verifies the caller
  session sits in that worktree.
- `sessionRuntime` and `instruction` top-level fields accompany every worktree transition result
  (`new`, `enter`, `exit`, linked `merge`, and merge-from-main detection).
- Exit before merge never deletes the worktree. Teardown runs only after a
  successful merge on main when `--cleanup` is passed or
  `worktree_cleanup_on_merge: true` is configured.
- Pi session relocation does not change `process.cwd()`. It forks the active
  session via `SessionManager.forkFrom` and switches via `ctx.switchSession`.
- Automatic session relocation for agents in Pi occurs only after `agent_settled`.
  During an active turn, the belt intercepts `@@BEE_SESSION_TRANSITION@@` on stderr,
  strips it from the visible tool result, and holds the intent until the turn settles.
- Honest late-runtime failure boundary has three distinct phases:
  1. *Before fork:* Pre-switch validation failures (idle check, session ID mismatch,
     unknown schema, invalid operation, non-canonical path, non-existent target,
     unpersisted session, or missing/empty source session file) fail closed before
     any fork is created. The source session remains active with zero fork files created or deleted.
  2. *Fork exists plus cancellation or pre-teardown switch failure:* If
     `SessionManager.forkFrom` creates a forked session file, but `ctx.switchSession`
     fails before teardown begins (`!transitionTeardownOccurred`) or the user cancels
     the switch, the forked session file is explicitly removed (`rmSync`), cleanly
     preserving the source session without leaving orphaned session artifacts.
  3. *Post-teardown failure:* Once `ctx.switchSession` begins tearing down the
     old runtime context (`transitionTeardownOccurred`), any subsequent upstream
     or downstream failure during target runtime service reconstruction cannot
     promise rollback; the extension logs the Pi error honestly without deleting
     the fork or claiming impossible rollback safety.
- Version compatibility: an older Pi belt ignores additive `sessionTransition`
  JSON metadata and remains in the current checkout; a newer Pi belt with an older
  bee CLI warns of a version mismatch when transition metadata is absent and
  refuses to fork or switch.
- bee places worktrees at `../<repo-basename>--wt--<feature>`, outside the
  sandbox repo. `control-bee cleanup` removes the whole run dir for exactly this
  reason; removing only the sandbox would strand them.
- Merge refuses a dirty main or worktree tree. A bootstrapped gitignored `.bee`
  store alone does not count as dirty.
- **The merge-time `uat` refusal almost never fires.** It runs only when
  `.bee/config.json`'s `uat_stop` resolves to `"merge"`
  (`verbs/worktree/phases.rs`). The default is `"close"` (`uat.rs:44`), so on
  a stock repo `bee worktree merge` never refuses for an unapproved uat gate —
  with zero capped cells or a hundred. The check is not keyed on capped cells at
  all. To drive that refusal, set `uat_stop: "merge"` in the sandbox's
  `.bee/config.json` first.
- The door list is not fixed. `judge-debt` appears only on `standard` and
  `high-risk` lanes, and the `uat` door appears only where `uat_stop` places it —
  on a `small` lane it reports `clear — this lane is exempt from the close-time
  uat door`. Assert on the doors you drove, never on a door count.
- `bee close`'s `mistakes` door reads the feature's capped cells first
  (`trace.no_mistakes` or a non-empty `trace.mistakes`), and falls back to the
  closing run's mailbox only when cell debt remains. A bare
  `bee cells cap --no-mistakes` writes `trace.no_mistakes: true`; `bee mailbox
  reflect --no-mistakes` settles the mailbox half.
- The `Filed for "<feature>"` line is news-only and only in non-`--json` close
  output. A feature whose mistakes were
  all `doctrine`, `none` or absent prints no such line at all, so drive a
  `check` or `architecture` reflection before asserting on it, and under `--json`
  assert on `fix_at_rows`. The rows are
  read with `bee backlog findings --feature <feature>`; `bee backlog rank`
  sinks a P3 finding, so a ranked list is the wrong place to look for them.
- A backlog file that cannot be written never refuses the close. The tail gains
  a line saying the fix-at row(s) were not filed and where, and the close stays
  green — to drive it, make `.bee/backlog.jsonl` unwritable before closing.
- A green non-dry-run close archives the feature's cells into
  `.bee/cells/archive/<feature>/` and auto-commits `.bee/` bookkeeping. Snapshot
  the cells directory before closing if you need its pre-close contents.
- `close --dry-run` claims to run nothing. Prove that by diffing snapshots, not
  by trusting the flag.
