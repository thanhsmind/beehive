# vr-53t: independent check of vr-53

Commit under test: 9fa81f003 (git log --grep 'cell: vr-53$'). Every cargo command below ran with TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp.

## Cases

| # | Case | Command | Exit | Result |
|---|------|---------|------|--------|
| 1 | No test function or assertion removed | `git show 9fa81f003 --numstat` and `git diff 9fa81f003~1 9fa81f003 -- packages/ \| rg -c '^-[^-]'` | 0 / 1 (no match) | 14 added, 0 deleted in verdict_authority.rs; 0 removed lines. Pass |
| 2 | Each new cfg gate matches a unix-only or fail-closed product path | read of the diff and src/verbs/verdict/authority.rs | n/a | One new gate: `#[cfg(unix)]` on vr49_a_fake_verifier_first_on_path_that_exits_zero_never_reads_accepted. The product resolves the verifier only through `protected_verifier`, which calls `chain_protected`; under `cfg(not(unix))` that returns false, so `Authority::resolve` returns None and trust is Unconfigured. The candidates are unix absolute paths, which also fail `is_absolute` on Windows. Fails closed. Pass |
| 3 | Red before vr-53: parent test file on the Windows target | parent file swapped in, `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml`, file restored with git checkout | 101 | 2 errors at verdict_authority.rs:883 (std::os::unix) and :893 (Permissions::from_mode). Confirms the vr-53 premise |
| 4 | Windows cross check of every test target, after vr-53 and this cell | `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` (workspace members bee and fleet; -v showed verdict_authority rebuilt) | 0 | Finished; no warning or error names verdict_authority.rs. Pass |
| 5 | verdict_authority | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority` | 0 | 40 passed, 0 failed (vr-53 reported 39; +1 is vr53t). vr49, vr53 and vr53t ok |
| 6 | verdict_acceptance_trust | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust` | 0 | 27 passed, 0 failed |
| 7 | bin bee verdict filter | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict` | 0 | 112 passed, 0 failed, 6605 filtered out |
| 8 | clippy on the touched test target | `cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority -- -D warnings` | 0 | clippy-driver ran on verdict_authority; no warning |

## Gap found and covered

The cfg(unix) gate on vr49 removed the only test of the fake-verifier-first-on-PATH attack from the Windows build. The new vr53 test covers a user-owned signers file with a valid signature, which `a_signed_attestation_from_a_source_in_a_user_writable_chain_is_pending_human` already covers on every platform; it adds no new case.

Added `vr53t_a_fake_verifier_first_on_path_with_a_tampered_attestation_never_reads_accepted_on_any_platform`: the vr49 attack with no unix-only API. The fake is `ssh-keygen` (sh, mode set through the existing `set_mode`) on unix and `ssh-keygen.cmd` on Windows. The attestation is tampered after signing, so it reads accepted only if the fake verifier runs. The test asserts not accepted and pending with human_authority_unconfigured.

To make that test portable, `Sandbox::bee` now builds the PATH prefix with `std::env::split_paths` and `join_paths` in place of a hard-coded `:`. The unix value is the same; on Windows the old join would have corrupted PATH.

## Skipped

- The full suite (`cargo clippy ... -- -D warnings && cargo test --release --no-fail-fast`): the worker guard refused it. It runs once per feature through `bee test`.
- The new test was not run on a real Windows host: only the cross check (compile) ran here. On Windows the product fails closed before any verifier runs, so the test needs ssh-keygen on PATH to get past `have_ssh_keygen`. Without it, the test skips.
- No product mutation to show the new test red: the cell forbids product changes.
