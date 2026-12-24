---
type: bee.pattern
title: "Retired for beehive: a release tagged while required CI is red on the same sha"
description: "Retired for the beehive repo by owner decision: a release waits for no CI. The facts of release-on-red: v2.135.0 was tagged on a release commit whose required CI and Windows runs had failed on that exact sha; a local green suite and a green earlier commit say nothing about the tagged sha."
tags: [release, ci, release-gate, proof-discipline, verify]
timestamp: 2026-12-18
bee:
  id: pattern-20261218-release-tagged-while-required-ci-is-red-on-the-same-sha
  lifecycle: superseded
  areas: [verify-pipeline]
  decisions: ["D3 (verify-results: a release tags only after the required workflows are green on the exact release commit sha)"]
  sources: [docs/history/verify-results/CONTEXT.md]
  polarity: pitfall
  critical: true
  signature: "required CI is not green on \\S+ — nothing tagged"
  signature_sample: "required CI is not green on ${HEAD_SHA:0:8} — nothing tagged"
  signature_source: body
---

# Retired for beehive: a release tagged while required CI is red on the same sha

Read when: a release is about to be tagged, or one was, and the only green you can cite belongs to a different commit than the one the tag points at.

v2.135.0 was tagged on release commit `0af4ed9fe`. The required `CI` and `Windows` workflows had
both failed on that exact sha, yet the tag went out: the green anyone could point at was an
earlier commit or a local run, never the tagged sha.

## Why it is retired for this repo

The owner decided that a beehive release does not wait for CI, and that a red run becomes a bug to fix later (deep-verify-stage D8 and D10). So "a tag on a red sha" is no longer a fault of this repo. The facts above stay true. The rule below still holds for each CI claim and for a project that keeps a CI block. The signature stays, because `critical_signatures.rs` pins this pattern and older ledger rows carry the refusal text.

## The rule

- A CI claim about a release is a claim about the required workflows on the exact release sha.
  A green on a parent, a branch tip that moved, or a local suite is a different claim.
- A red, cancelled, missing, unfinished or other-sha run is never reported as passed.
- The beehive release no longer refuses on it: decision D8 of deep-verify-stage lets the tag go
  out with no CI read, and a red run files a bug instead. The merge door with
  `ci.merge_mode: enforce` still refuses.
- Rows recorded before that change carry the old refusal of the release script:
  `required CI is not green on ${HEAD_SHA:0:8} — nothing tagged`.
- Recurrence shows in the error ledger as a row whose detail names a release tag, a red required
  workflow and the sha. Count it once per event: a duplicated row is one release, not two.

Pairs with the exact-tag CI rule in the local-green pattern; this one names the failure when that
rule is skipped.
