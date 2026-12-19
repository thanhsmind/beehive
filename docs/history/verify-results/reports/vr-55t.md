# vr-55t — independent check of vr-55

Read when: you need to know whether the vr-55 fixes for the three clean-checkout CI reds on 4b81069c3 hold up to an independent re-run, and whether the BEE-03 counts after vr-55 are right.

Checked commit: `681ded1f9` (`git log --grep 'cell: vr-55$'`), at HEAD `681ded1f9`. The tester shares no context with the vr-55 implementer. The recount script lives outside the repo in `/var/tmp/vr55t-scripts/recount.py` and reads pattern frontmatter with its own parser, from `git show` at HEAD and at baseline `973ac3eff`.

## Verdict

Partly confirmed, with one red. In a clean detached git worktree of HEAD under /var/tmp, with stdin from `/dev/null` and a private `CARGO_TARGET_DIR`, `critical_signatures` and `verdict::authority` pass. The full `knowledge_ratchet` target fails there: `dangling_code_path: 348 findings, baseline 349`. The same target passes in a standalone `git clone` of the same commit. vr-55 removed no assertion without a stronger replacement, raised no baseline, changed no product code and no script. The 20260721 ID is open: the pattern no longer names a regression test, and its table row is `not_reproducible` with a reason. My recount gives 9 both, 1 signature only, 21 test only and 21 neither, out of 52. That matches `bee03-table.json` and the vr-41.md count line.

## Cases

Every cargo command ran with the prefix `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp CARGO_TARGET_DIR=/var/tmp/vr55t-target` and `</dev/null`.

| # | case | command | exit | result |
|---|---|---|---|---|
| 1 | find the vr-55 commit | `git log --grep 'cell: vr-55$' --format='%H %s'` | 0 | one commit, `681ded1f98ea1e80842086007b5c4af39cf379cf` |
| 2 | clean detached worktree | `git worktree add --detach /var/tmp/vr55t-wt HEAD` | 0 | HEAD `681ded1f9`, `git status --short` empty, no `target` directory |
| 3 | cell verify, part 1 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` in the worktree | 0 | 36 passed, 0 failed, 2 ignored. `a_no_test_release_stops_at_its_checklist_and_authorization_before_any_tag` passes with stdin not a TTY. |
| 4 | cell verify, part 2, and the full knowledge_ratchet target | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet` in the worktree | 101 | **red.** 1 passed, 1 failed. `knowledge_check_findings_never_exceed_the_baseline` panicked at `knowledge_ratchet.rs:73`: `dangling_code_path: 348 findings, baseline 349 — the ratchet only tightens`. `knowledge_index_has_no_stale_generated_file` passed. No `not_canonical` line was printed, so `not_canonical` is at or under 65 there. |
| 5 | cell verify, part 3 | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- verdict::authority` in the worktree | 0 | 6 passed, 0 failed |
| 6 | ratchet on a standalone clone, to tell the environment from the commit | `git clone -q --no-local <this checkout> /var/tmp/vr55t-clone`, `git checkout --detach 681ded1f9`, then the case 4 command | 0 | 2 passed, 0 failed |
| 7 | no assertion removed | `git show 681ded1f9 -- packages/ \| rg '^-[^-]'` | 0 | one removed line: the `product_source` non-empty assert in `the_bee03_table_has_one_object_per_audited_pattern_and_counts_done_only_with_both_and_both_replays`. It is replaced by a non-empty assert and a new assert that refuses a `tests.rs` or `/tests/` source. 1 assert line removed, 3 added. |
| 8 | no baseline raised | `git diff --quiet 4b81069c3 681ded1f9 -- packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json packages/bee-rs/crates/bee/tests/knowledge_ratchet.rs scripts` | 0 | unchanged. The fixture still reads `not_canonical` 65, `dangling_code_path` 349. |
| 9 | no product rule weakened | `git show 681ded1f9 -- packages/bee-rs/crates/bee/src \| rg '^@@'` and `rg -n '^mod tests' .../verdict/authority.rs` | 0 | one hunk, at `authority.rs:333`, inside `mod tests` (opened at `:161`). It only adds an exec probe to the `fake_verifier_dir` helper. No product line and no script changed. |
| 10 | the gh stub stays inside the test | `rg -n 'gh auth\|gh ' scripts/release.sh` | 0 | `release.sh:104` runs `gh auth status`. The next `gh` call is at `:377`, after `authorize_release` at `:331`, where every path of the gate script stops. So the stub at `critical_signatures.rs:1133` only replaces a logged-in developer machine and lets no path go further than before. |
| 11 | 20260721 reaches its signature line, or is open | `rg -n -F 'never take back' scripts/release.sh`, `rg -c -F 'never take back' scripts/tests/release-confirm-gate.sh`, recount script | 0, 1, 0 | open. The signature is printed only at `release.sh:297` and `:351`. The gate script has 0 hits. The pattern frontmatter has no `regression_test`. The table row is `not_reproducible` with a reason, and `vr-41.md:28` reads `signature only` with the same reason. No pattern in `docs/knowledge` names the release gate test any more. |
| 12 | recount the denominator | `python3 -I /var/tmp/vr55t-scripts/recount.py /var/tmp/vr55t-wt` | 0 | 60 critical patterns at HEAD. vr-30.md lists 52 audited stems, 52 unique, all 52 still critical. At `973ac3eff`, exactly 52 critical patterns had no signature, and that set equals the vr-30 list. The denominator is 52. |
| 13 | recount pair status from frontmatter | same script | 0 | both 9, signature only 1 (20260721), test only 21, neither 21 |
| 14 | table against the recount | same script | 0 | 52 rows, 52 unique stems, the same set as vr-30. Status: done 9, not_reproducible 27, needs_owner_decision 16. A row is done exactly when its pattern holds both (0 mismatches). Signature and test of each done row equal the frontmatter (0 mismatches, after my parser unescaped YAML `\\`). |
| 15 | replays of the 9 done rows | same script: each signature against its own sample, then against the other 59 critical samples | 0 | positive 9 of 9, negative hits 0 for each |
| 16 | vr-54t finding 2 | same script | 0 | 20260825 `product_source` is now `verbs/cells/sync_door.rs:112`. No done row names a test file. |
| 17 | vr-41.md count line | `rg -n 'of 52' docs/history/verify-results/reports/vr-41.md` | 0 | `Both signature and regression test: 9 of 52. Signature only: 1. Test only: 21. Neither: 21.` matches case 13 |
| 18 | remove the temporary worktree and clone | `git worktree remove --force /var/tmp/vr55t-wt`, `rm -rf /var/tmp/vr55t-clone` | 0, 0 | both gone; `git worktree list` has no vr55t row |
| 19 | cell verify in this tester's own checkout (`beehive--wt--verify-results`, also a git worktree, under `/mnt/data`) at `519db53e8` | the three cell verify commands, `CARGO_TARGET_DIR=/var/tmp/vr55t-target2` | 0, 0, 0 | 36 passed, 0 failed, 2 ignored; 2 passed, 0 failed; 6 passed, 0 failed |

## Findings

1. **The knowledge ratchet is red in a detached git worktree, at the same commit where it is green in a clone.** Stopped line: `knowledge_ratchet.rs:73`, `dangling_code_path: 348 findings, baseline 349`. The ratchet asserts that each count equals its baseline, so one finding fewer is as red as one more. vr-55.md and the new pitfall in `docs/knowledge/areas/okf-profile/conformance-check.md` already record that a worktree gives 348 and a clone or CI gives 349. vr-55 moved its proof to a clone and did not claim a worktree green. CI runs a clone, so this red does not block CI. The ratchet passed in this tester's own feature worktree under `/mnt/data` (case 19), so being a worktree is not enough to turn it red; the /var/tmp detached worktree is. I did not find which concept body names the one path that resolves differently, nor which property of the /var/tmp worktree changes it. Severity: consider. Not fixed, by the cell's rule.
2. **Red 1's cause is still inferred.** The ETXTBSY probe is sound for the mechanism it names. The write fd is closed before the first probe, so after one successful exec no later fork can hold it. But vr-55 did not observe ETXTBSY on the runner, and this check ran on one local host. Only a CI run on the final SHA shows whether red 1 is gone. Severity: consider.

## Not proven

- The brief's full proof (`cargo clippy ... -- -D warnings && cargo test --release --no-fail-fast ...`) was not run. The cell's `verify_owner` says the full suite runs once per feature, before merge, and vr-54t case 19 records that the worker guard refuses it inside a cell.
- No CI rerun, by scope. Red 1 and red 2 are proven only on this host, without a TTY.
- I did not run `bee knowledge check` directly, because the brief allows no bee command but `bee herding notify`. The counts come from the ratchet test's own output.
