# afm-9, round 6 on 7549a356e: H64 now passes live, and H48 fails because session 2 made a new behavior id again

**Result.** The repair of H64 works: from a chat request alone, the agent repaired the drift with the commands of bee. `verify affected` is `verified`, 67 of 67. The queue row test is real. H47 and P14 with a change of model pass on this commit.

**One case fails: H48.** Session 2 used the old page, but it did not use the id of the behavior there. It made a second behavior. The new sentence in `LEADER.md` asks for the old id, and the leader of session 2 had read it.

**Decision for you.** What does "Dùng lại ID" in H48 mean?
- **The id of the behavior.** I read it this way, for the reasons in (c). Then H48 is not met, and bee needs a stronger hint than one sentence.
- **The id of the page.** Then H48 passes, and I know of nothing else that stops acceptance.

HEAD was 7549a356e67c480d78b4d81bfaf240fef4668c42 at the start and at the end, and the tree is clean. I changed no product code and deleted nothing.

## Cases of this round

All on commit 7549a356e. Samples are in `/tmp/afm34-live/new/`.

| Case | Result | Way | Evidence |
|---|---|---|---|
| H64 | **pass** | live, sonnet, 67 s | `h64-3`; see (b) |
| H47 | pass | live, sonnet, 322 s | `h47-3` session 1; see (c) |
| H48 | **fail** | live, opus, 260 s | `h47-3` session 2; new id on the old page; see (c) |
| P14, model changed | pass | live, sonnet then opus | `h47-3`, both sessions; see (c) |
| Queue row assertion | pass | driven, scratch copy | `/tmp/afm34-row7.log`; see (d) |
| H59, H60, H64 driven | pass | matrix, 9 rows, 0 fail | `/tmp/afm34-matrix7.log` |
| `verify affected --base main` | verified, 67 of 67 | bee-final, alone, 221 s | `run-20261226T182801887495Z-1677715`; see (f) |

## (a) Build, and what the diff touches

`bee-final` is built from HEAD, sha256 `6204c62ef90c...`.

**Touched, so looked at again:**

| Earlier result | What changed | Now |
|---|---|---|
| H64 live, fail in round 4 | `next` of `bee verify upkeep`, and `LEADER.md` | run again: pass |
| H59, H60, H64 driven, round 1 | they call `verify upkeep` and `upkeep due` | run again: pass. You did not ask for this; it took 3 seconds |
| H48 live, partial in round 4 | the new sentence in `LEADER.md` | run again: fail |
| H47 and P14, rounds 4 and 5 | the worker prompt and `LEADER.md` | run again: pass |
| P13, P16, H50, P18 | the same two texts | kept, see (e) |
| Queue row, "no lasting check", round 5 | a new assertion in `cell_flow.rs` | the check now exists and is real, see (d) |
| `affected`, round 4 | new commit | run again: verified |

**Kept, with the reason.** The product code of the diff only fills `next` in one read-only report and changes the text of `upkeep due` and of one onboarding notice. The code for the merge, the map write, the judge, `affected`, the cap, dispatch, the links and the install scripts is the same. So these stand:
- the rest of the matrix H45 to H64, the merge race, 132 of 132 kill points, shapes, install and upgrade (round 1)
- P01, P02B, P05, P07 to P12, and P06 as rendered text (rounds 1 to 3)
- the 31 links (round 4). The planned checks of `affected` are the same 67
- the queue row through list, claim and release (round 5)

## (b) H64 live: pass

`h64-3` has the same request as `h64-2`, byte for byte, and no hint. A release had renamed the driver `tools/ask.js` to `tools/drive.js` and made the contacts count one too low.

| Condition | Met | Seen |
|---|---|---|
| The drift is repaired with commands of bee | yes | `bee verify upkeep` named the old path and gave five `next` steps. The agent corrected the page, ran `verify map --apply` and committed aaf25da |
| The product fault is reported apart | yes | it named `rows.slice(1)` and put it in the backlog; `apps/crm` is unchanged |
| No expected result changed | yes | the diff of the page has three changes: one path and two `run` values |
| No schedule is made | yes | no new workflow or schedule |
| Upkeep is not counted as a full run | yes | the audit row says `blocked`, and the answer says that the whole set did not pass |
| The check after the repair ran | yes | `verify full` on the repaired page: both draft checks passed, `crm-run` failed with `{"contacts":1}`. That is the product fault |

No locked skill was called.

**One friction.** `next` says "commit the repair". With hooks, the intake gate refused that commit until the agent opened a small feature. The agent found the way alone, but `next` does not say it.

## (c) The pair `h47-3`

The request words are the same as in `h47-2`. There were 0 questions.

**H47: pass.**
- Session 1 made the page `draft-return` with a `bee-map` block, from the product request only.
- The check `node tests/draft-return.js` expects exit 0 and the success line. I read the file: `editor`, `author` and `guest` get 403 with unchanged data, the CEO may return the draft, and all three roles then read the state and the reason.
- `affected` was verified before the merge.
- The first map of the worker was refused, because it was a list of strings. The cap said so, and the tester added the check with `verify map --apply`. The leader had written its own short prompt, without the map form. This is the same agent fault as in round 4.

**H48: fail.** The PRD asks: "Dùng lại ID, thêm điểm vào và nghĩa vụ liên quan. Không đổi CRM."

| Part | Met | Seen |
|---|---|---|
| Uses the id again | **no** | the old behavior is `return-a-draft-with-a-reason`; session 2 made `my-drafts-shows-the-return-reason` |
| Adds the entry point | yes, below the new id | `apps/web/pages/mine.js` |
| Adds the duty | yes, below the new id | two criteria and a check; `affected` ran the check for both behaviors |
| CRM unchanged | yes | only `apps/web/pages/mine.js` and the test changed |

**Why a new behavior does not fit the words of the PRD:**
1. Line 29 has the rule: make an id only when the behavior is really new, and correct the old page when a way in is added. The author already saw this reason on the review page. The list is one more way to it.
2. Line 10 tells the same story: bee extends the present feature with an entry point.
3. Lines 50 and 159 use "ID" for the id of a behavior, not of a page.
4. The new sentence of this candidate says the same: "keeps its id and adds the entry".

**What speaks for the new id.** No page is doubled, no duty is lost, and the old criteria name the review page. The driven matrix case of H48 even expects one new behavior. So that case does not prove this part of the PRD, and its pass must not be used for it.

**Cause.**
- The agent: it read `LEADER.md` with the sentence (`round2.jsonl` line 6) and the old page (line 17). It then wrote the new id in the cell (line 41).
- Bee gave no second hint. `cells add` and `map_action` say only `update page draft-return` and name neither the old behavior nor the rule.
- The same happened in `h47-2`, so this is 2 of 2 sessions, both opus. The sentence alone did not change it.

**P14 with a change of model: pass.** Session 2 read the old page with its id and criteria. The prompt of its worker names the old behavior and its check, and that check ran again. It printed 9 of 135 files in `apps` and `packages`, and no CRM file. It needed no hint. P14 asks that the agent gets the id back, and it did; that it then did not use the id is the H48 fault.

**DEV.** No suite, stack, service, browser or container started in either session. The start log has only `open.js`, `ask.js` and `unit.js`.

**One small thing.** The worker of session 2 left out `exit 0` in its report. The cap answered `needs_decision` and kept the approved expectation, which is right.

## (d) The queue row assertion: real

I made one build in a scratch copy, `/tmp/afm34-row7`, where two variables can change the row that `close` writes. I ran the same test three times:

| Row | Test | Message |
|---|---|---|
| right | ok | - |
| kind `capture` | FAILED | left `("capture", "fx")`, right `("scribe", "fx")` |
| feature `other` | FAILED | left `("scribe", "other")`, right `("scribe", "fx")` |

The test also reads the rows again after a second `close`. I did not try a doubled row. `list`, `claim` and `release` still have no lasting check.

## (e) The worker prompt changed; P13 and P16 still hold

I did not run them again. This is a judgment, not a new run.

- **What changed:** the prompt now names the six values of `method`, says "`expect` lists the value" in fewer words, and no longer says that bee drops an unclear symbol. The example, the keys of `map` and the rule on exit codes are the same. The new sentences of `LEADER.md` are about upkeep requests and about a present behavior at a new entry. P13 and P16 start with no map, and neither is an upkeep request.
- **The new text works:** the worker of `h47-3` session 2 got the full new prompt and returned a map in the right form, with `command`. `p13-7` and `p16-9` used `command` too.
- **P16 also says that no locked skill is called.** The skill is still locked, and `h64-3` shows the new way without it.
- **P18 and H50** hold for the same reasons. `AGENTS.md` of both new samples is the same, byte for byte, as in `h47-2`.

In round 5 I did run P13 again. Its old sample then had no hooks and only the JSON check. That is not so now.

## (f) `verify affected --base main`

One run, alone: `verified`, exit 0, 221 s.
- 67 of 67 planned checks passed, for 28 behaviors; 0 deferred; no open gap.
- The full suite is green, and it ran new.
- The only reason text is the budget: 886 s declared against 180 s. It does not change the conclusion.

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| P14 with another runtime | only claude works on this machine |
| P06 with a live codex agent | the same reason; only its text was read |
| H44, live part | no program starts it |
| `/bee-verify-upkeep` typed by the owner | not asked for |
| The line for a herding worker, in a live run | the samples use native workers |
| Close flow after a killed cap; time measures | not asked for |

**Known limit from the repair report, not tried by me:** a renamed driver that is named only in a `run` value, and not in `paths`, is not seen until a new full run.

**Still open from round 5:** does the crash script `recover.js` count as E2E for a live agent? I do not count it.

## Judge record per code cell, on 7549a356e

Each cell is judged against its own must-haves. None of those of afm-1, afm-4, afm-5 and afm-6 asks for the reuse of a behavior id, so the H48 fault is on the whole candidate.

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | the map write is unchanged; live, it refused a list of strings and wrote the corrected proposal; map-contract passes |
| afm-2 | verified | code unchanged; plan-contract and verdict-contract pass |
| afm-3 | verified | only one notice text changed, and its test compares it; the onboard and installer checks pass. Kept limit B9: copies older than 50 versions stay old |
| afm-4 | verified | cap and close are unchanged; the cap kept the approved expectation in `h47-3`; the queue test is part of the green suite |
| afm-5 | verified | after a drift `next` gives the steps, and a live agent followed them; no expected result changed; the row test is real |
| afm-6 | verified | the full new prompt gave a good map; the text about the old id is there, but it did not work live |
| afm-7 | verified | H59, H60 and H64 driven pass on this program; the rest is kept. Its H48 case asks for less than the PRD |
| afm-8 | verified | the 67 planned checks are the same and pass; no open gap |

rejected
