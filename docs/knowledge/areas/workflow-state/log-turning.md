---
type: bee.area
title: "Workflow State — which logs of bee turn, and why every reader goes through one function"
description: "The logs in .bee/logs turn at a size limit. A dispatch id that is not found, a missing timings row or a .turn.lock file in .bee/logs all lead here."
timestamp: 2026-12-26
bee:
  id: workflow-state-log-turning
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: ["storage-budget D1", "storage-budget D10"]
  sources: ["cell sb-3", "cell sb-2"]
  authoritative_for: "workflow-state: the turning of the logs of bee and the reading of their old copies"
  anchors: [packages/bee-rs/crates/bee/src/storage/logs.rs, packages/bee-rs/crates/bee/src/fsutil.rs, packages/bee-rs/crates/bee/tests/storage_logs.rs]
---

# Log turning

Read when: you add a log in `.bee/logs`, you add a reader of one, or a proof row that was there is not found.

- The list of logs that turn is closed. A new log does not turn until its name is in the list and each
  reader of it reads through `fsutil::read_log`. A reader that opens the file itself loses the old copies.
- `scribing-runs.jsonl` is in `.bee/logs` but it is a record: an old stamp settles a debt. It does not turn.
- `hook-activity.log` has its own smaller cap.
- The turn has its own lock file and does not use the store lock of `lock.rs`. The store lock writes a row to
  `contention.jsonl` on each acquisition, so a turn under it would call itself.
- A writer takes the lock only when the log is full, then measures the size again. Without the second
  measurement two processes turn twice and the older copy is lost early.
- A writer that does not get the lock appends and does not turn. A line is worth more than the limit, so a
  log can pass the limit for a short time.
- A reader takes the lock too, because a turn moves three names one after the other. A reader never makes
  the lock file, so a read-only verb writes nothing.
- A turn that drops a copy is a removal, so it asks the same answer as a reclaim of test data. Rejected:
  a turn that drops silently because the log is "only a log". Without permission the log grows past the
  limit on purpose.
- A row is gone after two more turns, where the host permits the drop. A proof that must live longer belongs in a record, not in a log.
