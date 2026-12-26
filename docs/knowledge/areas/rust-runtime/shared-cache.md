---
type: bee.area
title: "Rust Runtime — why the shared cache holds an entry by a run and removes so little"
description: "bee storage cache. A storage_limit with waits_for_owner, a no_run refusal, a stopped build in staging/ or an entry that never goes away lead here."
timestamp: 2026-12-26
bee:
  id: rust-runtime-shared-cache
  lifecycle: active
  areas: [rust-runtime]
  required_context: [areas/rust-runtime/overview.md]
  decisions: ["storage-budget D8", "storage-budget D9", "storage-budget D13"]
  sources: ["cell sb-2"]
  authoritative_for: "rust-runtime: the users, publishing and removal of the shared storage cache"
  anchors: [packages/bee-rs/crates/bee/src/storage/cache.rs, packages/bee-rs/crates/bee/src/storage/shared.rs, packages/bee-rs/crates/bee/tests/storage_cache.rs]
---

# Shared cache

Read when: an entry stays although nobody uses it, a cache call says `no_run`, or you change who may remove an entry.

- A command that only prints a path cannot keep a lock after it ends. So the hold is a record that points to
  the lock of a managed run, and the lock is the proof of life. Rejected: a process id or an expiry time,
  which prove nothing across sandboxes. That is why a caller outside a run gets `no_run`.
- A hold whose lock bee cannot open counts as live. A worktree that someone removed with its run folders
  therefore keeps its entries held. This is the price of never removing an entry under a user.
- The removal order is decided before anything is removed. When the free entries are not enough, nothing goes.
- A build on a host that refuses removal cannot take back its own staging folder. A copy of a folder is
  measured before it starts for this reason. A build command cannot be measured in advance, so bee
  measures `staging/` while it runs.
- The build has its own process group, so that a stop also reaches a background child of the build.
  A terminal signal then reaches only bee, which stops the build itself.
- Bee removes only a folder in its cache that carries its own marker, so a shared folder that an owner names
  may hold other data.
