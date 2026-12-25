---
type: bee.pattern
title: A test that replaces the process PATH races every parallel test that spawns a program by name
description: "No test may replace the process-wide PATH with one that drops the system directories: parallel tests that spawn git or sh fail with NotFound at random. The onboard absent-CLI test used a cfg(test) thread-local program override instead, until both went on 2026-12-25; a new verb also lengthens the command-surface section of the session preamble."
tags: [tests, path, skillstation, fake-cli, registry, budget]
timestamp: 2026-11-14
bee:
  id: pattern-20261114-fake-cli-test-races-the-path-emptying-test
  lifecycle: active
  areas: [rust-runtime]
  anchors: [packages/bee-rs/crates/bee/src/onboard/apply.rs, packages/bee-rs/crates/bee/src/verbs/skillstation_group.rs, packages/bee-rs/crates/bee/src/hooks/session_preamble/budget.rs]
  sources: ["skillstation-aliases cell ssa-1 (2026-11-14)"]
  polarity: pitfall
  critical: false
---

# A test that replaces the process PATH races every parallel test that spawns a program by name

Read when: a test fails with NotFound at a `git` or `sh` spawn only in the full suite, you write a test that sets `PATH`, you test a verb that shells out to `skillstation` (or any CLI) with a fake script, or you add a verb to the registry and must keep the session preamble in its budget (the test of that budget was removed on 2026-12-25).

`onboard::tests::an_absent_skillstation_cli_is_a_loud_skip_and_the_onboard_still_applies` used to set the process-wide `PATH` to an empty directory. Any test in the same binary that spawned a program by name in that window got `NotFound`: first a fake-CLI test (`sh`, or a `cat` inside the fake script), then `hooks::write_guard` tests that run `git`. The failure looks like a skipped row or a flaky guard test, not a spawn error, and each victim passes alone.

Fixed at the mutation (the override and both tests went with the unit tests on 2026-12-25): `run_skillstation` reads its program from a `cfg(test)` thread-local override (`set_skillstation_program`); production still spawns `skillstation` by name. The test points the override at a path that does not exist and clears it in a drop guard, so the reason stays "skillstation is not on PATH" and no global state changes. The override is thread-local, so it holds only while the onboard publish runs on the test's own thread.

Rule: no test replaces the process-wide `PATH` with one that drops the system directories. A test that needs a fake program first on `PATH` may prepend a directory and keep the old value (the `session_role` test does), and it still races on that mutation, so prefer injection.

Rejected: putting the fake first on `PATH` (the plan's first shape) — it needs the same global mutation and loses to the other test. Chosen: the verb's core takes the runner as a parameter; the production caller passes `run_skillstation`, the test passes a closure that runs the fake script as `/bin/sh <script>` and whose script sets its own `PATH`. Also run a freshly written script through the interpreter, not by exec: exec of a just-written file can fail with "text file busy" while other threads fork.

Separately, every registry entry counts toward the command-surface section of the session preamble. Before 2026-12-25 that section had its own character budget, and a test held it. Both are gone. Only the byte budget of the whole preamble is left: when the preamble is over it, optional sections are left out, and the command surface can be one of them.
