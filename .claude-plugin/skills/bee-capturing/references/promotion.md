# Learnings and Promotion

Load during the Compound step. The judgment lives in SKILL.md; the
templates, the harvest discipline, and the promotion bar live here.

## Harvest Discipline

How a feature's evidence becomes candidate learnings, before any
template applies.

**Read the layer before you read the feature.** Two reads, in this
order: the existing patterns and area concepts for every area this
feature touched, then the feature's own artifacts. Reversed, the
harvest duplicates entries the layer already holds — each clears the
promotion bar on its own merits, then taxes every future session
twice.

**Rank the sources by what they observed.** Review findings and
verification output rank first: an independent reader or a command
saw them. Cell traces and worker reports rank second: an agent
believed them. The plan ranks last: it records intent from before
contact. A finding that exists only in the plan is not a finding, and
a worker's claim that no verification output supports is a lead, not
evidence.

**Mine the project, not the change.** The question is never "what did
this feature do" but "what will still be true for the next feature."
A convention a reviewer enforced, a constraint the work surfaced, a
trap that cost real time — those are learnings. The ids, the line
numbers, the particular bug are the *evidence* for a learning, never
the learning itself.

**Three things never become a record:**

- **A one-off of this change.** If restating it requires naming this
  feature's cells or files to make sense, it has not generalized yet.
- **Generic software advice.** That layer already exists and is
  written once, universally: `.bee/expertise/`. An entry that would
  read as sound advice dropped into any repo is in the wrong layer —
  and the knowledge bundle is where a reader looks for what is true
  *here*.
- **Anything the layer already holds.** When an existing entry is
  merely incomplete, extend that entry. A neighbor filed beside it
  splits the topic in two, and the next reader finds whichever half
  the index shows first.

**Every attributed claim carries its quote.** A learning that rests on
a review finding, a user answer, or a command's output quotes the
words it rests on, verbatim, and names where they came from. A
paraphrase cannot be checked later, and an uncheckable attribution
lets an invented finding wear the authority of an observed one.
Decisions additionally carry their
short8 id (`references/citations.md`) so a supersede sweep can reach
the passage.

**When writes are denied** — a read-only pass, a headless run without
authority, a feature abandoned before its owner returned — produce
the same analysis as a *proposal*: the candidate learnings with their
evidence, in the reply, and change nothing under `docs/knowledge/` or
`docs/history/`. A proposal nobody acted on costs one read. A record
written without authority is load-bearing the moment the next session
loads it.

## Learnings File Template

Path: `docs/history/learnings/YYYYMMDD-<slug>.md`. Slug:
`YYYYMMDD-<primary-topic>-<secondary-topic>`, lowercase hyphens only.
Multiple findings from one feature go in ONE dated file as repeated
Learning sections — never one file per finding. Redact secrets/PII
from every snippet first; a finding that cannot be safely redacted is
dropped and noted.

```markdown
---
date: YYYY-MM-DD
feature: <feature-name>
categories: [pattern, decision, failure]
severity: critical | standard
tags: [tag1, tag2]
---

# Learning: <Concise Title>

**Category:** pattern | decision | failure
**Severity:** critical | standard
**Tags:** [tag1, tag2]
**Applicable-when:** <when future agents should use this>

## What Happened

<2-4 concrete sentences. Name files, commands, tools, or flows.>

## Root Cause

<Why it happened, or why the pattern worked.>

## Recommendation

<Imperative rule: "When X, do Y." Specific enough to act on.>
```

Look for three kinds of finding in the feature's evidence: reusable
patterns that worked (name the pattern, cite where it appeared, state
when to reuse it), important choices (what was decided, what
alternatives existed, what surprised us), and failures (what happened,
the root cause, the check that would have caught it earlier).

## Promotion Decision Tree

1. Seen twice (review finding, user correction, repeated deviation)
   AND it clears all three promotion criteria — multi-feature
   relevance, meaningful waste prevented, generalizable? If not, it
   stays a learning entry.
   The closing feature's fix-at reflections are an input here too —
   read them from the capped cells' `trace.mistakes` and from the run's
   own letter (mistake-fix-at D5). One occurrence is enough for them: a
   `check` or `architecture` reflection already has its backlog row
   from close (`bee backlog findings --feature <feature>`), so take it
   in-feature as a tiny cell that ships the check and mark that row
   done with the reason, or leave the row standing for grooming. A
   `doctrine` reflection routes through steps 3–4 unchanged; `none` is
   not promoted.
2. Mechanizable? A grep/lint line in a verify command, a guard, a hook
   denial → **promote as the check**, note the check's location in the
   learnings file, done. File the check as a tiny/small cell if it
   cannot ship in-feature. `.bee/expertise/static-rules.md` says which
   home to pick and how to prove the rule red, then green. It also says
   how to close the fix-at row the rule guards with
   `bee backlog fix-at close --layer <l> --title <t> --guard <what> --guard-cmd <command> --red-proof <red output> --commit <sha>`;
   use `bee backlog fix-at next` and `bee backlog fix-at promote` to
   pick and queue the next group.
3. Not mechanizable (judgment, taste, product intent) → promote as
   prose per the format below, routed to where it will be read:
   prose lands in a skill the run ACTUALLY OPENED (judged from the
   run's own record: the skill's SKILL.md read, a dispatch naming it,
   or a command the skill documents); a skill that exists and should
   have fired but was never opened earns `tune description: <skill path>`
   — a description edit so it triggers next time — never a body edit
   (text added to a skill nobody opens changes nothing). A finding
   routing to neither is filed as a learning rather than forced into
   a skill. (Reason prose survives without a mechanical owner: nothing
   in `hooks/` records a Skill invocation, and the cell field
   `affects_skills` records which skills the work EDITS, a different
   fact — so no mechanical owner exists today.)
4. Recurrence escalation: an ALREADY-promoted pattern whose violation
   happens again despite the doc never takes another doc line as the
   answer. Re-ask question 2 against the fresh evidence — can this
   recurrence become a hook denial, guard, doctor check, or test? Yes
   → that durable owner is the promotion, filed as a tiny/small cell
   when it cannot ship in-feature. No → prose survives only with a
   one-line recorded reason (in the learnings file or a decision log
   line) naming why no mechanical owner exists yet.

## Critical Promotion Format

**With a bundle:** author the promoted lesson as a pattern concept
under `docs/knowledge/patterns/`; the generated root index picks it up
on the next `bee knowledge index` — never append to
`critical-patterns.md`, which in a bundled repo is a pointer stub.
**With no bundle:** append this block to
`docs/history/learnings/critical-patterns.md`:

```markdown
## [YYYYMMDD] <Learning Title>
**Category:** pattern | decision | failure
**Feature:** <feature-name>
**Tags:** [tag1, tag2]

<2-4 sentence summary: what happened, root cause, and the future rule.>

**Full entry:** docs/history/learnings/YYYYMMDD-<slug>.md
```

The critical-patterns digest is injected into every session preamble —
every low-signal block taxes every future session. When in doubt, do
not promote.

## Decision Logging

```
bee decisions log --decision "..." --rationale "..." --relation supersedes:<id>|touches:<id>|none [--trigger <id>] [--alternatives "..."] [--confidence N]
```

- Log only decisions with forward force: conventions adopted,
  approaches rejected with reasons, constraints discovered. Gate audit,
  close/merge/release/scribing/promote/handoff bookkeeping and every
  `*-deferral` door note go to
  `bee audit log --kind <k> --feature <f> --note "<text>"`, never to a decision.
- `--relation` is required: `supersedes:<id>` retires an earlier
  decision here (or use `bee decisions supersede` instead — never
  rewrite the log), `touches:<id>` notes a related one without
  retiring it, `none` when nothing active is related. A deferral-shaped
  decision ("defer"/"for now"/"revisit when"/"later") also needs
  `--trigger <id>` naming a registered trigger (`bee triggers add`) —
  no deferred condition may exist outside that registry.
- Include `--alternatives` whenever real alternatives were weighed;
  add `--confidence N` when the evidence was partial.
- To change a past decision: `bee decisions supersede` — never rewrite
  the log.
- The logger rejects secret-like content and injection patterns; do
  not work around a rejection — redact instead.

## Friction Backlog Entry

Unresolved friction (from cell traces or the session) is filed so
grooming can hunt it later:

```
bee backlog add --type friction --severity <P1|P2|P3> --layer <layer> --title "<friction>" --detail "<predicted impact>" --feature <feature>
```

`layer` is optional but valuable: attribute the friction to exactly
one harness layer — `spec` (the task was underspecified), `context`
(the right information wasn't provided), `environment` (tooling/setup
failed), `verification` (feedback was missing or wrong), `state`
(continuity/records failed). Grooming aggregates these to find the
bottleneck layer.

## Recording a mistake

Record it when you notice it, with `bee mailbox reflect --wrong "<what went
wrong>" --better "<what would have been better>" --fix-at <layer>`. Name a
concrete thing in `--wrong` (a file, a command, something you saw), never "the
approach", and pick the strongest layer someone would build now
(`bee mailbox reflect --help`). A cap answers for its own cell (`--mistake
"<wrong> — <better>" --fix-at <layer>`, or `--no-mistakes`); a closing session
answers for named cells with `bee mailbox reflect --cell <ids>`. A user's
correction of how you worked is a mistake too: use `--source user` with their
own words in `--wrong`; an accepted P1 or P2 review finding takes
`--source review`; a key seen twice is a fix-first candidate.
