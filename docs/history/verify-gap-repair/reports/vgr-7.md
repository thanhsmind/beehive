# vgr-7: the new rules against the real case, checked on 2027-01-02 at `63677a7e4`

Result: vgr-5 and vgr-6 hold, and each risky case keeps its refusal. The one failed criterion, a page cell declared with a glob that still owed a tester, is repaired by `63677a7e4`.

Method: the old program (`.bee/bin/bee` of main, 2.148.0) and the new build ran the same steps in equal sandboxes made by `control-bee`. Each feature has guard code with its tester and the page cell `f-3`. "Owed" is the answer of `close --dry-run`. Rows marked R ran again on the new build at `63677a7e4`. All other rows, and all old answers, are from `c411dc9a1`; only `check_duty.rs` changed in the program after it.

| # | Case | Old | New |
|---|---|---|---|
| 1 | 13 lines, page `notes.md`, beside guard code | owed: the code of the other cell | free |
| 1 | 13 lines, page `write-guard.md` declared by name | preview refuses: no tester | free |
| 1 R | 13 lines, the same page declared as `docs/knowledge/**`, alone or with a history page as vgr-3 did | owed: the page name | free (at `c411dc9a1` owed: the code of the other cell) |
| 2 | 30 lines | owed | owed: 30 changed lines |
| 2 R | 13 lines: a page and `src/label.rs`, declared by name; or as `docs/knowledge/**` and `src/label.rs` | owed; glob not run | both owed: protected path |
| 2 R | 13 lines, high-risk route, page declared by name (not run again); or as `docs/knowledge/**` | owed; glob not run | both owed: high-risk lane |
| 3 | mapped knowledge page changed after a green run | merges | refused, `WORKTREE_MERGE_FULL_SUITE_STALE`; merges after a new run. A history page asks for none |
| 4 | check cell added to an approved plan | refused; then 4 bee commands, a plan edit and a commit; dispatch accepts it | 1 command, 1 audit row; dispatch accepts it |
| 5 | code cell not in the packet; page that no cell names | refused | refused, and the text names the two free kinds |
| 5 | check cell after a change of `plan.md` | refused | refused, stale preview |
| 5 | update of an added page cell to code or to an unnamed page | no such cell | refused; a new title passes |
| 6 | worker brief | orders `plan.md` two times | only a section that the cell names |

The four commands are two gates taken back, `plan-rev bump` and `gate --merge`. A real plan adds the conflict verdicts (20 for vgr-4). The brief itself did not shrink here: 11591 to 11633 bytes. The gain is the plan that the worker no longer reads.

Faults (the code is restored, `git diff HEAD` on `packages` is empty):
- Input rule, knowledge pages ignored: red `test_inputs_a_compiled_prompt_and_a_mapped_knowledge_page_count`.
- Added cell, any page accepted: red `added_cell_needs_no_gate_only_for_a_check_or_a_named_page`.
- Duty, `any()` in place of `all()` in `pages_only`, R: red `check_duty_at_the_door_reads_the_final_diff_and_keeps_old_cells` (84 passed, 1 failed; the mixed cell is missing from the owed list). At `c411dc9a1` no test was red. With the pages rule off, at `c411dc9a1`: red in the same test and `check_duty_frees_standard_work_only_with_proof_of_low_risk`.

Not checked: a live worker, the token saving, a rigor floor and a hard-gate flag at the close door (code read only).

```json vgr-5
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "small-pages-cell-owes-no-tester", "status": "PASS", "evidence": "commit 63677a7e4: row 1 R, a cell that changed 13 lines of one page and declared docs/knowledge/** owes no tester, alone or with a history page; declared by name it was free at c411dc9a1"}, {"id": "risky-work-keeps-the-duty", "status": "PASS", "evidence": "commit 63677a7e4: rows 2 R, the mixed cell and the high-risk route still owe, also with a glob; the door test turns red when one page is enough. The 30-line row is from c411dc9a1"}, {"id": "knowledge-page-asks-for-a-new-run", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, the code of this rule did not change; row 3, the merge is refused and passes after a new run"}, {"id": "added-cell-needs-no-gate-others-refused", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, the code of this rule did not change; rows 4 and 5"}, {"id": "addition-is-in-the-audit-log", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, the code of this rule did not change; one gate row for each of the two added cells"}], "fixability": "automatic", "confidence": "high"}
```
```json vgr-6
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "brief-does-not-order-the-whole-plan", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, no text changed after it; row 6, both plan lines are gone from the rendered brief"}, {"id": "no-text-asks-for-a-needless-tester-or-gate", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, no text changed after it; the changed passages read, the other prompts and skills searched; the green run record of vgr-6 is at c411dc9a1"}, {"id": "risky-duty-text-unchanged", "status": "PASS", "evidence": "commit 63677a7e4: reused from c411dc9a1, no text changed after it; the diff adds the page sentence and leaves the always-owe list as it was"}], "fixability": "automatic", "confidence": "high"}
```
