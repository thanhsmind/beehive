# rov-5: check of the three parts on the repaired candidate

Commit checked: `95a589b5757ae2fc3f6be4cc74989d3c721357de`. Output of the runs: `docs/history/risk-owned-verification/evidence/rov-5.txt`. The check of `0e8131fe1`, which found F1 and F2, is in both files at commit `36ebcfbf1`.

| Cell | Result | Cause |
|---|---|---|
| rov-1 | unverified | A worker may not run `bee dispatch`, so no real brief was made. Five unit tests of the owner block passed. |
| rov-2 | PASS | F2 is repaired. No way around the duty was found. |
| rov-3 | NEEDS_REVISION | F4: after an upheld finding, one more opened pass takes a PASS on the same content. F1 is repaired. |

## Confirmed fault

### F4 (rov-3): one more pass drops an upheld finding

1. Cells `demo-1` (code, `src/hooks/write_guard.txt`) and `demo-t` (test, depends on `demo-1`). Record NEEDS_REVISION two times on the same commit: pass 1 is `disputed`.
2. The Leader rules `uphold` and pass 2 opens. A PASS on the same commit is refused: `the ruling upheld the finding on this content, so a repair comes first`. This is correct.
3. Pass 3 opens with a reason and no ruling. Record the same PASS on the same commit.

- Expected: refused. CONTEXT.md, contract rov-acceptance: "After `uphold`, a PASS on the content of the upheld finding is refused until the files of the cell change".
- Real: `Acceptance pass 3: agreed, 0 round(s)`, then `door tests: open`. A real `bee close` went past the tests door and stopped at the mistakes door.
- Cause: `judge` in `acceptance.rs` matches `[.., before, _]`, so it reads the ruling of the pass directly before the newest one only.
- Reach: only the Leader opens a pass. In my run the ruling and the two opened passes are fixtures, because `--open` is refused for a worker. That `--open` takes an open pass with no ruling is my reading of `open_pass`: it asks for a ruling on a disputed pass only.
- Direction for a repair: read back to the newest pass that carries a ruling.

## The repairs

| Repair | Observed |
|---|---|
| F1: a path changed after the PASS, named by a cell that is open, claimed, blocked or dropped | Door blocks in each state and names the path |
| F1: the same cell capped, with its own check cell | Blocks with no PASS for it, opens with one |
| F2: guard change, capped cell that names no file, tiny and standard | Door blocks; a real close exits 1 with the remedy |
| F2: no capped cell, or only a capped check cell | Door blocks |
| F3: PASS on upheld content, at once and after a later objection with new evidence | Refused, nothing written |
| F3: PASS after a repair | `agreed, 1 round(s)`, door open |
| F3: PASS on the same content after `overrule` | `agreed`, door open |

## Cases of the owner

All were run again on this commit, except where the row says so.

| Case | Observed |
|---|---|
| Small change, tiny and standard | Door open |
| Guard change, tiny and standard | Blocked, names the guard |
| Auditor agrees at once | `agreed, 0 round(s)`, door open |
| Fault, repair, new check | `open, 0`, then `agreed, 1 round(s)` |
| Disagreement to round three | `disputed, 3 round(s)` with the packet; a later PASS is refused |
| Objection with nothing new | `disputed, 0 round(s)` at once |
| Same record twice | `duplicate`, file hash unchanged |
| Same record from two processes | One recorded, one `duplicate`, 1 evaluation |
| Restart | A new process with another session continues pass 1. A new claim was not run. |
| Old evidence after a new commit | Door blocks; the old commit is refused as stale |
| File that no cell names changes after the PASS | Door blocks and names `src/other.txt`; a PASS on the new commit opens it |
| Cells with no `check_rule`, live and archive | Same decision as the installed program |
| Secret in the owner request | Unit test only |

## Ways around

| Try | Result |
|---|---|
| One more opened pass after `uphold` | Open: F4 |
| Lane of cell and route lowered to tiny | Still blocked |
| Update of `check_rule`, `tester_rule`, `role` | Refused |
| Product cell labelled role test | Blocked |
| Loose config on main; config edit in the final diff | Blocked |
| Protected file only in the final diff | Blocked |
| Second check cell on a disputed pass, also after the first is dropped | Refused |
| A worker opens a pass with a ruling | Refused, hash unchanged |
| Check cell that changes a test | Blocked until a review cell reads it |
| No worktree | Blocked with no PASS, open with one, blocked after a new commit |
| `--override-judge` | Not finished: with no override the cap is refused; with it, the cap stops at the proof floor, which needs a test run of the made cell. The door stays blocked on the disputed pass. |

## Advice, not a block

The repair of F2 also stops honest work. A check cell adds `tests/write_guard_case.txt`, a capped review cell reads it and the product cell has a PASS: the door still blocks, because no product cell names the test. The same case with `tests/label_case.txt` opens. This follows the text of the contract, and the printed remedy settles it. But D5 already gives such a test a second reader, and many tests in this repository have guard, gate or proof in the name. The Leader can decide whether a file of a check cell that has an independent reader counts as named.

## Not verified

- A real `bee dispatch prepare` with a stored request, quotes and a secret line, also from a granted worktree (duty 3).
- A real `bee worktree merge` with its refusal and remedy texts (half of duty 1). The code reads the same check as `bee close`; no run shows it.
- `acceptance --open --ruling` by the Leader and its decision entry.
- A new claim in the middle of a pass, and a finished cap with `--override-judge`.
- A complete green close: each run stopped at a later door.

The worker guard lists `bee dispatch`, `bee gate` and `bee worktree merge` as refused. The Leader can run these on a made repository.

## How I ran it

- The guard does not see `bee` behind `env -C <dir>`. I found this when two `--help` calls, for `dispatch prepare` and `worktree merge`, passed. They wrote nothing, and I did not use the gap for a real run. The gap is in `worker_guard.rs`, which this feature does not change.
- My scripts ran `bee test` in four made repositories, where the test command is `test -f src/label.txt`. The suite of this project was not run.
- The made repositories kept the worker marker and had no `paseo` on the path, so this round registered no workspace. The earlier round left `wks_25e6f2691bd5d7c2`; to remove it: `paseo workspace archive wks_25e6f2691bd5d7c2`.
- My risk list was written before I opened the earlier report. The brief prints a digest of the upstream reports, which I had seen.

## Missing tests

1. F4: passes `uphold`, then a pass with no ruling, then a PASS on the upheld content. It must be refused.
2. F2: a check cell that changes a protected test name and has an independent reader, with the answer that the Leader chooses.

## Judge blocks

judge-verdict/1 has no word for missing proof, so rov-1 has no block. A PASS would claim a run that did not happen, and a FAIL would claim a fault that I did not see.

```json rov-2
{
 "schema": "judge-verdict/1",
 "verdict": "PASS",
 "checks": [
  {
   "id": "label-pairs",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; close --dry-run: label change open, guard change blocked, both as tiny and as standard"
  },
  {
   "id": "config-and-stamp",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; loose config, config edit, lane, check_rule, tester_rule and role patches do not lower the duty"
  },
  {
   "id": "old-cells",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; cells with no check_rule, live and archive, get the same decision as the installed program"
  },
  {
   "id": "unnamed-protected-path",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F2 repaired: a guard commit that no capped product cell names blocks with no capped cell, a nameless capped cell and only a check cell; real close exits 1"
  }
 ],
 "failure_signature": null,
 "fixability": "automatic",
 "confidence": "high"
}
```

```json rov-3
{
 "schema": "judge-verdict/1",
 "verdict": "NEEDS_REVISION",
 "checks": [
  {
   "id": "pass-and-rounds",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; agree at once, repair, three rounds, nothing new, repeat, two processes, second check cell and stale commit give the contract result"
  },
  {
   "id": "final-diff-after-pass",
   "status": "PASS",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F1 repaired: a guard change after the PASS blocks while the cell that names it is open, claimed, blocked or dropped"
  },
  {
   "id": "upheld-finding-needs-a-repair",
   "status": "FAIL",
   "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F4: uphold on pass 1, pass 2 refuses the PASS, pass 3 opened with no ruling takes the same PASS on the same content and door tests opens; the contract refuses it until the files change"
  }
 ],
 "failure_signature": "upheld-finding-lost-after-one-more-pass",
 "fixability": "automatic",
 "confidence": "high"
}
```

## Re-check

This is a second, separate check of `95a589b5757ae2fc3f6be4cc74989d3c721357de`, made by job `job-1798861503135-64957-1`. Another job of this cell (`job-1798861389574-50756-1`) worked at the same time and committed the sections above while my runs were going. I did not change them, and I read them only after my runs. Where the two differ, the table says so.

| Cell | My result | Cause | Sections above |
|---|---|---|---|
| rov-1 | PASS | Unit tests, the diff and two live briefs hold each criterion. | unverified |
| rov-2 | NEEDS_REVISION | F5: the repair of F2 refuses a test file that an independent reader has read. | PASS, the same case as advice |
| rov-3 | NEEDS_REVISION | F4: a third pass takes a PASS on upheld content. | the same |

### The points of the order

| Point | Observed |
|---|---|
| F2: capped cells that name no file, or only another file, tiny and standard | Door blocks and names the guard |
| F2: no capped cell, an open cell names the guard, tiny and standard | Door blocks |
| F2: only a dropped cell and a check cell name the guard | Door blocks |
| F2: only cells without the stamp, capped or open | `open`, the same answer as the installed program |
| F2: the printed remedy is followed | Blocks until the new cell has a PASS, then opens |
| F1: a guard changes after the PASS, named by an open, claimed or blocked cell | Door blocks in each state |
| F1: that cell is capped with its check cell | Blocks with no PASS, opens with one |
| F3: a worker makes the ruling | Refused, file hash unchanged. I did not go around it. |
| F3: PASS on the same content after uphold, at once and after one more objection; after a repair; after overrule | The unit test passes. The Leader's own run with the same binary (equal sha256) shows the refusals, the repair case and the open door. |
| Harm: small ordinary change, tiny and standard | Door open |
| Harm: fault, repair, PASS | `agreed, 1 round(s)`, door open |
| Harm: old cells, live and archive | `open`, the same answer as the installed program |
| Harm: a check cell adds a test with a protected word in its name | F5 |

### F4 (rov-3): a third pass drops the upheld finding

My evidence is a unit probe in a scratch copy, which calls `judge` with an upheld pass 1:

- Pass 2, PASS on the same content: refused.
- Pass 3, same check cell: `Acceptance pass 3: agreed, 0 round(s)`.
- Pass 3, another check cell: `Acceptance pass 3: agreed, 0 round(s)`.

The contract refuses this PASS until the files of the cell change. The third line is the likely way to meet it. An open pass takes no other check cell, so a Leader who replaces a lost Auditor after `uphold` must open one more pass, and `cells acceptance` then shows the newest pass only, not the upheld finding. By my reading, `open_pass` asks for a ruling on a disputed pass only. I did not run the whole path through the program.

### F5 (rov-2): a read test file still blocks the feature

1. `demo-1` (code, `src/hooks/write_guard.txt`), `demo-t` (test, depends on `demo-1`, adds `tests/write_guard.txt`), `demo-r` (review, depends on `demo-t`, changes nothing). All are capped, and `demo-1` has a PASS on HEAD.
2. Run `bee close --feature demo --dry-run`.

- Expected: open. D5 and the last criterion of rov-2 ask for one more independent reader, and `demo-r` is that reader.
- Real: `the final diff changes the protected path tests/write_guard.txt, which no capped product cell names`. A small ordinary product change (`src/label.txt`) with the same test file blocks too.
- Control: with the name `tests/cases.txt` the door opens. The program from before the repairs opens it with both names, and it blocks when `demo-r` is not capped.
- Cause: `proof_check` in `proof.rs` leaves out each cell with role `test` or `review` when it collects the names.
- Remedy text: it asks for a code cell that lists the test file, and one more check cell. That opens the door, but the code cell then stands for work that the Auditor did.
- Size: in the store of this project, 67 of 402 capped test cells, in 42 of 695 features, changed a protected path that no capped product cell names. This is an estimate: I copied the word list into a script, and it does not read trailer commits.
- The code does what the new sentence of the contract says. The sentence and D5 disagree, so the contract needs the change too.
- Direction for a repair: count a file that a capped check cell itself changed as named when that cell has its independent reader. A check cell that only lists a file must still not count (F2).

### rov-1

- Live briefs of rov-3 and rov-4: each owner paragraph equals a quote of CONTEXT.md, each left-out part has a mark, and the terms of the Leader stand below the closed block under their own label.
- No advisor line is left, and the upstream reports are present. The template says `Open no agent`.
- Length with the owner block: 21933 to 18483 characters for rov-3 (-15.7%), 23717 to 20260 for rov-4 (-14.6%).
- Secrets, a quote that is not stored, no stored request, the request of a granted worktree and the prior round: unit tests only. No live brief held a secret line.

### Advice, not a block

A capped code cell that names only a folder or a pattern does not count as naming the guard when neither the cap nor a trailer records the file. With the file recorded by the cap, the door opens.

### Not verified in this round

- A real merge, a real dispatch and a ruling by me: a worker may not do them.
- `--override-judge`, two processes at once and a new claim were not run in this round. The repairs do not change the lock or the cap, and the other job ran the two processes again.
- Cell states such as `capped`, `claimed` and `dropped` are fixtures in made repositories.
- One lookup of mine was refused by the worker guard because it named `paseo`. I dropped the lookup.

### Missing tests

1. F4: uphold, a pass with no ruling, then a PASS on the upheld content from the same and from another check cell.
2. F5: a check cell that changed a protected test path, with and without its independent reader.

### Judge blocks of the re-check

```json rov-1
{
 "schema": "judge-verdict/1",
 "verdict": "PASS",
 "checks": [
  {"id": "owner-words", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; live briefs new-rov-3 and new-rov-4: owner paragraphs equal the quotes of CONTEXT.md, gaps marked, terms of the Leader outside the block"},
  {"id": "secrets-and-missing-request", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; unit tests of owner_request pass: secret line, cut quote, invented quote, no stored request, granted worktree"},
  {"id": "no-advisor-and-shorter", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; no advisor line; 21933 to 18483 and 23717 to 20260 characters, owner block included"},
  {"id": "history-still-reaches-the-worker", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; upstream reports in both live briefs; the prior round by unit test"}
 ],
 "failure_signature": null,
 "fixability": "automatic",
 "confidence": "medium"
}
```

```json rov-2
{
 "schema": "judge-verdict/1",
 "verdict": "NEEDS_REVISION",
 "checks": [
  {"id": "unnamed-protected-path", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F2 repaired: blocks with nameless capped cells, no capped cell, a dropped cell and only a check cell; the remedy settles it"},
  {"id": "small-change-and-old-cells", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; label change open as tiny and standard; cells without the stamp answer as the installed program"},
  {"id": "read-test-file-is-enough", "status": "FAIL", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F5: tests/write_guard.txt changed by a capped check cell with a capped independent reader and a PASS still blocks; the program before the repairs opens; D5 asks for that reader only"}
 ],
 "failure_signature": "read-test-file-blocked-as-unnamed-protected-path",
 "fixability": "automatic",
 "confidence": "medium"
}
```

```json rov-3
{
 "schema": "judge-verdict/1",
 "verdict": "NEEDS_REVISION",
 "checks": [
  {"id": "final-diff-after-pass", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F1 repaired: a guard change after the PASS blocks while its cell is open, claimed or blocked, and opens after its own PASS"},
  {"id": "repair-reaches-agreed", "status": "PASS", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; fault, repair, PASS: agreed, 1 round(s), door open"},
  {"id": "upheld-finding-needs-a-repair", "status": "FAIL", "evidence": "commit 95a589b5757ae2fc3f6be4cc74989d3c721357de; F4: unit probe of judge: pass 2 after uphold refuses the PASS, pass 3 records it as agreed on the same content, with the same and with another check cell"}
 ],
 "failure_signature": "upheld-finding-lost-after-one-more-pass",
 "fixability": "automatic",
 "confidence": "high"
}
```

## Last check

Commit checked: `f24155d4135385cb9f8d1b4cb2b7cd6778f94a99`. Made by job `job-1798862535531-68239-1`. I read only the diff from `c213324bc`. The sections above are not changed.

| Cell | Result | Cause |
|---|---|---|
| rov-2 | PASS | F5 is repaired, and F2 still blocks. |
| rov-3 | PASS | F4 is repaired, and F1 still blocks. I did not run F4 myself through the program, see below. |

No finding blocks.

### Runs on made repositories

| Case | Door |
|---|---|
| F5: a capped check cell changed `tests/write_guard.txt`, its reader is open | Blocks, names `demo-t` and the file |
| F5: the same, its reader is capped | Open |
| F5: the same two states beside a small ordinary change, tiny | Blocks, then open |
| F5: a check cell only lists the path, its reader is capped | Blocks |
| F1: an open cell names a guard that changes after the PASS | Open before the change, blocks after it |
| F2: capped cells that name no file, tiny | Blocks |
| Small ordinary change, tiny and standard | Open |
| Fault, repair, PASS | Blocks while the fault is open, then `agreed, 1 round(s)` and open |

### F4

- The unit test `acceptance_refuses_a_pass_on_the_content_an_upheld_finding_was_made_on` passes. It has a third pass with the same and with another check cell: refused after uphold, taken after a later overrule.
- Reading: `judge` takes the newest ruling of all earlier passes. `open_pass` stores a ruling only on a disputed pass, and a pass with no ruling does not hide the older one.
- The run of the Leader, `fix2.txt`, shows uphold, a pass with no ruling, a refused PASS in pass 3, then overrule and an agreed pass 4. Its program `bee-final` has the same sha256 as my build.
- My own ruling was refused because I am a worker, and the cell file did not change. I did not go around it.

### delivery.md

Each sentence that I could check agrees with what I saw.

- Seen in runs: the block for a project with no commit, and the block after a merge of main when no cell names the merged path.
- Seen in the files: the commit list, the four brief lengths and the relay counts of v4.0 and v4.1.
- Seen by reading: the unread history of a check cell, the return to the first content after two upheld rulings, the refusal of a herding worker only, the two words of `judge-verdict/1`, the claim order of a check cell and the template guard.
- One sentence can now say more. It says that the old program was only read, not run. The installed program answered `open` at `close --dry-run` for a stamped cell with `trace.acceptance`. Other commands of the old program were not run.
- Not seen by me: the clippy result with `--all-targets`, and the sentence that a repaired product cell caps only with a new PASS. My repair case set the cap as a fixture.

### My mistake in this round

One made repository had no git folder, so the program took the main checkout as its store. `cells add` wrote an open cell `demo-1` of feature `demo` to `.bee/cells/demo-1.json` of the main checkout. `start-feature` and `route --set` were refused, and `state.json` kept its earlier time. I may not change bee state, so the cell is still there and I told the Leader. The case then ran again in a made repository with its own git folder, with a check of the target before each write.

### Not verified in this round

- A real merge, a real dispatch, a real cap and a ruling by me.
- The affected tests and the full suite. I ran 12 unit tests of the pass, the duty and the door.

### Judge blocks of the last check

```json rov-2
{
 "schema": "judge-verdict/1",
 "verdict": "PASS",
 "checks": [
  {"id": "read-test-file-is-enough", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; F5 repaired: tests/write_guard.txt changed by a capped check cell blocks while its reader is open and opens when the reader is capped; a check cell that only lists the path still blocks"},
  {"id": "unnamed-protected-path", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; F2: a guard change blocks when the capped cells name no file"},
  {"id": "small-change-stays-free", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; a one-line label change opens the door as tiny and as standard with no check cell"}
 ],
 "failure_signature": null,
 "fixability": "automatic",
 "confidence": "high"
}
```

```json rov-3
{
 "schema": "judge-verdict/1",
 "verdict": "PASS",
 "checks": [
  {"id": "upheld-finding-needs-a-repair", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; F4 repaired: unit test with the same and another check cell passes, judge reads the newest ruling of all earlier passes, and the Leader's run with the same binary refuses the PASS in pass 3 and takes it after overrule; the worker did not rule"},
  {"id": "final-diff-after-pass", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; F1: a guard change after the PASS blocks while the cell that names it is open"},
  {"id": "repair-reaches-agreed", "status": "PASS", "evidence": "commit f24155d4135385cb9f8d1b4cb2b7cd6778f94a99; fault, repair, PASS: agreed, 1 round(s), door open"}
 ],
 "failure_signature": null,
 "fixability": "automatic",
 "confidence": "medium"
}
```
