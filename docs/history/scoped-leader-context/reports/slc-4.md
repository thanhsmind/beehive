# slc-4: the old and the new program on the same fixtures

Old program: release 2.146.0, `.bee/bin/bee` of the main checkout. New program: one release build of this branch at 222c0ff44.
Command: `python3 docs/history/scoped-leader-context/reports/compare.py --old <old> --new <new> --main <main checkout> --out <file>`.
Each case is one small git repo. Each program gets its own byte-equal copies. The child environment holds only PATH, HOME, LANG, the git config switches and WAGGLEDANCE_ROLE=leader.
The script ends with exit 1 now, because five expectations do not hold (F2, F3, F5).

## Verdict

| Cell | Verdict | Reason |
|---|---|---|
| slc-1 | passes | each truth has a run below; F3 and F4 are differences that were there before |
| slc-2 | **rejected until F1 is repaired** | its commit 71abfaf42 makes `critical_signatures` red |
| commit 222c0ff44 (intent anchor) | **rejected until F2 is repaired** | the prompt hook did not get the same key, so it asks again for an anchor that is stored |
| slc-3 | passes with corrections | the sentences in "The concept page" |
| slc-5 | passes | the four gaps and the two parts with no run are shown below |

## Findings

**F1. Two pattern pages point at text that slc-2 moved or removed. Blocks the merge: a test is red.**
`cargo test -p bee --test critical_signatures` has 2 failures. On main the quotes are at `model_guard.rs:498` and `:939`.
- `docs/knowledge/patterns/20260711-a-control-token-in-free-text-is-injectable.md` names `model_guard.rs:938`; the sample is now at line 923.
- `docs/knowledge/patterns/20260713-promote-an-order-to-the-always-loaded-layer.md` quotes `Every subagent/worker dispatch starts with ...` at `:497`; that sentence is no longer in the file.

**F2. After `bee intent set` in a session with a lane, the prompt hook says that no anchor is stored. New in this branch.**
Case `anchorset`: `state.json` names alpha-feed, the session is bound to beta-feed.
1. `bee intent set --request ... --acceptance done` with BEE_SESSION_ID of that session. Old writes `intent/alpha-feed.json`, new writes `intent/beta-feed.json` (correct).
2. `hook prompt-context` of the same session. Expected: no nudge. Old: no nudge (68 bytes). New: `work is active and NO INTENT ANCHOR is stored (feature=beta-feed) ... Write it down VERBATIM now` (359 bytes).
Cause, read: `intent_anchor_present` in `hooks/prompt_context.rs` still takes the feature of `state.json`; `read_intent` and `bee intent` take `task_scope`. The reverse also follows from the code, not run: an anchor of alpha-feed hides a missing anchor of beta-feed.

**F3. A session with no task gets a second prompt paragraph about the default record.**
Rule 6 of contract:next-step says one line. Cases `sha`, `new` and `noid` also print `NO INTENT ANCHOR is stored (feature=alpha-feed)`. It holds no next action and no gate. The old program prints it too. `anchor_missing` reads the default record and not `session_scope`, the same place as F2.

**F4. A prompt in a session with no task clears the question of the default record. Old and new.**
Fixture of case `new`: `state.json` holds a live question of alpha-feed. `hook session-init` shows it. One `hook prompt-context` of the unrelated session sets `waiting_on` of `state.json` to null; the lane record keeps it. `bee orient` then shows no wait (run, both programs). The block of the next new session reads the same record (read, not run). The code was there before (`clear_and_reap_waiting_on_best_effort`), but D1 now calls that record somebody else's. This can hide a real blocker. The owner of the plan decides if it is in this feature.

**F5. A session in a granted linked worktree has a task, but the block says `Route: not bound to this session`.**
Case `worktree`: the block shows `Feature: gamma-feed` and its gates, then that line, and no principles; `bee orient` gives no principles either. Both use `route_is_session_owned` with the lane count and not `session_scope`. The old program does the same.

**F6. The new test file has no test_impact rule. Needs one line in a file that this cell may not touch.**
`test_impact_map` is red: `test files that no test_impact rule runs: ["scoped_session_context"]`. With this file committed, `bee test --affected` selects the full suite. Remedy: in `.bee/config.json` `test_impact.rules`, the first rule, add `packages/bee-rs/crates/bee/tests/scoped_session_context.rs` to `paths` and its `--test scoped_session_context` command to `commands`. A change of that file also selects the full suite one time.

## The truths, each with its run

| Truth | Case | Result in the new program |
|---|---|---|
| slc-1: a wait with all commits in HEAD is settled, stored text not on the prompt line | `released` | holds |
| slc-1: a gate, a question, a parked cell or a handoff still shows when settled | `blockers`; parked in `takeover` | holds; a parked cell prevents `settled` by contract, so the two never meet |
| slc-1: no git, a git failure or a cell with no commit never settles | `nogit`, `noproof`, `archived`, also `openwt` and `ahead` | holds |
| slc-1: no next action of another feature with no task | `sha`, `new`, `noid` | holds; see F3 for the extra paragraph |
| slc-1: upkeep info rows change no due answer and no exit code | all cases but `worker` | due kinds and exit codes are the same |
| slc-2: no debt block with no task, one pointer line | `sha`, `noid` | holds; each command of the pointer line exists (`--help` of each) |
| slc-2: a task gets its handoff, wait and scribing debt | `takeover`, `blockers` | holds; ceiling scarcity of alpha-feed shows only in its own session, the old program showed it in all |
| slc-2: bypass banner, standard commands, dispatch command, planned-next as before | main checkout, `sha`, `planned` | banner, commands and the adopted block have the same sha256; the dispatch command is the same, its sentence is new by D3 |
| slc-2: layer `backlog` brings the blocks back | `backlog` | all ten headings |
| slc-2: thin peer boot bytes | `worker` | same sha256 |
| D5: a merged and deleted branch counts as merged | `handed`, `handedtask` | `row-merged` is gone, `row-lost` stays; no task gives one line |
| D5: `report context` has the full layer set | `alllayers` | mode full 6798 bytes = the hook with all five layers, 6798 bytes |
| D5: principles of `bee orient` with no lane | `noid` | none; the old program printed class feature |
| A new session never prints the task of the other live session | `sha`, `new` (own id), `noid` (no id) | holds |
| The anchor of a compaction is that of the own lane | `compact`, `compactnew` | new: beta request, and none with no task; old: alpha request in both |

`bee orient`: in each case the old blockers are the new blockers plus `work.upkeep`. One difference, `broken`: the handoff of alpha-feed is no longer a blocker of a session bound to `lost-lane`. That follows rule 1.

## The code against the contract tables

- contract:session-scope, "All surfaces use one function": the anchor nudge (F2, F3) and the Route line and principles (F5) do not.
- contract:session-scope, live wait with no task: only the wait of the default record shows. A wait that is only in a lane record does not (read, not run).
- contract:session-scope has no row for `1 other active lane(s): beta-feed`. A session with a task still gets that line.
- contract:session-scope: the compact capsule with no task prints phase, feature and open gate of the default record with no word that it is somebody else's (`compactnew`). The table is for the session block; the capsule has no row.
- contract:next-step rule 6: F3.
- contract:debt-tracking: no difference found. An open discovery map stays a blocker; the contract does not name it.

## The concept page

Sentences of `scoped-session-context-and-the-next-step.md` that are not true:
- "The prompt line of a session with no task is one line". A second paragraph can follow (F3).
- "One function answers "what is the task"" (R2). Three places do not use it (F2, F3, F5).
- "One pointer line names the command for each hidden part". Critical patterns and the project map get a file, not a command.
- "shown for the default record, with its feature" (live wait) holds only until the first prompt of any session with no lane (F4).
- "No run shows the D5 rules ..." (Open Gaps) is old now: cases `alllayers` and `noid` show both.
Incomplete: "The intent anchor after a compaction uses the same task answer" is true, but the page does not say that the prompt nudge does not (F2).

## Tests

- `scoped_session_context`: 7 passed, 0 failed.
- Named unit tests (`--bin bee -- next_step upkeep prompt_context session_preamble compaction model_guard session_init handoff_ledger intent_group report_context status_full`): 20 passed, 0 failed. The filters `prompt_context`, `compaction`, `model_guard`, `intent_group`, `report_context` and `status_full` match no test.
- `bee test --affected --base main --committed`, one time, new program, before the commit of this cell: 20 commands, 18 green, 2 red (`critical_signatures` F1, `test_impact_map` F6). `--committed` was necessary: with the new test file in the list the command selects the full suite, and the cell forbids that.

## Estimates (not measured)

Tokens are bytes / 4, rounded down. No tokenizer was run.

| Output | Old bytes | New bytes | Old tokens, estimate | New tokens, estimate |
|---|---|---|---|---|
| session-init, `sha` | 4287 | 1626 | 1071 | 406 |
| session-init, `takeover` | 7554 | 5390 | 1888 | 1347 |
| session-init, `released` | 7079 | 4862 | 1769 | 1215 |
| session-init, real main checkout | 9632 | 2853 | 2408 | 713 |

# Measured

Times are the median of 5 runs, with three cases at the same time; they are no load test. On the fixtures a difference of 2 ms is noise. A settled or checked wait costs about 4 ms more per prompt, because it asks git.

## Whole output per case (measured)

| Case | init old B | init new B | prompt old B | prompt new B | init old ms | init new ms | prompt old ms | prompt new ms |
|---|---|---|---|---|---|---|---|---|
| sha | 4287 | 1626 | 362 | 388 | 5.1 | 2.8 | 2.5 | 2.6 |
| new | 4356 | 1716 | 362 | 388 | 5.1 | 3.1 | 2.8 | 2.6 |
| takeover | 7554 | 5390 | 362 | 460 | 5.2 | 3.4 | 2.6 | 2.7 |
| released | 7079 | 4862 | 362 | 419 | 5.3 | 6.9 | 2.9 | 6.2 |
| noproof | 7079 | 4902 | 362 | 410 | 5.7 | 4.4 | 2.6 | 3.6 |
| worker | 1013 | 1013 | 0 | 0 | 1.2 | 1.2 | 1.1 | 0.9 |
| blockers | 7622 | 5381 | 426 | 539 | 5.8 | 7.5 | 2.9 | 6.9 |
| ahead | 7079 | 4766 | 362 | 362 | 5.7 | 4.8 | 3.1 | 4.2 |
| openwt | 6930 | 4766 | 452 | 452 | 5.4 | 6.3 | 4.1 | 6.2 |
| archived | 7079 | 4902 | 362 | 410 | 5.6 | 4.5 | 2.7 | 3.9 |
| nogit | 7079 | 4906 | 362 | 414 | 6.7 | 7.0 | 2.8 | 4.9 |
| noid | 5980 | 1626 | 362 | 388 | 4.5 | 2.0 | 2.6 | 3.2 |
| backlog | 4287 | 3518 | 362 | 388 | 5.6 | 5.1 | 2.8 | 3.0 |
| alllayers | 9190 | 6798 | 362 | 388 | 7.0 | 6.7 | 2.6 | 3.2 |
| compact | 1415 | 1188 | 68 | 68 | 3.8 | 3.6 | 2.8 | 3.0 |
| compactnew | 1413 | 799 | 70 | 96 | 3.6 | 3.7 | 2.8 | 3.0 |
| anchorset | 5788 | 3698 | 68 | 359 | 5.2 | 3.6 | 2.9 | 2.9 |
| handed | 4257 | 1563 | 362 | 388 | 8.3 | 9.7 | 3.2 | 3.0 |
| handedtask | 7277 | 4895 | 362 | 362 | 8.1 | 10.1 | 3.0 | 3.3 |
| planned | 4198 | 1642 | 375 | 401 | 5.2 | 3.2 | 2.6 | 3.2 |
| broken | 4287 | 1613 | 70 | 101 | 5.4 | 3.2 | 2.8 | 2.8 |
| worktree | 1649 | 1343 | 0 | 0 | 5.5 | 3.5 | 1.1 | 1.4 |

## Case `sha`: SHA question, no task, one other live bound session

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 454 / 452 | 527 / 525 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Handoff record | - | 121 / 119 |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **4287 / 4251** | **1626 / 1616** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7497, 'layered': 4287} | {'full': 6798, 'layered': 1626} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1834, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | no task is bound to this session |
| pass | fail | init | lacks | ### Orphaned scribing |
| pass | fail | init | lacks | ### Capture queue |
| pass | fail | init | lacks | ### Fix-at debt |
| pass | fail | init | lacks | ### Policy ladder |
| pass | fail | init | lacks | ### Unapplied promote |
| pass | fail | init | lacks | ### Reclaimable |
| pass | fail | init | lacks | ### Open discovery map |
| pass | fail | init | lacks | ### Project map |
| pass | fail | init | lacks | ### Critical patterns |
| pass | fail | init | lacks | ### Recent decisions |
| pass | fail | init | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | init | lacks | BETA-NEXT write the importer |
| pass | fail | init | lacks | OLD-DECISION |
| pass | pass | init | lacks | OLD-PATTERN |
| pass | fail | prompt | lacks | ALPHA-NEXT owner decides merge |
| pass | pass | prompt | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | prompt | lacks | BETA-NEXT write the importer |
| pass | pass | prompt | lacks | beta-feed |
| **FAIL** | fail | prompt | lacks | NO INTENT ANCHOR |
| pass | fail | init | has | upkeep due |
| pass | pass | init | has | alpha-feed |
| pass | pass | init | has | never auto-resume |
| pass | pass | init | has | dispatch prepare |
| pass | pass | init | has | make test |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `new`: New session, no task, a live question on A

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 523 / 519 | 617 / 613 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Handoff record | - | 121 / 119 |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **4356 / 4318** | **1716 / 1704** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>awaiting human — question: ALPHA-QUESTION keep the old address<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>awaiting human — question: ALPHA-QUESTION keep the old address<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7566, 'layered': 4356} | {'full': 6888, 'layered': 1716} |
| context layers, bytes | {'core': 1352, 'project': 1170, 'task': 1834, 'reference': 3210} | {'core': 1345, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | no task is bound to this session |
| pass | fail | init | lacks | ### Orphaned scribing |
| pass | fail | init | lacks | ### Capture queue |
| pass | fail | init | lacks | ### Fix-at debt |
| pass | fail | init | lacks | ### Policy ladder |
| pass | fail | init | lacks | ### Unapplied promote |
| pass | fail | init | lacks | ### Reclaimable |
| pass | fail | init | lacks | ### Open discovery map |
| pass | fail | init | lacks | ### Project map |
| pass | fail | init | lacks | ### Critical patterns |
| pass | fail | init | lacks | ### Recent decisions |
| pass | fail | init | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | init | lacks | BETA-NEXT write the importer |
| pass | fail | init | lacks | OLD-DECISION |
| pass | pass | init | lacks | OLD-PATTERN |
| pass | fail | prompt | lacks | ALPHA-NEXT owner decides merge |
| pass | pass | prompt | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | prompt | lacks | BETA-NEXT write the importer |
| pass | pass | prompt | lacks | beta-feed |
| **FAIL** | fail | prompt | lacks | NO INTENT ANCHOR |
| pass | pass | init | has | ALPHA-QUESTION keep the old address |
| pass | fail | init | has | feature alpha-feed |
| pass | pass | orient | has | ALPHA-QUESTION keep the old address |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `takeover`: Takeover of A with a parked cell, debt of A and debt of B

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3740 / 3700 |
| HANDOFF present | 226 / 222 | 226 / 222 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Scribing debt | 221 / 219 | 221 / 219 |
| Orphaned scribing debt | 334 / 334 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7554 / 7480** | **5390 / 5334** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 460 bytes

~~~text
bee: phase=swarming mode=standard
next: needs a check: the record says "ALPHA-NEXT owner decides merge"; the handoff of 2026-12-31 says "ALPHA-HANDOFF resume the slice"

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>1 parked cell(s) awaiting a human answer — answer each with: bee cells answer --id <cell> --answer "<text>"<br>scribing debt: 1 behavior_change cell(s) uncaptured<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>1 parked cell(s) awaiting a human answer — answer each with: bee cells answer --id <cell> --answer "<text>"<br>scribing debt: 1 behavior_change cell(s) uncaptured<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 3 capped cell(s) across 3 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10728, 'layered': 7518} | {'full': 6822, 'layered': 1626} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 5189, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1872} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | ALPHA-HANDOFF resume the slice |
| pass | pass | init | has | alpha-1 |
| pass | fail | init | has | Roles: |
| pass | pass | init | lacks | beta-1 |
| pass | pass | init | lacks | old-1 |
| pass | pass | orient | has | 1 parked cell(s) |
| pass | pass | orient | has | scribing debt: 1 |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `released`: Release contradiction: merge wait of A, all commits in v1.0.0

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3663 / 3625 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7079 / 7011** | **4862 / 4814** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 419 bytes

~~~text
bee: phase=swarming mode=standard
next: alpha-feed: the merge wait is over, its commits are in v1.0.0; the record is not closed

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | alpha-feed: the merge wait is over, its commits are in v1.0.0; the record is not closed |
| next.standing, source | None, None | settled, git |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | v1.0.0 |
| pass | fail | init | has | merge wait is over |
| pass | fail | prompt | has | v1.0.0 |
| pass | fail | prompt | has | merge wait is over |
| pass | fail | prompt | lacks | ALPHA-NEXT owner decides merge |
| pass | fail | orient | has | "standing": "settled" |
| pass | pass | orient | has | ALPHA-NEXT owner decides merge |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `noproof`: No proof: one capped cell with no commit, the branch is gone

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3703 / 3663 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7079 / 7011** | **4902 / 4852** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 410 bytes

~~~text
bee: phase=swarming mode=standard
next: needs a check: ALPHA-NEXT owner decides merge (cell alpha-2 records no commit)

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | needs a check: ALPHA-NEXT owner decides merge (cell alpha-2 records no commit) |
| next.standing, source | None, None | unverified, record |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | prompt | has | needs a check |
| pass | fail | prompt | has | alpha-2 records no commit |
| pass | pass | prompt | lacks | merge wait is over |
| pass | fail | init | has | needs a check |
| pass | pass | init | lacks | merge wait is over |
| pass | fail | orient | has | "standing": "unverified" |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `worker`: Worker boot, BEE_HERDING_WORKER=1

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| You are a bee peer. Do the one job in your brief | 73 / 73 | 73 / 73 |
| Work only in the files and scope the brief grant | 937 / 937 | 937 / 937 |
| **whole output** | **1013 / 1013** | **1013 / 1013** |

`hook prompt-context`

- old: 0 bytes

~~~text

~~~
- new: 0 bytes

~~~text

~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

sha256 old `978de9f0bcb69e00e78ca8209ae209988f50eea842035f546292b1671f278b66`, new `978de9f0bcb69e00e78ca8209ae209988f50eea842035f546292b1671f278b66`, same: True.

## Case `blockers`: Settled wait with a question, a gate, a handoff, a debt and a due trigger

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3542 / 3502 | 3731 / 3691 |
| HANDOFF present | 226 / 222 | 226 / 222 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Scribing debt | 221 / 219 | 221 / 219 |
| Orphaned scribing debt | 334 / 334 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7622 / 7546** | **5381 / 5325** |

`hook prompt-context`

- old: 426 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge
gate pending: shape
triggers due: 1 — bee triggers list --due

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 539 bytes

~~~text
bee: phase=swarming mode=standard
next: alpha-feed: the merge wait is over, its commits are in v1.0.0; the record is not closed
handoff: present it and WAIT — bee state handoff show
gate pending: shape
triggers due: 1 — bee triggers list --due

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>awaiting human — question: ALPHA-QUESTION keep the old address<br>scribing debt: 1 behavior_change cell(s) uncaptured<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>1 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>awaiting human — question: ALPHA-QUESTION keep the old address<br>scribing debt: 1 behavior_change cell(s) uncaptured<br>1 trigger(s) due, 1 awaiting confirmation<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. |
| next.standing, source | None, None | settled, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 3 capped cell(s) across 3 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10796, 'layered': 7586} | {'full': 6912, 'layered': 1716} |
| context layers, bytes | {'core': 1227, 'project': 1170, 'task': 5189, 'reference': 3210} | {'core': 1345, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1872} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | merge wait is over |
| pass | pass | init | has | ALPHA-QUESTION keep the old address |
| pass | pass | init | has | ALPHA-HANDOFF resume the slice |
| pass | pass | init | has | alpha-1 |
| pass | fail | prompt | has | merge wait is over |
| pass | fail | prompt | has | handoff: present it and WAIT |
| pass | pass | prompt | has | gate pending: shape |
| pass | pass | prompt | has | triggers due: 1 |
| pass | pass | orient | has | pending handoff |
| pass | pass | orient | has | ALPHA-QUESTION keep the old address |
| pass | pass | orient | has | scribing debt: 1 |
| pass | pass | orient | has | 1 trigger(s) due |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `ahead`: One commit of A is not in HEAD

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3567 / 3529 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7079 / 7011** | **4766 / 4718** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | ALPHA-NEXT owner decides merge |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | prompt | has | ALPHA-NEXT owner decides merge |
| pass | pass | prompt | lacks | merge wait is over |
| pass | pass | prompt | lacks | needs a check |
| pass | fail | orient | has | "standing": "current" |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `openwt`: All recorded commits are in v1.0.0, a granted worktree of A has more work

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3567 / 3529 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **6930 / 6864** | **4766 / 4718** |

`hook prompt-context`

- old: 452 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge
run: bee worktree enter --id alpha-feed (from <tmp>/openwt/old0/repo)

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 452 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge
run: bee worktree enter --id alpha-feed (from <tmp>/openwt/new0/repo)

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at  |
| next.action | ALPHA-NEXT owner decides merge | ALPHA-NEXT owner decides merge |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | bee worktree enter --id alpha-feed | bee worktree enter --id alpha-feed |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10104, 'layered': 6894} | {'full': 6526, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4565, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1699} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | prompt | has | ALPHA-NEXT owner decides merge |
| pass | pass | prompt | lacks | merge wait is over |
| pass | pass | orient | lacks | "standing": "settled" |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `archived`: An archived cell of A has no commit, the branch is gone

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3703 / 3663 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7079 / 7011** | **4902 / 4852** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 410 bytes

~~~text
bee: phase=swarming mode=standard
next: needs a check: ALPHA-NEXT owner decides merge (cell alpha-0 records no commit)

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | needs a check: ALPHA-NEXT owner decides merge (cell alpha-0 records no commit) |
| next.standing, source | None, None | unverified, record |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | prompt | has | needs a check |
| pass | fail | prompt | has | alpha-0 records no commit |
| pass | pass | prompt | lacks | merge wait is over |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `nogit`: The same record in a folder with no git

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3707 / 3667 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Not shown here | - | 444 / 442 |
| **whole output** | **7079 / 7011** | **4906 / 4856** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 414 bytes

~~~text
bee: phase=swarming mode=standard
next: needs a check: ALPHA-NEXT owner decides merge (git gave no answer for the commits)

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | needs a check: ALPHA-NEXT owner decides merge (git gave no answer for the commits) |
| next.standing, source | None, None | unverified, record |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | prompt | lacks | merge wait is over |
| pass | pass | orient | lacks | "standing": "settled" |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `noid`: No session id, one live session bound to B

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 2149 / 2119 | 527 / 525 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 259 / 255 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 293 / 291 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Handoff record | - | 121 / 119 |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **5980 / 5916** | **1626 / 1616** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | - Principles (class=feature): | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 9190, 'layered': 5980} | {'full': 6798, 'layered': 1626} |
| context layers, bytes | {'core': 1159, 'project': 1169, 'task': 3652, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | no task is bound to this session |
| pass | fail | init | lacks | ### Orphaned scribing |
| pass | fail | init | lacks | ### Capture queue |
| pass | fail | init | lacks | ### Fix-at debt |
| pass | fail | init | lacks | ### Policy ladder |
| pass | fail | init | lacks | ### Unapplied promote |
| pass | fail | init | lacks | ### Reclaimable |
| pass | fail | init | lacks | ### Open discovery map |
| pass | fail | init | lacks | ### Project map |
| pass | fail | init | lacks | ### Critical patterns |
| pass | fail | init | lacks | ### Recent decisions |
| pass | fail | init | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | init | lacks | BETA-NEXT write the importer |
| pass | fail | init | lacks | OLD-DECISION |
| pass | pass | init | lacks | OLD-PATTERN |
| pass | fail | prompt | lacks | ALPHA-NEXT owner decides merge |
| pass | pass | prompt | lacks | ALPHA-HANDOFF resume the slice |
| pass | pass | prompt | lacks | BETA-NEXT write the importer |
| pass | pass | prompt | lacks | beta-feed |
| **FAIL** | fail | prompt | lacks | NO INTENT ANCHOR |
| pass | fail | orient | lacks | Principles (class= |
| pass | pass | orient | lacks | BETA-NEXT write the importer |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `backlog`: The SHA case with the layer backlog on

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 454 / 452 | 527 / 525 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | 492 / 488 |
| Orphaned scribing debt | 310 / 310 | 310 / 310 |
| Capture queue | 220 / 218 | 220 / 218 |
| Fix-at debt | 152 / 152 | 152 / 152 |
| Policy ladder | 152 / 152 | 152 / 152 |
| Unapplied promote proposal | 289 / 285 | 289 / 285 |
| Reclaimable worktree | 147 / 145 | 147 / 145 |
| Open discovery map | 60 / 58 | 60 / 58 |
| Critical patterns | 294 / 292 | 252 / 250 |
| Recent decisions | 130 / 126 | 130 / 126 |
| Everything above is already read | 207 / 205 | - |
| Handoff record | - | 121 / 119 |
| Not shown here | - | 209 / 207 |
| **whole output** | **4287 / 4251** | **3518 / 3488** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7497, 'layered': 4287} | {'full': 6798, 'layered': 1626} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1834, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | ### Orphaned scribing |
| pass | pass | init | has | ### Capture queue |
| pass | pass | init | has | ### Fix-at debt |
| pass | pass | init | has | ### Policy ladder |
| pass | pass | init | has | ### Unapplied promote |
| pass | pass | init | has | ### Reclaimable |
| pass | pass | init | has | ### Open discovery map |
| pass | pass | init | has | ### Project map |
| pass | pass | init | has | ### Critical patterns |
| pass | pass | init | has | ### Recent decisions |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `alllayers`: The `noid` case with each of the five layers on

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 2149 / 2119 | 527 / 525 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface | 3356 / 3356 | 3356 / 3356 |
| Knowledge context | 259 / 255 | - |
| Project map | 492 / 488 | 492 / 488 |
| Orphaned scribing debt | 310 / 310 | 310 / 310 |
| Capture queue | 220 / 218 | 220 / 218 |
| Fix-at debt | 152 / 152 | 152 / 152 |
| Policy ladder | 152 / 152 | 152 / 152 |
| Unapplied promote proposal | 289 / 285 | 289 / 285 |
| Reclaimable worktree | 147 / 145 | 147 / 145 |
| Open discovery map | 60 / 58 | 60 / 58 |
| Critical patterns | 293 / 291 | 252 / 250 |
| Recent decisions | 130 / 126 | 130 / 126 |
| Everything above is already read | 207 / 205 | 131 / 129 |
| Handoff record | - | 121 / 119 |
| **whole output** | **9190 / 9126** | **6798 / 6768** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | - Principles (class=feature): | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 9190, 'layered': 5980} | {'full': 6798, 'layered': 1626} |
| context layers, bytes | {'core': 1159, 'project': 1169, 'task': 3652, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | ### Command surface |
| pass | pass | init | has | ### Orphaned scribing |
| pass | pass | init | has | ### Capture queue |
| pass | pass | init | has | ### Fix-at debt |
| pass | pass | init | has | ### Policy ladder |
| pass | pass | init | has | ### Unapplied promote |
| pass | pass | init | has | ### Reclaimable |
| pass | pass | init | has | ### Open discovery map |
| pass | pass | init | has | ### Project map |
| pass | pass | init | has | ### Critical patterns |
| pass | pass | init | has | ### Recent decisions |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |
| report context: mode full has the bytes of the hook with all layers on | same |

## Case `compact`: Compaction of a session bound to B, state.json names A

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| INTENT ANCHOR | 279 / 275 | 281 / 277 |
| head (version, doctrine, state) | 52 / 50 | 52 / 50 |
| Phase | 174 / 174 | 174 / 174 |
| Standard commands | 246 / 244 | 246 / 244 |
| Every subagent/worker dispatch starts with | 452 / 450 | - |
| Critical patterns | 202 / 200 | 202 / 200 |
| Dispatch has one door | - | 223 / 221 |
| **whole output** | **1415 / 1403** | **1188 / 1176** |

`hook prompt-context`

- old: 68 bytes

~~~text
bee: phase=swarming mode=standard
next: BETA-NEXT write the importer
~~~
- new: 68 bytes

~~~text
bee: phase=swarming mode=standard
next: BETA-NEXT write the importer
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | BETA-NEXT write the importer | BETA-NEXT write the importer |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | - Principles (class=bugfix): | - Principles (class=bugfix): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 8962, 'layered': 5752} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1169, 'task': 3424, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | BETA-REQUEST build the importer |
| pass | fail | init | lacks | ALPHA-REQUEST build the feed |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `compactnew`: Compaction of a session with no task

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| INTENT ANCHOR | 279 / 275 | - |
| head (version, doctrine, state) | 52 / 50 | 52 / 50 |
| Phase | 172 / 172 | 126 / 126 |
| Standard commands | 246 / 244 | 246 / 244 |
| Every subagent/worker dispatch starts with | 452 / 450 | - |
| Critical patterns | 202 / 200 | 202 / 200 |
| Dispatch has one door | - | 165 / 163 |
| **whole output** | **1413 / 1401** | **799 / 791** |

`hook prompt-context`

- old: 70 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge
~~~
- new: 96 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | ALPHA-NEXT owner decides merge |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7269, 'layered': 4059} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1606, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | lacks | ALPHA-REQUEST build the feed |
| pass | pass | init | lacks | BETA-REQUEST build the importer |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `anchorset`: Session bound to B stores its request with `bee intent set`, then sends a prompt

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 2185 / 2155 | 2278 / 2248 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 259 / 255 | 259 / 255 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 293 / 291 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Scribing debt | - | 220 / 218 |
| Not shown here | - | 444 / 442 |
| **whole output** | **5788 / 5728** | **3698 / 3656** |

`hook prompt-context`

- old: 68 bytes

~~~text
bee: phase=swarming mode=standard
next: BETA-NEXT write the importer
~~~
- new: 359 bytes

~~~text
bee: phase=swarming mode=standard
next: BETA-NEXT write the importer

bee: work is active and NO INTENT ANCHOR is stored (feature=beta-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | BETA-NEXT write the importer | BETA-NEXT write the importer |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | - Principles (class=bugfix): | - Principles (class=bugfix): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 8962, 'layered': 5752} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1169, 'task': 3424, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| **FAIL** | pass | prompt | lacks | NO INTENT ANCHOR |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `handed`: Handed-out branches, no task

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 454 / 452 | 527 / 525 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| [handoff_check] row-merged run run-row-merged | 196 / 196 | - |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| [handoff_check] | - | 58 / 58 |
| **whole output** | **4257 / 4225** | **1563 / 1555** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 388 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | ALPHA-NEXT owner decides merge |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7269, 'layered': 4059} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1606, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | [handoff_check] 2 unmet handoff(s) |
| pass | fail | init | lacks | row-merged |
| pass | fail | init | lacks | row-lost |
| pass | fail | init | lacks | row-other |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `handedtask`: Handed-out branches, bound to A

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 3474 / 3436 | 3567 / 3529 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | 260 / 256 |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| [handoff_check] row-merged run run-row-merged | 196 / 196 | - |
| Not shown here | - | 444 / 442 |
| [handoff_check] row-lost run run-row-lost | - | 127 / 127 |
| **whole output** | **7277 / 7209** | **4895 / 4847** |

`hook prompt-context`

- old: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 362 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | ALPHA-NEXT owner decides merge | ALPHA-NEXT owner decides merge |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | - Principles (class=feature): | - Principles (class=feature): |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 10253, 'layered': 7043} | {'full': 6675, 'layered': 1503} |
| context layers, bytes | {'core': 1159, 'project': 1170, 'task': 4714, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | row-lost run |
| pass | fail | init | has | 1 other unmet handoff(s) |
| pass | fail | init | lacks | row-merged |
| pass | fail | init | lacks | row-other |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `planned`: Planned-next handoff, fresh startup

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 454 / 452 | 527 / 525 |
| PLANNED-NEXT ADOPTED | 137 / 133 | 137 / 133 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **4198 / 4162** | **1642 / 1630** |

`hook prompt-context`

- old: 375 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed cell=alpha-9). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~
- new: 401 bytes

~~~text
bee: no task is bound to this session (default record: alpha-feed) — `bee route` for new work.

bee: work is active and NO INTENT ANCHOR is stored (feature=alpha-feed cell=alpha-9). The objective lives only in this conversation — the first thing a compaction compresses. Write it down VERBATIM now: .bee/bin/bee intent set --request "<the user's VERBATIM request>" --acceptance "<what done means>"
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | pending handoff — surface it to the user and wait<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | HANDOFF present — present it to the user and WAIT. Never auto-resume. A new request starts its own task; this handoff is for a takeover of its feature. |
| next.standing, source | None, None | unverified, handoff |
| next.stored | None | ALPHA-NEXT owner decides merge |
| next.command | bee state handoff show --json | bee state handoff show --json |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7497, 'layered': 4287} | {'full': 6903, 'layered': 1731} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1834, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 228, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | PLANNED-NEXT ADOPTED |
| pass | pass | init | has | alpha-9 |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `broken`: The session is bound to a lane that is not there

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 454 / 452 | 514 / 512 |
| HANDOFF present | 226 / 222 | - |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 183 / 181 |
| Command surface not listed | 146 / 146 | - |
| Knowledge context | 260 / 256 | - |
| Project map | 492 / 488 | - |
| Orphaned scribing debt | 310 / 310 | - |
| Capture queue | 220 / 218 | - |
| Fix-at debt | 152 / 152 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 289 / 285 | - |
| Reclaimable worktree | 147 / 145 | - |
| Open discovery map | 60 / 58 | - |
| Critical patterns | 294 / 292 | - |
| Recent decisions | 130 / 126 | - |
| Everything above is already read | 207 / 205 | - |
| Handoff record | - | 121 / 119 |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **4287 / 4251** | **1613 / 1603** |

`hook prompt-context`

- old: 70 bytes

~~~text
bee: phase=swarming mode=standard
next: ALPHA-NEXT owner decides merge
~~~
- new: 101 bytes

~~~text
bee: broken lane binding: session is bound to lane "lost-lane", which is invalid, missing, or corrupt
~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 10], new [0, 0, 0, 10].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | broken lane binding: session is bound to lane "lost-lane", which is invalid, missing, or corrupt<br>pending handoff — surface it to the user and wait<br>capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run`<br>open discovery map slow-map — 1 frontier | broken lane binding: session is bound to lane "lost-lane", which is invalid, missing, or corrupt<br>open discovery map slow-map — 1 frontier |
| upkeep | none | capture queue: 1 pending stub(s) — run bee-capturing to drain it (decision c2a7bd4f item 2).<br>0 trigger(s) due, 1 awaiting confirmation<br>promote proposal unapplied: 1 feature(s) — old-feed (2 concept(s), docs/history/old-feed/promote-proposals.md)<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at <br>2 worktree(s) reclaimable — merged, clean, and idle past the age threshold: run `bee worktree prune --dry-run` |
| next.action | HANDOFF present — present it to the user and WAIT. Never auto-resume. | Invoke bee-hive. |
| next.standing, source | None, None | current, default |
| next.stored | None | None |
| next.command | None | None |
| principles | none | none |
| upkeep due kinds | knowledge | knowledge |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days<br>curator: 1 capture stub(s) wait in the queue<br>curator: 1 unapplied promote proposal(s)<br>curator: 2 capped cell(s) across 2 feature(s) have no scribing run; heaviest: old-feed (1 cell(s))<br>curator: 0 tighten, 1 add, 0 ready to loosen |
| context modes, bytes | {'full': 7497, 'layered': 4287} | {'full': 6798, 'layered': 1626} |
| context layers, bytes | {'core': 1283, 'project': 1170, 'task': 1834, 'reference': 3210} | {'core': 1255, 'project': 248, 'task': 123, 'reference': 3324, 'backlog': 1848} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | fail | init | has | broken lane binding |
| pass | fail | init | has | lost-lane |
| pass | pass | init | lacks | no task is bound |
| pass | fail | prompt | has | broken lane binding |
| pass | pass | orient | has | broken lane binding |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Case `worktree`: A session in a granted linked worktree, lanes in main

`hook session-init`

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 309 / 307 | 309 / 307 |
| Standard commands | 246 / 244 | 246 / 244 |
| Dispatch door | 470 / 468 | 241 / 239 |
| Command surface not listed | 146 / 146 | - |
| Project map | 107 / 105 | - |
| Fix-at debt | 152 / 152 | - |
| Everything above is already read | 207 / 205 | - |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **1649 / 1639** | **1343 / 1335** |

`hook prompt-context`

- old: 0 bytes

~~~text

~~~
- new: 0 bytes

~~~text

~~~

Exit codes of init, prompt, orient, upkeep: old [0, 0, 0, 0], new [0, 0, 0, 0].

| `orient --json`, `upkeep due --json`, `report context --json` | Old | New |
|---|---|---|
| blockers | 0 trigger(s) due, 1 awaiting confirmation<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at  | none |
| upkeep | none | 0 trigger(s) due, 1 awaiting confirmation<br>fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days — run `bee backlog fix-at  |
| next.action | GAMMA-NEXT draw the page | GAMMA-NEXT draw the page |
| next.standing, source | None, None | current, record |
| next.stored | None | None |
| next.command | None | None |
| principles | none | none |
| upkeep due kinds | none | none |
| upkeep info rows | none | fix-at: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days |
| context modes, bytes | {'full': 4859, 'layered': 1649} | {'full': 4554, 'layered': 1343} |
| context layers, bytes | {'core': 1138, 'project': 357, 'task': 154, 'reference': 3210} | {'core': 1095, 'project': 248, 'task': 0, 'reference': 3324, 'backlog': 0} |

| New | Old | Surface | Must | Text |
|---|---|---|---|---|
| pass | pass | init | has | Feature: gamma-feed |
| **FAIL** | fail | init | lacks | Route: not bound to this session |

| Old against new | Result |
|---|---|
| orient: old blockers = new blockers + upkeep | same |
| exit codes of orient and upkeep are the same | same |
| upkeep: the due kinds are the same | same |

## Real main checkout, `hook session-init`, no session_id

| Block | Old bytes / chars | New bytes / chars |
|---|---|---|
| head (version, doctrine, state) | 4230 / 4184 | 1129 / 1119 |
| HANDOFF present | 1259 / 1251 | - |
| Standard commands | 510 / 508 | 510 / 508 |
| Dispatch door | 641 / 639 | 183 / 181 |
| Knowledge context | 271 / 267 | - |
| Scribing debt | 220 / 218 | - |
| Orphaned scribing debt | 458 / 454 | - |
| Fix-at debt | 160 / 160 | - |
| Policy ladder | 152 / 152 | - |
| Unapplied promote proposal | 471 / 467 | - |
| Open discovery map | 180 / 176 | - |
| Omitted to fit the host limit | 228 / 220 | - |
| Everything above is already read | 207 / 205 | - |
| A turn that ends while work the leader handed ou | 348 / 344 | 348 / 344 |
| [handoff_check] bee-handoff-ca | 269 / 269 | - |
| Handoff record | - | 132 / 130 |
| Knowledge | - | 95 / 95 |
| Not shown here | - | 444 / 442 |
| **whole output** | **9632 / 9542** | **2853 / 2831** |

Median of 5 runs: old 3989 ms, new 159 ms.

`git status --porcelain` the same before and after: True. Session files the same before and after: True.

Full new text:

~~~text
## bee v2.146.0
- Onboarding: ok (bee 2.146.0)
Leader doctrine: read `.bee/LEADER.md`, then `LEADER.md` if it exists, before work that writes, dispatches, routes or answers a gate; a plain question (a SHA, a version, a state) needs neither file, only one lookup that the answer cites.
- State: no task is bound to this session (the default record is somebody else's: feature paseo-nested-worktree-cwd, phase planning).
- ⚡⚡ GATE BYPASS: FULL — the owner still answers one time on the scope of standard and high-risk work and gives the acceptance; tiny and small work runs with no stop. Secret-file reads and a review P1 finding still stop. This level changes nothing else. Turn off: bee-hive bypass off
  After the owner answered the scope, the agent does NOT stop for gates shape and execution — it records the recommended choice with bee gate --actor auto --reason, which writes the audit row itself, and continues. Reading a secret-shaped file and a review P1 finding still pause for the human.
- Route: not bound to this session — classify the task, then run `bee orient --class <c>` for its playbook and principles

- Handoff record: pause, feature scoped-leader-context, written 2027-01-01 — `.bee/bin/bee state handoff show`; never auto-resume.

### Standard commands (host project)
- test: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings,PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" bash scripts/own-profile.sh cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml` — DEV runs quick checks only; the affected tests run once per feature, as `bee test --affected --base <ref>` before `bee worktree merge`; a cell verify adds a filter

### Dispatch door
- Dispatch has one door: `.bee/bin/bee dispatch prepare --runtime claude --kind cell|gather|reviewer|advisor [--role <name>] --json` — run exactly what it returns.

- Knowledge: `.bee/bin/bee knowledge search --text "<symptom>"` before you re-derive something.

- Not shown here (run with `.bee/bin/bee`): project debt `upkeep due`, reclaimable worktrees `worktree prune --dry-run`, discovery maps `discovery list`, PBI counts `backlog counts`, recent decisions `decisions active`, critical patterns and project map docs/knowledge/index.md, command surface `--help --names`.
Everything above is already read — do not re-fetch it. Run `.bee/bin/bee orient` when you route work (claim, plan, change phase).

- A turn that ends while work the leader handed out still runs — a dispatched worker, a background job, a waggledance run — marks that wait before it ends when the `waggledance` CLI is on PATH: `waggledance hold --why "<what it waits for>"`. When that work reports, mail the result (`waggledance mail send`) or run `waggledance hold --release`.
~~~

## Full session-init text of the two smallest cases of the Test matrix

### `worker`, old program

~~~text
You are a bee peer. Do the one job in your brief, prove it, hand it back.

- Work only in the files and scope the brief grants. If a guard refuses an action, stop and report the refusal.
- Never read or print secret-shaped files.
- Never edit .bee state by hand. Run only the bee commands the brief names.
- Write no code comments, because this project keeps the why in docs/knowledge or the decision log, where it does not go stale beside the code. Three exceptions: a #! line, a SAFETY: line, a license header at the top of a file. A comment that a tool reads (a lint, type, build or format directive) is also allowed.
- Never start agents or workflows.
- Read AGENTS.md first: it holds the short rules of this project.
- Do not read CLAUDE.md, .bee/LEADER.md or bee process docs. The brief is complete. If something is missing, report what is missing.
- Run the brief's verify command and report its real output. Never write done or green without it.
- End with the brief's finish command, exactly as written.

~~~

### `worker`, new program

~~~text
You are a bee peer. Do the one job in your brief, prove it, hand it back.

- Work only in the files and scope the brief grants. If a guard refuses an action, stop and report the refusal.
- Never read or print secret-shaped files.
- Never edit .bee state by hand. Run only the bee commands the brief names.
- Write no code comments, because this project keeps the why in docs/knowledge or the decision log, where it does not go stale beside the code. Three exceptions: a #! line, a SAFETY: line, a license header at the top of a file. A comment that a tool reads (a lint, type, build or format directive) is also allowed.
- Never start agents or workflows.
- Read AGENTS.md first: it holds the short rules of this project.
- Do not read CLAUDE.md, .bee/LEADER.md or bee process docs. The brief is complete. If something is missing, report what is missing.
- Run the brief's verify command and report its real output. Never write done or green without it.
- End with the brief's finish command, exactly as written.

~~~

### `sha`, old program

~~~text
## bee v2.146.0
- Onboarding: ok (bee 2.146.0)
Leader doctrine: read .bee/LEADER.md in full now, then LEADER.md if it exists; open a .bee/playbooks/ file only when its read-when line matches.
- Phase: swarming | Mode: standard | Feature: alpha-feed
- Gates: context: approved | shape: approved | execution: approved | uat: pending
- Route: not bound to this session — classify the task, then run `bee orient --class <c>` for its playbook and principles

### HANDOFF present — present it and WAIT — never auto-resume
- Phase: swarming | Feature: alpha-feed | Mode: standard
- Saved next action: ALPHA-HANDOFF resume the slice
- Key files: src/alpha-feed.txt
- Tree: branch main

### Standard commands (host project)
- start: `make start`
- test: `make test` — DEV runs quick checks only; the affected tests run once per feature, as `bee test --affected --base <ref>` before `bee worktree merge`; a cell verify adds a filter

### Dispatch door
- Every subagent/worker dispatch starts with `.bee/bin/bee dispatch prepare --runtime claude --kind cell|gather|reviewer|advisor [--role <name>] --json` — run the exact tool+payload it returns; never hand-pick subagent_type, model, or a [bee-tier] marker.
- sonnet (native): generation, code
- haiku (native): read, extraction
- opus (native): review, test
- open set: any name team.claude configures is legal; one nothing configures refuses by name.

- Command surface not listed (preamble layer `reference` is off): `bee <verb> --help --brief` shows a verb's flags, `bee route` classifies a task.

### Knowledge context — load it before code
- `.bee/bin/bee knowledge context --work alpha-feed --budget 20000` (anchor: ledger)
- Run it and read the manifest's files before touching code — the feature's curated context; it replaces scanning docs/history.

### Project map
- Knowledge bundle: docs/knowledge/ (index: docs/knowledge/index.md) — read the bundle before the code
- Bundle holds: 0 area(s), 2 concept(s) (docs/specs/ is the read-only compatibility surface)
- Hit a symptom mid-flow (error text, odd behavior, an unfamiliar mechanism)? Pull it: `bee knowledge search --text "<symptom>"`.
- knowledge: 0 confirmed, 0 suspect, 0 moved, 0 orphan, 1 unverified — suspect first: bee knowledge check
- PBI: 0 done / 0 in-flight / 1 proposed

### Orphaned scribing debt: 2 cell(s) across 2 feature(s)
- Heaviest: beta-feed (1 cell(s)); old-feed (1 cell(s)). Capped with no scribing sync ever recorded for their feature; run bee-capturing for one, then `bee state scribing-run --feature <feature> --areas "<a,b>" --next-action "<n>"` to stamp the repair.

### Capture queue: 1 stub(s) pending flush
- Settlements were stubbed mid-flow (decision 0017) — offer the flush now before new work: bee-capturing drains the queue oldest-first and merges each stub into its area spec.

### Fix-at debt: 2 open (check 1, architecture 1, rejudge 0; 0 recurred), oldest 9 days
- next: bee backlog fix-at next, then bee backlog fix-at promote

### Policy ladder: 0 tighten, 1 add, 0 ready to loosen
- next: bee policy report, then bee policy apply --tighten; a loosen step needs the owner's words

### Unapplied promote proposal(s): 1 — newest: docs/history/old-feed/promote-proposals.md — review the proposal, then apply what belongs to docs/knowledge/ or record why not. After you apply or decide to skip the proposals: bee deferred-queue complete --kind promote --feature old-feed

### Reclaimable worktree(s): 2
- Merged, clean, and idle past the age threshold — run `bee worktree prune --dry-run` to see what it would remove.

### Open discovery map(s): slow-map — 1 frontier ticket(s)

### Critical patterns (digest)
- 1 critical pattern(s) in the bundle — ranked by relevance to "alpha-feed" (0 row(s) dropped: target file missing), the 1 most relevant below; full list: docs/knowledge/index.md ("Critical patterns").
- [Never trust the clock](docs/knowledge/patterns/clock.md)

### Recent decisions
- «OLD-DECISION number 3» (2026-12-29T23:20:36.000Z)
- «OLD-DECISION number 4» (2026-12-28T23:20:36.000Z)

Everything above is already read — do not re-fetch it. Run `.bee/bin/bee orient` when you route work (claim, plan, change phase); run `.bee/bin/bee status --json` only for detail this block does not carry.
~~~

### `sha`, new program

~~~text
## bee v2.146.0
- Onboarding: ok (bee 2.146.0)
Leader doctrine: read `.bee/LEADER.md`, then `LEADER.md` if it exists, before work that writes, dispatches, routes or answers a gate; a plain question (a SHA, a version, a state) needs neither file, only one lookup that the answer cites.
- State: no task is bound to this session (the default record is somebody else's: feature alpha-feed, phase swarming).
- Route: not bound to this session — classify the task, then run `bee orient --class <c>` for its playbook and principles

- Handoff record: pause, feature alpha-feed, written 2026-12-31 — `.bee/bin/bee state handoff show`; never auto-resume.

### Standard commands (host project)
- start: `make start`
- test: `make test` — DEV runs quick checks only; the affected tests run once per feature, as `bee test --affected --base <ref>` before `bee worktree merge`; a cell verify adds a filter

### Dispatch door
- Dispatch has one door: `.bee/bin/bee dispatch prepare --runtime claude --kind cell|gather|reviewer|advisor [--role <name>] --json` — run exactly what it returns.

- Knowledge: `.bee/bin/bee knowledge search --text "<symptom>"` before you re-derive something.

- Not shown here (run with `.bee/bin/bee`): project debt `upkeep due`, reclaimable worktrees `worktree prune --dry-run`, discovery maps `discovery list`, PBI counts `backlog counts`, recent decisions `decisions active`, critical patterns and project map docs/knowledge/index.md, command surface `--help --names`.
Everything above is already read — do not re-fetch it. Run `.bee/bin/bee orient` when you route work (claim, plan, change phase).
~~~
