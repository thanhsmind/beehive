---
name: bee-principle-red-before-green
description: "Apply when you fix a reported bug or a failing behavior, before you write the fix. Watch a check fail for the reported reason, then fix — and write 'green' only beside fresh output."
---

# Red Before Green

A bug fix starts with the observed failure, not the fix. Run a check that
reproduces the report and watch it fail for the reported reason — the same
wrong value, the same error — through the cheapest path that exists. A command,
request, contract or test that exists already is enough. Write a new test only when no existing path can show the
failure, or when the user or a project rule asks for TDD or a new test. Only
then write the fix, and re-run the same check for the green.

The same honesty covers the report. Write "green", "passing", or "fixed" only
beside output from a run you just made. "Tests should pass now" is a
prediction, not a result. If you have not run it, say so.

A worker's done-report is a prediction too. Read its diff and its proof line
before you repeat "green".

**Not when:** nobody reported a failure: a new feature or a new check owes no
red. Or no check can run the failure. Then the
`bee-principle-reproduce-first` repro is the red: run it before the fix, and
again after.

**Why:** a check that never failed proves nothing about the bug. It can assert
the wrong thing, exercise the wrong path, or pass vacuously.
The observed red is the evidence that this test detects this bug; the green
that follows is the evidence the fix works.

**Depth:** `.bee/expertise/tests.md` § Red before green.
