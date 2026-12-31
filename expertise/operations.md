# Shipping and running it

This guide covers getting a change in front of users without risking everything,
and knowing what the system does once it is there.

Build two properties before anything else: **the ability to see** what the system
is doing, and
**the ability to undo** what you just did.

## Where to look

| Situation / goal | Entry |
|---|---|
| About to ship anything | Reversibility is the first question |
| A change is risky but wanted | Deploying is not releasing |
| Choosing how a change reaches users | Pick a rollout by blast radius |
| A change spans code and stored data | Two clocks, never one deploy |
| Values differ between environments | The same artifact everywhere |
| Development works and production does not | Name every environment difference |
| Adding a health or readiness check | A health check makes a promise |
| Deciding what to instrument | Instrument what you would be paged for |
| Writing a log line for future you | Logs are evidence, not narration |
| Creating an alert | Alert on symptoms, and only when someone must act |
| Something is broken right now | Stabilize, then diagnose |
| The incident is over | The postmortem asks what let it through |
| A recurring job needs to run | Scheduled work is a system |
| A command, lifecycle step or loop must survive a crash and a retry | Make operations idempotent |
| Load is growing, or a spike is expected | Degrade on purpose |
| A procedure exists only in someone's head | Write the runbook before you need it |

## Reversibility is the first question

When about to ship anything → ask how it comes back out, and how long that takes.
That answer, not the diff size, sets the care and the rollout.

Sort every change into three buckets and treat them differently:

- **Reversible** — code, configuration, flags. Ship freely, verify after.
- **Reversible with effort** — a schema addition, a new dependency, a
  rollout that has partially propagated. Ship deliberately, know the
  procedure.
- **Irreversible** — deleted data, sent email, charged money, a published
  version, an external contract. These get the full weight: a rehearsal,
  a second pair of eyes, and an explicit decision by someone who owns the
  consequence.

A data migration that rides along can make a reversible change irreversible — see
"Two clocks, never one deploy."

## Deploying is not releasing

When a change is wanted but risky → separate putting the code in production from
turning the behavior on. Ship the code inert, behind a switch, then enable it
separately — for yourself, then a few users, then everyone.

Switches are temporary by default: name the owner and the removal condition when
you add one, and delete it when the rollout is done.

## Pick a rollout by blast radius

When choosing how a change reaches users → choose by how much damage the change
could do and how fast you would notice, not by what the pipeline does by default.

- **All at once** is right for small, reversible, well-covered changes.
- **Incremental exposure** — a small fraction of traffic first, widening as
  it holds — is right when the change is behavioral and the failure would be
  visible in metrics. Decide before you start what signal would stop it, and
  watch for that signal.
- **Parallel environments** — bring up the new version alongside the old,
  switch traffic, keep the old one warm — is right when you need the undo to
  be instant and you can afford to run both. It does not help with anything
  that shares state, which is usually the database.

Two versions of your code run at once during a transition, so every change must
be compatible with the version it replaces, in both directions: a rollback runs
the old code against whatever the new code wrote.

## Two clocks, never one deploy

When a change spans code and stored data → never force the deploy and the data
change into one step.

Split it: change the data shape in a way both code versions tolerate, deploy the
code, then remove what is no longer used (`data.md`, "Expand, migrate,
contract"). Each step is separately deployable and separately reversible.

The rule for the remaining cases: **a deploy must be safe to roll back for as
long as it might be rolled back.** If reverting the code would leave rows the old
version cannot read, the migration was in the wrong phase.

## The same artifact everywhere

When a value differs between environments → the value moves, the build does not.
Build once and deploy that same artifact to every environment, with
configuration supplied at run time as the only difference.

Configuration follows three rules. It comes from the environment or a config
service, not the source. Secrets come from a secret store, never from the same
place as ordinary config (`security.md`, "Secrets live outside the code"). And
**the process refuses to start when required configuration is missing or
malformed** — validated at startup, with a message naming what is missing.

## Name every environment difference

When something works in development and fails in production → suspect the
differences before the code: data volume and skew, concurrency, latency between
components, resource limits, permissions, filesystem and path semantics, clock
and timezone, network egress rules, and the versions of everything underneath.

Pay for parity where it is cheap — the same runtime version, the same store
engine, the same operating system family — so the differences that remain are few
and *named*.

Treat any environment difference nobody chose as a defect.

## A health check makes a promise

When adding a health or readiness check → decide what it asserts, because the
machinery will act on it. There are two different questions:

- **Am I alive?** — this process is not wedged, and restarting it would
  help. Keep it shallow. A liveness check that fails when a downstream
  dependency is slow will restart every healthy instance during someone
  else's outage.
- **Am I ready?** — this instance can serve traffic right now: warmed,
  configured, connected. Readiness may legitimately depend on
  dependencies.

Never check only that the web server can answer a request: make the check
exercise at least the path that would break.

## Instrument what you would be paged for

When deciding what to measure → work backward from *is it broken, where, and
why*. Aggregate measurements answer whether something is broken and give the
shape over time. A request-scoped trace answers where, across components.
Detailed records answer why, for one specific occurrence.

For a user-facing surface, measure how much traffic, how much of it fails, how
long it takes, and how loaded the resource is. Measure the timings as a
distribution and judge them at the tail, not the average.

**Measure at the boundary the user cares about**, with queueing and network
included. And **give every request an identifier that travels with it** across
services, into logs and into downstream calls.

## Logs are evidence, not narration

When writing a log line → write it for the person reconstructing an incident, who
must find one occurrence among millions.

Emit structured records with stable field names, not interpolated sentences.
Include the correlation identifier, the actor, the object, and the outcome. Log
at boundaries and decisions — what came in, what was chosen, what went out, what
failed — not at every step. Log the failure *with its cause attached*.

And never log secrets or personal data that has no business in a
searchable store (`security.md`, "Log the event, never the secret").

## Alert on symptoms, and only when someone must act

When creating an alert → alert on the thing users experience — errors, latency,
work not getting done — not on the intermediate causes.

Before it exists, every alert answers: *what does the person who receives this do
about it*, and *what happens if it is ignored until morning*. An alert with no
action belongs in a dashboard or a digest. An alert that can wait is not a page.
An alert that is routinely dismissed is worse than nothing.

Route accordingly — urgent and actionable to a person now, everything
else to a place people look on purpose — and delete alerts that have
never once led to an action.

## Stabilize, then diagnose

When something is broken right now → restore service first, understand second.
Roll back the recent change, fail over, disable the feature, add capacity, or
shed load — the reversible action that makes users whole is correct even if the
change turns out innocent.

Three things keep the response from becoming its own incident. **One
person coordinates**: holds the picture, decides, and communicates, and is not
the same person with their hands in the system.
**Changes are announced and made one at a time**, so the recovery stays
attributable.
**Communication goes out on a clock**, at a stated interval, saying what is
known, what is being done, and when the next update comes.

Keep a timeline as you go: what was observed and done, with times.

## The postmortem asks what let it through

When the incident is over → ask what made this possible and what makes the next
one visible sooner, never who typed the command. "Be more careful" is not a
finding.

Write down the timeline, the impact in terms someone outside can understand, what
actually caused it, and — most valuably — what made detection and repair take as
long as they did: a missing signal, an alert that pointed at the wrong thing, a
wrong runbook, a slow rollback.

Come out with a small number of specific, owned actions.

## Scheduled work is a system

When something must run on a schedule → treat it with the same care as a request
path, because nobody is watching when it fails. Decide explicitly:

- **What happens when a run is still going when the next one starts** —
  overlap, skip, or queue. Silence here means overlap.
- **What happens when a run is missed** — because the system was down or
  the schedule did not fire. Catch up, or skip forward?
- **Whether a partial run is safe to repeat** — it will be. Make the work
  idempotent and resumable (`data.md`, "Backfills are jobs, not
  statements").
- **How anyone learns it stopped running.** Alert on *absence of success*,
  not only on failure.

Pin the timezone deliberately, and remember that schedules interact with
offset changes: an hourly job runs twice or not at all on the days the
clocks move.

## Make operations idempotent

When you design a command, a lifecycle step or a processing loop → make it
converge on the correct state however many times it runs and wherever it starts.
Crashes, restarts and retries are the normal condition of this code.

The pattern:

- **Convergent startup.** Scan for existing state first, clean stale
  artifacts, and adopt live sessions instead of assuming a blank slate.
- **Content-based cleanup.** Compare by content equivalence, not by creation
  order: the newest copy is not always the right one.
- **Self-healing locks.** Detect a stale lock by checking that its holder, a
  PID for example, is gone, so a crash never leaves a lock that blocks every
  later run.
- **Idempotent scheduling.** Failed work respawns cleanly, and fresh input is
  regenerated after each cycle instead of carried over from the failed one.

Ask three questions of every state-changing operation:

1. What happens if this runs twice in a row?
2. What state does a crash halfway leave behind?
3. Does re-execution converge to the same end state?

If any answer is "it depends on what state was left behind," the operation
needs a reconciliation step: a pass that reads the state that exists and moves
it to the state that should.

For the neighbouring cases, see Scheduled work is a system above, `data.md`
"Backfills are jobs, not statements" for bulk rewrites, and `apis.md` "Every
unsafe operation needs a retry story" for a call that may arrive twice.

## Degrade on purpose

When load grows beyond what the system can serve → decide in advance what gets
sacrificed, or everything fails together.

Design the moves before you need them: shed load at the edge rather than accept
requests you cannot finish; serve a stale or simplified response when the fresh
one is unavailable; disable non-essential features by switch; and queue what can
be done later.

Know what happens at roughly ten times current load, and which resource runs out
first, and have a lever you can pull.

## Write the runbook before you need it

When a procedure exists only in one person's head → write it down while things
are calm: how to roll back, fail over, rotate a credential, restore from backup,
disable a feature, and reach whoever owns the dependency.

Rehearse the runbooks whose failure is expensive (`data.md`, "A backup is a
restore you have performed"). Fix a runbook at the moment an incident shows it is
wrong.
