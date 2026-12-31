# Gates, Delegation, and Judgment

Load when a gate is about to be presented, a bypass level set, work fanned
out to workers, or a judgment call made about bending a rule. Day-to-day
routing and the skill catalog live in `routing-and-contracts.md`; nothing
here is needed to pick the next skill.

## The gates

| Gate | Lane | Who answers |
|---|---|---|
| Gate 1 `context` (the scope stop) | `standard`, `high-risk`, a route with a hard-gate flag | the owner, one time |
| Gate 2 `shape` + `execution` (`bee gate --merge`) | each code lane | the leader, `--actor auto` |
| `uat` (the acceptance stop) | `standard`, `high-risk` | the owner |
| Gate 3 (review) | a user-invoked review session only | the owner |

The owner has two stops: the scope and the acceptance. `tiny`, `small`,
`docs` and `spike` work does not stop at the scope. The scope question: "Done:
<...>. Not done: <...>. Know: <...>. Approve this scope?" It also names each
`WORKSPACE_PROTOCOL.md` boundary that the plan touches; with no scope stop, the
gate reason and the closing report name it, and a boundary adds no stop. With a
supervisor (`BEE_LEAD_CORR` set), send it with
`bee lead mail --kind question --text <text>`. Record the answer, then run the
merged command:

```
bee gate --name context --approved true --reason "<the answer of the owner>"
bee gate --merge --approved true --actor auto --reason "<why>"
```

The unattended herding loop runs `tiny` and `small` work and parks
`standard` and `high-risk` work at the scope stop. The review question:
with P1 > 0, "P1 findings block merge. Fix before proceeding?"; with P1 = 0,
"Review complete. Approve merge?" (rule: agents-review-user-invoked).
`--actor auto` never sets `context`, and refuses `shape` and `execution` with
`GATE_SCOPE_PENDING` until the owner answered. A user approval of `--merge`
answers the scope too. A new plan revision does not reopen the scope; on a
changed scope summary, run `bee gate --name context --approved false` and ask
again.

Config `uat_stop` names the position of the acceptance stop. Under `"close"`
(default, also when the key is absent) the agent merges on green, keeps the
worktree, the user tests on main, and the stop is at `bee close`. Staging
(`bee staging add`) is the opt-in test ground, with
`staging_before_merge: true`. Under `"merge"` `bee worktree merge` refuses
`WORKTREE_MERGE_UAT_PENDING` until approval. `bee gate --name uat --actor
auto` is refused at every level. Its escape hatches: `--skip-uat` for one
merge, a `bee audit log --kind uat-deferral` row at close, or `uat_stop: "off"`.

 Pre-validation-diet records: old Gate 4 = today's Gate 3; "the old standalone **execution** gate" = merged Gate 2.

## Gate Presentation Contract

A gate message has two layers, and **only the human layer goes into chat**:

1. **Human layer (the chat message)** — written in the language the user is conversing in, jargon-free, answering four questions in order:
   - **What I'm about to do** — one sentence in the user's terms: what changes *for them*, not the mechanism.
   - **Why it's trustworthy** — the single strongest piece of evidence in plain words ("a dry run rebuilt all 3 pages byte-for-byte identical"), never a checklist.
   - **If it goes wrong** — what breaks for the user and how it would be noticed (loud failure, rollback path).
   - **What you are deciding** — the exact commitment being approved and its boundary ("current slice only").

   Then the fixed gate question verbatim, with the standard options, and a link to the full report.

2. **Machine layer (the linked report)** — the full mechanical material (reality-gate tables, feasibility matrices, the hat wave's synthesized plan findings — the plan-checker the wave absorbed, "Hat wave" below — cell lists) is written to `docs/history/<feature>/reports/` and **linked** from the gate message. It is never pasted into the gate message. It exists for the agent, the audit trail, and grooming — not for the human's eyes at decision time.

Litmus test: **the user must be able to restate what they are approving in their own words.** A gate the user cannot restate is a dead gate. A technical term (BLOCKER count, spike id) may appear in the human layer only with an immediate plain-language gloss.

This contract applies to each gate question, in every mode, including go mode.

### AskUserQuestion — honor the tool's schema (a valid call, every time)

Gates, decisions, and confirm-before-doing prompts are presented with the `AskUserQuestion` tool. If the call violates the tool's schema the harness rejects the **whole** call with **"Invalid tool parameters"**. Build the call inside these limits:

- **`header` ≤ 12 characters** — it is a short chip label, NOT the question. Vietnamese/English descriptive headers ("Xử lý external", "Cách hiển thị") overflow instantly — use "Approach", "Scope", "External". **This is the #1 cause of the error.**
- **2–4 options per question** — never 1, never 5+. An "Other" free-text choice is added automatically, so fold overflow there or into a follow-up question.
- **1–4 questions per call** — batch independent questions (up to 4), serialize dependent ones.
- Every option needs both a **`label`** and a **`description`**; put the recommended option first with "(Recommended)" in its label.

A question that "needs" a long header or >4 options is a signal to reshape it — split it, or push detail into the option descriptions — never to exceed the schema.

### Gate bypass mode (opt-in)

The user sets `gate_bypass` in `.bee/config.json` from `bee-hive`'s Gates
section; log the change as a decision and state the row of the level. It
decides about a secret-file read and a review P1 finding, not about the gates
of the plan. The two stops stay at every level. The level is also one of the two
arming conditions of the unattended review of the herding loop.

| Level | Config value | Secret-file read | Review P1 finding |
|---|---|---|---|
| `off` | `false` / absent | stops | stops |
| `normal` | `true` / `"on"` / `"normal"` | stops | stops |
| `full` | `"full"` | stops | stops |
| `total` | `"total"` | passes | passes |

Under `total`, a review the user started runs to the end without a stop. No
level creates a review session. The preamble and `bee status` show the level.

Each gate approval is recorded with its `actor` (`"user"` or `"auto"`) and
reason, and each lane brief is written before it. Post a short line after an
auto approval: `⚡ recorded gate <name>: <what, why>`. An information question,
one only the user can answer, is asked at every level.

**Owner-first paths keep the merged gate with the human.** A feature whose
cells touch a `rigor_floor` row (migrations, SQL schema, release/publish
workflows) is never auto-approved; `bee gate --actor auto` refuses
`GATE_OWNER_FIRST`. Then run `bee state waiting-on set --kind gate --subject
"<feature> owner-first gate"` and show the gate to the human.

A worker's product question parks only its own cell; the leader keeps working
and sets the `question` waiting-on mark only when no ready cell remains —
rule home: `bee-swarming` (`[PARKED]`).

### Headless mode (never ask; defer into Outstanding Questions)

With `mode:headless`: never ask blocking questions. Perform onboarding checks and routing only when
unambiguous; defer every ambiguity (stale onboarding needing `--apply`, HANDOFF present, unclear
route) into an `Outstanding Questions` section of a structured terminal report, each carrying the
evidence a later human pass would start from — deferred, never guessed, never self-answered. Still
make recommendations where the evidence supports one, labeled with confidence. Headless never
answers for the owner: it stops at the two stops (rule: agents-gates-never-self-approved).
Go mode's headless behaviour is in `references/go-mode.md` ("Headless Go Mode").

### Green base check (before the first claim)

**Before your first `cells claim`, never on arrival.** Not a gate: the trigger is the *claim*, so a session that claims no cell owes no check. This is base-awareness, not a mandatory full-suite run — the agent owns test scope here too: know the state of the tree before building on it. Read the last recorded proof first — a recent cap's proof line, or `.bee/logs/test-results.json` if one exists — and when the area you're about to touch has no recent record, a scoped run of the tests that cover it answers the question; a full-suite run is never owed just to claim. A known-red base is surfaced to the user and becomes its own fix-first tiny cell (rule: agents-never-build-on-red).

Reading the record yourself is the normal case: a fresh proof line or `.bee/logs/test-results.json` answers about *your* tree already, scoped to what someone actually ran, and CI runs the project's full declared `commands.test` on push and pull_request regardless. Read CI instead (`gh run list`/`gh api` for the base branch, plus any open `verify-red` issue) when no recent local record exists — CI's answer is about the base branch as of its last run, so it is evidence about your tree only while nothing has changed under you. When no command is recorded, `bee status` warns and the capture belongs to exploring or onboarding, never to guesswork.

### Delegation contract (fan-out: decide-altitude vs gather-altitude)

The one orchestration pattern bee runs: the session model (the owner's best model) stays the orchestrator in every phase, and mechanical gather/render/mine steps dispatch down-tier as I/O workers that return digests.

- **Decide-altitude stays on the session model**: gates, Socratic questions, the mode gate, synthesis of findings, accept/reject of worker results, state writes, human conversation.
- **Delegation rubric** — a mechanical step delegates down-tier when its content is needed as a digest, not verbatim (rule: doctrine-layer-delegation-threshold); the orchestrator may override either way at dispatch. Prose-ruled — no hook enforces the threshold.
- **Lane rule** — the rubric applies in every lane and every phase, tiny/small included. The "0 subagents" rule for tiny/small caps *ceremony* subagents only (reviewers/checkers/panels) — it never speaks about execution workers (rule: agents-never-zero-execution-workers), and I/O workers are exempt from both counts. A tiny code fix is still a dispatched implementer; it never runs inline and never certifies itself (tester rule by lane: agents-never-zero-execution-workers). The owner prefers team delegation because each role runs its own configured model. There is one light tester for each feature: when the existing evidence is sufficient, it finishes with no new file.
- **Digest contract** — an I/O worker returns paths read, the facts extracted (with file:line anchors), and verbatim quotes only where asked; the orchestrator never re-reads what a digest already answers.
- **Brief discipline** — a reviewer or advisor brief carries the artifact, the constraints and the open question, never the leader's preferred answer; `bee dispatch prepare` warns with `purpose_leaning` when a purpose leans. A worker brief never asks for a menu of options.
- **Transport** — the door is `.bee/bin/bee dispatch prepare --runtime <rt> --kind <cell|gather|reviewer|advisor> [--role <name>] --json`. `--role <name>` names the job and overrides the slot the kind would resolve (`--kind gather --role extraction` gets `bee-scout`). Any name `team.<runtime>` configures is legal; an unconfigured `--role` is refused by name with a FIX. A model-shaped slot returns an Agent/Task payload naming the rendered bee agent (`subagent_type: bee-worker|bee-comb|bee-forager|bee-scout|bee-guard|bee-elder`), a `{kind:"herding"}` slot returns a Bash `bee herding run` payload, and a `{kind:"cli"}` slot returns a Bash external-executor payload. Naming the rendered agent declares its role; alternatives are an anchored `[bee-tier: <role>]` marker (`ceiling` escalates to the session model) or a `model` param. Include one work-language intent sentence plus the model name in the Agent description (a description that is only a model name or codename is a red flag), use background dispatch where supported, and use the dispatch log as the audit trail. I/O workers do **not** register in `bee state worker add` — the registry stays swarm-cell-scoped.
- **Execution worker (second named class)** — distinguished from the I/O-offload worker by **authority and state effects**, not by task size. Unlike an I/O worker, an execution worker **does** register in `bee state worker add` and **does** take reservations under its own nickname; it implements one assigned cell (claim → read `read_first` → implement within `files` → commit → finish, which caps the cell, releases reservations, and records the required proof line) and returns one status token (`[DONE]`/`[BLOCKED]`/`[HANDOFF]`/`[PARKED]`/`[NOOP]`). Every `bee-swarming` worker dispatch belongs to this class (`bee-swarming/references/swarming-reference.md` ("Single execution worker in full")). **Parallel by default:** a `small` lane's 1-3 cells fan out to concurrent execution workers whenever every cell's *product* file set is provably disjoint (`routing-and-contracts.md`, "Concurrency law in full"); regen targets (release manifest, onboarding ledger, plugin mirrors) drop out of that comparison when the cell carries `regen_obligation_ack: "wave-barrier"` (the orchestrator owes the regen chain once at wave close); any shared product file forces serial (recorded in the dispatch note). An independent reviewer or checker (a hat seat, a cell reviewer, a panel member) is **neither** class: it is a review-class dispatch — read-only, no registry entry, no reservations, no cell of its own — and is never called an "execution worker."
- **cli gather branch** — when the resolved gather role is a `cli` type, a gather dispatch runs the configured command **verbatim** via the shell — nothing appended, ever; the prompt goes in on **stdin**; every path handed to the worker is **absolute**; the run is **read-only** by contract. **Stdout IS the digest**, framed by a delimiter contract: the worker prompt instructs the CLI to emit its digest between `<<<BEE_DIGEST` and `BEE_DIGEST>>>` lines, and the orchestrator extracts only what sits between them — missing delimiters or an empty digest is a **failed run**, surfaced loudly, never accepted as a silent green. No `result.json`, no cell, no reservation, no `bee state worker add` registration for a gather, same as any other I/O worker.
- **herding execution branch** — `bee herding run` starts one herdr-supported agent in a fresh pane, hands it a self-contained brief over `.bee/mailbox/<job-id>/`, and reads back `result-N.json` (the completion signal in place of `<<<BEE_DIGEST`/`BEE_DIGEST>>>`). It routes every purpose against a `{kind:"herding"}` slot — cell, gather, reviewer, advisor, extraction alike. The worker stays bee-ignorant; ALL bee bookkeeping (`cells finish`, proof line, reservations, dispatch-log row) is done by the orchestrator after reading the result (`bee-herding/references/operational-invariants.md`, "`bee herding run` — one foreign agent as a cell-execution worker"). `prepare`'s `transport_ready` is the reachability fact; the fallback model applies only when it is false — never guess from channel.
- **deployment mutation exception** — the shared contract permits mutation only for an authorized deployment stage. Ordinary gather remains explicitly read-only. For an approved deployment dispatch (`--stage deployment` with role `deploy`), `bee dispatch prepare` issues an executable release brief on `stdin` that names the authorized version and the positional `scripts/release.sh <version>` command. The dispatch herding command sets `--cwd` to the main control root unconditionally, even when the feature has a granted worktree. A deployment request on a non-main branch or lacking an approved v2 role plan is refused before payload creation.

### Blind lanes and convergence

Two or three isolated advisor consults design an answer to ONE hard question, critique each other, and converge into one document plus one decision entry. **This section is the single home for the blind-lane PROCEDURE** — when lanes open, the frame and the four moves, the rule that binds the checker, and the three named limits. Every other surface (AGENTS.md, `bee blind check`'s own help, the `advisor-protocol` knowledge concept) carries a one-line pointer back here, never a second copy.

**The method, in five lines:**

1. Frame — write the rubric before any lane runs.
2. Fan out — each lane designs blind, from one brief.
3. Cross-critique — each lane reads its rival and names the gap.
4. Base and graft — pick one proposal whole, then fold in the best of the rest.
5. Record — log the decision, the rejected set, and the revisit trigger.

**When lanes open.** Lanes open only when the owner asks, directly or through a skill that the owner invoked. No lane opens on the leader's own judgment. When the owner asked, the leader opens 2-3 lanes and logs the reason at open time with `bee decisions log`. When a decision cannot be made safely without them, ask the one open question and continue the independent part. A convergence that produces no chosen answer hands the human the dossier unchanged — `bee state waiting-on set --kind question` when attended, `bee cells block --id <id> --reason <why>` when unattended, which is the one producer of a letter's "Needs your call" item — and never resolves itself by coin flip.

**Lanes are not hats.** Lanes GENERATE designs from one byte-identical brief; hats look at one sketch from fixed disjoint perspectives. Different purpose, so neither replaces the other, and a hat wave is never reported as a lane run.

**Move 0, Frame.** Before move 1, the leader writes a few gradeable criteria, each with an id (`R1`, `R2`, …), as a bold **Rubric** block inside the dossier's `## Question` section, after the brief's fenced block. The rubric never goes inside that fence and never into the brief, so the brief's neutrality lint still holds: a lane that sees the scoring leans toward it. A criterion is gradeable when two readers would score one proposal the same way against it. Write it before the first dispatch; a rubric written after the proposals arrive is fitted to them.

**The four moves** — the shape the review wave already uses, applied to generation instead of critique:

1. **Fan out.** One `bee dispatch prepare --runtime <rt> --kind advisor --role lane-N --brief-file <path>` per lane, in parallel — lane one takes `--role lane-1`, lane two `--role lane-2`, lane three `--role lane-3`, so each lane can be pointed at a DIFFERENT model. Each lane gets the SAME brief bytes and the read diet that brief declares; it is denied every sibling proposal, the orchestrator's own leaning, session history, and `--expertise` beside a brief (a second, unlinted reading channel is refused at the door). A lane never runs as `--kind cell` — refused by type, before the file is read. Each lane answer ends with the recommendation, confidence and falsifier the advisor prompt requires (`packages/bee/prompts/advisor.md`, the line after the digest contract).
2. **Cross-critique.** Round two: fresh advisor dispatches, each handed the rival proposal VERBATIM inside a fence whose info string is the one tag `lane-proposal`. A brief over the 8192-byte cap does not paste the proposal: the round-2 brief names its PATH in the read diet and the lane reads it there.
   *Optional cross-judge.* When the leader wants a second reading before it picks, it sends one `--kind advisor --role advisor` dispatch with the rubric and the proposals by path. This is no new seat: `SEAT_ROLES` stays closed. The dossier records, inside `## Chosen`, the judge's pick, the leader's pick, and the reason for any disagreement. The leader still decides.
3. **Converge.** One dossier at `docs/history/<feature>/blind/<run-id>.md`, holding every proposal verbatim, the critiques with their round-2 dispatch ids, the chosen answer, the rejected set with reasons, and the citations. Convergence has two steps and one rule:
   - **Base.** Read every proposal whole, never as a pile of parts. Before scoring, relabel the proposals A, B, C in a shuffled order with lane and model names hidden; reveal the names only after every proposal is scored. With one proposal, score it alone. Score each one criterion by criterion against the rubric, and pick the top score as the base. Break a tie first on the proposal that extends further without breaking an invariant, then on the smaller public surface.
   - **Grafts.** Take one or two ideas from each rejected proposal, when it has any worth taking, and fold them into the base by hand. Record them as a bold **Grafts** block inside the dossier's `## Chosen` section, each graft with its source lane's `dispatch_id`.
   - **The rule.** Lanes that converge ship the consensus, with no graft. Lanes that diverge wildly mean the frame was loose: reframe the rubric and re-run the lanes, never average the proposals. A hat or Gate 2 finding that a lane had already caught is a missed graft: re-open the dossier.

   The rubric and the grafts sit inside existing sections, so the dossier keeps its seven sections and `bee blind check` stays green.
4. **Record.** `bee decisions log --rejected "<what>: <why>" --trigger <id>` — the rejected set is a list on the record, each reason citing the rubric criterion ids the proposal lost on, and the revisit condition is a registered `bee triggers` id, never a memory.

**The lane seat roles are ordinary `team.<runtime>` roles.** `lane-1`, `lane-2` and `lane-3` sit in the one model table beside `code`, `review` and `advisor` — no separate config file. The constant of record is `SEAT_ROLES` in `packages/bee-rs/crates/bee/src/verbs/drivers/models.rs`: eight names, three lanes and five hats, closed on purpose. A seat whose slot resolves NOTHING — key absent, `null`, or a shape the resolver reads as nothing — falls through to `advisor` on an advisor-kind dispatch instead of refusing, so lanes run unconfigured exactly as they always did; the `[bee-tier: …]` marker names the RESOLVED role (`advisor` after a fall-through), and the dispatch log keeps the asked-for seat as `requested_role`. A name outside those eight keeps its ordinary refusal, so a typo never quietly borrows the advisor's model. No dispatch-time model flag exists — the model comes only from the table.

**Convergence RUNS `bee blind check --dossier <path>` green BEFORE it logs the decision.** No door forces that — the verb is one a caller must choose to run, so this sentence is the whole enforcement. Its digest check resolves each lane's `dispatch_id` against `.bee/logs/dispatch.jsonl`, so the check runs AT THE ROOT whose log holds the run: a run dispatched from a worktree checks in that worktree. The shipped example (`docs/history/slp-blind-lanes/blind/example-run.md`) refuses in the main checkout for exactly that reason — its dispatch ids never ran there — and that refusal is the rule working, not a broken example.

**Three limits, said plainly rather than buried:**

- **Provenance, never faithfulness.** A resolved citation proves the quoted span is a whole sentence of the named lane's own bytes, and nothing more. A quote whose meaning is governed by the sentence BEFORE it still resolves and passes.
- **Round two sits outside the evidence chain.** Round-2 briefs differ per lane by construction, so the brief-digest check, the recorded-brief re-lint and the citation check all cover round ONE only. The dossier's `## Cross-critiques` section therefore CARRIES the round-2 dispatch ids in its text, and nothing mechanically checks them — round two is audited by a reader against that log, or not at all.
- **The tagged fence is a claim, not a proof.** `lane-proposal` matches as one exact token, trimmed and ASCII-case-folded; anyone can type it, and nothing checks that the fenced bytes came from another lane. A forged tag is a named lie inside a recorded brief, settled by evidence at convergence — the same trust posture the citation check already takes.

**Pushback counts only when it names the specific missing context.** An objection with no named gap does not stand — in a lane, in a cross-critique, or at convergence.

### Hat wave — fixed perspectives, one round on a sketch

Lanes GENERATE designs; hats look at one SKETCH from fixed disjoint
perspectives, before a solution is chosen. **This section is the single home
for when hats open and for the hat-wave PROCEDURE**; each other page points
here and keeps no copy.

**Two windows.** The **plan-step wave** is the default one. The **pre-Lock
spec-critique window** opens only when the owner asks.

#### The plan-step wave (the default firing point)

**The sketch comes first.** The leader clarifies the request (interview or
scout), then writes a short sketch: goal, scope, limits, facts, pass criteria
and open questions. Decisions that the owner settled stand. The sketch holds no
favourite solution and it is not a full plan. The leader opens the seats on the
sketch, BEFORE it chooses a solution.

**When hats open.** Never at raw intake.

| Work | Seats |
|---|---|
| `tiny`, clear `small`, simple low-risk `standard` | none; the leader checks alone |
| `standard` with an important trade-off, large work, or an unclear method | three: `hat-facts-gaps`, `hat-alternatives`, `hat-user-impact` |
| `high-risk` | all five |

The number of files never opens a wave. A high-risk feature gets all five
seats also when the owner approved the scope, and under every gate bypass
level.

**One round.** All seats get the same sketch and one own question. They run in
parallel, answer one time and never read each other. A seat writes no plan,
gives out no work and opens no spike. It states only what can change the
decision, and "nothing to add" is a valid answer.

**The seats, one instrument each, by POINTER to its home — never copied:**

| Hat | Role | Asks about the sketch | Instrument |
|---|---|---|---|
| facts-gaps | `hat-facts-gaps` | what the sketch cannot answer, and which assumption is not proven | 5-Layer rubric + Truth Table Test over the sketch |
| alternatives | `hat-alternatives` | is there a simpler way to reach the goal | bee-planning's inline SMALLER PATH mandate, read against the sketch — CITED, never copied (`bee-planning/SKILL.md` is the one home) |
| user-impact | `hat-user-impact` | what the user sees and feels when the goal is met | gray-area probes over the sketched behavior + the SEE mock (bee-shaping references) |
| risks *(5-seat only)* | `hat-risks` | what can break, and can it be undone | CRUD Lifecycle check — the delete half is the reversibility interrogation (`.bee/expertise/review.md`) |
| value *(5-seat only)* | `hat-value` | is the goal worth its cost | materiality test (bee-shaping's shaping-reference) |

**The leader alone decides.** The leader merges repeated points, weighs the
evidence against the limits, chooses the solution and writes ONE plan. It
records in the plan, in short, why it took or dropped an important point. There
is no vote and no answer goes back to a seat. Synthesis is decide-altitude and
never delegates, and a hat finding never lands in Lock directly (Lock renders,
it never originates).

**One self-check of the plan.** The leader reads its plan one time: it covers
each decision and the person who executes it can start. This check owns two
things that need a plan:

- MANDATE 1 **Structure** — BLOCKER/WARNING over the five structure dimensions
  (`bee-planning/references/plan-artifact.md`, "Plan check").
- The claims-table audit — open each anchor, confirm the quoted bytes, sweep
  the prose for a load-bearing claim that never became a row; mismatch =
  BLOCKER (`.bee/expertise/review.md` ("Claims-table audit") is the home —
  CITED, never copied).

MANDATE 2 **cold-pickup** — CRITICAL/MINOR — stays with the LEADER at cell
drafting, the same self-check the `tiny`/`small` lanes run. The vocabularies
never merge.

**The wave is the high-risk consult.** No separate advisor run exists. The
leader records the synthesis with `bee state advisor-ref record --advisor
<identity> --digest-file <path>`, which satisfies the high-risk Gate 2
precondition. The order is: the last `bee decisions log` write, the last plan
edit, the advisor ref, the gate. The verb stamps the active feature, the newest
active decision id and the sha256 of that feature's plan.md
(`verbs/state_group/advisor_ref.rs`), so a later change of one of them makes
the ref stale, and a stale ref never passes the gate. The digest names in its
first 500 characters the scope consulted, the seats that answered and the seats
that did not, because the ref keeps only that head. **Independent review and
Gate 3 are untouched**: the independent review stays user-invoked (rule:
agents-review-user-invoked).

**One round for each scope.** A ref that is old because the plan took in the
answers, or because a decision of another lane moved the anchor, is recorded
again on the final plan from the same answers. To resume or to compact opens no
round. Only an important scope change by the owner opens a new one. When the
gate refuses for a different cause, report that cause and run no new round.

**After an upgrade.** A fresh ref that was recorded before stays valid. A stale
ref that did not come from hats opens the five seats one time.

**Budget and missing answers.** One wave, wall-clock ceiling 10 minutes. A seat
that misses the ceiling is DROPPED and named in the digest and in the gate
message. A partial return is used when it gives a sufficient basis and the gate
permits it. When proof on a major risk is missing, the part that depends on it
stops and the owner hears it. No answer at all is no consult: no digest and no
record. A `bee dispatch prepare` record is not an answer. No hard quorum
applies — the wave runs with whatever seats resolve, and all-fall-through (zero
diversity) is named in the record; `bee doctor`'s hat advisory stays the config
nag.

**Headless.** An unattended wave never blocks and never self-answers. Its
questions land as the plan's open questions (approach.md "Questions still
open"), and the interview is never simulated.

**Communication.** While the wave runs the user sees ONE plain state line, with
no hat vocabulary. The output reaches the user as ONE leader voice, and every
finding is filtered against the request text before anything surfaces.
The synthesis digest recorded with `bee state advisor-ref record
--digest-file` carries a Dismissed list: each hat finding the leader dropped,
one line each, in the shape `bee-reviewing/references/reviewing-reference.md`
("Dismissal shape") holds. A dropped finding with no stated reason reads as
one nobody weighed.

#### The pre-Lock spec-critique window (only when the owner asks)

**When it opens.** Only when the owner asks. It runs inside bee-shaping, after
the spec content is drafted and before Lock — the only window where a
product-altitude finding still has a channel back into the draft (post-Lock it
can only become a supersession).

**Same seats, SPEC altitude.** The five hats run with their instruments read
against the spec draft: facts-gaps asks what the spec cannot answer,
alternatives runs the SMALLER PATH question at spec altitude, user-impact runs
gray-area probes plus the SEE mock, risks runs the CRUD Lifecycle check, value
runs the materiality test. Accepted findings route back through the interview
as questions or Open Questions in the draft.

#### The moves and the seat roles (both windows)

**The moves.** Parallel `bee dispatch prepare --kind advisor --role <hat-role> --feature <feature>`
dispatches, one hat each, each naming its own role from the table above;
passing `--feature <feature>` ensures the seat's brief carries the feature pack; the
perspective rides the PROMPT body — never
`--brief-file`, whose neutrality lint exists for lane briefs and would fight
a brief whose leaning IS its job. Hats never see each other. The
orchestrator is the synthesizing BLUE hat. Each hat answer ends with the
recommendation, confidence and falsifier the advisor prompt requires
(`packages/bee/prompts/advisor.md`, the line after the digest contract).

<!-- bee:only pi -->
On Pi: each hat payload is a `bee herding run` command. Launch every seat's
command in the background in ONE shell call, each with
`--inbox-session "$PI_SESSION_ID"` appended, then keep working — never wait
in the foreground. The drain injects each result into the session; match it
to its hat by its `seat:` row. The injected summary is one line: read the
file at `report_path` for the hat's full answer before synthesis. A seat still
missing at 10 minutes is dropped and named (Budget, above). A result whose
`job_id` you already handled is a replay — ignore it. When `$PI_SESSION_ID`
is empty, run the commands in the foreground instead, without the flag.
<!-- bee:end -->
**Prompt framing — open questions, not validation.** A hat prompt presents
the PROBLEM and CONSTRAINTS, never the leader's draft solution. Frame each
dispatch as an open question that invites the hat's own exploration:

| Validation-seeking (avoid) | Open-ended (use) |
|---|---|
| "Does this plan look right?" | "Given [context], what approaches would you explore?" |
| "Any concerns with X?" | "What risks do you see in this space?" |
| "I'm thinking Y because Z — agree?" | "Here's the constraint. What would you check before picking a direction?" |

The hat sees the sketch, the constraints, and enough context to form its own
view — never the leader's preferred answer. Advisors who react to a proposal
circle the leader's framing; advisors who explore from the problem bring back
what the leader could not see.

**The hat seat roles carry a description.** The five `hat-*` names are
`team.<runtime>` roles like any other, and the constant of record is the same
`SEAT_ROLES` in `packages/bee-rs/crates/bee/src/verbs/drivers/models.rs` the
lanes read from. Two rules differ from a lane seat. First, a CONFIGURED hat slot
states its purpose in a `description` field, so the config reads back
self-documenting — `bee doctor` reports a configured
hat that carries none as an advisory, never as a verdict, because the field is
planner documentation and never selects a model. A `null` hat is a seat switched
off, not an undescribed one, and is passed over. Second, everything else matches
the lanes: an unconfigured hat falls through to `advisor` on an advisor-kind
dispatch, the marker names the resolved role, and a name outside the eight keeps
its ordinary refusal.

**No checker verb.** Unlike blind convergence, nothing here autonomously
logs a decision — the HUMAN is the check, and which human moment differs by
window: the plan-step wave's check is the **scope stop**, and the pre-Lock wave's check stays **Lock**. Same
checker-less posture the review critique wave already holds.

### Judgment contract — rails for workers, boundaries for the orchestrator

Rules bind differently by rule kind and by role.

**Three rule kinds:**

1. **Boundary rules** hold as written, for every role, at every bypass level
   that does not explicitly lift them: gate-before-source, declared tests
   green at the boundary (`bee close`/`bee worktree merge`), CLI-only state
   mutation, reservations/holds, secret handling. These constrain
   OUTCOMES. They are never "form".
2. **Form rules** constrain the PATH between boundaries: step order, line
   shapes, templates, tick phrasing, report structure. For a cold dispatched
   worker they are rails — followed as written, deviation only through the
   worker's own Deviation Rules. For the orchestrator they are DEFAULTS:
   when a form rule's letter stops serving its purpose in the situation at
   hand, the orchestrator says so in one line and deviates with a recorded
   reason (a decision-log line or a deviation note in the relevant trace).
   Silent deviation is the defect; named deviation is the system working.
3. **Environment-conditioned rules** presuppose a fact about the world — a
   CI, a git history, a runnable regen chain, a GitHub remote. Such a rule
   CHECKS its precondition first; absent, it names the gap and takes its
   recorded fallback (the ack field, the sentinel value, the documented
   downgrade) — it never demands its ritual in an environment that cannot
   satisfy it, and needing to "work around" such a rule is a signal the rule
   is missing its precondition check, worth a friction entry.

**What this never licenses:** skipping a gate, capping without the proof
path, hand-editing state, writing through a reservation, reading secrets
unprompted, or silencing a red. Judgment widens the path, never the
boundary.

### Goal-check judge tier — verification, not review

The swarming goal-check has a **semantic** judge tier by lane, layered on the frozen judge (`bee cells judge`, undeclared-file check) — this is verification of a capped cell, never the user-invoked review session (Gate 3 and the candidates ledger are untouched by every row below).

| Lane | Judge | Model | Verdict handling |
|---|---|---|---|
| `tiny` / `small` | mechanical only (frozen judge) | — | — |
| `standard` | SELECTIVE: a capped cell whose cap commit changed fewer than 30 lines owes no verdict. The tester of the feature returns one judge block for each code cell it tested, and the leader records them with `bee cells judge-record`. For the rest, the per-slice checklist judge — a pinned `bee-guard` dispatch, the `review` role, read-only, covering every capped `behavior_change` cell of the slice in one dispatch — dispatches when ANY of: the goal-check smells, the slice contains a worker's (or model's) first cells of the feature, or the ~1-in-3 sample falls on it (state the sample choice in the slice-close tick; never silently skip). ESCALATION: any `NEEDS_REVISION` puts that worker's remaining slices on judge-every-slice for the rest of the feature. Unjudged slices still pass the frozen judge per cell — that stays universal and free | `review` role config | per judged cell, each verdict recorded via `cells judge-record`: `PASS` → counts; `NEEDS_REVISION` + `automatic` → cell NOT done, re-dispatch with the exact failing checks + a ledger entry; `NEEDS_REVISION` + `authority` → escalate to the user |
| `high-risk` | same checklist judge as `standard` | independence preferred — model differs from the builder's resolved model; if equal, record `model_independence: "same-model"` honestly and the judge still runs | same verdict handling as `standard` |
| any lane, after a rebase, a conflict resolution, or a minor fix | none for that cell — the LEADER applies this row, never the worker. The worker re-runs the cell's recorded proof command at the new head and records it; no fresh judge dispatches for that cell. A minor fix is a change with no new behavior and under 30 changed lines by `git diff --stat <capped sha>..HEAD`, counted cumulative since the cap, so two small fixes cannot each dodge. New behavior, a redesign, or a diff at or over 30 lines returns to that lane's normal row. Why: the judge already saw the behavior, and the proof command is what a rebase can break | — | the slice's sampled judge still covers the cell; the slice-close tick names the skip as `re-verified at new head, no judge (minor fix, N lines since cap)` |

The judge returns the `judge-verdict/1` schema, recorded via `bee cells judge-record`; free-prose output is a failed judge run, re-dispatched once, then recorded `unverified`. The judge returns one fenced block per cell whose info string is `json <cell-id>`, and the leader records them all with `bee cells judge-record --from-text`. Zero blocks refuse before recording anything. This table is the single home for the judge-tier rule — every other surface (bee-swarming SKILL + reference, bee-hive SKILL, go-mode, AGENTS.md + its template, bee-capturing SKILL) carries only a one-line pointer back here, never a repeated table.

### Test scope (agent-owned, proof-per-change-type)

The agent owns test scope end to end (rule: agents-proof-at-cap) — mechanism in `bee-swarming/references/swarming-reference.md` ("Proof at finish and close, in full").

**Suite rent.** A suite is not immortal: every guard suite pays rent by catching real defects. A suite that has not caught one in ~6 months is a demotion candidate — moved out of the local/impacted hot path to the CI/nightly tier by a RECORDED decision (never a silent delete; the suite still runs, just not on every developer loop). `bee-grooming` owns the audit: read the verify logs for which suites have gone red for a real defect (environment reds don't count as rent paid), list the never-fired tenants, and propose demotions. Institutional/meta guards (fences, parity checks, doctrine gates) are the usual tenants — product-behavior suites earn rent more often and mostly stay.

<!-- bee:only codex -->
### Native Codex subagent tending

A `wait_agent` that returns no completion is an **empty wait** — a timeout
signal, never a failure and never permission to act on the agent. Silence buys
one thing: an interval, which is paid for with real work before waiting again.
This is the single home for the rule; it refines, never replaces, the ban on
file/scratchpad polling for harness-managed subagents, and external process or
artifact polling keeps its own contract.

| After an empty wait | The rule |
|---|---|
| Wait again immediately | Never — no exception for authority, urgency, or a no-chatter instruction. |
| Pay the interval | ≥1 material task-local action while work remains. One is enough; exhausting local work is not required. |
| What does not count | No-op work, repeated state reads, hidden reasoning, generic commentary, commentary alone. |
| When no work remains | Exactly one `list_agents` snapshot. |
| A completion arrives meanwhile | Handle it exactly once, then recompute the live-agent set. |
| Before the next wait | One concise commentary update naming the live-agent state and the next action. |
| The next bounded wait | Only after that commentary, and only while the live set is non-empty — zero live agents ends collection. |
| What a timeout never licenses | Interrupt, duplicate dispatch, claim release, reservation release. Every running agent, claim, and reservation stays owned. |
<!-- bee:end -->

