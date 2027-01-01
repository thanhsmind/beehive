---
type: bee.area
title: "Workflow State — session learning: evidence packets, claim checks, marks and confirmed owner words"
description: "Why bee session-learning reads finished Claude sessions outside the dev session, why a proposal is never published, why a decision row alone proves no owner words, why one file holds the marks and the proposals, and what to check when pack says nothing_new or drops turns."
tags: [workflow-state, session-learning, upkeep-due, transcripts]
timestamp: 2027-01-01
bee:
  id: workflow-state-session-learning
  lifecycle: active
  areas: [workflow-state]
  required_context: [areas/workflow-state/overview.md]
  decisions: [session-learning-pilot D1-D12 (docs/history/session-learning-pilot/CONTEXT.md)]
  sources: [docs/history/session-learning-pilot/CONTEXT.md, docs/history/session-learning-pilot/plan.md]
  authoritative_for: "workflow-state: session learning, its store, its packet, its claim rules and the delivery of confirmed owner words"
  anchors: [packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/claims.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/recall.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/store.rs]
---

# Workflow State — session learning

Read when: `bee session-learning pack` says `nothing_new` or drops turns, `save` refuses an item or a revision, or the block `Confirmed owner words (verbatim)` is missing from `bee knowledge context` or from a worker prompt.

This is a pilot. No real data has shown that it makes learning better.

`bee session-learning run` is the whole turn: it packs, calls one model and saves. `bee session-learning recall` only reads: it shows which owner words are confirmed. `bee session-learning save` checks a reply that a person or a bot wrote to a file, against the last packet.

## Why it is outside the dev session

The dev session does no extra work. A separate model turn reads the evidence, and the program checks each claim against the exact text of its source. The program publishes nothing to `docs/knowledge/` and writes nothing to the capture queue (D11), because a trace is data and the owner decides what is true.

## Why a decision row is not proof

`bee decisions log` writes `source: user` when the flag is omitted (D7). So words count as the words of the owner only when a decision row of the feature quotes them and the same text stands in a user turn of a bound leader session, at or before the row time plus ten minutes. A paraphrase in a row never confirms. A sentence with no quote marks never confirms.

## Why one file holds everything

The marks, the records digest, the proposals and the runs change in one atomic replace (D3). A mark thus never moves before the result of its turns is saved. `save` refuses a packet of an older revision. A malformed file is never overwritten: repair it or remove it by hand. The folder is git-ignored, because the file quotes private transcripts.

## When turns are missing

- A session that still runs is skipped by `pack`: the calling session, and a session with no `closed_at` whose transcript changed in the last 30 minutes. `recall` does read it.
- A leader with jobs of more than one feature gives only the turns whose activity row names the feature (D5). The activity file keeps only its newest rows, so old turns of a long session are dropped as `no_activity_row`.
- Only Claude transcripts are read.
- The filter drops a whole text block on one hit (D6). The output names the rule and never the value.

## The upkeep job is not evidence

The model turn of `run` is a job of the feature. It is left out when its task has a line that starts with the packet marker, or when its job id is in a saved run. The test is the line start, because a task brief that only names the marker in a sentence is real dev work.

## Pointers

- `packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs`
- `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` for the opt-in kind `sessions`
