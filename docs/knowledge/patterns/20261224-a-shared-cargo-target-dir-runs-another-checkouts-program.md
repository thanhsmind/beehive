---
type: bee.pattern
title: A shared CARGO_TARGET_DIR runs the test program of another checkout and passes
description: "Two checkouts of one Rust workspace with one target folder reuse each other's build: cargo test is green on stale code and cargo build leaves the other program in place"
tags: [failure, tests, cargo, worktree, false-green]
timestamp: 2026-12-26
bee:
  id: pattern-20261224-a-shared-cargo-target-dir-runs-another-checkouts-program
  lifecycle: active
  areas: [verify-pipeline, worktree-parallelism]
  decisions: ["deep-verify-stage, one build profile for each checkout (docs/history/deep-verify-stage/CONTEXT.md)"]
  sources: ["deep-verify-stage cell dvs-10: probe with two small crates, 2026-12-24"]
  polarity: pitfall
  critical: true
  anchors: [scripts/own-profile.sh, scripts/tests/own-profile-guards.sh, packages/bee-rs/crates/bee/build.rs, .bee/verify/verify-app/control-bee, scripts/codex-parity-canary.sh, packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs]
  evidence: wired
  evidence_ref: packages/bee-rs/crates/bee/build.rs refuses the plain build; scripts/tests/own-profile-guards.sh drives the refusal and the clean cases
  signature: bee refuses to build in a shared CARGO_TARGET_DIR
  signature_kind: signature
  signature_sample: bee refuses to build in a shared CARGO_TARGET_DIR
  signature_source: "packages/bee-rs/crates/bee/build.rs:73"
---

# A shared CARGO_TARGET_DIR runs the test program of another checkout and passes

Read when: a test is green although the change should break it, a built
program behaves like another branch, or you are about to run cargo in a
worktree on a machine that sets `CARGO_TARGET_DIR`.

A workspace member has the same build hash in every checkout, and cargo
judges freshness by file time. So when the sources of checkout B are older
than the build of checkout A, cargo reuses the build of A. Nothing warns.

Run each local cargo call through `scripts/own-profile.sh`, which gives the
checkout its own build profile. The build step of the `bee` crate refuses a
plain call when `CARGO_TARGET_DIR` is set and the build folder is outside the
repository and has no `wt-` part. It does not refuse a folder that is shared
through a cargo config file, because the variable is all that it reads.

A second false green has the same cure: a test filter that matches nothing
passes in cargo, so `scripts/own-profile.sh` fails a filtered run that ran
zero tests.

Rejected:

- A private `CARGO_TARGET_DIR` for each checkout: the machine policy forbids
  changing that variable.
- A clean before each run: the folder is shared, so it removes the build of a
  checkout that is running.

The cost: each checkout keeps its own build folder of about 1 GB, and nothing
deletes it.
The file `checkout-path` in the folder names its owner. The script writes it
before the build too, because a build that failed or stopped left a folder that
no one could give to a checkout.

`bee worktree caches` lists the folders, and a merge or prune that removes a
checkout names the one it leaves. Neither deletes, by decision D7 of
`docs/history/risk-based-verification/CONTEXT.md`. Where each checkout gets
its own `CARGO_TARGET_DIR`, the folder of a worker is beside the one of the
main checkout, not in it: a listing of the one folder missed most of them. So
both also read the folders beside a target that comes from the variable, and
there the owner file decides before anything is measured, because those
folders belong to other projects too. The listing takes an owner inside the
repository. A cleanup takes the exact checkout that it closes, so it also
names the folder of a checkout beside the repository, where `bee worktree new`
puts it. The listing does not show that one from a sibling folder, and shows it
as unknown when it is in the calling target.
