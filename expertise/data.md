# Working with data

Stored data outlives the code that writes it.

## Where to look

| Situation / goal | Entry |
|---|---|
| Designing a new table, collection, or document shape | The store is a contract |
| Deciding how to structure entities and their relations | Model the facts, not the screens |
| Tempted to enforce a rule only in application code | Constraints belong beside the data |
| Choosing a primary key, or "should this be unique?" | Keys are claims about the world |
| A query is slow, or someone proposes adding an index | Index the query you actually run |
| A list page issues one query per row | The N+1 is a shape |
| Two writes must both happen or neither | Name the transaction boundary |
| Two sessions can update the same record | The anomalies worth knowing by name |
| Changing a column, table, or field that is already live | Expand, migrate, contract |
| Rewriting rows in bulk | Backfills are jobs, not statements |
| A record must go away | Deletion is a decision, not a DELETE |
| Storing a timestamp, or comparing two of them | Time is not a number |
| A fix is believed to be faster | Read the plan before believing the fix |
| Data exists that no code could recreate | A backup is a restore you have performed |
| Judging a schema you did not design | Reading a schema you inherited |

## The store is a contract

When designing any persistent shape — a table, a collection, a document, a file
format, an event payload → treat it as a published interface. Reports, exports,
backfills, the next service, and a human with a query console read it too, so a
reader must understand the schema without the writer's source code beside them.

Names carry meaning to strangers: `payment_status`, not `status`; never a
boolean called `flag`. Change a shape you would be embarrassed to document now,
while it is small.

## Model the facts, not the screens

When the entities are being drawn from a mockup, an API response, or a form →
model what is *true about the world*, and let each view assemble itself from
those facts. A schema that mirrors a screen migrates on every redesign.

The test for a fact: could two different features disagree about it? "The order
total" is a fact. "The order summary card" is a screen. Store one row per
real-world occurrence and let the card be a query.

**Denormalize deliberately, and name the owner.** A cached count, a price
snapshot at purchase time, or a materialized rollup is legitimate only while you
can say in one sentence *who updates this copy, and what happens when that
update fails?*

A *snapshot* and a *cache* look identical in the schema and are opposites in
meaning: the price on an order line is frozen and must never be refreshed; a
denormalized comment count is live and must never go stale. Say which one it is
in the column's own name or comment.

## Constraints belong beside the data

When a rule is invariant — never null, unique together, a reference that must
point at a real row → declare it in the store, not only in the code path that
writes it. The store also guards the migration script, the admin console, the
backfill job, the manual fix, and the next service.

Use any schema mechanism the same way — a typed column, a check constraint, a
foreign key, a unique index, a document schema validator. Keep policy that
legitimately varies (a discount ceiling, a rate limit) out of constraints.

**A constraint you cannot add is a finding.** When a NOT NULL or a unique index
fails on existing rows, the invariant is already violated in production. Fix the
rows first, then add the constraint; never settle for "we'll enforce it in
code".

## Keys are claims about the world

When choosing a primary key → prefer an identifier with no meaning, a generated
id. Real-world attributes — an email, a phone number, a country-plus-code
tuple — change.

Before declaring a unique index, ask what happens when the world produces a
duplicate: two people share a phone number, one person holds two accounts, a
soft-deleted row still occupies its slot. If the answer is "the write fails and
a user is stuck", the constraint is wrong or needs a partial form that excludes
the deleted rows.

**Ids that leave the system are part of the interface.** When an id is exposed
externally, prefer one that is unguessable and carries no volume signal;
changing it later means changing every bookmarked link.

## Index the query you actually run

When a read is slow → look at the query first and the index second. An index
helps only queries whose filters and ordering match its leading columns. Three
things decide whether it helps:

- **Selectivity.** An index earns its keep when it eliminates most rows.
- **Leading column order.** A composite index on `(a, b)` serves filters
  on `a` and on `a, b`, not on `b` alone. Order the columns by how
  queries filter, equality columns first.
- **What the query needs back.** When every returned column is in the
  index, the store answers from the index alone, so a slightly wider
  index can beat a narrow one.

Every index costs every insert, update, and delete, so audit both ways: find the
queries with no supporting index, and the indexes no query uses.

## The N+1 is a shape

When code touches the store inside a loop over a result set → it is the N+1
shape: one query for the list, then one more per item.

Fetch the related data in one round trip keyed by the whole set, then join in
memory. The shape also hides in a lazily-loaded relation touched during
serialization, a permission check inside a formatter, or a helper that looks
pure and issues a query. When a request's query count scales with its result
count, you have it.

## Name the transaction boundary

When two or more writes must not be observed half-done → wrap them in one
transaction, and state in a sentence the invariant it protects: "The ledger must
never show a debit without its credit", not "both writes are related".

Hold a transaction for as short a time as possible. Never hold one across an
operation you do not control — a network call, a queue publish, a third-party
API: the remote call can succeed while the local transaction rolls back.

**Cross-system consistency needs a different tool.** When the work spans a store
and something else, a transaction cannot span them. Make each step idempotent
and retryable, record intent before acting, and reconcile: write "we are about
to charge" durably, then charge, then record the outcome. On recovery, the
intent record tells you what to check.

## The anomalies worth knowing by name

When two sessions can touch the same data → know which of these you are
exposed to, because each has a different fix:

- **Lost update** — two sessions read a value, both compute from it, and
  the second write erases the first. Fix by making the update itself
  atomic (`set x = x - 1`, not read-then-write) or by version-checking
  the row on write.
- **Write skew** — two sessions each read a set, each individually
  satisfies a rule, and their combined writes break it. The classic is
  two "last" resources booked at once. Fix by locking the *set* being
  reasoned about, or by moving the rule into a constraint the store
  itself enforces.
- **Phantom read** — a query run twice inside one transaction sees rows
  that were not there before, because another session inserted them.

Default isolation levels are usually weaker than people assume. Ask the local
question: *if two copies of this request ran at the same instant, what would be
wrong afterward?* Then make that outcome impossible — with an atomic operation,
a constraint, or an explicit lock, in that order of preference.

## Expand, migrate, contract

When changing a shape that is already live → never do it in one step: old and
new code run together during any deploy. Use three deployable phases:

1. **Expand.** Add the new column, table, or field. It is nullable or
   defaulted, nothing reads it yet, and old code is unaffected.
2. **Migrate.** Write to both shapes; backfill the existing rows; move
   readers to the new shape once it is complete and verified.
3. **Contract.** When nothing reads or writes the old shape, remove it.

Each phase ships and is reversible on its own.

**Every migration is code, and code that has never been rehearsed is a guess.**
Before production, run it against a copy shaped like production — same row
counts, data skew, and indexes — because lock time and duration depend on scale.

## Backfills are jobs, not statements

When existing rows must be rewritten in bulk → treat it as a program
with four properties, never as a single statement left running in a
console:

- **Batched**, so no one statement locks a large range or exhausts
  memory.
- **Resumable**, recording its own progress, so an interruption costs one
  batch rather than the whole run.
- **Idempotent**, so re-running an already-processed batch changes
  nothing — it will be re-run, by a retry or by a human who lost the
  terminal.
- **Throttled and observable**, with a visible rate and a way to stop it,
  because the backfill shares its capacity with live traffic.

Verify by counting what remains, never by trusting the job's own log: the
completion check is a query that finds zero unmigrated rows.

## Deletion is a decision, not a DELETE

When a record must go away → decide explicitly which kind of gone it is. Hard
deletion satisfies "erase my data" obligations and destroys the audit trail.
Soft deletion keeps history, and then every query needs the filter and every
unique index a partial form.

Answer three questions before either: what must survive the deletion for audit
or legal reasons; what happens to rows that reference this one (cascade, orphan,
or refuse); and how long the data is kept when the answer is "not forever."
Write the retention down.

## Time is not a number

When storing an instant → store it as an unambiguous absolute instant, and store
the *intent* separately when the intent is local: "9:00 in Berlin" is lost if
the offset rules change and you stored only the instant.

A day is not always 24 hours, a local time can occur twice or not at all across
an offset change, adding 86400 seconds is wrong at those boundaries, and "today"
depends on who is asking. Choose the user's timezone or the system's
deliberately, never by the runtime default.

## Read the plan before believing the fix

When a query change is believed to be faster → ask the store how it will execute
the query, before and after.

Compare estimates against actuals — a plan that expects 10 rows and processes
400,000 is running on stale statistics, and the fix is refreshing them, not
rewriting the query. Compare at realistic scale: on a small table the store
scans, so a development plan tells you nothing about production.

## A backup is a restore you have performed

When data exists that no code could recreate → the question is "when did we last
restore?", not "are we backing up?"

Restore it, on a schedule, into a scratch environment, and check the data is
actually there. State how much data you can afford to lose and how long a
restore takes, from the procedure you have rehearsed.

## Reading a schema you inherited

When judging a store you did not design → read it in this order: the tables and
their row counts, then the constraints and indexes, then the queries in the hot
paths, and only then the application code.

Look for the tells: a column whose name no longer matches its contents, two
columns that must agree with no constraint saying so, a nullable column that is
never null in practice, an index nothing uses, an enum with a value the code
cannot produce. Before removing any of them, find out why it was put there.
