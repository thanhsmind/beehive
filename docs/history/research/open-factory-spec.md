---
artifact_contract: bee-research/v1
topic: open-factory-spec
depth: standard
date: 2026-12-14
---

## Bottom Line

- Recommendation (ladder rung): reuse. Do not port the spec as a whole. Optional, small: adapt two file shapes (benchmark suite file, scorer target field) when bee bench next changes.
- Why this is the lightest credible path: bee already has the parts of the spec that fit a local, gated workflow. The factory plan P0-P5 ported them from the Warp blog posts before this spec was published (`docs/history/research/warp-self-improving-factory-plan.md`).
- Why the next-best rung lost: "adapt" for the full spec needs a cloud runtime (runners, webhooks, automations with cron and forge events, secrets by name). bee runs on the local machine in git worktrees, and waggledance does the scheduling.
- Confidence: 75%.
- Suggested next step: none now. If the owner wants spec compatibility, bee-shaping for one feature: "bee bench reads a spec-shaped suite.yaml".

## Source manifest

| Field | Value |
|---|---|
| Repo | https://github.com/warpdotdev/open-factory-spec |
| Ref | main (shallow clone) |
| Resolved commit SHA | a2e08ab586c0c962b19a74cec89781c8bd6f88fa (2026-12-10) |
| Narrowed scope | README.md, SPEC.md section 5, docs/benchmarks.md, docs/scorers.md, docs/workers.md |

## Repo Snapshot

- Source: spec v0.1. Markdown with YAML frontmatter and YAML files, with JSON Schemas. No runtime code. Warp Factories is the reference runtime.
- bee: Rust CLI (`packages/bee-rs`), skills, hooks, `.bee/` store. Local git worktrees. waggledance is the cross-project scheduler and router.

## Question & Assumptions

- What was asked: xia (distill) the Open Factory Spec. Report the strengths and weaknesses, what bee already has, and a recommendation. Build nothing.
- Settled when: each spec component has a row EXISTS / PARTIAL / NEW / CONFLICT with evidence.

## Findings

### Dependency matrix

| Spec component | bee part | State | Label |
|---|---|---|---|
| `factory.yaml` (repositories, workerDefaults, secrets by name, networkPolicy) | `.bee/config.json` (team roles, guards); secret-file guard; worker_outward guard | PARTIAL: one repo per project, no multi-repo list | Local |
| Workers (`worker.md`, `workerRole`, one foreman, `spawnableBy`) | Leader session = foreman; `team.<runtime>.<role>` model slots; `.claude/agents/bee-*.md`; `bee dispatch prepare` is the only spawn door | EXISTS (other shape: roles live in config, not one file per worker) | Local |
| Blueprint (stages, natural-language transitions, human gates) | Fixed lifecycle explore → gate → plan → execute → scribe → compound; gates context/shape/execution/review/uat; route class and lane choose the playbook | CONFLICT: bee hard-codes the graph as doctrine and CLI doors; the spec makes it a per-factory file | Local |
| Automations (event, webhook, cron triggers) | waggledance nightly upkeep; `bee upkeep due`; `bee triggers` evaluate on read; bee-herding control loop | PARTIAL; no scheduler inside bee by decision | Local |
| Runners (cloud sandbox OS, image, setup) | Local worktrees only | NEW, out of scope | Inference |
| Webhooks (token, signature auth) | none | NEW, out of scope | Local |
| Skills (shared and per-worker `SKILL.md`) | Skillstation hub, `.claude/skills`, per-role skill loading | EXISTS | Local |
| Scorers (`scorer.md`: rubric body, labels with score, passingScore, samplingRate, target workers / stages / task) | `.bee/scorers/<id>.md`: labels, `passing_score`, `sampling_rate`, `scope: [code, test, docs]`, `insufficient_evidence` label; `bee scores`, `bee eval run` | EXISTS (snake_case keys; target is a role list, not workers or stages) | Local |
| Benchmarks (`suite.yaml` with configurations per worker model/harness; `tasks/*.yaml` with prompt, successCriteria, 40-hex startingRepoRefs) | `.bee/bench/tasks/<id>.md` (base, check, forbid, request body); `bee bench run --setups <model,...> --runs n`; `bee bench report` with spread | PARTIAL: no suite file, setups only change the model, `check` is a shell command (stronger than `successCriteria` prose), `forbid` is a contamination guard the spec does not have | Local / Upstream |

### Cross-cutting sweep

- Secrets: the spec stores secret names only. bee refuses to read secret-shaped files. Compatible. (Local: AGENTS.md rule; Upstream: SPEC.md 5.1)
- Network: spec `networkPolicy: {}` denies egress. bee has a worker_outward guard, not an egress policy. Different layer. (Local: knowledge concept `hook-runtime-the-worker-outward-guard`)
- Human gates: the spec gate is a pause with `when` prose. bee gates are recorded state with an audit row and a bypass switch. bee is stricter. (Local: `.bee/LEADER.md` boundaries)
- Inheritance: the spec has `workerDefaults` overridden per worker. bee has `team.<runtime>.<role>` with a fallback to `generation`. Similar. (Local: the status line "falling through to generation")

### Strengths of the spec

- One readable tree for the whole system. A reviewer sees how parts connect in a diff.
- A blueprint transition is prose that the foreman judges. This lets a small fix skip a spec stage without a lane table.
- The benchmark suite is a file, so a comparison is versioned and repeatable. bee passes setups on the command line.
- JSON Schemas give editor validation.

### Weaknesses of the spec

- It is v0.1 and one vendor maintains it. The provider and event names are runtime-defined, so two runtimes can read the same file in different ways.
- It has no proof contract. Nothing in it says a stage must show command output before it says "done". bee caps, verify strings and `bee test` cover this.
- A natural-language transition is not checkable. A foreman can skip a gate by judgment. bee doors refuse in code.
- A benchmark `successCriteria` is prose for a judge. A bee bench `check` is a command that must exit 0.
- No contamination guard on benchmark tasks. bee has `forbid`.

### Inference

- The spec and bee converge on the same model: one orchestrator, role workers, human gates, LLM scorers, replay benchmarks. bee is a local, proof-first variant. The spec is a cloud, config-first variant.
- A full port would trade bee doors (refusals in code) for prose transitions. That weakens the guarantees that the owner asked for in earlier features.

## Risks, Unknowns, Follow-Ups

- Unknown: whether Warp Factories will accept other runtimes in practice. The README says "custom runtimes", but no second runtime exists.
- Follow-up option 1 (small): `bee bench run --suite <file>` that reads a spec-shaped `suite.yaml` (name, configurations, tasks) and maps `configurations[].workers[].model` to bee setups.
- Follow-up option 2 (small): add an optional `stages` target to `.bee/scorers/*.md` that maps to bee lifecycle stages.
- Not recommended: a declarative blueprint file for bee. It conflicts with the fixed lifecycle and its CLI doors.

## Source Pack

- Local files read: `docs/history/research/warp-self-improving-factory-plan.md`, `docs/knowledge/areas/workflow-state/bench.md`, `docs/knowledge/areas/workflow-state/eval-upkeep.md`, `.bee/scorers/efficiency.md`.
- Upstream: `README.md`, `SPEC.md` section 5, `docs/benchmarks.md`, `docs/scorers.md`, `docs/workers.md` at a2e08ab.
- Docs pages checked: none beyond the repo.
