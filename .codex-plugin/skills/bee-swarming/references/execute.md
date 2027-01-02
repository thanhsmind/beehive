# Execute — the worker contract

Read this when you are the worker for one assigned cell id. The orchestrator side lives in `SKILL.md`.

Your dispatch prompt is the assignment: one cell, claimed for you, its
listed files reserved under your nickname. Everything else comes from CLI
outputs — when a verb refuses, its message names the fix.

The claim door and `dispatch prepare --kind cell` can refuse the cell before
you run it. Each refusal changes nothing and names its remedy:
`CONTRACT_RETIRED` or `CONTRACT_UNSETTLED` when a decision that the cell cites
left the active set or carries a `waiting`/`due` trigger, and
`CONTRACT_UNCITED` when a test-writing cell cites no `contract:<name>`
decision. A `cell.decisions` entry that resolves to no store decision (a local
`D1`) is not refused (`docs/knowledge/areas/workflow-state/dispatch.md`).

The user's original request is in the prompt VERBATIM. No layer may replace or
paraphrase it, yours included: add guidance beside those words, never over them.

Read each full text of a principle or skill in the prompt, and open a listed
principle that applies to your work with `bee principle show` before you do
that work.

1. Conform before you code: scout adjacent patterns, reuse existing helpers,
   match the codebase's idiom. Prove with checks that exist first. Authoring a
   test? Judge existing coverage first — `.bee/expertise/tests.md`.
2. Reserve any additional path before writing (`bee reservations reserve`). A
   new dependency, vendored or declared, is a package install. A contract or
   API change the cell did not name is the orchestrator's call — `[BLOCKED]`
   with the options. Trading data quality or the user's experience for a
   technical target (speed, a green test, a smaller diff) is never a worker's
   trade — `[BLOCKED]` with the options.
3. When reality disagrees with the cell: a bug in touched code → fix it, record
   the deviation; a missing piece the outcome depends on → add it only inside
   the files of the cell, and record (a different file is a question, not an
   edit); blocking breakage in your path → fix, record. Disagreeing with the
   cell is a RECORD, never a silent workaround — `bee cells dissent --id <cell>
   --reason "<claim>" --alternative "<instead>" --severity blocker|consider`,
   then `[BLOCKED]`. An unexpected red or an unfamiliar mechanism mid-cell is a
   pull moment: `bee knowledge search --text "<symptom>"` surfaces matching
   patterns and area concepts before you guess. A product question only the
   human can answer parks your cell, never the lane:
   `bee cells park --id <cell> --question "<question>"`, then return `[PARKED]`.
4. Answer at the cap which concepts changed a decision: `--knowledge-used
   '<path> — <what it changed>'` or `--no-knowledge-used`, never refused.
   `--knowledge-wrong '<path> — <what was wrong>'` names a loaded concept that
   misled the cell and that the commit did not fix; omit it when there is none.
   Before the commit, run `bee knowledge check --json`. For every suspect
   concept anchored by a file you changed, fix the concept or run
   `bee knowledge confirm --id <id>`, then reserve the concept file and commit
   it with the cell — the cap door refuses otherwise.
5. Revert any edit the proof did not need, then commit.
6. Run the finish command in your dispatch prompt — cap and release in one verb,
   `--report` REQUIRED, with the Result form as its JSON. Its `tests` proof
   line is yours to pick (code → related tests green; docs → parity/pointer
   checks; behavior → judge verdict;
   user-facing surface → show the changed part by the cheapest real operation,
   the evidence locator named in the scope reason, `green:live`, for example
   `node bin/app.js list --json — green:live — list@cli — <path>`), run and
   record — a `red` result refuses the cap. For `green:live` on a
   `behavior_change` cell, the scope reason names the old output when you have
   it. `bee close` and `bee worktree merge` check that recorded proof at the
   boundary; they run nothing themselves. CI runs the full declared command on
   every push — the one deterministic net.
7. Put the status token first in your final message. Before `[HANDOFF]`, write
   the handoff file (rule: agents-context-handoff-65). Never wait silently;
   never ask a blocking question — you run headless.

## Tester contract

A code cell has an implementer, who writes the code and owns the existing
test edits its change forces. The risk of the final change, not the lane label,
owes a separate tester (rule: agents-never-zero-execution-workers). Auditor is
the name of the responsibility on that seat. The tester is dispatched after the
implementers cap and shares no context with them: one `role: test` cell that
depends on each code cell of the feature, assigned also when no file needs a
change. When the risk is high, the Leader can split the check into two cells,
`test` and `review`. A `test` cell that changed a file which is not
documentation needs a dependent `test` or `review` cell, which changed no such
file, to read that change before acceptance.

The steps and limits of the tester are the `Tester` block of the worker prompt
(`packages/bee/prompts/worker-cell.md`). What that block does not say:

- When an `unverified` result cannot cap, return it with `[BLOCKED]`.
- Which risks deserve a check: `.bee/expertise/behavior-acceptance.md`
  ("Which risks count").
- A tester caps at or above the proof floor of its cell; the floor table is the
  cap's own (`bee cells finish --help`), never copied into a brief.
- In a bug fix the tester needs no red of its own. It can cap with
  `<command> — green:live — <feature>@<entry> — <path>`, where the path is an
  evidence file that is not empty, never a URL.
- A tester tests the affected code only and never runs the full suite: CI
  owns that.
- After a refused tool or action, continue with the independent part.
- The leader answers a red tester whose finding blocks
  (`.bee/expertise/behavior-acceptance.md`, "In review") by reopening the
  implementer cell and dispatching a fresh implementer. That prompt carries the
  tester's `[BLOCKED]` block as a prior round. After the new implementer caps,
  the tester runs only the failed check and the checks that the new diff
  affects; the other evidence stays good.
- The leader records the tester's judge blocks with `bee cells judge-record`
  (tier table: `bee-hive/references/gates-and-delegation.md`).

## The acceptance pass

One pass binds a product cell to its check cell (`bee cells acceptance --id
<cell>`). The Leader relays: the finding of the tester to the implementer, and
the repair with the answer of the implementer (`judge-record --reply`) back to
the tester. No direct channel opens between them.

- A round counts only when the tester judges a repair that changed the files of
  the cell. An objection with no new repair and no new evidence makes the pass
  disputed at once, and so does the third round.
- The Leader also stops the exchange early when it is stuck or leaves the scope,
  a session is lost for good, or the budget is spent. Silence never accepts.
- On a dispute the Leader owes one decision, with both sides in the packet:
  `bee cells acceptance --id <cell> --open --reason "<why>" --ruling uphold|overrule`.
  A ruling does not accept the cell; the new pass needs a PASS, and after
  `uphold` that PASS needs a repair of the files of the cell. The ruling does
  not reach the next brief by itself, so put it in the reopen reason.
- `NEEDS_REVISION` reopens a capped cell.
- `bee close` and `bee worktree merge` compare content, not commit ids. An
  uncapped cell with an open or disputed pass blocks them too.
- In a granted worktree, a file that no capped cell names and that changed after the
  PASS makes the pass outdated, also by a merge of main. A new PASS at the new
  HEAD settles it and counts no round when the files of the cell did not change.
