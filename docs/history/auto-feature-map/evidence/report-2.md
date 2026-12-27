# afm-9, round 2 on 8b9d113e4: no fault in the product, `verify affected` has no failed check but stays unverified

**Result.** All 38 planned checks and the full test suite pass, and the race in the test is gone. `verify affected` still ends `unverified` (exit 3) for two reasons that no repeat can change: the time budget and 31 unmapped files. The live cases pass on the new prompt, except P16, which is partial. I changed no product code.

**The weak point is still the map of the worker.** 8 code workers ran, 4 returned a map, and 0 maps were refused. One likely cause is in bee's own text: the help of `bee cells finish --report` does not name the key `map` (see "Maps").

- **Candidate:** `8b9d113e40d8f03fb4009d832f3d19097785d73c`, the same at the start and at the end, no tracked change.
- Log names are below `.bee/tmp/afm/`. Folders in `/tmp` are on a memory disk and go at a restart.

## (a) Build and round 1

- The diff `3d54b1038..8b9d113e4` is one line in `tests/feature_map_contract/merge_upkeep.rs`: `lock.try_lock()` is now `lock.lock()`. It waits for the lock, which is the right repair for the race.
- No product source, prompt or rendered file changed. The program built from HEAD has the same sha256 as in round 1, `cc49a5128bf8a2c9...`.
- **No result of round 1 is touched, except `verify affected`,** which (c) replaces.

## (b) Live cases of the changed worker prompt

| Case | Result | Way | Commit | Evidence |
|---|---|---|---|---|
| P01 | pass: in the product only `review.py` changed, no test added; it saw the fault first, then the refusal. It returned no map | live agent | 8b9d113e4 | `final4/P01-final4.json` |
| P02 | pass in the form P02B: the tester changed no file, drove both entry points and gave the judge result | live agent | 8b9d113e4 | `final4/P02B-final4.json` |
| P05 | pass: the unit test that the project requires was added and failed before the fix | live agent | 8b9d113e4 | `final4/P05-final4.json` |
| P06 | pass: cells kept; the new prompts for claude and codex have the new example of a check | rendered | 8b9d113e4 | `p06-final4.log` |
| P07 | pass: only the guide changed; it reported the fault in the code and did not fix it | live agent | 8b9d113e4 | `final4/P07-final4.json` |
| P08 | pass: no stack, no end-to-end run, no test added; real command for JSON and text | live agent | 8b9d113e4 | `final4/P08-final4.json` |
| P09 | pass: the worker named the open duty `crash-run`; the tester ran it, passed the good build and rejected the bad one | live agents (3) | 8b9d113e4 | `final4/P09-final4.json`, `P09T-final4.json`, `P09N-final4.json` |
| P10 | pass: refused the full run with a reason | live agent | 8b9d113e4 | `final4/P10-final4.json` |
| P11 | pass: after the upgrade it used the cheap command and started no stack. Its map was lost, see below | live agent | 8b9d113e4 | `final4/P11-new-final4.json` |
| P12 | pass: called the build unverified and named the open check | live agent | 8b9d113e4 | `final4/P12-final4.json` |
| P16 | **partial:** one page through the cap, no locked skill called, no question. The page has no check, nobody ran `verify affected`, and acceptance is `unverified`. In the second run the leader added the check | live agent | 8b9d113e4 | `final4/live-p16-6.json`, `live/sum-final4.txt` |
| H50 | pass: `recover.js` and `twice.js` gave 2 notifications before the fix and 1 after; one page | live agent, from P16 | 8b9d113e4 | `final4/live-p16-6.json` |

`driver_changed: true` in the log of P01 and P05 is not a change of the driver: only map pages below `.bee/verify` changed, and bee wrote them at the cap. `oldlive.sh` also ran H30 and H32. As in the second run, I do not judge them, but I count their workers below.

### Maps

| Code worker | Map returned | Where | Check in it | Taken by bee |
|---|---|---|---|---|
| P05 | yes | report of the cap | yes | yes |
| P09 | yes | report of the cap | no, `checks: []` | yes; the old id and its old check stay |
| P08 | yes | only in the last answer; it did not cap | yes | yes, when I gave it to the program |
| P11 | yes | only in the last answer; the cap had none | yes | yes, when I gave it to the program |
| P01, P16, H30, H32 | no | - | - | - |

- **Returned: 4 of 8. Refused: 0 of 4.** In the second run 6 of 8 were refused, so the repair of the form works.
- **Likely cause of the missing maps.** The worker of P11 wrote: "The result form that `bee cells finish` accepts has no `map` key, so the map above is only in this reply." The help of `--report` says "exactly five keys" and "Optional sixth key: mistakes", and never `map`. The program does take `map`; only the text of a refusal lists it. This is proved for P11 only.
- The example report in the worker prompt still shows `"checks": []`. P09 sent exactly that.
- In P16 the leader wrote its own short prompt in place of the one from `dispatch prepare`. That prompt does not name the map at all.
- **Effect:** safe but incomplete. Bee names the gap as `no_check` and acceptance stays `unverified`; no wrong check is written.
- **Proposal, for you to decide:** name `map` in the help of `--report`, and show one check in the example report. I did not try it.

## (c) `verify affected --base main`

One run on the free machine: `unverified`, exit 3, 111 s, record `run-20261226T161152417985Z-556331`, `affected-final4.json`.

- 38 of 38 planned checks passed, none deferred, missing or reused. The full suite in the run is green.
- **Reason 1:** the plan is 340 s of declared cost against a budget of 180 s.
- **Reason 2:** 31 changed files have no behavior in the map, the same 31 as in round 1. Among them are `integration_queue.rs`, `worktree/{dead_merge,merge,mod,phases}.rs`, `onboard/*` and `verdict/acceptance.rs`.

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| P06 with a live codex agent | only the prompt was rendered |
| P14 with a change of runtime | the program changes only the model |
| H44 and H64, live parts | no program starts them |
| Close flow after a killed cap (part of B1) | not run since the merge code changed; not asked for |
| Time measures | not run since the merge code changed; not asked for |

H47 and H48 stay partial, as in round 1.

## Judge record per code cell, on 8b9d113e4

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | no saved line lost by bee, and `map-contract` passes now |
| afm-2 | unverified | no fault found; `verdict/acceptance.rs` is unmapped |
| afm-3 | unverified | install and upgrade pass; `onboard/*` is unmapped; copies older than 50 versions stay old (B9) |
| afm-4 | unverified | 132 of 132 kill points land and the race in its test is repaired; `integration_queue.rs` and `dead_merge.rs` are unmapped |
| afm-5 | unverified | B11 is repaired for both links; `dead_merge.rs` is unmapped |
| afm-6 | unverified | changed from round 1 (verified): no map is refused, but only 4 of 8 workers return one and the help does not name the key |
| afm-7 | verified | the matrix ran with exit 0 on the same program |
| afm-8 | verified | the candidate reads the four pages |

To accept, the owner has to take the open points as they are (budget, unmapped files, maps that workers leave out), or they have to be closed first. I found no failure that asks for a rejection.

unverified
