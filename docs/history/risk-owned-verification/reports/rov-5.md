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
