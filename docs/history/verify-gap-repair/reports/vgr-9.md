# vgr-9: the frozen plan against the real script, checked on 2027-01-02 at `48e332da5`

Result: the gap is closed. The same script that the old program lets through to main is refused by the new one at dispatch, cap and merge, and both ways out work.

Method: `control-bee` sandboxes, an approved plan in a feature worktree, then `python3 script.txt`, which opens and rewrites `plan.md`. Old is `.bee/bin/bee` of main (2.148.0), new is the build of this commit. The old sandbox needed the worker prompt file of main. Dispatch, cap and merge run from the main checkout of the sandbox.

| Step after the script | Old | New |
|---|---|---|
| PreToolUse hook on the script | passes | passes (a direct edit is refused) |
| `dispatch prepare --claim` | claims the cell | `PLAN_CHANGED_AFTER_APPROVAL`; cell open, no reservation |
| `cells cap` of a claimed cell | capped | same refusal; cell stays claimed |
| `worktree merge` | merges the changed plan, after the other doors were settled | same refusal; HEAD and files of main unchanged |
| Way out 1: restore the file, dispatch | not run | claims the cell |
| Way out 2: gate back, edit, preview, `gate --merge`, dispatch | not run | claims the cell; the merge then passes |

Fault: `==` to `!=` in the digest compare of `plan_changed_refusal`. Red: `added_cell_needs_no_gate_only_for_a_check_or_a_named_page` (84 passed, 1 failed). The code is restored; `git diff HEAD -- packages` is empty. That test covers the compare; only this sandbox run covers the three call sites.

Advice, not a block: when the script's change is already committed, the printed `git checkout -- plan.md` restores nothing and the refusal stays. Way out 2 worked from that state. The refusal text of the write guard still says "stamp a revision"; it means `plan-rev bump`, not a write into the file.

```json vgr-8
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "changed-plan-refused-at-three-doors", "status": "PASS", "evidence": "commit 48e332da5: dispatch, cap and worktree merge refuse with PLAN_CHANGED_AFTER_APPROVAL after the script edit; cell status, reservations and main are unchanged; the old program passes all three"}, {"id": "both-ways-out-work", "status": "PASS", "evidence": "commit 48e332da5: dispatch claims the cell after the restore, and again after gate back, edit and a new approval; the merge then passes"}, {"id": "compare-is-tested", "status": "PASS", "evidence": "commit 48e332da5: the inverted compare turns added_cell_needs_no_gate_only_for_a_check_or_a_named_page red; code restored"}], "fixability": "automatic", "confidence": "high"}
```
```json vgr-10
{"schema": "judge-verdict/1", "verdict": "PASS", "checks": [{"id": "no-skill-text-permits-a-write", "status": "PASS", "evidence": "commit 48e332da5: a search of skills, handbook and knowledge for the stamp permission finds none; the three changed skill texts read"}, {"id": "copies-match", "status": "PASS", "evidence": "commit 48e332da5: the three changed skill files are byte-equal in .agents, .claude, .claude-plugin and .codex-plugin"}], "fixability": "automatic", "confidence": "high"}
```
