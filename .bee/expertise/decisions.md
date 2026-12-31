# How to Make and Record Decisions

A decision record keeps a settled question settled: the code records only the
outcome, never the boundary, the rejected alternative or the reason.

## Where to look

| Situation / goal | Entry |
|---|---|
| Unsure whether a decision deserves a record | The recurrence test |
| A discussion produced several commitments | The granularity test |
| A decision just landed in conversation | Record at the moment of settlement |
| Writing the record itself | Anatomy of a good record |
| Recognizing a record that carries no weight | Anti-patterns |
| Downstream work meets a settled question | Locked versus open |
| About to ask "should I do X?" on work that can be undone | Never block on the human |
| A locked decision no longer fits the budget or reality | Reinterpretation is quiet narrowing |
| Changing a recorded decision | Superseding, not editing |
| Writing a change that exists to honor a decision | Cite the decision at the work |
| Referencing decisions in specs and guides | Prose states the rule; records hold the lineage |
| Tempted to record everything | When not to record |

## The recurrence test

Record a decision when it settles an ambiguity that someone — a teammate,
a reviewer, a future implementer, you in six weeks — will hit again. That
is the whole test. If the question will recur and the code alone cannot
answer it, the answer needs a home outside anyone's head.

The recurring questions are recognizable by shape: *which of two valid
approaches did we commit to* (soft delete vs hard delete), *where is the
line* (what counts as personally identifying data in our logs), *what did
we deliberately not do* (no retry on webhook delivery — the consumer
dedupes), *what does this word mean here* ("account" is the billing
entity, not the login).

**The rejected alternative is often the most valuable part.** Only the record
shows that the other way was considered and why it lost.

## The granularity test

One record names one choice and the boundary it draws. Not a meeting's
worth of narrative, not a design document, not three choices that
happened to be made the same afternoon.

The test: could someone cite this record to justify or reject a specific
change? "Timestamps are stored in UTC; conversion happens at render" —
citable. A reviewer can point at it and say "this diff violates it."
"We discussed the timestamp situation and aligned on an approach" — not
citable, because it does not say what the approach *is*.

**Never bundle.** If a discussion produced three commitments, that is
three records. Bundled records cannot be superseded independently.

## Record at the moment of settlement

The trigger is audible: when you hear or say "okay, so we'll do X" →
capture it before the conversation moves on. That sentence *is* the
record, missing only its boundary and its why.

Write the record when the decision lands — in the same working session,
while the alternatives and the reason are still sharp — not in a cleanup
pass at the end. The end-of-work version is reconstructed from memory,
and reconstruction loses precisely the parts that mattered: the boundary
cases, the rejected option, the "and we explicitly do NOT do X."

At the moment of settlement the record costs one line. Later the same question
costs the whole debate again, and a *different* answer then silently disagrees
with code built on the first one.

## Anatomy of a good record

Three parts, usually two to four lines total:

1. **The choice** — declarative, present tense, specific. "Retries use
   exponential backoff, capped at 5 attempts."
2. **The boundary** — where it applies and where it stops. "Applies to
   outbound webhooks only; internal queue consumers retry forever."
3. **One line of why** — the reason or the rejected alternative. "Capped
   because the downstream dedupes on id; infinite retry just delays the
   dead-letter alert."

The why tells a later reader what must still be true (or no longer true) for a
change to the decision to be safe.

Keep each part short enough that the record stays quotable. A record you
would paste whole into a review comment is the right size.

## Anti-patterns

- **The minutes entry.** "We discussed caching with the team and
  considered several options." No choice, no boundary, nothing citable.
  Delete it or finish it.
- **The decision buried in chat.** The choice was made, crisply, in a
  thread — and lives only there, unfindable in a month, invisible to
  anyone who was not in the room.
- **The code restatement.** "The function `parseConfig` parses the
  config." Records that restate code rot when the code changes and bury the
  real ones.
- **The aspirational record.** "We should eventually move to event
  sourcing." That is a wish, not a decision — nothing was settled, no
  boundary was drawn, nobody can act on it or violate it.

## Locked versus open

An open question can be argued; a locked decision can only be cited or
superseded. Work downstream of a locked decision builds on it *without
re-deriving it*.

## Never block on the human

When you are about to ask "should I do X?" about work that can be undone → do
X, show the result and say why. The human supervises asynchronously, and every
permission pause stalls the pipeline and makes the human the bottleneck.

- **Proceed, then present.** Do the work and show it; do not ask first.
- **Reserve questions for genuine ambiguity.** Ask only when intent cannot be
  inferred from the task, the records and the code, and then ask one short
  yes/no question, not a menu of options.
- **Name what you assumed.** The human reviews on their own schedule, and a
  call they cannot see is a call they cannot correct. Put the assumption where
  the review will read it; if it settles a rule others will build on, record it
  (Record at the moment of settlement).
- **Make the system self-healing.** When you notice a problem on the way, log
  it and fix it in the next round instead of stopping the run.

The boundaries hold. An irreversible action — a force-push, deleting
production data, a message sent outside the project — still needs
confirmation. A reversible one — writing code, editing notes, splitting a task
— proceeds. Product direction comes from the human, while execution does not
wait on it. A locked decision is never reinterpreted to get unblocked
(Reinterpretation is quiet narrowing), and the uat acceptance at `bee close`
stays the owner's at every gate-bypass level.

## Reinterpretation is quiet narrowing

When a locked decision turns out expensive → the words do not flex.
Locked means locked against reinterpretation too, and reinterpretation is
the subtle failure mode. "Support CSV export for all report types" does
not become "the three most common report types" because the full set
turned out to be expensive. That is quietly narrowing it to fit a budget. If
the decision as written no longer fits reality, that is real information: take
it to the decision's owner and get an explicit change. The one move never
available is honoring the words while shaving the meaning.

## Superseding, not editing

Decisions change; records of them do not. When a locked decision is
revisited → the owner supersedes it: a new record states the new choice
and points at the old one, and the old record stays, marked superseded.

Never edit the old record in place. Work built while it was in force is
explicable only with it.

**Superseding belongs to the decision's owner.** Anyone can propose it;
discovering mid-implementation that a decision is inconvenient is a
reason to raise it, never a license to override it.

## Cite the decision at the work

When a change exists to honor a decision → say so where the work is
described — in the plan item, the commit message, the PR description.
"Cap retries at 5 (per the webhook-retry decision)" turns a reviewer's
question from "why 5?" into a lookup. The citation completes a traceable
chain: requirement → decision → change.

## Prose states the rule; records hold the lineage

Citations belong at the *work* — commits, plans, reviews — not woven
through long-lived prose. Documentation, guides, and specs should state
the rule in full and let the decision record hold the lineage.

Inline decision numbers in prose rot silently when a decision is superseded.
Prose states the rule; the record, findable by topic, holds who decided it and
when.

## When not to record

Every trivial record dilutes the collection, until the important records are
not read either. Do not record:

- **Choices fully derivable from the code.** The function's behavior,
  the module layout, which library is imported. The code is the record,
  and it is always current.
- **Convention already written down elsewhere.** If the style guide says
  it, a decision record repeating it is a second copy that will drift.
- **Choices with no plausible second opinion.** Nobody will ever ask why
  the temp file is deleted after use. A record needs a question it
  answers; no question, no record.
- **Reversible micro-choices.** A variable name, a private helper's
  signature — anything the next person can change in five minutes
  without asking anyone.

Every record is one that someone might actually cite.
