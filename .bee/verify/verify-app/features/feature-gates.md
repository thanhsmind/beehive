# Feature start and gates

A user starts a named feature, records how the work was triaged, and then answers
bee's gates. The gates are what stop an agent from editing source before the
human has approved the shape — approving them is the human's move, and bee
records who approved, when, and under what bypass level.

## Sub-features

- `feature-start` starts a feature and resets all four gates.
- `route-set` records the triage (class, lane, flags, product-file count).
- `gate-preview` parses plan cell packets, validates required fields, records the preview hash (`gate_preview.plan_sha256`), and gates shape approval.
- `gate-merge` approves shape and execution together in one call. It previews a
  new or changed `plan.md` itself and adds the cells of the packet.
- `gate-named` approves or unapproves a single named gate.
- `gate-audit` an auto approval records its bypass level and reason.

## How to get to it (user POV)

- Run `bee state start-feature --feature <slug> --mode <mode> --json`.
- Run `bee route --set --class <c> --lane <l> --flags <f> --files <n> --json`.
- Run `bee gate --preview --json` to preview and validate cell packets from plan.md.
- Run `bee gate --merge --approved true --json` to answer the merged gate.
- Run `bee gate --name <gate> --approved true --json` for one gate.

## Driving it with control-bee

Preconditions:

- A launched sandbox, `control-bee doctor` fully `ok`.
- `bee orient --json` reports `phase: "idle"` and `feature: null`.

- **Start a feature.** Run
  `control-bee cli -- state start-feature --feature demo-note --mode standard --json`.
  The payload reports `phase: "exploring"`, `feature: "demo-note"`,
  `mode: "standard"`, every entry of `approved_gates` (`context`, `shape`,
  `execution`, `review`) `false` (`uat` is reported by `gate` and `orient`), an empty
  `workers` array, and a `next_action` naming the feature.
- **A second start is refused.** Run the same command again with
  `--feature other-thing`. The `.exit` file holds a non-zero code and the payload
  carries an `error` naming the current phase and offering `--as-lane`.
  `bee orient --json` still reports `feature: "demo-note"` — the refusal mutated nothing.
- **Record the route.** Run
  `control-bee cli -- route --set --class feature --lane small --flags "" --files 1 --json`.
  The payload reports `class: "feature"`, `lane: "small"`, `flags: []`,
  `product_files: 1`, and a `worktree` object whose `required` is `true` with the
  exact `command` to create it.
- **Read the route back.** Run `control-bee cli -- route --show --json`. It
  returns the same four values.
- **Put the context and the plan.** The merged gate needs
  `docs/history/demo-note/CONTEXT.md` (a read set, or the no-read-set marker) and
  a previewed `plan.md`. Run
  `control-bee put docs/history/demo-note/CONTEXT.md < .bee/verify/verify-app/fixtures/context-no-read-set.md`
  and
  `control-bee put docs/history/demo-note/plan.md < .bee/verify/verify-app/fixtures/demo-note-plan.md`.
- **Preview cell packets.** Run `control-bee cli -- gate --preview --json`.
  The payload parses the cell packet from `plan.md`, verifies execution fields
  (`action`, `verify`, `files`, `read_first`, `must_haves`), and writes
  `gate_preview` (`feature`, `plan_sha256`, `previewed_at`, `cells`) in
  `.bee/state.json`; `approved_cell_packet` is copied from that preview at
  shape or merged approval. `gate --name shape` strictly
  refuses if preview is absent or stale, and `cells add` validates cell packet
  hashes against this preview. No automatic check covers these refusals, the preview fields or the path
  through Pi.
- **The merged gate refuses in a fixed order.** Before the context is put it
  refuses for the missing CONTEXT. With the context but no `plan.md` it refuses
  `plan.md does not exist`.
- **A named shape approval needs a current preview.** Run
  `control-bee cli -- gate --name shape --approved true --json`. With `plan.md`
  but no preview it refuses `missing gate preview`. After a preview, an edit to
  `plan.md` makes it refuse `stale gate preview`.
- **Approve the merged gate.** Run
  `control-bee cli -- gate --merge --approved true --json`. The payload's
  `approved_gates` now has `context: true`, `shape: true` and `execution: true`,
  with `review` still `false` and `uat: false`. With no preview, or after an edit
  to `plan.md`, the same call runs the preview first: `ran` reads
  `["preview", "cells add"]` and `cells_added` reads `2`. A second call adds no
  cell and reports `cells_added: 0`.
- **An approval can refuse.** Six preconditions guard it, and a refusal approves
  no gate (`state_group/set_gate.rs`). A refused merged approval can leave its
  fresh preview and conflict review behind. The preconditions: a plan carrying unresolved
  load-bearing claims refuses; a missing or empty CONTEXT read set refuses; a
  named shape approval refuses if `gate_preview` is missing or stale with respect
  to `plan.md`, and a merged approval refuses if its own preview fails (not on
  the `tiny`, `small` and `docs` modes); an owner-first path refuses
  `GATE_OWNER_FIRST` under `--actor auto`;
  a `high-risk` lane refuses an execution or merged approval while `advisor_ref`
  is missing or stale; and a LANE target refuses while the plan-time conflict
  review is absent or was derived against a different `plan_rev`. The conflict refusal fires
  only for a lane target — `start-feature --as-lane` or
  `gate --merge --lane <f>` — and its remedy is
  `state plan-conflicts derive --lane <f>`, which the merged approval runs itself.
- **Approve one named gate.** Run
  `control-bee cli -- gate --name uat --approved true --json`. Only
  `approved_gates.uat` flips.
- **Unapprove it again.** Run
  `control-bee cli -- gate --name uat --approved false --json`. It flips back to
  `false`.
- **Proof.** Run `control-bee snapshot gates`. The snapshot's `state.json`
  carries the same `feature`, `phase` and gate values. Read `gate_records` from
  `control-bee cli -- status --json`, not from the snapshot: its entries name the
  approving `actor` and the approval time.

## Gotchas

- `--files` on `bee route --set` is a **count**, not a file list. Passing a path
  is refused with `must be a non-negative integer`.
- `--flags ""` is how you say "zero flags". Omitting `--flags` entirely is a
  different call.
- `bee gate --merge` and `bee gate --name` are mutually exclusive. Passing both
  is refused.
- An `--actor auto` approval requires **both** `--bypass-level` and `--reason`.
  bee refuses a bypassed approval that is less traceable than a stopped one.
- An owner-first path keeps the merged gate human. With a cell on
  `db/migrations/001.sql` under a high-risk route with `data-model`,
  `gate --merge --approved true --actor auto` refuses `GATE_OWNER_FIRST`
  and approves no gate; the same call with `--actor user` approves.
- The `uat` gate is never bypass-approved. A recipe that auto-approves every gate
  will not get `uat` for free.
- Starting a feature resets all four gates. A recipe that approves gates first
  and starts the feature second proves nothing.
- `bee gate` is the flow spelling of `bee state gate`, and `bee route` of
  `bee state route`. Identical behavior; either name is a valid entry point.
