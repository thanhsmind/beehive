# Execute — the worker contract

Read this when you are the worker for one assigned cell id. The orchestrator side lives in `SKILL.md`.

Your dispatch prompt is the assignment: one cell, claimed for you, its
listed files reserved under your nickname. Everything else comes from CLI
outputs — when a verb refuses, its message names the fix.

Two contract guards can refuse the cell before you run it — at the claim
door and again at `dispatch prepare --kind cell` — both typed, both
mutating nothing, both naming their own remedy: `CONTRACT_RETIRED` /
`CONTRACT_UNSETTLED` when a decision the cell cites has left the active set
or carries a `waiting`/`due` trigger, and `CONTRACT_UNCITED` — the mint
trap — when a test-writing cell cites no `contract:<name>` decision at all.
A `cell.decisions` entry that resolves to no store decision (a local `D1`
pointing into a CONTEXT.md table) is passed over silently, never refused
(`docs/knowledge/areas/workflow-state/dispatch.md`).

The prompt carries the user's original request VERBATIM under a
DO-NOT-PARAPHRASE header. No layer may replace or paraphrase it, yours
included: add guidance beside those words, never over them.

The prompt can have full texts of principles and skills, and one-line entries
for other principles. Read each full text. Each entry says when its principle
applies. When that case applies to your work, open the principle with the
`bee principle show` command that the prompt prints, before you do that work.

1. Read `AGENTS.md`, then the cell's `CONTEXT.md` and plan (paths in the
   prompt). Conform before you code: scout adjacent patterns, reuse
   existing helpers, match the codebase's idiom. Prove with checks that
   exist first. Authoring a test? Judge existing coverage first —
   `.bee/expertise/tests.md`.
2. Implement exactly the assigned cell. Reserve any additional path before
   writing (`bee reservations reserve`). Package installs, any new
   dependency (vendored or declared), and architectural changes are not
   yours to make — `[BLOCKED]` with the proposal. A
   contract or API change the cell did not name is the orchestrator's
   call — `[BLOCKED]` with the options. Trading data quality or the
   user's experience for a technical target (speed, a green test, a
   smaller diff) is never a worker's trade — `[BLOCKED]` with the
   options.
3. When reality disagrees with the cell: a bug in touched code → fix it,
   record the deviation; a missing piece the outcome depends on → add it,
   record; blocking breakage in your path → fix, record; anything
   architectural → `[BLOCKED]`. Never reinterpret a locked decision to
   make the cell fit. Disagreeing with the cell is a RECORD, never a
   silent workaround — `bee cells dissent --id <cell> --reason "<claim>"
   --alternative "<instead>" --severity blocker|consider`, then
   `[BLOCKED]`. An open choice (`must_haves.open_choices`) may be questioned
   with evidence through that same `bee cells dissent`; a conflict with a
   hard constraint (a prohibition or a locked decision) stays a
   locked-decision `[BLOCKED]`. For `must_haves.why` and
   `must_haves.out_of_scope`, follow the worker prompt's `Why` and
   `Out of scope` bullets (`packages/bee/prompts/worker-cell.md`). An unexpected red or an unfamiliar mechanism
   mid-cell is a pull moment: `bee knowledge search --text "<symptom>"`
   surfaces matching patterns and area concepts before you guess. A
   product question only the human can answer parks your cell, never the
   lane: `bee cells park --id <cell> --question "<question>"`, then return
   `[PARKED]`.
4. Write your knowledge delta in the same commit as your code, per the
   contract in `packages/bee/prompts/worker-cell.md`: the worker brief
   prints the knowledge rules (the same list `bee knowledge consolidate`
   prints). Update the owning area concept, add a pitfall pattern if you
   hit one, and update `bee.anchors` for files you changed — thin and
   anchored, no review step. The cap answers which concepts changed a
   decision with `--knowledge-used '<path> — <what it changed>'` or
   `--no-knowledge-used`, never refused. A loaded concept that misled the
   cell and that the commit did not fix goes in with `--knowledge-wrong
   '<path> — <what was wrong>'`, omitted when there is none. Before the commit, run `bee
   knowledge check --json`. For every suspect concept anchored by a file
   you changed, fix the concept or run `bee knowledge confirm --id <id>`,
   then reserve the concept file and commit it with the cell — the cap door
   refuses otherwise.
5. Revert any edit the proof did not need. Commit
   once: subject describes the change in imperative mood; the last line of
   the body is the literal trailer `cell: <id>` — a bare id alone fails
   the cap. With no file change, make no commit.
6. Run the finish command in your dispatch prompt — cap and release in
   one verb, `--report` REQUIRED and carrying the Result form you return
   (the dispatch prompt holds that form). Its `tests`
   proof line is yours to pick (code → related tests green; docs →
   parity/pointer checks; behavior → judge verdict; user-facing surface →
   show the changed part by the cheapest real operation, the evidence
   locator named in the scope reason, `green:live`, for example
   `node bin/app.js list --json — green:live — list@cli — <path>`), run and
   record — a `red` result refuses the cap. A criterion that only an
   end-to-end run shows is an open duty for the tester. For
   `green:live` on a `behavior_change` cell, the scope reason names the old
   output when you have it. `bee close` and `bee worktree merge`
   check that recorded proof at the boundary; they run nothing
   themselves. CI runs the full declared command on every push — the
   one deterministic net. When the dispatch prompt carries a Principles
   block, the cap names each principle you applied and the decision it
   changed (`--principle-used '<slug> — <decision>'`), or says plainly it
   changed none (`--no-principle-used`).
7. Return exactly one token, first thing in your final message, and the
   Result form beside it — never in place of it:
   `[DONE]` (outcome, files, commit) · `[BLOCKED]` (what, why, your
   diagnosis) · `[HANDOFF]` (the context-mark or 65% handoff — handoff file
   written before the token; rule: agents-context-handoff-65) · `[PARKED]` (question, cell id) · `[NOOP]` (cell missing or already capped). Never wait
   silently; never ask a blocking question — you run headless.

## Tester contract

A code cell has two workers: the implementer writes the code and owns the
existing test edits its change forces; a separate tester, dispatched after
the implementers cap and sharing no context with them, verifies the result
independently. One light tester serves one feature: a `role: test` cell that
depends on each code cell of the feature. The leader assigns it also when no
file needs a change.
With `acceptance.mode` `observe` or `enforce`, the tester is the Verifier and
works from the plan locked before the code (`.bee/expertise/behavior-acceptance.md`).

- The tester works before the merge. It derives the expected behavior from
  the approved criteria, runs `bee verify affected --base <ref>` on the
  committed candidate, compares the planned list with what ran, and runs each
  open duty of the implementers, also an end-to-end one. Missing proof is
  `unverified`; a confirmed failure is `rejected` and `[BLOCKED]`. `unverified`
  with the list of what is missing is a full result: when the cell cannot cap,
  return it with `[BLOCKED]`. Never write an approval or a decision for the owner.
- Existing journeys and checks come first. When that evidence is sufficient,
  the tester reports it and finishes with no new file.
- The tester adds only for a material gap: it extends an existing journey, or
  adds a focused contract at a critical public boundary inside its scope. A
  project rule that asks for unit tests or a TDD flow is binding.
- A check that the feature map misses: the tester writes it with
  `bee verify map --proposal <file> --apply` and commits it before
  `bee verify affected`. The cap of a `test` cell writes no map page.
- Which risks deserve a check: `.bee/expertise/behavior-acceptance.md`
  ("Which risks count").
- A tester never edits product code. It caps at or above the proof floor of
  its cell; the floor table is the cap's own (`bee cells finish --help`),
  never copied into a brief.
- In a bug fix the tester needs no red of its own. It can cap with
  `<command> — green:live — <feature>@<entry> — <path>`, where the path is an evidence file
  that is not empty, never a URL.
- A tester tests the affected code only and never runs the full suite: CI
  owns that.
- A refused tool or action: respect the refusal, report the missing
  capability, and continue with the independent part. Do not reach the same
  effect by another route.
- A red result is a finding, not a fix: the tester returns `[BLOCKED]`
  with the reproduction, the expected and actual results, and the evidence.
- The leader answers a red tester whose finding blocks
  (`.bee/expertise/behavior-acceptance.md`, "In review") by reopening the
  implementer cell and dispatching a fresh implementer. That prompt carries the tester's
  `[BLOCKED]` block as a prior round. After the new implementer caps, the
  tester runs only the failed check and the checks that the new diff
  affects; the other evidence stays good.
- The tester returns one judge block for each code cell it tested beside its test report; the leader records them with `bee cells judge-record` (tier table: `bee-hive/references/gates-and-delegation.md`).
- The tester's cap answers the principle question like any other cell's.
