# Verify a change from the feature map

A user asks what a change owes, and runs it. `bee verify` reads the changed
files and the `json bee-map` blocks of these pages, selects checks, runs them and
says what was not run. A check that did not run is never a pass.

## Sub-features

- `verify-impact` names each hit behavior, each selected and each deferred check,
  and each gap. It runs nothing.
- `verify-quick` runs the cheap checks in the present checkout.
- `verify-affected` runs the missing duties on the committed candidate.
- `verify-full` runs each check of each page and drives the pages with no block.
- `verify-upkeep` reports the gaps of the map and the newest full result.
- `verify-map` bee verify map
- `upkeep-record` bee upkeep record --kind verify

## How to get to it (user POV)

- Run `bee verify impact` to see the plan, with `--stage`, `--base` or `--files`.
- Run `bee verify quick` while changing code; `--check <feature>/<check>
  --reason <text>` forces one deferred check.
- Run `bee verify affected --base <ref>` on a committed candidate.
- Run `bee verify full` before a release.
- Run `bee verify upkeep` to see what the map still misses.
- bee verify map
- bee upkeep record --kind verify

## Driving it with control-bee

Preconditions:

- A checkout of this repository. The program is built from it through
  `bash scripts/own-profile.sh`. These recipes need no control-bee sandbox.

- **Plan a change.** Run
  `bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- verify impact --files packages/bee-rs/crates/bee/src/verbs/cells/duties.rs`.
  The first line starts with `verify stage quick`. `planned` holds the `lint`
  checks of the cells page, and `deferred` holds its `flow` and contract checks
  with `cost_high`.
- **Run one deferred check.** Run
  `bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- verify quick --files packages/bee-rs/crates/bee/src/verbs/cells/duties.rs --check cells-and-proof/flow --reason "cells change"`.
  The planned `lint` and the forced check run, and the deferred list is still
  printed beside the conclusion.
- **Read the gaps.** Run
  `bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- verify upkeep`.
  Each page without a block is a `no_data` gap, the conclusion is
  `changes_needed` and the exit code is `3`.
- **Affected and full.** Run
  `bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract`.
  It runs `quick`, `affected`, `full` and `upkeep` on temporary projects and ends
  with `test result: ok.`.

```json bee-map
{
 "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**"],
 "depends_on": ["packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs", "packages/bee-rs/crates/bee/src/verbs/test_impact.rs", "packages/bee-rs/crates/bee/src/verbs/test_runner.rs"],
 "behaviors": [
  {
   "id": "verify-impact",
   "line": "bee verify impact",
   "criteria": ["verify-impact"],
   "result": "each hit behavior and each gap is named and nothing runs",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "impact-here", "method": "command", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo run -q --manifest-path packages/bee-rs/Cargo.toml -p bee -- verify impact --files packages/bee-rs/crates/bee/src/verbs/cells/duties.rs --json", "expect": [{"contains": "\"schema\": \"bee-verify/1\""}, {"contains": "\"feature\": \"cells-and-proof\""}, {"contains": "\"behavior\": \"cell-cap\""}], "observe": "a cells file selects the behaviors of the cells page", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test each_hit_names_its_reason_and_each_check_is_selected_or_deferred ... ok"}, {"contains": "test a_missing_map_an_invalid_block_and_an_unmapped_file_are_named_gaps ... ok"}, {"contains": "test a_weaker_map_in_the_same_change_keeps_the_duty_of_the_base ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
     "symbol": "plan_for"
    }
   ]
  },
  {
   "id": "verify-quick",
   "line": "bee verify quick",
   "criteria": ["verify-quick"],
   "result": "only cheap checks run and each other check is deferred with its reason",
   "risk": "high",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test quick_judges_the_expectation_and_reuses_only_the_same_content ... ok"}, {"contains": "test a_cheap_name_that_starts_a_stack_two_levels_down_is_not_selected ... ok"}, {"contains": "test a_stack_that_only_shows_while_it_runs_ends_the_quick_check ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
     "symbol": "run"
    }
   ]
  },
  {
   "id": "verify-affected",
   "line": "bee verify affected",
   "criteria": ["verify-affected"],
   "result": "missing proof is unverified and a failed expectation is rejected",
   "risk": "high",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test affected_names_what_did_not_run_and_does_not_start_a_fallback_suite ... ok"}, {"contains": "test a_duty_with_verdict_cases_runs_once_and_the_conclusion_is_the_lower_one ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
     "symbol": "run"
    }
   ]
  },
  {
   "id": "verify-full",
   "line": "bee verify full",
   "criteria": ["verify-full"],
   "result": "each check of each page runs and the other pages are driven",
   "risk": "medium",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test full_drives_the_pages_with_no_block_and_upkeep_reads_its_failure ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/run.rs",
     "symbol": "run"
    }
   ]
  },
  {
   "id": "verify-upkeep",
   "line": "bee verify upkeep",
   "criteria": ["verify-upkeep"],
   "result": "map gaps and the newest full result are read and nothing is written",
   "risk": "low",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test impact_and_upkeep_write_nothing ... ok"}, {"contains": "test full_drives_the_pages_with_no_block_and_upkeep_reads_its_failure ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ],
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/mod.rs",
     "symbol": "upkeep_for"
    }
   ]
  },
  {
   "id": "verify-map",
   "line": "bee verify map",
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
       "contains": "test core_cases::a_preview_writes_nothing_also_in_a_read_only_project ... ok"
      },
      {
       "contains": "test core_cases::a_proposal_makes_one_page_one_link_and_the_copy_and_a_second_run_changes_no_byte ... ok"
      },
      {
       "contains": "test core_cases::a_changed_business_value_waits_for_a_decision_that_names_the_token ... ok"
      },
      {
       "contains": "test core_cases::a_check_that_pushes_through_a_script_is_not_written ... ok"
      }
     ],
     "observe": "the program previews and writes the map of temporary projects",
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
    "H48: a second task finds the page and the ids of the first one and adds to them",
    "H49: an old page keeps each of its bytes when it gets data",
    "H56: a second run changes no byte"
   ],
   "result": "the map of the project follows the approved work and no business value changes without a decision",
   "risk": "high",
   "entry_points": [
    {
     "file": "packages/bee-rs/crates/bee/src/verbs/verify/lifecycle/mod.rs",
     "symbol": "try_native"
    }
   ]
  },
  {
   "id": "upkeep-record",
   "line": "bee upkeep record --kind verify",
   "paths": [
    "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs"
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
       "contains": "test merge_upkeep::a_blocked_run_waits_for_a_changed_condition_and_clean_needs_a_closed_scope ... ok"
      },
      {
       "contains": "test merge_upkeep::clean_is_refused_on_a_failed_or_missing_check_of_the_scope ... ok"
      },
      {
       "contains": "test merge_upkeep::a_scoped_clean_run_is_no_success_of_the_whole_project ... ok"
      }
     ],
     "observe": "the program records verify upkeep runs of temporary projects and reads when upkeep is due",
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
    "H64: an upkeep run is recorded with its outcome and commit, and is not due again while nothing changed"
   ],
   "result": "bee upkeep due says why the verification needs work, or that it does not",
   "risk": "medium"
  }
 ]
}
```

## Gotchas

- `impact` exits `0` when it can print a plan, also when the plan has gaps.
- `affected` refuses a checkout with an uncommitted file outside `.bee/` with the
  reason `dirty_candidate`, and runs nothing.
- A forced `--check` needs `--reason`.
- A check that builds the program is over the quick budget after a source
  change, so quick selects only `lint` for a code change here.
