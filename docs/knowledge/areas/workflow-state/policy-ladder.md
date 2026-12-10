---
type: bee.area
title: "Workflow State — the policy ladder (`bee policy report`, `bee policy apply`, the Policy ladder preamble block)"
description: "How each project learns its own rigor floor from its outcomes: incidents (fix-first cells, P1 review findings, Revert commits) and clean closed features give each rigor_floor row a verdict tighten, loosen, hold or not-measurable; `bee policy apply --tighten` raises a floor, `--loosen` needs the owner's words; the session start shows open work."
timestamp: 2026-12-10
bee:
  id: workflow-state-policy-ladder
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["d72ba168 (policy-ladder D1-D9, docs/history/policy-ladder/CONTEXT.md, 2026-12-10 — outcomes give each rigor_floor row a verdict; the agent tightens, only the owner loosens; the session start shows open work)", 66c4c251 (autonomy is earned and the human flips the switch — why loosening stays with the owner)]
  sources: ["policy-ladder cells pla-1/pla-1t/pla-2/pla-2t/pla-3/pla-3t/pla-4 (docs/history/policy-ladder/plan.md, 2026-12-10)", packages/bee-rs/crates/bee/src/verbs/policy.rs, packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs]
  authoritative_for: "workflow-state: the policy ladder — row fields, incident sources, clean runs, verdicts, tighten and loosen rules, the session-start block, config keys"
  anchors: [packages/bee-rs/crates/bee/src/verbs/policy.rs, packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs]
  verified_at: 2026-12-10
  verified_commit: 813e0c29ac7d76ae2c889586f01ca5a7e1676e9e
---

# Workflow State — the policy ladder (`bee policy report`, `bee policy apply`)

Read when: a session start shows `### Policy ladder`, you want to know why a path has a rigor floor, you must raise or lower a floor, or you must trace what an incident or a clean run is.

## Purpose & Boundaries

The post "Our PRs doubled every 45 days" (claude.dev, 2026-12-08) describes five layers. The last layer is an outer loop: it reads outcomes (reverts, fix-forwards, incidents) and updates the policy, and each team overrides the default policy per folder. Bee already had the policy (`rigor_floor` rows) and the outcomes (the scorecard in [outcome-scorecard.md](outcome-scorecard.md)). It had no link between them. The policy ladder is that link (decision d72ba168).

The ladder is deterministic. It reads recorded outcomes and runs no model. It stores no incident list: it derives every verdict at read time, the same way the scorecard does. It has no schedule. The loop runs when a session starts and when an agent runs the verb. A row moves one rank at a time along `docs`, `tiny`, `small`, `standard`, `high-risk`.

## The Rules (D1-D9)

| Rule | What it fixes |
|---|---|
| D1 | The policy row stays the `rigor_floor` row. It may carry three new optional fields: `permanent`, `since`, `reason`. A built-in row and an `owner_first` row are permanent. |
| D2 | An incident is derived at read time and never stored. It has a time and paths. There are three sources (next section). |
| D3 | A clean run is a closed feature with a cell that touches the row glob. |
| D4 | Each repo row gets one verdict. An incident path that no row covers gives an `add` proposal. |
| D5 | `bee policy report [--json]` prints the verdicts. It is read-only and never refuses on missing data. |
| D6 | `bee policy apply --tighten` writes every `tighten` and `add` proposal. The agent runs it with no gate. |
| D7 | `bee policy apply --loosen <glob> --owner-said "<words>"` lowers one row one rank. Only the owner can approve it. |
| D8 | The session start prints one `### Policy ladder` block when a proposal is open. |
| D9 | An incident counts only inside the window and at or after the row `since`. An `add` glob is the parent directory of the incident file plus `/**`. |

## Row Fields (D1)

| Field | Meaning |
|---|---|
| `glob` | The path pattern. |
| `min_lane` | The lowest lane a cell that touches the path may use. |
| `since` | ISO time of the last floor change. A row with no `since` counts from the epoch. |
| `reason` | Text that says why the floor changed. `apply` writes the incident ids or the owner's words. |
| `permanent` | When true, the row never loosens. |
| `owner_first` | An owner-first row refuses an auto-approved gate. It is also permanent. |

A row without the new fields keeps its old meaning. Built-in rows are never reported, never tightened and never loosened: the ladder reads only rows of the repo config.

## Incident Sources (D2)

| Source | Paths | Time |
|---|---|---|
| fix-first cell (a cell with `fixes_feature`) | the `files` of the cell | `trace.capped_at`, else the creation time of the lane of its feature |
| review finding with `severity` `P1` in `.bee/reviews/*.json` | the part of `file` before the first `:` | `created_at` of the review |
| git commit whose subject starts with `Revert` | the files that the commit changed | the commit time |

A P1 finding can sit flat in `findings` or one level deep inside a `findings` entry. A finding of a lower severity is not an incident. A source that is absent gives no incidents, and the report prints `not recorded` for it, never `0`. An incident counts when it is inside `policy_window_days` and at or after the `since` of the row (D9). The `since` rule is what makes `apply --tighten` safe to repeat: after a write, the incident that caused it is older than `since`.

## Clean Runs (D3)

A feature is a clean run for a row when it has a close record (`.bee/usage/<feature>.json` with `closed_at`) at or after the `since` of the row, and at least one of its cells has a `files` entry that matches the row glob. The count is of features, not of cells.

## Verdicts (D4)

| Verdict | When | What it means |
|---|---|---|
| `tighten` | An incident touches the row glob inside the window, at or after `since`. | Raise one rank. `high-risk` is the cap. |
| `loosen` | Clean runs are at or above `policy_loosen_after`, no incident, the row is not permanent. | Lower one rank. At `tiny`, remove the row. |
| `hold` | There are clean runs, but fewer than the threshold (or the row is permanent). | No change. The report prints `n/needed`. |
| `not-measurable` | No closed feature touched the row. | No change. The row has no evidence yet. |
| `add` (a proposal, not a row verdict) | An incident path matches no row at all. | Write a new row for glob `<parent dir>/**`. Its lane is one rank above the highest lane among the cells of the feature a fix-first cell fixes and the cells whose `files` name the incident file, at least `small` and at most `high-risk`. A review or `Revert` incident has no feature, so only the cells that touched the file count. |

An incident beats a clean streak: a row with any incident gets `tighten`, whatever its clean count. One `add` is made per glob, and it counts the incidents behind it.

## Apply: Tighten and Loosen (D6, D7)

`bee policy apply --tighten` is open to the agent and needs no gate. The reason: a floor can be raised without harm, because a higher floor only asks for more rigor. It writes each `tighten` row and each `add` proposal into the `rigor_floor` of the tracked `.bee/config.json`, sets `since` to now, sets `reason`, and appends one `policy` audit row per change. A row that lives in another config layer is skipped, never duplicated. A second run finds nothing to do and prints `policy apply: no change`.

`bee policy apply --loosen <glob> --owner-said "<words>"` is the owner's step. Only the owner loosens, because a lower floor removes a check and bee does not let the agent remove its own check (decision 66c4c251: autonomy is earned, and the human flips the switch). Auto-loosen on a clean streak was rejected for that reason. The verb refuses, and writes nothing, when:

- `--owner-said` is missing or blank;
- the row is permanent, owner-first or built-in;
- the verdict of the row is not `loosen`;
- no repo row has that glob, or the row is not in the tracked `.bee/config.json`.

No `gate_bypass` level skips these refusals. On success the verb lowers the row one rank (at `tiny` it removes the row), then logs a decision that quotes the owner's words, then writes the audit row. It writes the config first, so a refusal never leaves a record of a change that did not happen. `--tighten` and `--loosen` cannot run in one command.

Boundary: the verb checks that the words exist. It cannot check that the owner said them. The agent must quote the owner and must never write words for the owner.

## Session-Start Block (D8)

When any proposal is open, the SessionStart preamble prints:

```
### Policy ladder: 1 tighten, 1 add, 1 ready to loosen
- next: bee policy report, then bee policy apply --tighten; a loosen step needs the owner's words
```

It prints nothing when the ladder has no work, and nothing when a store is missing or malformed. When the preamble is over budget, this block is the last block that the trimmer drops, and the trimmer names `bee policy report` so the way back stays visible.

## Config Keys

| Key | Default | Meaning |
|---|---|---|
| `policy_window_days` | 30 | An incident older than this many days does not count. |
| `policy_loosen_after` | 10 | The number of clean runs a row needs for the verdict `loosen`. |

A value that is not a positive number takes the default. Read the live defaults from the policy module under Pointers, never from this page.

## Tutorial: One Pass Through the Ladder

The commands below ran with the built binary in a scratch repo. The repo has two rows (`src/api/**` at `small`, `src/db/**` at `standard`), one fix-first cell `fx-1` that touched one file under `src/api/` and one under `lib/q/`, and ten closed features that touched `src/db/`.

1. Read the ladder. Nothing is written.

```
$ bee policy report
Policy ladder: 1 tighten, 1 add, 1 loosen (window 30 days, loosen after 10 clean runs)
  src/api/**  lane=small  verdict=tighten to standard  clean runs=0  incidents=fix-first:fx-1
  src/db/**  lane=standard  verdict=loosen to small  clean runs=10  incidents=none
add proposals:
  lib/q/**  lane=standard  incidents=1
sources:
  fix-first cells: 1
  review P1 findings: not recorded
  revert commits: 0
  closed features: 10
```

2. Raise the floors. This is safe for the agent.

```
$ bee policy apply --tighten
tighten src/api/**: small -> standard (fix-first:fx-1)
add lib/q/**: - -> standard (1 incident(s) on a path no row covered)
$ bee policy apply --tighten
policy apply: no change
```

3. Try to loosen without the owner. The verb refuses.

```
$ bee policy apply --loosen 'src/db/**'
bee policy apply: --owner-said is blank: only the owner can loosen a row. FIX: ask the owner, then pass their words: bee policy apply --loosen <glob> --owner-said "<owner words>"
```

A row whose verdict is not `loosen` is refused too, even with words:

```
$ bee policy apply --loosen 'src/api/**' --owner-said "ok"
bee policy apply: src/api/** has the verdict not-measurable, not loosen. FIX: run `bee policy report`, and loosen a row only when its verdict is loosen
```

4. Ask the owner. When the owner agrees, pass their words.

```
$ bee policy apply --loosen 'src/db/**' --owner-said "Yes, relax the db floor one step"
loosen src/db/**: standard -> small (owner said: Yes, relax the db floor one step)
```

The tighten and loosen steps each left a `policy` row in `.bee/audit.jsonl`, and the loosen step left a decision in `.bee/decisions.jsonl` that quotes the owner. `--json` on both verbs gives the same facts as data.

## Rejected Options

- **LLM risk classifier:** rejected because it is not deterministic and there is no eval set yet.
- **Stored incident ledger:** rejected because it is a second truth beside cells, reviews and git. The scorecard chose read-time derivation, and the ladder follows it.
- **Auto-loosen on a clean streak:** rejected because the human flips the switch (66c4c251).

## Pointers (implementation)

- Verdicts, reads and both apply steps: `packages/bee-rs/crates/bee/src/verbs/policy.rs` (`build` is the pure verdict function, `read_inputs` is the shell, `apply_tighten` and `apply_loosen` are the writers; the default window and threshold are its constants).
- Row parsing and the built-in rows: `packages/bee-rs/crates/bee/src/verbs/cells/rigor_floor.rs` (`floor_rows`).
- The preamble block and its trim order: `packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs`.
- Where the floor is enforced at a gate: [gates.md](gates.md). Where the outcomes come from: [outcome-scorecard.md](outcome-scorecard.md).
