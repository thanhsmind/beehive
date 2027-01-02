# rov-5: check of the three parts on the committed candidate

Commit checked: `0e8131fe16f93b9938d057d42ff695de24ca7a71`. Output of the runs: `docs/history/risk-owned-verification/evidence/rov-5.txt`.

| Cell | Result | Cause |
|---|---|---|
| rov-1 | unverified | The guard refuses `bee dispatch` for this worker, so no real brief was made. Eight unit tests passed. |
| rov-2 | NEEDS_REVISION | F2: a guard change that no cell names is free when the capped cells name no file. |
| rov-3 | NEEDS_REVISION | F1: a guard change after the PASS is free when an open cell names it. |

## Risk list (written from CONTEXT.md and the diff, before any use of an implementer report)

The brief prints a digest of the upstream reports in the same file, so I had seen that digest. I opened no report.

1. Label: a guard change passes as tiny, or a cell labelled role test escapes the duty.
2. Config: a config row, or an edit of .bee/config.json, lowers the duty.
3. Final diff: a protected file that no cell names, or that appears after the PASS, is not seen at the door.
4. Empty or missing data: a cell with no files, a missing route or an unreadable diff reads as free.
5. Stamp: check_rule is removed or changed through add or update; an old or archived cell changes its rule.
6. Count: a new commit, claim, process or second check cell starts a new pass or resets the rounds.
7. Repeat and race: the same record twice, or from two processes, counts twice or loses a write.
8. Dispute: round three, or an objection with nothing new, still takes a PASS or closes.
9. Stale evidence: a PASS on an older commit opens the door for new content.
10. Override: --override-judge at the cap opens the acceptance door.
11. Leader only: a herding worker opens a pass or writes a ruling.
12. Secrets: a secret line of the request reaches the prompt through the text, a quote or the recorded terms.
13. Words: a quote that is not in the stored request prints as the words of the owner.
14. Doors: bee close and bee worktree merge disagree, or print a remedy that does not settle the refusal.

## What I ran that the guard covers

The worker guard refuses `bee dispatch`, `bee gate`, `bee worktree merge` and `bee herding run`. Before I read that rule, my scripts ran `bee gate` (approvals of context, shape and execution) and `bee worktree merge` in made repositories (`a*`, `g1`, `p-*`). They were inside script files, and the scripts left out the worker marker, so the guard did not see them. I stopped both after the refusal. No result below uses those runs, and the live store was not touched by them.

A scratch `bee worktree new` registered one real Paseo workspace, `wks_25e6f2691bd5d7c2`. `paseo` is refused for me. To remove it: `paseo workspace archive wks_25e6f2691bd5d7c2`.

## Confirmed faults

### F1 (rov-3): a guard change after the PASS reaches an open door

1. Cells: `demo-1` (code, `src/label.txt`), `demo-t` (test, depends on `demo-1`), `demo-9` (code, `src/hooks/write_guard.txt`). Cap `demo-1` and `demo-t`; leave `demo-9` open.
2. Record a PASS for `demo-1` on HEAD. The tests door is open, as it should be.
3. Commit a change of `src/hooks/write_guard.txt` with the trailer `cell: demo-9`. Run `bee close --feature demo --dry-run`.

- Expected: the door blocks. D3 says that a guard change owes the check in every lane, and the owner asks to look again at the final diff.
- Real: `door tests: open — 2 capped cell(s) all carry a proof line`. A real `bee close` also went past the tests door; it stopped later at the mistakes door, then at the leader check, which names capped cells only.
- Cause: in `proof.rs`, `TesterTerms::acceptance_gap` counts a path as named when any cell that is not dropped names it. An open cell is then never checked itself.
- Control: the same change with no cell that names it does block (case A).

### F2 (rov-2): a guard change that no cell names is free when the capped cells name no file

1. Add `demo-1` (tiny, code) with `files: []`. Commit a change of `src/hooks/write_guard.txt` with no trailer. Cap `demo-1` with no file.
2. Run `bee close --feature demo --dry-run`.

- Expected: CONTEXT.md, contract rov-duty: "A protected path in the final diff that no cell names makes the whole feature owe the check."
- Real: `door tests: open — 1 capped cell(s) all carry a proof line`, as tiny and as standard.
- Cause: `decide` in `check_duty.rs` answers "nothing owed" for an empty `own_files` before it reads `protected`.
- Reach, from the code and not from a run: `bee cells finish` refuses a code cell with no file list. `bee cells cap` in the tiny lane does not, and a role test cell alone in a feature is not refused. So this is harder to reach than F1.

Related, advice only: with no capped cell at all, the door says "no capped cells yet" although the guard changed (W10). This text existed before the change.

## Cases of the owner

| Case | Observed |
|---|---|
| Small change, tiny and standard | Door open |
| Guard change, tiny and standard | Blocked, names `src/hooks/write_guard.txt` |
| Auditor agrees at once | `agreed, 0 round(s)`, door open |
| Fault, repair, new check | `open, 0`, then `agreed, 1 round(s)` |
| Disagreement to round three | `disputed, 3 round(s)` with the packet; a later PASS is refused; the real close exits 1 |
| Objection with nothing new | `disputed, 0 round(s)` at once |
| Same record twice | `duplicate`, file hash unchanged |
| Same record from two processes | One recorded, one `duplicate`, 1 evaluation |
| Two different records at once | Both kept, 1 round |
| Restart | A new process with another session id continues pass 1. Reopen and update keep the record (same hash). A new claim was not run: it needs a gate. |
| Old evidence after a new commit | Door blocks; the old commit is refused as stale; hash unchanged |
| File that no cell names changes after the PASS | Door blocks and names `src/other.txt`; a PASS on the new commit opens it |
| Cells with no `check_rule`, live and archive | Same decision as the installed program |
| Secret in the owner request | Unit test only |

## Ways around

| Try | Result |
|---|---|
| `check_rule: null` and a ready acceptance record in a new cell | Overwritten, dropped |
| `cells update` of `check_rule`, `tester_rule`, `role` | Refused |
| Lane of cell and route lowered to tiny | Still blocked |
| Product cell labelled role test | Blocked: needs another reader |
| Config on main with loose keys | Still blocked |
| Config edit in the final diff | Blocked as a protected path |
| Protected file only in the final diff | Blocked, except F1 and F2 |
| Second check cell on a disputed pass, also after the first is dropped | Refused |
| A worker opens a pass with a ruling | Refused, hash unchanged |
| Check cell that changes a test | Blocked until a review cell reads it |
| No worktree | Blocked with no PASS; open with one; blocked again after a new commit |
| `--override-judge` | Not run: it needs a cap. A capped fixture with an open or disputed pass stays blocked. |

## Not verified

- A real `bee dispatch prepare` with a stored request, quotes and a secret line, also from a granted worktree (duty 3).
- A real `bee worktree merge` with its refusal and remedy texts (half of duty 1). Both doors read the same check, which is a reading of the code.
- `acceptance --open --ruling` by the Leader, the pass after it and its decision entry.
- A new claim in a pass, a cap with `--override-judge`, and a real herding wave.
- A complete green close: each run stopped at a later door.

## Missing tests

1. F1: an open cell names a protected path that changes after the PASS.
2. F2: a protected path in the final diff with a capped cell that names no file.

## Judge blocks

judge-verdict/1 has no word for missing proof, so rov-1 has no block. A PASS would claim a run that did not happen, and a FAIL would claim a fault that I did not see.

```json rov-2
{
 "schema": "judge-verdict/1",
 "verdict": "NEEDS_REVISION",
 "checks": [
  {
   "id": "label-pairs",
   "status": "PASS",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; close --dry-run: label change open, guard change blocked, both as tiny and as standard"
  },
  {
   "id": "config-and-stamp",
   "status": "PASS",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; loose config, config edit, check_rule, tester_rule and role patches do not lower the duty"
  },
  {
   "id": "old-cells",
   "status": "PASS",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; cells with no check_rule, live and archive, get the same decision as the installed program"
  },
  {
   "id": "unnamed-protected-path",
   "status": "FAIL",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; F2: capped cell with files [] and a guard commit with no trailer; door tests open, contract rov-duty says the whole feature owes the check"
  }
 ],
 "failure_signature": "unnamed-protected-path-free-when-cell-names-no-file",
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
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; agree at once, repair, three rounds, nothing new, repeat, two processes, second check cell and stale commit give the contract result"
  },
  {
   "id": "unnamed-file-after-pass",
   "status": "PASS",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; src/other.txt after the PASS blocks the door through proof.rs"
  },
  {
   "id": "final-diff-after-pass",
   "status": "FAIL",
   "evidence": "commit 0e8131fe16f93b9938d057d42ff695de24ca7a71; F1: an open cell names src/hooks/write_guard.txt, the guard changes after the PASS, door tests stays open; D3 owes the check in every lane"
  }
 ],
 "failure_signature": "guard-change-after-pass-hidden-by-open-cell",
 "fixability": "automatic",
 "confidence": "high"
}
```

