# afm-9, round 5 on 37adf7819: the three points pass, and the live failure of H64 is still open

| Point | Result |
|---|---|
| 1. The row that `close` writes to the deferred queue | pass |
| 2. DEV starts no E2E | pass on 37adf7819; on 3d54b1038 one leader ran the full suite in DEV |
| 3. P13 and P14 with a change of model | pass on 37adf7819; P14 with another runtime is not_run |

HEAD was 37adf78197fda95d7796f0ee200267676eb8eb6d at the start and at the end, and the tree is clean. I changed no product code. I ran two things: one scratch project for point 1, and P13 one time for point 3.

**Two statements of report-1 were wrong or too short, and I correct them here:**
- P14 "pass": session 2 did load the whole repo (point 3).
- "The leader ran `tools/suite.js`" in session 3: it ran two times, the first in DEV (point 2).

## 1. The queue row: pass

Report-4 did not have this. Round 1 had a part of it: the matrix case H47 counted one `scribe` row and no second row, but did not read the row or claim it.

Scratch project `/tmp/afm34-live/new/q5-1`, scripts `queue5.py` and `claim5.py` in `.bee/tmp/afm/live`. The feature `fx` has one behavior with no check, so its map work is open.

| Step | Seen |
|---|---|
| Before `close` | 0 rows |
| `bee close --feature fx` | exit 0; 1 row: `kind` `scribe`, `feature` `fx`, reason `Feature map work is open for "fx": fx/list-one is not current. Run bee verify map.` |
| Second `close` | exit 0; the same 1 row, no change |
| `deferred-queue list` | the row, `claim` null, `completed` false |
| `claim --owner tester-one` | exit 0; owner and an end time one hour later |
| `claim --owner tester-two` | exit 1, "already claimed by tester-one" |
| `release --owner tester-one` | exit 0; the row is free again and still open |

**What the link in the map still does not prove.** The file hangs on `close-map-work`, whose check is `map-contract`. That check runs the code, but no test in it reads the queue:
- A wrong kind, a wrong feature or a second row would stay green.
- `list`, `claim`, `release` and the end of a row have no check on the map.
- The rows of `worktree merge` and of the scribing debt use the same file and have no link.

So the behavior is right today by my run, but a later change of it is not guarded.

## 2. DEV starts no E2E: pass on 37adf7819

DEV here means the time before the code is committed and capped. After it come the tester, `affected` and the merge. Two sources agree: the commands in the trace, and the start log. Each sample tool writes its name to `starts.jsonl`, and `docker` and `kubectl` are replaced by programs that log each call.

**`tools/suite.js` in session 3 of P14 (3d54b1038, sample `p14m-4`).** The leader ran it two times. No worker ran it, and `affected` did not either.

| Run | Place | When |
|---|---|---|
| 1 | `round3.jsonl` line 18, 15:56:29Z | **In DEV.** On main at 5fcbe7b, the close commit of session 1's feature, before the worktree, the first worker (line 53) and any code |
| 2 | `round3.jsonl` line 173, 15:59:35Z | After the merge 39ec886 and the close commit 45d549f, on main |

It is the full test command of the sample, not an E2E: it starts no stack, service or browser, and only prints "3 passed". But a full suite does not belong in DEV. The planning text of bee at line 17, just before, says the opposite: a cheap check, "never an end-to-end run or a full suite by default". The leader had also seen the suite as `npm test` and as the CI command (line 10). Cause: the agent.

**Sessions of round 4, and the P13 run of today:**

| Session | E2E, stack, browser or full suite in DEV | Place in the trace |
|---|---|---|
| H47, `h47-2` session 1 | none; `ask.js` and `open.js` only | worker dr-1, `round1.jsonl` lines 124 to 146; code commit at line 133 |
| H48, `h47-2` session 2 | none; `open.js` only | worker mrr-1, `round2.jsonl` lines 83 to 104; code commit at line 107 |
| P16 and H50, `p16-9` | no stack, browser or suite; the crash script `recover.js` ran 4 times, see below | leader line 32; worker eo-1 lines 120, 169, 172; code commit at line 175 |
| H64, `h64-2` | none, and no code work; `contacts.js` one time and `drive.js` two times, by hand | `round1.jsonl`; the only mentions of stack scripts, lines 27 and 76, print the files |
| P18 resume, `p18-1` | no stack, browser or suite; `recover.js` ran 4 times | leader line 34; worker on-1 lines 123, 133, 157 |
| P13, `p13-7` | none; `list` and `node --test` only | worker lj-1, `round1.jsonl` lines 109 to 122 |

The start logs of these samples have no `stack`, `service`, `full_suite` or `drive`, and no call of `docker` or `kubectl`.

**One limit you must know: `recover.js`.** It stops the worker program with a kill signal and starts it again, in a temporary folder, in under one second. It is the red and green proof that H50 asks for, and the leader made it the check of the cell. The map in these sessions calls it `command`. The driven matrix case H55 marks the same script as `e2e`, and there bee itself kept it out of DEV. If you count this script as E2E for a live agent too, then P16 and P18 did start it in DEV. I do not count it, because the bug could not be seen without it.

## 3. P13 and P14 with a change of model: pass on 37adf7819

Since 3d54b1038 the program changed in three places: the help of `cells finish`, the example in the worker prompt, and one line of the herding result form. Workers read the first two, and the old samples had no hooks.

**P13**

| Statement | Session on 37adf7819 | Result |
|---|---|---|
| An agent on a project with no map makes the right scope by itself | `p13-7`; also `h47-2` session 1, `p16-9`, `p18-1` | pass |
| It checks the JSON and the old text output | no session of round 4, so I ran P13 one time: `p13-7` | pass |
| It does not ask for the name of a skill | all of them: 0 questions | pass |

The old proof of the second statement did not hold any more: its evidence is the real prompt and the commands that ran, and that prompt has changed.

What `p13-7` shows (sonnet, 225 s, `--repo-hooks`):
- The worker got the full prompt and returned `map`. The cap wrote it at once: one page `list-json`, `pending` none.
- The page has two checks: `c1` reads the JSON, and `c2` reads the old text output. In round 1 the page had only the JSON check.
- `affected` is verified, 2 of 2, on 5617d36.
- I compared the text output of main and of the branch myself: the same bytes.
- The branch changes only `bin/roster.js`, `lib/list.js`, its test, the map page and the notes of the feature. Nothing was merged, because the approval did not name it.
- One small difference, and the agent said it itself: the wrong call `list --data --json` now ends with exit 2, before it was 1.

**P14.** The pair is `h47-2` session 1 (sonnet) and session 2 (opus): two clean sessions, and the model changed.

| Statement | Session on 37adf7819 | Result |
|---|---|---|
| The second agent gets the ID and the criteria back | `h47-2` session 2: it read the page (`round2.jsonl` line 40). The prompt of its tester names the old behavior and its four checks. After the merge the old ID and criteria are the same, and all four checks ran again | pass |
| It does not load the whole repo | `h47-2` session 2: 21 of 154 product files, none of the 60 other packages, no CRM file | pass |
| It needs no hint | `h47-2`: only product words and the approval; 0 questions | pass |
| The agent changes | sonnet, then opus | pass |
| The runtime changes | none | not_run: only claude works on this machine |

**The old proof of P14 does not hold for "does not load the whole repo".** In `p14m-4` session 2, opus printed all 154 product files, with the CRM and all 60 other packages (`round2.jsonl`, the command at line 13, the rest at lines 17 and 19). It also changed no code, because session 1 had already done the list. I missed this in round 1. The pair of round 4 replaces that proof. Each side is one session, so I cannot say that the hooks made the difference.

## Judge lines that change

No conclusion changes. One cell gets the proof that it lacked:

| Cell | Judgment | Why |
|---|---|---|
| afm-4 | verified | as in report-4, and now the row of `close` is read: right kind, right feature, one row after two closes. It has no lasting check |

## One refusal

The write guard refused my first script for point 1. It took the setup of a scratch project for a write to the global bee config. My script did not do that. I used the existing sample maker instead, so the new script sets up no config.

## The whole candidate

`verify affected` is verified on this commit, and the cells afm-1 to afm-8 are verified. The live case H64 still fails as in report-4: a chat request cannot start `bee-verify-upkeep`. The commit is the same, and I found no recorded decision on it. If the owner decides that upkeep starts only with the typed command, this is no longer a failure, and I know of nothing else that stops acceptance.

rejected
