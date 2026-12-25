---
type: bee.area
title: Workflow State — isolated linked worktrees and the transactional merge-back
description: "The opt-in dispatch mode that removes Git index contention without changing the ownership primitive: validated linked pointers, one main coordination store, canonical containment proved before every write, a concurrency-aware refusal for a shared nested checkout that fails closed on its own detection errors and is scoped to the coordination root rather than the physical checkout, and a merge-back that verifies committed main or preserves the worker recovery identity."
timestamp: 2026-08-16
bee:
  id: workflow-state-worktree-isolation
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: [worktree-isolation D1-D4 (docs/history/worktree-isolation/CONTEXT.md; logged 58c56bb6/5de1fd36/8cc1bde1/b24a2efc), worktree-concurrency-guard D1(b)/D2/D3/D4/D5 (docs/history/worktree-concurrency-guard/CONTEXT.md; supersession 0ccc1cf3), "worktree-concurrency-guard-controlroot-port Port-D4/D5 (docs/history/worktree-concurrency-guard-controlroot-port/CONTEXT.md — coordination-root scoping of the concurrency check, relocation to packages/bee/)", pi-harness-workflow-parity revision 7 worktree-local proof artifacts (decision b8fc782d; docs/history/pi-harness-workflow-parity/plan.md)]
  sources: ["worktree-isolation cells worktree-isolation-1..4 (capped traces and reports 2..4, 2026-07-16 — linked-root resolution, contained writes, dispatch attestation, transactional merge-back)", "docs/specs/workflow-state.md#B20", "docs/specs/workflow-state.md#R32", "docs/specs/workflow-state.md#R33", "docs/specs/workflow-state.md#R34", "docs/specs/workflow-state.md#R35", "docs/specs/workflow-state.md#E15", "docs/specs/workflow-state.md#E16", "docs/specs/workflow-state.md#E17", "docs/specs/workflow-state.md#E18", "docs/specs/workflow-state.md#P1", "worktree-concurrency-guard cells wcg-1/wcg-2 (capped traces and reports, 2026-07-24 — shared-nested-checkout detection primitive and write-guard wiring)", "worktree-concurrency-guard cell wcg-fix-2 (capped trace and report, 2026-07-26 — fail-closed-on-detection-error fix, review finding #2)", "worktree-concurrency-guard-controlroot-port cell port-1 (capped trace and verification_evidence, 2026-07-26 — relocation to packages/bee/, coordination-root scoping of the concurrency check, cross-model semantic judge confirmed)", "pi-harness-workflow-parity pihp-8 (commit 1e2d23b5; semantic judge job-1789153513097 — shared Cargo target reproduced stale cross-worktree executable, worktree-local target passed)"]
  authoritative_for: "workflow-state: isolated linked-worktree dispatch, containment, and transactional merge-back"
  anchors: [packages/bee-rs/crates/bee/src/roots.rs, packages/bee-rs/crates/bee/src/hooks/adapter.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/, skills/bee-swarming/SKILL.md, skills/bee-swarming/references/swarming-reference.md, skills/bee-swarming/references/worker-details.md, packages/bee-rs/crates/bee/src/nested_checkout.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs, packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs, packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs]
  verified_at: 2026-11-26
  verified_commit: de12976ded84b08514bcfb6f432672994ee35f35
---

# Workflow State — isolated linked worktrees and the transactional merge-back

Isolation buys exactly one thing — workers stop fighting over a single Git index
— and it is careful to buy nothing else. Reservations remain the ownership
primitive, one validated main checkout remains the only coordination store, and
every step that could turn a convenience into a data-loss path (invalid linked
metadata, an escaping path, a red verification after the merge commit) fails
closed or preserves the worker's state rather than guessing.

## Behaviors & Operations

**B20 — Eligible workers may execute in isolated linked worktrees.** Trigger: an
enabled Claude multi-worker wave has at least two workers and the orchestrator
opts into isolation; shared checkout remains the default, with one explicitly
defined single-worker validation run as the sole acceptance exception. Before
dispatch, the orchestrator validates both Git pointers and captures the
control-plane attestation. A valid link keeps the physical work root and routes
all state, claims, and reservations to one main store. Missing or inconsistent
attestation makes the mode ineligible; linked-shaped invalid metadata produces
a typed refusal and never falls back to a local coordination store.

Every write-capable operation proves canonical physical containment before
logical normalization and reservation lookup. Existing targets use their
canonical location; new targets use the nearest existing ancestor. Traversal,
outside absolute paths, symlink escapes, and unresolvable targets are refused
before mutation, while owner and foreign-reservation semantics stay unchanged.

On completion, the orchestrator independently rechecks identity, symbolic ref,
common Git location, base ancestry, and that every changed path is reserved.
Only then may it begin merge-back without finalizing a commit. A conflict or
targeted red check aborts with main history unchanged. Targeted green permits
the merge commit, followed by exact full verification on committed main with
working directory, pre/post revisions, ancestry, command, and output recorded.
Unexpected post-commit red creates a non-destructive revert before any later
work and preserves worker state. Automatic cleanup requires a clean worker
checkout, green committed-main verification, and a worker revision reachable
from main; removal and branch deletion are non-force. Every other outcome
preserves recovery identity. Destructive disposal requires explicit operator
authorization plus captured status, diff, revision, reachability, and a
recovery reference or patch.

**B21 — A live write into a shared nested checkout is refused while another
session is concurrently active.** Trigger: a session attempts to write (Edit,
Write, or a Bash command) into a target that resolves inside a nested checkout
— a distinct git repository living inside the current one — while at least one
other session's heartbeat is live for this checkout. The write is denied,
hard and fail-closed, with no override, whenever the nested checkout is either
(a) a companion mount reached through a symlink that has never been verified
against a matching mount record, or (b) an ordinary nested checkout sitting
directly inside the current one's own directory tree (not reached through any
symlink) — unless that nested checkout is a registered git submodule of the
current checkout, which is never refused. A companion mount whose symlink has
been verified against a matching, unstale mount record is never refused by
this behavior regardless of concurrency — the verification itself is what
distinguishes a deliberately shared checkout from an unmanaged one. The
refusal names re-entering through a freshly created, dedicated worktree as the
fix; it is never worded as upgrading the current worktree in place, because
the current worktree cannot be converted to hold a verified mount after the
fact. When no other session is live, or the target is not inside any nested
checkout at all, nothing about this behavior changes today's write.

## Business Rules

- R32 — Worktree isolation removes Git index contention only; reservations
  remain the ownership primitive (worktree-isolation D1). Two distinct
  worktree models coexist: this concept's swarm-worker worktrees (P40) share
  ONE coordination store and one feature's single gate — an orchestrator
  performance device the swarm may opt into for an eligible multi-worker
  wave, never a new default. A second, independent-feature model (default
  since worktree-first doctrine) runs each feature in its OWN
  worktree with its own phase, gates, and store from the start
  (rule: agents-worktree-first) — an isolation device, not a performance one. The two models coexist and never
  substitute for each other; see `worktree-parallelism/overview.md` for the
  full distinction and boundary.
- R33 — All linked worktrees share exactly one validated main coordination
  store. Onboarding markers are neither consent nor proof, and invalid linked
  metadata always fails closed (worktree-isolation D2).
- R34 — Same-user workers are cooperative and fallible, not security
  principals. Git metadata is consistency evidence; authoritative attestation,
  integration, verification, and cleanup remain orchestrator-owned goal checks
  (worktree-isolation D3).
- R35 — Canonical physical containment always precedes logical path
  normalization and authorization. When safe resolution is impossible,
  worktree mode is refused rather than run unguarded (worktree-isolation D4).
- R36 — A write into a nested checkout that another concurrently-live session
  can also reach is refused unless that nested checkout is either a verified
  companion mount or a registered git submodule (worktree-concurrency-guard
  D1(b)/D2). The refusal never depends on a configurable bypass switch — it is
  a permanent safety check, not an approval gate (worktree-concurrency-guard
  D5). There is no override flag for the write. Creating a worktree beside
  such a checkout is refused only when the companion remedy is configured
  (`commands.worktree_companion_start` and `commands.worktree_companion_mount`
  both set); without it, `bee worktree new` and `bee feature start` create the
  worktree and print one warning line, and this write refusal keeps the nested
  checkout guarded (parallel-session-unblock D1).
  The scan behind that creation check skips the coordination root's own
  `.bee/tmp` scratch area, the folder itself and every clone under it, because
  a scratch clone is never a companion mount a worktree must cover
  (issue-sweep-nov17 D8). The skip compares paths built with the platform's
  separator, never a string joined with `/`; the slash-built compare missed on
  Windows, so a scratch clone there still counted (windows-runtime-tests D1).
  Only that one folder is skipped: a nested checkout under any other `.bee/`
  folder, or anywhere else in the tree, is still found
  (`bee_tmp_skip_honors_platform_separator_paths`,
  `nested_checkout_outside_bee_tmp_is_still_found_alongside_skipped_tmp` in
  `nested_checkout.rs`; both removed, and no automatic check covers this skip).
- R37 — A verification command that can run concurrently in two worktrees must
  keep mutable build artifacts inside the worktree it verifies. A shared Cargo
  target can serve an executable built from another checkout, so source review
  and test output can disagree. Pinning `CARGO_TARGET_DIR` strengthens artifact
  identity; it must not clear the runtime variables whose behavior the test
  proves (pi-harness-workflow-parity revision 7, decision b8fc782d).

## Edge Cases Settled

- Linked pointers may be absolute or relative and may use supported Windows
  path forms. Corrupt, forged, outside-namespace, missing-reverse, or backlink-
  mismatched metadata fails closed. Ordinary repositories, submodules, and
  legitimate separate-Git-directory layouts keep ordinary behavior.
- Traversal, outside-main absolute paths, symlink escapes, and separator/case
  escapes are denied across every write-capable operation. A new contained
  target is authorized only through a contained existing ancestor.
- Detached/ref/identity/common-location mismatch, non-descendant revisions,
  and out-of-reservation diffs halt integration. Conflict or pre-commit red
  aborts; post-commit red reverts. Blocked, handed-off, abandoned, mismatched,
  conflicted, or red worktree state is preserved and never auto-cleaned.
- Transaction behavior is proven in deterministic temporary Git repositories
  because the live checkout's Git metadata is read-only; no live-checkout
  commit is claimed by that acceptance evidence.
- An unrecognized symlink escaping the checkout's own tree — one that matches
  no verified companion mount and no known sibling/main checkout — is already
  denied by ordinary containment, regardless of whether any other session is
  live. The concurrency-aware refusal (B21/R36) only adds coverage for the two
  shapes containment alone does not catch: an unverified companion mount, and
  a nested checkout sitting in plain sight inside the current tree.
- A registered git submodule of the current checkout is never treated as a
  shared nested checkout, even while another session is live and even though
  it is structurally indistinguishable from an unmanaged nested checkout by
  "has its own git history" alone — the distinguishing signal is the
  submodule's own registration, not its shape.
- With no other session live, or with nothing sitting inside the checkout that
  qualifies as a nested checkout at all, every write behaves exactly as it did
  before this refusal existed — this is additive protection, not a new
  default posture.
- If the shared-checkout detection itself errors (an unreadable nested
  checkout, a broken symlink, a permission failure while resolving a path),
  the write is denied, not silently allowed — a detection failure is treated
  as evidence of risk, never as evidence of safety, since the error is most
  likely to happen during the exact race this refusal exists to stop.
- A green run from a shared build target does not prove the current worktree.
  Two worktrees with the same package identity can replace each other's Cargo
  artifacts. Use a worktree-local target for local proof, and keep all ambient
  runtime identity variables intact when those identities are the test input.
- The concurrently-live-session signal behind B21/R36 is scoped to the
  coordination root, not the physical directory being written into. Several
  worktrees may share one coordination root; a live session on a sibling
  worktree counts as "another session" for this refusal even though it never
  touches the physical checkout the write targets. The containment scan
  itself — which nested checkout exists, and where — stays scoped to the
  physical checkout regardless: only the "is anyone else live" question reads
  the coordination root, never the "what is on disk" question.

- **A test builds its path expectation from the same helper the asserted
  function uses.** Three worktree instructions are asserted together, and they
  do not all spell a path the same way: the enter path emits the CANONICAL
  location, while the merge and transition paths emit the raw root. On Linux
  those two spellings are identical, so one shared expectation passed and hid
  the difference; on Windows canonicalization rewrites the short name
  (`RUNNER~1` becomes `runneradmin`) and each assertion failed in turn, one CI
  round each. Two rules fell out. Write each expectation through the helper the
  product function itself calls, never a hand-spelled literal that happens to
  match on one platform. And when one assertion fails, trace every LATER
  assertion that shares its expected value before planning the fix — otherwise
  the same defect is paid for once per assertion.

- **A shell invoked by name is not the shell you meant.** A bare
  `Command::new("bash")` on Windows resolves to the WSL launcher in `System32`.
  The suite goes through the crate's own shell helper, which pins a real Win32
  bash on Windows and returns `/bin/sh` elsewhere.

## Pointers (implementation)

- Worktree isolation (B20/R32-R35): root resolution in
  `packages/bee-rs/crates/bee/src/roots.rs` (`resolve_roots_core` and its
  callers); hook transport in
  `packages/bee-rs/crates/bee/src/hooks/adapter.rs` and write containment in
  `packages/bee-rs/crates/bee/src/hooks/write_guard/` (`checks.rs`'s
  `check_write` plus `guards.rs`, `detectors.rs`, `paths.rs`); dispatch,
  attestation, merge-back, recovery, and disposal contracts in
  `skills/bee-swarming/SKILL.md`,
  `skills/bee-swarming/references/swarming-reference.md`, and
  `skills/bee-swarming/references/worker-details.md`. Evidence: capped cells
  cell traces worktree-isolation-{1..4} (purged from .bee/cells/), reports
  `docs/history/worktree-isolation/reports/`.
- Concurrency-aware shared-checkout refusal (B21/R36): detection primitive
  `has_any_shared_nested_checkout` (directory-scan) in
  `packages/bee-rs/crates/bee/src/nested_checkout.rs`, and
  `is_shared_nested_checkout_target` (point-check) in
  `packages/bee-rs/crates/bee/src/hooks/write_guard/hook_local.rs`, plus
  their shared companion-marker verification and submodule-registration
  exclusion helpers; wired into
  `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs`'s dispatch,
  ahead of `check_write` (`checks.rs`), and into
  `packages/bee-rs/crates/bee/src/verbs/worktree/handlers.rs`'s worktree-new
  handler. Both detection functions take the coordination root (via
  `control_root_for` in `verbs/reservations/leases.rs`) so the concurrency
  check can consult a coordination root that differs from the physical
  checkout, while the on-disk scan stays physical-root-scoped. Evidence:
  capped cells cell wcg-1 (trace purged from .bee/cells/),
  cell wcg-2 (trace purged from .bee/cells/), cell port-1 (trace purged from .bee/cells/) (relocation +
  control-root scoping), reports
  `docs/history/worktree-concurrency-guard/reports/`, and the Rust
  `hooks::write_guard` test suite (`tests.rs`, including the bidirectional
  control-root-vs-root scoping proof). That suite was removed on 2026-12-25; no automatic check covers the scoping now.
