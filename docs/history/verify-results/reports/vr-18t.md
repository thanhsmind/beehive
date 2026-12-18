# vr-18t — independent check of vr-17 and vr-18a-c (critical pattern guards)

Read when: you need to know whether the critical pattern review (vr-17, vr-18a, vr-18b, vr-18c) meets D8 and decisions 6f66a551 and d0bbb5bf, and what an outside run of its verify shows.

Tested revision: HEAD eacad1326 on wt/verify-results. Tester: vrw-vr-18t, with no context shared with the reviewers. Date 2026-12-18. PRD BEE-03.

## Result

**Red.** The cell verify fails on a git-archive export of HEAD. It passes in a git checkout of the same commit. As the cell asks, I recorded the red as a finding and stopped. I changed no test, no pattern and no product code.

## Commands

| # | Where | Command | Exit | Result |
|---|---|---|---|---|
| 1 | `git archive HEAD \| tar -x` into a fresh dir under `/mnt/data` (not a git repo; `git rev-parse` says `not a git repository`), private `CARGO_TARGET_DIR` | `cargo test --release ... -p bee --test critical_signatures` (the cell verify) | 101 | `13 passed; 1 failed`. `doctrine_patterns_quote_a_tracked_file_near_the_given_line` panics at `critical_signatures.rs:394`: all 5 doctrine patterns get "doctrine_ref path … is not a tracked file" |
| 2 | same export | `cargo test --release --no-fail-fast ... -p bee --test critical_regressions --test critical_regressions_2 --test critical_regressions_3` | 0 | 2 + 2 + 1 passed, 0 failed |
| 3 | the git worktree at HEAD (plus one untracked JSON file outside this scope), its own `packages/bee-rs/target` | the cell verify | 0 | `14 passed; 0 failed` |
| 4 | export | `python3 -I count.py`: parses each pattern's frontmatter, keeps `critical: true`, groups by `signature_kind` | 0 | table below |

One run is not counted. A rerun in the worktree that shared the export's `CARGO_TARGET_DIR` reused the export binary. That binary still has `CARGO_MANIFEST_DIR` set to the export path (I checked with `strings`), so it read the export again. Row 3 uses the worktree's own target dir.

## Count: critical patterns by signature_kind (row 4)

| Kind | Count |
|---|---|
| signature (7 with `signature_kind: signature`, plus 3 from vr-6 with no `signature_kind`, which the test treats as signature) | 10 |
| behavioral | 27 |
| doctrine | 5 |
| unguarded | 18 |
| **Total critical** | **60** |

This matches the totals the cells claimed: vr-18a 4/2/2/10, vr-18b 1/9/3/5, vr-18c 2/13/0/3, plus the 6 that vr-6 already guarded (3 signature, 3 behavioral). Each of the 18 unguarded patterns has its own `unguarded_reason` of at least 12 words in its frontmatter.

## Eight random guards

Draw: `random.Random(1218)`, stratified over the guarded kinds in sorted slug order: 3 signature, 3 behavioral, 2 doctrine.

| Pattern | Kind | Cited source, read by hand | Guards the lesson? |
|---|---|---|---|
| 20260830-existence-is-not-evidence | signature | `plan_claims.rs:146` prints `row {n} is still labeled \`guessed\` — the plan's shape rests on something nobody looked at`. The sample is verbatim. The YAML `''` unescapes to `'` | **yes, partly.** R139 refuses a plan whose load-bearing claim is a guess. The lesson's other proxies (schema read instead of data, help text instead of a probe) are not refused |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `obligation.rs:217` `{verb}: REGEN_OBLIGATION — cell "{id}" touches …`. The sample `REGEN_OBLIGATION — cell` is verbatim | **yes.** The pattern says `cells add` refuses a cell that touches a hashed root and lacks the regen. This is that refusal |
| 20260714-a-state-name-that-asserts-history-with-nothing | signature | `store.rs:230` refuses `set: phase "compounding"`: it is "produced only by RECORDING a real scribing run" | **yes, strongly.** The state cannot be asserted without the history behind it |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land | behavioral | `src/onboard/tests.rs:3144` plants a stale `.bee/bin/bee` and asserts that onboard plans `copy_binary` | **yes** |
| 20260713-a-guard-that-tests-one-state-is-a | behavioral | `tests/critical_regressions.rs:55` runs the write guard in both `idle` and `compounding-complete` and expects exit 2 with a reason. A sibling test checks that `swarming` is allowed | **yes.** It tests the set of states, not one state, with a negative control |
| 20260818-a-rule-checked-at-two-points-needs-one-shared | behavioral | `close.rs:5207` checks that the close UAT door reads `route.lane` over `mode` | **partly.** (a) The body is `if let Some(uat_door) = …`, so it passes vacuously when no `uat` door is built. (b) It checks only the close door. The second reader the pattern names (`uat_merge_precheck` in `worktree/phases.rs`) is not in this test, so the two points could drift apart and this test would stay green |
| 20260713-promote-an-order-to-the-always-loaded-layer | doctrine | `model_guard.rs:548`: the always-loaded dispatch-door line carries the `dispatch prepare` transport | **partly.** It fixes the one incident (the dispatch transport now rides in the preamble). It is not a rule that makes the next promoted order carry its transport too |
| 20260818-a-sweep-proven-by-a-matcher-inherits-the-matchers-blind-spots | doctrine | `skills/bee-principle-red-before-green/SKILL.md:25` "The observed red is the evidence that this test detects this bug" | **partly, by analogy.** Red-before-green covers "show the matcher catches the old text first". It does not cover the lesson's other half: in four rounds, every defect was found by reading, not by matching |

Every cited line exists, and every sample or quote is verbatim at its line. In 4 of 8 the guard is narrower than the lesson. That is not a defect under D8 as worded, but it means `signature_kind` measures whether a guard exists, not how much of the lesson it covers.

## Five unguarded patterns: a search for missed guards

Same seed. For each one I spent a bounded search (`rg` on `packages/bee-rs/crates/bee/{src,tests}` for the mechanism and for `fn` names) looking for a guard the reviewer missed.

| Pattern | Search | Missed guard? |
|---|---|---|
| 20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file | read the `git commit` arm, `write_guard/guards.rs:959-967` | **none.** It sets `broad_write` only for `--all` or `-a`. The pathspecs after `--` are never added as targets. The `checkout` and `restore` arms do add them, through `git_content_pathspecs` (`guards.rs:106`). The reason is accurate |
| 20260714-hardcoded-fixture-file-lists-rot-silently | `fn` names with fixture, list, derived or ground_truth | none found. The nearest is `instruction_laws.rs:349` (a self-exclusion list), which is not a fixture-against-directory check |
| 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists | same search | none found |
| 20260722-a-migration-is-not-done-until-its-instructions-are | `fn` names with routing_reference, old_path or names_the_new | none found. `herding/run.rs:14861 an_agent_with_no_paseo_block_takes_old_path` is unrelated |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | `fn` names with second_reader, attribution or plausib | none found. `decisions/verbs_write.rs:441 plan_reattribution` corrects a record's owner. It does not check a diagnosis |

These are bounded keyword hunts, not a full code audit. "None found" does not prove there is no guard.

## Findings

1. **The cell verify is red on a git-archive export (row 1).** `tracked_files()` (`critical_signatures.rs:357`) runs `git ls-files` and ignores its failure. Outside a git checkout, stdout is empty, so every doctrine path counts as "not a tracked file", even though all 5 files are in the export and are tracked at HEAD. The vr-18a-c actions say "Prove with the verify on a git-archive export of HEAD", and vr-18b reports both targets green that way. On a plain `git archive | tar -x` that claim does not reproduce. Either the reviewers ran inside a git repo, or the doctrine test landed after their proof run. The test should either fall back to a file-existence check or refuse with "not a git checkout", rather than reporting five false "not tracked" errors. A release tarball or any non-git CI step will hit the same red.
2. **`vr-6-review.md` is stale.** Its header still says `Totals: 3 signature, 3 behavioral, 54 unguarded (60 critical)`. The real count is 10/27/5/18. Some of its `unguarded` rows still carry the vr-6 template reason ("a design or process lesson with no text printed on recurrence…"), for example `20260729-a-gate-keyed-on-an-annotation…`. The frontmatter has specific reasons, but `critical_signatures` reads the unguarded list from this file. So the template text survives where the test looks, and `no_two_critical_patterns_share_reason_sample_or_quote` checks only the frontmatter.
3. **`uat_door_reads_route_lane_and_is_exempt_when_mode_disagrees_toward_standard` can pass vacuously.** See the table above. As a regression test it guards only half of "a rule checked at two points".
4. **The 3 vr-6 signatures have no `signature_kind`.** The test treats a missing kind as signature, but `signature_kind_is_one_of_the_four_kinds_and_matches_its_fields` lets them through without a kind. A reader who counts `signature_kind: signature` gets 7, not 10.

## Skipped

- The round proof (clippy with `-D warnings` and the full `--no-fail-fast` suite) was not run. The 30-minute round limit went to the export build and the guard reads. This cell adds only this Markdown report.
- Five minutes per unguarded pattern was cut to one bounded search each, to fit the round limit.
