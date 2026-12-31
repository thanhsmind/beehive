---
name: bee-figure-it-out
description: >-
  Design an auditable playbook when no situation fits: a large migration, an ambitious multi-part change, or work a human reviews after stepping away. Scales rigor, keeps a decision trail. Use when the user types /bee-figure-it-out or says figure it out. Not for a task a situation fits.
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The judge and the fan-out workers go out through the vendored bee binary's dispatch door. Absent, the leader runs them inline and the account says so.
---

# Figure it out

When the task matches no situation, design one. The deliverable before any code is the workflow itself: a sequence of phases that scales rigor to the task, runs the scientific method, and leaves a decision trail a human can audit after stepping away.

Don't reinvent a situation you already have. A focused single-unit task that matches a situation in its class index routes there: `bee orient --class <class>` lists the situations. But a large or cross-cutting version of one (a migration across many call sites, an ambitious multi-part change), or work the user reviews after stepping away, belongs here even though a single-unit version would be a feature.

## Where each phase lands

- The definition of done, as a falsifiable predicate, goes into `CONTEXT.md` through `bee-shaping`.
- The designed phase list, which the human reviews, goes into `plan.md` through `bee-planning`, and `bee plan check` holds it.
- The decision trail goes through `bee-show-me-your-work`.

## Start

Open a todolist whose first item is to read the principles `bee orient --class <class>` lists for the task. Then add the phases below as todos.

## Phase A: Frame

Ground first, then commit. Don't start the run until you can state:

- The definition of done as a falsifiable predicate: prove it works (`bee-principle-prove-it-works`), on the real artifact, and "done well" has to be checkable.
- Scope, quantified: rough units and effort, plus the blockers grounding surfaced. Raise them before spending hours.
- The rigor level, biased high. One-way doors and high blast radius get more (`bee-blast-radius` sizes the radius); reversible low-stakes steps get less. Rigor is gates and artifacts, not "try harder".

Present the framing and tradeoffs before committing to a long run. Reversible work proceeds without waiting on the human (`bee-principle-never-block-on-the-human`), but a multi-hour run earns one checkpoint.

## Phase B: Design the workflow

Decompose into atomic, independently-landable units. Sequence riskiest-unknown-first. Scaffold and verification come before features (`bee-principle-foundational-thinking`).

- Build the verification harness before the work, with the baseline captured from the pre-change state, so the check reads as "old value vs new value".
- For one-way-door design decisions, run `bee-architect` and sketch the candidates yourself. Lanes open only when the owner asked, as `bee-hive/references/gates-and-delegation.md` ("Blind lanes and convergence") says. Skip it for mechanical work whose shape is already concrete. A second design round over a settled design is over-engineering: do the least that settles it.
- Decide what fans out. Parallelize only across genuine seams: workers that return a report go through `bee-fanout`, work that changes files runs as cells through `bee-swarming`, and each worker gets its own worktree or branch (`bee-principle-separate-before-serializing-shared-state`). Don't over-fan.

Then add the design's steps to the todolist as concrete items, after the Phase C entry and before Phase D. Run each under the Phase C loop discipline, and log its Phase D row as it lands, not at the end.

## Phase C: Run the loop

Each unit is an experiment: state the hypothesis, make the smallest change (`bee-principle-laziness-protocol`), measure against the predicate on the real artifact, keep it if it advanced, revert it if it didn't.
Verify each unit before starting the next instead of batching checks at the end (`bee-principle-sequence-verifiable-units`).

- Verify by inspecting the artifact, never a self-report. When something passes too easily, suspect the observation method before the system.
- Pair delegated work with a judge, dispatched as `bee dispatch prepare --runtime claude --kind reviewer --json`, and audit the delegates' artifacts yourself before trusting them. If a worker games the gate, reset and harden the contract. If the gate itself is wrong, fix the gate in its own change rather than routing around it.
- A verdict is VERIFIED, NOT VERIFIED, or INCONCLUSIVE. Inconclusive is not a pass. Don't hide a negative.

## Phase D: Keep the audit trail

Log the run via `bee-show-me-your-work`, with a row per decision and per unit. This work is usually ambitious enough to commit the trail: commit it when confidence has to be shown.

## Phase E: Verify and hand back

Check the whole against the Phase A predicate on the real product, not just the harness. Encode any recurring correction as a gate, a lint rule, a check, or a script (`bee-principle-encode-lessons-in-structure`).

## Reply

The playbook you designed, the rigor level and why, the decision-trail path, what's verified against the predicate, and what's still open.

## Handoff

Playbook run and reply delivered. Invoke bee-hive skill.
