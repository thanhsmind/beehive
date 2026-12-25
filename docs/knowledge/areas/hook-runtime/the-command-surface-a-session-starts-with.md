---
type: bee.area
title: Hook Runtime — the command surface a session starts with
description: "The briefing's command index: why every session opens carrying the whole command surface as grouped command names — flags demoted to per-command help after measurement — what that section states and omits, and the limit it inherits from the catalog it is generated from."
timestamp: 2026-08-06
bee:
  id: hook-runtime-command-surface-in-briefing
  lifecycle: active
  areas: [hook-runtime]
  required_context: [areas/hook-runtime/overview.md]
  decisions: ["cli-surface-in-context Gate 2: the name-and-type index is carried every session and the description-per-flag variant is priced and declined (2026-08-06)", "8ef2bae6 (cli-ergonomics D1): exhaustive refusal — every problem named in one message"]
  sources: ["cells csc-1 through csc-4: docs/history/cli-surface-in-context/plan.md, 2026-08-06 — full suite 1341 passed, 3 ignored", "measured 2026-08-06: five invented flag names across two agents in one working session, every one a wrong name and none a misunderstood meaning", "measured 2026-08-06: 142 commands, 143 distinct flag names, rendered section 7,950 characters", "preamble-surface-slim cell pss-1 (grouped-name renderer in budget.rs, 7.9KB to 1.7KB, supersede decision logged; capture stub 6e9734f6, 2026-08-07)"]
  authoritative_for: "hook-runtime: the command surface carried in the session briefing"
  anchors: [packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs]
  verified_at: 2026-11-07
  verified_commit: 9861c1b430dc099ce4e0ba481503579ad3a2d738
---

# Hook Runtime — the command surface a session starts with

## Behaviors & Operations

**Carry the whole command surface, every session — as grouped NAMES
(preamble-surface-slim pss-1, 2026-08-07, superseding the flag-per-line
shape).** Trigger: any session opening. What changes: the briefing gains a
section listing every command the catalog publishes as grouped, dotted
command names (one line per verb group), with a header pointer naming
`bee <command> --help` as where the flags live. What the agent observes: it
never has to guess whether a COMMAND exists, and it asks per-command help
for the flags — measured, the flag-per-line rendering cost 7,950 characters
per session start and the grouped-name shape costs about 1,700 for the same
does-it-exist answer. The original flag-name index (the shape this concept
first recorded) is superseded: flag names are no longer carried in the
briefing at all.

The section is generated from the embedded catalog at render time, never from a
checked-in copy. A copy would be correct on the day it was written and wrong on
the day a verb changed, and the failure would be silent — the reader cannot tell
a stale list from a current one.

**State the near-universal flag once.** The machine-readable-output flag is
accepted by almost every command, so it is named once in the section header
and never per command. The count of commands accepting it rides the header
line (e.g. "133 of 145"), generated from the catalog like everything else.

## Business Rules

- **R1 — Names, not meanings — now at COMMAND grain (pss-1).** The section
  carries what each command is CALLED; it carries neither flag names nor
  meanings. The measured failure mode was invented spellings; the invented
  spellings were curable one level cheaper than first thought: an agent that
  knows the command exists reaches its full flag surface through
  `bee <command> --help` (which since harness-audit-hardening hah-4 renders
  EVERY declared flag, not only required ones). Flag-name recall moved from
  the always-loaded briefing to on-demand help.

- **R2 — The cost is stated and bounded.** The full name-and-type index costs
  roughly a seventh of what a description-per-flag variant would, and that
  variant was priced and declined: the cost falls on every session of every
  project, including the many that never touch the command surface. A size
  budget for this section caught a growth in commands. It was removed on
  2026-12-25, so nothing catches that growth now. The byte budget of the whole
  preamble stays: when the preamble is over it, this section can be left out.

- **R3 — Honesty is inherited, not asserted.** The required marker reflects what
  the catalog DECLARES, which is not always what a handler ENFORCES: most
  commands declare no required flags at all, and some of those still refuse at
  run time for a flag the catalog never named. The section is therefore exactly
  as truthful as the catalog beneath it, and closing that gap is the catalog's
  work, not the briefing's.

- **R4 — A refusal names the flag it refused.** When a call is declined for a
  flag the command does not accept, the refusal names every unrecognised flag
  and offers the nearest declared spelling when one is close enough to be worth
  printing. A refusal that only says "some optional flag was wrong" makes the
  caller pay another round to learn what the refusing side already knew.

- **R5 — The vocabulary ratcheted.** The count of distinct flag names across the
  catalog was pinned by a test, removed on 2026-12-25, so no automatic check
  holds the count now. Nothing is renamed — the existing divergences
  stand, including the same role being called one thing by one command and
  another by its neighbour — but introducing a NEW spelling for an existing idea
  required deliberately moving that number, which made it a decision instead
  of an accident. Nothing stops a new spelling today.

- **R6 — Adding a flag name obliged the pin test in the cell's own proof.** That
  pin was removed on 2026-12-25, and no automatic check counts the flag names
  now. While it stood, a cell that introduced a new flag spelling had to run it
  in its scoped proof, not leave it to the release gate. `harness-worktree-relocation`
  cell `hwr-2` added `worktree merge --detached`, scoped its proof to the
  worktree and registry tests, and the release test gate is where the pin
  surfaced red — 208 against a pinned 207. Repaired by `catalog-pin-detached`
  cell `cpd-1`, with the growth recorded as decision `cf50327a`; the count has
  moved again since, to 210, when `herding run` published `--seat` and
  `--inbox-session`. The ratchet in R5 only made the number a decision if
  the cell that moved it was the one that saw it move.

## Edge Cases Settled

- A command whose only flag is the machine-readable-output one renders as its
  bare name. There is no empty flag list and no trailing separator.

- The section's placement is fixed between the project's declared commands and
  the documentation links. Nothing may be appended after the
  closing bytes of the briefing. The test that held them was removed on
  2026-12-25, and no automatic check holds them now.

## Open Gaps

- The required marker under-reports wherever the catalog under-declares (R3).
  Filed as debt against the catalog.

## Pointers (implementation)

- Section render + size budget: `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`
  (`PREAMBLE_BUDGET_BYTES`), tests in the removed `session_preamble` unit tests. No automatic check covers the budget now.
  Cell `csc-1`, commit 7fc5439b.
- Unknown-flag refusal + nearest spelling: `unknown_flags` / `nearest_flag` in
  `router.rs`, sharing `catalog::distance`. Cells `csc-2` (commit 0576f250) and
  `csc-4` (commit e40cc311).
- Vocabulary ratchet: the distinct-flag-name pin in `catalog.rs`, removed on 2026-12-25. Cell `csc-3`,
  commit b16669ef.
