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
  anchors: [packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/claims.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/recall.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/store.rs, packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs]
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

The marks, the hashes of the sent records, the proposals and the runs change in one atomic replace (D3). A mark thus never moves before the result of its turns is saved. `save` refuses a packet of an older revision. A malformed file is never overwritten: repair it or remove it by hand. The folder is git-ignored, because the file quotes private transcripts.

A decision row also holds sentences that the owner did not say. So a quote proves authority only when the quote itself and the confirmed words overlap: one contains the other. Rejected: a pass for each quote of a row that has one confirmed span, because it made an agent sentence a business rule.

## Why each packet moves forward

A packet that cannot take all the evidence must still shrink the rest, or each scheduled run pays for the same model call again.

- Only an owner turn holds a mark. An agent turn that does not fit is passed and is not sent again. Agent turns are taken newest first, because the last text of a session holds its result. Rejected: a mark that stops at any turn, because an agent turn that never fits then stops the session for good.
- The store holds one hash for each record that was sent (`records_sent`). A packet holds only the records that are new or changed. Rejected: one digest of all records, because it was saved also for the records that did not fit.
- Records can reserve up to half of the budget, and each side uses what the other leaves. A filtered or too large record counts as seen.
- A record or an agent turn is sent once. A claim that needs two sources from different packets cannot be made.

## Earlier claims and stale claims

A later packet holds the pending claims with role `prior`, so the model can report a conflict with an older claim. A `prior` source never starts a run and never proves a claim alone. The priors take at most a quarter of the budget, newest first, because no verb closes a pending claim and they would take the place of the agent turns.

A quote of role `owner_channel` must still stand in a user turn. A decision row, a page or an agent turn that repeats it does not keep it, because a business rule always has such a row. A claim whose only evidence is the decision row has no `owner_channel` quote, so this check does not reach it.

When the only news is that an old quote is gone, `run` saves the stale marks with `model_calls: 0`.

## When turns are missing

- A session that still runs is skipped by `pack`: the calling session, and a session with no `closed_at` whose transcript changed in the last 30 minutes. `recall` does read it.
- A leader with jobs of more than one feature gives only the turns whose activity row names the feature (D5). The activity file keeps only its newest rows, so old turns of a long session are dropped as `no_activity_row`.
- Only Claude transcripts are read.
- The filter drops a whole text block on one hit (D6). The output names the rule and never the value.
- The harness has its own password rule beside the shared one, because the shared one needs 6 characters. It fails closed: a key word with `:` or `=` and any value drops the block, also in code and in a longer name such as a token count. Only an empty value, `null`, `true`, `false` and `<placeholder>` pass. The shared rule is not changed, so it still drops a long unquoted placeholder.

## The upkeep job is not evidence

The model turn of `run` is prepared with `--feature session-learning`, not with the learned feature. A feature with an approved role plan makes `dispatch prepare` refuse a gather with no stage (`stage_required`, exit 0). A job of that feature is never evidence. A job is also left out when its task has a line that starts with the packet marker, or when its job id is in a saved run. The test is the line start, because a task brief that only names the marker in a sentence is real dev work.

## Verification upkeep reads the same way

`bee upkeep verification run` uses this reader, its filter and its dispatch door with a store of its own, so the two kinds never move each other's marks (risk-based-verification D8, D9). It keeps causes, not proposals, and a cause that waits for a code repair stops all reading, because more reading would only pile up reports of a fault that is already known. An owner question does not stop it.

- `bee upkeep due` finds unread evidence with the same reader that `run` uses, so it reads transcripts when the kind is on. Rejected: a file size check, because a transcript can grow with nothing that a packet takes, `run` writes nothing then, and the row stays due for ever.
- A check order names only a job that `checked` accepts: it started after the repair landed, not only ended after it, because an earlier start can run the old content.
- The landing time is the date of the first commit on the first-parent line of main that holds the repair. After a fast-forward that is the date of the repair commit itself, which can be earlier than the move of main (a guess about the size of that gap: small, because `bee worktree merge` is the usual door).

- The revision counts saved evidence only. A `started` or `failed` run row does not raise it, so a run that fails cannot throw away the result of a run beside it.
- A claim marked `escaped` may stand on one source only when each of its quotes is from an owner turn. The mark of the model alone is not enough.
- A new claim on a known locus adds evidence. It opens a fixed or checked cause again only when that evidence is dated after the repair landed in main; older evidence only joins it.

## Pointers

- `packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs`
- `packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs`
- `packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs` for the opt-in kind `sessions`
