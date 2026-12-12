---
artifact_contract: bee-research/v1
topic: warp-self-improving-factory-plan
depth: standard
date: 2026-12-12
mode: plan
request: sup-20261212-098d
sources: .bee/tmp/sup-20261212-098d-context.md (Warp "self-improving software factory", Learn Unit 3, checkpoint repo, demo data, cost-outlier note)
---

# Plan: apply the Warp self-improving factory to bee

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
- Recommended order: **fix the numbers (P0), make feedback cluster (P1),
  add three small scorers (P2), close the loop with a threshold and an
  after-merge check (P3), then benchmarks from bee's own history (P4).**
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

### P1 — Make feedback cluster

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

### P2 — Three small scorers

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

Trigger: run sampled scorers at `bee close` for the closed feature's
jobs, through the dispatch door. No new scheduler.

Trust ladder per scorer: (1) run on one past run and read the reason
with the owner; (2) backfill 20 past cells and compare with known
rework and judge revisions; (3) turn on sampling; (4) turn on
`self_improvement` only after the owner agrees the failures are real.

Exit check: per scorer, record the backfill pass rate with its run
count; agreement with `rework` / `judge NEEDS_REVISION` on the same
cells is reported as a number, not a feeling.

### P3 — Close the loop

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
   change. Only the drafting runs unattended.
4. After merge: the proposal records the cluster pass rate before the
   fix. After the next K scored runs in that scope (default 10), bee
   reports `moved`, `not moved` or `too few runs`. `not moved` reopens
   the cluster with the evidence. Structural fixes keep the existing
   `fix-at verify` recurrence check.
5. Schedule: waggledance's existing nightly run calls the candidate
   check. bee builds no timer.

Exit check: one full cycle on the real store — a candidate, a proposal
(or NO_CHANGE), owner gates, merge, and a `moved` / `not moved` report.

### P4 — Benchmarks from bee's own history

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
| Improver drafts, owner gates | Same evidence, owner keeps control | Owner time per proposal | **Yes** |
| Benchmarks before scorers | Strong model/harness comparisons | Most expensive part, and it needs P0 cost data to be meaningful | Later (P4) |

## Owner decisions

These need the owner because they spend money or change a gate:

1. A monthly budget cap for scorer and benchmark runs (P2, P4).
2. Agreement that P3 drafts run unattended while Gate A and Gate B stay
   manual.

Everything else is the leader's call and goes through the normal bee
chain.

## Risks

- Scorer drift: a rubric that grades its own model kindly. Use a
  different tier for the scorer than for the worker where the team
  table allows it; record `model_independence` as the judge does.
- Overfitting: one loud failure makes a doctrine edit that hurts other
  cases. The threshold and the after-merge check are the defense.
- Cost of the loop itself: scorers and benchmarks spend tokens. P0 makes
  this spend visible; the budget cap bounds it.
- Label quality in P1: a cheap model may mislabel. Check 50 labelled
  rows by hand before the rank uses them.
