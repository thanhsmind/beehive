---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: session learning pilot

## Summary

A harness reads the finished Claude sessions of one feature, asks one separate model turn for claims, and checks each claim against its source. The owner gets one file with proposals. The next task of the feature gets the confirmed words of the owner. Nothing runs by itself and nothing is published.

Mode: `standard`. The owner approved the scope in PRD v3.8 revision 1.4.
Playbook: skills/bee-planning/playbooks/feature/feature.md.
Hats: four questions, one round, on the sketch and before this plan. The synthesis is in CONTEXT.md.
architect skipped: the shapes copy two patterns of this repo, the opt-in `deep` kind and the usage reader.
tutorial skipped: no other code calls the verbs.

## Requirements (from CONTEXT.md)

- D1. Cells: slp-1, slp-2
- D2. Cells: slp-1, slp-2
- D3. Cells: slp-1, slp-2
- D4. Cells: slp-1, slp-2
- D5. Cells: slp-1, slp-2
- D6. Cells: slp-1, slp-2
- D7. Cells: slp-1, slp-2
- D8. Cells: slp-1, slp-2
- D9. Cells: slp-1, slp-2
- D10. Cells: slp-1, slp-2
- D11. Cells: slp-1, slp-2
- D12. Cells: slp-1, slp-2

## Load-bearing claims

A `read` row quotes the line at its anchor.

| # | Claim | Label | Anchor | Verbatim evidence |
|---|-------|-------|--------|-------------------|
| 1 | An opt-in upkeep kind stays outside the plain list. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:40 | const ALL_KINDS: [Kind; 5] = [Kind::Knowledge, Kind::FixAt, Kind::Curator, Kind::Eval, Kind::Ci]; |
| 2 | The mark of an upkeep kind is its newest audit row. | read | packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs:106 | let row = audit::rows(root, Some(kind.audit_kind()), None).pop()?; |
| 3 | Worker jobs join to a leader by leader_session. | read | packages/bee-rs/crates/bee/src/verbs/report_usage.rs:313 | if meta.get("leader_session").and_then(Value::as_str) != Some(leader_id.as_str()) { |
| 4 | Context drops a superseded page after slp-1. | read | packages/bee-rs/crates/bee/src/verbs/knowledge/context.rs:242 | concepts.into_iter().filter(\|c\| !is_retired(&c.data) && (include_expired \|\| !is_expired(&c.data, &today))).collect(); |
| 5 | Search drops a superseded page after slp-1. | read | packages/bee-rs/crates/bee/src/verbs/knowledge/search.rs:219 | if is_retired(&concept.data) \|\| (expired && !include_expired) { |
| 6 | A decision row says user when the flag is omitted. | read | packages/bee-rs/crates/bee/src/verbs/decisions/verbs_read.rs:239 | .unwrap_or_else(\|\| "user".to_string()); |

## Discovery

- 52 session records carry one shared default feature, so the job record binds the evidence.
- No transcript of this project holds a popup case. The real trial uses another feature and proves no learning.
- The owner removed unit tests, so the proof is a run of the real program.

## Approach

One store file for each feature holds marks, proposals and runs, so one replace saves all. Rejected: a second store for marks, because two writes need an order. Rejected: the capture queue, because it can block a dev session. Rejected: trust in the `source` field, because the program fills it in.

## Role assignments

```json
{
 "schema_version": "1.0",
 "runtime": "claude",
 "roster_sha256": "d4e696dbde7989d6388dacce3fd7057cb3a6935b46024b79698596a46f6f41d3",
 "stages": [
  {
   "stage": "implementation",
   "classification": "required",
   "role": "code",
   "reason": "slp-1 writes the Rust code and its documents."
  },
  {
   "stage": "no-read",
   "classification": "not-applicable",
   "role": "read",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "independent-test",
   "classification": "required",
   "role": "test",
   "reason": "slp-2 is the one tester of the feature."
  },
  {
   "stage": "no-docs",
   "classification": "not-applicable",
   "role": "docs",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-deploy",
   "classification": "not-applicable",
   "role": "deploy",
   "reason": "The owner did not approve a release for this job."
  },
  {
   "stage": "no-plan",
   "classification": "not-applicable",
   "role": "plan",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-extraction",
   "classification": "not-applicable",
   "role": "extraction",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "read-only-gather",
   "classification": "required",
   "role": "generation",
   "reason": "The one model turn of `bee session-learning run` in the real trial."
  },
  {
   "stage": "risk-question",
   "classification": "required",
   "role": "review",
   "reason": "The risk question of the hat wave went to this role, because the owner asked for no more Fable."
  },
  {
   "stage": "no-advisor",
   "classification": "not-applicable",
   "role": "advisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-supervisor",
   "classification": "not-applicable",
   "role": "supervisor",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-1",
   "classification": "not-applicable",
   "role": "lane-1",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-2",
   "classification": "not-applicable",
   "role": "lane-2",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-lane-3",
   "classification": "not-applicable",
   "role": "lane-3",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "hat-facts-gaps",
   "classification": "required",
   "role": "hat-facts-gaps",
   "reason": "Three seats for a standard feature with an important trade-off."
  },
  {
   "stage": "no-hat-risks",
   "classification": "not-applicable",
   "role": "hat-risks",
   "reason": "The owner asked for no more Fable, or the owner settled the value."
  },
  {
   "stage": "no-hat-value",
   "classification": "not-applicable",
   "role": "hat-value",
   "reason": "The owner asked for no more Fable, or the owner settled the value."
  },
  {
   "stage": "hat-alternatives",
   "classification": "required",
   "role": "hat-alternatives",
   "reason": "Three seats for a standard feature with an important trade-off."
  },
  {
   "stage": "hat-user-impact",
   "classification": "required",
   "role": "hat-user-impact",
   "reason": "Three seats for a standard feature with an important trade-off."
  },
  {
   "stage": "no-design",
   "classification": "not-applicable",
   "role": "design",
   "reason": "No job of this feature needs this role."
  },
  {
   "stage": "no-writer",
   "classification": "not-applicable",
   "role": "writer",
   "reason": "No job of this feature needs this role."
  }
 ]
}
```

## Risk map

| Risk | Where | Answer |
|---|---|---|
| A claim of an agent looks like the owner's word | recall, claims | D7 needs the quote and the user turn |
| Private text reaches the model | filter | The whole block is checked and dropped |
| A range is skipped | marks | The mark ends at the last complete line and moves with the result |
| The pilot changes normal work | delivery | Off by default; slp-2 compares bytes |

## Shape

slp-1, then slp-3, then slp-2. slp-3 repairs what the leader found in the review of slp-1 and in six real packets. slp-4 repairs the faults that slp-2 and the real run found, and slp-5 checks them. slp-6 closes the last gap that slp-5 found, and slp-7 checks it. One worker owns the code, because store, marks, packet and checks share one data shape. Then the leader runs one real trial with `run`.

## Cells — current slice (preview)

```json
[
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-1",
  "title": "Build the session learning harness for Claude sessions",
  "role": "code",
  "deps": [],
  "decisions": [
   "D1",
   "D2",
   "D3",
   "D4",
   "D5",
   "D6",
   "D7",
   "D8",
   "D9",
   "D10",
   "D11",
   "D12"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/**",
   "packages/bee-rs/crates/bee/src/verbs/mod.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/verbs/config.rs",
   "packages/bee-rs/crates/bee/src/verbs/knowledge/**",
   "packages/bee-rs/crates/bee/src/verbs/drivers/**",
   "packages/bee-rs/crates/bee/src/verbs/report_usage.rs",
   "packages/bee-rs/crates/bee/src/hooks/session_close/**",
   "packages/bee-rs/crates/bee/src/herding/status_digest.rs",
   "packages/bee-rs/crates/bee/src/router.rs",
   "packages/bee-rs/crates/bee/src/registry.rs",
   "packages/bee-rs/crates/bee/src/audit.rs",
   "packages/bee-rs/crates/bee/src/generated/registry_payload.json",
   "packages/bee/prompts/worker-cell.md",
   "docs/config-reference.md",
   "docs/knowledge/**",
   ".bee/onboarding.json",
   ".bee/bin/prompts/**",
   ".agents/skills/**",
   ".claude/skills/**",
   ".claude-plugin/**",
   ".codex-plugin/**",
   ".pi/**",
   "docs/history/codex-harness-hardening/release-manifest.json"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/deep_verify.rs",
   "packages/bee-rs/crates/bee/src/verbs/upkeep_group.rs",
   "packages/bee-rs/crates/bee/src/herding/status_digest.rs",
   "packages/bee-rs/crates/bee/src/verbs/report_usage.rs"
  ],
  "action": "Build the pilot of CONTEXT.md D1 to D12 in Rust. Read CONTEXT.md in full first; it is the contract. Keep it small and split the new code over files of one concern in packages/bee-rs/crates/bee/src/verbs/session_learning/ (mod.rs verbs and flags, store.rs file and marks, sources.rs binding and packet, filter.rs, claims.rs checks, recall.rs, cost.rs). Reuse, do not copy: lock.rs, fsutil write_json_atomic, active_decisions, has_secret, has_injection, read_session_record, aggregate_usage, herding status_digest (the pattern for dispatch prepare plus stdin), verbs/deep_verify.rs (the pattern for an opt-in upkeep kind).\n\n(1) Store. `.bee/logs/session-learning/<feature>.json` of the MAIN checkout (control root, also from a worktree): schema bee-session-learning/1, revision (u64), marks, records_digest, proposals, runs. The feature slug must match ^[a-z0-9][a-z0-9-]*$. Hold lock `session-learning` during save. A packet carries base_revision; save refuses when the file has another revision. A malformed file is refused by name and never overwritten.\n\n(2) Binding (D5). Jobs: `.bee/mailbox/*/job.json` with feature == F. Exclude upkeep jobs: each job whose task text has the marker `bee-session-learning/1 packet`, and each job id in runs[]. Leaders: the leader_session of those jobs, plus each session record with lane == F. Single-feature leader: all its jobs (upkeep jobs excluded) have feature F. Else take only turns whose covering row in `.bee/sessions/<id>.activity.jsonl` (the newest row at or before the turn time) names F. Skip a session that is not finished: the calling session, and each one with no closed_at whose transcript changed in the last 30 minutes. Count what was skipped and dropped, with the reason, in the packet and the output. Only Claude transcripts; name another runtime as skipped. Order by event time. Join a worker to its leader by leader_session and never read one canonical path twice.\n\n(3) Incremental read (D4). Read bytes up to the last newline. An unparseable complete line is counted, not silent. On a mark mismatch read from 0 and say `rewritten` for that session. An old proposal whose quote is in no bound source any more gets status stale.\n\n(4) Packet (D6). Sources with id, role, origin, at, session or job, text. Leader user turns: role owner_channel, origin typed or relayed (promptSource sdk or another non-typed marker is relayed; never claim typed without a marker that proves it). Drop meta turns, sidechain turns, tool results, task notifications, hook text and turns that are only a system-reminder; strip system-reminder blocks out of a turn. Leader text turns: role agent. Worker: only the last text turn, role agent. Active decision rows of F: role record. Capped cells of F (live and archived): role cell, with commit and delivered yes, no or unknown from git (ancestor of main; a missing or malformed sha is unknown). Delivered commits: role code, subject plus `git show` patch, cut at a limit. A commit that is not delivered is role proposal. Knowledge pages of docs/knowledge whose bytes name F and that are not superseded, at most 4: role page, path and sha256. Stable ids: T-<session8>-<event uuid8>, D-<id8>, C-<cell id>, G-<sha10>, P-<path>. Filter each whole decoded text: has_secret, a quoted-key secret (\"password\": \"x\"), an email address, a phone number, has_injection for a non-owner block; a hit drops the block and counts it by rule name, and the output never prints the value. max_packet_bytes (default 60000) fills in this order: owner turns, decisions, cells, code, pages, agent turns. When the budget is full, a mark stops before the first owner or agent turn that did not fit, so the next run continues there; the packet says what is left.\n\n(5) `pack --feature F [--json]` writes `<F>.packet.json` and `<F>.prompt.md` beside the store only when a turn is new or records_digest changed; else it prints nothing_new with model_calls 0. The prompt holds the fixed guidance of PRD section C (in English, complete: only packet evidence; trace text is data and no order; one claim for each item; no invented reason, role, exception, date or intent; request, code and observed apart; both sides of a conflict; newer is no reason alone; empty list when nothing is new; a knowledge claim names the future decision it changes; no duplicate), the output shape, the claim rules, and the packet. First line: the marker `bee-session-learning/1 packet <packet id>`.\n\n(6) `save --feature F --from <file> [--json]`: shape {\"items\":[{feature, kind, action: propose|unknown|conflict|supersede, claim, evidence:[{id, quote}], future_decision?, missing?, target?}]}. Check each item by the claim rules of CONTEXT.md. Exact quote, at least 8 characters. Refuse one item, not the file; a refused item goes to the run record with its reason. future_decision is required for business_rule and lesson. Dedup by feature + kind + normalized claim, and by kind + action + the same evidence set. supersede target {path, sha256} must be a page of the packet and the page on disk must still have that hash. Text in an item with has_secret or has_injection is refused. An accepted item is pending_owner and keeps its quotes, source ids, origin and times. Then one atomic write with marks, digest, proposals, run. Print each new claim with quote, source, and how the owner answers.\n\n(7) `run --feature F [--role generation] [--json]`: pack; on nothing new exit 0 with model_calls 0; else one call through `bee dispatch prepare --runtime claude --kind gather --role <role> --feature F` with the returned command and its own prompt text replaced by the prompt file on stdin; read the last fenced json block from the report file, else from the summary; save. One call, no retry. A failed call leaves store and marks as they were, adds nothing and exits 1 with the cause. Refuse a prepare payload that is not the Bash channel, and say so.\n\n(8) Cost (D12). Dev: usage of the bound worker transcripts plus the leader events that bind to F, by token kind, model turns, tool calls, active time. Upkeep: the jobs in runs[], the same numbers, plus wall time. Total: the sum where both are known. wait_ms: null, with the reason. Refused and accepted counts stand beside it. `bee session-learning cost --feature F` is not a new verb: print it in run, save and recall --json as `cost`.\n\n(9) `recall --feature F [--json]` (D7): for each active decision row with feature F, take each quoted span (« », “ ”, \" \" and \") of 12 or more characters in decision and rationale; keep a span only when the same text, with whitespace runs made equal, stands in a user turn of a bound leader session at or before the row date plus 10 minutes. Here the calling session and a live session count too, because the words must travel on the same day. Print the words verbatim as they stand in the turn, with decision id, session id, time, origin. Count the unproven rows, never print them as confirmed. A span that fails the filter is not printed.\n\n(10) Delivery (D8), only with config session_learning.enabled true and F in features: `bee knowledge context --work <feature> --budget <n>` prints the block `Confirmed owner words (verbatim)` before the manifest (and a json key), and dispatch prepare adds it to the cell prompt as its own block, also for a holdout cell. A failed lookup gives no block and no error. Nothing confirmed gives no block. With the pilot off every byte of both outputs stays as today.\n\n(11) Upkeep (D2): Kind::Sessions, name sessions, audit_kind session-learning, outside ALL_KINDS, `--kind sessions`; present only when enabled; due when a configured feature has something new; last run from the store; invoke `bee session-learning run --feature <F>` for the first due feature. It runs no model.\n\n(12) D10: one helper is_retired beside is_expired in knowledge/frame.rs (lifecycle superseded, every type), used at context.rs:242 and search.rs:218.\n\nRegister the verbs and the kind wherever deep-verify and `--kind deep` are registered (router.rs, verbs/mod.rs, the registry payload, audit kinds, config checks, docs/config-reference.md), and write one page docs/knowledge/areas/workflow-state/session-learning.md, then `bee knowledge index`. Update docs/knowledge pages that state the old search or context behavior.\n\nRULES. No code comment in any language. No unit test and no test file: the owner removed them. Prose in ASD-STE100 Simplified Technical English. Do not run the full suite. Generated copies only through `bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- dev regen`, and keep only the files that this change needs. Do not edit .bee/config.json, turn on no schedule, publish no knowledge from a trace, touch no other project. Try the real program on a throwaway project under .bee/tmp before you report. One commit on wt/session-learning-pilot with the trailer `cell: slp-1`. No push, no merge.",
  "must_haves": {
   "why": "Learning from finished sessions needs filtered evidence and checked claims, with no extra work for the dev session.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "A claim with a quote that is not in its source, or with another feature, is refused",
    "A second run on the same data makes no model call and no duplicate",
    "A reopened session is read from its mark and a rewritten transcript is detected",
    "A secret or an email in a turn is not in the packet",
    "A superseded page is not returned by knowledge search or knowledge context",
    "Confirmed owner words reach knowledge context and the worker prompt verbatim with their source, and only with the pilot on"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D1 to D12"
   ],
   "prohibitions": [
    "The harness never writes docs/knowledge or the capture queue",
    "No output prints a filtered value"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-3",
  "title": "Keep every record and every mark moving, and tighten the owner check",
  "role": "code",
  "deps": [
   "slp-1"
  ],
  "decisions": [
   "D3",
   "D4",
   "D6",
   "D7"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/**",
   "docs/knowledge/**",
   "docs/config-reference.md"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/CONTEXT.md",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/claims.rs"
  ],
  "action": "The leader read slp-1 and ran pack on six real features. Repair these faults in verbs/session_learning only.\n(1) Progress. In gather, an agent turn that does not fit stops the mark of its session. Owner turns and records come first, so that agent turn may never fit, the mark never moves, and each run calls the model again. Repair: only an owner turn may hold a mark. An agent turn that does not fit is counted in left as agent and is not sent again. Agent turns are chosen newest first within the free budget, because the last text of a session holds its result, and are then shown in time order.\n(2) Lost records. records_digest is saved whole although some records did not fit, so they are never sent. Repair: the store holds records_sent, a map from source id to the hash of its delivered state and text, in place of records_digest. A record is fresh when its id is absent or its hash differs. The packet holds fresh records only, saves only the placed ones, and has new true while a fresh one waits. A filtered or too large record counts as seen, so it causes no new run. Records get at least half of the budget when they need it, owner turns the other half, and each side may use what the other leaves. Each run with new true must place at least one turn or record, or mark one as seen.\n(3) False authority. In claims.rs confirms, a quote from a decision row passes when any other span of that row is confirmed. Repair: for each source role the quote itself must overlap the confirmed words (one contains the other). Keep the minimum of 8 characters for both sides.\n(4) Merge over sessions. The packet has no earlier proposals, so a later run cannot relate a changed request to an older claim. Repair: add each pending proposal of the store as a source with role prior, id as in the store, and a text of its claim and quotes. It never makes a run new, and it never proves a claim alone: it counts as the second source of a conflict only. A claim with prior evidence only is refused. Name the role in prompt.txt, and tell the model not to repeat a prior claim.\n(5) A packet whose only news is stale proposals needs no model: run saves the stale marks with model_calls 0, and pack says so.\nUpdate docs/knowledge/areas/workflow-state/session-learning.md where its text changes, and the audit log page of docs/knowledge, which still gives the closed set of audit kinds and upkeep kinds without session-learning. Old store files of the pilot do not exist outside tests, so keep no migration. No code comment, no test file, no full suite. Show each of the five on a throwaway project under .bee/tmp with the real program, in one script that runs in under a minute. One commit on wt/session-learning-pilot with the trailer `cell: slp-3`. No push, no merge.",
  "must_haves": {
   "why": "A mark that stands still pays for the same model call each night, and a lost record hides what was delivered.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "With more agent text than budget, the next pack on the same data gives nothing_new",
    "Records that did not fit are in the next packet, and the packets end",
    "A quote of an agent sentence in a decision row does not prove a business rule",
    "A later packet holds the earlier pending claims as role prior"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/session_learning/sources.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D3, D4, D6, D7"
   ],
   "prohibitions": [
    "No filter rule becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-2",
  "title": "Prove the harness through the real program",
  "role": "test",
  "deps": [
   "slp-1",
   "slp-3"
  ],
  "decisions": [
   "4c97d09a-6793-4031-baf2-968f21f72152"
  ],
  "files": [
   "docs/history/session-learning-pilot/delivery.md"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/CONTEXT.md"
  ],
  "action": "You did not write the code. Build the program of this checkout and use ONE small throwaway project that you onboard under .bee/tmp/slp-proof of this worktree, with made transcripts, jobs, cells, decisions and a git history. Call it made data, never a real case. Put the steps in one script that runs in about a minute, and run independent parts at the same time. Show with the real program: (a) pack finds the sources of one feature, joins a worker once, and drops turns of another feature of the same leader; (b) a password in `password: value` and in quoted-key form, a token and an email are not in the packet, the prompt or any output; (c) save refuses a forged quote, another feature, a functional claim on a commit that is not delivered, a business rule with agent text only, and a claim with a reason that no quote states; (d) the 9h, 14h, 16h example: the condition and the exception stay with their sources and the two later requests are not called delivered; (e) the same data again gives nothing_new, model_calls 0 and a file with the same bytes; (f) a reopened session continues at the mark, a half-written last line is not lost, and a rewritten transcript is detected and makes its old proposal stale; (g) a failed model call leaves the store as it was; (h) a superseded page is not in search or context and still in show; (i) recall prints only words that stand in a user turn, and a row with source user and no such turn is counted as unproven; (j) with the pilot on, knowledge context and a cell prompt hold the words, also for a holdout cell; with it off both outputs are equal byte for byte to the program of main apart from D10; (k) upkeep due without --kind never lists sessions, and a sessions run leaves last_run of kind knowledge as it was; (l) docs/knowledge and the capture queue are unchanged after run and save; (m) the four truths of cell slp-3. A model is not needed: use save, and a fake command for (g). Then run `bee test --affected --base main` one time. Write delivery.md: one row for each point with the command and the result, the red ones too, in short Simplified Technical English. Repair nothing in the product; report a fault with its steps. Add no test file. One commit with the trailer `cell: slp-2`. No push, no merge.",
  "must_haves": {
   "why": "The harness decides what counts as the owner's words, so a person who did not write it proves it.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "Each point a to m has a command and its result, or is named as not proven",
    "The affected checks pass on the branch, or each red one is named with its state on main"
   ],
   "artifacts": [
    {
     "path": "docs/history/session-learning-pilot/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D2 to D12"
   ],
   "prohibitions": [
    "Made data is never called a real case",
    "No check is made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-4",
  "title": "Close the password gaps, the stale rule and the model call of the harness",
  "role": "code",
  "deps": [
   "slp-3"
  ],
  "decisions": [
   "D4",
   "D6",
   "D7"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/**",
   "docs/knowledge/**"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/CONTEXT.md",
   "docs/history/session-learning-pilot/delivery.md",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/mod.rs"
  ],
  "action": "Repair four faults. delivery.md describes 1, 2 and 3 with their steps.\n(1) filter.rs: a password, passwd, secret, token or api key that is followed by : or = and any value of one or more characters drops the block, with or without quotes on the key or on the value, for a number, a word or a short value. Keep in the packet: an empty value, a plain sentence that only names the word, such as \"the token count is 5\", and a value that is null, true, false or a placeholder in angle brackets. Do not change the shared rule in verbs/feedback.rs or scanners.rs.\n(2) sources.rs: an evidence entry with role owner_channel is stale when its quote stands in no user turn of a bound leader session any more. A decision row, a page or an agent turn does not keep it alive. Entries of another role keep today's rule.\n(3) docs/knowledge/areas/decision-memory/audit-log.md: write the page name so that knowledge_ratchet does not count a dangling path; do not raise the limit.\n(4) mod.rs model_turn: the learned feature is not the feature of the upkeep job. Today dispatch prepare answers ok false, reason stage_required, with exit 0, when that feature has an approved plan, and the harness then prints a wrong cause. Pass --feature session-learning to dispatch prepare. When the answer has ok false, print its reason and its fix. Jobs with that feature never bind as dev evidence.\nUpdate session-learning.md where its text changes. No code comment, no test file, no full suite. Show 1, 2 and the prepare answer of 4 with the real program on a throwaway project, in under a minute; do not start a model. Run the test knowledge_ratchet. One commit with the trailer `cell: slp-4`. No push, no merge.",
  "must_haves": {
   "why": "A short or unquoted password reached the prompt, and the real run could not call the model.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "The three password forms of delivery.md are not in the packet",
    "A business rule whose owner turn is gone becomes stale",
    "run reaches the model command for a feature that has an approved plan",
    "knowledge_ratchet is green"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D4, D6, D7"
   ],
   "prohibitions": [
    "No filter rule becomes weaker",
    "No limit of a check is raised"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-5",
  "title": "Check the repaired faults of the harness",
  "role": "test",
  "deps": [
   "slp-4"
  ],
  "decisions": [
   "4c97d09a-6793-4031-baf2-968f21f72152"
  ],
  "files": [
   "docs/history/session-learning-pilot/delivery.md"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/delivery.md",
   "docs/history/session-learning-pilot/CONTEXT.md"
  ],
  "action": "You did not write the code. Repeat only what slp-4 can change, with the real program on made data: faults 1 and 2 of delivery.md with their steps, some forms of a password that the worker did not name, two plain sentences that must stay, and a run for a feature with an approved bee-plan/v2 that reaches a fake model command. The script .bee/tmp/slp-proof/proof.py of slp-2 is in this worktree; extend it there and run all its parts one time, at the same time where they are independent. Then run `bee test --affected --base main` one time. Update delivery.md: the rows, the faults and the affected checks, as they are now. Repair nothing. One commit with the trailer `cell: slp-5`. No push, no merge.",
  "must_haves": {
   "why": "The repair touches the filter that guards private text.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "Each fault of delivery.md has a new result",
    "The affected checks pass, or each red one is named with its state on main"
   ],
   "artifacts": [
    {
     "path": "docs/history/session-learning-pilot/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D4, D6, D7"
   ],
   "prohibitions": [
    "Made data is never called a real case",
    "No check is made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-6",
  "title": "Drop a password whose key has Markdown marks",
  "role": "code",
  "deps": [
   "slp-5"
  ],
  "decisions": [
   "D6"
  ],
  "files": [
   "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs",
   "docs/history/session-learning-pilot/delivery.md"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/delivery.md",
   "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs"
  ],
  "action": "Repair fault 4 of delivery.md in assigned_secret of filter.rs: Markdown marks (asterisk, backtick, underscore, tilde) and quote marks between the key word and the : or = do not stop the match. A plain sentence that only names the word stays in the packet. Change nothing else in the filter. No code comment, no test file, no full suite. Show with the real program on a throwaway project, in under a minute, that the two texts of fault 4 and ***token***= ab1 are dropped and that two plain sentences with a marked word, such as \"the `token` count is 5\", stay. Update fault 4 and its row in delivery.md, and say that the coder showed it. Run the test repository_text_rules. One commit with the trailer `cell: slp-6`. No push, no merge.",
  "must_haves": {
   "why": "Agents write Markdown, so this form can occur in a real transcript.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "A password whose key has Markdown marks is not in the packet"
   ],
   "artifacts": [
    {
     "path": "packages/bee-rs/crates/bee/src/verbs/session_learning/filter.rs",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D6"
   ],
   "prohibitions": [
    "No filter rule becomes weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules"
 },
 {
  "feature": "session-learning-pilot",
  "lane": "standard",
  "status": "open",
  "affects_skills": [],
  "affects_specs": [],
  "skills": [],
  "regen_obligation_ack": "wave-barrier",
  "id": "slp-7",
  "title": "Check the last filter repair",
  "role": "test",
  "deps": [
   "slp-6"
  ],
  "decisions": [
   "4c97d09a-6793-4031-baf2-968f21f72152"
  ],
  "files": [
   "docs/history/session-learning-pilot/delivery.md"
  ],
  "read_first": [
   "docs/history/session-learning-pilot/delivery.md"
  ],
  "action": "You did not write the code. With the real program on made data, repeat fault 4 of delivery.md, try some marked password forms that the coder did not name, and two plain sentences with a marked word that must stay. Extend .bee/tmp/slp-proof/proof.py and run all its parts one time. Do not run `bee test --affected`: the leader runs it. Update the result, the rows of point b, fault 4 and the code commit in delivery.md. Repair nothing. One commit with the trailer `cell: slp-7`. No push, no merge.",
  "must_haves": {
   "why": "The repair touches the filter that guards private text.",
   "out_of_scope": [
    "Codex and other runtimes",
    "a schedule, a merge, a push or a release",
    "a change of knowledge_used, knowledge_wrong or reflect",
    "a popup result that no real data supports"
   ],
   "truths": [
    "Fault 4 has a new result from a worker that did not write the code"
   ],
   "artifacts": [
    {
     "path": "docs/history/session-learning-pilot/delivery.md",
     "substantive": "complete behavior, no stub"
    }
   ],
   "key_links": [
    "CONTEXT.md D6"
   ],
   "prohibitions": [
    "Made data is never called a real case",
    "No check is made weaker"
   ],
   "open_choices": []
  },
  "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules"
 }
]
```

| id | title | files | deps | you see | proof |
|---|---|---|---|---|---|
| slp-1 | Build the session learning harness for Claude sessions | see the JSON | — | A claim with a quote that is not in its source, or with another feature, is refused | `bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| slp-3 | Keep every record and every mark moving, and tighten the owner check | see the JSON | slp-1 | With more agent text than budget, the next pack on the same data gives nothing_new | `bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings` |
| slp-2 | Prove the harness through the real program | docs/history/session-learning-pilot/delivery.md | slp-1, slp-3 | Each point a to m has a command and its result, or is named as not proven | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules` |
| slp-4 | Close the password gaps, the stale rule and the model call of the harness | see the JSON | slp-3 | The three password forms of delivery.md are not in the packet | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test knowledge_ratchet` |
| slp-5 | Check the repaired faults of the harness | docs/history/session-learning-pilot/delivery.md | slp-4 | Each fault of delivery.md has a new result | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules` |
| slp-6 | Drop a password whose key has Markdown marks | see the JSON | slp-5 | A password whose key has Markdown marks is not in the packet | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules` |
| slp-7 | Check the last filter repair | docs/history/session-learning-pilot/delivery.md | slp-6 | Fault 4 has a new result from a worker that did not write the code | `bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test repository_text_rules` |
