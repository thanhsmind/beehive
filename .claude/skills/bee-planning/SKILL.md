---
name: bee-planning
description: >-
  Shape approved-scope work into an executable plan: lane, work shape, cells. Use when shaping has locked CONTEXT.md, or clear-scope work needs a lane and shape before execution (lên kế hoạch). Not for locking product decisions (bee-shaping) or running approved cells (bee-swarming).
metadata:
  version: '0.3'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: unavailable
      reason: Route, gate, and cell records are written through the vendored bee binary. The binary is vendored into the repo by onboarding; no Node runtime is involved.
---

# Planning — shape the work

Inputs: locked decisions in `docs/history/<feature>/CONTEXT.md`.
Craft: `.bee/expertise/planning.md`.

## Route

Classify before reading deeply — the request text plus at most two targeted
reads. Count risk flags, never vibe it:

> auth · authorization · data model · audit/security · external systems ·
> public contracts · cross-platform · changes behavior an existing test
> asserts · weakening, deleting, or replacing existing proof · multi-domain

A covered bugfix keeping tests green and adding one scores 0 on the last two.
File caps count product files only — never `.bee/**`, `docs/**`, or plans.

| Lane | Trigger |
|---|---|
| `docs` | all touched files are knowledge, not runtime → write, format-check, capture — no plan, cells, or gates |
| `tiny` | 0–1 flags, one hand-authored file (mechanical companions such as a version bump or regen output do not count), no existing test rewritten, one cheap proof |
| `small` | 0–1 flags, ≤3 product files, no gray areas |
| `standard` | 2–3 flags, or story-sized behavior |
| `high-risk` | 4+ flags or any hard-gate flag (auth, authz, data loss, audit/security, external provider, validation removal) |
| `spike` | one yes/no proof decides whether the plan is real — only for migration, security, an external side effect, or no in-repo precedent |

Size from the whole blast radius (tests to update, docs, manifests, proof runs), never from the core edit. A second hand-authored file of any kind, a doc beside code included, is small.

Record: a code-touching route opens its feature from main with `bee feature start --feature <slug> --class <c> --lane <l> [--flags <a,b>] --files <n>`, then opens the session in the worktree it prints (rule: agents-worktree-first). Work that stays in main (docs lane, a solo tiny fix)
records the route alone: `bee route --set --class <c> --lane <l> [--flags
<a,b>] --files <n>`. Re-route upward with `bee route --set` on new evidence
any time, de-escalate only on cited evidence.
Paths set a floor: bee ships rows for migrations, SQL schema and
release/publish workflows, and a repo adds rows under `rigor_floor` in
`.bee/config.json` — a row raises a floor, never lowers it. `bee cells add`
and `bee cells update` refuse a cell below its floor with `RIGOR_FLOOR`;
the remedy is to raise the route, never to drop the file.
That same step cites the matched situation file
`skills/bee-planning/playbooks/<class>/<situation>.md` into plan.md — the
class index only for a class with no situations — by name and anchor
(`references/cells.md` ("Playbooks")), never by copying its
steps.
Code truth changes only in the feature worktree, the
user tests at staging once the slice is ready, and main receives the branch
only after its uat gate.

## Research

Reading scales with the lane: tiny keeps its two targeted reads; small adds
`CONTEXT.md` and recent decisions; standard/high-risk add area truth, critical
patterns, decisions, and prior learnings — precedent beats research. Research runs
`bee knowledge pack --feature <feature> --stage planning`, and load-bearing claims
anchor into the pack's code paths where they apply. Remove uncertainty at the
lowest cost: cite a pattern or verify one fact; unfamiliar territory or competing
approaches dispatch `bee-researching`, findings merged in.
Start from CONTEXT.md's `## Read set`: a cell's `read_first` cites paths from
it first, and the plan's `## Discovery` extends it with what planning read.
When `.bee/verify/verify-app/features/` maps the ask, read the ONE matching
feature file: its "How to get to it" seeds the cell file lists, its
"Gotchas" seed the risk map, and its `json bee-map` block names the behaviors,
checks and costs. `bee orient` names the stale behaviors; judge a stale page
against the code. Use the feature map action that bee returns: `bee cells add`
prints it for each cell. In a code cell, put `map` with the page, the behaviors,
their entry lines and the cheapest check, when you know them. With no matching
page, bee drafts one from the cell. Ask the user only for a real decision. A
change that removes or weakens an expectation goes in `map.decided` of the cell.

**One reality touch per novel surface, every lane, before the gate.** A
surface the plan leans on and nobody here has opened yet gets touched once,
cheaply: open the real file at the real line, or run the real path and keep
the output. Existence is not evidence — that a file, flag, or table is named
somewhere proves nothing about what it holds. Record the touch where the lane
keeps its evidence: `## Discovery` and the claims table in plan.md
(`references/plan-artifact.md` ("The load-bearing claims table")), the
gate message itself on `tiny`/`small`. A touch that contradicts the draft is
the cheapest finding of the whole feature.

## Shape

Draft the smallest honest shape — the smallest that still covers what the
work endangers (decomposition, walking skeleton, dependency thinking:
`.bee/expertise/planning.md`). Every locked decision lands in it, cited. By lane:

| Lane | Shape |
|---|---|
| `tiny` | one cell, plus its tester cell when it touches code — the cell is the micro-plan |
| `small` | logged scoping synthesis + 1–3 cells; `plan.md` only on request |
| `standard`/`high-risk` | `docs/history/<feature>/plan.md` — `references/plan-artifact.md` ("Artifact: plan.md", "Phase plan vs epic map") |

The leader names the skills of each cell when the cell is drafted, in the cell field
`skills` (`references/cells.md` ("Cell quality rules")). Read the list that
`bee orient --class <class>` prints. Choose by the work of the cell, not by the
class alone. Add a skill that is not in that list only when the cell needs it.

Once drafted, the SMALLER PATH check — every lane, one inline question, one
line of evidence: *is there a cheaper shape that still honors every locked
decision?* FAIL → redraft. That inline check is the ONE home for the SMALLER
PATH question — the `hat-alternatives` seat cites it, never copies it.
Standard/high-risk add the hat wave before the gate: the plan-step wave IS
the plan check now (procedure home:
`bee-hive/references/gates-and-delegation.md` ("Hat wave"); what planning
consumes: `references/plan-artifact.md` ("Plan check — the hat wave")).
When new code has an open shape on standard or high-risk work — several
whole shapes viable and no pattern in the repo to copy — load
`references/design-sketch.md` before the gate; the sketch lands in the plan,
and the hat wave still runs as the plan check.

## Gate

Before the question, on a lane: `bee state plan-conflicts derive`, then one
`bee state plan-conflicts verdict` per candidate — the gate refuses an
execution approval while any candidate is unverdicted or the review is stale
by `plan_rev` (see `docs/knowledge/areas/workflow-state/gates.md` R138).

**Pre-flight the claims table yourself, before you present anything.** Run `bee plan check`
first: it checks sections, the cited playbook, D-number coverage and read-row
evidence, and exits 10 with findings; fix them before the question. `bee plan check` also validates the cell packet, pairing included. The
leader walks the same checklist the binary runs: the `## Load-bearing claims`
table exists, every row carries label, anchor, and evidence, every label is
`read`/`ran`/`guessed`, no row is still `guessed`, and no load-bearing claim
sits only in the prose. Fix what the walk finds — upgrade the label with a
real read or run, or move the claim to `## Open Questions`. The mechanical
refusal is the net under that walk, never the way you find out: a gate that
refuses after the human already said yes spends their approval on your
homework.

Standard/high-risk: run `bee gate --preview` first to parse the cell packet from `plan.md`, validate required execution fields (`action`, `files`, `read_first`, `must_haves`, `verify`), and record the preview hash. Shape approval refuses without a fresh preview matching `plan.md`. Open with the plan's `## Summary`, then the "you see"
line of each cells-preview row — never the full preview table. Then say why
this size and the cost if the shape is wrong, link the plan, and ask verbatim:
"Work shape is ready. Approve before current-work preparation?" and stop. On
approval, `bee gate --name shape --approved true`; `plan.md` freezes —
a stamp may follow, a content edit may not.

Tiny/small merge shape and execution: draft the cell(s), run `bee gate --preview` (or include valid preview packets), preview them in the
gate message — never persist-then-preview — then ask: "Work shape + execution:
I'm about to do [X] via [Y], verified by [Z]. Approve?" One yes records both
(`bee gate --merge --approved true`); cells persist only after it —
full protocol: `references/cells.md` ("Tiny/small merged gate").

## Prep

After approval only: current-slice cells, walked through pre-flight and a
clean `--dry-run` before the one batched `bee cells add --stdin` call —
later slices keep one-line headlines, not cells
(`references/cells.md` ("Pre-flight before cells add", "Cell
quality rules")). A user-visible surface makes slice 1 a walking skeleton:
end-to-end, real behavior, no stubs.

Prep adds a final `role: writer` consolidation cell to every code-touching
standard or high-risk feature, depending on every other cell, whose action runs
`bee knowledge consolidate --feature <feature>`, writes the deduped knowledge
and `docs/history/<feature>/delivery.md`, and whose verify is
`.bee/bin/bee knowledge check` (`references/plan-artifact.md` ("Consolidation cell shape (role: writer)")).

For each acceptance criterion, name the outcome that the user sees, the
feature and entry points, the behavior id, what quick shows, what waits for
affected and the forbidden side effect. A cell `verify` is a cheap check, never
an end-to-end run or a full suite by default
(`.bee/expertise/behavior-acceptance.md`, "Three times to verify"). Start
from the matching feature page and include the affected consumers of shared
code. Identify the existing checks first: what each proves and what stays
open. A project rule that asks for unit tests or a TDD flow is binding.
Before the work is accepted, reconcile the plan with the actual diff. Do not
reopen a settled guess without new evidence or a relevant scope change
(`.bee/expertise/behavior-acceptance.md`, "Which risks count").

A cell that writes tests against an interface cites that interface's contract
decision by its STORE id in `cell.decisions` — cite the contract decision even
where the trap cannot see it, such as a `code`-role cell adding an inline test
module to a source file it already touches (`docs/knowledge/areas/workflow-state/dispatch.md`).

Each feature with code gets one light tester cell: a `role: test` cell that
depends on each code cell, dispatched after the implementers cap, to a worker
that shares no context with them (the Tester contract in `bee-swarming`). It
runs the affected duties on the committed candidate, tests the affected code only, does not break the code on purpose and never
runs the full suite. The implementer owns only the existing test edits its
change forces. The tester proves the result: it names the existing checks
first, what each proves and what stays open, and adds only for a material
gap (`.bee/expertise/tests.md`). No lane skips the tester, `tiny`
included, also when no file changes. A docs-only cell gets a second cell for
its parity and pointer checks instead of a tester. The agent owns test scope (rule: agents-proof-at-cap) —
scoping detail in `references/cells.md` ("Test scoping"). Test and design cells
run on their role model. Small design, such as polish and tiny UI fixes, stays
on the design role. A hard test cell or a substantial design cell is marked with
`bee cells escalate` at plan time. Then
`bee state set --owner planning --phase swarming --next-action "Invoke bee-swarming."`

With `acceptance.mode` `observe` or `enforce`, a Verifier locks the acceptance
plan before the code, and the tester works from it (`.bee/expertise/behavior-acceptance.md`).

## Scope integrity

When the shape cannot fit the budget, never quietly shrink a locked decision
or drop a must-have. Answer SPLIT RECOMMENDED — slice boundaries honoring
every decision, the user choosing what waits; a cheaper swap needs a supersede.
Scope that moves out of the plan into the backlog goes through `bee backlog
pbi add --brief-file <draft>`, its cost paragraph naming why it moved and what
waiting costs (`docs/knowledge/areas/decision-memory/owner-brief-contract.md`).

## Headless

`bee-hive` ("Headless") governs; planning's run drafts the shape and stops
at the gate — never self-approved.

## Hard rules

- Locked decisions are cited, never reinterpreted (.bee/LEADER.md), never scope-reduced.
- No cells, no prep artifacts, before the gate is approved.
- Current slice only — a future-slice cell does not exist yet.
- Scope gaps go back to `bee-shaping`; the finished shape only to `bee-swarming`.

## References

| File | When to load |
|---|---|
| `references/cells.md` | every lane: playbooks, cell quality rules + example JSON, pre-flight, test scoping, greenfield init lane, tiny/small merged gate |
| `references/plan-artifact.md` | standard/high-risk: plan.md/approach.md templates, claims table, phase vs epic, consolidation cell, hat-wave consumption |
| `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` ("Principle homes") | The routed principles for this class, and what each one's spoken line is |
| `references/edge-dimensions.md` | 12 edge-case dimensions — high-risk/hard-gate test matrix only; standard and below use the triad |
| `.bee/expertise/planning.md`, `.bee/expertise/tests.md` | Decomposition, walking skeleton, smaller path, cold pickup; coverage judgment, case selection, red-first |
| `.bee/expertise/INDEX.md` | The work is domain-shaped — data and migrations, a contract callers depend on, a trust boundary, a rollout, a speed budget, a surface people use: route from the index for the ordering and reversibility constraints before slicing |
