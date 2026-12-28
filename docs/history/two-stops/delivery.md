# Two stops: delivery

## What is different

- The owner has two stops: the scope of `standard` and `high-risk` work (or a route with a hard-gate flag), and the acceptance.
- `--actor auto` never approves the scope gate `context`. It records `shape` and `execution` after the owner answered, and at once on `tiny` and `small` work.
- `tiny` and `small` work needs no separate tester. One `bee test --affected` run proves it. The tester cell stays owed where the feature has no worktree or the project declares no `commands.test`.
- `bee gate --merge --approved true` runs the preview and the conflict derive when they are missing or old, and adds the packet cells.
- `gate_bypass` decides only about a secret-file read and a review P1 finding.
- The herding loop needs no bypass level. It runs `tiny` and `small` work and parks `standard` and `high-risk` work at the scope stop. The `route` role needs only the owner enable marker to start a review.
- Refusal texts of the pair check and of the owner-first and advisor doors say what is true on the merged path. The help of `bee gate` names what the merged command does.

## Knowledge pages

| Page | Why it changed |
|---|---|
| `areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` | The tester pair is owed by lane (ts-1). |
| `areas/verify-pipeline/overview.md` | The same lane rule at merge and close (ts-1). |
| `areas/workflow-state/gates.md` | The scope stop, the merged command, the pairing rule of the preview, and the gate steps that read the level. |
| `areas/workflow-state/workflow-records-and-projections.md` | `--bypass-level` is optional and the level decides no plan gate (ts-2). |
| `areas/workflow-state/overview.md` | The `gate_bypass` level row said that the level decides who approves the plan gates. |
| `areas/workflow-state/review-sessions.md` | The `route` carve-out no longer needs a bypass level. |
| `areas/workflow-state/workspace-protocol.md` | The boundary names go in the scope message, not in a bypass-dependent gate message. |
| `areas/bee-herding/overview.md` | The `route` role no longer needs a bypass level. |
| `areas/hook-runtime/advisories-and-turn-control.md` | The stop net fires at each level other than `off`, and only with no open scope stop. |
| `areas/doctrine-layer/lane-and-working-discipline.md` | The small-lane approval is recorded, not asked. |
| `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` | The rule index rows of the two changed rules, and the `tiny`/`small` gate sentence. |

## Word counts

The count is `wc -w` on the changed files of `packages/bee` and `skills`, before and after this cell.

| Files | Before | After |
|---|---|---|
| all changed files | 64411 | 62777 |
| `packages/bee/LEADER.md` | 3026 | 3002 |
| `skills/bee-hive/references/gates-and-delegation.md` | 7364 | 6432 |
| `skills/bee-hive/references/go-mode.md` | 1896 | 1531 |
| `packages/bee/playbooks/leader-detail.md` | 1759 | 1869 |
| `packages/bee/playbooks/verb-shapes.md` | 1226 | 1294 |

The last two grew: they now hold the scope message and the merged command.

## Not proven

- No leader followed these texts in a live run.
- The herding loop did not run without a bypass level.
- `packages/bee/AGENTS.block.md` still says `Never approve a gate, push, merge or release without the user.` A leader who records `shape` and `execution` by auto reads a sentence that says the opposite. This cell did not change it, because a hard reminder must not get weaker.
