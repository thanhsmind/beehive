---
name: bee-principle-red-before-green
description: "Apply when you fix a reported bug or a failing behavior, before you write the fix. Watch a check fail for the reported reason, then fix — and write 'green' only beside fresh output."
---

# Red Before Green

Run a check that reproduces the report and watch it fail for the reported
reason — the same wrong value, the same error — through the cheapest path that
exists. A command, request, contract or test that exists already is enough.
A test that protects a behavior worth keeping is allowed, most of all a unit
test of pure logic in memory. No change must add one. Add no quota, stress test,
restored old test or new test layer unless the user or a project rule asks. After
the red, write the fix, and re-run the same check for the green.

Write "green", "passing", or "fixed" only beside output from a run you just
made. If you have not run it, say so.

Before you repeat a worker's "green", read its diff and its proof line.

**Not when:** nobody reported a failure: a new feature or a new check owes no
red. Or no check can run the failure. Then the
`bee-principle-reproduce-first` repro is the red: run it before the fix, and
again after.

**Why:** a check that never failed proves nothing about the bug.
The observed red is the evidence that this test detects this bug; the green
that follows is the evidence the fix works.

**Depth:** `.bee/expertise/tests.md` § Red before green.
