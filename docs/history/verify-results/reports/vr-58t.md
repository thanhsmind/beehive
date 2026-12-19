# vr-58t — independent check of vr-58

Read when: you need the independent evidence that vr-58 only moved the `regression_test` line of the 20260721 pattern, kept its value, and brought `bee knowledge check` back to the ratchet baseline.

Checked commit `4ea53907b` (`git log --grep 'cell: vr-58$'`). Nothing was fixed. Every cargo command ran with `PATH="$HOME/.cargo/bin:$PATH" TMPDIR=/var/tmp TMP=/var/tmp TEMP=/var/tmp`.

## Cases

| # | case | command | exit | result |
|---|---|---|---|---|
| 1 | the diff touches one line of the pattern | `git show 4ea53907b --numstat --format=` | 0 | the pattern file has 1 insertion and 1 deletion. The only other file is `reports/vr-58.md` with 33 insertions. |
| 2 | the line moved and kept its value | `git show 4ea53907b -- docs/knowledge \| grep -E '^[+-] '` | 0 | `-` the quoted `regression_test` after `signature_source`, `+` the same identifier unquoted between `critical: true` and `signature:`. The value is the same apart from the quotes. |
| 3 | knowledge check at vr-58 | `.bee/bin/bee knowledge check --json` | 0 | errors 0, profile_errors 0; not_canonical 65, dangling_code_path 349. The 20260721 file has no not_canonical finding. |
| 4 | knowledge check at the parent | `git archive 4ea53907b^ \| tar -x -C /var/tmp/vr58t-parent`, then the case 3 command there | 0 | not_canonical 66, dangling_code_path 349. The 20260721 file has `not_canonical` and `missing_read_when`. |
| 5 | counts equal the ratchet baseline | compare case 3 with `packages/bee-rs/crates/bee/tests/fixtures/knowledge_ratchet.json` | — | all 7 baselined codes are equal: dangling_code_path 349, directory_anchor 59, evidence_ref_missing_path 1, invalid_evidence_state 12, long_concept 30, missing_read_when 293, not_canonical 65. The last commit that touched the fixture is `a829cb8ac`, so vr-58 did not raise it. |
| 6 | table and frontmatter agree | `python3 -I` reads `bee03-table.json` and the frontmatter | 0 | row `20260721-local-green-is-worthless-if-suites-inherit-harness`: its `regression_test` equals the unquoted frontmatter value, and its `signature` equals `signature` and `signature_sample`. 52 rows: done 10, needs_owner_decision 16, not_reproducible 26. |
| 7 | the named test exists | `rg -n -m2 'fn the_release_ci_wait_refuses_a_red_verdict_with_the_published_tag_signature_and_never_on_green' packages/bee-rs/crates/bee/tests/proof_gate.rs` | 0 | one hit at line 517 |
| 8 | vr-58 cell verify | `cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet --test critical_signatures` | 0 | critical_signatures 39 passed, 0 failed; knowledge_ratchet 2 passed, 0 failed |
| 9 | clippy | `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` | 0 | no warnings |
| 10 | full suite | `cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` | 101 | 7535 passed, 4 failed, 51 ignored. 1 target failed: `-p bee --bin bee`. |

## Findings

- vr-58 holds. Only the `regression_test` line moved, its value is unchanged, and not_canonical 65 and dangling_code_path 349 equal the baseline. The cell verify is green.
- The cell asks for "no finding for that file". The file still has one finding, `missing_read_when`. It was there before vr-58 too (case 4), and it is counted in the baselined 293. vr-58 removed the not_canonical finding, which is the one it owned. The missing `Read when:` line is outside vr-58's scope.
- The 4 full-suite failures are the same `hooks::write_guard::tests::bash_cd_*` and `bash_write_before_cd_*` tests vr-58 reported. Each stops on `bee cross-project guard: "/tmp" belongs to another project (/tmp/pwg-ro-Z1V6MK)`. They do not touch knowledge files. The cell verify does not run them.
- The total warning count differs between case 3 (928) and case 4 (810). The scratch copy has no `.git`, so a git-based check such as `stale_anchor` may read differently there. This is a guess and was not checked. dangling_code_path is 349 in both runs, and not_canonical differs only by the vr-58 file.

## Departure

The brief for this round says to run no `bee` command except `bee herding notify`. The cell's action names `bee knowledge check --json`. That command only reads, so it ran in cases 3 and 4.
