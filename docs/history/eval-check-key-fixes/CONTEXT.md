# eval-check-key-fixes — Context

## Feature Boundary

The owner approved at Gate A the three drafted check-key proposals, `check:efficiency`, `check:clean-close` and `check:no-guard-fight` (decision `cb1c32df`). The advisor consult (`.bee/mailbox/job-1797155362026-1827410-1/report-1.md`) found that a check-key verdict is unsound, so that fix lands first (PBI `p-4534c0ca`).

## What exists today

- `merged_checks` gates a verdict on timing rows only, and `check_rate` returns 0.0 when no scored row exists after the merge (`verbs/eval_proposals.rs:149-158, 273-284`). A check key with no new scored rows gets `moved`.
- `window_events` counts every failed score row, calibration rows included (`verbs/eval_proposals.rs:198-207`). All 14 failing `efficiency` rows in the window are calibration rows from run `cal-20261213` (PBI `p-f6e1e807`).
- The outcomes reader marks any gate row whose note contains " set to false" as a reopen (`verbs/report_outcomes.rs:753`), and clean-close fails a feature on any reopen (`verbs/eval_l0.rs:87-95`). A gate the owner rejects counts the same as a rework reopen (PBI `p-0dd67b79`). `human_actor` already tells an owner row from an `auto` row (`verbs/report_outcomes.rs:785`).
- The read-only worker guard refuses `grep -rn "waiting-on" src | head` and `for k in a b; do rg -c "$k" src; done`, while the same search through `rg` passes (reproduced 2026-12-13 with `BEE_HERDING_READ_ONLY=1`). Read-only advisors hit these refusals; `no-guard-fight` counts them (PBI `p-7bbd21dc`).

## Locked Decisions

- D1: A check-key verdict needs at least `eval.after_merge_min_runs` timing rows and at least `eval.thresholds.min_scored_after_merge` (default 20) scored rows of that check after the merge; with fewer, the state stays `too_few_runs`. The rate keeps excluding `insufficient_evidence` rows.
- D2: `window_events` and `check_rate` skip score rows whose `calibration` is true. Calibration rows stay in `.bee/scores.jsonl` for `scores calibration status`.
- D3: The clean-close check counts a gate set to false by a human actor as an owner rejection, reports it in its reason, and does not fail on it. A reopen by `auto` or with no actor still fails. The outcomes report keeps its own reopen count unchanged.
- D4: The read-only worker guard treats `grep` like `rg`, and accepts a `for` loop whose body commands are all read-only commands it already accepts. Output redirection rules are unchanged.
- D5: After merge, the leader records `bee eval proposal merged` for the three keys with the merge commit.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/workflow-state/eval-proposals.md` | Proposal states, baseline and verdict. |
| `docs/knowledge/areas/workflow-state/eval-scores.md` | Score rows and calibration rows. |
| `docs/knowledge/areas/hook-runtime/hook-runtime-the-worker-outward-guard.md` | The worker guard modes, read-only included. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/verbs/eval_proposals.rs` | Window events, rates and verdicts. |
| `packages/bee-rs/crates/bee/src/verbs/report_outcomes.rs` | Gate reopen parsing. |
| `packages/bee-rs/crates/bee/src/verbs/eval_l0.rs` | The clean-close check. |
| `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs` | The read-only command rules. |

## Outstanding Questions

None.
