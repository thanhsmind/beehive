# vr-8t — independent check of vr-8 (knowledge confidence and expiry)

Cell under test: vr-8, commit 39be38a9a (`git log --grep 'cell: vr-8'`). PRD BEE-06, decision D10.
Tester: vrw-vr-8t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD 772ff83cf on wt/verify-results, which contains 39be38a9a.

## Result

Green. Every D10 acceptance case holds when I drive the built binary in a sandbox, and the cell verify passes on a clean tree of HEAD. I added 3 tests for cases the implementer's tests did not cover. All 3 pass. I changed no product code.

## Acceptance cases

The sandbox is a fresh git repo at `/tmp/vr8t-sandbox/repo`. It holds two critical `bee.pattern` concepts with `confidence: high`, `scope`, `verified_at: 2020-01-01` and the `signature` keys. `patterns/live.md` has `expires_at: 2999-01-01`. `patterns/stale.md` has `expires_at: 2020-01-01`. `index.md` lists both under `## Critical patterns`. A `bee.work-item` `w1` feeds `knowledge context`. The binary is `packages/bee-rs/target/release/bee`, built from HEAD with `cargo build --release -p bee --bin bee` (exit 0). I unset `BEE_HERDING_WORKER` for each call.

| # | Case (D10 / vr-8 action) | Command | Exit | Result |
|---|---|---|---|---|
| 1 | The four keys are accepted when well-formed | `bee knowledge check --json` | 0 | 0 `malformed_*` findings |
| 2 | Their shape is validated | `bee knowledge check --json`, with an extra `patterns/bad.md` (`confidence: certain`, `scope: ""`, `verified_at: yesterday`, `expires_at: 2026-13-40`) | 1 | `malformed_confidence` ×1, `malformed_date` ×2, `malformed_scope` ×1, each message names the key |
| 3 | Default search hides the expired pattern | `bee knowledge search --text gadget` | 0 | only `live.md` |
| 4 | `--include-expired` shows it, marked | `bee knowledge search --text gadget --include-expired [--json]` | 0 | `stale.md — … — [pattern, expired]`; JSON row `"expired": true`, the live row has no key |
| 5 | Default list hides it | `bee knowledge list` | 0 | `1 concept(s).`, live only |
| 6 | `--include-expired` list marks it | `bee knowledge list --include-expired [--json]` | 0 | `patterns/stale.md · … · expired`; JSON `"expired": true` on stale only |
| 7 | Default context drops it | `bee knowledge context --work w1 --budget 20000` | 0 | live only, `0 excluded of 1 critical pattern(s)` |
| 8 | `--include-expired` context marks it | same, plus `--include-expired` | 0 | `stale.md … critical pattern (relevance 0.241746, rank 2 of 2, floor, expired)` |
| 9 | The preamble critical digest leaves it out | `echo '{"session_id":"vr8t-s1",…,"source":"startup"}' \| bee hook session-init` | 0 | `- 1 critical pattern(s) in the bundle — recency fallback …` then `[Live gadget]` only |
| 10 | Confirm sets verified_at to today and moves expires_at by 180 days | `bee knowledge confirm --id stale` | 0 | `verified_at: 2026-12-18`, `expires_at: 2027-06-16` (= today + 180), `verified_commit` set |
| 11 | Confirm restores it everywhere | search, list, context, session-init again, all without the flag | 0 each | `stale.md` present in each, no `expired` mark; digest `2 critical pattern(s)` |
| 12 | `knowledge.expiry_days` sets the window | `.bee/config.json` `{"knowledge":{"expiry_days":30}}`, then confirm | 0 | `expires_at: 2027-01-17` (= today + 30) |
| 13 | A non-positive window falls back to 180 days | `expiry_days: 0`, then confirm | 0 | `expires_at: 2027-06-16` |

## Cell verify

| # | Command | Where | Exit | Tests |
|---|---|---|---|---|
| V1 | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee knowledge` | shared worktree | 101 | did not compile: `E0063 missing field id in report_errors::Row` at `eval_group.rs:532` and `eval_l0.rs:303`, caused by another worker's uncommitted edit to `report_errors.rs`, not by vr-8 |
| V2 | V1 with `CARGO_TARGET_DIR=/tmp/vr8t-target` | clean detached worktree of HEAD 772ff83cf | 101 | 277 passed, 1 failed: `upkeep_group::tests::a_reported_wrong_concept_keeps_knowledge_due_under_a_newer_tag`, which panicked with `built bee binary not found above /tmp/vr8t-target/...`. The test needs a built `bee` binary in its target dir, and a fresh target dir has none. This is setup, not product. All 7 vr-8 tests passed. |
| V3 | `cargo build --release -p bee --bin bee` into `/tmp/vr8t-target`, then V1 again, with this cell's 3 new tests | same clean worktree | 0 | **280 passed, 0 failed, 1 ignored** (278 before + the 2 new `knowledge` tests) |
| V4 | `cargo test --release … -p bee --bin bee the_bundle_digest_leaves_out_an_expired_pattern` | same clean worktree | 0 | 2 passed (the vr-8 digest test and the new one) |

## Coverage: which tests cover each case

vr-8 shipped 8 tests: 7 in `verbs/knowledge/tests.rs` and 1 in `hooks/session_preamble/tests.rs`. They cover cases 1–2, 3–4 and 7–8 at the function level, 5–6 through the CLI (text only), 9 for the recency digest only, and 10 and 12 through confirm.

Cases they did not cover, and the tests I added:

| Gap | Test added |
|---|---|
| `--include-expired` reaching `search` and `context` from the CLI: the flag must be in `FLAG_ALONE_BOOLEANS` and in each verb's `keys_known`. vr-8 drove only `list` through the CLI. Also missing: list `--json` marking, and the restore after confirm seen by `list` and `context`, not only by `search` | `verbs/knowledge/tests.rs` `the_cli_hides_an_expired_pattern_in_search_list_and_context_until_confirm_restores_it` |
| The `knowledge.expiry_days` fallback to 180 days for a missing, zero, negative, string or null value | `verbs/knowledge/tests.rs` `expiry_window_falls_back_to_the_default_when_config_is_missing_or_not_positive` |
| The digest with a feature bound (the relevance path), and the expired row coming back once `expires_at` is renewed | `hooks/session_preamble/tests.rs` `the_bundle_digest_leaves_out_an_expired_pattern_with_a_feature_bound_and_takes_it_back_once_renewed` |

I weakened or removed no assertion.

## Findings that are not red

- **The help text does not list the new flag.** `--include-expired` is missing from `bee knowledge search --help`, `list --help` and the `context` usage line. `list`'s details still say "hiding files is not this verb's job". A user cannot find the flag from the help.
- **Search JSON leaves pattern dates out.** `verified_at`, `verified_commit` and `grade` print `null` for a pattern even when its frontmatter sets `verified_at`. This is the existing `insert_grade_keys` behaviour for non-area concepts and is outside D10.

## Departures

- **Test files not reserved.** The cell action says to reserve the test files before adding tests. My brief allows no `bee` command except `bee herding notify`, so I could not reserve them. Before editing, `git status` showed both files clean in the shared tree.
- **Verify run in a clean worktree.** The shared tree does not compile because of another worker's uncommitted edit, so I ran the verify in a clean detached worktree (`/tmp/vr8t-clean`) with its own target dir, as vr-6t did.
