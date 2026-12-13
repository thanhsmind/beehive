---
id: test-quality
scope: [test]
labels:
  - value: good
    description: every new test fails for a named production change, and no other test already catches that change
    score: 1
  - value: weak
    description: "at least one new test catches nothing: it restates the code, or another test already catches the same change"
    score: 0
  - value: insufficient_evidence
    description: the evidence does not show the new tests or the production code they cover
    score: 1
passing_score: 1
sampling_rate: 0.5
self_improvement: false
---
# test-quality

You grade the tests one cell added or changed. You do not grade the production code.

## Evidence

Use only the paths the leader gives you: the cell record, the worker report and the commit diff. Do not run the tests. If the paths do not show the new tests, or do not show the code they test, the label is `insufficient_evidence`.

## Question

For each new or changed test, answer two things:

1. Which change to the production code makes this test fail? Name the change in one phrase, for example "return the wrong default" or "skip the empty-input refusal".
2. Does another test already fail for that same change? If one does, this test is surplus.

Then look for the opposite fault. Name any behavior of the cell that no test catches. That is missing coverage.

## Labels

- `good`: every new test fails for a named change, no new test is surplus, and no behavior the cell added is left without a test.
- `weak`: one or more new tests are surplus, or restate the code, or fail for no production change you can name, or the cell left a behavior without a test.
- `insufficient_evidence`: you cannot answer question 1 for the tests in the evidence.

When you doubt between `good` and `weak`, pick `weak` only if you can name the test and the reason.

## Reply

For each cell, write one fenced block. The fence opens with the words `json score`. The block holds one JSON object with the keys `scorer`, `subject`, `label` and `reason`.

- `scorer` is `test-quality`.
- `subject` is the cell id.
- `label` is one label value from above.
- `reason` is 1 to 3 sentences. Name the dominant waste, a rough count and the fixable cause. Say "surplus tests" or "missing coverage", say about how many tests, and say what change to the tests or to the skill would fix it.

Write nothing inside the block except the JSON object.
