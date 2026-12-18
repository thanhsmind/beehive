# vr-6t — independent check of vr-6 (critical pattern signatures and the release-on-red replay)

Cell under test: vr-6, commit dd44b0a82 (`git log --grep 'cell: vr-6'`). PRD BEE-03, decision D8.
Tester: vrw-vr-6t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD ba51000f2 on wt/verify-results, which contains dd44b0a82.

## Result

The cell verify is red, and the D8 acceptance is only partly met.

- The mechanical half holds. 60 critical patterns, 0 without `signature`, 0 without `signature_sample`. Every regex compiles and matches its own sample. No sample matches another pattern's signature. The release-on-red replay counts exactly one recurrence. `bee knowledge check` raises no finding about the two new keys.
- Finding 1 (red, the substance of D8): 59 of the 60 signatures are slug tokens, not regexes over error text. All 59 samples are one template, `pattern recurrence: <slug> observed in a capped cell deviation note`. None of the samples appears in its pattern body or in a real log. 5 of 5 random samples fail the "real text" check.
- Finding 2 (red verify, not caused by vr-6): `knowledge_ratchet` fails on a clean tree of HEAD with `dangling_source: 2 findings, baseline 0`. The same 2 findings exist at dd44b0a82^, so vr-6 did not add them.

Per the cell action, a red result is a finding: I recorded both and stopped. I changed no product code and added no test (see "Tests not added").

## Commands

| # | Command | Where | Exit | Tests |
|---|---|---|---|---|
| 1 | `python3 -I /tmp/vr6t_count.py` (parses the frontmatter of each `docs/knowledge/patterns/*.md`) | shared worktree | 0 | — |
| 2 | `rg -c '^  critical: true' docs/knowledge/patterns \| wc -l` | shared worktree | 0 | 60 files |
| 3 | cell verify, part 1: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test critical_signatures` | shared worktree, first try | 101 | did not compile: the shared `target/` held a build-script `OUT_DIR` that `include_str!`s files under `/tmp/vr12t-clean`, a deleted worktree (Finding 3) |
| 4 | cell verify, part 2: `... -p bee --test knowledge_ratchet` | shared worktree, first try | 101 | did not compile (same cause) |
| 5 | `touch packages/bee-rs/crates/bee/build.rs` (changes the mtime only, no content change), then row 3 | shared worktree | 0 | 5 passed, 0 failed |
| 6 | row 4 | shared worktree, with other workers' uncommitted edits | 101 | 1 passed, 1 failed: `knowledge_index_has_no_stale_generated_file` (stale `areas/workflow-state/index.md`; that area has another worker's uncommitted `verdict-protocol.md`) |
| 7 | row 3 with `CARGO_TARGET_DIR=/tmp/vr6t-target` | clean detached worktree of HEAD ba51000f2 | 0 | 5 passed, 0 failed |
| 8 | row 4 with `CARGO_TARGET_DIR=/tmp/vr6t-target` | clean detached worktree of HEAD ba51000f2 | 101 | 1 passed, 1 failed: `knowledge_check_findings_never_exceed_the_baseline` (`dangling_source: 2 findings, baseline 0`) |
| 9 | `bee knowledge check --json` (binary from row 7) | clean worktree of HEAD | 0 | 918 findings; 0 mention `signature` |
| 10 | same binary, `bee knowledge check --json` | clean worktree of dd44b0a82^ | 0 | 918 findings; the same per-code counts on the critical files; `dangling_source` 2 |

## Count: critical patterns with and without signature

I parsed each frontmatter block myself, matching `^  critical: true`, `^  signature: ` and `^  signature_sample: ` under the `bee:` block.

| Measure | Value |
|---|---|
| Pattern files with frontmatter | 185 (baseline 184 + the new release-on-red pattern) |
| Critical | 60 (baseline 59 + 1 new) |
| Critical with `signature` | 60 |
| Critical without `signature` | **0** |
| Critical with both keys | 60 |
| Signatures that are a bare slug (only `[A-Za-z0-9-]`) | 59 |
| Samples of the form `pattern recurrence: <slug> observed in a capped cell deviation note` | 59 |
| Samples found verbatim in their own pattern body | 0 of 60 |
| Signatures found verbatim in their own pattern body | 0 of 60 |
| Samples or signatures found in `.bee/logs/errors.jsonl`, `.bee/decisions.jsonl` or `.bee/capture-queue.jsonl` of the store | 0 |

## Five random patterns: is the sample real text?

`random.seed(61218)`, `random.sample` over the 60 criticals.

| Pattern | Signature | Sample | Real text from the body or a log? |
|---|---|---|---|
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused | `defaults-merged-into-read-erased-absent-versus-refused` | `pattern recurrence: defaults-merged-into-read-erased-absent-versus-refused observed in a capped cell deviation note` | no |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | `plausible-claim-accepted-without-second-reader` | `pattern recurrence: plausible-claim-accepted-without-second-reader observed in ...` | no |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land | `vendored-binary-second-place-feature-missed` | `pattern recurrence: vendored-binary-second-place-feature-missed observed in ...` | no |
| 20260710-never-release-another-agents-reservations-on-a-stall | `reservations-released-on-a-stall-signal-of-another-agent` | `pattern recurrence: reservations-released-on-a-stall-signal-of-another-agent observed in ...` | no |
| 20260724-worktree-inherits-stale-cells | `fresh-worktree-inherited-stale-claimed-cells` | `pattern recurrence: fresh-worktree-inherited-stale-claimed-cells observed in ...` | no |

The only non-template pair is the new release-on-red pattern. Its signature is a real regex (`(?i)release v?\d+\.\d+\.\d+ tagged while required (CI|checks?|workflows?) (failed|was red|red) on the release sha [0-9a-f]{9,40}`), and its sample describes the real v2.135.0 event (sha 0af4ed9fe). The sample is a constructed line, though: it is not verbatim in the body, and no ledger row holds it.

## Acceptance cases

| Case (vr-6 action, D8) | Test or command | Result |
|---|---|---|
| Every critical pattern has `signature` and `signature_sample` | `every_critical_pattern_has_a_signature_and_a_sample` + count rows 1-2 | pass (60/60) |
| Each regex compiles and its sample matches | `every_signature_compiles_and_matches_its_own_sample` | pass |
| No sample matches another pattern's signature; exceptions listed explicitly | `no_sample_matches_another_critical_patterns_signature` (`CROSS_MATCH_EXCEPTIONS` is empty) | pass, but vacuous for 59 patterns: unique slugs cannot cross-match |
| Ids and signatures are unique | `signature_ids_and_signatures_are_unique` | pass |
| Signature is a regex over error or log text the failure prints | count + five-sample table | **fail** for 59 of 60 (Finding 1) |
| Sample is one realistic line from the pattern body, CI logs or the error ledger | five-sample table + verbatim search | **fail** (0 of 60 verbatim; 59 templated) |
| The 7 existing signatures are kept, with a sample added | `git show dd44b0a82` (7 pattern files change by +1 line, only `signature_sample`) | pass |
| A matcher tags ledger rows with the critical pattern id | `errors::matching_pattern`, `report_errors::tag_critical_patterns`, `bee report errors --by pattern` | pass for release-on-red; the other 59 slugs match no text a failure prints |
| Replay: one release-on-red row + noise + a duplicate counts exactly one recurrence | `a_duplicated_release_on_red_row_counts_one_recurrence` | pass (group count 1, `(none)` 3, 2 groups) |
| A release-on-red critical pattern exists | `20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha.md` | pass |
| `bee knowledge check` accepts the two new keys without a warning | rows 9-10: 0 findings mention `signature`; the per-code counts are identical before and after vr-6 | pass (no test pins it; see Tests not added) |
| Cell verify green | rows 7-8 | **fail**: `knowledge_ratchet` is red on clean HEAD (Finding 2) |

## Findings

1. **The signatures do not describe error text (D8 substance).** The implementer kept the U8 slug style of the 7 older signatures and gave 52 more patterns the same style. It also wrote one sample template that only exists to satisfy the test. So `matching_pattern` can tag a real ledger row for exactly one pattern, release-on-red. For the other 59 it tags nothing, unless some writer prints the slug. The tests pass because the samples were written to fit the signatures. That proves only that the code agrees with itself. The fix belongs to a cell that owns `docs/knowledge/patterns`: write each signature against text the failure really prints, and quote the sample from the body or a log. A test that the sample appears verbatim in the body or in a named fixture log would pin that rule.
2. **`knowledge_ratchet` is red on a clean tree of HEAD.** `knowledge_check_findings_never_exceed_the_baseline` fails with `dangling_source: 2 findings, baseline 0`. The two sources name the gitignored `.bee/bin/bee`, one in `areas/doctrine-layer/agent-facing-state-query-cli-surface.md` and one in `patterns/20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert.md`. That is the D1 case ("the two sources that name `.bee/bin/bee` change to a tracked path"). It is identical at dd44b0a82^, so vr-6 did not add it. vr-6 did touch the 20260805 file (+1 line) and left that source as it was. This is the BEE-01/D1 owner's to close, not vr-6's.
3. **The shared `target/` was poisoned by a deleted worktree.** vr-12t built from `/tmp/vr12t-clean` into the shared `target/`. Its build-script `OUT_DIR` `include_str!`s absolute paths under that directory, and the build script's `rerun-if-changed` does not fire when the directory moves. So once `/tmp/vr12t-clean` was deleted, every build in the shared worktree failed (row 3). Touching `build.rs` forced a rerun. I built my clean check into a private `CARGO_TARGET_DIR` so the same trap would not repeat.
4. **The release-on-red regex will never count in `bee knowledge report`.** `knowledge/report.rs` `measure_recurrence` matches a signature as a LITERAL substring of decision and capture-queue text. A regex signature such as release-on-red's will never appear there literally, so that pattern reads 0 recurrences forever in `bee knowledge report`. The slug signatures stay consistent with that reader. That consistency is why they were kept, and it is the trade-off behind Finding 1. One owner should decide whether `signature` is a literal token or a regex, so the two readers stop disagreeing.
5. **The dedup key includes the timestamp.** The duplicate check in `tag_critical_patterns` keys on (ts, source, code, surface, detail). If the same event is logged twice at different timestamps, it counts twice. The replay test uses byte-identical rows, so it does not cover this. That is untested, and I have not shown it to be wrong.

## Tests not added

This round declared no files besides this report. Reserving `tests/critical_signatures.rs` needs a bee command that this round's brief forbids. So I added no test function. These tests are still missing, for the cell that fixes Finding 1:
- each `signature_sample` appears verbatim in its pattern body or in a named log fixture (red today for 59 patterns);
- `bee knowledge check --json` on the real bundle has no finding whose message names `signature` or `signature_sample`;
- the same event logged twice at different timestamps counts once, if that is the intended rule.

## Skipped

- The round proof (`cargo clippy -- -D warnings && cargo test --release --no-fail-fast` across the workspace) was not run. This commit changes one markdown file and no code, and the full suite does not fit the 30-minute round alongside a clean release build. Rows 7-8 are the narrowest proof for the vr-6 tests.
