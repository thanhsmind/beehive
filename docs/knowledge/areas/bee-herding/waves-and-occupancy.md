---
type: bee.area
title: "Bee Herding — waves over running workers, and counting the slots they occupy"
description: "A wave as a fan-out over workers that already exist, the append-only ledger written at the moment of the spawn, occupancy as a liveness question rather than a pane count, and why an unverifiable count refuses instead of guessing."
timestamp: 2026-08-20
bee:
  id: bee-herding-waves-and-occupancy
  lifecycle: active
  areas: [bee-herding]
  required_context: [areas/bee-herding/overview.md]
  decisions: ["herding-orchestration D2/D5 (the choreography is generic, behind a compiler-enforced boundary)", herding-orchestration D7 (unverifiable is one of five worker states), "herding-orchestration D9 (blocking threads, not an event runtime)", "herding-orchestration D10 (the wave ledger, written at spawn)", "herding-orchestration D11 (a wave is one value, not a sequence of calls)", herding-orchestration D18 (dispatch records its own ledger row at spawn), tmux-herding-cockpit D1 (the whole cockpit — occupancy and waves included — selects its transport from the same herding.transport key), "tmux-herding-cockpit D4 (waves and occupancy build the tmux backend from that key; ONE screen classifier, living in fleet, serves both crates)", herding-cockpit-completeness 1ef811f7 (2026-09-06 — retryable bit on wave bucket rows and ledger worker rows; true only for send_failed and flipped_before_send), herding-cockpit-completeness d5a1f7e1 (2026-09-06 — orphan sweep in status and occupancy marks dead-pane jobs without result as interrupted with reason process_restarted; relaunches nothing), "herding-cockpit-completeness 9615be76 (2026-09-06 — no automatic behavior: no auto-retry, no orphan relaunch)", herding-cockpit-completeness afec9446 (2026-09-06 — D8 word list and envelope no-new-key law), wave-chain-thrift D1]
  sources: [docs/history/herding-orchestration/CONTEXT.md, "the first live D6 run on Linux, 2026-08-19", docs/history/tmux-herding-transport/CONTEXT.md, docs/history/herding-cockpit-completeness/CONTEXT.md, docs/history/herding-cockpit-completeness/plan.md, "herding-cockpit-completeness cells hcc-5, hcc-7, hcc-9 (commits f487054d, 9895e008, c6537633)"]
  authoritative_for: "bee-herding: waves, the wave ledger, and occupancy"
  anchors: [packages/bee-rs/crates/bee/src/verbs/drivers/wave_run.rs, packages/bee-rs/crates/bee/src/herding/wave.rs, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/herding.rs, packages/bee-rs/crates/bee/src/devtools/statusline.rs, packages/bee-rs/crates/bee/src/hooks/activity.rs, packages/bee-rs/crates/fleet/, packages/bee-rs/crates/fleet/src/backend/herdr.rs, packages/bee-rs/crates/fleet/src/backend/tmux.rs, packages/bee-rs/crates/fleet/src/screen.rs]
  verified_at: 2026-11-10
  verified_commit: 2f0495d24e30048da79fa3d5dcc287605cf6869c
---

# Bee Herding — waves over running workers, and counting the slots they occupy

**A wave is a fourth entry point, and no role calls it.** Dispatch starts one
worker per iteration and never speaks to it again; a wave briefs several
ALREADY-RUNNING workers in one act and waits on all of them together. It carries
none of dispatch's guards — no arming marker, no classifier — so it is a fan-out
over workers that already exist, never the way ordinary backlog work is started.
It is invoked directly, by a human or by an agent that was told to.

## Data Dictionary

- **Wave** — one coordinated run over several workers, described as a single
  value rather than a sequence of calls: the worker list, the timeouts, and the
  failure policy (wait-for-all, first-success-cancel-rest, best-effort) all sit
  in that one value, so a scenario is something you hand over rather than
  something you perform (herding-orchestration D11).
- **Wave ledger** — the append-only record of what each wave did: one row per
  wave, one entry per worker carrying its name, its pane, its worktree, its brief
  and its outcome. It is the cockpit's memory of who was started, and it is
  written at the moment of the spawn rather than at the end
  (herding-orchestration D10).
- **Occupancy** — how many working slots are actually taken. It is answered by
  crossing the ledger's unresolved workers against the live pane list, and it
  carries the SOURCE of its own answer: a real crossing, or a degraded timer
  fallback used when the live list cannot be obtained.

## A wave is run once and recorded once

The coordination that drives it is deliberately generic — it knows nothing about
this tool's own vocabulary, and lives behind a boundary a compiler enforces
rather than a promise (herding-orchestration D2/D5). Workers run beside each
other on ordinary threads rather than on an event runtime, because a wave is a
handful of workers and each waiter is a blocking poll (herding-orchestration D9).

The entry point takes the worker list on its input, runs the whole choreography —
resolve and de-duplicate the targets, refuse any target that is not safe to
disturb, take a baseline, re-check each target immediately before handing it its
brief, then wait on all of them at the same time and aggregate what came back —
and appends exactly ONE ledger row for the whole wave.

Each worker's outcome is classified into a named bucket (finished, refused at
pre-flight, changed under us before the send, send failed, timed out, or
unverifiable afterwards) rather than into a bare pass/fail, because partial
failure is the normal case and the caller needs to know which kind it got. A
worker that fails does not stop the others.

**Failure bucket rows carry a per-worker `retryable` bit** (herding-cockpit-completeness 1ef811f7, c6537633). For every worker classified in a failure bucket, the JSON output row carries `"retryable": true` or `"retryable": false`:
- `true` for `send_failed` and `flipped_before_send` — the worker never received its task or flipped before send; no work was started, so re-running is safe.
- `false` for `refused_preflight`, `timed_out`, and `unverifiable_after_send` — the worker may have started or run steps that modified workspace state.
- Omitted entirely on `succeeded` rows (envelope no-new-key law).

The same bit is recorded on the wave ledger: `WorkerRow` in `wave_ledger.rs` stores `retryable: Option<bool>`. bee never auto-retries on its own (9615be76); the bit is an advisory signal for the outer orchestrator.

## Occupancy is read, and an unverifiable read refuses

The dispatch role asks for the occupancy count instead of counting panes itself,
and it reads WHICH answer it got. On a real crossing it compares the count
against the four-slot cap as before. On the degraded fallback it cannot know
occupancy, so it reports one plain line saying so and dispatches nothing that
iteration.

The fallback fires exactly when the live pane list could not be obtained — which
is also when counting panes would have failed — so refusing is not a lost
opportunity, and dispatching on a count nobody can verify is the over-spawn the
ledger exists to prevent.

**The orphan sweep in occupancy and status.** Before computing slot occupancy,
`bee herding occupancy` (and `bee herding status`) executes an orphan sweep
(`mark_orphans_with_paseo`; herding-cockpit-completeness d5a1f7e1, 9895e008). Any job in
`.bee/mailbox/*/job.json` that has a recorded `pane_id` absent from the live pane
list, with no `result-*.json` file and no prior mark, is marked with
`mark: "interrupted"` and `mark_reason: "process_restarted"`. The sweep writes
only on state transition and prints a progress line per marked job in `status`.
It relaunches nothing (9615be76). By marking dead panes as `interrupted`, the
sweep ensures dead workers are resolved and do not leak into active occupancy
counts.

### Declared limits are refused at the door (piggery-borrow D3, 2026-10-07)

`.bee/config.json` may set `herding.limits.concurrency` and `herding.limits.depth` (decision `ffa4e772`).
An absent depth means no depth limit.
An absent concurrency takes a machine default: CPU count divided by 2, never below 1 (device-aware-cap D1, divisor changed by machine-cap-half D1).
A default limit never refuses as `limits.unverifiable`; with only a fallback count, the run starts (device-aware-cap D1).
That refusal stays for an explicit limit, because a default every repo now carries must not block a host that has no pane list.
`bee herding run` checks both before it starts a worker, and `bee dispatch prepare` checks them when the role resolves to a herding agent.
The doctrine has no fixed worker count: a wave fans out disjoint cells up to this same limit, and the leader holds native (Agent-tool) workers to the same number, which no code counts (machine-sized-waves D1).
Both count occupancy with `quiet_occupancy`, which prints nothing and writes nothing; the `occupancy` verb is not used here because it prints and marks orphans.
Paseo agents count as live even when no pane list is available, except an agent that Paseo lists as `closed` or `error` (paseo-live-count D6).
The refusals are `limits.concurrency` (with `live`, `limit`, `retryable: true` and a fix), `limits.unverifiable` (only a fallback count exists while an explicit concurrency limit is set), `limits.depth`, and `limits.memory`.
`limits.memory` fires when `MemAvailable` in `/proc/meminfo` is below `herding.limits.min_free_mem_gb` (default 4, whole GB; `0` turns the check off).
It carries `available_gb`, `min_free_gb`, `retryable: true` and a fix (device-aware-cap D2).
When memory cannot be read (any host without `/proc/meminfo`), the memory check is skipped and never refuses; the CPU default still caps the run.
Pointers: `default_concurrency`, `herding_limits_from`, `memory_refusal` and `check_limits_from` in `packages/bee-rs/crates/bee/src/herding/wave.rs`.
Depth travels in `BEE_HERDING_DEPTH`, exported to the child as the caller's depth plus one, and only when a depth limit is set.
`bee herding run --continue` is not checked, because it reuses a live worker.
`bee dispatch prepare --explain` prints each check (role, claim, limits) with pass, refuse or skip, and writes nothing.
The cockpit spawn path (`herdr agent start` plus `record-worker`) is outside these two doors.

### Status shows each worker's context and turns (piggery-borrow D6, 2026-10-07)

The activity hook writes the worker's `transcript_path` into the job's `activity.json` (decision `7edc0153`).
`bee herding status` reads that transcript with the same usage reader as `bee dev statusline` and adds `ctx_tokens` (input plus cache tokens of the latest request) and `turns` to the JSON, and a `ctx=12.3k turns=4` suffix to the plain line.
With no recorded transcript, both fields are `null` and there is no suffix: pi child workers run with `--no-session`, and Paseo pi workers share one agent folder.

Pointers: `packages/bee-rs/crates/bee/src/herding/wave.rs` (`quiet_occupancy`, `check_limits`), `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs` (`explain_checks`), `packages/bee-rs/crates/bee/src/herding.rs` (`job_usage`, `fmt_ctx`), `packages/bee-rs/crates/bee/src/devtools/statusline.rs` (`context_and_turns`), `packages/bee-rs/crates/bee/src/hooks/activity.rs`.

## On tmux

**The multiplexer is a configuration choice, and waves and occupancy make it
from the same key everything else does** — `herding.transport` in
`.bee/config.json`, absent meaning `herdr` (tmux-herding-cockpit D1/D4). No
key of their own was added, and a repo that sets nothing gets the answer it
always got.

**Occupancy counts panes tmux lists.** The live pane list comes from `tmux
list-panes -a -F '#{pane_id}'`, which prints one pane id per line across
EVERY session — the same population the herdr branch collects out of `herdr
pane list`. The ledger's unresolved pane ids are crossed against it
unchanged, so nothing above this line changes: a real crossing is still a
real crossing, and the answer still carries its own source. The fail-closed
contract is the herdr one, character for character — no `tmux` on `PATH`, no
server running, or a non-zero exit all mean "no live list available", which
the ledger reads as its degraded `Occupancy::Fallback` and dispatch refuses
to act on. A key that is neither spelling refuses the same way rather than
quietly listing the other multiplexer's panes.

**A wave builds the tmux backend at the one construction site.**
`fleet::backend::tmux::TmuxBackend` is a peer of `HerdrBackend`, not a
variant of it: worker names are pane ids or pane TITLES, a send is the
two-call `send-keys -l <text>` then `send-keys Enter` gesture, and a send
into a pane showing a dialog refuses instead of typing. The choreography,
the ledger, the outcome buckets and the failure policy are untouched — only
the backend behind them differs.

**ONE screen classifier serves both crates (D4).** tmux has no agent API, so
a worker's status on tmux is a classifier over a bounded `capture-pane`
read: marker lists plus content stability. That classifier lives in
`fleet::screen` — one `ScreenSettings`, one `Screen`, one `classify` — and
bee's own `RealTmux` reuses exactly it. `bee` depends on `fleet` and never
the reverse, so the shared half moved DOWN into `fleet`; two copies would
drift the moment one crate's marker list was corrected and the other's was
not. The crate boundary still holds: `fleet` never reads `.bee/config.json`,
and bee's `TmuxSettings::from_config` resolves `herding.tmux.*` and hands
the settings over already decided.

The classifier has no `Done` state and must never gain one. It answers
`idle`, `working` or `blocked`, and that answer is ADVISORY
(tmux-herding-transport D4) — it never becomes evidence that a worker
finished. Everything this page says about unverifiable outcomes therefore
reads identically on tmux.
## A wave's record is closed by a second append, never a rewrite

A wave is recorded twice. The first record is written when its workers are
dispatched, with each worker's outcome left blank so that occupancy can see the
wave while it is still running. The second is written when the run ends and
carries each worker's outcome plus the evidence that backs it — the worker's own
report when it produced one, otherwise its log. Both records are appended; no
line is ever rewritten or removed, and the read side prefers the newest record
for a given wave, so the closing append is what the reader sees.

Before this, the single-worker dispatch path wrote only the opening record. It
knew its worker's outcome and reported it to its caller, but never wrote it
back, so in practice almost every worker ever dispatched stayed unreported
forever. That is what made the occupancy read fall through to its weakest
answer, a fixed staleness timer, whenever a live pane list was unavailable.

Writing the closing record is best effort: a failure is reported on its own line
and never changes the run's own outcome or its exit code (cell wlf-3).

## An empty fleet is a closed wave that produced nothing

A wave is an EMPTY FLEET when every one of its workers has reported, it had at
least one worker, and not one of them succeeded. It is the case where the work
looks finished and nothing was actually produced, which otherwise reads as an
ordinary completion.

Three neighbouring cases are deliberately NOT an empty fleet, because each means
something different to whoever is reading:

- a wave with no workers launched nothing, so there was nothing to come back;
- a wave in which any worker has not yet reported is still running;
- a wave whose workers all only rehearsed, without doing real work, did nothing
  real by intent.

The verdict names the wave and its workers with their outcomes, capped so a very
large wave cannot produce an unbounded report. It is a read over the recorded
waves and changes nothing (cell wlf-4).

**Open Gap** — the verdict is computed but is not yet shown anywhere: no command
or report surfaces it. Choosing that surface needs a reader who wants it.

**Open Gap** — workers dispatched as host-native subagents leave no wave record
at all, so neither the closing record nor the empty-fleet verdict reaches them.


## Edge Cases Settled

- **A working agent that fails to name its own pane** used to leave a slot
  looking free, because the four-slot cap was enforced by the control model
  counting panes. **That hole is closed** — the cap now rests on the wave ledger,
  not on a pane count (herding-orchestration D10, D18). Dispatch records a row the
  moment it spawns, carrying the worker's pane id, so an agent that never names
  its own pane is still visible to the next iteration: the ledger knows the pane
  even when the pane does not know itself. Occupancy is a liveness question — the
  ledger's unresolved pane ids crossed against the multiplexer's own live pane
  list — and a one-hour timer survives only as an explicitly tagged FALLBACK for
  when that list cannot be obtained. Dispatch refuses to act on a fallback answer
  rather than guessing. The case is still worth knowing, because it names the
  class: a cap enforced by counting what you can see is only as good as the naming
  discipline of the things being counted.
- **"Idle" tracks the pane's own focus, not the work.** A worker's runtime status
  flips to idle or done according to whether that individual pane has been seen,
  not according to whether the work finished — a pane reported done while never
  being focused, and the multiplexer's own documentation states a coarser
  tab-level rule than its behavior actually follows. Any reading of a worker's
  status must therefore treat "done" as a fact about attention, never as evidence
  that the work is complete; that is why an explicitly UNVERIFIABLE outcome is a
  first-class answer rather than an error (herding-orchestration D7, which makes
  unverifiable one of the five worker states a backend must map its own
  vocabulary onto).

## Open Gaps

- **A wave cannot confirm that a worker finished.** Proven by the first live run
  on Linux: two workers were started in their own worktrees, took their briefs and
  answered correctly, and the wave still reported both as UNVERIFIABLE — which is
  the honest answer, because the only completion signal available tracks the
  pane's attention rather than the work (see Edge Cases). The consequence is that
  a wave over ordinary agent sessions reports overall failure even when every
  worker did its job, so today the ledger row and the pane's own output are what
  an owner reads, not the verdict. Closing this needs a completion signal the
  worker itself emits — which is exactly what the run verb's mailbox provides for
  the workers it starts itself.

## Pointers (implementation)

- The generic choreography lives in the fleet crate,
  `packages/bee-rs/crates/fleet/`; the wave entry point and the ledger's read and
  write sides are in `packages/bee-rs/crates/bee/src/herding/wave.rs`.
- The two live-pane listers and the transport switch between them are
  `live_pane_ids_via_herdr`, `live_pane_ids_via_tmux` and `live_pane_ids` in
  that same `wave.rs`; the parse half of each is a pure function that needs
  no multiplexer binary. Its tests were removed on 2026-12-25.
- The two wave backends are `packages/bee-rs/crates/fleet/src/backend/herdr.rs`
  and `packages/bee-rs/crates/fleet/src/backend/tmux.rs`, chosen by
  `wave.rs`'s `run_wave_for_transport`; the shared classifier is
  `packages/bee-rs/crates/fleet/src/screen.rs`. Its test was in
  the removed `tmux_backend.rs`; no automatic check covers the classifier now.

## `dispatch wave --run --rolling` refills slots as runs end

(pstack-rust-checks D5, cell psrc-5.)

Read when: a `dispatch wave --run` leaves cells unstarted behind `--limit`, or a dependent cell waits for a run you already finished.

Without `--rolling`, `--limit N` claims only the first N cells of wave one and the
call ends when those runs end; a cell that becomes ready afterwards waits for the
next call. `--rolling` (which refuses without `--run`) keeps the call open instead:
each finished run frees a slot, the schedule is recomputed from the store, and the
next open cell of the first wave is claimed, prepared and started.

- A dependent starts only after its dependency is capped in the store. bee never caps
  here, so the cap comes from whoever closes the cell during the run; a dependency
  that is never capped leaves its dependents unstarted and the call ends.
- Agent-tool items are claimed and returned under `native` once. They take no slot
  and are never refilled, so a native dependency never unblocks its dependents here.
- Every cell is attempted once per call, so a refused claim lands in `skipped` and is
  not retried by any refill in the same call.
- Workers report over a channel and the loop blocks on it, so no polling runs.
- Rejected: one fixed batch per `--limit` (the existing mode), which leaves slots idle
  while the slowest run in the batch finishes.

## A finished job frees its concurrency slot

Read when: `limits.concurrency live N limit N` refuses a wave while no worker runs.

- A worker whose job wrote a result file with status done, blocked or failed is not
  counted live, whatever its paseo agent state or its ledger outcome (D9 of
  issue-sweep-nov17). A job without a result still counts.
- Rejected: trusting the paseo agent list alone, which keeps an idle, non-archived
  agent counted, and trusting ledger rows alone: a run writes its completion row
  when it ends, but a run that is killed first leaves its outcome null.
- Find the exclusion in `live_count_excluding_finished` in `herding/wave.rs`.

## A wave run records the tester's verdict itself (wave-chain-thrift D1)

Read when: a `dispatch wave --run` row shows `judged` or `judge_errors`, or a test cell ends a run still uncapped.

- After a herded item ends, `save_row` reads the cell; only a test-role cell has its report read, and only blocks whose id is one of its deps are recorded. A block for any other id is skipped, an invalid block lands in `judge_errors` on that row.
- Why: the leader paid several calls per cell between the implementer result and the cap. Rejected: passing the whole report text with the test cell as expected id, because one foreign block fails the whole text.
- Rows carry `capped`, read from the store after the run, so the leader needs no follow-up read, and `judged`, the ids of the dep cells whose verdict this run recorded.
- Find it in `record_judge_blocks` in `verbs/drivers/wave_run.rs`.

## A wave result names its state (harness-chores D8)

Read when: a `dispatch wave --run` exits 1 although no worker failed, or you read `state`, `counts` or `no_answer` in its result.

An empty list and a job that nobody started are not success: `state` is one of `empty`, `incomplete`, `needs_settle`, `waiting` or `done`, and only `empty` and `incomplete` exit 1, also when each claim was refused and all items sit in `skipped`. `waiting` and `needs_settle` exit 0 because the leader has the next move, so read `state`, not the exit code, before you call a wave finished; nothing starts again by itself. Find the order of the states in `finish_value` in `verbs/drivers/wave_run.rs`.
