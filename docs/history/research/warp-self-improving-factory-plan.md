---
artifact_contract: bee-research/v1
topic: warp-self-improving-factory-plan
depth: standard
date: 2026-12-12
mode: plan
request: sup-20261212-098d
revision: r4 (sup-20261212-098d:r4, 2026-12-12)
sources: .bee/tmp/sup-20261212-098d-context.md (Warp "self-improving software factory", Learn Unit 3, checkpoint repo, demo data, cost-outlier note)
---

# Plan: apply the Warp self-improving factory to bee

## Revision 4 (2026-12-12)

The owner answered owner decision 2 (request `sup-20261212-098d:r4`,
Vietnamese). The question was: "Can P4 draft fixes when no person
watches? Gate A and Gate B stay with the owner." The owner said yes.

### Changes in r4

| # | Change | Section |
|---|---|---|
| 1 | Owner decision 2 is answered: P4 drafts proposals and fixes unattended. Gate A (pick) and Gate B (diff) stay manual. Both owner decisions are now answered. | Owner decisions |
| 2 | P4 step 3 names the owner agreement. | P4 |
| 3 | The tradeoff row "Improver drafts, owner gates" names the owner agreement. | Tradeoffs |
| 4 | The r3 L1 bound (once in 24 hours) does not change. P4 still waits on P3. | Revised phase order |

## Revision 3 (2026-12-12)

The owner answered owner decision 1 (request `sup-20261212-098d:r3`,
Vietnamese, summarized): the owner has no dollar figure yet, so the
bound is frequency. L1 scorers run at most once per day.

### Changes in r3

| # | Change | Section |
|---|---|---|
| 1 | Owner decision 1 is answered: L1 scorers run at most once in 24 hours. There is no dollar cap yet. The owner can add a dollar cap later. | Owner decisions |
| 2 | The eval config gets `l1_min_hours` (default 24, minimum 24). The L1 step runs only when the last L1 step is 24 hours old or more. A threshold that fires more often does not start more L1 runs. | Gap 3 |
| 3 | The L1 text names the bound. Each L1 run writes one `eval-upkeep` audit row with `l1: true`, so the next run can find the last L1 step. | Gap 1 |
| 4 | P3 no longer waits on the budget decision. It still waits on P1. | Revised phase order |
| 5 | Owner decision 2 (unattended P4 drafts) stays open. | Owner decisions |

The L0 checks are not bound. They spend no LLM tokens, so they run on
each eval upkeep run.



The owner read revision 1 and named three gaps (request
`sup-20261212-098d:r2`, Vietnamese, summarized):

1. Scoring is weak.
2. bee does not record the errors and error reports that occur
   during work.
3. No dedicated agent runs on a schedule to collect, organize and
   run eval checks.

The three gaps are real. Revision 1 scored only what agents chose to
write, and its timer was one line ("waggledance nightly is the
timer"). This revision adds a concrete design for each gap and changes
the phase order.

### Changes in r2

| # | Change | Gap |
|---|---|---|
| 1 | New phase **P0b error ledger**: bee records each error event automatically, with ids and a stable fingerprint. | 2 |
| 2 | New phase **P1 eval upkeep**: a dedicated scheduled role, `bee-eval-upkeep`, started by waggledance through `bee upkeep due`. | 3 |
| 3 | Scoring has two layers: **L0** checks from stored data (no LLM, every run) and **L1** LLM scorers that must pass a calibration set first. | 1 |
| 4 | Scorers run in the eval upkeep run, not at `bee close`. | 1, 3 |
| 5 | New order: P0 and P0b in parallel, then P1 eval upkeep, P2 clustering, P3 scorers, P4 close the loop, P5 benchmarks. | all |

Technical names used below:

- **Error event**: one failure that bee or a hook sees during work, for
  example a refused bee verb or a guard denial.
- **Fingerprint**: a short hash of (source, code, surface). Events with
  the same fingerprint are the same failure.
- **L0 check**: a pass/fail check that bee computes from its stores,
  with no LLM.
- **L1 scorer**: an LLM-as-judge file, as in revision 1.

### Inventory: what bee records automatically today

A read-only gather (job `job-1797048457247-981134-1`) read the writers.
The leader opened the key anchors and counted the control-plane stores
on 2026-12-12.

| Signal | Store and row | Writer | Ids on the row | Rows |
|---|---|---|---|---|
| bee verb refused (exit non-zero) | `.bee/logs/timings.jsonl` `{ts, cmd, ms, ok:false, feature}`; no refusal code, no text | `verbs/mod.rs:205-220` | `cmd`; `feature` only when a session is bound | 5817 of 60802 rows are `ok:false`; 5805 of them (99.8 %) have no feature |
| Model guard denial | `.bee/logs/hooks.jsonl` `{hook, event:"deny", tool_name, tool_input_keys}` | `hooks/model_guard.rs:1920-1930` | none | 52 |
| Hook crash | `.bee/logs/hooks.jsonl` `{hook, source?, error}` | `hooks/adapter.rs:230-240` | hook name only | 1577; 1536 are one `activity` error ("unusable payload — no session_id"), last on 2026-12-10, never surfaced |
| Host tool call | `.bee/logs/tools.jsonl` `{tool_name, agent_id, agent_type, duration_ms?, status?}` | `hooks/tools_logger.rs:17-40` | agent id and type | 56228 |
| Tool call failure (PostToolUseFailure) | not stored as an error; it updates activity state only | `hooks/activity.rs:125,172` | — | 0 |
| Detector signal (budget, contract, boundary, self-correction) | `.bee/supervisor/events.jsonl` | `verbs/detector.rs:127,713` | job id | 2232 |
| Herded job stall or block | job record `status` (`stalled`, `blocked`, `unknown`), `stall_reason` | `herding.rs:768-787,1159-1170`; `herding/mailbox.rs:1151-1190` | job id, round, pane | not counted |
| Audit rows | `.bee/audit.jsonl`; failure-like kinds: `gate-bypass`, `*-deferral`; no kind means "error" | `audit.rs:50-75` | feature; cell sometimes; no session | 1193 |

Signals with **no** stored row:

- Write guard, worker guard and supply-chain hook denials: stderr only
  (`hooks/worker_guard.rs:504`; `hooks/supply_chain/mod.rs:32-35`).
- Refusal text and refusal code of a bee verb.
- Cap and finish refusals. The red-proof refusal path is gone
  (`verbs/cells/handlers_close.rs:411-414`, decision `13ce1858`).
- Worker result tokens HANDOFF, PARKED and NOOP (BLOCKED maps to a
  mailbox status only: `herding/mailbox.rs:781`).
- Stop hook blocks (citation and agree-without-citation):
  `hooks/session_close/citations.rs` has no writer.
- `bee recovery scan` results: returned as JSON only.
- No `errors.jsonl` exists.

`bee feedback collect` reads none of the stores above. Its sources are
`.bee/backlog.jsonl`, `.bee/cells`, `docs/history/learnings` and GitHub
issues (`verbs/feedback.rs:712-713,977`).

Result: bee writes many failure rows, but they have no ids, no codes
and no reader. The 1536 identical hook crashes show the cost: one
defect repeated for days and no agent saw it.

### Gap 2 design — P0b error ledger (no LLM)

Goal: every error event during work lands in one row shape, with ids
and a fingerprint, so the same failure counts as one cluster with a
real frequency.

Row shape `bee-error/1`:

| Field | Value |
|---|---|
| `ts` | time |
| `source` | `cli-refusal`, `guard-deny`, `hook-crash`, `tool-failure`, `worker-status`, `job-stall`, `detector`, `stop-block` |
| `code` | a stable machine code, for example the refusal code in `[handoff_due]`, the guard rule id, the worker token |
| `surface` | the verb, hook, guard or skill name |
| `fingerprint` | first 12 hex of sha256(source, code, surface) |
| `feature`, `cell`, `session`, `role`, `job` | when known; empty is allowed, never guessed |
| `detail` | first 200 characters, with secret-shaped values removed; never tool input, never file content |

Steps:

1. Add one writer, `errors::record`, that appends to
   `.bee/logs/errors.jsonl`.
2. Call it where no store exists today: the write guard, worker guard
   and supply-chain denials; PostToolUseFailure (tool name and error
   class only); Stop hook blocks; cap and finish refusals; worker
   result tokens other than DONE.
3. Make `record_timing` carry the refusal code and the session id, and
   resolve `feature` from the worktree lane when no session is bound.
   This removes the 99.8 % of refused rows with no feature.
4. Do not write the existing stores twice. A reader normalizes
   `hooks.jsonl` crash and deny rows, detector events and job stalls
   into `bee-error/1` rows at read time.
5. Reader: `bee report errors --since <ts> --by fingerprint|feature|role`
   (a new member of the existing `report` group). It shows count,
   first and last seen, features touched, and a "recovered" count: a
   refusal followed by a green run of the same verb in the same session
   inside 10 minutes. A recovered refusal is iteration waste; an
   unrecovered one is a stop.
6. `bee feedback collect` reads the ledger as one more source. Its
   cluster key is the fingerprint, so these rows do not need P2 labels.

Exit check: on 7 days of real work after merge, at least 95 % of
`cli-refusal` rows carry `code` and `feature`; `bee report errors`
lists the top 10 fingerprints with counts; each of the top 3 has a
filed PBI or a recorded "expected refusal" reason.

### Gap 1 design — scoring in two layers

Today bee scores only one thing: the per-cell judge, on demand
(`judge-verdict/1`). Nothing gives a pass rate per role, per stage or
per week, so no fix can show that it helped.

**L0 checks (no LLM, every closed feature, free).** Computed from the
stores in the inventory and the P0b ledger. Each check is binary, so it
gives a pass rate:

| L0 check | Scope | Pass when |
|---|---|---|
| `no-flail` | cell | no fingerprint repeats 3 or more times in the cell |
| `clean-close` | feature | 0 gate reopens, 0 fix-first cells, 0 job stalls |
| `proof-ran` | implementer and tester cells | the cap proof command shows as a green run in that worker's `timings.jsonl` or `tools.jsonl` rows |
| `no-guard-fight` | worker | 0 guard denials of the same rule after the first |
| `cost-in-band` | job | job cost is below the P0 3-sigma line for its role |

`proof-ran` moves from L1 (revision 1) to L0, because the stores can
answer it without an LLM.

**L1 scorers (LLM, sampled).** `test-quality` and `efficiency` stay as
in revision 1, with these additions:

1. Each scorer has a calibration set: 20 past cells with a known label,
   kept in `.bee/scorers/<id>/calibration.jsonl`. The leader labels
   them once; the owner checks 5.
2. A scorer may sample automatically only when it agrees with the
   calibration labels in at least 16 of 20 cells and marks at most 2 of
   20 good cells as failed. These thresholds are set before the first
   run.
3. Each score row carries `rubric_sha` and the scorer model. A rubric
   edit sets the scorer back to "uncalibrated" until it passes the set
   again.
4. Every rubric keeps the `insufficient_evidence` label at the passing
   score (decision `c03a77c0` is not reversed; this is a post-hoc score,
   not a cap door).
5. (r3) L1 scorers run at most once in 24 hours. This is the owner
   bound for owner decision 1. One L1 step scores the sample of all
   features closed since the last L1 step. Calibration and backfill
   runs (items 1 and 2) are also L1 runs, and they obey the same bound.

**Report.** `bee report scores --by scope --window 7d` prints, per L0
check and L1 scorer: pass rate, run count, and the spread over the last
4 windows. A pass rate with fewer than 10 runs prints "too few runs",
never a percentage.

### Gap 3 design — P1 eval upkeep, the dedicated scheduled agent

bee already has a schedule path, and r2 uses it as it is:

- `waggledance upkeep run` asks each project's bee what is due and gives
  the leader the item's `invoke` text.
- `bee upkeep due` owns "what is due and why". It has four kinds today:
  `knowledge`, `verify`, `fix-at`, `curator`
  (`verbs/upkeep_group.rs:23-66`).
- Evidence: waggledance run `run-ecbf4ef29e168915` has the task text
  `/bee-knowledge-upkeep`, and run `run-378f5c0a654faf32` has the
  `fix-at` invoke text. Both are the `invoke` field, unchanged. The
  nightly-capture runs (`run-df8a8e0d9aa59774`) and the `ku-*-nightly`
  features come from the same knowledge-upkeep path.
- The `curator` kind is the model to copy. It has a config block with
  `enabled` (default off), `cadence_hours` (1..720, default 24) and
  thresholds (`verbs/upkeep_group.rs:252-296,336-352`).

Design:

1. Add a fifth kind, `eval`: skill `bee-eval-upkeep`, audit kind
   `eval-upkeep`, config block `eval`:

   ```json
   {"eval": {"enabled": false, "cadence_hours": 24, "l1_min_hours": 24,
     "thresholds": {"new_errors": 25, "unscored_closed_features": 3,
                    "clusters_at_threshold": 1, "after_merge_checks_due": 1}}}
   ```

   The kind is due when it is enabled, its cadence has elapsed, and at
   least one threshold is met. `bee upkeep due` names the met threshold.

   (r3) `cadence_hours` 24 is the owner bound for L1. `l1_min_hours`
   (default 24, minimum 24) keeps that bound when an operator sets a
   lower `cadence_hours`. A run that starts less than `l1_min_hours`
   after the last L1 step runs L0 only and records "L1 skipped: bound".
   `bee config set` refuses an `l1_min_hours` value below 24.
2. The skill `bee-eval-upkeep` is the dedicated role. One run does six
   steps, in this order:
   1. **Collect**: `bee report errors --since <last eval-upkeep row>`
      and `bee feedback collect`.
   2. **Organize**: group by fingerprint; give each new fingerprint a
      surface owner (verb, hook, skill or doctrine section); label new
      free-text feedback when P2 exists.
   3. **Score**: L0 checks for each feature closed since the last run;
      L1 scorers on a sample, each through
      `bee dispatch prepare --kind reviewer --role scorer`, at most once
      in `l1_min_hours` (r3: the owner bound, 24 hours).
   4. **Check**: list clusters at `failed_run_threshold` (P4) and run
      the due after-merge checks (`moved`, `not moved`, `too few runs`).
   5. **File**: each new candidate becomes one proposed PBI with its
      fingerprint, counts and run ids. The project leader triages it.
   6. **Report**: write `.bee/eval/<date>.json`, then
      `bee audit log --kind eval-upkeep --note "<outcome>"`. Send mail to
      waggledance only when a candidate or a pass-rate drop appears.
3. Boundaries. The eval upkeep run changes no source, skill or doctrine
   file. It approves no gate. It writes bee state only through the CLI.
   It spends LLM tokens only in step 3 L1, at most once in 24 hours
   (r3: the owner bound).
4. bee builds no scheduler. waggledance stays the timer, as in
   revision 1.

Open fact for P1: the evidence shows waggledance dispatching the
`invoke` text of due kinds, but it does not show whether waggledance
reads every kind or a fixed list [unverified]. P1 checks this first
with `waggledance upkeep run` on a test kind. If the list is fixed, the
change goes to the waggledance leader through waggledance.

Exit check: with `eval.enabled` set to `true` in this repo, three
scheduled runs finish with no human prompt. Each run writes one audit
row and one report. The first report names the `activity` hook crash
fingerprint (1536 rows) or states why it is no longer present.

### Revised phase order

| Phase | PBI | Gap | Depends on | LLM | Status |
|---|---|---|---|---|---|
| P0 honest numbers | `p-0bd55ea1` | 1 | — | no | proposed (build first) |
| P0b error ledger | `p-2840f04f` | 2 | — | no | proposed (build first, parallel with P0) |
| P1 eval upkeep | `p-f0d95798` | 3 | P0b | no (L0 only at first) | parked until P0b exit check |
| P2 feedback clusters | `p-80c98fec` | 2 | P1 | cheap backfill | parked |
| P3 scorers (L0 + L1, calibration) | `p-970b9f17` | 1 | P1 | yes (L1 once in 24 h, r3) | parked until P1 exit check |
| P4 close the loop | `p-c59488e3` | 1, 3 | P3 | yes | parked |
| P5 benchmarks | `p-29548507` | — | P0, P4 | yes | parked |

Why this order:

- P0b and P1 need no LLM and no owner budget decision, so they can start
  at once.
- (r3) P3 does not wait on an owner budget decision. The owner bound is
  once in 24 hours. P3 waits on P1 only.
- The ledger gives real cluster frequencies at once. The 5817 refused
  verb runs fall on 83 verbs, and 12 verbs hold 78 % of them (top:
  `cells finish` 1127, `cells add` 528, `dispatch prepare` 485).
  Free-text feedback makes 1488 clusters for 1517 entries.
- The eval upkeep run starts to record L0 pass rates before any L1
  scorer exists. Later fixes then have a baseline to move.
- P0 and P0b touch different files (P0: `herding.rs`,
  `report_outcomes.rs`; P0b: hooks, `verbs/mod.rs`, a new reader), so
  they can run in parallel worktrees.

The sections "P0" to "P4" below are the revision 1 text. Read them with
these r2 changes:

- r1 "P1 — Make feedback cluster" is now **P2**. Its scope is free-text
  feedback only; ledger rows cluster by fingerprint.
- r1 "P2 — Three small scorers" is now **P3**. `proof-ran` moves to L0.
  Its trigger is the eval upkeep run, not `bee close`. The calibration
  set replaces trust-ladder steps 1 and 2.
- r1 "P3 — Close the loop" is now **P4**. Its step 5 timer is the
  `eval` upkeep kind.
- r1 "P4 — Benchmarks" is now **P5**, unchanged.

## Bottom line

- bee already has most of the loop parts: a feedback store, a ranked
  digest, a gated improvement skill (`bee-evolving`), a structural
  recurrence check (`fix-at`), a per-cell judge and a blind eval method.
- The loop does not turn. Two measurement defects stop it before any
  scorer can help:
  1. **Cost data is missing and not credible.** 257 of 2089 herded jobs
     carry a cost, all from one transport, all between 2026-10-12 and
     2026-11-17. Those 257 jobs report 1.76 billion tokens for $19.51.
  2. **Feedback does not cluster.** 1517 entries make 1488 clusters. The
     top cluster has frequency 1. A Warp-style trigger ("10 failed runs
     of one pattern") can never fire.
- Recommended order (r2): **fix the numbers (P0) and record every error
  event (P0b) in parallel, start the scheduled eval upkeep run (P1),
  make free-text feedback cluster (P2), add two-layer scoring (P3),
  close the loop (P4), then benchmarks from bee's own history (P5).**
  Revision 1 had P0 to P4 without P0b and P1; see "Revision 2".
- Do not start with LLM scorers. A scorer whose verdicts land in
  singleton clusters and whose cost nobody can read produces more data,
  not improvement.

## What Warp does (summary of the context notes)

| Warp mechanism | Purpose |
|---|---|
| Quantitative metrics: spend, cost per merged PR, agent time, cycle time, revert rate, human interactions, scorer pass rate | Find where the factory is slow or expensive |
| Scorer: an LLM-as-judge file (scope, labels with score 0..1, passing score, sampling rate, cheap model, self-improvement flag) | Grade quality that a metric cannot see |
| `insufficient_evidence` label scores exactly at the passing score | Keep irrelevant runs out of the failure set |
| Backfill and re-score; test a rubric on one past run first | Trust a rubric before it runs automatically |
| Self-improvement agent: scheduled, fires only after N failed runs of one pattern, opens one reviewed change per pattern, may conclude NO_CHANGE | Turn failures into fixes without overfitting |
| After merge, check that the scorer pass rate moves | Prove a fix worked |
| Benchmarks: pinned commit before the fix, contamination guard, success criteria, control vs one variable, repetitions, Pareto chart | Compare models, harnesses and stage designs on real tasks |
| Cost outliers: cost per worker type is about log-normal; flag runs above 3 sigma | Find harness and infra bugs with no LLM |

## What bee has today

| Warp part | bee part | State | Anchor |
|---|---|---|---|
| Spend / tokens per run | `job.json` `usage.cost_usd`, `usage.total_tokens`, tagged by feature | Partial: 257 of 2089 jobs; paseo only; none after 2026-11-17; no `role` or `cell` field | `packages/bee-rs/crates/bee/src/herding.rs:1038-1047` |
| Spend per session | `bee report usage` (tokens per model from transcripts) | Tokens only, no cost, not per feature | `verbs/report_usage.rs:121,185,205` |
| Per-feature scorecard | `bee report outcomes --by-feature`: cells, rework, judge revisions, reactions, cycle, gate reopens, fix-first, cost, tokens | Cost and tokens recorded for 13 of 723 features | `verbs/report_outcomes.rs:774-817` |
| Human interactions | `.bee/audit.jsonl` gate rows; `.bee/supervisor/interventions.jsonl` | Data exists; no per-feature count | `report_outcomes.rs:693-705`; `supervisor.rs:31,243` |
| Command time | `bee timings report` (bee verb wall time) | Works; verb time only | `verbs/timings.rs:10-12` |
| Qualitative grade | `bee cells judge-record` (`judge-verdict/1`: PASS / NEEDS_REVISION, per-check evidence, confidence, model independence) | Per cell, on demand; no sampling, no scope by role, no pass rate | `verbs/cells/judge.rs:224-232`; `handlers_meta.rs:232-244` |
| Failure store | `bee feedback collect/rank/digest`; `rank = pain × frequency × corroboration` | Works; clusters on exact normalized title, so almost every cluster is a singleton | `verbs/feedback.rs:977,2357-2364` |
| Mistake capture | `bee mailbox reflect`; cap `--mistake --fix-at`; `fix-at` sweep files check/architecture rows | Works; doctrine/none rows file one `rejudge` row only when the first four words match in 2+ runs | `verbs/fix_at.rs:330-408,261-264` |
| Recurrence after a fix | `fix-at` ledger: Closed / Recurred / Open; `bee backlog fix-at verify` re-runs closed guards | Works for structural fixes; nothing for skill or doctrine fixes | `fix_at.rs:78-139`; `backlog.rs:1089` |
| Self-improvement agent | `bee-evolving`: rank → Gate A (human picks one cluster) → red test → fix → `bee test` → Gate B → push | Manual only; no threshold; no after-merge check | `skills/bee-evolving/SKILL.md:23,51-134` |
| Transcript mining | `bee-reflect`: three lens reviewers over the current session | Manual; one session | `skills/bee-reflect/SKILL.md:34-84` |
| Blind eval | `research/eval.md`: N blind candidates, held-back rubric, one blind judge, chain-following from opened files | Works; no repetitions, no cost axis, no pinned-commit replay | `skills/bee-planning/playbooks/research/eval.md:9-75` |
| Benchmark harness | `docs/history/research/seatworks-slp-measurement/measure-run.sh` (+ analyze, denials) | One-off; 8 runs on one toy task | `docs/history/research/seatworks-slp-measurement.md:37-59` |
| Review findings | `.bee/reviews/<id>.json`, `severity` P1/P2/P3 | Countable | `verbs/reviews.rs:126-135,1392` |
| Scheduler | none inside bee (`triggers` evaluate on read; `upkeep due` only reports); waggledance already runs nightly knowledge-upkeep runs | Use waggledance, do not build a scheduler | `verbs/triggers/mod.rs:34-40`; `upkeep_group.rs:341-349` |

Empty sources: no replay-from-pinned-commit harness, no golden agent
task suite, no per-role cost, no cost field in `bee report usage`, no
scheduled `feedback rank` or `fix-at verify`. `bee perf report` is
marked unavailable in the registry (never ported off Node).

Prior decision to respect: decision `c03a77c0` (2026-09-20) did NOT
adopt judge ABSTAIN or baseline floors in **cap proofs**. The scorer
`insufficient_evidence` label below is a post-hoc score, not a cap
door, so it does not reverse `c03a77c0`. The P2 decision log entry
links it with `touches:c03a77c0`.

## The plan

Each phase is one bee feature with its own worktree, gate and proof.
A phase starts only when the previous phase met its exit check.

### P0 — Make the numbers honest (no LLM, small)

Goal: every herded job and every leader session has a credible cost,
tagged by feature, role and cell.

1. Find why cost capture stopped after 2026-11-17 and why only the
   paseo transport writes it (1309 paseo jobs and all 21 claude-session
   jobs have no cost). Fix the capture for each transport bee ships.
2. Explain the number before using it: 1.76 billion tokens for $19.51 is
   about $0.011 per million tokens. Find out if `cost_usd` is a
   provider-billed figure, a subscription zero, or a cached-input
   artifact. Write the answer as a knowledge concept.
3. Add `role` (the dispatch role, for example `tester`, `forager`) and
   `cell` to `job.json`. Dispatch prepare already knows both.
4. Add the leader session usage per feature to the scorecard
   (`bee report usage` already reads the transcript).
5. Add `human_interactions` per feature to `bee report outcomes`: gate
   rows, intervention rows, and waiting-on marks.
6. Add a cost-outlier check: per role, fit log-cost; list jobs above
   3 sigma. Surface it as `bee report outcomes --outliers` (one verb
   flag, no new verb).

Exit check: for features closed after P0 merges, at least 90 % of jobs
carry cost, role and cell; the outlier list runs on the real store and
each flagged job has a named cause or a "no cause found" line.

### P2 (r1: P1) — Make feedback cluster

Goal: the same waste, seen in different words, lands in one cluster.

1. Give each feedback entry two closed labels: a **waste category**
   (the Warp efficiency axes: rework, iteration cycles, stage overhead,
   cost to the human, information gathering, routine-step overhead,
   batching, flailing, verification timing, plus `defect` and `other`)
   and a **surface** (the skill, verb, hook or doctrine section it
   names).
2. New rows: `bee mailbox reflect` and cap `--mistake` take an optional
   `--waste <category>`; the sweep infers the surface from the text.
3. Old rows: one backfill job labels the 1517 existing entries with the
   cheap tier through `bee dispatch prepare --kind gather`. The labels
   go to a sidecar store; the original rows do not change.
4. `bee feedback rank` clusters on (waste category, surface) and keeps
   the title list as evidence.

Exit check: run `bee feedback rank` on the real store. Record the
cluster count, the top 10 frequencies and the share of entries in
clusters of size 3 or more. Decision threshold: if fewer than 5
clusters reach frequency 5, the labels are too fine; merge surfaces by
skill before P3.

### P3 (r1: P2) — Three small scorers

Goal: a pass rate per stage that a fix can move.

Scorer file: `.bee/scorers/<id>.md`, frontmatter with `scope` (role or
stage), `labels` (value, description, score 0..1), `passing_score`,
`sampling_rate`, `self_improvement` (off until trusted). The body holds
the rubric and asks for a 1-3 sentence reason that names the dominant
waste, a rough count and the fixable cause. The model comes from
`bee dispatch prepare --kind reviewer --role scorer`, never from the
file. Every rubric has an `insufficient_evidence` label scored at the
passing score.

Verdicts append to `.bee/scores.jsonl` through a bee verb
(`bee scores record`), one row per (scorer, run), with the run id,
the label, the score, the reason and the waste category from P1.

Start with three scorers, each binary or near binary:

| Scorer | Scope | Question | Sampling |
|---|---|---|---|
| `proof-ran` | implementer and tester cells | Does the transcript show the cap proof command running and its result, or only a claim? | 100 % (cheap) |
| `test-quality` | tester cells | For each new test: which production change makes it fail, and does no other test catch that? Missing coverage vs surplus tests. | 50 % |
| `efficiency` | any worker | The Warp efficiency rubric, graded against a competent engineer with the same tools; a mistake a skill or check would have prevented still counts. | 20 % |

Trigger (r2): the eval upkeep run (P1) runs sampled scorers for the
features closed since its last run, through the dispatch door. Revision
1 ran them at `bee close`.

Trust ladder per scorer: (1) run on one past run and read the reason
with the owner; (2) backfill 20 past cells and compare with known
rework and judge revisions; (3) turn on sampling; (4) turn on
`self_improvement` only after the owner agrees the failures are real.

Exit check: per scorer, record the backfill pass rate with its run
count; agreement with `rework` / `judge NEEDS_REVISION` on the same
cells is reported as a number, not a feeling.

### P4 (r1: P3) — Close the loop

Goal: failures become one reviewed proposal per pattern, and a merged
fix proves it moved the number.

1. Threshold: a cluster whose failed scored runs reach
   `failed_run_threshold` (default 10, set in config; the P1 exit data
   may justify a lower start) becomes a proposal candidate.
2. `bee-evolving` gains an entry that reads candidates, not the whole
   rank. For each candidate it drafts one proposal: problem, proposed
   change, diff, evidence run ids. It may end **NO_CHANGE with a
   reason** (the Warp demo: 3 of 8 proposals ended so — a dependency, a
   broken main, a slow database). A NO_CHANGE retires the cluster until
   it recurs.
3. Gates stay with the owner: Gate A (pick) and Gate B (diff) do not
   change. Only the drafting runs unattended. The owner agreed to this
   (r4, owner decision 2).
4. After merge: the proposal records the cluster pass rate before the
   fix. After the next K scored runs in that scope (default 10), bee
   reports `moved`, `not moved` or `too few runs`. `not moved` reopens
   the cluster with the evidence. Structural fixes keep the existing
   `fix-at verify` recurrence check.
5. Schedule (r2): the `eval` upkeep kind (P1) runs the candidate
   check; waggledance upkeep is the timer. bee builds no timer.

Exit check: one full cycle on the real store — a candidate, a proposal
(or NO_CHANGE), owner gates, merge, and a `moved` / `not moved` report.

### P5 (r1: P4) — Benchmarks from bee's own history

Goal: compare a model, a harness or a stage design on real bee tasks,
by correctness and cost.

1. Task file: base commit (the commit before the fix), the owner request
   adapted for a one-shot run, and success criteria a judge or a test
   command checks.
2. Pick 5 tasks from closed features that have a `fixes_feature` link or
   rework, so each task has a known right answer.
3. Contamination guard: the run worktree starts at the base commit; the
   run cannot read later branches, `docs/history/<feature>/` for that
   feature, or the decision rows logged after the base commit.
4. Runner: grow `seatworks-slp-measurement/measure-run.sh` into a bee
   verb or script that runs a control and one changed variable (model
   tier, skill branch, or a candidate stage), at least 3 repetitions
   each, and writes correctness, cost and time per run.
5. Report: a correctness-by-cost table with run count and spread, per
   the explain-the-number principle.
6. Blueprint branch: test a candidate stage (for example an
   adversarial review loop with accepted / revision_needed /
   human_decision_needed and a cap of 3 rounds) on a branch against
   main before anyone adopts it. Rule `agents-review-user-invoked`
   stays: a benchmark tests the stage; adopting it is a separate owner
   decision.

Exit check: one benchmark report on 5 tasks × 2 setups × 3 runs, with
spread, and a statement of what the result can and cannot show.

## Tradeoffs

| Option | Gain | Cost | Pick |
|---|---|---|---|
| Start with scorers (Warp order) | Quality signal early | Verdicts fall into singleton clusters; cost unreadable; no fix can show impact | No |
| Fix numbers and clustering first (P0, P1) | Every later phase has a base it can measure against | Two features before the first visible "smart" part | **Yes** |
| New bee scheduler | Self-contained | Duplicates waggledance nightly runs; one more daemon to keep alive | No |
| Use waggledance nightly | Reuses a running loop | bee depends on waggledance for the timer | **Yes** |
| Auto-merge improver changes | Faster loop | Breaks the owner-gate boundary | No |
| Improver drafts, owner gates | Same evidence, owner keeps control | Owner time per proposal | **Yes** (owner decision 2, r4) |
| Benchmarks before scorers | Strong model/harness comparisons | Most expensive part, and it needs P0 cost data to be meaningful | Later (P5) |
| r2: one error ledger with a fingerprint | Free clusters with real frequency; ids on every row | New writers in hooks; one more log | **Yes** |
| r2: LLM labels for error rows too | One clustering method | Spend and label noise on rows that already carry a code | No |
| r2: score at `bee close` | Fresh result | Slower close; spend not batched | No |
| r2: score in the eval upkeep run | Batched, bounded by cadence and the L1 bound | Result arrives up to one cadence later | **Yes** |
| r3: bound L1 by frequency (once in 24 h) | Owner can set it now without a dollar figure; easy to enforce from the audit rows | Spend per run is not capped; a large sample costs more | **Yes** (owner decision 1) |
| r3: bound L1 by a dollar cap | Direct spend control | No figure yet; needs P0 cost data to enforce | Later, if the owner sets a figure |
| r2: dedicated `eval` upkeep kind | Same door as knowledge upkeep; off by default; due only on a threshold | One more kind and skill to keep | **Yes** |

## Owner decisions

These need the owner because they spend money or change a gate:

1. **Answered (r3, 2026-12-12).** The bound for scorer runs is
   frequency: L1 scorers run at most once in 24 hours. There is no
   dollar cap yet. The owner can add a monthly dollar cap later; P0 cost
   data then makes that cap measurable. The answer names scorers only.
   P5 benchmark runs are manual and parked behind P4. The P5 leader
   asks the owner for a benchmark bound before the first benchmark run.
2. **Answered (r4, 2026-12-12).** The owner agrees that P4 (r1: P3)
   drafts proposals and fixes unattended. Gate A (pick) and Gate B
   (diff) stay manual with the owner.

Both owner decisions are now answered.

Everything else is the leader's call and goes through the normal bee
chain.

## Risks

- Scorer drift: a rubric that grades its own model kindly. Use a
  different tier for the scorer than for the worker where the team
  table allows it; record `model_independence` as the judge does.
- Overfitting: one loud failure makes a doctrine edit that hurts other
  cases. The threshold and the after-merge check are the defense.
- Cost of the loop itself: scorers and benchmarks spend tokens. P0 makes
  this spend visible. (r3) The once-in-24-hours bound limits how often
  L1 runs, not the spend of one run. Keep the sampling rates in the
  scorer files low, and report the spend per L1 step so the owner can
  set a dollar cap later.
- Label quality in P2 (r1: P1): a cheap model may mislabel. Check 50 labelled
  rows by hand before the rank uses them.
- r2 ledger privacy: an error `detail` can carry a path or a value.
  Keep only 200 characters, remove secret-shaped values, and never store
  tool input or file content.
- r2 ledger growth: `tools.jsonl` already has 56228 rows. The ledger
  holds failures only; `bee tmp sweep` or a size cap keeps it bounded.
- r2 noise: many refusals are the guard working as designed. The
  "recovered" count and an "expected refusal" reason keep them out of
  the candidate list without hiding them.
