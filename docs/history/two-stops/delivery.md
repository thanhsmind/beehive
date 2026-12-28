# Two stops: delivery

## What is different

- The owner has two stops: the scope of `standard` and `high-risk` work (or a route with a hard-gate flag), and the acceptance.
- `--actor auto` never approves the scope gate `context`. It records `shape` and `execution` after the owner answered, and at once on `tiny` and `small` work.
- `tiny` and `small` work needs no separate tester. One `bee test --affected` run proves it. The tester cell stays owed where the feature has no worktree or the project declares no `commands.test`.
- `bee gate --merge --approved true` runs the preview and the conflict derive when they are missing or old, and adds the packet cells.
- `gate_bypass` no longer decides about the gates of the plan. It decides about a secret-file read and a review P1 finding, and `full` or `total` is one of the two arming conditions of the unattended review of bee-herding.
- The herding loop needs no bypass level. It runs `tiny` and `small` work and parks `standard` and `high-risk` work at the scope stop. The `route` role keeps its two arming conditions: the owner enable marker, and `gate_bypass` `full` or `total`.
- The hard reminder in the `AGENTS.md` block says `Never answer the scope or the acceptance for the user. Never push, merge or release without the user.`
- Refusal texts of the pair check and of the owner-first and advisor doors say what is true on the merged path. The help of `bee gate` names what the merged command does.

## Knowledge pages

| Page | Why it changed |
|---|---|
| `areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` | The tester pair is owed by lane (ts-1). |
| `areas/verify-pipeline/overview.md` | The same lane rule at merge and close (ts-1). |
| `areas/workflow-state/gates.md` | The scope stop, the merged command, the pairing rule of the preview, and the gate steps that read the level. |
| `areas/workflow-state/workflow-records-and-projections.md` | `--bypass-level` is optional and the level decides no plan gate (ts-2). |
| `areas/workflow-state/overview.md` | The `gate_bypass` level row said that the level decides who approves the plan gates. It also names the arming condition. |
| `areas/workflow-state/workspace-protocol.md` | The boundary names go in the scope message, not in a bypass-dependent gate message. |
| `areas/hook-runtime/advisories-and-turn-control.md` | The stop net fires at each level other than `off`, and only with no open scope stop. |
| `areas/doctrine-layer/lane-and-working-discipline.md` | The small-lane approval is recorded, not asked. |
| `areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` | The rule index rows of the two changed rules, and the `tiny`/`small` gate sentence. |

## Texts outside the knowledge pages

A later round corrected texts that still said the opposite of the code: `README.md` (10164 to 9716 words), `packages/bee/LEADER.md` (the review gate, and the tester for hard-gate work and for small code with no test record), the tester sentences of `bee-planning`, `bee-swarming` and `bee-tdd`, and the gate sentences of the mini-brief template and the swarming reference.

Pages of `docs/product-description/`: `foundations/gates.md`, `foundations/session.md`, `glossary.md`, `lifecycle/shaping.md`, `lifecycle/planning.md`, `reviews/reviewing.md`, `cross-cutting/configuration.md`, `cross-cutting/skills-layer.md`, and the rows of `verification/foundations.md`, `verification/lifecycle.md` and `verification/cross-cutting.md` that said a level approves a plan gate.

## Word counts

The count is `wc -w` on the changed files of `packages/bee` and `skills`, before and after this cell.

| Files | Before | After |
|---|---|---|
| all changed files | 56793 | 55325 |
| `packages/bee/LEADER.md` | 3026 | 3019 |
| `skills/bee-hive/references/gates-and-delegation.md` | 7364 | 6448 |
| `skills/bee-hive/references/go-mode.md` | 1896 | 1531 |
| `packages/bee/playbooks/leader-detail.md` | 1759 | 1869 |
| `packages/bee/playbooks/verb-shapes.md` | 1226 | 1294 |

The last two grew: they now hold the scope message and the merged command.

## Not proven

- No leader followed these texts in a live run.
- The herding loop did not run without a bypass level.
- The `route` role did not run.
- The changed verification rows of the product description did not run.
