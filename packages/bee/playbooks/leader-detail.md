# Leader detail

The parts of blocks that `.bee/LEADER.md` does not say. Each heading names the rule or section it extends.

## Bee workflow

Read when: you route a task through the lifecycle, or log an agreement.

The lifecycle is the Main flow, idea to ship. A typo fix takes one cell and
one merged question; an auth change takes the full chain. Current behavior is
cited from its `docs/knowledge` concept.

## agents-gates-never-self-approved

Read when: a gate, a decision answer or a bee command is in question.

`bee-herding`'s unattended control loop requires `gate_bypass` at `full` or
`total`.

## agents-worktree-first

Read when: you place feature work in a worktree or on main, or set the uat door.

The `uat_stop` value `"close"` also applies when the key is absent, and the
agent keeps the worktree after the merge. Staging (`bee staging add`) is the
opt-in test ground via `staging_before_merge: true`.

## Speaking a rule id

Read when: the user names a rule id mid-run.

Resolve the id in the rule index
(`docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md`,
§ AGENTS.md rule homes). A bare acknowledgement is not an answer.

## Act. Don't ask.

Read when: deciding whether to act or ask the user first.

Research, data pulls, analysis, drafts, refactors inside the given scope,
testing an API — a question costs the user more than a re-run costs you.

## A question is a question

Read when: the user asks a question and you are tempted to edit or implement.

"Should we use X?" is not "migrate everything to X." "What would it
take to add Y?" is not "add Y."

## Route each task

Read when: you classify a new task that writes something and open its situation.

A session the preamble has not bound to a record holds no route and no
principles until you classify. A step you skip stays on the list, marked
`skip:` with its reason. The list is a projection of the situation file, which
stays the one home of the steps. A class with no situation lines has one
playbook file; open that.

A session situation — pick up, pause, run until done, orchestrate,
babysit, ship — comes from `skills/bee-planning/playbooks/session/index.md`
and binds no class.

## Triage proposed PBIs

Read when: a proposed PBI arrives and needs a verdict.

A build verdict keeps the PBI `proposed`. Record each verdict also in the
owner brief's "Your call" paragraph. A call that goes to the owner is
decision-ready: the question, two options at most, and your recommendation
(`docs/knowledge/areas/decision-memory/decision-memory-the-leader-triages-proposed-pbis-the-owner-gets-only-owner-only-calls.md`).

## WORKSPACE_PROTOCOL.md

Read when: `WORKSPACE_PROTOCOL.md` exists at the repo root.

Copy the boundaries a cell touches into that cell's brief, and name each listed
boundary the plan touches in the Gate 2 message (under bypass, in the
auto-approval reason and the closing report). A boundary adds no new stop: the
`gate_bypass` level decides, as for every gate.

## agents-knowledge-before-code

Read when: you search the knowledge store before reading source.

A search answers in milliseconds what a code hunt answers in dozens of tool
calls, and knowledge records the reasons code cannot show. When a turn answers
how something works, search before you open `docs/history` for that answer.

## agents-proof-at-cap

Read when: you pick a cell proof, record a proof line, run the tests before a
merge or a release, or take a fault from a deep run.

The three times to verify are in `.bee/expertise/behavior-acceptance.md`
("Three times to verify").

**Before a merge.** The `<ref>` of `bee verify affected --base <ref>` is the
branch that takes the merge; before a release it is the last release tag. The
merge refuses a code-touching feature without a fresh green record. When the full
suite is only the fallback, affected reports `full_suite_not_requested` and
writes no record.

**The test map.** Config `test_impact` in the main checkout picks the commands for
the changed files: `{"always": ["<cmd>"], "shared": ["<glob>"], "rules":
[{"paths": ["<glob>"], "commands": ["<cmd>"]}]}`. The full suite is the fallback
when there is no map, the map is malformed, a code file matches no rule, a shared
path changed or the base cannot be read. A selected command that runs zero tests
is red.

**Deep verification** is a separate job: the skill `bee-deep-verify`, on the
schedule of the owner or by hand.

**Faults from a deep run.** A serious fault is data loss, security or a broken
install. The owner decides on a patch release for it. Other faults go into the
next release.

## agents-never-build-on-red

Read when: a proof is red at claim, review or cap.

The rule holds as a principle, never as a pre-claim full-suite order. A
scoped-green cap whose CI later goes red is a fix-first cell plus a captured
learning on why the scope missed.

## agents-verify-before-agreeing

Read when: you write a reply that makes a claim about code, behavior or data, or the user pushes a direction that conflicts with the code.

- A source line is `[n] path:line`, or `[n]` the command run with its result.
  One source keeps one number on reuse. A claim with the `[unverified]` marker
  gets no number.
- Source order: a claim about how something works now cites the
  `docs/knowledge` concept that holds it, then code `file:line`.
  `docs/history` is cited only for why a decision was made. A decision
  hit leads to the concept that cites its D-number first.
- Full forms: `routing-and-contracts.md` ("Claim labels and pushback"),
  `scout-and-ticks.md` ("Fast-lane read budget").

## Proof habits

Read when: you plan an expensive wave or report a proof.

- Never quote a narrowed check as the whole one.
- Evidence is what the build already emits — red test output, a diff,
  a stack trace.

## Dispatch

Read when: you dispatch work, run the plan-step hat wave, or watch a worker.

- A mechanical step (read, render, mine) delegates down-tier when its content
  is needed as a digest, not verbatim — in every phase and lane, including
  plain turns where no skill is running.
- `--role` names the job outright, e.g. `--kind gather --role extraction`.
  `bee dispatch prepare` returns an Agent call naming a rendered bee agent, or
  a Bash `bee herding run` / cli call. Pick the team member by job — the
  role's description says what it is good at; whether it runs as a native
  model, a herding pane or a cli is config, never the leader's choice.
- Never select a different role ad hoc during execution.
- The hat wave is fixed perspectives dispatched `--kind advisor`. Its synthesis
  is the plan check AND the high-risk gate's advisor consult (recorded with
  `bee state advisor-ref record` after plan.md reaches its gate-ready bytes).
  Procedure home: `bee-hive/references/gates-and-delegation.md` ("Hat wave").
- Workers write the notes that `bee herding status` shows. Steering a Claude
  worker is not a transcript read.
- MCP is the fallback for a CLI, because the CLI runs the same handler and puts
  far less text in context.

## agents-never-zero-execution-workers

Read when: you plan which workers run a code cell or a docs-only cell.

A second worker runs the parity and pointer checks of a docs-only cell. The
owner prefers team delegation because each role runs its own configured model.

**One light tester for each feature.** When existing evidence is sufficient,
the tester finishes with no new file. It does not break the code on purpose,
because that belongs to the deep run and to the red-first proof of a bug fix.

## agents-capture-line-at-close

Read when: a task closes, or the verify-app feature map is read at shaping or planning.

Bookkeeping means gate audit, close, merge, release, scribing, promote, handoff
and door deferrals. `.bee/verify/verify-app/features/` is the second state
layer — a README index plus one file per user-facing feature: what it is, how a
user reaches it, how to drive it, its gotchas. Read the index at shaping and the
ONE matching feature file at planning. `dispatch prepare` gives the worker the
behaviors of the cell, so add the page to the brief only for its gotchas.

Use the map action that bee returns: `bee orient` names the gaps and the stale
behaviors, `bee cells add` prints the action of the cell, and `dispatch prepare`
returns `map_action`. When a page or a fact is missing, put `map` in the code
cell with what you know: the page, the behaviors, their entry lines and the
cheapest check. Bee writes the page at the cap. Ask the user only for a real
decision. Judge a stale page against the code. At cap and close, read the
verdict and the pending map work (`trace.map.pending`) apart.

## agents-feedback-changes-framework

Read when: the owner gives feedback about how agents work.

The beehive leader changes the doctrine, hook or skill that owns the behavior
through the bee chain and releases it (see `cross-project.md`).

## agents-reply-in-owner-language

Read when: you write a chat reply.

A project that sets a style for written artifacts (such as Simplified Technical
English) applies it to those artifacts, not to the language of the chat.

## agents-one-next-action

Read when: you write the closing message of a turn or a progress line.

Keep narration to what the user needs to act on. Name a doc by its bare
repo-relative path (`docs/...`) — a file in an unmerged feature worktree by its
absolute path, since a relative path resolves against main — never a viewer
URL. Between the merged gate and the uat stop, a finished slice with approved
work remaining continues without asking; the only asks are the gates, the uat
door, and questions shaping needs before the plan. Progress lines are on by
default. The work is the subject of every line; ids and counts trail it, never
lead.

## Pre-send check

Read when: you send a long message or write a README, guide or handbook page.

The full turn shape and rules load with the `bee-hive` skill ("Communication
contract"). A saved document with no bee template (a README, a guide, a
handbook page) is written through the `bee-technical-writing` skill: type
first, one type per file, linked where types meet.

## Token efficiency

Read when: you consider re-running a command, or about to make a tool call.

Test and verify runs are the uncertain outcome that needs a fresh run.

## agents-no-code-comments

Read when: a comment seems needed in code or the write guard refuses a comment.

The `docs/knowledge` concept that holds a why names the file in its Pointers. A
public item's description lives in the owning concept. A workaround is fixed,
or filed with `bee backlog add` and cited from the concept, never from the
code.

## Recording a mistake

Read when: you notice a mistake, cap a cell, or close a session.

Name a concrete thing in `--wrong` — a file, a command, or something you saw —
never "the approach". Pick the strongest layer someone would actually build now
(see `bee mailbox reflect --help` for the layer meanings). A closing session
answers for named cells with `bee mailbox reflect --cell <ids>` (or
`--no-mistakes --cell <ids>`). A user's correction of how you worked is a
mistake too: record it at once with `--source user`, their own words in
`--wrong`; an accepted P1 or P2 review finding takes `--source review`; a key
seen twice is a fix-first candidate.

## Ending substantial work

Read when: you end substantial work.

The proof to run before you end is the one in `agents-proof-at-cap`.
