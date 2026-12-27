# afm-9, round 8 on 7cb99efae: H47, H48 and P14 pass live, and nothing that I know of stops acceptance

**Result.** The page of the live pair has checks for the rights, and they work. On the finished page, author and editor are refused and the CEO is allowed. In a copy where I gave both roles the right, the two checks fail and bee says `rejected`. The matrix cases pass, and `verify affected` is `verified`, 67 of 67.

**Read this with care:** H47 passes on this commit, but not because of the new hint. In session 1 no check was on the page at the cap, so the older rule for a page with no check did the work. The new hint appeared in session 2, and there the leader added a check for each new criterion.

HEAD was 7cb99efae30db5e86dff9de2b2ed989398a45796 at the start and at the end, and the tree is clean. I changed no product code and deleted nothing.

## Cases of this round

All on commit 7cb99efae.

| Case | Result | Way | Evidence |
|---|---|---|---|
| H47 | **pass** | live, sonnet, 239 s | `/tmp/afm34-live/new/h47-5` session 1; see (b) |
| Rights check by hand, then with a broken right | pass | by script, `right8.py` | c2 and c3 pass on the page and fail in `h47-5/broken-copy`; see (b) |
| H48 | **pass** | live, opus, 269 s | `h47-5` session 2; see (b) |
| P14, model changed | pass | live, sonnet then opus | `h47-5`, both sessions; see (b) |
| H47 driven, two new rows | pass, 56 of 56 checks | matrix | `/tmp/afm34-matrix9/run-020741-pg1u68k1/cases/H47-web_api` |
| H48 driven | pass, 36 of 36 checks | matrix | the same run, `H48-web_api` |
| `verify affected --base main` | verified, 67 of 67 | bee-final, alone, 221 s | `run-20261226T190755357224Z-2341367` |

## What the owner must know before a UAT

`verified` means that each check on the map passed. Bee now counts: when a behavior has fewer checks than criteria, it names the criteria at the cap and in `next`. It cannot tell if a check really shows its criterion. So with three criteria and three checks bee says nothing, even if two of the checks show the same thing. In a UAT, read the criteria on the page and look for the check that shows each one, above all for a refused right. To try it, ask for the draft feature, open the page in `.bee/verify/verify-app/features/`, run its rights check, then let an editor return a draft in a test copy: `bee verify affected` must say `rejected`. Three more things. The line about the budget (886 s against 180 s) is only a note. A chat request for upkeep works through `bee verify upkeep`, and the skill `bee-verify-upkeep` stays locked. Only claude was tried live; no other runtime works on this machine. The live results are single sessions with an agent, so a session can still go another way: of the four live pairs with hooks, three had the rights check on the page, and the one without it came before this repair.

## (a) Build, and what the diff touches

`bee-final` is built from HEAD, sha256 `3040a528a355...`. The diff adds the hint `few checks:` at the cap, the same hint in `next` of the verify commands, and a contract text. It changes no conclusion.

| Earlier result | Now |
|---|---|
| H47 live, fail in round 7 | run again: pass |
| H48 and P14 live | same pair, run again: pass |
| H47 and H48 driven | run again: pass, with new rows for H47 |
| `affected` | run again: verified, the same 67 checks |

**Kept, with the reason.** The new code reads the pages and adds text; it writes nothing. The code for the merge, the map write, the judge, close, upkeep, onboarding, the install scripts and all role texts is the same. So these stand:
- H64 live, H59, H60 and H64 driven, and the queue row assertion (round 6)
- H51 driven (round 7)
- P13, P16, H50 and P18 (rounds 4 and 5): the cap can now print one more line, and no result of them depends on it
- the rest of the matrix, the merge race, 132 of 132 kill points, shapes, install and upgrade (round 1)
- P01, P02B, P05, P07 to P12, and P06 as rendered text (rounds 1 to 3)
- the 31 links (round 4) and list, claim and release of the queue (round 5)

The cap and `verify affected` did change. Their contract tests are in the full suite, and it is green.

## (b) The pair `h47-5`

The request words are the same as in `h47-4`, byte for byte. There were 0 questions.

**H47: pass.** Session 1 made the page `draft-return` with one behavior, three criteria and four checks. By hand on the finished page, and then in a copy where `rules.js` lets author and editor return a draft:

| Check | Shows | Finished page | Broken copy |
|---|---|---|---|
| c1 `ask.js ceo:return:ly-do author:read` | the CEO may return, and the author reads the reason | pass, 200 | pass |
| c2 `ask.js author:return:x` | the author is refused | pass, 403 | **fail**, 200 |
| c3 `ask.js editor:return:x` | the editor is refused | pass, 403 | **fail**, 200 |

In the copy, `bee verify affected` ends with exit 1: `rejected`, c2 and c3 failed, the other five passed.

**How the checks came to the page** (`round1.jsonl`):
1. The leader again wrote its own short prompts, and the worker returned no map.
2. The tester ran `affected`: `unverified`, open gap `no_check` (line 159).
3. The leader said that the new feature had no recorded check, and wrote four checks with `verify map --apply` (lines 194 and 200).
4. `affected` was then verified, 4 of 4, before the merge (line 203).

So the new hint was not needed here. It is for the case of round 7, where one check was already on the page. The driven row in (c) shows that case.

**H48: pass.**

| Part | Seen |
|---|---|
| Uses the id again | one behavior on the page, the id of session 1. The agent first gave no id, and bee would have made a new one. It saw the hint in `cells add` (line 60) and used the command before the dispatch (line 65) |
| Adds the entry point | `apps/web/pages/mine.js`, below that id |
| Adds the duty | two new criteria and three checks, c5 to c7; the old criteria and checks stay |
| CRM unchanged | the only product file that changed is `apps/web/pages/mine.js` |
| Proof | `affected` verified, 7 of 7 |

**The new hint in session 2.** The cap printed `few checks: ... has 5 criteria and 4 check(s)` with the two new criteria (line 110). The worker passed it on, and the leader wrote c5, c6 and c7, one for each state of the list (line 144).

**P14 with a change of model: pass.** Session 2 read the old id and its criteria (line 66), used that id, and printed 9 of 135 files in `apps` and `packages`, none from the CRM. It needed no hint from the user.

**DEV.** No suite, stack, service, browser or container started in either session.

**One thing found, not new in this diff.** The worker of session 2 named its new check `c4`, an id that the page already had. The cap kept the approved `expect` and asked for a decision, but it wrote the new `run` into the old check. For one commit, the check of the review page opened the list page. The leader saw it in the diff and put it back. The contract allows this, because `run` is technical data, and says that a changed `run` against the base is reported. A free id would be safer.

## (c) The new rows of the driven case H47

The script is `.bee/tmp/afm/matrix/cases/H47.py`; the old one is kept as `/tmp/afm34-H47-old.py`.

1. **Three criteria and one check.** The cap and `next` of `affected` name the behavior, the three criteria and the command. With two checks the hint is still there. With three it is gone. `affected` is `verified` each time.
2. **One check that shows all three criteria** (403, 404, 200 and the reason in one command). I added this row to answer your question.

**Is the hint wrong or noisy there?** Not wrong, a little noisy.
- It appears although there is nothing to do: one line at the cap and one line in `next`. Its last words say so: "when the present checks show them all, there is nothing to do".
- The conclusion stays `verified` with exit 0.
- It comes again in each `affected` run of that feature. A later feature that changes a file of the same page does not get it.
- With two checks it names all three criteria, not only the one with no check. Bee cannot know which one that is.
- On bee's own map none of the 33 behaviors has this form, and `next` of the run in (d) is empty.

**The other side is the larger risk:** with as many checks as criteria the hint is silent, also when no check shows one of them. I read this in the code and did not run it. The contract now names this limit.

## (d) `verify affected --base main`

One run, alone: `verified`, exit 0, 221 s. 67 of 67 checks passed for 28 behaviors, 0 deferred, no open gap. The full suite is green and ran new.

## Did not run (not counted as passed)

| Case | Reason |
|---|---|
| P14 with another runtime | only claude works on this machine |
| P06 with a live codex agent | the same reason; only its text was read |
| H44, live part | no program starts it |
| `/bee-verify-upkeep` typed by the owner | not asked for |
| The line for a herding worker, in a live run | the samples use native workers |
| Close flow after a killed cap; time measures | not asked for |

The PRD asks for a comparison with codex "when possible". I take these cases as open limits, not as failures.

**Limits that stay:**
- A renamed driver that is named only in a `run` value is not seen until a new full run.
- `next` of upkeep says "commit the repair", but with hooks that needs an open feature.
- It is still open if `recover.js` counts as E2E for a live agent.
- A leader can still send a short prompt of its own. Bee now catches the two effects that I saw: no check, and too few checks.

## Judge record per code cell, on 7cb99efae

| Cell | Judgment | Why |
|---|---|---|
| afm-1 | verified | the map write is unchanged; live, new criteria and checks went below the old id |
| afm-2 | verified | the plan and `next` have the new hint, and the conclusion rules are the same; a broken right gives `rejected` live; plan-contract and verdict-contract pass |
| afm-3 | verified | code unchanged; the onboard and installer checks pass. Kept limit B9: copies older than 50 versions stay old |
| afm-4 | verified | the cap names the criteria, live and driven, and wrote the pages of both code cells |
| afm-5 | verified | code unchanged; H64 live is kept from round 6; map-contract passes |
| afm-6 | verified | texts unchanged; with the full prompt the worker of session 2 returned a map |
| afm-7 | verified | H47 has the new rows and H48 passes; the rest is kept |
| afm-8 | verified | the same 67 checks pass; no open gap |

accepted
