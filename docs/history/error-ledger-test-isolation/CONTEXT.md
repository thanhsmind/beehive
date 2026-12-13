# error-ledger-test-isolation — Context

## Feature Boundary

The owner picked eval proposal `f614d2cac829` at Gate A (decision `82074bf6`). That fingerprint is `worker_guard` guard-deny rows in `.bee/logs/errors.jsonl`: 118 in 24 hours, 39 since the last eval run. This feature stops unit tests from writing those rows into a real store.

## What exists today

- `hooks/worker_guard.rs` `deny()` resolves the store root from the payload `cwd`, else the process current directory, and calls `errors::record_guard_deny` (`hooks/worker_guard.rs:107-118`).
- Unit tests call the hook `run()` with payloads that carry no `cwd` (`hooks/worker_guard.rs:920-940`), so a denial resolves to the checkout that runs `cargo test` and appends to its real ledger.
- `errors::record_with_job` appends to `<root>/.bee/logs/errors.jsonl` for any root, and stamps `BEE_HERDING_JOB_ID` from the environment (`errors.rs:204-216`). A herded worker that runs the suite passes its job id into the rows.
- Measured 2026-12-13: `cargo test --bin bee -- worker_guard` in the main checkout added one `f614d2cac829` row to the main ledger (168 to 169).
- The same rows feed `bee eval run` candidates, the P0b shares and the L0 `no-guard-fight` check, so test noise reads as worker friction.

## Locked Decisions

- D1: In a test build (`cfg(test)`), the error ledger writer appends only when the root lies under `std::env::temp_dir()`. Any other root writes nothing. The release binary is unchanged.
- D2: Tests that assert on ledger rows already use temporary roots; a test that needs a row under a non-temporary root moves to a temporary root.
- D3: The polluted rows already in the main ledger stay; `.bee` stores are changed only through the CLI. The eval proposal loop measures the fix: after merge, `bee eval proposal merged --key f614d2cac829` records the baseline, and later runs give the verdict.
- D4: The draft recorded for `f614d2cac829` named a different cause (workers trying `git push`, quoted patterns read as targets). That cause was not reproduced: the guard allows `rg -n "git push"`, a commit message and a heredoc holding the words. The draft record stays as written; this CONTEXT carries the corrected cause.

## Deferred Ideas

- `echo $(git push)` is not denied by the mode A guard in a Paseo worker; filed as a PBI, out of scope here.
