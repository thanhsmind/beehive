# vr-7t — independent check of vr-7 (upkeep kind ci, red CI due before the schedule)

Cell under test: vr-7, code commit d94b0233c and knowledge commit 479eaf5a1 (`git log --grep 'cell: vr-7'`). PRD BEE-05, decision D9.
Tester: vrw-vr-7t. I share no context with the implementer. Date 2026-12-18. Tested revision: branch wt/verify-results at fb009c00a. `upkeep_group.rs` there is blob 621444d9e, the same blob d94b0233c wrote. `ci_group.rs` and `report_errors.rs` have no commit after d94b0233c.

## Result

Green on every D9 acceptance case, in the built binary and in the cell verify. I changed no product code. I found three acceptance cases with no test. I wrote them and proved them in a throwaway clone, and they catch two seeded mutants. I did not commit them: this round let me run no `bee` command except `herding notify`, so I could not reserve `upkeep_group.rs`. The patch is under "Missing tests" so a worker who holds the reservation can land it as written. Finding 1: the cell verify spawns a `bee` binary that `cargo test --bin bee` does not rebuild, so the verify can pass against a stale build.

## Build

```
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo build --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee   # exit 0
```

## The real red run of main 0af4ed9fe (built binary)

The runs file is the live GitHub list for the commit, saved unedited:

```
gh run list --commit 0af4ed9fe6af41b361b4846b1146b7ad718e6894 --json name,headSha,status,conclusion,databaseId,event,createdAt --limit 20 > runs-0af4ed9fe.json   # exit 0
```

It holds 7 runs: CI failure (50205047267 schedule, 50067911745 and 50067910521 push), Windows failure (50146800571 schedule, 50067912038 and 50067910641 push), and Release binaries success (50067911843). 50205047267 and 50146800571 are the runs CONTEXT.md names as the baseline red causes.

`upkeep due` reads main HEAD from `git rev-parse main`, falling back to `HEAD`. Local `main` here is 973ac3eff, so I ran from a throwaway clone at tag v2.135.0, whose HEAD is 0af4ed9fe and which has no local `main` (`git clone -q --shared --branch v2.135.0 . /tmp/vr7t/repo`). The write guard refused `git checkout -B main 0af4ed9fe` even inside the /tmp clone, so I used the tag clone and nothing else.

### A. HEAD 0af4ed9fe with its real runs: due, ci_red, verify_request

```
cd /tmp/vr7t/repo
BEE_CI_RUNS_FILE=runs-0af4ed9fe.json bee upkeep due --kind ci --json
# exit 10
{
  "schema": "bee-upkeep-due/v1",
  "any_due": true,
  "items": [
    {
      "kind": "ci",
      "skill": null,
      "invoke": "(the CI_RUN constant; its literal spelling is withheld here, see Finding 4)",
      "present": true,
      "due": true,
      "reasons": [
        {"code": "ci_red", "detail": "required CI is red or cancelled on 0af4ed9fe6af41b361b4846b1146b7ad718e6894: CI, Windows"},
        {"code": "repeated_fingerprint", "detail": "fingerprint seen 3+ times since the last run: 489c2573fb8e x87, b65d474e6b05 x2062, b8717ceea3a8 x83"}
      ],
      "info": [],
      "cadence_hours": null,
      "last_run": null,
      "last_ran": null,
      "verify_request": {"sha": "0af4ed9fe6af41b361b4846b1146b7ad718e6894", "red_workflows": ["CI", "Windows"]}
    }
  ]
}
```

The `repeated_fingerprint` rows come from `.bee/supervisor/events.jsonl`, which git tracks at 0af4ed9fe. `report_errors::read_rows` reads it as detector rows. With no `ci-upkeep` run logged, every row counts. That is the designed signal, not a fault of the ci reader.

### B. The same runs file at HEAD 973ac3eff: the runs belong to another sha, so no ci_red

```
cd /tmp/vr7t/repo-main        # git clone --shared --branch main, HEAD 973ac3eff
BEE_CI_RUNS_FILE=runs-0af4ed9fe.json bee upkeep due --kind ci --json
# exit 10 — reasons: repeated_fingerprint only; no ci_red, no verify_request key
```

### C. Cross-check with the vr-3 reader on the same file

```
bee ci check --sha 0af4ed9fe6af41b361b4846b1146b7ad718e6894 --runs-file runs-0af4ed9fe.json --json
# exit 1 — CI run 50205047267 red, Windows run 50146800571 red, verdict fail
```

`ci check` and `upkeep due --kind ci` agree on the sha, on the newest run per workflow, and on both red workflows.

## Cell verify

```
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee upkeep
# exit 0
test result: ok. 52 passed; 0 failed; 1 ignored; 0 measured; 6567 filtered out
```

The 1 ignored is `report_upkeep_wiring_tests::report_child_process`, a child-process helper that is ignored by design. All 8 vr-7 tests ran and passed.

## Acceptance cases

| Case (D9 / vr-7 action) | Unit test | Binary run | Result |
|---|---|---|---|
| Red CI with a fresh last run is still due, schedule notwithstanding | `red_ci_with_a_fresh_last_run_is_still_due_and_names_the_sha_and_the_red_workflows` (vr-7) | A | pass |
| A cancelled required run counts as red | `a_cancelled_required_run_is_red` (vr-7) | — | pass |
| Green CI is not due and has no verify_request | `green_ci_is_not_due_and_carries_no_verify_request` (vr-7) | — | pass |
| `due` and `last_ran` reported apart (ci) | `due_and_last_ran_are_reported_apart` (vr-7) | A (`last_ran: null`, `due: true`) | pass |
| A red-CI due row names the sha and the red workflows | covered in the first test (vr-7) | A, C | pass |
| Hook crash rows since the last run | `a_hook_crash_row_after_the_last_run_makes_ci_due` (vr-7) | — | pass |
| A fingerprint repeated 3+ times since the last run | `a_fingerprint_repeated_three_times_since_the_last_run_makes_ci_due` (vr-7) | A, B | pass |
| Installed binary older than the source | `an_installed_binary_reporting_an_older_version_is_read_from_rs_info`, `version_parts_compare_numerically_not_as_text` (vr-7) | — | pass |
| Only main HEAD counts: a red run on another sha is not ci_red | none before; `a_red_run_on_another_sha_than_head_does_not_make_ci_due` (vr-7t, uncommitted) | B | pass |
| The latest required run decides: newer green over older red, newer red over older green | none before; `only_the_latest_required_run_on_head_decides_red` (vr-7t, uncommitted) | A (3 CI runs, newest red) | pass |
| Every item, not only ci, reports `due` and `last_ran` | none before (the all-items test checks only `cadence_hours`); `every_kind_reports_due_and_last_ran_apart` (vr-7t, uncommitted) | — | pass |

## Missing tests (proven, not committed)

Where: a clone of wt/verify-results at fb009c00a in /tmp, with its own `CARGO_TARGET_DIR`. I did not edit the shared checkout.

```
cargo build --release -p bee --bin bee                      # exit 0
cargo test --release -p bee --bin bee upkeep                # exit 0 — 55 passed; 0 failed; 1 ignored
```

Mutation check. I seeded two mutants in the clone and rebuilt the binary before testing:
1. `ci_group::row_of` picks `min_by_key` instead of `max_by_key`, so the oldest run decides.
2. `Item::json` drops the `"last_ran"` key.

```
cargo build --release -p bee --bin bee && cargo test --release -p bee --bin bee upkeep
# exit 101 — 52 passed; 3 failed
FAILED every_kind_reports_due_and_last_ran_apart
FAILED due_and_last_ran_are_reported_apart
FAILED only_the_latest_required_run_on_head_decides_red
```

No vr-7 test catches mutant 1, and `only_the_latest_required_run_on_head_decides_red` does. I restored the source, rebuilt, and the run went back to 55 passed.

Clippy with `--all-targets -D warnings` in the clone reports no warning in `upkeep_group.rs`. It does report 26 pre-existing errors in other integration test files (`gate_preview.rs` 18, `instruction_laws.rs` 3, `skill_triggers.rs` 2, and one each in `verdict_protocol.rs`, `rule_index_parity.rs`, `hook_contracts.rs`). That is outside BEE-05.

Patch: append inside `mod tests` of `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs`, after the last test.

```rust
    #[test]
    fn a_red_run_on_another_sha_than_head_does_not_make_ci_due() {
        let tmp = store();
        commit_sha(tmp.path());
        let runs = runs_file(tmp.path(), "0af4ed9fe6af41b361b4846b1146b7ad718e6894", "failure", "failure");
        let (code, v, text) = ci_due(tmp.path(), &runs);
        assert_eq!(code, Some(0), "{text}");
        let i = item(&v, "ci");
        assert_eq!(i["present"], true, "{text}");
        assert_eq!(i["due"], false, "{text}");
        assert!(reason_codes(i, "reasons").is_empty(), "{text}");
        assert!(i.get("verify_request").is_none(), "{text}");
    }

    #[test]
    fn only_the_latest_required_run_on_head_decides_red() {
        let tmp = store();
        let sha = commit_sha(tmp.path());
        let run = |name: &str, conclusion: &str, id: u64| {
            json!({"name": name, "headSha": sha, "status": "completed", "conclusion": conclusion, "databaseId": id, "event": "push"})
        };
        let path = tmp.path().join("runs.json");
        std::fs::write(&path, json!([run("CI", "failure", 1), run("CI", "success", 3), run("Windows", "success", 2)]).to_string()).unwrap();
        let (code, v, text) = ci_due(tmp.path(), &path);
        assert_eq!(code, Some(0), "{text}");
        assert_eq!(item(&v, "ci")["due"], false, "{text}");
        std::fs::write(&path, json!([run("CI", "success", 1), run("CI", "failure", 3), run("Windows", "success", 2)]).to_string()).unwrap();
        let (code, v, text) = ci_due(tmp.path(), &path);
        assert_eq!(code, Some(10), "{text}");
        let i = item(&v, "ci");
        assert_eq!(i["due"], true, "{text}");
        assert_eq!(i["verify_request"]["sha"], sha.as_str());
        assert_eq!(i["verify_request"]["red_workflows"], json!(["CI"]));
    }

    #[test]
    fn every_kind_reports_due_and_last_ran_apart() {
        let tmp = store();
        log_row(tmp.path(), "knowledge-upkeep", "2026-12-01T00:00:00.000Z", "clean — nothing");
        let (_, v, text) = due(tmp.path(), &["--json"]);
        let items = v["items"].as_array().unwrap();
        assert_eq!(items.len(), 6, "{text}");
        for i in items {
            assert!(i["due"].is_boolean(), "{i}");
            assert!(i.get("last_ran").is_some(), "{i}");
        }
        assert_eq!(item(&v, "knowledge")["last_ran"], "2026-12-01T00:00:00.000Z", "{text}");
        assert!(item(&v, "ci")["last_ran"].is_null(), "{text}");
    }
```

## Findings

1. **The cell verify can pass on a stale binary.** The ci tests spawn `test_support::built_bee()`, the `bee` file found above the test executable (`target/release/bee`). `cargo test --bin bee` builds only the test harness, not that binary. With both mutants in the source and no rebuild, the verify still passed 55/55. It went red (3 failed) only after `cargo build --bin bee`. vr-7's green verify is real: I rebuilt before running. But the verify command alone does not prove it. A fix belongs to the verify pipeline (build the bin first, or have the cap's verify do it), outside this cell.
2. **The three acceptance cases above have no committed test.** The patch is proven. Landing it needs a reservation on `upkeep_group.rs`, which this round could not take.
3. **`upkeep due --kind ci` is present only with `.github/workflows` or `BEE_CI_RUNS_FILE` set.** Without either, the ci item reads `present: false`, and its hook crash, fingerprint and stale binary signals are not assessed. This is a note on scope, not a failure.
4. **The ci item's `invoke` fails the CLI-shape guard.** `CI_RUN` in `upkeep_group.rs` is the `ci check` verb with only `--json`, no `--sha`. The guard refuses it: `does not match ci.check's schema — required, missing (--sha)`. Quoting it in this report turned `no_shipped_command_spelling_is_refused_by_the_widened_guard` red on `vr-7t.md`, so the JSON above withholds the literal. A fix is product code (name the sha in the invoke, or make `--sha` default to main HEAD), outside this tester cell.

## Full proof command

Command: the round's proof, `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`.

- In the shared feature worktree: exit 101. The test build did not compile: `E0063 missing fields detail and pattern in initializer of report_errors::Row` at `eval_group.rs:532` and `eval_l0.rs:303`. The cause is a sibling worker's uncommitted edit to `report_errors.rs` (git status shows 9 modified product files I did not touch). This is not vr-7 and not this cell.
- In the clean clone at fb009c00a with the 3 gap tests: clippy exit 0. Tests exit 101, totals over all targets 7291 passed, 5 failed, 51 ignored; the `bee` bin target ran 6587 passed, 5 failed, 31 ignored. 4 of the 5 failures are environmental: the clone sits under /tmp and these tests require a root outside the temp dir (`errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir`, and three `cross_project_*` write-guard tests with "the manifest dir must sit outside the temp dir"). The fifth is `no_shipped_command_spelling_is_refused_by_the_widened_guard` on the 5 `bench run --check-only` spellings in `vr-11t.md`, the finding vr-11t already recorded. No failure is in `upkeep_group.rs` or `ci_group.rs`.
