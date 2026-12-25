# Worker Details

Open this when the compact worker loop needs exact fields or commands.

## Parent Context

The orchestrator supplies: agent nickname (reservation identity), assigned cell id, feature name, paths to `CONTEXT.md` and `plan.md`, global constraints, the cell's role (the job the work is) with the model that role resolved to, and the status-token protocol. Nothing else arrives — if the cell is not executable from that plus the repo, return `[BLOCKED]`; do not guess.

The assigned cell arrives **already claimed** under the worker's nickname — the orchestrator claims before spawning, never the worker. No literal session id is ever handed down in the prompt: reservation and claim verbs resolve the session from `CLAUDE_CODE_SESSION_ID` in the worker's own environment when one is needed, never from prompt text.

## Tests at finish (the one proof path)

You own test scope: pick the proof your change type needs (code →
related tests green; docs → parity/pointer checks; behavior → judge
verdict), run it yourself, and record it on `cells finish --report` as
the required `tests` proof line — `<command> — <result> — <scope
reason>` (three non-empty segments, e.g.
`cargo test -p bee — green:unit — touched close.rs`). `bee close` and `bee worktree merge` CHECK that
recorded proof at the boundary; neither runs `commands.test` itself. CI
runs the project's declared `.bee/config.json` `commands.test` on every
push — the one deterministic net. A `red` result segment refuses the
cap outright — a red is fix-first, never a done. Your proof is the
cell's related tests — its `verify`; the affected tests run once per
feature, at its end, inside `bee verify affected --base <ref>` before the
merge (rule: agents-proof-at-cap) — never per cell, and a tester never runs
the full suite. DEV runs quick checks only
(`.bee/expertise/behavior-acceptance.md`, "Three times to verify"). `bee test` writes ONE
normalized record: `.bee/logs/test-results.json` — the runner is a
program; your word is never the record, quote it instead. A repo declared no-test
(`commands.test` set to the sentinel `"none"`) proves with the command
segment `none` and the reason naming the parity/docs check actually
used.

The report also carries an optional `baseline` field. A baseline is what
the SAME proof command produced on the base commit, before this change.
It is optional, but expected whenever the proof command could have passed
before the change.

Prove the behavior with checks that exist first
(`.bee/expertise/tests.md`). Write a test only when a material gap stays
open, or when a project rule or the user asks for unit tests or a TDD flow;
that request is binding. For a bugfix, see the failure before the fix. A
command or journey that exists already can be that red. This rule is craft,
applied by judgment and enforced by review, not by flags.

## Expanded Commands

Startup runs ZERO of these: the dispatch prompt inlines the cell JSON and the state line — `status --brief` and `cells show` are post-compaction recovery verbs only, never startup verbs.

```text
.bee/bin/bee reservations reserve --agent "<name>" --cell "<id>" --path "<path>" --ttl 3600
.bee/bin/bee finish --id <id> --report '<json with the tests proof line>' [--outcome TEXT] [--files a,b] [--deviation "<what> — <why> — <kind>"] [--deviations-file F] [--friction TEXT]
.bee/bin/bee decisions active --recent 3
```

`cells finish` caps the cell and releases its reservations in one verb — `--report` is REQUIRED and carries your proof line, checked (never re-run) by the boundary doors, per "Tests at finish" above.

Shell guard for write-heavy commands (`git add/mv/rm`, `mv`, `cp`, `rm`, `mkdir`, `touch`, `sed -i`, `tee`, redirection writes):

```bash
BEE_AGENT_NAME="<name>" git add src/foo.ts
```

## Assigned Cell Check

For the one assigned cell, confirm before starting:

- the INLINED cell JSON in your dispatch prompt shows `status: "claimed"` with `trace.worker` matching your nickname — a different worker, no claim, or any other status is not yours to touch; a prompt with no inlined cell JSON is malformed → `[BLOCKED]`
- all `deps` are capped
- `files` scope is clear and reservable
- referenced decision IDs resolve in `CONTEXT.md` and do not contradict the action

`[NOOP]` if the cell is missing or already done; `[BLOCKED]` for ambiguity, a locked-decision conflict, or an ownership mismatch.

## Conformance habits

Effort moves from proving to conforming — it is not removed. Habits, not a form:
nothing here is a required output artifact, and none of it is written up anywhere.

**Before writing code**, five passes over the cell:

1. Read the docs the cell routes you to — `read_first` first, then `CONTEXT.md`.
2. Scout the adjacent code and match how its neighbours already do this.
3. Look for an existing helper before writing a new one.
4. Verify the interface contracts the cell names — signatures and call sites as
   they actually are, not as the cell describes them.
5. Cross-check the cell's declared `files` inventory against what the work truly
   needs; a real mismatch is a departure to record, and an architectural one is
   `[BLOCKED]`. Record it STRUCTURALLY at cap time — `--deviation "<what was
   done differently> — <why> — <kind>"`, or the `--deviations-file` entries, or
   the `deviations` array of your `--report` — never only in the prose report:
   the promote proposer mines `trace.deviations`, and a departure that lives
   only in prose is invisible to the pattern loop
   (pattern: a cell's declared file list is a hypothesis). What those three
   parts must say is "The departure line" below.

**After editing each file**, three cheap checks:

- Does it compile / type-check?
- Does it match the pattern its neighbours use?
- Does it introduce an import cycle?

## The departure line

Decisions D5/D8/D10 (`docs/history/human-mailbox/CONTEXT.md`). A departure carries THREE required parts — what was done differently, why, and which kind — on the same ` — ` separator the proof line already uses. The FIRST separator ends `what` and the LAST starts `kind`, so a `why` may carry the separator itself. A `--report` entry may spell the same three parts structurally instead, as `{what, why, kind}`.

The kind comes from a CLOSED set of four, quoted here as the code spells them:

- `hit an unforeseen obstacle`
- `found a better route`
- `the plan was wrong about a fact`
- `something else had to be fixed first`

A fifth kind is a new locked decision, never a worker's choice of words at 3am. Write each sentence in plain language AT THE MOMENT of the stop, never composed from memory at the end: the pass that writes the human's letter may reorder, group and drop, and may never state a fact no recorded entry carries — so a sentence not written at the stop is a sentence the human never reads.

Followed the plan? SAY so — one line reading `followed the plan` — rather than leaving the field empty: silence and nothing-happened must not read alike. That statement is recorded SEPARATELY, on `trace.plan_followed`, and is kept OUT of `trace.deviations`: it is a statement about deviations, never one of them, and the promote proposer mines `trace.deviations` — a line saying nothing happened would teach it a pattern out of silence.

The requirement is ARMED-ONLY. In a run that files a letter for the human, a cap that states neither a departure nor its absence is refused; a `--deviation` value that is neither statement is refused; and a structured entry that reaches for those three part names and misses one — or names a kind outside the four — is refused. Every other run caps byte-identically to before this contract. A free-form note stays a free-form note in both, and is refused in neither: the contract narrowed what a DEPARTURE is, not what may be written down.

## Trace Field Depth By Lane

| Lane | Required trace on cap |
|---|---|
| `tiny` | one-line `outcome` |
| `small` | `outcome`, `files_changed` |
| `standard` | `outcome`, `files_changed`, `deviations`, `friction` when a trigger fired |
| `high-risk` | all of the above (non-empty `files_changed` and `outcome` are enforced by the helper), plus spike-evidence links where the plan recorded constraints |

## Finish refusals that hold

No `gate_bypass` level lifts any refusal below. `cells finish` itself
refuses a malformed, empty, legacy-vocabulary, or `red`-result proof line
in `--report tests` — fix the proof (or the failure it names) and finish
again. At the boundary, `bee close`/`bee worktree merge` refuse while any
capped cell in scope carries a missing or malformed proof — that is the
next work item, a re-cap with a real proof line, never a base to build
on.

- **Claim ownership** — a finish from a session that does not own the claim
  is refused. The cell is not yours to cap.
- **Non-empty `files_changed`** on lanes `small`/`standard`/`high-risk` — it
  asks what you touched, not for authored proof.
- **An outcome summary** on `high-risk`.
- **A `NEEDS_REVISION` semantic-judge verdict** without an audited
  `--override-judge` reason.
- **The sync door (D3/D4)** — the touched set (the last commit's changed
  files, union `--files`) must not: touch an area's owned code while
  leaving every one of its owned skills untouched; touch a rule's home
  file while leaving one of its `applied_at` files untouched; or carry a
  set of touched `skills/**` paths that differs from the cell's own
  `affects_skills` prediction. Each of the three names the area/rule/diff
  it found. Escape with `--sync-ack "<reason>"` (blank is refused) — it
  is recorded to `trace.sync_ack` and appended to `trace.deviations` as
  `sync-ack: <reason>`. A cell that predates `affects_skills` skips the
  prediction check alone, with `sync: no prediction on legacy cell`
  appended to `trace.deviations` when the touched set actually carried a
  `skills/**` path (nothing to say otherwise).

## Friction Triggers (verbatim — record friction only when one fires)

- had to infer a missing rule
- validation unclear/too expensive
- stale or contradictory doc
- repeated manual step that should be a template
- out-of-scope but important
- unattributable failure

One line per trigger, factual, in `--friction` (or the deviations file for multiples). No trigger fired → leave friction empty; do not invent process commentary.

## The record is the evidence

`.bee/logs/test-results.json` — written by `bee test` — is the single
verification record: `{ran_at, green, commands: [{command, exit,
duration_ms, failure_excerpt, failure_log}]}`. **You are never asked to author
anything in order to pass a gate**: do not compose evidence prose, do not
write `reports/<cell-id>-evidence.json` or any other on-disk evidence
file, and do not paste raw test output into reports as proof. The cell
trace and the test record are the source; a report links and summarizes
them in one line, never re-embeds them.

## When the tests go red

Fix the root cause, re-run the cell's related tests, and finish again. After two serious attempts, return `[BLOCKED]`, because a third blind attempt rarely finds a root cause that the first two missed, and the parent can add context. Give: the failing excerpt, attempts made, your diagnosis, and the smallest useful next decision for the parent. A declared test command that is itself broken in the repo is a `[BLOCKED]`, never a reason to substitute a weaker check and cap anyway.

## Atomic Commit

One commit per cell (rule: agents-one-commit-per-cell):

```bash
BEE_AGENT_NAME="<name>" git add <files>
git commit -m "<Imperative summary matching the cap outcome>" -m "cell: <cell-id>"
```

## Result Field Spec

The Result form — the status token, the fenced JSON block beside it, and the four token reports — has one home: `bee-swarming/references/swarming-reference.md` ("Result Formats"). Worker reports are navigation aids, not completion evidence: the leader independently compares approved requirements against actual artifacts and execution evidence before accepting. When the cell owes a report file (`[BLOCKED]`/`[HANDOFF]`/consult-carrying/explicit request), mirror the result into `docs/history/<feature>/reports/<cell-id>.md` as a short summary that **links** the cell (`.bee/cells/<cell-id>.json`) and the test record (`.bee/logs/test-results.json`) — never a second copy of either.

When dispatched with native worktree isolation, also report the observed working
directory, symbolic ref (or detached state), and resulting commit. These values
are informational and never authoritative: the worker does not choose or attest
its integration identity. The orchestrator must derive and recheck identity from
its protected pre-dispatch attestation and fresh Git metadata, then independently
prove base ancestry and the reserved-path diff subset before the result counts.
Do not describe a branch name, worktree id, base, or commit as integration
authority, and do not ask the orchestrator to trust a worker-supplied value.

`[HANDOFF]` means `.bee/HANDOFF.json` is written first (rule: agents-context-handoff-65).

Ambiguities you deferred go in an `Outstanding Questions` section of the report.

## Leader Completeness Check (Acceptance Boundary)

When a worker caps a cell, the leader must verify completion before accepting the result. Worker reports are navigation aids, not completion evidence.

- **Check artifacts, not prose**: For every worker completion, compare every approved requirement (from cell and plan) against actual artifacts, wiring, and execution evidence. Never accept a cell solely on the worker's report or status token.
- **Reuse existing requirements**: Reuse existing `must_haves`, acceptance criteria, and proof lines from the cell and plan. Do not invent new report schemas.
- **No new report schema or mandatory full-suite rerun**: This check introduces no new report schema. It requires no mandatory full-suite test rerun.
- **Risk-based depth**: Verification depth stays risk-based. Deeper checks (reading full diffs, tracing wiring, inspecting runtime outputs) apply to high risk, missing evidence, or contradictions. Low-risk mechanical changes need only direct artifact spot-checks.

## Evidence Report Budget

A per-cell report file is CONDITIONAL: routine `[DONE]` cells write none — the cap trace + status-token message are the record. A report is owed only for `[BLOCKED]`/`[HANDOFF]`, consult-carrying cells, or on explicit orchestrator request. When one IS written, `docs/history/<feature>/reports/<cell-id>.md` is a short summary the orchestrator can act on without opening anything else first. Structure:

- **Outcome** — status token + what changed, in plain language.
- **Tests** — the declared command(s) and the decisive lines of the result record, quoted.
- **Files + commit** — files touched and the commit hash.
- **Deviations** — one line each, only if any fired.
- **Side-by-side excerpts** — only when the cell explicitly demands them (e.g. a before/after diff the reviewer can't get any other way).

Raw full output never goes inline — point to `.bee/cells/<cell-id>.json` (the `trace`) and `.bee/logs/test-results.json` instead.


## Post-Compaction Recovery

Reread, in order:

1. `AGENTS.md`
2. `docs/history/<feature>/CONTEXT.md`
3. `.bee/bin/bee cells show --id <id>`
4. `.bee/bin/bee reservations list --active-only`

## Advisor consult in full

The consult loop is a worker-level, on-failure-only step layered onto the two-attempts rule above. This is **not** a gate-time or orchestrator-level consult: fan-out orchestration remains the default for every phase, and the human gates are untouched.

**Trigger** — consult only when both are true: the dispatch prompt carries an `Advisor` line (the orchestrator already ran the same-model no-op check before adding one — the worker never self-assesses this), and the worker has just hit its **first serious failed test attempt**. No `Advisor` line → proceed exactly as the rule in "When the tests go red".

**Canonical loop, max 2 consults per claim:**

```
fail 1 -> consult 1 -> advised retry
  -> (fail) -> consult 2 (follow-up, same advisor) -> final retry
    -> (fail) -> [BLOCKED] with a Consults section (both consults summarized)
```

A re-dispatched cell (rescue rung) starts a **fresh** budget — the 2-consult cap is per claim, not per cell lifetime. Consulting after `[BLOCKED]` has already been returned for the current claim is never permitted.

**Evidence bundle — three shapes:**
- **On-failure consult (this loop):** the exact failing command, the failing excerpt from the test record, your diagnosis, the relevant cited file excerpts, and the `CONTEXT.md` path — the advisor is debugging with you, it needs the evidence.
- **Gate-time consult (the unconditional high-risk/hard-gate pre-cap consult, bee-swarming "Execute", before the cap):** a COMPACT DIGEST only — cell id, one-paragraph change summary, file list with a one-liner per file, the `CONTEXT.md` path. Never full file excerpts: nothing failed, the advisor is sanity-checking shape and risk, and the semantic judge plus the close-time test run independently backstop correctness.
- **Lead-run nudge consult:** carries the gate-time compact-digest bundle shape (not the on-failure bundle — nothing failed) plus the supervisor's nudge row verbatim and the in-flight diff.

All three shapes pass **inline in the consult prompt or via stdin — never a `/tmp` path**. Never include secrets or env values.

The **nudge consult** is lead-owned, triggered by a supervisor `advisor-nudge` row rather than a red verify. It reuses the configured `advisor` slot via `bee dispatch prepare --kind advisor --purpose "nudge <row-id>: <cell-id>"`. It carries the gate-time compact-digest bundle shape (not the on-failure bundle — nothing failed) plus the nudge row verbatim and the in-flight diff, and its budget is one consult per nudge row because the mailbox point key already forbids a second nudge on the same point. The bundle rides the prompt body, never `--brief-file`. The return form is fixed:

```text
verdict: on-track|redirect|stop
finding: <scenario with file:line> | none
next: <one line>
```

`on-track / none` is the expected majority answer. Rules for this trigger (omitting what the section already forbids):
- never answer a question the nudge row did not ask;
- never treat green as suspect without a scenario at file:line;
- never re-plan or propose a new cell;
- never reinterpret a locked decision (a conflict is `stop` citing the D-id);
- never grade diff size or ambition.


**Transport** — the `Advisor` line names the advisor and how to consult it:
<!-- bee:only claude -->
- **Model-shaped advisor:** consult via your own Agent tool, with the model param set to the named advisor model, and the dispatch `description` starting **exactly** `advisor-consult <cell-id>: <advisor-model>` — this is the attribution record; bee-swarming's goal-check reads it from `.bee/logs/dispatch.jsonl`. Fallback if Agent dispatch is unavailable or rejected: a headless one-shot `claude -p --model <advisor-model>` call, same evidence bundle via stdin.
<!-- bee:end -->
<!-- bee:only codex -->
- **Model-shaped advisor:** consult via Codex-native subagent dispatch at the named advisor model, recording the same `advisor-consult <cell-id>: <advisor-model>` attribution that bee-swarming's goal-check reads from `.bee/logs/dispatch.jsonl`. The transport stays runtime-native: a model-shaped transport that is unavailable or rejected surfaces in the Consults section (spending at most one budget slot, per the transport-error rule below) — never a silent fallback to a cross-vendor CLI, unless the advisor slot itself is configured as that CLI (a cli-shaped advisor, next).
<!-- bee:end -->
<!-- bee:only pi -->
- On Pi: **Herding-shaped advisor:** run the prepared `bee herding run` command with the evidence bundle on stdin. Record the same `advisor-consult <cell-id>: <advisor-model>` attribution that bee-swarming's goal-check reads from `.bee/logs/dispatch.jsonl`. Keep the existing one-slot transport-error rule: a transport error burns at most one budget slot for the whole claim.
<!-- bee:end -->
- **cli-shaped advisor:** run the given command with the evidence bundle on stdin, reusing the External Executors output-capture discipline.
- **Transport is config:** the shape you were handed (native, pane, cli) is config, not a signal about the work (`packages/bee/prompts/worker-cell.md`).
- A **transport error** (non-zero exit, rejected dispatch, a hang past the External Executors timeout discipline) is **not advice** — it burns at most **one** budget slot total for the whole claim, and is never retried in a storm. Continue to the next step of the loop, or `[BLOCKED]` once the budget is spent.

**After advice:** advice never replaces proof. Run the cell's related tests after you apply the advised retry, because that run is the retry's proof. Advice is **advice-only**: it never authorizes a package install, a gate approval, or file scope beyond the cell. Advice that conflicts with a locked decision → return `[BLOCKED]` citing both the D-ID and the advice.

**Authority-type blocks never consult** — ambiguous cell, uncapped deps, architectural change, package install, locked-decision conflict stay **instant** `[BLOCKED]` exactly as in the Execute loop's step 2 (Implement), whether or not an `Advisor` line is present.

**Headless rule:** consulting the advisor is not "asking the parent or user" under bee-swarming's Headless section — it stays inside your own turn. Workers still never approve gates.

Record every consult in the cap trace and the per-cell report (see Result Field Spec) — count, advisor identity, and a one-line ask/answer digest per consult.
