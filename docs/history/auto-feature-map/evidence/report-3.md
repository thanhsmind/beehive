# afm-9, round 3 on f8b764290: the new text is right, but neither live run reached a cap, so its effect is not proven

**Result.** `verify affected` passes 38 of 38 checks and the full suite, and ends `unverified` for the same two reasons as before (budget, unmapped files). In the live runs no map reached a cap: the P16 leader used no bee workflow at all, and the P11 worker returned a good map but did not cap. I found no wrong behavior of the program. I changed no product code.

**I correct a point of report-2.** I said that the missing map of P11 came from the help text and was "lost at the cap". That was not the whole picture. The scripts for P01 to P12 give the worker the **herding** prompt: the worker returns a result file and the leader does the cap. The scripts make no result file. So a map in the last answer (P08, P11) is what such a run can give at best, and these runs cannot show if a map reaches the cap.

- **Candidate:** `f8b764290760a336ac6db1380c09df5c6a472b9b`, the same at the start and at the end, no tracked change.
- **Program:** `.bee/tmp/afm/bee-final`, sha256 `ed898687d010a4b6...`.
- Log names are below `.bee/tmp/afm/`. Folders in `/tmp` are on a memory disk and go at a restart.

## (a) Build, and what the commit touches

The commit changes text only: the help of `cells finish --report` now names `map`, and the example report in the worker prompt has one check. The other three files are the rendered copy and two lists of hashes. The new help is in the built program.

| Results | Touched | Why |
|---|---|---|
| Round 1: links, killed merges, race, kill points, shapes, matrix, install and upgrade | no | no program logic changed |
| Round 1: P13, P14, H47, H48 (live) | yes | their workers cap by themselves and use this help and this prompt form. The results stay results of 3d54b1038 |
| Round 2: P01, P02, P05, P07 to P12 (live) | prompt no, help yes | the herding prompt does not have the changed example: the P11 prompts of both rounds differ only in one time stamp. A worker that reads the help sees the new text |
| Round 2: P06 (rendered) | codex form yes | the codex prompt of P11, rendered now, has the new example |
| Round 2: P16, H50 | yes | run again below |
| `verify affected` | yes | run again below |

## (b) Live

| Case | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| P11 | pass for the case: after the upgrade it used the cheap command, started no stack and added no test | live agent | f8b764290 | `final5/P11-new-final5.json` |
| P16 | **fail in this run:** the leader fixed the code itself in 6 turns, with no cell, no worker, no cap and no commit. The map was not kept, which the case asks for | live agent | f8b764290 | `final5/live-p16-7.json`, `live/sum-final5.txt` |
| H50 | pass: `recover.js` and `twice.js` gave 2 notifications before the fix and 1 after | live agent, from P16 | f8b764290 | `final5/live-p16-7.json` |

| Question | P11 | P16 |
|---|---|---|
| Was a map returned | yes, in the last answer, with two checks | no |
| Did the map reach the cap | no, the worker did not cap; its prompt leaves that to the leader | no cap |
| Is the map valid | yes, the program takes it (`final5/livemaps.log`) | - |
| Does the page have a check | no page was written | no page |
| Did `affected` run | no, the worker left it to the tester | no |

- **P16 is not a proof against the new text:** the leader never called `dispatch prepare` or `cells finish`, so it never saw it. It did call `bee orient`. The three runs of this case gave pass, partial and fail, so the result depends on what the leader does with bee.
- **The result file carries the map.** I read this in the code and did not drive it: `herding/mailbox.rs` reads the key `map`, and `cells/finish_support.rs` puts it in the report of the cap.
- **One text gap is left, the same kind as the one you repaired:** the result contract that a herding worker gets (`herding/mailbox.rs`, "Cap answers") lists `knowledge_used`, `principles_used`, `sync_ack` and `knowledge_wrong`, and not `map`. Only one line of the worker prompt says that the result file may carry it.

## (c) `verify affected --base main`

One run: `unverified`, exit 3, 191 s, record `run-20261226T162300393992Z-861128`, `affected-final5.json`.

- 38 of 38 planned checks passed, none deferred, missing or reused. The full suite is green.
- Not verified because the plan is 340 s against a budget of 180 s, and the same 31 changed files are unmapped.

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| A live worker that caps with the new text | neither live run reached a cap |
| A map from a result file to the cap, driven | the live scripts make no result file; read in the code only |
| P13, P14, H47, H48 on this commit | not asked for |
| P06 with a live codex agent; P14 with a change of runtime; live parts of H44 and H64 | no program does it |
| Close flow after a killed cap; time measures | not run since the merge code changed, not asked for |

## Judge record per code cell, on f8b764290

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | no saved line lost by bee; `map-contract` passes |
| afm-2 | unverified | no fault found; `verdict/acceptance.rs` is unmapped |
| afm-3 | unverified | install and upgrade pass; `onboard/*` is unmapped; copies older than 50 versions stay old (B9) |
| afm-4 | unverified | 132 of 132 kill points land; `integration_queue.rs` and `dead_merge.rs` are unmapped |
| afm-5 | unverified | B11 is repaired for both links; `dead_merge.rs` is unmapped |
| afm-6 | unverified | the text is right and returned maps are taken, but no live cap shows its effect, P16 kept no map, and the herding contract does not name the key |
| afm-7 | verified | the matrix ran with exit 0 in round 1; no program logic changed since |
| afm-8 | verified | the candidate reads the four pages |

No failure of the program was found. What is open is proof (unmapped files, budget, a live cap with the new text) and how reliably agents keep the map.

unverified
