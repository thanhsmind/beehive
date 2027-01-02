# vgr-7: the new rules against the real case, checked on 2027-01-02 at `63677a7e4`

Result: vgr-3, vgr-5 and vgr-6 hold at `f39307df0` (last section). At `63677a7e4` vgr-5 and vgr-6 held, and each risky case kept its refusal. The one failed criterion, a page cell declared with a glob that still owed a tester, is repaired by `63677a7e4`.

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

## Recheck before the merge

Read at `f39307df0` against `63677a7e4`; no sandbox and no fault ran again.
- vgr-5: `check_duty.rs` (D3) and the input rule (D4) did not change. `gates_approved_with_plan` (D5) gives the same answers. One case is stricter: an unreadable lane record is now refused, where the old code fell back to `state.json`. The new plan check at dispatch, cap and merge only adds a refusal.
- vgr-6: the brief, the Leader text, the playbook, the swarming skill and `cells.md` are the same as at `c411dc9a1`. The changed planning and routing texts only forbid a write to an approved plan; none asks for a tester or a gate that D3 or D5 removed.
- vgr-3: its six pages are the same as at `e20b2a52c`. The later pages and the one new unit test make no sentence of them untrue.
- Advice: the first part of `delivery.md` says that no program line changed and that the later commits hold only documents. That is true for part 1 only; parts 2 and 3 list their own code commits.

```json vgr-3
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "reader-learns-unit-tests-run-before-merge", "status": "PASS", "evidence": "commit f39307df0: overview.md is unchanged since e20b2a52c, and test_impact.always still runs --bin bee with no filter"}, {"id": "no-reason-names-a-core-case", "status": "PASS", "evidence": "commit f39307df0: the five pattern pages are unchanged since e20b2a52c; the one new unit test covers none of the five gaps"}], "fixability": "automatic", "confidence": "high"}
```
```json vgr-5
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "small-pages-cell-owes-no-tester", "status": "PASS", "evidence": "commit f39307df0: check_duty.rs is unchanged since 63677a7e4, where row 1 R was free"}, {"id": "risky-work-keeps-the-duty", "status": "PASS", "evidence": "commit f39307df0: check_duty.rs is unchanged since 63677a7e4, where rows 2 R still owed"}, {"id": "knowledge-page-asks-for-a-new-run", "status": "PASS", "evidence": "commit f39307df0: the input rule is unchanged; the new merge check runs before it and can only refuse; row 3 is reused"}, {"id": "added-cell-needs-no-gate-others-refused", "status": "PASS", "evidence": "commit f39307df0: read: the split of gates_approved_with_plan keeps both gates and the digest compare, and refuses an unreadable record; fits_without_gate is unchanged; rows 4 and 5 are reused"}, {"id": "addition-is-in-the-audit-log", "status": "PASS", "evidence": "commit f39307df0: record_added_cell is unchanged; one gate row for each added cell, reused from c411dc9a1"}], "fixability": "automatic", "confidence": "high"}
```
```json vgr-6
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "brief-does-not-order-the-whole-plan", "status": "PASS", "evidence": "commit f39307df0: worker-cell.md is unchanged since c411dc9a1, and the prepare.rs diff adds only the plan check; row 6 is reused"}, {"id": "no-text-asks-for-a-needless-tester-or-gate", "status": "PASS", "evidence": "commit f39307df0: the three changed skill texts read; they ask for a new approval only when plan.md itself changes"}, {"id": "risky-duty-text-unchanged", "status": "PASS", "evidence": "commit f39307df0: the Leader text with the always-owe list is unchanged since c411dc9a1"}], "fixability": "automatic", "confidence": "high"}
```
