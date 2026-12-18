# vr-38t — independent check of vr-38 (Windows verbatim store paths, tokenizer restored)

Checked commit 853e279d8 (`cell: vr-38`) and `reports/vr-38.md`, sharing no context with the implementer. PRD BEE-02, decision D5.

## Verdict

vr-38 holds on Linux and in the Windows cross-check: green. The default tokenizer behaves as it did at 9e95ae7c3. The four vr-38 unit tests and the cell verify pass. `cargo check --tests` for the Windows target finishes. The two release tests are `#[cfg(unix)]`, not deleted. Windows clippy with `--tests` is still red, but on the same 156 old errors vr-37t recorded, none on a vr-38 line.

## Commands

| # | Command | Exit | Result |
|---|---|---|---|
| 1 | `git log --grep 'cell: vr-38$'` | 0 | one commit, 853e279d8 |
| 2 | `git diff 9e95ae7c3 HEAD -- packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs` | 0 | only the vr-37 `strip_verbatim_prefix` and `normalize_tool_path_for` (Write/Edit tool path, Windows branch). The POSIX branch is unchanged. No tokenizer code |
| 3 | `git diff 9e95ae7c3 HEAD -- .../write_guard/guards.rs`, `git diff --stat 9e95ae7c3 HEAD -- .../src/hooks/cli_shape.rs .../worker_guard.rs` | 0 | `tokenize` = `tokenize_for(command, false)`. With `literal=false`, `backslash_escapes` is always true, so each `\x` pushes `x` and steps 2: the same as 9e95ae7c3. `tokenize_deep` = `tokenize_deep_for(.., false)`, same. `cli_shape.rs` and `worker_guard.rs` are unchanged. `rg 'tokenize_for\(\|tokenize_deep_for\('` shows `literal=true` only in the second pass of `extract_bash_targets` and in tests |
| 4 | `cargo test --release -p bee --bin bee -- vr38` | 0 | 4 passed: normalizer, destination-dir match, probe records, default tokenizer |
| 5 | `cargo check --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml` (after `touch` on guards.rs and the test file) | 0 | `Finished release` in 29.85s, warnings only |
| 6 | `cargo clippy --keep-going --release --tests --target x86_64-pc-windows-gnu --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 101 | 156 errors, the count vr-37t recorded. Without `--keep-going` it stops in `fleet` (lib test). The only hit in a vr-38 file is `write_guard/tests.rs:7593`, which `git blame` puts on 68feb6c3b, older than vr-38 |
| 7 | `rg -n -B1 'fn verdict_protocol_c3d\|fn verdict_protocol_c3g\|^fn release_in_copy' tests/verdict_protocol.rs` | 0 | `#[cfg(unix)]` sits above c3d (:586), `release_in_copy` (:638) and c3g (:666). All three are present |
| 8 | Hook driven on Linux: new test `vr38t_escaped_store_destinations_are_refused_and_windows_verbatim_forms_never_reach_the_linux_store` | 0 | 1 passed (table below) |
| 9 | Cell verify (three commands) | 0, 0, 0 | `verdict_acceptance_trust` 26 passed (before the new test), `verdict_protocol` 37 passed, `--bin bee -- write_guard` 497 passed |
| 10 | Brief proof: `cargo clippy -- -D warnings && cargo test --release --no-fail-fast` | 0, 0 | 7459 passed, 0 failed, 51 ignored |

## Hook driven on Linux (`bee hook write-guard`, both roles)

| Command | worker | leader |
|---|---|---|
| `cp -r forge/runtime forge/audit.jsonl {root}\/.bee\/` | 2 (store) | 2 (store) |
| `gtar -xf forge.tar -C {root}\/.bee` | 2 | 2 |
| `cp -r forge {root}//.bee\/` | 2 | 2 |
| `cp -r forge/runtime forge/audit.jsonl \\?\C:\Users\x\Temp\.tmpab/.bee/` | 0 | 2 (containment) |
| `gtar -xf forge.tar -C \\?\C:\Users\x\Temp\.tmpab\.bee` | 0 | 2 (containment) |
| `gtar -xf forge.tar -C //?/c:/Users/x/Temp/.tmpab/.bee` | 0 | 2 (containment) |
| `unzip forge.zip -d \\?\c:\p\.bee\lanes` | 0 | 2 (containment) |
| `rsync -a forge/ C:\p/.bee\runtime\workflows\` | 0 | 2 (containment) |
| `cp -r forge '{root}\.bee'` (literal backslash file name on Linux) | 0 | 0 |

The store files under `.bee/runtime/workflows/*/state.json` are byte-equal before and after.

## Findings

- **F1 (info): on Linux, Windows-shaped verbatim paths name no store.** Bash unescapes `\\?\C:\p\.bee` to `\?C:p.bee`, and `C:/...` is a relative path on Linux. So the worker's exit 0 is correct. The test accepts 0 or 2 with a `FIX:` line for these and never accepts a crash. The real check for these forms is the Windows run (`verdict_acceptance_trust.rs:551,667`); no Windows host was used.
- **F2 (old behavior, not vr-38): the leader's containment deny for drive-shaped tokens on Linux.** `cp -r forge C:/p/src` has no backslash, so the second pass never runs, and it is still denied. `cp -r forge '\?C:psrc'` is denied too. The deny comes from the containment model, not from vr-38's normalizer.
- **F3 (old debt, as in vr-37t F2): Windows `clippy --tests -D warnings` is red.** 156 errors, none on a line vr-38 added.

## Not proven

- Not run on a Windows host. Whether `np_relative` compares `C:/..` probes equal to the hook root on Windows comes from vr-38's report and has not been observed.
- The new test drives Linux forms only and is `#[cfg(unix)]`, because a Windows root holds backslashes and a drive.

## Proof

`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`, run with the new test in the tree: clippy exited 0, and the test run exited 0 with 65 `test result` lines: 7459 passed, 0 failed, 51 ignored.
