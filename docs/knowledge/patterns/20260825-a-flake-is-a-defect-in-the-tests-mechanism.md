---
type: bee.pattern
title: "A flake is a defect in the test's mechanism, not noise to retry past"
description: "An intermittent red test has a cause: read it, then fix the mechanism. Covers ETXTBSY (Text file busy) when a parallel test executes a script it just wrote, and why rename does not fix it."
tags: [failure, tests, concurrency, verification]
timestamp: 2026-08-25
bee:
  id: pattern-20260825-a-flake-is-a-defect-in-the-tests-mechanism
  lifecycle: active
  areas: [rust-runtime, hook-runtime]
  sources: ["doctor-probe-honesty cell dph-1 (the product bug the flake was truthfully reporting, 2026-08-25)", "test-exec-race cell ter-1 (the mechanism fix, commit acc479c9, merged 88c0b7f)", docs/history/doctor-probe-honesty/CONTEXT.md (the reproduction and the five-row matrix), "paseo-live-count cell plc-2 (the inode correction, 2026-12-23)", "paseo-0224-support cell p24-4 (the start failure that passed as None, 2026-12-23)"]
  polarity: pitfall
  critical: true
  anchors: [packages/bee-rs/crates/bee/src/herding/run.rs, packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs]
  evidence: present
  evidence_ref: "before deciding a red test is noise, ask what it asserted and whether the product could actually produce that value — a hermetic test that fails is reporting something real until proven otherwise"
  signature_kind: unguarded
  unguarded_reason: "the binary freshness test that this pattern named was removed, and no automatic check compares the program version with its source"
---

# A flake is a defect in the test's mechanism, not noise to retry past

Read when: a test fails in some parallel runs only, a test writes a script and then executes it, or
you see `ETXTBSY`, `ExecutableFileBusy` or "Text file busy".

A full-suite run went red on one doctor test. It passed on rerun, passed alone, passed on
main. Every signal said "flake — move on".

Reading it instead found two separate real bugs.

**The product bug it was reporting.** The test asserted that a version mismatch must not pass.
It got `Some(true)`. That value could only come from an empty `ProbedBeeVersion::Failed` arm
falling through to a row announcing *"installed binary matches source (version X)"* — a claim
about a version nothing had read. The one check whose job is to notice a stale installed binary
reported freshness precisely when it had learned nothing. Re-running until green would have
buried it.

**The mechanism bug that made it intermittent.** The test helper wrote its fake binary straight
to the path it was about to execute. `cargo test` runs on many threads; while one thread holds
that path open for writing, another thread's `Command::spawn` forks, the child inherits the
write fd, and Linux refuses the exec with `ETXTBSY`. `O_CLOEXEC` does not save you — it closes
the fd at exec, which is already after the fork.

Both fixes were small. Neither was reachable without taking the red run seriously.

**The rule:** a hermetic test that fails is reporting something real until proven otherwise.
Before calling a red run noise, ask what the test asserted and whether the product could
legitimately produce the value it saw. "It passed on rerun" answers neither question.

**Fix the mechanism, never the symptom.** The remedies that make a flake quiet — a retry loop, a
sleep, a loosened assertion, `#[ignore]` — all leave the race and remove the detector. Three
consecutive green suites are supporting evidence, not proof, and an intermittent bug is never
proven gone by a run count.

**Correction (2026-12-23): `rename` does not remove `ETXTBSY`.** The first fix staged the script at
a sibling path and renamed it into place, on the argument that the executed path was never open for
writing. Linux checks the inode, not the path, and `rename` keeps the inode: with a write fd still
open, exec of the renamed file fails with os error 26. What removes the race is that this process
never opens the executed inode for writing. Let a child process create it (`seed_claude_guard` runs
`/bin/cp` on a staged script), or hand the script to `/bin/sh` as an argument. Name the program by
absolute path, so the test does not depend on `PATH`. `install_executable_script` in the doctor
tests still used `rename` when those tests were removed (2026-12-25), so it narrowed the window and did not close it.

The symptom can hide: `claude_worker_guard_missing` turns a failed spawn into empty help text, so
the busy file showed up as "does not carry the worker-guard hook".

It can also hide as a pass. `binary_older_than_source` gives `None` for a failed start and for a
version that is not older, so a test that expects `None` stays green when its script never ran.
When the expected value is also the value of a failed start, make the script leave a record of its
call and assert that record too.

**The cost of getting this wrong is asymmetric.** A retry would have cost one line and looked
responsible. It would also have deleted the only thing in the system that had noticed a real
defect in a health check — and a health check that lies is worse than no health check, because
it is trusted.
