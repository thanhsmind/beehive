# Stage: planning (`bee-planning`)

**Purpose** — Turn locked `CONTEXT.md` decisions into the *smallest honest*
execution path: the lane, the approach, the work shape, and — after approval — the
current-slice cells.

**When it runs** — After exploring locks `CONTEXT.md` (Gate 1 approved), or directly
for a clear-scope task ("just fix this"). The route runs **first**, before reading
deeply.

## Inputs
- `CONTEXT.md`, critical patterns, recent decisions.
- The `docs/knowledge/` bundle (or `docs/specs/`), `docs/history/learnings/`.
- `bee orient` / `bee status --json`, the current cells list.
- Reading scales with the lane: tiny keeps two targeted reads; small adds
  `CONTEXT.md` and recent decisions; standard/high-risk add area truth, critical
  patterns, and prior learnings. Precedent beats research; unfamiliar territory or
  competing approaches dispatch `bee-researching`.

## Outputs
- A recorded route: `bee route --set --class <c> --lane <l> --flags <f> --files <n>`.
- The feature worktree for any code-touching route — `bee worktree new --feature
  <slug>`, session opened there. `docs` and a solo `tiny` stay in main.
- `plan.md` (standard/high-risk — **frozen at Gate 2**); opt-in for small; none for
  tiny/spike (the cell is the micro-plan).
- `implement-plan.md`, when the lane earns one — the single document the human and
  the agent review at this gate. It is rendered by the **Brief** move of
  `bee-shaping`, not by planning itself: full template for standard/high-risk, a
  ~15-line mini-brief for small, none below. Brief *projects* from `plan.md`,
  `CONTEXT.md`, and the cells; feedback lands on those truth artifacts first and the
  brief re-renders — never the brief alone. See
  [exploring](exploring.md), which owns the move.
- Optional `discovery.md` / `approach.md`; a logged scoping-synthesis decision
  (small lane).
- After approval only: current-slice [cells](../register.md#beecellsfeature-njson),
  in **one batched `bee cells add --stdin` call** — later slices keep one-line
  headlines, not cells.

## Gate
**Gate 2** — "Work shape is ready. Approve before current-work preparation?"
The old standalone execution gate is folded into it: Gate 2 covers execution too, approved
via `bee gate --merge` (flips `approved_gates.shape` and
`approved_gates.execution` in one call). Tiny/small ask it as the **merged** gate —
"Work shape + execution: I'm about to do X via Y, verified by Z. Approve?" — with
the cells *previewed in the gate message*, never persisted-then-previewed. No
source edits happen until `approved_gates.execution` is true.

## State touched
[`bee route --set`](../register.md#beestatejson), `bee worktree new`,
[`cells add --stdin`](../register.md#beecellsfeature-njson),
`bee gate --name shape` / `--merge`,
[`decisions log`](../register.md#beedecisionsjsonl) (scoping synthesis),
`state set --owner planning --phase swarming`.

## Key rules
- **The route is mechanical flag-counting**, and it runs first. Re-route upward on
  new evidence at any time; de-escalate only on cited evidence — and the demotion is
  validated, not trusted: `high-risk` never demotes, a hard-gate flag never demotes,
  and a feature demotes at most once, ever.
- **The SMALLER PATH check runs in every lane** — one inline question, one line of
  evidence: is there a cheaper shape that still honors every locked decision? FAIL
  → redraft. Big, vague, or high-risk features add the **hat wave** before the
  gate — the plan-step consult, once per feature: fixed advisor perspectives
  (`hat-facts-gaps`, `hat-alternatives`, `hat-user-impact`; high-risk adds
  `hat-risks` and `hat-value`) dispatched `--kind advisor`, synthesized by the
  leader. Its synthesis IS the plan check and the high-risk gate's advisor
  consult, recorded with `bee state advisor-ref record` once `plan.md` is
  gate-ready. It replaced the old review wave. Procedure home:
  `skills/bee-hive/references/gates-and-delegation.md` ("Hat wave").
- **`plan.md` carries a load-bearing claims table** — every claim the plan rests
  on, labeled `read` / `ran` / `guessed`, with a `path:line` or command anchor
  and verbatim evidence. One **reality touch** per novel surface before the gate:
  read the real data or run the real command. The gate has teeth here:
  `bee gate --name shape` / `--merge` refuses while the table is missing,
  malformed, or still holds a `guessed` row.
- **Once approved, `plan.md` is frozen** — a stamp may follow, a content edit may
  not. The next slice is shaped as new work; an approved plan is never reopened. The
  write guard enforces it: an edit to `docs/history/<feature>/plan.md` is denied once
  that feature's shape gate is approved, whoever is editing.
- **Cells only for the current slice** — a future-slice cell does not exist yet.
- **Every cell names the job it is.** `role` is required (`bee cells add` refuses
  without it) and it is the cell's sole model selector: the JOB the work is, never
  how expensive the work is. `code`, `read`, `test`, `docs`, `review`, `design` are
  the recommended words, guidance only — **any non-empty name is legal**, because
  bee checks presence and shape, never membership, and a name nothing configures
  still runs (the dispatch falls through to the next name it asked for and warns —
  silent only for `code` or `read` on a runtime that configures neither, the
  pre-roles window).
  Cost is a separate lever the orchestrator pulls at dispatch, not a role:
  `bee cells escalate --id <id>` puts a cell on the session model.
- **A user-visible surface makes slice 1 a walking skeleton** — end to end, real
  behavior, no stubs.
- **A test-writing cell cites the contract it tests.** A cell whose `files` name
  a test path (or whose `role` is `test`) must cite a store decision tagged
  `contract:<name>` in its `decisions` list — the claim door refuses
  `CONTRACT_UNCITED` otherwise, and refuses `CONTRACT_RETIRED` /
  `CONTRACT_UNSETTLED` when the cited contract is superseded or still carries an
  open trigger.
- **Proof of behavior, existing checks first.** For each criterion the plan
  names the outcome that the user sees, the feature and entry points, the
  behavior id, what quick shows, what waits for affected and the forbidden
  side effect. Start from the matching feature page
  and include the affected consumers of shared code. Say what each existing
  check proves and what stays open (`.bee/expertise/tests.md`). Each feature
  with code has one independent tester cell, also when no file changes; it
  adds only for a material gap. A project rule that asks for unit tests or a
  TDD flow is binding. Each cap records its own proof line
  `<command> — <result> — <scope reason>`; `bee close` and `bee worktree merge`
  check that recorded proof and run nothing themselves. CI runs the declared
  command on every push — the one deterministic net.
- **Reconcile and do not reopen.** Before the work is accepted, compare the
  plan with the actual diff. A settled guess opens again only on new evidence
  or a relevant scope change (`.bee/expertise/behavior-acceptance.md`, "Which
  risks count").
- **Scope integrity**: when the shape will not fit the budget, never quietly shrink
  a locked decision or drop a must-have. Answer SPLIT RECOMMENDED and let the user
  choose what waits; a cheaper swap needs a supersede.
- Stop at Gate 2; no cells, no prep artifacts, before approval.

## Source
`skills/bee-planning/SKILL.md` + `references/{cells, plan-artifact, edge-dimensions}.md`;
craft in `.bee/expertise/planning.md` and `.bee/expertise/tests.md`
