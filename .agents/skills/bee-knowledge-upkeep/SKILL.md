---
name: bee-knowledge-upkeep
description: >-
  Periodic audit that keeps an existing docs/knowledge/ bundle honest. Use periodically, when a bundle exists: after a release, when a concept was reported wrong, grades orphan, or loads often unused. Not for creating a bundle (bee-knowledge-setup) or recording one fact (bee-capturing).
disable-model-invocation: true
metadata:
  version: '0.2'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: The signals come from `bee knowledge report` and `bee knowledge check`, and the proof from the same binary. Absent, the concepts can be re-read and edited by hand but nothing says which ones to pick or whether the bundle still validates.
---

# Knowledge upkeep — keep the bundle honest

A concept is true when it is written and drifts the day the code moves. This is
the upkeep loop for a bundle built by `bee-knowledge-setup` (or any
`docs/knowledge/` bundle). The unit of work is the concept the signals point at,
not the whole bundle: read a few concepts against their own sources, and fix
what the sources prove wrong.

Read `.bee/expertise/knowledge.md` for the craft ("Retire out loud" covers
retiring) and `bee knowledge consolidate` for the printed writing rules. This
skill restates neither.

## Outcomes

Pick one, and say which:

- **clean** — every picked concept held against its sources; nothing worth
  shipping. No worktree, no cell.
- **changed** — one worktree and one cell ship proven corrections to concepts.
- **blocked** — a reader could not finish or a proven fix could not ship safely.
  Say exactly what blocked it.

## Edit scope

Only edit `docs/knowledge/`. Never edit product code during a run: a concept
that describes behavior the code no longer has is either doc drift (fix the
concept) or a product regression (report it, keep it out of this change). The
generated `index.md` files are `bee knowledge index` output: regenerate them,
never hand-edit them.

## When a run is due

Run `bee upkeep due --kind knowledge --json`; exit 10 means a run is due, and
each reason in the output names its signal. Thresholds live in the binary. A
run is due when no run has been recorded (`never_run`) or when a knowledge
signal shows (`reported_wrong`, `orphan`, `suspect_loaded`).

A release tag is reported under `info` only. It does not make the run due. The
owner schedules runs.

## Pass

0. **Bundle present.** With no `docs/knowledge/` concept, stop and route to
   `bee-knowledge-setup` — there is nothing to keep up yet.

1. **Signals.** Read `bee knowledge report --json` (reported wrong, the `loaded`
   list, never used) and `bee knowledge check --json` (the freshness grades).
   Orphan and suspect grades come from the check, never from the report.

2. **Pick.** At most 5 concepts, ranked: wrong count, then orphan, then
   suspect-and-loaded, then loaded-never-used. Pick only from concepts that were
   loaded for work. Name the candidates left over for the next run. The limit
   is 5 because a measured result shows revision gain flat from 5 to 20
   concepts and falling beyond, from needless revision and drift (ReHarness,
   arXiv 2610.12668).

3. **Source wave.** One read-only reader per picked concept, launched
   concurrently through `bee dispatch prepare --runtime <rt> --kind gather --json`,
   then run the tool and payload it returns. Each reader reads the concept, its
   `bee.sources` and its `bee.anchors`, and returns `held` or `drift` with
   citations. For a wrong report it also says whether the signal is diagnostic
   or noise. Readers never edit.

4. **Revise.** Each rule holds once:
   - New text is grounded in the concept's own `bee.sources` and `bee.anchors`;
     the failing work is only the signal.
   - A claim whose source cannot be read again is cut, or marked as a guess.
   - Revise in place, headline first (title, description, the `Read when:` line);
     never append a correction.
   - A noisy signal — an environment red, chance — revises nothing.
   - A loaded-never-used concept is trimmed, merged into its owner, or retired
     out loud with `bee.superseded_by` only after its source reader confirms it
     is dead weight, because it may only be unreported.

   Run `bee knowledge confirm --id <id>` on each concept that held.

5. **Validate.** Run `bee knowledge check --strict` and `bee knowledge index --check`.
   Regenerate with `bee knowledge index` and run both again until they pass.

6. **Ship or stop.** For changed: one worktree and one cell of proven
   corrections, landed with `bee worktree merge`. For clean or blocked: no
   worktree; report the outcome and the coverage honestly, the candidates left
   over included.

7. **Record the run.** Last, on every outcome — clean, changed or blocked:
   `bee audit log --kind knowledge-upkeep --feature <feature or upkeep> --note "<outcome> — <one line>"`.
   The newest row of this kind is the run's last-run mark. Without it the run
   stays due.

Keep concise run notes (concepts picked, held or drift, outcome) in a scratch
location; don't commit them.
