# How to build a project's knowledge base

A knowledge base holds what is true *in this project* and expensive to re-derive.
It is not a wiki, not a changelog, and not a second copy of the code. The
question: what does the next person to open this repo — a teammate, a stranger,
an agent with no memory of yesterday — need to know that reading the code will
not tell them cheaply?

## Where to look

| Situation / goal | Entry |
|---|---|
| Deciding whether a fact belongs here at all | Two layers, one question each |
| A newcomer has no idea where anything is | The orientation file |
| A piece of work just finished | Harvest from what was observed |
| An entry is agent-written and a reader must judge it | Trust is recorded, never assumed |
| Tempted to write down a confidence, priority, or importance | Signals, not scores |
| About to write down something you learned | One fact, one home |
| The same lesson is being written or corrected a second time | Encode lessons in structure |
| The base has grown past a comfortable read | Route, never pile |
| Tempted to write down everything learned | What never enters |
| Something will be loaded into every session | The always-loaded budget |
| Deciding what a reader must tolerate versus what an author must supply | Read permissively, degrade rather than fail |
| An entry could go out of date and nobody would notice | Freshness is a date, not a feeling |
| A migration, rename, or rewrite just landed | Migrations are when the layer starts lying |
| An entry is now wrong or obsolete | Retire out loud |

## Two layers, one question each

Knowledge splits into two layers:

- **Craft knowledge** answers *how is this done well anywhere* — how to write
  a test, structure a module, judge a decision. It is written once, holds in
  every repo, and does not change when this project changes.
- **Project knowledge** answers *what is true here* — where the entry points
  are, which conventions the reviewers actually enforce, which trap cost
  someone a day last month, why a boundary sits where it sits.

**The transplant test** decides the layer: imagine the entry pasted into an
unrelated repo. If it still reads as sound advice, it is craft knowledge and does
not belong in the project base. If it becomes false or meaningless, it is project
knowledge, and this is its home.

## The orientation file

The base needs exactly one file that answers "where am I?": what the project does
in a paragraph, the entry points, a table of major components and where they
live, the conventions that hold across the codebase, the commands that build and
test, and the dependencies that matter. It is a map, not an audit: a reader
should finish it knowing which file to open next.

Two rules keep it from becoming a liability:

- **Derive it, do not maintain it.** Write it by reading the tree, and
  rewrite it the same way after any structural change. Never patch it line
  by line.
- **A wrong fact is worse than a missing one.** When you are unsure, write
  the gap.

Say in the file itself what it is a map *of* and how to re-derive it.

## Harvest from what was observed

Harvest from finished work while the evidence is still on disk. Rank the sources
by who observed them:

- **What an independent reader or a command saw** — review findings,
  verification output, a failing run. Strongest.
- **What a participant believed** — working notes, progress reports, a
  summary written by whoever did the work. Second: honest, and still
  self-assessed.
- **What was intended before contact** — the plan, the design doc, the
  estimate. Weakest. A claim that appears only in the plan is not a finding;
  it is an intention that was never tested against the work.

**Mine the project, not the change.** Ask what will still be true for the next
piece of work: a convention a reviewer enforced twice, a constraint the work
surfaced, a trap that cost real time. Files, ids, and line numbers are the
*evidence* for an entry, never the entry itself.

## Trust is recorded, never assumed

In a layer written by agents, record two facts separately:

- **Who produced the content, and when.** An agent and a model version, a
  script, or a person — plus the timestamp of the last meaningful change.
- **Who confirmed it, and when.** A different event with a different actor:
  a person signs off, a nightly job re-checks. Content can change without
  re-confirmation, and a fact can be re-confirmed without being rewritten,
  so one field cannot carry both.

From those two, a reader derives the tier: **nobody confirmed this** / **a
machine confirmed it** / **a person confirmed it**. Derive the tier, never store
it.

**Absence is information, not an error.** An entry with no confirmation is
*unconfirmed*, not invalid. It must never be indistinguishable from a confirmed
one.

```yaml
# Good — two events, two actors, two times. The tier is derivable.
generated: { by: agent/model-x, at: 2026-06-20T22:53:05Z }
verified:  { by: human:alex,    at: 2026-06-25T09:00:00Z }

# Bad — one field, and it silently answers neither question.
last_updated: 2026-06-25
```

## Signals, not scores

Do not store a judgment — a confidence number, a priority, an importance flag: it
is subjective, unportable, and goes stale silently.

Record the **objective signals** the judgment was made from — who authored
the source, how often it is actually exercised and over what window, when
the source itself last changed — and let each reader infer what they need
at read time, against their own question.

**A flag that most entries carry has stopped being a flag.** Watch the ratio;
when the marked share climbs, derive the ranking from signals instead.

## One fact, one home

Before writing anything, read what the base already holds for the area you
touched; each duplicate is maintained separately, and a changed fact must be
found in every copy.

When an existing entry is merely incomplete, **extend that entry** rather than
file a neighbor beside it. For a fact that contradicts an entry, replace the
line; never leave both standing.

## Encode lessons in structure

A lesson seen twice becomes structure, not a third sentence. Choose the strongest
form that fits:

1. **Architecture.** A change to the code or the data shape makes the mistake
   impossible to write.
2. **Check.** A test, hook, guard or doctor row catches the mistake the moment
   it happens.
3. **Doctrine.** Prose, and only when the lesson needs judgment that no
   machine can apply. Then make it prominent and show the failure it
   prevents.

This is the same ladder `bee mailbox reflect --fix-at` asks for: name the
layer that can enforce the correction, and pick the highest one available.

When the structural fix exists, delete the prose that taught the lesson.

## Route, never pile

Past a handful of entries, the index is the primary interface: one row per entry,
with the **situation that should send a reader to it** — not a summary of its
contents.

When a topic accumulates enough entries to need its own routing, give it a
directory and a topic file with its own index, and let the parent index point at
the topic, at every depth. A reader never scans a flat list of everything.

## What never enters

- **Anything the code already states plainly**, such as signatures and file
  names.
- **Craft advice.** It fails the transplant test above.
- **Unverified claims** — inferred from a design doc, assumed from a name,
  remembered without a source. Write what was seen, and name what it rests
  on.
- **Secrets, credentials, and personal data.** No redaction step downstream
  can be relied on to catch what was written here first.

## The always-loaded budget

Treat the size of the tier that every session loads as a hard budget: every
reader pays for it every time.

**A tier that admits most candidates has stopped classifying.** The test is not
"is this entry valuable?" but "is this worth *every* reader paying for it, on the
reads where it does not apply?" Almost always it is not, and the entry belongs
behind a routing trigger.

Prefer an executable check to a prose warning wherever the rule can be
mechanized; prose is the fallback for judgment, taste, and intent.

## Read permissively, degrade rather than fail

The read path never refuses an entry for a missing optional field, an unfamiliar
category, an extra key it does not recognize, or a link that no longer resolves.

The rule on write is the reverse:
**strict where the layer is authored, forgiving where it is read.** Check the
shape of what is authored, so authors learn immediately.

## Freshness is a date, not a feeling

Every entry that can expire carries **the date it expires on** — an absolute
date, not a duration.

Pair it with a coarse state — *draft* (not reviewed, may be incomplete),
*current*, *deprecated* (kept only for links and history) — and default a missing
state to *current*.

## Migrations are when the layer starts lying

Nothing tests the prose when code moves, so the knowledge layer is part of a
migration's scope, not follow-up work.

When it cannot be swept in the same pass, say so *in the affected files*: mark
them historical for the implementation they name, and state what is known to
still hold.

## Retire out loud

When a fact stops being true, replace it and say what replaced it; when a
practice is abandoned, record that and why. Do not rewrite the record silently.

An entry nobody can act on, nobody has verified, or nobody can date is a
liability: delete it.

## Patterns

Reusable patterns live in `knowledge/patterns/` as individual files. Each
line carries its load trigger — read a pattern only when its trigger
applies, never the whole directory.

- [attribution-that-survives-rewrites](knowledge/patterns/attribution-that-survives-rewrites.md)
  — read when an entry cites a source, or references another entry, in a
  layer that gets rewritten by something other than a careful human.
- [rules-that-ship-as-a-check](knowledge/patterns/rules-that-ship-as-a-check.md)
  — read when an entry states a rule a machine could enforce: a sanctioned
  computation, a required shape, a command that decides done.

The frontmatter families this guide describes — provenance, trust, lifecycle, and
the checkable-rule contract — are the shape of the Open Knowledge Format v0.2
specification. Adopting the format is optional.

## Related guides

- [documentation.md](documentation.md) — read when writing a single spec: what
  belongs in it, precision, currency, honest gaps.
- [decisions.md](decisions.md) — read when a choice settles and needs a
  record, or a recorded decision is being contested or superseded.
- [tests.md](tests.md) — read when the rule you are about to write down could
  be enforced by a test instead of remembered by a reader.
