# Interfaces between systems

Design for the caller, then keep the promise: a published interface can only be
extended, deprecated, or broken.

The rules apply to any contract crossing an ownership boundary — an HTTP API, an
RPC service, a message on a queue, a webhook, a library's public functions, a
command-line tool's flags and output. "Ours calls ours" does not exempt a
contract.

## Where to look

| Situation / goal | Entry |
|---|---|
| Designing a new endpoint, method, or message | Design from the caller's job |
| Choosing between resource, RPC, or query styles | One shape per surface |
| Deciding what an operation returns when it fails | The error contract is half the interface |
| An operation creates, charges, sends, or mutates | Every unsafe operation needs a retry story |
| Calling something you do not control | Every call out is a call that hangs |
| A retry is being added | Retry the safe, back off, give up out loud |
| Changing a field, response, or parameter already in use | What you may add, what you may never change |
| A change cannot be made compatibly | Version when you break, not when you change |
| Returning a list | No unbounded response |
| A request does several things and some succeed | Partial failure is a state you must name |
| The operation takes longer than a request should | Long work gets a handle |
| Emitting events or webhooks to others | Events are at-least-once and out of order |
| Removing something callers still use | Deprecation is a schedule, not an announcement |
| Judging an interface you did not design | Reading an interface you inherited |

## Design from the caller's job

When designing any new surface → start from what the caller is trying to
accomplish, in their vocabulary, and work backward to the storage. Never mirror
the provider's tables, internal services, or team boundaries.

The test is a sentence: *what does one call let someone finish?* If the answer
needs "and then they call", the surface is a database with network latency. A
caller must not need the provider's join order, its enum encodings, or which of
its services owns what.

Design the common case to be one call, and let the rare case be several.

## One shape per surface

When choosing between styles — resources with standard verbs, named procedures,
a query language, an event stream → pick by what the domain actually is, then
apply the choice consistently across the whole surface. Resource-shaped works
when the domain is genuinely things with lifecycles; procedure-shaped when it is
genuinely actions; a query language when callers legitimately need to shape
their own reads and you can afford the cost of unpredictable queries.

The rule that matters more than the choice: **consistency beats correctness at
the margins.** Pick the convention, write it down once, and make the odd case
conform or justify itself in the docs.

Within a surface, keep naming, casing, date formats, id formats, null
semantics, and pagination identical everywhere.

## The error contract is half the interface

When defining what an operation returns → define its failures with the same care
as its successes.

Every error should answer four questions:

- **What kind of failure is this** — a stable, machine-readable code the
  caller can branch on, chosen from a documented set. Not the HTTP status
  alone; not the prose.
- **What exactly was wrong** — which field, which value, which
  constraint: "`start_date` must be before `end_date`", not "Invalid
  request".
- **Is retrying meaningful** — the caller must be able to distinguish
  "your request is wrong, never send it again" from "we are briefly
  unavailable, try in a moment" without guessing from a status code.
- **How to find this occurrence** — a correlation id the caller can quote
  in a ticket, matching one you can search in your own logs.

Keep the codes stable: renaming one a caller branches on is a breaking change
even though nothing in the schema moved. Keep a code for the program and a
message for the human, never one string trying to be both.

## Every unsafe operation needs a retry story

When an operation creates, charges, sends, or otherwise changes the world →
assume it will be delivered more than once, and decide now what the second
delivery does. A caller whose connection drops cannot tell success from failure,
so they retry or lose the operation.

The general fix is a **caller-supplied idempotency key**: one unique key per
logical operation, recorded with its outcome, so a repeat returns the original
outcome instead of doing the work again. Three details decide whether it works —
the key is recorded in the same transaction as the effect, a repeat with the
*same* key but a *different* body is rejected rather than silently ignored, and
the retention window is documented so callers know how long a retry stays safe.

Where a key is impractical, the fallback is a natural uniqueness
constraint in the store — the same order can only exist once — which
turns a duplicate into a constraint violation you can translate into the
original success.

## Every call out is a call that hangs

When calling anything you do not control → set an explicit timeout. A call with
no timeout does not fail; it holds a worker and a connection until one slow
dependency becomes an outage.

Choose the number from the caller's tolerance, not from the callee's average.
Make the budget add up: if the incoming request must answer in two seconds, the
downstream calls it makes cannot each be allowed three. When a request has spent
its budget, stop early.

**Isolate what can stall.** Bound the concurrency spent on each dependency, so a
stuck one degrades a feature instead of the system, and let a dependency that
fails consistently be skipped for a while rather than retried by every request
in parallel.

## Retry the safe, back off, give up out loud

When adding a retry → answer three questions first.

*Is this safe to repeat?* Only retry operations that are idempotent by nature or
protected by a key.

*Is this worth repeating?* Retry only failures that plausibly resolve on their
own — timeouts, connection resets, explicit "busy" or "unavailable" responses,
never a rejection for bad input.

*What stops the retries?* A bounded count, growing delays, and random jitter on
each delay. Beyond the bound, fail — and say which dependency failed and how
many attempts it got. Never swallow the final error.

## What you may add, what you may never change

When changing an interface that already has callers → check what those callers
already depend on:

**Safe:** adding a new optional field to a request; adding a new field to
a response; adding a new operation; accepting a value you previously
rejected; returning a new error code that only occurs for new inputs.

**Breaking:** removing or renaming anything; making an optional input
required; changing a type, format, or unit; narrowing what you accept;
changing the meaning of an existing value; adding a required field;
changing default behavior when a field is absent.

Two silent breakages pass review by looking like nothing. **Never repurpose a
field** — a column that meant "cents" and now means "dollars", or a status that
gains a new meaning for an old value, breaks the contract while the schema stays
identical. And **never let a response shrink under a filter** — dropping a field
that is "usually null" breaks the caller who read it.

The mirror rule for consumers is to be **a tolerant reader**: ignore fields you
do not recognize rather than failing on them, and do not assume the absence of a
field is impossible.

## Version when you break, not when you change

When a change cannot be made compatibly → introduce a new version. Every live
version is a code path to maintain and test, so exhaust the additive path
first — a new optional parameter, a new field beside the old, a new operation
with the better shape.

When a version is needed: version the whole surface at a coarse grain, not each
operation separately. Make the new version the only place new work lands. Decide
the retirement date when you ship the replacement.

## No unbounded response

When an operation returns a collection → cap it, always, with a documented
default and maximum.

Prefer an opaque cursor anchored to a stable sort over a numeric offset: rows
inserted or deleted between offset pages make callers skip or repeat items,
silently. Document what happens when a caller holds a cursor for a long time.

Say explicitly whether a total count is available.

## Partial failure is a state you must name

When one request does several things — a bulk create, a batch update, a
fan-out — decide and document which contract it offers: all of it happens or
none of it does, or each item succeeds and fails on its own.

If it is all-or-nothing, the whole batch must be able to roll back — which
usually rules out fanning out to systems you do not control. If it is per-item,
the response must carry a result *per item*, keyed so the caller can match it to
what they sent, and the overall status must not read as plain success.

## Long work gets a handle

When an operation takes longer than a caller should hold a connection → accept
the work, return an identifier immediately, and give the caller a way to learn
the outcome: a status to poll, or a callback.

The status must distinguish *queued*, *running*, *succeeded*, and *failed with a
reason*. The identifier must be usable after a restart on either side. Accepting
the work must itself be idempotent.

## Events are at-least-once and out of order

When emitting events — webhooks, queue messages, streams → publish the
guarantees you actually provide. A consumer must assume every event may arrive
more than once, out of order, and late.

The producer gives every event a stable id, includes the data the consumer needs
to act plus enough to detect staleness (a version or timestamp of the entity),
and lets consumers verify the sender. A consumer drops an old event rather than
overwriting newer state.

On the receiving side, acknowledge only after the work is durably recorded, and
make handling idempotent.

## Deprecation is a schedule, not an announcement

When removing something callers use → a deprecation needs four elements: a named
replacement (never "this is going away" alone), a date, a signal in the
interface itself, and **telemetry per caller** so you know who is still on it.

You cannot responsibly remove what you cannot see being used; "we announced it"
is not evidence. When the date arrives and callers remain, extend or break with
warning; make that choice deliberately, and make it once.

## Reading an interface you inherited

When judging a surface you did not design → read it in the order a caller would
meet it. Take the three most common operations and write out what a caller must
do to accomplish one real task; count the round trips and the provider trivia
they need.

Then check: are errors machine-branchable and stable; do unsafe operations have
a retry story; does every list have a bound; are there fields whose name no
longer matches their contents; do two operations disagree about casing, dates,
or null; is anything documented that no longer exists. Each mismatch is a
finding — fix the ones already published to callers first.
