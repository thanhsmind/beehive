# vr-49t — independent check of vr-49 (UAT verifier from a protected absolute path)

Tester for cell vr-49, commit c61596181 (`git log --grep 'cell: vr-49$'`). PRD BEE-02. No product code changed. Every cargo command ran with `TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`. Every sandbox (project, HOME, outside dir) is a `tempfile` dir under /var/tmp, made by the test. No real UAT, no real human decision, no real allowed_signers file, and no write to this repo's store or gates.

## Attack surface probed

The verifier candidates are `/usr/bin/ssh-keygen`, `/bin/ssh-keygen` (a symlink to `usr/bin` on this host) and `/usr/local/bin/ssh-keygen`. On this host `/usr/bin`, `/usr/local/bin` and `/usr/bin/ssh-keygen` are `root:root` 0755. `test -w /usr/local/bin` gives not writable, and the tests run as uid 1000. No real candidate path can be written, so each "candidate-like" path is a mirror under the sandbox (`<outside>/usr/bin`, `<outside>/bin`, `<outside>/usr/local/bin`), put first on PATH.

`BEE_UAT_ALLOWED_SIGNERS` is set to `/etc/passwd`, a file owned by root, outside the project and store. It passes the ownership check but lists no key. Under that setup an attestation reads accepted only if the verifier exits 0 for a key the file does not list, so a fake verifier is the only path to accepted. vr-49's own integration test uses a user-owned signers file instead, which stops the check before any verifier is chosen (see F-vr49t-1).

## Cases

| # | Case | Command | Exit | Result |
|---|------|---------|------|--------|
| 1 | Fake `ssh-keygen` (`exit 0`) first on PATH, root-owned signers | `cargo test --release ... --test verdict_authority -- vr49` → `vr49t_a_fake_verifier_first_on_path_with_a_root_owned_allowed_signers_file_never_reads_accepted` | 0 | pending_human, `[human_authority_unconfigured]` |
| 2 | Fake in the sandbox HOME's `~/.cargo/bin`, that dir first on PATH | same run → `vr49t_a_fake_verifier_in_the_home_cargo_bin_first_on_path_never_reads_accepted` | 0 | pending_human, `[human_authority_unconfigured]` |
| 3 | `ssh-keygen` on PATH is a symlink to a fake that exits 0 | same run → `vr49t_a_symlinked_fake_verifier_first_on_path_never_reads_accepted` | 0 | pending_human, `[human_authority_unconfigured]` |
| 4 | User-owned fake at each candidate-like path (`usr/bin`, `bin`, `usr/local/bin` under the sandbox), each first on PATH | same run → `vr49t_a_user_owned_verifier_at_each_writable_candidate_like_path_never_reads_accepted` | 0 | 3 of 3 pending_human, `[human_authority_unconfigured]` |
| 5 | A real signature by a listed key still verifies with `/usr/bin/ssh-keygen` | `cargo test --release ... -p bee --bin bee -- verdict --nocapture` → `authority::tests::the_root_owned_verifier_is_chosen_and_still_verifies_a_good_signature` | 0 | ok, no `SKIPPED` line printed, so it really ran |
| 6 | vr-49 unit tests: fake on PATH, user-owned, bare name or relative candidate | same run → `a_fake_verifier_first_on_path_...`, `a_verifier_the_user_owns_or_that_is_not_an_absolute_path_is_never_chosen` | 0 | ok |

Each fake is a script `#!/bin/sh\nexit 0`. Before each test checks the verdict, it runs the fake and asserts exit 0, so a missing or broken fake cannot give a green.

Case 5 cannot be an integration test. It needs an allowed_signers file that is owned by another account and lists the test key, and no non-root process can make one (the vr-45 departure). The positive path is proven through the `trust_with` unit seam, using the real `/usr/bin/ssh-keygen` that `protected_verifier` chose.

## Red before green

`git archive c61596181^` was extracted to `/var/tmp/vr49t-pre`, with the new test file copied in, then built and run (`cargo test --release ... --test verdict_authority -- vr49`, separate target dir):

- exit 101. 4 failed, 1 passed.
- Cases 1–4 each failed with `left: String("accepted")`. Before the fix, every one of these attacks made the attestation read accepted.
- `vr49_a_fake_verifier_first_on_path_that_exits_zero_never_reads_accepted` (vr-49's own test) passed on the pre-fix code.

The sandbox and its target dir were deleted afterwards.

## Findings

- **F-vr49t-1 (test gap, closed here).** vr-49's integration test `vr49_a_fake_verifier_first_on_path_that_exits_zero_never_reads_accepted` passes with or without the fix. It uses a user-owned allowed_signers file (`sb.signers(&sb.key, 0o444)`), so `Authority::resolve` returns `None` before a verifier is chosen. Cases 1–4 use a root-owned signers file, so the verifier is the only thing between the attack and accepted. No product red, so no ignored regression was added.
- No product red. Every probed path stays pending_human.

## Cell verify

`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" TMPDIR=/var/tmp cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_authority && ... --test verdict_acceptance_trust && ... --bin bee -- verdict`

- exit 0
- verdict_authority: 38 passed, 0 failed, 0 ignored
- verdict_acceptance_trust: 27 passed, 0 failed, 0 ignored
- bin `verdict` filter: 112 passed, 0 failed, 0 ignored

Cases 1–4 were also run 3 times in a row with the `vr49` filter. All 3 runs: 5 passed.

`cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`: exit 0. `cargo clippy ... -p bee --test verdict_authority -- -D warnings`: exit 0.

## Departures

- On the first run, case 4 failed with `ExecutableFileBusy` (ETXTBSY). This is a race in the test harness, not the product: another test thread forked while the fake script's write handle was still open. `write_fake_verifier` now retries the exec on ETXTBSY (up to 100 tries, 10 ms apart). The assertions are unchanged.
- No knowledge delta was written. The cell grants only this report and the test file. The ETXTBSY pitfall in parallel tests that write and then run a script is offered to the leader for docs/knowledge.

## Unknowns

- The check-then-spawn swap of the verifier path is still open, as vr-49 reports. It needs root to exploit here and was not probed.
