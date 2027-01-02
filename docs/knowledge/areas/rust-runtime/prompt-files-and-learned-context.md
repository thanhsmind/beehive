---
type: bee.area
title: "Compiled runtime: prompt files, and the learned-context block that closes the learn-to-use loop"
description: "Why every machine-assembled prompt body lives in a file rather than in code, what the split between template wording and computing logic buys, how a dispatched worker is handed the project's own learned context instead of re-deriving it, and why every source in that resolution chain fails silently."
tags: [rust-runtime, prompts, dispatch, knowledge]
timestamp: 2026-08-03
bee:
  id: rust-runtime-prompt-files-and-learned-context
  lifecycle: active
  areas: [rust-runtime]
  required_context: [areas/rust-runtime/overview.md]
  decisions: [prompt-files, "knowledge-useful-rules CONTEXT.md D2, D6 (learned-context line shows Read-when line; worker brief renders consolidate rule list)"]
  sources: [packages/bee/prompts, packages/bee-rs/crates/bee/src/devtools/prompts.rs, docs/history/knowledge-useful-rules/CONTEXT.md]
  authoritative_for: "rust-runtime: prompt file rendering and the worker learned-context block"
  anchors: [packages/bee/prompts/worker-cell.md, packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs, packages/bee-rs/crates/bee/src/verbs/drivers/owner_request.rs, packages/bee-rs/crates/bee/src/devtools/prompts.rs, packages/bee-rs/crates/bee/src/herding/mailbox.rs, packages/bee-rs/crates/bee/src/herding.rs, packages/bee-rs/crates/bee/src/verbs/cells/finish_support.rs]
  verified_at: 2026-11-10
  verified_commit: 2f0495d24e30048da79fa3d5dcc287605cf6869c
---

# Compiled runtime — prompt files and learned context

Read when: editing prompt template wording or inspecting how learned context is injected into agent briefings.

Two coupled changes to the dispatch layer, both aimed at the same thing: a
prompt is content, and content that lives inside code can only be changed by
someone willing to touch code.

## Purpose

Let a prompt's WORDING be edited without touching logic, and let a dispatched
worker start from what the project already learned rather than rediscovering it.
The second half is what closes the loop the capture layer opens: capture writes
the project's memory, and dispatch is where it gets read back in. Before this,
the memory was written and never spent.

## Entry Points & Triggers

- Any dispatch that assembles a prompt body — worker, gather, reviewer, advisor.
- `bee dev render-prompt` renders one by name, for inspection or diffing.
- Onboarding vendors `prompts/` beside the engine (`.bee/bin/prompts/`), version
  managed exactly like the binary, so a host always runs the prompts that match
  its vendored engine.

## Data Dictionary

| Term | Meaning |
|---|---|
| prompt file | `packages/bee/prompts/<name>.md` — the body of one machine-assembled prompt |
| placeholder | `{{name}}` — substituted by the renderer |
| conditional block | `{{#if name}}…{{/if}}` — included or omitted by the renderer |
| learned-context block | The worker-prompt section listing paths the worker should read before implementing |

## Behaviors & Operations

**Wording lives in the template; the decision about what appears lives in code.**
The renderer is minimal and dependency-free: substitute placeholders, include or
omit `{{#if}}` blocks. It computes nothing. What each actor observes: an editor
changing a sentence touches one `.md` file; a developer changing WHICH block
appears touches the dispatch code that fills it. Failure behavior: the move was
pinned byte-identical against existing dispatch output before and after, because
a prompt refactor that quietly changes what a worker is told is indistinguishable
from a behavior change until a worker acts on it.

**`execute_contract` is a resolved path, not fixed text.** An installed project has no `skills/` folder, so dispatch looks in the tree where the worker works and in the skill folder of the runtime; when no tree has the file, the prompt says how to load the skill and to go on without it.

**`review_guide` is resolved the same way, for the review guide.** The bee source checkout gets `expertise/review.md` only when its `packages/bee/AGENTS.block.md` marker is there, so a host project's own `expertise/review.md` is never taken. An installed project gets `.bee/expertise/review.md`, and the default reviewer reading list uses the same answer.

**The worker prompt shows the words of the owner apart from the reading of the
Leader** (risk-owned-verification D1, D2). Workers saw only the cell, so a
Leader's paraphrase passed as the request. The block quotes the stored request,
marks each part left out and each part that looks like a secret, and says when
none is stored; no collection of sessions is turned on for it. The same change
took the advisor line and repeated text out of the prompt: the line invited a
worker to open an agent it has no right to open, and it stood unused in every
brief measured.

**The worker prompt carries a machine-assembled learned-context block.** It
lists PATHS and one-line titles, never file contents — the reading budget belongs
to the worker, and handing it prose it did not ask for spends that budget for it.
Resolution is first-hit-wins:

1. A bundle repo with a `bee.work-item` concept matching the cell's feature →
   the `knowledge context --work <feature> --lane <lane>` manifest; render its
   selected paths and titles.
2. A bundle repo with no matching work-item concept → the bundle index's
   critical-patterns pointer, plus the area concepts whose `areas` overlap the
   feature's touched areas when that mapping is cheaply available; otherwise just
   the index pointer.
3. No bundle → `docs/history/learnings/critical-patterns.md` when it is on disk.
4. Nothing found → the block is omitted entirely, and the prompt is
   byte-identical to one assembled without this feature.

**The worker is not sent to the whole plan** (verify-gap-repair D6). A worker
re-read it through all its calls. The brief asks for a section only when the cell
names it, and the learned-context line leaves `plan.md` out of a history anchor.
The filter sits in dispatch, so `bee knowledge context` still lists the plan.

**Every failure in that chain is silent, deliberately.** The block is an
ENRICHMENT, not a gate. A worker that cannot be told what the project learned
must still be dispatchable; turning a missing manifest into a refusal would make
the memory layer a single point of failure for execution, which is a far worse
trade than a worker occasionally re-deriving something.

**The upstream section hands over what a dependency left open.** Its lines are a record of what the source cell saw at its commit, so an item is only counted when its text hands it to the leader or to a different cell (the receiver after for, to, by or cell, or before a verb of ownership), and a mere mention keeps it shown. A word list of hard facts (red, blocked, unsafe and the like) only reveals: such an item is never counted away or cut, in `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs`. A stored `[]` means "none" and an absent key means "no answer", which is never read as passed. A skipped item that says only that an advisor consult was not run (the exact words `advisor consult` or `advisor-consult` before ` — `, with no hard fact and no receiver) prints no line and takes no place in the limit, and the head line of its source ends with `no advisor consult`. The rule is this narrow because such a line cut a real fact out of the limit, while one more word before the separator can name a check that was not done.

**The native finish asks for one report.** `worker-cell.md` asks for no commit
and no file list, because `cells finish` takes them from the commits with the
cell trailer.

## Actors & Access

| Actor | May |
|---|---|
| The orchestrator | Assemble and dispatch; it owns which sources are consulted |
| A dispatched worker | Read the block; it never writes one |
| A host project | Receive vendored prompts through onboarding; never hand-edit `.bee/bin/prompts/` (it is version-managed and re-synced) |

## Business Rules

- R1 — Every machine-assembled prompt body lives in `packages/bee/prompts/*.md`.
  No prompt string is embedded in dispatch or judge code.
- R2 — The renderer substitutes and includes/omits. It never computes.
- R3 — Rendering is byte-identical to the pre-move output for every existing
  case.
- R4 — The learned-context block carries paths and one line per concept, never contents. The line is the
  concept's own `Read when:` line when its body opens with one, else its title (knowledge-useful-rules D2).
- R4b — The worker prompt also carries the knowledge-writing rules, rendered from the one list
  `bee knowledge consolidate` prints, so the brief and the writer cell cannot disagree (knowledge-useful-rules D6).
- R5 — The block is capped at 8 pointer lines; the header line is not counted
  (the same convention as the Prior-rounds event-line cap).
- R6 — Every source in the resolution chain fails silently; the block is omitted
  rather than the dispatch refused.
- R7 — The cell's own `read_first` stays authoritative and is never duplicated
  into the block.

## Edge Cases Settled

- **A cell whose `read_first` already names a learned path** keeps it there. The
  block does not deduplicate against `read_first`, and does not need to: one is
  the cell's own contract, the other is ambient context.
- **A host running a stale vendored prompt copy** is the same class of drift as a
  stale vendored tool, and onboarding alone does NOT heal it. The regeneration
  chain re-vendors prompts, libraries, helpers and hooks; it never re-vendors the
  tool's own executable, which is ignored by version control and protected from
  removal on purpose. The skew check compares both the source prompt and the
  vendored prompt against the copy compiled into the running executable, so
  editing a prompt without rebuilding and reinstalling that executable puts every
  dispatch preparation in the checkout into skew, where it returns nothing and has
  nothing behind it to fall back to. A feature worktree cannot repair it either:
  its copy of the tool is a link back to the main checkout, and the write guard
  refuses a write that travels through a link. A prompt edit and a rebuilt,
  reinstalled executable are therefore one unit of work, never two.

## Onboard vendors the binary with its prompts (bee-report-fixes D3, 2026-11-04)

The prompt-skew guard refuses a dispatch when `.bee/bin/prompts/` does not
match the templates compiled into `.bee/bin/bee`. Onboarding used to copy
new prompts and leave an old binary, so every dispatch in an upgraded
host refused. `bee onboard` now plans a `copy_binary` item for
`.bee/bin/bee` (or `bee.exe`) when the host binary's bytes differ from
the running binary and hooks expect one. Apply copies it through a temp
file and a rename, with the executable bit set. It skips the item when
the running binary is the target file, and when the target is a symlink
into another checkout.

## The vendored tree was pinned file for file (vendored-prompt-parity-guard D1, 2026-11-19)

In the bee repo, the removed test `vendored_prompts_match_source_file_for_file` in
`packages/bee-rs/crates/bee/src/devtools/prompts.rs` read the
`packages/bee/prompts/` directory and failed when any `.md` there had no twin
in `.bee/bin/prompts/` with equal text (CRLF folded to LF), or when the
vendored tree held a file the source lacked. The file set came from the
directory, so no name list existed for a worker to narrow. It replaced the
reliance on per-feature checks that loop over hand lists, one of which a
worker narrowed so a stale vendored prompt passed; `peer-boot.md` had no
vendored check before it.

That test was removed on 2026-12-25 (remove-old-tests D1). No automatic check pins
the vendored tree now, so compare the two folders after a prompt change.

## Open Gaps

- Rule 2's "area concepts whose `areas` overlap the feature's touched areas when
  that mapping is cheaply available" is deliberately soft. What counts as cheap
  has never been pinned to a measurement.

## Pointers

- The templates: `packages/bee/prompts/`.
- The renderer and its verb: `packages/bee-rs/crates/bee/src/devtools/prompts.rs`.
- The manifest the first source reads: `bee knowledge context --help`.

## Sources and provenance

- `packages/bee/prompts/` — the templates themselves.
- `packages/bee-rs/crates/bee/src/devtools/prompts.rs` — the renderer and
  `bee dev render-prompt`.
- Decision: prompt-files (owner-approved direction, 2026-07-31) — prompt bodies
  move to files behind a minimal renderer, and the worker prompt gains a
  machine-assembled learned-context block.
