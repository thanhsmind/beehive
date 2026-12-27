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
- `verify-request` runs affected and the verdict of one request.
- `verdict-decide` decides one request against the duties of the default branch.
  A part of a commit or of the store that cannot be read is never read as
  absent, and the report shows the name of a changed lock as a claim.

## How to get to it (user POV)

- Run `bee verify impact` to see the plan, with `--stage`, `--base` or `--files`.
- Run `bee verify quick` while changing code; `--check <feature>/<check>
  --reason <text>` forces one deferred check.
- Run `bee verify affected --base <ref>` on a committed candidate.
- Run `bee verify affected --base <ref> --request-id <id>` to also run and
  decide the locked plan of a request.
- Run `bee verify full` before a release.
- Run `bee verify upkeep` to see what the map still misses.
- Run `bee verdict decide --request-id <id>`, then `bee verdict report
  --request-id <id>`.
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

- **The verdict of a request.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract --test verdict_acceptance_contract`.
  Each file ends with `test result: ok.`.

```json bee-map
{
 "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/unclear.rs", "packages/bee-rs/crates/bee/tests/trust_round_contract.rs", "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"],
 "depends_on": ["packages/bee-rs/crates/bee/src/verbs/verdict/runner.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/scope.rs", "packages/bee-rs/crates/bee/src/verbs/test_impact.rs", "packages/bee-rs/crates/bee/src/verbs/test_runner.rs"],
 "behaviors": [
  {
   "id": "verify-impact",
   "line": "bee verify impact",
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/verify_contract.rs"],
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
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/verify_contract.rs"],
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
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/verify_contract.rs", "packages/bee-rs/crates/bee/tests/verify_plan_contract.rs"],
   "criteria": ["verify-affected"],
   "result": "missing proof is unverified and a failed expectation is rejected",
   "risk": "high",
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test affected_names_what_did_not_run_and_does_not_start_a_fallback_suite ... ok"}, {"contains": "test a_duty_with_verdict_cases_runs_once_and_the_conclusion_is_the_lower_one ... ok"}], "observe": "the program plans, runs and reads verification of temporary projects", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "plan-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_plan_contract", "expect": [{"contains": "test a_moved_behavior_that_keeps_its_id_keeps_its_expectations ... ok"}, {"contains": "test a_removed_permission_check_stays_also_after_a_decision_names_its_exact_token ... ok"}, {"contains": "test an_approval_after_a_move_leaves_no_old_path_unmapped ... ok"}], "observe": "affected keeps the duty of the base when a change of a temporary project weakens its map", "cost": {"secs": 53, "starts": ["build"]}, "timeout_secs": 900}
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
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/verify_contract.rs"],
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
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/verify_contract.rs"],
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
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verify/**", "packages/bee-rs/crates/bee/tests/feature_map_contract.rs", "packages/bee-rs/crates/bee/tests/feature_map_contract/core.rs", "packages/bee-rs/crates/bee/tests/feature_map_contract/symbols.rs", "packages/bee-rs/crates/bee/src/generated/registry_payload.json", "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"],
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
    },
    {"id": "symbol-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test feature_map_contract", "expect": [{"contains": "test symbols::sp2_a_symbol_is_stored_rendered_and_stays_byte_for_byte ... ok"}, {"contains": "test symbols::sp3_a_moved_file_keeps_the_id_the_criteria_and_the_symbol ... ok"}, {"contains": "test symbols::sp3_a_renamed_function_with_the_same_body_is_followed ... ok"}], "observe": "the program keeps and follows the symbol of a behavior in temporary projects", "cost": {"secs": 85, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "command-refs", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test skill_command_refs", "expect": [{"contains": "test every_quoted_bee_command_and_skill_name_resolves ... ok"}], "observe": "each bee command and flag that a skill quotes is in the registry of the program", "cost": {"secs": 52, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "verb-home", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verb_doctrine_home", "expect": [{"contains": "test every_shipped_verb_has_a_doctrine_home_or_an_allowlist_reason ... ok"}], "observe": "each verb of the registry has a doctrine home or a row of the allowlist, and no row names a lost verb", "cost": {"secs": 52, "starts": ["build"]}, "timeout_secs": 900}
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
    "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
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
  },
  {
   "id": "verify-request",
   "line": "bee verify affected --base <ref> --request-id <id>",
   "result": "the conclusion is the lower one of affected and the verdict of the locked plan",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verdict/acceptance.rs", "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "verify-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verify_contract", "expect": [{"contains": "test a_duty_with_verdict_cases_runs_once_and_the_conclusion_is_the_lower_one ... ok"}, {"contains": "test no_name_and_no_stored_record_approves_a_map_change_for_the_verdict ... ok"}], "observe": "affected with a request runs the verdict one time and takes the lower conclusion", "cost": {"secs": 53, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "verdict-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract", "expect": [{"contains": "test enforce_merges_only_a_head_that_has_its_own_verified_verdict ... ok"}, {"contains": "test a_failure_beside_a_gap_is_rejected_and_lists_both ... ok"}, {"contains": "test a_gap_with_no_failure_beside_it_is_unverified ... ok"}], "observe": "the program locks, runs and decides acceptance plans of temporary projects", "cost": {"secs": 57, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "verdict-decide",
   "line": "bee verdict decide --request-id <id>",
   "result": "a verdict holds the duties of the default branch, reads no unclear part as absent and shows the name of a changed lock as a claim",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/verbs/verdict/fields.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/mod.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/plan.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/policy.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/report.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/store.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/trusted.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/unclear.rs", "packages/bee-rs/crates/bee/tests/trust_round_contract.rs", "packages/bee-rs/crates/bee/tests/verdict_acceptance_contract.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 15, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "trust-round", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test trust_round_contract", "expect": [{"contains": "test a_weak_x_in_the_main_checkout_gives_a_rejected_build_and_a_shut_door ... ok"}, {"contains": "test the_one_name_that_origin_tracks_is_the_default ... ok"}, {"contains": "test a_main_that_was_started_anew_takes_no_build_of_the_old_history ... ok"}, {"contains": "test a_store_file_that_is_there_and_unclear_gives_no_verified_and_opens_no_door ... ok"}, {"contains": "test a_row_store_with_a_byte_order_mark_is_read ... ok"}], "observe": "the program decides requests of temporary repositories with a weak, lost, new or unreadable default branch and store", "cost": {"secs": 90, "starts": ["build"]}, "timeout_secs": 900},
    {"id": "verdict-contract", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_contract", "expect": [{"contains": "test a_lock_that_only_adds_needs_no_approval_and_keeps_the_history_of_the_build ... ok"}, {"contains": "test the_report_shows_the_name_of_each_changed_lock_as_a_claim ... ok"}, {"contains": "test the_git_variables_of_the_caller_and_a_bare_setting_take_no_duty_away ... ok"}], "observe": "the program locks, runs and decides acceptance plans of temporary projects", "cost": {"secs": 57, "starts": ["build"]}, "timeout_secs": 900}
   ]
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
