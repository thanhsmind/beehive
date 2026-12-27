---
name: bee-capturing
description: >-
  Capture what settles into durable records — specs, decisions, learnings. SELF-TRIGGERING: invoke it yourself, unprompted, the moment a rule or value settles. Also use at execution close, when documenting an area, and at feature close or abandon. Not for periodic audits (bee-knowledge-upkeep).
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: degraded
      reason: Logs decisions, queues captures, and syncs state through the vendored bee binary. The binary is vendored into the repo by onboarding; no Node runtime is involved.
---

# Capturing — keep what settles

Own the **state layer** — `docs/knowledge/` with a bundle, else
`docs/specs/` — where every **area** (screen, API, job, pipeline, CLI
command, process: any unit with observable behavior) has one spec that
is its meaning; the decision log; and the learnings history.
It is a different layer from `.bee/expertise/` (craft that holds in
any repo): read `.bee/expertise/knowledge.md` before standing one up
in a fresh project, and whenever the layer starts duplicating or
piling.

## Capture the moment it settles

Detect settlements yourself, unprompted. Most settlements are silent —
the user confirms a behavior, accepts an explanation, picks a value,
moves on — and a spoken settlement ("final", "ok ship it") is captured
that same turn, never deferred. Do not ask "should I document this?";
announce what settled, then record it. In the bee repo, owner feedback
about how agents work changes the framework itself: route it through the
bee chain to the owning doctrine, hook or skill, never into private memory
alone (rule: agents-feedback-changes-framework):

- A rule, behavior, or tuned value settles → `bee decisions log` the
  same turn, plus a one-line stub via `bee capture add`; the full spec
  merge waits for the flush. High-risk work merges now, never queued.
  The decision's why names its evidence pointer — a commit, a
  `path:line`, an output path — never prose alone.
  A stub whose `--area` owns a skill must also answer whether that skill
  changed (rule: workflow-state-capture-skill-answer):
  `--skill-answer "changed: <path>"` or `--skill-answer "not: <why>"`,
  or the stub is refused. Mechanism:
  docs/knowledge/areas/workflow-state/capture-queue-and-the-blocker-threshold.md.
- The user defers product work ("later", "phase 2") → `bee backlog pbi
  add --brief-file <draft>` the same turn, announce-then-do; the cost
  paragraph names why it waits and what waiting costs
  (`docs/knowledge/areas/decision-memory/owner-brief-contract.md`).
  Friction and findings keep `bee backlog add`.
- A settlement that contradicts shipped behavior is recorded as "not
  yet implemented — see backlog", never stated as current.

Close every task with the capture line (rule:
agents-capture-line-at-close) — smallness is not an exemption:

```
captured: <what settled> → <where it landed>.
```

When nothing settled, the line is verbatim and alone:
`nothing settled.` — never padded into a summary of the work. What
deserves a record at all, and at what grain:
`.bee/expertise/decisions.md`.

## Scribe — keep area specs current

The bar is the **rebuild test**: given only the spec (its Pointers
section deleted), a stranger rebuilds the same behavior on another
stack. One area = one spec, forever — locate before you create, update
in place, never fork a `-v2`. A flow-shaped behavior — states,
sequence, containment, routing — always gets a Mermaid diagram
section, never prose alone (`references/area-spec.md` "Diagrams"). Outside Pointers, business vocabulary
only: no language, framework, class, table, or file name.

Deltas come from evidence — capped cells, verification output, UAT
records, user answers — never from plan.md, never from memory. A claim
backed by neither evidence nor a decision enters the spec only as an
Open Gap. A contradicted line is replaced, never kept alongside;
present tense only.

When to write: at feature close, merge the behavior deltas of every
capped `behavior_change` cell into the touched specs, once. When
documenting an area — or a legacy area has code but no spec —
inventory what code proves, then interview for what it cannot;
unanswered questions become Open Gaps, and a partial spec that states
its gaps beats an invented-complete one.

Spec craft — what to write, what to omit, honest gaps:
`.bee/expertise/documentation.md`. Template and mechanics:
`references/area-spec.md` ("Area Spec Template", "Merge Rules",
"Harvest Interview", "Rebuild Checklist"). In a bundle repo the CLI
names the write target and emits the frontmatter — `bee knowledge new`;
never pick paths or type frontmatter blocks by eye. Concept authoring
follows the knowledge rules printed by `bee knowledge consolidate`: the
body opens with one line `Read when: <situation>`, title and description
carry the searched words, and `bee knowledge check` warns on
`missing_read_when`, `directory_anchor`, and `long_concept`. The full loop
— search, decide, write, relate, validate — is
`references/concept-authoring.md`.

When a captured behavior change touches a file an area concept anchors,
re-confirm or edit that concept — `bee knowledge confirm --id <id>` —
and a new area entry carries `bee.anchors`. A bundle with no anchors is
seeded once with `bee knowledge seed-anchors`. The rule and its fields:
`docs/knowledge/areas/okf-profile/freshness-and-document-homes.md`.

A loaded concept the cell proved wrong is fixed in place in the same
commit, headline first — title, description, the `Read when:` line —
never as an appended correction. A wrong concept the cell did not fix is
reported at cap with `--knowledge-wrong "<path> — <what was wrong>"`.

Every area template section opens with the one question it answers for
a rebuilder and names the sources that feed it, followed by a deletion
line that tells the writer when to remove a line a test already states.
A business rule bullet may carry an optional `— status: <active|temporary|retired>; proves: <path>`
tail when its status or verification differs from its concept; the
decision link stays on the concept. The templates rule and the cut area
template: `docs/knowledge/areas/okf-profile/freshness-and-document-homes.md`.

### The feature map

`.bee/verify/verify-app/` is a part of the state layer, and bee writes it at the
cap. `bee verify map` shows the open map work. Apply each supported change by
its behavior ID with `bee verify map --proposal <file> --apply`: a technical
value that a worker or a verifier observed, or business data from an approved
cell or a decision. Keep the text that a person wrote. Repair the index and the
rendered copies with `bee verify map --apply`. A weaker expectation is written
only when a row of the decision log names the printed token. That row is a note
and no approval: the gap and the duty stay, only the owner confirms, and bee has
no channel for that now, so the work may end as unverified with the list of what
is missing. Commit the pages that you changed.

## Compound — close with what you learned

Deferred by design, like review: a green `bee close` records capture as
pending (the capture queue plus uncaptured `behavior_change` cells are
the signal; `bee orient` keeps the reminder) — Compound then runs when
the owner chooses, batching several closed features into one session
when that is cheaper. Deferred is never dropped: the reminder stands
until this runs, and abandoning work with lessons worth keeping still
runs it.

1. Flush the capture queue: `bee capture list`, then oldest-first give
   each stub its full spec merge and `bee capture flush --id <id>
   --into <spec>`. A stub is never dropped or summarized away.
2. Close no longer writes `promote-proposals.md` — consolidation happens in
   the writer cell before merge so code and knowledge land in main together.
   Older pre-existing `docs/history/<feature>/promote-proposals.md` files
   from earlier features drain once: review the proposal, merge what
   survives (check bullets against the bundle and shipped source), and close
   the loop with `bee state scribing-run --feature <feature>`.
3. From the feature's artifacts — CONTEXT.md, plan, cell traces,
   worker reports, review findings — write one dated learnings file
   (`references/promotion.md` ("Harvest Discipline", "Learnings File
   Template")); read the touched areas' existing entries first, so the
   harvest extends the layer instead of restating it. Before the
   harvest, check that each capped cell's proof pointer resolves; a
   dead pointer is a friction entry. Dispatch the readers through the
   dispatch door as gathers, with two named lenses: **learnings**, and
   **divergent** — proof the agent only self-reported, second-order
   effects, and context the user pasted that the agent could have
   fetched. Keep synthesis here. Thin evidence means a thin file, never
   an invented finding.
4. Promote a learning only when it clears all three bars:
   multi-feature relevance, meaningful waste prevented, generalizable.
   A single source clears the waste bar only with a named waste figure;
   two independent sources raise confidence. When the target already
   states the lesson and the run still broke it, promote a wording or
   placement change that makes it fire, never a second copy. Prefer an executable check over prose (which routes only into a
   skill the run actually opened or tunes its description), and when an
   already-promoted pattern recurs, escalate it to a durable owner —
   hook, guard, doctor check, or test — or record the one-line reason
   prose stays (`references/promotion.md` ("Promotion Decision Tree")).
   A repeated reflection follows
   `docs/knowledge/areas/human-mailbox/overview.md` ("A mistake seen twice").
5. Log the decisions future planning must honor; supersede outdated
   ones, never edit them. File unresolved friction with
   `bee backlog add` so grooming can hunt it later.
6. Housekeeping, warn-never-block: refresh the feedback digest and
   sweep the feature scratch — a failure here is a one-line warning,
   never a delay or reversal of the close.
7. Commit the close's own output as one commit, then record the close
   in state and register the head as a review candidate
   (`bee reviews candidate add`). The feature is truthfully unreviewed
   until a user-invoked review covers it.

## Hard rules

- The state layer is read-first, sync-on-change: read it before
  working in an area; sync it the moment behavior changes, not later.
- Specs describe behavior, never code — technology names live only in
  Pointers, and deleting Pointers must remove no business meaning.
- Historical records are never rewritten: decisions are superseded,
  learnings and logs appended. History lives in git, not in prose.
- Secrets and PII never enter a spec, decision, learning, or backlog
  row.

## Headless

`bee-hive` ("Headless") governs; apply mechanical merges and log
verbatim-quotable decisions — harvest questions, ambiguous merges, and
critical promotions defer.

## References

| File | When to load |
|---|---|
| `references/area-spec.md` | Area spec + system-overview templates, per-section and merge rules, harvest interview, bootstrap, rebuild checklist |
| `references/citations.md` | Citation discipline: short8 decision ids in specs and backlog rows |
| `references/concept-authoring.md` | A fact is about to become a concept file: search-before-write, extend vs new, the `bee knowledge new` write, the relate step (no orphans), validation, the end-of-task review, verb-per-situation table |
| `references/promotion.md` | Harvest discipline (source ranking, what never becomes a record, denied writes), learnings file template, promotion decision tree, critical promotion format, friction entries |
| `.bee/expertise/knowledge.md` | The project knowledge layer as a system: what belongs in it, harvesting from finished work, routing, the always-loaded budget, migration rot |
| `.bee/expertise/documentation.md`, `.bee/expertise/decisions.md` | Spec craft; what deserves a decision record |
