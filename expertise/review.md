# How to Review

Review exists to catch defects before they ship and to keep the codebase
honest. It is not commentary, not appreciation, and not a second design
pass. A review that produces one verified blocker is worth more than one
that produces thirty observations.

## Where to look

| Situation / goal | Entry |
|---|---|
| Deciding whether an observation is filable | What a finding is |
| Assigning blocker / major / minor | Severity calibration |
| Tempted to inflate, or torn between two levels | Severity is a spent signal |
| Reading a diff for defects | Adversarial reading |
| Building the list of what a correct change must handle | The 5-Layer rubric |
| The diff adds branches, guards, or a new case | The Truth Table Test |
| The change brings a thing into being or takes it away | The CRUD Lifecycle check |
| Auditing a plan's load-bearing claims table | Claims-table audit |
| About to file a suspected defect | Verify before reporting |
| Cannot fully verify a finding | Label uncertainty exactly |
| Writing the finding up | Evidence standards |
| Found a bug outside the requested scope | Scope discipline |
| Tempted to file formatting or naming notes | Style versus substance |
| The change is hard to trace, or adds a layer or a piece of state | Reader load |

## What a finding is

A finding is a claim about a defect, backed by a concrete failure
scenario: these inputs, in this state, produce this wrong outcome. If you
cannot state the scenario, you do not have a finding yet — you have a
suspicion, and suspicions are your own work queue, not the author's.

"This looks wrong" is not a finding. "This might race" is not a finding.
Compare:

> Weak: "The cache invalidation here seems fragile."
>
> Finding: "If `update()` is called between the read at line 41 and the
> write at line 48, the stale value is written back and the update is
> silently lost. Repro: two concurrent calls with the same key."

**The no-questions test:** could the author, reading only what you wrote,
reproduce the failure or trace the broken path without asking you a
single question? If not, keep working before you file it.

**Blocking feedback names its ground.** A finding that asks for rework cites an
unmet requirement, a credible failure path with material impact, or an exposed
safety boundary, and gives the observable consequence. A speculative, low-impact
corner case is not rework. A dismissed guess opens again only on new evidence,
a changed requirement or a changed scope
([behavior-acceptance.md](behavior-acceptance.md), "Which risks count").

**A finding also names what wrong means.** "Returns null" is only a defect
if the caller expects non-null; say which caller, and what breaks there.
Half of all disputed findings dissolve once the reviewer states the
expected behavior explicitly — sometimes because the reviewer discovers
the expectation was theirs alone.

## Severity calibration

Use three levels, and mean them:

- **Blocker** — merging this ships a defect or a data risk. Wrong
  results, corruption, data loss, a security hole, a broken contract
  that callers rely on. Blockers stop the merge; that is their whole
  meaning.
- **Major** — wrong under realistic conditions the change should
  handle: a plausible input class, a concurrent caller, a failure of a
  dependency it invokes. The happy path works; the realistic path does
  not.
- **Minor** — works, but costs the next reader or maintainer: a
  misleading name, an unproven edge case that matters, duplication that will
  drift, an error message that will send the debugger the wrong way.

Calibrate against consequence, not against how much the code offends
you. An ugly but correct function is minor. A tidy function that drops
an error on the floor is major or worse.

## Severity is a spent signal

Inflating severity destroys the channel. The first time an author
investigates a "blocker" and finds a style nit, every future blocker
from you gets triaged with suspicion — including the real one. Severity
is a signal you spend; spend it accurately. When genuinely torn between
two levels → pick the lower one and state the condition under which it
would be the higher: "minor, but major if this endpoint is exposed
publicly — I could not confirm which."

## Adversarial reading

Review against the requirement, not against the diff's own story. A diff
is a narrative written by its author; if you follow it line by line you
will check that the author did what they meant to do — which they almost
always did. The defects live in what the diff does not say.

Concretely:

- Start from the requirement or the bug report, not from the code. Write
  down what a correct change must handle. Then read the diff and check
  the list, not the diff.
- Ask what the change does NOT handle. Empty input, the largest input,
  the input that arrives twice, the call that fails halfway through, the
  caller that ignores the return value. Absence never shows up in a
  diff; you have to bring the checklist.
- Hunt the cases the author was least likely to have run. Authors test
  the path they built. If the change is about parsing, read what the
  malformed case does; if it is about retries, what a lost dependency
  does; if it touches time, what a boundary does — midnight, month-end, a
  DST shift.
- Check the edges of the diff, not just its middle. The lines just
  outside the changed region — the caller that now receives a new value,
  the cleanup that assumed the old shape — are where changes break
  things without touching them.

The author's tests tell you what the author worried about. Your job is
the worry they did not have.

## The 5-Layer rubric

**Five layers, and this file writes out none of them.** "Adversarial
reading" tells you to list what a correct change must handle before you
read the diff. This is the shape of that list — five layers, each one
already written down somewhere in this repo. Go to the home and read the
rule there. A second copy of a rule is the copy that goes stale.

| Layer | The question it asks | Where the rule already lives |
|---|---|---|
| Data contract | What does the store promise about this data, and what holds the promise? | [data.md](data.md) ("The store is a contract", "Constraints belong beside the data") |
| Happy path | Is the representative, intended use covered at its smallest demonstrating size? | [tests.md](tests.md) ("Choosing cases") |
| Failure edge | Empty, boundary, arrives twice, dependency dies halfway — which of these does the change meet? | [tests.md](tests.md) ("Choosing cases"); on `high-risk` work, `skills/bee-planning/references/edge-dimensions.md` ("The 12 Edge-Case Dimensions") |
| NFR | Speed, exposure, failure handling — the qualities no request names out loud | [performance.md](performance.md), [security.md](security.md), and the triggers in `skills/bee-reviewing/references/reviewing-reference.md` ("Conditional lenses — spawned by diff triggers") |
| Definition of done | What proof exists that this works, and who checked it? | `.bee/LEADER.md` ("Prove, then say so"; "done means done" under "Work in parallel, coordinate through the store"), and the cell's own `must_haves` |

The rubric earns its keep by finding the layer you skipped, never by
producing five sections of write-up. A layer the change does not touch
is answered "n/a" and left there. A layer it does touch, whose home
answer you cannot state, is where this review starts.

## The Truth Table Test

**Every branch the diff adds owes you its other side.** A condition
splits the world in two and the diff shows you one half. Write the
halves down: one row per branch, one column for the condition true, one
for the condition false, and fill every cell. An empty cell is the
finding.

Read for the shapes that hide a missing half:

- An `if` with no `else`, where falling through is a real outcome and
  nobody said what that outcome is.
- A guard that returns early and hands the caller a value it did not
  expect — a null, a zero, an empty list that reads as "none found"
  when it means "never looked".
- A chain of `else if` with no final `else`: the input that matches no
  arm does nothing at all, silently.
- A `switch` or `match` on a type that can grow — the case added next
  month lands in a default nobody chose for it.
- Two conditions read one at a time that can both be true. Two
  branches make four rows: A, B, both, neither.

For each empty cell, name the input that reaches it. That input is the
unproven scenario, and it is what turns the empty cell into a finding —
"What a finding is". If no input can reach the cell, the
branch is dead code: still a finding, at minor, and say which of the two
it is.

## The CRUD Lifecycle check

**Pick one thing the change touches and follow its whole life.** A diff
usually adds one verb — a create, or an update — and gets reviewed as
that one verb. The defects sit in the other three, which someone else
wrote earlier and nobody has read beside this change.

Take the record, the file, the session, the lock — whatever the change
brings into being — and walk all four:

- **Create.** What happens on a second create with the same identity —
  refuse, overwrite, or a duplicate nobody can tell apart?
- **Read.** What does a reader see between the create and the commit,
  and what comes back for a thing that does not exist: an error, or a
  shape that reads as empty?
- **Update.** Two updates at once — last write wins, or lost update?
  Does a half-applied update leave the thing in a shape no reader
  expects?
- **Delete.** What happens to whatever points at it? Is the delete real
  or a flag, and does every reader honor the flag? May a later create
  reuse the deleted identity?

Then close the loop the diff almost never closes: delete it, then create
it again. Re-create-after-delete is where stale caches, orphaned
children, and a unique constraint over soft-deleted rows all surface at
once. When the change owns only one of the four verbs, the other three
are still the requirement it must not break — file that as the caller's
expectation, not as an out-of-scope note.

## Claims-table audit

**Open every anchor. A quote nobody re-opened is not evidence.** A plan's
`## Load-bearing claims` table says the shape rests on these facts and
here is where each one was seen. The table is a promise about bytes on
disk, and the only way to audit a promise about bytes is to go read the
bytes. Reading the table and finding it well-formed audits nothing — the
binary already did that at the gate.

Row by row:

1. **Open the anchor.** `path:line` or `path:line-line` → open that file
   at those lines. A `ran` row → run that exact command again.
2. **Compare bytes, by the match rule.** The evidence column must be a
   verbatim byte substring of the anchored line(s); multi-line evidence
   joins the lines with `" / "`. Reflowed, trimmed, prettified, or
   paraphrased text is a MISMATCH. A dropped prefix is a mismatch. Close
   enough is a mismatch.
3. **File every mismatch as a BLOCKER.** Quote what the table claims and
   what the file actually says, on one line each. A wrong anchor and a
   wrong quote are the same finding at this severity: the shape rests on
   a fact nobody verified, and severity follows the load the claim
   carries, never the size of the diff between the two strings.

Then the **membership sweep**, the half no machine can run: read the
plan's prose — Approach, Discovery, Shape, the risk map — for a claim the
shape depends on that never became a row. "X already handles this",
"there is only one caller", "the format is stable" in prose, absent from
the table, is a BLOCKER: the table's rule is that every load-bearing
claim is a row, so a load-bearing claim in prose alone is the rule broken,
not an oversight. Say which sentence, and which row it should have been.

Two things this audit does NOT do. It does not re-argue the shape — that
belongs to the plan's own review. And it does not soften a mismatch
because the conclusion still looks right: a true conclusion resting on a
fabricated quote is the most expensive finding in this file, because the
next person will trust the next quote.

## Verify before reporting

Reproduce or trace every suspected defect before you file it. Run the
failing input if you can; if you cannot run it, walk the exact code path
by hand, line by line, and confirm each step of the failure actually
follows.

Plausible-but-wrong findings are expensive in a way that is easy to
underrate. Each one forces the author to do your verification for you,
burns their trust, and buries the real findings in the same report. A
review with three verified defects outranks one with three verified
defects and seven maybes — the maybes cost the three their credibility.

A dropped suspicion is still a result. When a suspected defect fails
verification and you drop it, RECORD the drop instead of discarding it:
the suspicion in one line, the `path:line` that raised it, and the reason
it went — what you checked, never a verdict word. "Traced `retry()`; the
guard at `src/net/retry.ts:118` already catches it" is a reason. "Not a
problem" is not. Return those records beside your findings; they are what
the report renders as its Dismissed section
(`skills/bee-reviewing/SKILL.md`, "Dismissed — show what the lead
rejected"). A silent drop is an invisible filter — the author never sees
the judgement, so they can never overturn it, and a wrong drop costs more
than a wrong finding because nothing reveals it.

## Label uncertainty exactly

Uncertainty is allowed; unlabeled uncertainty is not. When you cannot
fully verify → say exactly what you established, how far you proved it,
and where the check stopped.

**How far is a rung, not a mood.** "Confidence: medium" reports a
feeling. A rung reports what you did. Name the highest rung the claim
reached:

1. **said** — stated, nothing checked.
2. **pointed at the line** — the `path:line` that shows it is cited. A
   claims-table row with an anchor stands here.
3. **walked the failure** — the path from input to wrong outcome was
   traced by hand, step by step.
4. **ran it** — a command ran and showed the behavior. A claims-table
   `ran` row stands here.
5. **reproduced live** — the real product was driven and the wrong
   outcome seen.

Every finding that shows a rung also names its meaning in words — "rung
3 (walked the failure)", never a bare "rung 3" — so a reader who never
saw this ladder still knows what was done. Then say where the check
stopped: the next rung you did not reach, and why.

> "`parse()` returns `undefined` for empty string — rung 4 (ran it).
> Whether a live caller passes empty string — rung 2 (pointed at the
> line): no guard at `src/parse.ts:40`. Stopped: I did not trace every
> call site."

That report is useful. "This probably breaks on empty string" is not.

## Evidence standards

**Every finding cites file and line.** Not "the retry logic", but
`src/net/retry.ts:112`. A finding the author has to search for starts
its life as an argument.

**Quote the actual behavior, never a paraphrase.** Paraphrase is where
reviewer errors hide: you summarize what you think the code does, the
author reads the summary, and you argue about the summary instead of
the code. Paste the two lines in question, or the actual output, and
let them speak.

**Sketch the fix** — one or two lines is enough: "guard the empty case
before the loop", "take the lock across both operations". You do not
have to be right, and the author is free to fix it differently. The
point is diagnostic: a finding whose fix you cannot even sketch is
usually a finding you do not yet understand. Trying to sketch it is the
cheapest way to discover that — before the author does.

## Scope discipline

Review what was asked. If the request was "review the pagination
change", the verdict covers the pagination change — not the module's
architecture, not the neighboring function you happened to read.

When you spot a genuine bug in adjacent code → keep it, but keep it
apart. It goes in a separate section — "Out of scope, noted for
follow-up" — and it never counts against the verdict. Folding it in has
two failure modes: the change under review gets blocked for sins it did
not commit, and pre-existing defects get mislabeled as regressions,
which corrupts anyone later asking "when did this break?"

The verdict answers one question: is the change under review safe and
correct for what it claims to do? Everything else is a different
document.

## Style versus substance

**Follow the codebase's conventions, not yours.** Mechanical preferences
— formatting, naming patterns, import order, comment style — defer to
what the surrounding code does; check before filing a style note. If the
codebase writes it the author's way, there is no finding; if the
codebase is split, it is a convention question for the team, not a
review note for this author.

**Never trade a correctness finding for ten formatting notes.** A review
dominated by nits does damage twice: the author's attention budget is
finite and you just spent it on trivia, and the one major finding in the
pile reads as nit number eleven. If you have a major finding, lead with
it, and ask whether the nits are worth sending at all.

**Design disagreements are a middle category:** substantive, but not
defects. "I would have used a queue here" is not a finding unless you
can name what the current approach gets wrong — a scenario, a cost, a
maintenance trap. If you can, file it at honest severity. If you cannot,
it is a conversation, not a review note.

**A named smell vocabulary.** A documented repo standard always wins —
where it endorses something a smell below would flag, suppress the
smell. Every smell is a labelled heuristic ("possible Feature Envy"), a
judgement call, never a hard violation:

- **Mysterious Name** — a function, variable, or type whose name
  doesn't reveal what it does or holds -> rename it; if no honest name
  comes, the design's murky.
- **Duplicated Code** — the same logic shape appears in more than one
  place -> extract the shared shape, call it from both.
- **Feature Envy** — a method that reaches into another object's data
  more than its own -> move the method onto the data it envies.
- **Data Clumps** — the same few fields or params keep travelling
  together (a type wanting to be born) -> bundle them into one type,
  pass that.
- **Primitive Obsession** — a primitive or string standing in for a
  domain concept that deserves its own type -> give the concept its
  own small type.
- **Repeated Switches** — the same `switch`/`if`-cascade on the same
  type recurs across the code -> replace with polymorphism, or one map
  every site shares.
- **Shotgun Surgery** — one logical change forces scattered edits
  across many files -> gather what changes together into one module.
- **Divergent Change** — one file or module is edited for several
  unrelated reasons -> split so each module changes for one reason.
- **Speculative Generality** — abstraction, parameters, or hooks added
  for needs nothing yet has -> delete it; inline back until a real need
  shows.
- **Message Chains** — long `a.b().c().d()` navigation the caller
  shouldn't depend on -> hide the walk behind one method on the first
  object.
- **Middle Man** — a class or function that mostly just delegates
  onward -> cut it, call the real target direct.
- **Refused Bequest** — a subclass or implementer that ignores or
  overrides most of what it inherits -> drop the inheritance, use
  composition.
- **Swelling File** — the diff pushes a file toward a size a reader can
  no longer hold in their head -> split along the seam the new code
  opened, in this change.
- **Dual Path** — an old API or path kept alive beside its replacement,
  with no external consumer left -> delete the old path in the same
  change.

## Reader load

A diff is read far more often than it is written, so the cost that matters in
review is the work a future reader must do, not the line count or the
cyclomatic score. Measure it on two independent axes. **Layers to trace**: how
many indirections sit between a question and its answer. **State to hold**:
how much hidden or mutable context the reader must keep in their head. A flat
file with fifty globals can be as hard to reason about as a six-layer adapter
stack, so check both. The same limit holds for an agent reading the code:
working memory is finite for readers of every kind.

When the diff makes code harder to trace, look for these and name the one you
find:

- **A layer that does not earn its keep**: a wrapper with one caller, an
  adapter with no second implementation, indirection built for a future that
  never came. Ask for it to be inlined (see The Deletion Test in
  architecture.md).
- **A layer that repeats its neighbour**: the same methods and arguments one
  level up, with no change of abstraction. Pass-through layers add load
  without compression.
- **A broad interface that hides little**: the reader must learn the surface
  and the implementation. Prefer a boundary that hides a meaningful decision.
- **State wider than it needs to be**: prefer pure functions over mutation,
  locals over fields, fields over module state, module state over globals, and
  a derived value over a synced copy.
- **An invariant restated in every consumer** instead of named once at the
  boundary where the reader learns it.

Before accepting a new layer or a new piece of state, ask whether it removes
at least as much load somewhere else. The test for the change as a whole: can
a new reader say where X comes from, and what can change X, in under thirty
seconds? If not, the finding is to cut layers or cut state, and it is a
finding only when you can point at the line a reader gets lost on.
