# Keep test data inside a storage limit

A user runs a test that makes data and bee keeps the data inside a limit. `bee
storage` starts the managed run, shows what is held, previews a cleanup and
shares unchanging files. A stop at the limit is a failure, never a pass.

## Sub-features

- `storage-run` gives a run its own folder and stops it at the limit.
- `storage-clean` shows what can go, and refuses what it cannot explain.
- `storage-cache` keeps one read-only copy of unchanging files for all projects.
- `storage-logs` turns a full event log and reads its old copies.
- `storage-entry-points` holds `bee test`, the write guard and a session start to
  the limit.
- `storage-help` registers each `bee storage` verb.

## How to get to it (user POV)

- Run `bee storage run --feature <name> -- <command>` for a test that makes data.
- Run `bee storage status` to see the limits, the runs and the growth.
- Run `bee storage clean` for a preview; a person adds `--apply`.
- Run `bee storage audit` to read each stop, refusal and removal.
- Run `bee storage cache put`, `path`, `release` or `list` for shared files.
- Run `bee test`; it uses a managed run by itself.
- Write more events than the limit of a log; a full event log turns by itself.
- Run `bee storage --help` to see the verbs.

## Driving it with control-bee

Preconditions:

- A checkout of this repository. The program is built from it through
  `bash scripts/own-profile.sh`. These recipes need no control-bee sandbox.

- **All storage behaviors.** Run
  `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home`.
  Each file ends with `test result: ok.` and names its ignored tests. An ignored
  test did not run and is no proof.
- **Two projects at the same time.** Run
  `bash .bee/verify/core/run-core --build --only K10-storage --out <dir>`.
  The case passes, and `claims.jsonl` lists each claim that was not run.

```json bee-map
{
 "paths": ["packages/bee-rs/crates/bee/src/storage/**", "packages/bee-rs/crates/bee/src/verbs/storage_group.rs", "packages/bee-rs/crates/bee/src/verbs/feedback.rs"],
 "depends_on": ["packages/bee-rs/crates/bee/src/fsutil.rs", "packages/bee-rs/crates/bee/src/main.rs", "packages/bee-rs/crates/bee/src/verbs/mod.rs", "packages/bee-rs/crates/bee/src/verbs/test_runner.rs", "packages/bee-rs/crates/bee/src/verbs/verdict/scratch.rs", "packages/bee-rs/crates/bee/src/hooks/session_init.rs", "packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs", "packages/bee-rs/crates/bee/src/hooks/write_guard/mod.rs"],
 "behaviors": [
  {
   "id": "storage-run",
   "line": "bee storage run",
   "criteria": ["storage-run"],
   "result": "a run stops at the limit with exit 90 and a crash keeps its data",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/storage/run.rs", "packages/bee-rs/crates/bee/src/storage/record.rs", "packages/bee-rs/crates/bee/src/storage/shared.rs", "packages/bee-rs/crates/bee/src/storage/store.rs", "packages/bee-rs/crates/bee/src/storage/charge.rs", "packages/bee-rs/crates/bee/src/storage/limits.rs", "packages/bee-rs/crates/bee/src/storage/mod.rs", "packages/bee-rs/crates/bee/tests/storage_contract.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test defaults_apply_and_a_config_only_lowers ... ok"}, {"contains": "test two_worktrees_count_together_and_only_the_run_that_passes_the_limit_stops ... ok"}, {"contains": "test a_fast_command_over_the_limit_is_never_a_pass ... ok"}, {"contains": "test the_stop_at_the_limit_ends_a_writer_below_timeout_and_nothing_outside_the_run ... ok"}, {"contains": "test a_held_lock_and_a_crash_keep_the_data ... ok"}], "observe": "real runs in throwaway projects stop at a small limit, end their processes and keep their data", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "storage-clean",
   "line": "bee storage clean",
   "criteria": ["storage-clean"],
   "result": "a preview and a refusal name each run and change no file outside its data",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/storage/reclaim.rs", "packages/bee-rs/crates/bee/src/storage/audit.rs", "packages/bee-rs/crates/bee/src/storage/status.rs", "packages/bee-rs/crates/bee/src/verbs/storage_group.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test a_link_a_changed_record_a_lost_lock_and_a_foreign_entry_are_named ... ok"}, {"contains": "test a_visible_process_that_works_in_data_refuses_a_removal ... ok"}, {"contains": "test status_physical_gives_the_btrfs_estimate_or_not_measured ... ok"}], "observe": "what bee cannot explain is refused and named; the real removal is an ignored test and this check does not prove it", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "storage-cache",
   "line": "bee storage cache",
   "criteria": ["storage-cache"],
   "result": "one build gives one read-only entry and a full cache names what must go",
   "risk": "medium",
   "paths": ["packages/bee-rs/crates/bee/src/storage/cache.rs", "packages/bee-rs/crates/bee/tests/storage_cache.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test two_projects_that_ask_at_one_time_get_one_build_and_one_read_only_entry ... ok"}, {"contains": "test a_case_gets_its_own_writable_copy_of_a_sample_repository ... ok"}, {"contains": "test a_full_cache_names_the_oldest_free_entry_and_never_a_live_one ... ok"}], "observe": "two projects share one entry, each case gets its own copy, and the limit refuses a new entry", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "storage-logs",
   "line": "a full event log",
   "criteria": ["storage-logs"],
   "result": "a log turns at the limit, its readers see the old copies and a record never turns",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/storage/logs.rs", "packages/bee-rs/crates/bee/src/hooks/tools_logger.rs", "packages/bee-rs/crates/bee/src/verbs/feedback.rs", "packages/bee-rs/crates/bee/tests/storage_logs.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test processes_that_append_at_the_limit_lose_no_line_and_make_one_turn ... ok"}, {"contains": "test with_no_permission_a_full_log_drops_no_old_copy_and_status_names_it ... ok"}, {"contains": "test a_dispatch_proof_is_found_in_each_old_copy ... ok"}, {"contains": "test timings_count_the_rows_of_the_old_copies ... ok"}, {"contains": "test records_and_gate_results_never_turn ... ok"}], "observe": "writers at the same time lose no line, and the dispatch and timing readers count the old copies", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "storage-entry-points",
   "line": "bee test",
   "criteria": ["storage-entry-points"],
   "result": "bee test stops red at the limit, the guard refuses growth and a session start keeps the data",
   "risk": "high",
   "paths": ["packages/bee-rs/crates/bee/src/storage/growth.rs", "packages/bee-rs/crates/bee/src/hooks/write_guard/scratch_growth.rs", "packages/bee-rs/crates/bee/tests/storage_entry_points.rs"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test bee_test_the_guard_and_the_session_start_keep_the_limit ... ok"}], "observe": "one project goes through bee test, the write guard and a session start with a small limit", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  },
  {
   "id": "storage-help",
   "line": "bee storage --help",
   "criteria": ["storage-help"],
   "result": "each shipped verb is registered and has a home or a reason",
   "risk": "low",
   "paths": ["packages/bee-rs/crates/bee/src/generated/registry_payload.json", "packages/bee-rs/crates/bee/tests/verb_doctrine_home_allowlist.txt"],
   "checks": [
    {"id": "lint", "method": "static", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings", "observe": "clippy ends with no warning; it proves the program compiles, not what it does", "cost": {"secs": 20, "starts": ["build"]}, "timeout_secs": 600},
    {"id": "storage-tests", "method": "contract", "run": "PATH=\"${CARGO_HOME:-$HOME/.cargo}/bin:$PATH\" bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test storage_contract --test storage_cache --test storage_logs --test storage_entry_points --test verb_doctrine_home", "expect": [{"contains": "test every_shipped_verb_has_a_doctrine_home_or_an_allowlist_reason ... ok"}], "observe": "each verb of the registry has a doctrine home or a line in the allowlist", "cost": {"secs": 50, "starts": ["build"]}, "timeout_secs": 900}
   ]
  }
 ]
}
```

## Gotchas

- The checks do not prove a real removal. Those tests are ignored, and a host
  that permits a removal runs them.
- A run of `K10-storage` keeps its data on a host where bee may not remove, and
  the data counts against the limit of the branch.
- `bee storage status` measures the scratch folders of each worktree with no time
  limit, so it can take a minute in a large repository.
- `K10-storage` fails on a host that permits an agent to remove, because it
  proves the refusals.
