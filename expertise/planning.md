# How to Shape Work

Planning is not paperwork. It is the act of choosing a shape for the work —
its size, its order, its boundaries — before any of it exists. A good shape
makes the work almost implement itself; a bad one guarantees rework no
amount of careful coding can recover. This guide is about choosing well.

## Where to look

| Situation / goal | Entry |
|---|---|
| Deciding how much process a request deserves | The smallest honest shape |
| Judging whether a change is riskier than it looks | Reading risk before it reads you |
| Tempted to give risky work a lighter shape | De-escalate on evidence, not optimism |
| Breaking a plan into pickable, provable pieces | What makes a good unit of work |
| Writing what a unit must keep versus how it is built | Lock the contract |
| Ordering units; deciding what to verify first | Build order versus discovery order |
| A sweep, migration or run of similar edits; ordering commits for a reviewer | Sequence work into verifiable units |
| Sequencing an addition, refactor or rewrite | Subtract before you add |
| A plan proposes phases, slices or expand-migrate-contract | Split only on a real dependency |
| A planned rewrite or migration with declared phase boundaries | Outcome-oriented execution |
| An interface is genuinely open on a standard or high-risk shape | Design it twice |
| A discovery-order unit needs a written answer before others proceed | Spike craft |
| Deciding how much detail later phases get | Plan the current slice; headline the rest |
| Starting anything user-visible | The walking skeleton |
| About to present a plan | The smaller-path question |
| Agreed work will not fit the time or size | Scope integrity: split, never shrink |
| Reality disagrees with an approved plan | Plans are contracts |
| Checking whether planning is finished | The cold-pickup test |

## The smallest honest shape

When sizing any incoming request → match ceremony to real risk, not to how
the request sounds. A one-line config change described in an excited
paragraph is still a one-line config change. A "quick tweak" to session
handling is not quick, no matter how it was phrased. The request's tone
carries zero information about its risk; the touched surfaces carry all
of it.

"Honest" is the load-bearing word. The smallest shape is not the one with
the least process — it is the smallest one that still covers what the work
actually endangers. Skipping a design pass on a rename is honest. Skipping
it on a schema change is not smaller, it is deferred and more expensive.

Default to the light end, then escalate on evidence. The reverse policy —
heavy ceremony by default, trimmed when someone complains — trains everyone
to route around the process, and then the process protects nothing.

## Reading risk before it reads you

Certain surfaces make work riskier than it looks, regardless of diff size.
When the work touches any of these → escalate the shape:

- **Auth, permissions, session handling.** Mistakes are silent and
  exploitable. There is no cosmetic change to an auth path.
- **Data model and migrations.** Code rolls back; data does not. A wrong
  column type shipped for a week is a week of corrupted rows.
- **Public contracts** — APIs, CLI flags, file formats, event schemas.
  Anything a consumer you can't see may depend on. Removing "unused"
  response fields is a breaking change until proven otherwise.
- **Cross-system boundaries.** Two services, a queue between them, a
  third-party API. Failure modes multiply at the seams, and the seams are
  exactly where local testing is weakest.
- **Behavior an existing test asserts.** The test is a signed statement
  that someone once cared. Changing the behavior means finding out why
  before deciding the test is merely stale.

Example: "add a `deleted_at` column and hide soft-deleted users" reads
like an afternoon. It touches the data model (migration), every query
that lists users (a contract with each caller), and probably an index.
The honest shape has a design step; the dishonest one has an incident.

## De-escalate on evidence, not optimism

When a risk surface seems not to apply → earn the lighter shape with
evidence, never with optimism. "The migration is additive and no query
filters on this column — verified by search" earns a lighter shape. "It's
probably fine" earns nothing.

## Design it twice

When a standard or high-risk shape has an interface that is genuinely
open — no locked decision and no existing pattern already dictates it →
do not commit to the first idea. Sketch 2-3 candidates alone, in the same
turn. Force each candidate into a radically different constraint, so the
shapes differ and are not the same shape three times. Blind lanes or parallel
workers run only when the owner asks, and then as the procedure in
`bee-hive/references/gates-and-delegation.md` ("Blind lanes and convergence")
says. The constraints are:

- **Minimize the interface.** Fewest entry points, most leverage per
  call.
- **Optimize the common case.** Make the default caller trivial; push
  complexity onto the rare path.
- **Ports and adapters.** Design around the seam so the far side can be
  swapped without touching callers.

Each candidate has the same four parts, so the comparison is apples to
apples: an interface sketch, a usage example, what it hides behind the
seam, and its tradeoffs.

Compare the three by **depth** (how much a caller gets per call),
**locality** (where a future change would concentrate), and **seam
placement** (what actually sits behind the boundary) — then recommend
one, with a stated reason. An opinionated read beats a menu; three
options with no verdict just moves the decision instead of making it.

Skip the move entirely when the interface is not actually open — a
locked decision or an existing pattern already dictates the shape, and more
candidates that confirm what is already fixed only spend time.

Example: an order-export module's public surface could return raw rows,
a formatted string, or a writer that takes a destination. Candidate A
minimizes to `exportOrders(filter) -> Csv`; candidate B optimizes the
common case with `exportOrdersToFile(filter, path)` plus a second,
rarely-used `exportOrdersToStream` for the one caller that needs it;
candidate C designs an `ExportWriter` port so a future format is a new
adapter, not a new function. Recommendation: B — the common case is one
call with zero setup, and the rare stream caller costs one extra
function rather than architecture every caller pays for.

## What makes a good unit of work

A unit of work is the atom of a plan: one thing a person or agent picks up,
finishes, and proves. Four properties make one good:

- **One outcome.** State it in a sentence with one verb. "Validate upload
  size on the server and return 413" is one outcome. "Fix uploads and
  clean up the handler" is two, and the second will be done badly while
  attention is on the first.
- **A verifiable exit state.** Before starting, you can write down the
  command or check that will prove it done — a test that flips green, an
  endpoint that returns the new field, a build that passes with the flag
  on. "Done when it feels solid" is not an exit state.
- **Explicit dependencies.** Name what must exist first. A unit that
  discovers its prerequisites mid-flight blocks, and blocked work rots.
- **Files named.** List where the change lands. This is the cheapest
  possible dry run: if you cannot name the files, you have not understood
  the work, and the plan is hiding a research task inside an
  implementation task. Split them.

Size follows from these properties rather than from a line-count rule: a
unit small enough to hold one outcome and one exit state is small enough.

## Lock the contract

A unit's action names the outcome and the contract the work must keep —
inputs, outputs, persisted state, error shape, and the tests that prove it.
It leaves internal structure to whoever builds it: helper names, the call
graph, variable placement, line-level edits. A structural choice belongs in
the plan only when it crosses a shared contract.

Read anchors that say where to look stay; they guide without binding. A
detail the plan never proved does not stay: the moment the action prescribes
it, it turns into a constraint. Test each line of the action: if it were
built differently and every contract test still passed, would anything
break? If nothing would, the line is implementation, and it comes out.

## Build order versus discovery order

Two orders matter, and they are usually different:

- **Build order** — what must exist before what can be written. The
  migration before the query; the interface before its two implementors.
- **Discovery order** — what you must *learn* before what can be decided.
  Whether the third-party API paginates before you design the sync loop.

Plans fail when they sequence only build order. If a decision in unit 4
depends on a fact nobody has verified, that verification is itself a unit,
and it goes first — usually as a spike with a written answer as its exit
state. **Front-load discovery:** the most expensive dependency is the one
you find at unit 4 that invalidates units 1 through 3.

**No edges means parallel.** Draw the dependency edges explicitly, then
look for what is *not* there: units with no edges between them can proceed
in parallel, and pretending otherwise serializes work for no reason.

## Sequence work into verifiable units

When work is a sweep, a migration or a run of similar edits, and when you
order commits and cells for a reviewer → cut it into small units that each end
in a state you can check, and do not advance until the current unit is green.
One discipline, two altitudes: how you execute and how you deliver.

**Execution.** Check each change with its quick check before starting the next
(wider runs wait: [behavior-acceptance.md](behavior-acceptance.md), "Three
times to verify"). Never batch the edits and check once at the end. Each unit is a before and after bracket: a
known-good state, one change, run the check, then proceed. Start from a clean
base first, so every check measures against the real baseline and not against
leftover failures. When a lever does the edits (Build the lever), the per-unit
check is nearly free; run it anyway.

**Delivery.** Order commits, and the cells that produce them, in the order
that proves the work. The canonical shape is the observed red first and the
fix on top: the first unit shows the bug is real (red, from a command, journey,
contract or test), the next shows it resolved (green), so a reviewer sees both
the problem and the proof (Red before green in `tests.md`). Other story orders: a subtraction before the
reshape (Subtract before you add), a baseline capture before the treatment,
the scaffold before the feature. Each commit lands on its own, and the
sequence reads as an argument.

The pattern in three lines:

- Pick the smallest unit that ends in a check: an edit and its check, or a
  commit that stands alone.
- Verify before advancing: red to green per unit, never deferred to a final
  batch.
- Order the units so the sequence builds confidence by itself, for you while
  you execute and for the reviewer reading it.

**Why.** A break caught at the unit that caused it is cheap to localize. A
break caught after a batch is buried, and you have already built further on a
broken base. Sequencing the same units into a delivery a reviewer can replay
turns "trust me" into "watch it go red, then green."

This is the sequencing complement to Prove it works in `tests.md`, which keeps
each check real, and to Build the lever, which makes the per-unit check cheap.
A unit that cannot be checked alone is not a unit; fold it into the one before
(Split only on a real dependency).

## Split only on a real dependency

A phase, a slice, or an
expand-migrate-contract sequence needs a real dependency: a persisted-data
migration, a consumer outside this change (another live worktree, an
external client, a published contract), or a compatibility window. Without
one, the change lands as one coordinated change, proved by the compiler and
the tests. Ask the removal test of every phase and slice: if we skip it and
go straight to the final state, what breaks? Nothing breaks → it is not a
phase. A temporary bridge left in the tree is filed with `bee backlog add`,
naming its removal condition, and cited from the owning concept.

**Expand, migrate, contract.** When a real dependency holds, a wide
refactor — a rename or a signature change touching many call sites — never
goes in one red-to-green step. Expand: add the new form beside the old, so nothing breaks. Migrate:
move callers over in batches sized by blast radius, one small reversible
step at a time. Contract: delete the old form once no caller remains. Full
green is promised only at contract, never mid-migration. The prefactor
mantra names the step before expand: make the change easy, then make the
easy change.

## Outcome-oriented execution

For a planned rewrite or migration with explicit phase boundaries, aim at the
intended, verifiable end state, not at keeping every intermediate state
smooth. Holding each step fully stable usually means writing temporary
compatibility code, and that code outlives the migration as debt. Converge
on the target architecture and prove it at the boundaries the plan names.

- **End-state integrity over transitional stability.** Breakage between
  steps is acceptable when it is planned, scoped and reversible.
- **Declare where breakage is acceptable.** The plan names the phases that
  may be red and the step that must be green again; a break nobody declared
  is a defect.
- **Keep high-signal checks on what you are touching.** The areas the
  migration is actively changing keep their focused tests running; the rest
  waits for the boundary.
- **Verify in full at the end.** The plan closes only on the full static and
  runtime verification, never on the last step looking right.

This applies only to a plan with phases that a real dependency forces (see
Split only on a real dependency); with none, the change lands whole and the
compiler and tests carry it. It never covers a user-facing surface another
worktree or client depends on mid-migration.

## Spike craft

Build order versus discovery order names the spike as the unit that answers an unverified
fact before the units depending on it proceed. This is its craft.

A spike answers exactly **one named question** — write the question down
before touching code. A spike that starts without a written question is
not a spike; it is unstructured exploration that happens to produce a
diff, and it will not be obvious afterward whether it answered anything.

The question's shape decides the spike's shape:

- **A logic or state question** — "does this reducer handle X then Y,"
  "can this data model represent the case where..." → build the smallest
  pure module that embodies the model, plus the thinnest runnable shell
  that can exercise it end to end. The module is the part worth keeping;
  the shell exists only to drive it.
- **A UI or shape question** — "what should this look like" → build 2-3
  structurally different variants: different layout, different
  information hierarchy, different primary affordance. Variants that
  differ only in color or copy answer nothing — that is a tweak wearing
  a spike's clothes. More than five variants stops being different and
  starts being noise.

Both shapes share the same restraint: no tests, no error handling beyond
what keeps the thing runnable, no abstractions. A spike exists to learn
one thing fast; polish spent on code about to be thrown away is waste,
and an abstraction built on a model nobody has validated yet is a guess
wearing architecture's clothes.

On completion, capture the validated decision — the answer and the
question it settled — in the decision log or CONTEXT.md, and fold the
decision into real work. The spike itself never merges: it stays under
`.bee/spikes/` or a throwaway branch, cited afterward as a primary
source rather than reconstructed from memory.

## Plan the current slice; headline the rest

When the plan reaches past the current slice → drop to headlines. Detail
decays: every specific decision made about phase 3 — file names, function
signatures, edge-case handling — is a bet placed before phase 1 has taught
you anything. Most of those bets lose, and each loss costs twice: once to
write, once to notice it is now wrong and misleading.

So plan asymmetrically. The current slice gets full resolution: units,
dependencies, files, exit states. Later slices get headlines — one line
each stating the outcome, enough to prove the sequence is sane and the
current slice isn't painting anything into a corner. "Slice 3: replace
the polling loop with the webhook, remove the poller" is a fine headline.
Its unit breakdown, written today, is waste with a due date.

## Subtract before you add

When a change would add to a system, look first at what can leave it. Removal
is the cheapest work in the plan and it makes every later step smaller.

- **Remove before you build.** Put the deletion step ahead of the
  construction step, so the new work lands on the simpler base.
- **Reach the minimum before you polish.** Get the smallest version working,
  then decide what quality it deserves. Polish on a version that later shrinks
  is lost.
- **Build for use you have seen.** An edge case nobody has hit is a guess; wait
  until it appears.
- **Add no guard or parser the contract does not ask for.** Each one is code
  to read, test and keep true for a case the contract never named.
- **Delete a stub with no content.** A reference that holds nothing the reader
  cannot already find elsewhere is removed, not left as a placeholder.

Leave the design a little simpler than you found it: the same capability
behind the same surface or a smaller one.

## Build the lever

When a unit of work repeats many times and is not obvious at a glance — a
rename that must respect scope, a migration over thousands of records, the
same rewrite across many files — plan a tool, not a hand pass.

1. **Do one unit by hand.** It is the specification: the correct result,
   including the edge the tool must respect.
2. **Build the tool and run it on that unit.** Its output must match the hand
   result before it touches anything else.
3. **Run it on the rest, then check a sample** against the same standard.

Keep the tool where the next person can rerun it, and name it in the cell's
`verify` line. Skip the lever when the work is a few obvious edits: a tool
that costs more than the work it replaces is waste too.

## The walking skeleton

For anything user-visible, the first slice is the thinnest end-to-end path
that actually runs: real request in, real behavior out, every layer touched
once. Not mocks, not stubs, not "the backend part first" — a narrow tunnel
through the whole system that a user (or a test acting as one) can traverse.

Example: for "CSV export of orders," the skeleton is a button that
downloads a real CSV containing one hard-coded-query column of real data.
No filters, no streaming, no encoding options. It is small and unimpressive
and it proves the route, the auth, the query path, and the download
plumbing all connect — the four places the surprises live.

Structural work — abstractions, generalization, performance — rides
*after* proof of life, because until the skeleton walks you do not know
which structure the system needs. Abstractions designed before the first
end-to-end pass are guesses wearing architecture's clothes; half of them
generalize the wrong axis, and by then they have dependents.

## The smaller-path question

Before presenting any plan, ask once, explicitly: *is there a cheaper
shape that still honors every constraint?* Not a cheaper shape that drops
a requirement — one that meets all of them with less machinery.

Answer with one line of evidence, not a feeling. "No — the requirement to
keep old links working forces the redirect table; nothing smaller
preserves them" is an answer. "This seems about right" is not; go look.
Common cheaper shapes hide in plain sight: an existing mechanism that
already does 80% of this, a config value instead of a subsystem, deleting
the thing instead of fixing it.

If the question finds a smaller path, redraft. The ten minutes of
redrafting is the highest-leverage time in the entire effort — every unit
you delete now is a unit nobody implements, reviews, or maintains.

## Scope integrity: split, never shrink

When agreed work will not fit the time or size available → there are
exactly two honest moves: split it into slices, or renegotiate it with
whoever owns the requirement. There is no third move where the plan
quietly delivers less than what was agreed and hopes the gap goes
unnoticed. Silent shrinkage is the most corrosive planning failure,
because the owner's mental model and the actual system diverge without
either party knowing.

Splitting is not shrinking. "Search ships this slice without typo
tolerance; typo tolerance is slice 2, here is its headline" preserves the
full commitment and makes the deferral a visible, reversible decision.
Propose the slice boundary — you know where the natural seams are — but
the *choice* of what waits belongs to the owner, because only the owner
knows which half of the value was the point.

## Plans are contracts

A plan the owner approved is a fixed point. It stays byte-stable from the
moment of approval; the approved text is what "on plan" means, and it is
the only thing drift can be measured against. If the artifact quietly
evolves under the work, "we followed the plan" becomes unfalsifiable.

Reality will still disagree with the plan — that is expected and fine.
When it does → the change is a new decision made in the open: state what
changed, why, and what it displaces, and get the owner's yes. Then the
plan is amended as a visible edit. What is never fine is discovering the
change in the diff. An edited plan and a changed plan look identical in
the file; only the conversation around them distinguishes a decision from
a drift.

## The cold-pickup test

The final check on any plan: could someone with zero conversation history
— none of the chat, none of the whiteboard, none of what "we all know" —
implement each unit correctly from the written artifacts alone?

Walk each unit and ask what an outsider would have to guess. Every guess
is a hole. The usual holes: a term of art defined only in discussion
("the *legacy* importer — which of the three old ones?"), a constraint
everyone agreed to verbally, an exit state that lives in someone's head,
a "the obvious place" that is obvious to exactly one person.

This is not bureaucracy; it is the definition of whether planning is
finished. A plan that requires its author standing next to it is not a
plan — it is a promise to be interrupted. Work that passes cold pickup
can be handed to anyone, parallelized freely, and resumed after a month.
Work that fails it has a single point of failure, and it is you.
