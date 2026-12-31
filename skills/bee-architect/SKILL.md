---
name: bee-architect
description: >-
  Sketch types, signatures and module structure before code, design it twice (lanes on owner ask), then fill in the chosen sketch. Use when the user types /bee-architect or asks to architect or design non-trivial work. Not for cell planning (bee-planning) or locking decisions (bee-shaping).
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The design lanes go out through the vendored bee binary's dispatch door and the dossier check is its blind verb. Absent, the leader sketches both candidates itself and the account says so.
---

# Architect

Design before implementing. Sketch types, function signatures, class shapes and module boundaries with `not implemented` bodies and pseudocode.

## Start

Open a task list with one entry per phase before starting.

1. Ground
2. Sketch
3. Agree
4. Implement
5. Scrap

## Phase A: Ground the problem

Build a real mental model of every system the new code touches. Run `bee-how` over the relevant subsystems. When existing structure is the constraint, or the design must push back on it, read the traced path for where the current shape resists the new one.

Naming a file is not grounding: produce the traced model `bee-how` prescribes. If the design redefines ownership or layering, also run `bee-why` on the existing shape, and treat the recorded rationale as a constraint.

Skip Phase A only when the work is greenfield with no surrounding system to integrate.

## Phase B: Sketch

When the owner asked for lanes, fan the design out to blind lanes, with the task and the Phase A grounding artifacts as the lanes' read diet. The procedure is the one in `bee-hive/references/gates-and-delegation.md`, section "Blind lanes and convergence". It is the only fan-out mechanism here; never invent a second one.

- When the user invoked this skill, that is the order to open lanes; log the reason with `bee decisions log` at open time. When a playbook or another skill reached it, open no lane unless the owner asked. Write the two candidates yourself, one after the other, the second as a deliberate break from the first.
- Frame first. Write the rubric into the dossier before any lane runs: one gradeable criterion per screen in `references/design-red-flags.md`, plus interface depth and caller usage.
- One brief, the same bytes for every lane: the task, the grounding artifacts by path, and `references/runner-prompt.md` as the discipline each lane applies. A lane answers with one design package shaped per `references/rationale-template.md`.
- Lane runners go out as `bee dispatch prepare --runtime claude --kind advisor --role lane-1 --json`, then `--role lane-2`, and `--role lane-3` for a third. Use the payload it returns exactly as it returns it. Never pick a model or a subagent type by hand: each lane's model comes from the `lane-1` to `lane-3` roles of the bee team table, so a different model per lane is a team setting.
- Design it twice. Require at least two structurally distinct candidates before synthesis, even when the first looks sufficient: whole-shape alternatives, never point fixes inside one shape (`bee-principle-exhaust-the-design-space`).
- Screen every candidate against `references/design-red-flags.md` before synthesis, and revise or reject a flagged shape.
- Compare viable candidates on interface depth. Prefer the design that hides more complexity behind a smaller, simpler public surface.
- Converge the way the procedure says: base, grafts, a dossier at `docs/history/<feature>/blind/<run-id>.md`, and `bee blind check --dossier <path>` green before `bee decisions log`.

## Phase C: Agree (opt-in)

Default: proceed directly to implementation with the synthesized design. No human checkpoint.

Opt in to a checkpoint when the invoker explicitly asks: "/bee-architect with checkpoint", "stop and show me before implementing", or similar. Then surface the synthesized design and pause for sign-off. An unattended run never opts in.

The synthesis can ship as its own commit either way (scaffold-first, `bee-principle-foundational-thinking`). Planned, scoped breakage during fill-in is fine: the outcome is what is held fixed, not every intermediate state (`bee-principle-outcome-oriented-execution`). Before implementing, the leader presses on the sketch alone, one time, with the hardest objection, and answers it in the rationale. `bee-interrogate` runs over the sketch only when the owner asks.

If the human pushes back on the shape, in a checkpoint or after the fact, treat that as Phase A evidence. Re-ground and re-run Phase B before writing more code.

## Phase D: Implement against the sketch

The synthesized sketch is the contract: replace `not implemented` bodies and pseudocode with code. When the work runs as cells, each cell's action names the part of the sketch it fills and the contract it must keep (`bee-principle-lock-the-contract`).

Surface each deviation from the sketch; do not bolt it on. If a function needs a parameter the sketch did not anticipate, ask whether the sketch was wrong, the requirement was missed, or the implementation is overreaching.

## Phase E: Scrap when the architecture is wrong

If implementation keeps producing friction the sketch cannot absorb, throw the sketch out. Do not bolt fixes onto a wrong design: redesign from first principles (`bee-principle-redesign-from-first-principles`), and fix the root cause instead of the symptom it shows (`bee-principle-crash-site-versus-fault-site`).

The signal is a pattern, not single instances. Tells:

- The same shape of workaround appearing repeatedly across unrelated code.
- Multiple unrelated edge cases that all need special-case branches.
- Types that need escape hatches (`any`, casts, optional fields always set in practice) to compile.
- The "we need a lock" reflex when the sketch said the state was not shared.
- Callers having to know the abstraction's internal rules to use it.
- Two or more independent Phase D deviations of the same shape across the implementation.

A few edge cases do not condemn an architecture, and complexity in the data is not complexity in the design. When a second fix fails the same check, apply `bee-principle-attack-the-premise`.

When you scrap:

1. Re-run `bee-how` over what has been built. Feed the implementation lessons into the new design as inputs.
2. Redesign as if the new constraints had been day-one assumptions.
3. Subtract before adding (`bee-principle-subtract-before-you-add`). The new sketch should be smaller than the old one before it grows.
4. Return to Phase B.

## Outputs

The caller's usage is written first and the type sketch derived from it. One file with new types and signatures for small changes; a module map plus type definitions for larger work. The rationale ships alongside, shaped per `references/rationale-template.md`.

## Handoff

Sketch delivered, or the checkpoint reached. Invoke bee-hive skill.
