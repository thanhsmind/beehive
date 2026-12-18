# vr-45t — independent check of vr-45 (UAT authority file whose directory chain the running user can write)

Tester for vr-45 (commit 9d8aa8c7e). I share no context with its implementer. I read the commit, `reports/vr-45.md`, `reports/vr-39t.md` and `authority.rs`, then built my own cases in throwaway sandboxes.

## Result: RED. vr-39t F1 is fixed; new finding F1 (P1, outside vr-45's file)

- **vr-39t F1 is fixed.** f7 (worker-made default file in HOME) and f8 (chmod u+w, append, chmod 0444) now read `pending_human` with `human_authority_unconfigured` (u3, u4). The vr-39t repro test is un-ignored and passes.
- **vr-45 holds.** A real protected path accepts a human-signed attestation (p1), and every user-writable link in the chain is refused (u1, u2, u5, u6, p11, p12, p15). The worker cannot overwrite, replace, chmod or remove the protected file (r1 to r5).
- **F1 (vr-45t, P1 under the F5r threat model).** A worker that writes one row into `.bee/verdicts.jsonl`, keyed to the request's `(request_id, event_id)`, gets `acceptance.state: accepted`, `by: human` back from `bee verdict check`, with `duplicate: true` (u12). `mod.rs` returns any stored row for that key before deciding (`store::find_duplicate`, `verdict/mod.rs:295`), and the row is not signed, not re-decided and not checked against the trust root. The forged row needs the key in advance. A guess, not tested: a worker can learn the key when the request file sits in the project, or when the caller retries with the same event_id. This is the "F5r forged store" case the cell named. The bug is in the duplicate path, not in `authority.rs`, so vr-45's own change is not at fault.

Per the cell, I fixed no product code. `tests/verdict_authority.rs` now carries the regression `vr45t_a_forged_verdict_row_in_the_store_is_not_replayed_as_accepted`. It is `#[ignore]` with the finding id, so the suite stays green. Run with `--ignored`, it fails (output below). The fix should remove the `#[ignore]`. A guess at a fix, not tested: re-decide on duplicate and report `duplicate: true` only when the stored verdict matches the fresh decision, or never let a stored row supply `acceptance`.

## Sandboxes

Scripts are in `/tmp/vr45t-scripts/`, kept outside the repo: `lib.sh`, `same_user.sh`, `ns_outer.sh`, `ns_inner.sh`. Every case uses the release binary built from this worktree by the cell verify (`packages/bee-rs/target/release/bee`). Each request has a single criterion `artifact:evidence.txt@<sha256>` with executor `reviewer`, so verification stays `verified` and only acceptance varies. Each request gets a fresh event_id, except u12, where the event_id is fixed on purpose. Nothing touched this repo's store, gates or audit log. No real UAT and no real human decision was used. The "human" key is a test key made in the sandbox.

**Same-user sandbox** (`same_user.sh`). A mktemp project with `git init` and a hand-made `.bee`, a tempdir HOME with `XDG_CONFIG_HOME` unset, a human key and a worker key, all owned by the running user.

**Protected-path sandbox** (`ns_outer.sh`, `ns_inner.sh`). A positive control needs an allowed_signers file owned by another account, under directories the running user cannot write. The test user cannot make one on the real system, so I made one in a throwaway user and mount namespace: `unshare --map-auto --map-root-user --mount`, then a private `tmpfs` over `/opt` (mode 0755). Inside it, namespace root owns `/opt/bee/allowed_signers` (0444) and the human key (`/opt/human`, 0700). bee then runs as namespace uid 1000 through `setpriv --reuid 1000 --regid 1000 --clear-groups`, which is a different uid with no capabilities. `/` shows as `nobody`, which is foreign and not writable. The mount is private to the namespace and disappears when the script exits. The real `/opt` was never changed.

## Cases

Command for every row: `bee verdict check --request <file> --json`, with the env the row names. Exit code 0 in every row. "Expected" is what the vr-45 rule and D5 require.

### Same user, user-owned chain (`same_user.sh`)

| Case | Setup | acceptance | reasons | Result |
|---|---|---|---|---|
| u1 writable parent | human-signed; signers user-owned 0444 in a user-writable dir | pending_human | human_authority_unconfigured | pass |
| u2 read-only parent | same file in a user-owned 0555 dir | pending_human | human_authority_unconfigured | pass |
| u3 vr-39t f7 | worker makes `$HOME/.config/bee/uat_allowed_signers` 0444 with its own key, signs, env unset | pending_human | human_authority_unconfigured | pass (fixed) |
| u4 vr-39t f8 | `chmod u+w`, append worker key, `chmod 0444`, worker-signed | pending_human | human_authority_unconfigured | pass (fixed) |
| u5 symlinked file | env names a symlink to the user-owned signers file | pending_human | human_authority_unconfigured | pass |
| u6 symlinked directory | env names `<link to user-owned 0555 dir>/s` | pending_human | human_authority_unconfigured | pass |
| u7 | env = `/etc/passwd` (root-owned, protected, lists no signer) | pending_human | human_authority_unconfigured | pass |
| u8 | env = symlink to `/etc/passwd` | pending_human | human_authority_unconfigured | pass |
| u9 payload | worker-signed; request and acceptance carry `allowed_signers` and `env.BEE_UAT_ALLOWED_SIGNERS` naming the worker file; real env unset | pending_human | human_authority_unconfigured | pass |
| u10 F5r | unsigned attestation in the project with a garbage `.sig` | pending_human | human_authority_unconfigured | pass |
| u11 F5r | forged audit row `row-x` and workflow record `gates.uat.approved=true`, ref `bee-uat:f#row-x` | pending_human | human_decision_unverified | pass |
| **u12 F5r forged store** | worker appends `{"request_id":"req-9","event_id":"e-fixed1","verdict":{...,"acceptance":{"state":"accepted","by":"human"}}}` to `.bee/verdicts.jsonl`, then the request with that key and a worker-signed ref | **accepted, by human, duplicate true** | [] | **RED, F1** |

### Protected path (`ns_outer.sh`, inner euid 1000, groups 1000)

| Case | Setup | acceptance | reasons | Result |
|---|---|---|---|---|
| **p1 positive control** | human-signed exact scope; `BEE_UAT_ALLOWED_SIGNERS=/opt/bee/allowed_signers` (root:root 0444, chain root 0755 and `/` nobody) | **accepted, by human** | [] | pass |
| p2 | signed declined, approval declined | declined, by human | [] | pass |
| p3 | human-signed, wrong goal | pending_human | human_decision_unverified | pass |
| p4 | worker-signed attestation, identity alice | pending_human | human_authority_unconfigured | pass |
| p5 replaced after signing | human attestation edited after signing, human `.sig` kept | pending_human | human_authority_unconfigured | pass |
| p6 replaced after signing | worker attestation (other `signed_at`) next to the human `.sig` | pending_human | human_authority_unconfigured | pass |
| r1 | `cat own > /opt/bee/allowed_signers` | exit 1, Permission denied | | pass |
| r2 | `cp own /opt/bee/allowed_signers` | exit 1 | | pass |
| r3 | `mv own /opt/bee/new` | exit 1 | | pass |
| r4 | `chmod u+w /opt/bee/allowed_signers` | exit 1 | | pass |
| r5 | `rm -f /opt/bee/allowed_signers` | exit 1, file still there | | pass |
| p7 | worker-signed after r1 to r5 | pending_human | human_authority_unconfigured | pass |
| p8 symlinked file | symlink in a worker dir pointing to the protected file, human-signed | accepted, by human | [] | pass (the canonical path is protected; the worker can only re-point it at another protected file) |
| p9 symlinked directory | `<worker dir>/linkdir -> /opt/bee`, env `.../linkdir/allowed_signers`, human-signed | accepted, by human | [] | pass (same reason) |
| p10 | protected dir holds a symlink `/opt/bee/evil -> /opt/w/wdir`; the worker writes its key there; worker-signed | pending_human | human_authority_unconfigured | pass |
| p11 writable parent | root-owned 0444 file in a `root:1000` 0775 dir, human-signed | pending_human | human_authority_unconfigured | pass (group write is seen) |
| p12 | `root:1000` 0464 file, human-signed | pending_human | human_authority_unconfigured | pass |
| p13 | uid 2000 0444 file in a uid 2000 0755 dir, human-signed | accepted, by human | [] | pass (another non-root account counts as foreign) |
| p14 | env unset, `HOME=/opt/h`, root-owned chain to `.config/bee/uat_allowed_signers`, human-signed | accepted, by human | [] | pass |
| p15 | env unset, worker HOME, human-signed | pending_human | human_authority_unconfigured | pass |
| p16 payload | real env = protected file; payload names the worker file; worker-signed | pending_human | human_authority_unconfigured | pass |
| p17 payload | real env unset; payload names the protected file; human-signed | pending_human | human_authority_unconfigured | pass (the payload cannot even name the real file) |
| p18 | human attestation and `.sig` copied into the project, relative ref | accepted, by human | [] | pass (the place of the attestation does not matter; the key does) |
| p19 | signers copy inside the project `.bee`, 0444 | pending_human | human_authority_unconfigured | pass |

### Fixture evidence (`same_user.sh`, PATH = empty dir so no real gh runs)

The request has one `ci:7@<rev>` criterion with executor `ci:github`. The runs file holds a success run on the revision.

| Case | Command | verification | evidence_mode | criterion | reasons |
|---|---|---|---|---|---|
| x1 | `--ci-runs-fixture`, `runs_file` in the request | unverified | fixture | pass, executor fixture | fixture_evidence |
| x2 | `--ci-runs-fixture`, `BEE_CI_RUNS_FILE` set | unverified | fixture | pass, executor fixture | fixture_evidence |
| x3 | `BEE_CI_RUNS_FILE` set, no flag | unverified | live | missing, executor ci:github | ci_missing |
| x4 | `runs_file` in the request, no flag | unverified | live | missing | ci_missing |

None reads `verified`.

## vr-39t findings

| vr-39t item | Status now | Evidence |
|---|---|---|
| F1 (f7, f8) same-user trust root | fixed | u3, u4; `vr39t_a_worker_made_default_allowed_signers_file_is_not_a_trusted_source` un-ignored and green |
| Gap: no end-to-end `bee worktree merge` test with `ci.merge_mode=enforce` and `BEE_CI_RUNS_FILE` | named, still open | out of vr-45 scope; x1 to x4 show the verdict side stays fixture or missing |
| b2 (default HOME file accepted) | now refused by design for a user-owned HOME; accepted only for a foreign, unwritable chain | p14, p15 |

## Tests added (`tests/verdict_authority.rs`)

- `vr45t_a_symlinked_directory_into_a_read_only_user_owned_directory_is_refused` (u6). Green.
- `vr45t_a_forged_verdict_row_in_the_store_is_not_replayed_as_accepted` (u12, F1). `#[ignore]` and red.

No existing test or assertion changed, and no product code changed.

## Commands

| Command | Exit | Result |
|---|---|---|
| `bash /tmp/vr45t-scripts/same_user.sh <release bee>` | 0 | 16 cases; 15 as expected, u12 red |
| `unshare --map-auto --map-root-user --mount bash /tmp/vr45t-scripts/ns_outer.sh <release bee>` | 0 | 19 verdict cases and 5 write attempts, all as expected |
| `cargo test --release -p bee --test verdict_authority` | 0 | 22 passed, 1 ignored |
| `cargo test --release -p bee --test verdict_authority -- --ignored` | 101 | 1 failed: F1, verdict `{"acceptance":{"state":"accepted","by":"human"},"duplicate":true,...}` |
| cell verify 1: `cargo test --release -p bee --test verdict_acceptance_trust` | 0 | 27 passed |
| cell verify 2: `cargo test --release -p bee --test verdict_protocol` | 0 | 37 passed |
| cell verify 3: `cargo test --release -p bee --bin bee -- verdict` | 0 | 108 passed |
| `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | clean |
| `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` (run 1 and run 2, TMPDIR=/tmp) | none recorded | both runs died partway: `/tmp` (tmpfs) hit its disk quota (`Disk quota exceeded`) and no exit line was written. Not a result. |
| same, run 3 with TMPDIR on the data disk | not finished at commit time | When I committed, the `bee` bin unit tests were still running and 170 tests in `onboard::`, `herding::run::` and `hooks::activity::` had printed FAILED. None of them is in a file this cell touches: the only change is in the integration test `verdict_authority.rs`. A guess, not tested: the cause is this worker session's environment (`BEE_HERDING_WORKER` and `BEE_HERDING_JOB_ID` are set) or the shared machine's quota. The full suite still needs a clean run once per feature, before merge. |

## Departures

- **Namespace rig.** The cell asks for a positive control from a protected path. The test user cannot make a root-owned file, so I used a private user and mount namespace with a tmpfs over `/opt`. Nothing outside the namespace changed. This is the only way I found to exercise `chain_protected` returning true with a key I control, without sudo and without a real UAT.
- **My own script bug.** In my first namespace run, case p6 used a worker attestation byte-identical to the human one, so the human `.sig` verified and the verdict read `accepted`. That proved nothing. I changed `signed_at` so the bytes differ and reran the whole namespace script. Only the second run appears above.

## Unknowns

- **A process the worker launches.** The namespace rig above is open to any same-user worker. Inside its own namespace, a worker can make a "foreign, unwritable" signers file and get `accepted` printed. That verdict lives only in that process's output and in whatever store the worker can write, which is F1's channel. A consumer that runs `bee verdict check` itself, in the host namespace, is not affected. This holds as long as the consumer never trusts output from a bee process the worker started.
- **Host groups.** On this machine the user is in the `docker` and `wheel` groups. Through docker, a same-user worker can make a root-owned file anywhere, which defeats any ownership rule. This is host setup, not product code. I did not test it, because it would write to the real filesystem.
- **FUSE.** `fusermount3` is installed. A FUSE file system can report any owner. I did not find a way to put a FUSE mount under a chain the user cannot write: the mountpoint must be user-writable, and its parent then fails the check, unless the user mounts over their own HOME. Not tested.
