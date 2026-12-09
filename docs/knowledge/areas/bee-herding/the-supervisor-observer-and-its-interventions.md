---
type: bee.area
title: "Bee Herding — the supervisor observer, its tick, and how an intervention reaches a session"
description: "A cold observer role of the herding control loop that reads bee's existing state surfaces, writes exactly one observation per tick, and turns a signal into an open question delivered to the target session at its next turn boundary — with a frequency cap that escalates instead of repeating, and a danger class that notifies at once."
timestamp: 2026-10-16
bee:
  id: bee-herding-the-supervisor-observer-and-its-interventions
  lifecycle: active
  areas: [bee-herding]
  required_context: [areas/bee-herding/overview.md]
  decisions: ["slp-supervisor-heartbeat 787a9eb0 (SLP is distilled into bee's skeleton; bee's locked rules win on any conflict — the observer adds beside them, never relaxes them)", "slp-supervisor-heartbeat 322695d6 (the supervisor is a new role of the herding control loop, cold per tick, model from the configured supervisor role, tool surface enumerated read/query only)", "slp-supervisor-heartbeat da7cb49b (observation reads bee's seven existing surfaces; day-1 signals struggling-loop, big-decision, danger-op; the cheap Detector poller is NOT this feature)", "slp-supervisor-heartbeat c80debd7 (interventions are file records read at the target session's NEXT turn boundary, never mid-turn injection; same point twice escalates, never repeats; danger-class alerts notify immediately)", "slp-supervisor-heartbeat a8f4b8ab (added signals: work over 2x its recorded estimate measured by the harness, and two consecutive submissions differing only in the same region)", "slp-supervisor-heartbeat a020319d (this is the FIRST of four slp clusters; dissent, blind lanes, and contract/original-request are separate features)", slp-human-up 3cfd9980 (an advisor-nudge record recommends only; the target lead summons the advisor itself), slp-human-up 9e5eda5b (an advisor-nudge is a response debt enforced like judge-debt/dissent-debt), "supervisor-tick-contract 051b87ba (--role supervisor --once --main-root PATH is the documented external-trigger primitive for a cross-repo caller; no new verb, no signature change)", "slp-lead-recovery b5b77bfb (split of powers: the supervisor only detects and records a lead-recovery mailbox record; the herding dispatch arm executes the successor spawn behind the owner interlock — the observer never spawns; touches 787a9eb0)", "slp-lead-recovery a97566ae (safety envelope: two-sighting proof, one successor per dead session ever, ACK by successor heartbeat and lane bind within one interval, opt-in supervisor.lead_recovery default off, fail-closed single-shape executor guard, old lead never machine-closed; touches c80debd7)", herding-cockpit-completeness 468c6cb8 (2026-09-06 — stalled and recovered status words share the 120s activity freshness constant with the supervisor observer), herding-cockpit-completeness 9615be76 (2026-09-06 — no automatic behavior), herding-cockpit-completeness afec9446 (2026-09-06 — D8 word list), paseo-pi-hardening D9 e2af1dab, slp-detector D1 d19eec05 (the Detector is a code-only verb `bee detector tick --json`; it reads existing surfaces and appends to `.bee/supervisor/events.jsonl` only; its only reader is the supervisor), "slp-detector D2 5231cdf4 (the Event row; four signals in a closed set that also joins the record verb's sets; point_key is the intervention point key)", "slp-detector D3 936eb9a8 (the four deterministic rules: budget-80, test-on-unstable-contract, boundary-approach, self-correction)", slp-detector D4 699974db (the supervisor reads events through `bee detector events`; an event is judged when a subsequent row names it in `--events`; an event alone never creates an intervention), "slp-detector D7 8fac7f27 (out of scope: a model-based transcript classifier, mid-turn delivery of interventions, any new Paseo heartbeat or schedule, the waggledance far-eye supervisor, writing estimate_minutes)", slp-detector D5 a6232035 (the tick runs at the start of every supervisor tick and on every Pi leader Paseo heartbeat; no second schedule; each event fires once ever), slp-detector D6 36568aaa (`bee herding status` counts detector events per job by signal; no doctor row)]
  sources: [docs/history/slp-supervisor-heartbeat/CONTEXT.md, docs/history/slp-supervisor-heartbeat/plan.md, docs/discovery/slp-supervisor-lead-peer/MAP.md, docs/history/slp-supervisor-lead-peer/slp-supervisor-lead-peer.md, docs/history/research/slp-observer-surfaces.md, docs/history/research/slp-supervisor-placement.md, "slp-supervisor-heartbeat cells sup-1, sup-2, sup-3 (the role arm, the observation store and its verbs, the end-to-end tick; traces in `.bee/cells/`, 2026-08-27)", "slp-supervisor-heartbeat cells sup-5, sup-6, sup-7 (the frequency-capped intervention mailbox, next-turn delivery through the prompt hook, the urgent class; traces in `.bee/cells/`, 2026-08-27)", "capture stub 3b7b9e9c (Phase 3 shape: four event-sourced stores resolved against the control root)", docs/history/herding-cockpit-completeness/CONTEXT.md, docs/history/herding-cockpit-completeness/plan.md, "herding-cockpit-completeness cells hcc-6, hcc-7 (commits 704abdb5, 9895e008)", docs/history/paseo-pi-hardening/CONTEXT.md, docs/history/paseo-pi-hardening/plan.md, docs/history/slp-detector/CONTEXT.md, docs/history/slp-detector/plan.md]
  authoritative_for: "bee-herding: the supervisor observer role, its observation tick, and the intervention channel"
  owns.code: [packages/bee-rs/crates/bee/src/verbs/supervisor.rs, packages/bee-rs/crates/bee/src/herding/control_loop.rs, packages/bee-rs/crates/bee/src/verbs/detector.rs]
  owns.skills: [skills/bee-herding/references/supervisor-prompt.md]
  anchors: [packages/bee-rs/crates/bee/tests/, packages/bee-rs/crates/bee/src/hooks/prompt_context.rs, skills/bee-swarming/references/worker-details.md, packages/bee-rs/crates/bee/src/herding/control_loop.rs, packages/bee-rs/crates/bee/src/verbs/supervisor.rs, packages/bee-rs/crates/bee/src/verbs/detector.rs, packages/bee-rs/crates/bee/src/hooks/worker_guard.rs, skills/bee-herding/references/supervisor-prompt.md]
  verified_at: 2026-11-07
  verified_commit: 9861c1b430dc099ce4e0ba481503579ad3a2d738
---

# Bee Herding — the supervisor observer, its tick, and how an intervention reaches a session

**The supervisor watches; it never acts.** It is a role of the same control loop
that carries dispatch and merge, and it is the only one of the three that may
not change the work. It writes no product code, dispatches no cell, merges
nothing, and approves nothing. Every locked rule the cockpit already holds —
the human merge, the owner interlock, the permission split, the gates — stands
untouched beside it (787a9eb0). The observer is added weight on the reading
side of the scale only.

The word *supervisor* here means **observer**, not router. A supervisor asks
open questions and writes reports. Anything that hands out work is a different
role, and that second meaning is rejected in this area (CONTEXT Terms).
Since `supervisor-session-role` D1 (2026-12-09), the router meaning belongs to
the supervisor session, a session role described in
`docs/knowledge/areas/workflow-state/sessions-lanes-and-identity.md`. In doctrine, the bare
word "supervisor" now names that session; this role keeps the full name
**supervisor observer**.

**This is the per-repo supervisor.** slp-human-up (2f4bf3b1) added a second,
cross-project supervisor at the waggledance layer; **b590e508** settled that
the two coexist rather than one replacing the other — "a near eye inside each
repo and a far eye across the fleet, both cold ticks, neither replacing the
other." Everything below describes the near eye only.

## One tick, one record

A supervisor tick wakes **cold** — no memory of the previous tick — on the
loop's interval, the default being fifteen minutes (322695d6). Coldness is the
point: an observer that accumulated context would drift into an opinion about
the work rather than a reading of it.

Its tool surface is **enumerated read and query only**. That enumeration is the
boundary, not the prompt: giving the supervisor role a write tool in
configuration changes nothing, because the allowed set is built from the
enumeration regardless of what config asks for.

What it reads are the surfaces bee already keeps (da7cb49b): pane transcripts
and the screen classifier, activity records, waiting-on marks, the session
registry's liveness, the wave ledger and occupancy, cells with their budgets,
and decisions with their triggers. The supervisor itself still polls nothing:
the one added reader is the Detector, a code-only tick that writes facts for
the supervisor to judge (see "The Detector" below). The day-one signals it looks for are a **struggling loop**, a **big decision**, and
a **danger operation**; one more joins them where the input exists — two
consecutive submissions that differ only inside the same region (a8f4b8ab). The
estimate-overrun signal was retired because nothing ever wrote an estimate to
read (dispatch-ledger-retire D5); an estimate input would be a new PBI.

The supervisor may run `bee herding status`. A `permission` kind exists in the human-decision queue for blocked Paseo workers.

**Shared 120 s freshness constant with `stalled` / `recovered` status**
(herding-cockpit-completeness 468c6cb8, afec9446). The observer inspects activity
records whose freshness threshold is the single 120 s constant
(`mailbox::ACTIVITY_FRESHNESS_SECS = 120`). `bee herding status` and the
`bee herding run` poll tick share this exact constant: a job whose activity file
is older than 120 s while its pane process is alive projects status word
`stalled`. When fresh activity resumes, it projects `recovered` once before
returning to `working`. Note that this execution stall is distinct from herdr's
prompt stall (the prompt-delivery width stall described in
`the-run-verb-and-worker-outcomes.md`): status lines always prefix output with the
job id (`herding: job <id> stalled`) so the transport-level prompt stall and the
worker heartbeat stall never share a line.

A tick writes **exactly one** record. Reviewing everything and choosing to say
nothing is a legal, logged outcome — a *silence* record, not an absence of one.
An observer whose quiet ticks left no trace could not be told from an observer
that never ran.

## Four stores, one root

The supervisor keeps four append-only, event-sourced stores: **observations**,
**interventions**, **presence**, and **reports**.

Every one of them resolves against the **control root**, never the current
directory. A session working inside a linked worktree writes into the same
store as the main checkout. One supervisor watching a cockpit of parallel
worktrees would otherwise fragment into one blind observer per worktree.

## The Detector

**The Detector reads; the supervisor judges.** The Detector is the code-only
verb `bee detector tick --json`, with no model call (slp-detector D1, store
`d19eec05`). It reads surfaces bee already keeps: each herding `job.json`,
the cell records, the derived contract status, and the changed-file name list
of the job's worktree. It appends Event rows to one append-only store,
`.bee/supervisor/events.jsonl`, at the same control root as the four stores
above. It writes no other store, sends nothing to any session, and notifies
nobody. Its only reader is the supervisor.

An Event row is `{id, ts, signal, job_id, cell_id, target_session, point_key,
excerpt, source}` (D2, `5231cdf4`). `signal` is one of four names, and the
same four join the closed sets of `bee supervisor record`. `excerpt` is one
sentence of context, never a conclusion. `point_key` is the slug the
supervisor reuses as its intervention point key, so a second hit on one point
escalates.

The rules are deterministic and run over every live herding job: a `job.json`
with no final result for its current round (D3, `936eb9a8`).

- **budget-80** — the time since `created_at` reaches 80% of `ceiling_secs`,
  the claims used reach 80% of `budgets.max_claims`, or `usage.total_tokens`
  reaches 80% of `herding.budget.tokens_per_job` when that key is set. One
  event per job and budget kind.
- **test-on-unstable-contract** — the cell cites a decision tagged
  `contract:<name>` whose derived status is Unsettled, and the job's diff
  touches a test path (`packages/bee-rs/crates/bee/tests/` (formerly tests/), `spec/`, `*_test.*`, `*.test.*`,
  `*_tests.*`). One event per job and contract.
- **boundary-approach** — the job's diff touches a path outside the cell's
  non-empty declared `files`. One event per job and path.
- **self-correction** — a path in the job's changed set at one tick is absent
  at a following tick while the job still runs. The Detector keeps the last
  changed set in `.bee/supervisor/detector/<job_id>.json`. One event per job
  and path.

A tick fires each (job, signal, point_key) once ever, checked against
`events.jsonl` (D5).

**An event is a fact; a judged event is one a row names** (D4, `699974db`).
The supervisor reads events through `bee detector events [--unjudged]
[--json]`, its seventh read command. A subsequent supervisor row names the ids it
judged in `--events <id,...>`, and `--unjudged` lists the events no row names
yet. An event alone never creates an intervention and never changes delivery
(c80debd7 stands).

**Two trigger points, no schedule** (D5, `a6232035`). The tick runs in code at
the start of every supervisor control-loop tick, before the model reads. It
also runs in the Pi leader's bee-guard extension after `bee herding broker tick
--json`, on every Paseo heartbeat the extension already handles. A human can
run it by hand. There is no second heartbeat and no schedule, and detector
events are never news for the leader.

`bee herding status` shows, per job, the count of detector events by signal
(D6, `36568aaa`). `bee doctor` has no Detector row.

## An intervention is a record, not an interruption

When a tick decides to speak, it writes an **intervention**: one open question
of at most two sentences, addressed to one target session. The question asserts
no fault, suggests no answer, and points in no direction.

The record is the mechanism. It is **never** injected into a running turn.
The target session picks it up at its **next turn boundary**, where the prompt
hook appends any pending questions and stamps them delivered (c80debd7). A
persistent record is the only thing that survives between two cold ticks, and a
turn boundary is the only moment a session can be handed something without
being interrupted mid-thought.

A session inside a **linked worktree** hears the supervisor too. The prompt
hook bails to `Outcome::Delegate` far above the ordinary delivery code for a
worktree session, so the pending-delivery read is lifted ABOVE that bail and
the worktree path takes the same delivery through its own
`worktree_delivery` (`packages/bee-rs/crates/bee/src/hooks/prompt_context.rs`); a session id is all it
needs, and no session id or nothing addressed to it delivers nothing and
writes nothing. Delivery is therefore not a main-checkout privilege —
which matters, because feature work is exactly what lives in a worktree
(decision 50d29046, 2026-08-31).

**The same point is never made twice.** Each intervention carries a *point key*
and a frequency cap over it. The first record on a point is the question. A
second hit on that same point does not repeat the question — it **escalates**.
There is no third state where the observer nags.

Ordinary interventions reach the human only through reports. They do not
notify.

## The advisor-nudge record

A second record kind, `advisor-nudge`, fires when a poor-work signal
(struggling-loop, same-region resubmits) supports it
(3cfd9980). It **recommends only** — the supervisor still decides nothing and
acts on nothing (787a9eb0 holds): it never summons the advisor itself. The
struggling session's own lead reads the nudge at its next turn boundary and
either runs the consult or records a reasoned decline, using an existing lead
power that is read-only and reversible.

The nudge is a **response debt**, enforced the same way as the judge-debt and
dissent-debt doors: an unanswered nudge targeting a cell refuses that cell's
cap, and refuses a close attempt, with the remedy printed (9e5eda5b). Silence
on the same point twice escalates into the human's report rather than
repeating. The consent sweep never auto-proceeds an unanswered nudge — an
unknown intervention kind falls through to no action, the safe direction.

The execution-altitude consult that the lead runs is defined in
`skills/bee-swarming/references/worker-details.md` (§ "Advisor consult in full"
/ "The nudge consult (lead-owned)"). Its dispatch verb, compact-digest bundle
shape, return form, and rules live there — one fact, one home.

## The urgent class

One class breaks that quiet: a **danger-class** alert. It is exempt from the
frequency cap and it notifies **immediately**, once, on a best-effort channel.
Best-effort is exact — the notification **fails open**. If the channel is
missing or broken the alert is still recorded and the flow continues; a
supervisor that could be silenced by a dead notifier would be worse than none.
The notification itself can also be switched off by configuration, and turning
it off suppresses the notification, never the record.

## What it may not do

- It never writes product code, dispatches a cell, merges, or approves.
- It never injects into a live turn.
- It never repeats a point it has already made.
- It never turns a quiet tick into no record at all.

## Diagram

```mermaid
stateDiagram-v2
    [*] --> Cold: interval elapses
    Cold --> EventsRead: Detector tick, then unjudged events read
    EventsRead --> Reading: enumerated read-only surfaces
    Reading --> Silence: nothing worth saying
    Reading --> Observation: a signal is read
    Silence --> Recorded
    Observation --> Recorded
    Recorded --> FirstHit: point key unseen
    Recorded --> SecondHit: point key already recorded
    Recorded --> Urgent: danger class
    FirstHit --> Queued: open question written to the mailbox
    SecondHit --> Escalated: escalation, never a repeat
    Urgent --> Notified: cap-exempt, one best-effort notice
    Queued --> Delivered: target session's next turn boundary
    Escalated --> Delivered
    Notified --> Delivered
    Delivered --> [*]
```

## External trigger (cross-repo callers)

**This is the per-repo store's own supervisor; `.bee/supervisor/` still anchors
at the control root, never cross-repo (see "Four stores, one root" above).**
A cross-repo caller — waggledance's own fleet-wide supervisor is the
motivating case — never reads or writes that store directly. What it CAN do
is trigger one cold tick of this repo's own observer from outside, and that
trigger already exists: it needs no new verb.

**The primitive:**

```
bee herding control-loop --role supervisor --once --main-root <path-to-repo>
```

Run from anywhere — the caller's own process, not a pane inside the target
repo — this spawns exactly one tick against the named repo's own store, the
same way any other cross-repo write in this ecosystem works: by spawning the
target repo's own bee CLI at its root, never by reaching into its `.bee/`
directly (the pattern `docs/discovery/slp-human-up/tickets/004-waggledance-supervisor-feasibility.md`
already established for `bee decisions log` / `bee backlog pbi add`).

- **No pane required.** `--role supervisor` needs neither `tmux` nor
  `herdr`: the loop's own spawn path (`run_iteration_with_ceiling`) calls
  `Command::new(argv[0]).spawn()` directly — a plain subprocess, exactly
  `claude -p "<prompt>" --model <supervisor-model> --max-turns N
  --allowedTools <SUPERVISOR_ALLOWED_TOOLS>`.
- **Exit code contract.** `0` on a completed OR gracefully-timed-out tick
  (`--once` is `LoopOutcome::NormalStop`); `1` only if the spawn itself
  fails (the `claude` binary is missing, or the process cannot start/wait).
  A supervisor tick never fails the caller's script by finding something
  worth flagging — that outcome is a normal `0` exit with an observation
  record on disk, not a nonzero exit.
- **Safe to call repeatedly, even concurrently with a repo's own interval
  loop.** Every store this tick touches is append-only, and the point-key
  frequency cap (see "The same point is never made twice" above) absorbs a
  duplicate tick as redundant model spend, never as a correctness bug or a
  duplicate delivery. No lock file guards concurrent invocation, and none
  was added — there is no real failure mode to guard against.
- **No verb surface change.** This is the existing `--once`/`--main-root`
  shape (322695d6); `bee supervisor`'s 10 verbs are untouched, so a caller
  already built against that surface (waggledance's own PBI
  `sup-20260831-b2e1`) needs no changes on this side either.


## Supervisor runtime and the Pi argv

The key `herding.supervisor_runtime` selects the supervisor execution runtime (paseo-pi-hardening D9, store `e2af1dab`).

The key accepts two values:
- `"claude"`: The default runtime. An absent key uses this runtime.
- `"pi"`: Executes the supervisor through the Pi command-line interface.

Any other value refuses execution before any process starts.

### The Claude runtime

Under `"claude"`, the control loop reads the supervisor model from `team.claude.supervisor`.
The spawner executes:
```text
claude -p "<prompt>" --model <model> --max-turns 10 --allowedTools <SUPERVISOR_ALLOWED_TOOLS>
```

### The Pi runtime

Under `"pi"`, the control loop resolves `team.pi.supervisor`.
The slot must configure a herding agent with a `pi` provider, or a plain model slot.
The runner extracts the model and optional thinking level.
Any other provider (such as `claude`) refuses execution with a `FIX:` message.

Before spawning, the runner verifies that `<main root>/.pi/extensions/bee-guard` exists.
If the extension directory is missing, the runner refuses execution.

The spawner executes the Pi process in the main repository root.
The default argv is:
```text
pi --print <prompt> --model <model> [--thinking <level>] --no-session --no-extensions -e <main root>/.pi/extensions/bee-guard --tools read,grep,find,ls,bash
```

The spawner sets the environment variable `BEE_SUPERVISOR_ALLOWED` to the supervisor allowlist (`SUPERVISOR_ALLOWED_TOOLS`).
The `worker-guard` hook inspects every shell command.
The hook refuses any command outside the allowlist.

When `herding.control_command` is configured, its template overrides the default argv.

## A plan check that refuses the shape is the plan check working

`slp-lead-recovery` was ported as an automatic successor spawn and shipped as
the observer-only 20 % — a dead-lead signal and a resume line — because the
five-seat hat wave found the ported mechanism unbuildable: no field held the
evidence it needed, nothing ran the sweep that sets the dead mark, the cap could
not stop a spawn chain, and the successor would have spawned into main rather
than the dead lead's worktree.

The decisive fact was cheaper than any of that: the trigger had **never fired in
218 sessions**, and both apparent candidates were false positives — a UAT wait
and an already-merged lane. Verify a ported feature's TRIGGER against the local
history before shaping its mechanism; a mechanism built for a trigger that never
fires is dead code that still has to be maintained.

## Pointers

- Role arm and the enumerated tool surface: `packages/bee-rs/crates/bee/src/herding/control_loop.rs` (`Role`, `allowed_tools_for`).
- Stores, records, and every verb: `packages/bee-rs/crates/bee/src/verbs/supervisor.rs`.
- Detector event store, its rules, and `bee detector tick | events`: `packages/bee-rs/crates/bee/src/verbs/detector.rs`.
- Detector token budget key: `herding.budget.tokens_per_job` in `docs/config-reference.md`.
- Supervisor shell allowlist guard: `packages/bee-rs/crates/bee/src/hooks/worker_guard.rs`.
- Verb surface: `bee supervisor record | list | pending | mark-delivered`, driven by `bee herding control-loop --role supervisor --interval 900`.
- External trigger: `bee herding control-loop --role supervisor --once --main-root <path>` (see "External trigger (cross-repo callers)" above).
- Store root: `.bee/supervisor/` under the control root.
- Observer prompt: `skills/bee-herding/references/supervisor-prompt.md`.
- Delivery point: the `UserPromptSubmit` hook.
- Feature context and locked decisions: `docs/history/paseo-pi-hardening/CONTEXT.md`; the Detector's: `docs/history/slp-detector/CONTEXT.md`.
- Implementation plan and test matrix: `docs/history/paseo-pi-hardening/plan.md`.
- Companion page: [Presence, wake reports, and earned autonomy](presence-wake-reports-and-earned-autonomy.md).
