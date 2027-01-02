# vgr-7: the new rules against the real case, checked on 2027-01-02 at `c411dc9a1`

Result: each risky case keeps its refusal. vgr-5 needs one repair: the real case, a page cell declared with a glob, still owes a tester. vgr-6 holds.

Method: the old program (`.bee/bin/bee` of main, 2.148.0) and the new build ran the same steps in equal sandboxes made by `control-bee`. Each feature has guard code with its tester and the page cell `f-3`. "Owed" is the answer of `close --dry-run`.

| # | Case | Old | New |
|---|---|---|---|
| 1 | 13 lines, page `notes.md`, beside guard code | owed: the code of the other cell | free |
| 1 | 13 lines, page `write-guard.md` declared by name | preview refuses: no tester | free |
| 1 | 13 lines, the same page declared as `docs/knowledge/**`, the shape of vgr-3 | owed: the page name | **owed: the code of the other cell** |
| 2 | 30 lines | owed | owed: 30 changed lines |
| 2 | 13 lines: pages and `src/label.rs`; pages in a high-risk route | both owed | both owed: protected path; high-risk lane |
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
- Duty, one page is enough to make a cell pages-only: **no test is red** (83 passed). Only row 2 of the sandbox shows that a mixed cell still owes. A second build with the pages rule off: red `check_duty_frees_standard_work_only_with_proof_of_low_risk` and `check_duty_at_the_door_reads_the_final_diff_and_keeps_old_cells`.

Not checked: a live worker, the token saving, a rigor floor and a hard-gate flag at the close door (code read only).

```json vgr-5
{"schema": "judge-verdict/1", "verdict": "NEEDS_REVISION", "checks": [{"id": "small-pages-cell-owes-no-tester", "status": "FAIL", "evidence": "commit c411dc9a1: a cell that changed 13 lines of one page and declared docs/knowledge/** as vgr-3 did still owes a tester for the code of another cell; docs_page in check_duty.rs rejects a glob and facts() counts the declared globs. Declared by name the same change is free"}, {"id": "risky-work-keeps-the-duty", "status": "PASS", "evidence": "commit c411dc9a1: rows 2 of the table; no unit test holds the mixed cell"}, {"id": "knowledge-page-asks-for-a-new-run", "status": "PASS", "evidence": "commit c411dc9a1: row 3, the merge is refused and passes after a new run"}, {"id": "added-cell-needs-no-gate-others-refused", "status": "PASS", "evidence": "commit c411dc9a1: rows 4 and 5"}, {"id": "addition-is-in-the-audit-log", "status": "PASS", "evidence": "commit c411dc9a1: one gate row for each of the two added cells"}], "fixability": "automatic", "confidence": "high"}
```
```json vgr-6
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "brief-does-not-order-the-whole-plan", "status": "PASS", "evidence": "commit c411dc9a1: row 6, both plan lines are gone from the rendered brief"}, {"id": "no-text-asks-for-a-needless-tester-or-gate", "status": "PASS", "evidence": "commit c411dc9a1: the changed passages read, the other prompts and skills searched; the green run record of vgr-6 is at this commit"}, {"id": "risky-duty-text-unchanged", "status": "PASS", "evidence": "commit c411dc9a1: the diff adds the page sentence and leaves the always-owe list as it was"}], "fixability": "automatic", "confidence": "high"}
```
