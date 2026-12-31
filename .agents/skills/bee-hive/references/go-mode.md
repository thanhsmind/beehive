# Go Mode — Step-by-Step Reference

Load this when executing go mode — the full bee pipeline from raw feature request to compounded learnings, closing verified but `unreviewed`. It chains every skill in sequence with the owner's **two stops**, scope and acceptance (`gates-and-delegation.md`, "The gates"). **Go mode never auto-enters independent review** — independent review and its Gate 3 are a separate, user-invoked flow layered over a completed scope; see the boxed note after the diagram.

Trigger: `/go [feature]`, "run the full pipeline", or "go mode".

**Lane fast paths short-circuit this diagram** (`routing-and-contracts.md` "Lane ceremony in full"): `docs` lane skips the pipeline entirely (announce → write → format-check → capture). `tiny`/`small` collapse Steps 2–5 into: no plan.md (`tiny`) or an opt-in scoping synthesis + plan.md (`small`) → draft cell(s) previewed before persist, inline reality check → **one merged shape+execution record** (no owner stop) → execution (every code cell, `tiny` included, through `bee dispatch prepare`, because each role runs its own configured model; then `bee test --affected` one time) → orchestrator-authored done-report → capture. The full diagram below is the `standard`/`high-risk` pipeline.

```text
User: "/go [feature]"
       │
       ▼
[BOOTSTRAP] onboarding check, `bee orient`, critical patterns (bundle: docs/knowledge/index.md
            digest; no bundle: critical-patterns.md), recent decisions
       │
       ▼
[STEP 1] bee-shaping (Explore) → docs/history/<feature>/CONTEXT.md
       ▼
[GATE 1] ← SCOPE STOP (`context`)
       ▼
[STEP 2] bee-planning (shape) → plan.md (frozen at Gate 2 once approved); discovery.md/approach.md
                                 only for L2+ discovery or high-risk, else plan.md sections
         bee-shaping (Brief)   → implement-plan.md  (high-risk always; standard/small on-demand)
         SMALLER PATH check inline; the hats, when they are due, on a sketch
         before the plan (home: gates-and-delegation.md, "Hat wave")
       ▼
[GATE 2] ← the leader records `shape` AND `execution` in one call (`bee gate --merge
          --actor auto`); no stop
       ▼
[STEP 3] bee-planning (prep)  → current-slice cells only — the write guard freezes plan.md once shape is approved
         bee-shaping (Brief refresh) → implement-plan.md Affected Files + Steps re-projected
       ▼
[STEP 4] bee-swarming (orchestrator + workers × N) — current slice only
       │
       ├── more approved work remains → return to STEP 3 for the next slice (execution stays
       │   approved feature-wide from Gate 2 — no re-ask per slice)
       ▼
[STEP 5] bee-capturing (Scribe) → knowledge sync: docs/knowledge/ concepts, else docs/specs/<area>.md
                                 (closes unreviewed)
       ▼
[STEP 6] bee-capturing (Compound) → docs/history/learnings/, decision log, review-candidate report
       ▼
DONE — verified, unreviewed, development continues
```

Go mode never dispatches review automatically — not after the final slice, not at DONE (rule: agents-review-user-invoked). When the user explicitly asks for review (any time, any scope: this feature, a named batch, a commit range), run the review (`bee-hive`, "Skills that only the user starts") over that immutable scope: P1/P2/P3 findings, artifact verification, UAT, then Gate 3 (a hard stop — never auto-merge) inside that session, followed by `bee-shaping`'s walkthrough (Brief) for standard/high-risk. A merge/ship/release request while candidates sit unreviewed/stale reports the count + risk level and asks ONE question before ever spending a reviewer token.

Separately, `standard`/`high-risk` swarming waves also run a semantic checklist judge once per slice at slice close over its capped `behavior_change` cells (table in `bee-hive/references/gates-and-delegation.md`, "Goal-check judge tier") — that is verification of the cells, not the boxed review flow above, and never triggers Gate 3 on its own.

## Pre-Pipeline: Bootstrap

Before invoking `bee-shaping`:

1. Confirm onboarding, then run `bee orient` — it carries phase, gates, blockers, and the next action; open the critical-patterns source only when the preamble digest is missing.
2. Apply the surface-scope-earlier check — clear acceptance criteria plus pattern references may skip Step 1 with user approval.
3. Determine the feature slug (lowercase-hyphenated) and create `docs/history/<feature>/` if missing.
4. Run `bee state set --owner <current phase> --feature <slug> --phase exploring`; `mode` stays null until the mode gate sets it with `--mode`. A session bound to a lane omits `--feature` (the verb refuses it there).

## Gate Wording (fixed)

Fixed gate questions live in `gates-and-delegation.md` ("The gates").

Each gate is one question in the standard CONTEXT / QUESTION / RECOMMENDATION / options format, presented per the **Gate Presentation Contract** (`routing-and-contracts.md`): plain-language layer in chat, in the user's language; full mechanical report written to `docs/history/<feature>/reports/` and linked, never pasted. The owner is asked **one question at a time**. `tiny`/`small` keep the same merge shape at a lighter ceremony (`routing-and-contracts.md` "Lane ceremony in full"): the reality check plus one merged record IS the contract there, and `tiny` closes with a done-report instead of Gate 3. Optional at the scope stop and Gate 3, and only when the owner asks: a cross-model second opinion; disagreement is quoted to the user, never auto-resolved.

## Gate Presentations

Templates below are the **human layer** — fill them in the user's language, in the user's terms. Square-bracket content is plain prose — default, not table dumps or jargon.

**Scope stop** (Gate 1 `context`) — after planning drafts the shape, one time:

```text
Done: [what this work delivers, in plain sentences]
Not done: [what it leaves out]
Know: [the risk, the cost, or "nothing"]
You are deciding: whether this is the right scope.
Full plan: docs/history/<feature>/plan.md
Approve this scope? (yes / revise / show full plan.md)
```

Revise → update the artifacts, ask again. Approval → `bee gate --name context`, then `bee gate --merge --actor auto`. Later slices need no new answer.

**GATE 3** — inside a review session that the user asked for only (rule: agents-review-user-invoked):

```text
What was built: [the shipped change in one plain sentence].
Review found: [P1 count] problems that block merge — [each named in plain words] — plus [P2+P3 count] smaller issues filed for later.
If we merge now: [the consequence in user terms — "nothing known breaks" or "X would ship broken for users who Y"].
You are deciding: whether this goes into the main branch.
Full review: docs/history/<feature>/reports/
```

- P1 > 0 → "P1 findings block merge. Fix before proceeding? (a) fix now (b) show details (c) explicit user override" — silence is not acknowledgment.
- P1 = 0 → "Review complete. Approve merge? (yes / show P2s first / no)"

Fix cells created for P1s run through swarming, then reviewing re-runs (targeted to the fix diff) before Gate 3 is re-presented. Repeat until P1 = 0 or explicit override.

## The Slice Loop

After each slice's swarm completes: later approved work remains → return to Step 3 (planning prep for the next slice), which hands straight to Step 4 (swarming) — the merged Gate 2 already covers execution for the rest of the feature, so it is never re-asked per slice. Final slice done → Step 5 (bee-capturing, Scribe) directly. Independent review is never part of this loop — it is a separate flow the user invokes on demand, over whatever scope they choose, independent of slice boundaries.

A context mark never stops a cell: past it, land first (cap and close the current slice, open no new slice), then write the handoff record with `bee state handoff write` and continue in the same session; nothing refuses, and the leader never hands off through waggledance (rule: `agents-context-handoff-65`). The same landing applies when the user asks for a switch with slices still left.

## Fallback Paths

- **Spike result** (a spike opens only for migration, security, an external side effect, or work with no in-repo precedent, on one YES/NO question, with a time limit said before, and one try): YES — continue in the approved scope. NO — stop that direction; change the approach inside the approved scope, or ask the owner when the scope must change. Unclear with a significant risk — do not build that direction, and name what is missing. Unclear with a low risk — take the direction that is easy to undo and name the unknown. No follow-up spike for the same question. A workaround that "probably works" is not a path — plausibility is not evidence.
- **SMALLER PATH check fails:** default is to redraft the shape before presenting Gate 2, rather than persist-then-preview.
- **A BLOCKER that the leader cannot solve after the hats** (`gates-and-delegation.md`, "Hat wave"): no new round; present both positions to the user and ask "Return to planning with these specific concerns?".
- **A handoff trigger fires mid-swarm** (rule: `agents-context-handoff-65`: the context mark, a green worktree merge, or the user asking for a switch)**:** past the context mark, write `.bee/HANDOFF.json` with `bee state handoff write` at the next clean stop, probe it once with a cold read, and continue in the same session; nothing refuses a claim, a wave, or `feature start`. After a green merge, `bee feature start` opens the next feature in the same session. A `[handoff_check]` line is a report of unmet merges: run `bee state handoff check` and finish each merge yourself, and never ask the owner for "go". Never hand off through waggledance and never tell the user to open a new session. Show the handoff and wait only when a user-owned gate or decision is pending. After a compaction or a `/clear`, the session triages each in-flight cell per `bee-swarming/references/swarming-reference.md` ("Fresh-session handoff in full").
- **User rejects at any gate:** identify what feels wrong, return to the owning stage, update the artifact in place, re-present the same gate.

## Close-out

After compounding: set state `phase: idle`, `feature: null`, `mode: null`, summary "Go mode complete for <feature>", and delete `.bee/HANDOFF.json` if present. Report the completion line from `bee status` (verified/unreviewed candidate count) — never state or imply the feature was reviewed unless a review session actually ran and approved it.

## Headless Go Mode

`mode:headless` runs stages headlessly **between** gates only. Each owner stop still stops the pipeline and reports it in the terminal report (`gates-and-delegation.md`, "Headless mode").
