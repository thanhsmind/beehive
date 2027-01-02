---
type: bee.area
title: Doctrine Layer — per-task route, tester pairing and proof floors
description: "Why the leader routes the task in hand instead of a stored lane route, why a code cell is never certified by its own writer and why the risk of the final change, not the lane label, owes the separate tester ( close and merge refusal, docs checker), and how the proof floor per class stops a too-narrow proof from reading green."
tags: [doctrine-layer, routing, tester, proof-floor, principles]
timestamp: 2027-01-02
bee:
  id: doctrine-layer-per-task-route-tester-pairing-and-proof-floors
  lifecycle: active
  areas: [doctrine-layer]
  required_context: [areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md]
  decisions: ["per-task-router D1-D5 (docs/history/per-task-router/CONTEXT.md, 2026-11-14)", "per-task-router planning choices after the hat wave (docs/history/per-task-router/reports/hat-wave.md)", deep-verify-stage D4, "harness-v32 D9, D10, D13 (docs/history/harness-v32/CONTEXT.md)", "feature-map-dev D4, D11, D13, D14, D15 (docs/history/feature-map-dev/CONTEXT.md)", "risk-owned-verification D3, D4, D5 (docs/history/risk-owned-verification/CONTEXT.md)"]
  sources: [docs/history/feature-map-dev/CONTEXT.md, docs/history/per-task-router/CONTEXT.md, docs/history/per-task-router/plan.md, docs/history/per-task-router/reports/hat-wave.md, docs/history/per-task-router/delivery.md]
  authoritative_for: "doctrine-layer: per-task route, tester pairing and proof floors"
  anchors: [packages/bee-rs/crates/bee/src/principles.rs, packages/bee-rs/crates/bee/src/situations.rs, packages/bee-rs/crates/bee/src/verbs/plan_group.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs, packages/bee-rs/crates/bee/src/verbs/status_full/orient.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs, packages/bee-rs/crates/bee/src/verbs/cells/proof.rs, packages/bee-rs/crates/bee/src/verbs/cells/check_duty.rs, packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs, packages/bee-rs/crates/bee/src/verbs/reviews.rs, packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs, packages/bee/LEADER.md, packages/bee/prompts/worker-cell.md, packages/bee/prompts/reviewer.md, packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs, skills/bee-planning/SKILL.md, skills/bee-swarming/SKILL.md, skills/bee-swarming/references/execute.md]
---

# Doctrine Layer — per-task route, tester pairing and proof floors

Read when: a session shows a hint line instead of a Route and principles, a worker prompt has or lacks a Principles block or a role rule, a tester caps with no new test file, a cap is refused for its proof kind or a missing principle answer, or `bee close` or merge names a code cell with no capped tester.

## Purpose

Three failures shared one root: the code writer chose its own proof, and the session inherited a route it never chose. A fresh unbound session fell back to the default state record, so a research task got a bugfix route's principles. A code cell capped itself on the narrowest proof it picked. The feature moves routing to the task in hand and moves certification to a second worker.

## Behaviors & Operations

**The per-task route.** The leader classifies the task in front of it and loads that class's playbook and principles; the lane record's stored route is not the source. The preamble prints Route and principles only when the route belongs to the session, meaning the session is bound by either bind path, or the repo has no lane records. Otherwise it prints one hint line naming `bee orient --class <c>`. That flag prints the playbook path and the class principles and writes nothing. The ownership test lives in one helper so the preamble and `bee orient` cannot disagree. The leader's todo list opens with the playbook steps; a skipped step stays with `skip:` and its reason.

**The plan's playbook citation.** `bee plan check` reads the routed class's situations through `situations.rs`: when the class lists any, the plan must cite one listed `playbooks/<class>/<name>.md` and the bare class index no longer passes; a class listing none keeps the index rule. With no class known, `playbooks/<class>/<name>.md` counts as a citation too.

**The tester pairing.** The implementer writes the code; a separate dispatched tester, with no shared context, verifies it. It reuses the proof that exists and adds only for a material gap, so a tester can finish with no file change. The reason: a standing order to add the missing tests made test files when the proof already existed (harness-v32 D9). Who owes the separate tester is in **Which change owes the tester** below. An inline cap on a code cell is refused in every lane. In a lane that owes the pair, a cell whose files are all `.md` or under `docs/` needs no tester; a second worker runs its parity and pointer checks. `bee cells add` stamps the cell and only warns when no dependent tester exists. Close and merge, through the one shared proof door, refuse a stamped cell without a capped tester or checker. A cell with no stamp is exempt, so work started before the rule still closes. An implementer owns the existing test edits its change forces; any new proof file is the tester's.

**Which change owes the tester.** The risk of the final change owes it, not the lane label (risk-owned-verification D3): the `standard` label opened testers for small reversible work, while a small lane could change a guard with none. The order of the duty is the contract `rov-duty` in `docs/history/risk-owned-verification/CONTEXT.md`, and `check_duty.rs` is its one home. Two choices in it are not obvious. An unreadable diff owes the check in every lane, so a project with no git history owes it too: missing data never proves low risk. The own files of a cell alone decide whether it has a file, because otherwise a reader with no file would owe another reader without end. No configuration lowers the duty; a config row only adds a protected path. A protected path in the worktree diff that no capped product cell names blocks the feature itself, once the feature has a stamped cell: a rule inside the duty of one cell let it through when no capped cell named a file, and a reader that names the path cannot answer for the change.

**Cells made before this rule** carry no `check_rule` and keep the lane rule: the stricter of the cell's lane and its feature's lane, with `tiny`, `small`, `docs` and `spike` relieved only when the merge door holds a test record (two-stops D1, D2, D5).

**The merge door relieves only what it can prove.** The door must ask for a record on the files the cap recorded: with no `commands.test`, or with files the door passes unasked (bookkeeping paths without a `test_impact` map, or a change that selects no test), nothing holds the proof. The cell commit must also reach main through `bee worktree merge`. A commit already on the branch of the main checkout counts only when it landed that way; a commit not yet there counts while the feature has a granted worktree. A test of the grant alone was wrong twice: a merge with cleanup removes the grant before `bee close` runs and refused every merged small feature, and code committed straight on main passed with neither record nor tester (ts-1). The plan check has no cell record and no final diff, so it refuses only a duty it can already know and notes the rest. Before the worktree exists, `cells add` prints a note instead of the warning, because a warning there made leaders add a tester the normal path does not need. `--full-suite-waiver` skips the test record only, so a small feature merged with it has neither record nor tester; the audit row is what remains.

**A red tester.** A tester never edits product code. On a defect it returns `[BLOCKED]` with the red output; the leader reopens the implementer cell and dispatches a fresh implementer whose prompt carries the tester's block as a prior round.

**Principles in the worker prompt, and the cap.** `bee dispatch prepare` puts the principles of the cell's route class into the worker prompt, and the cap records an optional answer on the native and herded paths alike. This concept owns neither rule. What the block holds and how a cell gets its arm: [router triage and the duplication boundary](router-triage-and-the-agents-md-duplication-boundary.md), Pointers, `prepare.rs`. What the cap does with an answer: [completion teeth](../workflow-state/cells-completion-judge-and-archive.md#the-cap-records-principle-answers-and-meets-a-proof-floor-per-task-router-2026-11-14).

**Proof floors.** The cap refuses a proof line weaker than the floor of its cell. One Rust table holds the floors and the playbooks point to it. Only a test-role cell takes the floor of its route class. A code cell with files floors at unit proof in every class, so in a bug fix the cap does not ask the implementer for red-first. It asks the tester for `green:red-first`, or for live proof with an evidence file, because the tester has no build on which to show the red (harness-v32 D13). The cap and the settle line of `bee herding run` read this rule from one function, `proof_clears_floor`. Docs-only cells floor at static proof. Find the current rows in `class_proof_floor` and `cell_proof_floor`.

**What DEV proves and what waits for the tester.** The implementer observes the changed part by the cheapest real operation and compares the values and the old output. It runs costly proof only when a project rule or the user asks now. The tester works before the merge on the committed candidate. The reason: orders for a fast drive or an end-to-end run after each change made DEV pay for proof that a small change does not need. Rejected: a list of bans beside the old orders; the old sentences are replaced at their source.

## Business Rules

- A code cell never certifies itself; this has no lane exemption (D1, D3).
- Implementer first, tester second, never the reverse (D2).
- One light tester serves one feature: one `role: test` cell that depends on each code cell (deep-verify-stage D4). It tests the affected code only and adds proof only for a material gap. It does not run the full suite, because the deep run owns that work (concept `workflow-state-deep-verify`). The reason is cost: testers took about half of the cell time of a feature.
- The `Check limits` of the worker prompt stand above the cell's action, a brief outside the cell, a reopen reason and the worker's own ideas. A wider check needs the quoted words of the user, the PRD, a mandatory project rule or CI. The reason: the prompt called the cell authoritative, so an order of the leader won over the rule below it, and one installer test ran six rounds (cell cni-2, 2026-12-26). The prompts give no list of forbidden checks, because such a list suggests them.
- The ground of a blocking finding binds the tester and the leader, not only the reviewer: a reopen or a new repair cell names the broken criterion, the credible path with its effect, or the exposed safety boundary. The reason: the rule stood only in the review texts, each tester was told to reject every confirmed failure, and the leader answered with a new repair cell and an order to break it again, six rounds in a row (cells snav-6 and snav-22 to snav-26, 2026-12-27).
- The `Check` line of a principle asks for a reading, never for a set of runs, because dispatch puts the principles into worker prompts and workers do what the line says: testers broke copies of the product and named a principle as the reason (cells cni-2 and afm-9, 2026-12-26). A multi-PR plan has one box for each criterion, not a fixed number of live lanes.
- The trigger index in `LEADER.md` points to the skill that owns a situation and never restates it.

- `bee orient --class` lists a class's situations from the class index's `## Situations` section through `situations.rs`, the one reader; the repo file wins, a compiled-in copy answers when the tree is absent, and a malformed line is skipped, never an error.
## Rejected options

<!-- bee:not-a-deferral: a record or description of work already done, never a promise to act -->
- A keyword classifier in Rust for the task class: it guesses wrong silently, and the leader's own classification is the signal.
- Floors written only in the playbooks: host repos do not carry skill files at a fixed path the cap could read.
- Refusing the pairing at `cells add`: breaks every fixture and every later single fix cell; close and merge already share one door.
- A same-worker identity check between implementer and tester: each cell is its own dispatch and under herding the leader caps both, so it fires falsely.
- Gating Route on a lane source alone: hides the route for a session bound through `session_binding` and for every lane-less repo.
<!-- /bee:not-a-deferral -->

## Cap refuses a self-reported, zero-test or open-P1 proof (verify-results D7)

Read when: a code cell's cap is refused with "self-reported proof", "0 tests run" or "open P1 review finding".

- The cap door (`code_cap_refusal`, wired in `cap_cell_from_flags` before the verify-match check) applies to a code cell only: role code, or files that are not all docs. Docs-only cells keep the floor rules above.
- "Runnable" is a guess-level heuristic: the first word of the command must not be a prose word (n/a, self, manual, looks, ok...). A real executable named like a prose word would be refused; the fix is a path or wrapper.
- Zero tests is read from the proof text only, because the cap never runs the command. When the text carries libtest `test result:` markers anywhere in it (the cap passes one string `<cmd> — <class> — <output>`, so the first result is often inline, not at a line start), the sum of passed and failed across all of them decides, so a doc-test target that ran 0 tests beside a target that ran real ones caps. Without those lines the phrases "0 passed" and "running 0 tests" decide, and they need a non-digit before the 0, so "10 passed" is accepted.
- A proof text with a `test result:` that says FAILED or a failed count above 0 is refused under the same rule slot as zero tests (a new rule name would change the replay report's `by_rule` keys); passed counts alone never offset a failure.
- An open P1 links to the cell through the finding's own `cell` field, or, when the finding has no `cell` field, through the review store's own coverage test (`session_covers_candidate` in reviews.rs, reused so the cap and the store agree): a `cell` entry naming it, or a `feature` entry naming its feature, in the session's `included` scope, unless the cell is in `excluded`: `bee reviews record --kind finding` never sets the field, so the field alone missed real review data. A finding is closed by status resolved/closed/fixed or a `p1_resolutions` row naming it with a cell. A first version matched `cell` entries only and missed feature-scoped sessions. Rejected: matching by any session feature without the store's rule, which refused unrelated cells.

## Pointers

- Principle homes and the duplication boundary: `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`.
- How a worker asks for advice on a red test: `areas/advisor-protocol/consult-loop.md`.
- Why the trigger index had to ride with the always-loaded layer: `patterns/20260713-promote-an-order-to-the-always-loaded-layer.md`.
- The hat wave that shaped these choices: `docs/history/per-task-router/reports/hat-wave.md`.
