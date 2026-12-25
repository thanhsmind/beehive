# principles-full-text — delivery

Feature: a worker gets the full text of the principles that fit its cell, the leader can add skills per cell, and bee records what was given, loaded and used. Decisions are cited as D-numbers from `CONTEXT.md`.

## What changed

- bee holds every principle text in its own program; `bee principle show` prints one with no hub and records the load (D1, D3). Commit `28f9ca184`.
- A cell has an optional field `skills`, shown in the gate preview (D2). Commit `a7566c22f`.
- The worker prompt carries the chosen skills and the first principles of the class in full, and one line for each other principle. The control arm, now `summary`, keeps the lines and the chosen skills and gets half of the cells (D1, D3, D5). Commit `3b80e58c0`.
- `bee knowledge report` compares `full` with `summary`, counts the old arms apart, and counts given, listed, loaded and used per principle (D4). Commit `78166e732`.
- Leaders and workers are told how to use `skills`; the two principle config keys are documented. Commit `b366bae38`.
- The registry entry of `bee principle show` has no required field, because the CLI-shape guard of a bee session refused the form with a plain id. The skills rule of the planning skill is now before the approval. Commit `574b37a8a` (pft-9).
- The worker brief lost the words "and nothing else survives" (pft-1). The same section still says that all that is not on disk is lost.

## Proof

Each line is the proof its cell recorded at cap; none was run again for this page.

- pft-1: unit tests for principle, catalog and mailbox, 401 passed; clippy with `-D warnings`.
- pft-2: unit tests for cells and plan packets, 607 passed; `registry_contracts` 14 passed; clippy.
- pft-3: unit tests for drivers, principle, cells and templates, 1285 passed; clippy.
- pft-4: knowledge unit tests 221 passed, `knowledge_outcomes` 10, `knowledge_in_the_flow_e2e` 2; clippy.
- pft-5: `instruction_laws` 10 passed, `principle_index_parity` 5 passed.
- pft-6, by a tester that did not write the code, commit `9e0295db4`: the real program with no hub in both arms (`worker_skills_block`, 3 passed) and drivers unit tests, 618 passed.
- pft-9: guard, principle, signature, ratchet, test map and rule tests passed.
- Full suite: the first run, at `8291b5338`, was red in four tests. pft-9 repaired them. The next run, at `574b37a8a`, was green: clippy and all tests. The commits after it change only documents and rendered skill copies, and the suite was green again on them.

## Concepts changed

- `docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md` — the home of the block, the arms and the ranking.
- `docs/knowledge/areas/doctrine-layer/per-task-route-tester-pairing-and-proof-floors.md` — now points to the two homes instead of describing the old block.
- `docs/knowledge/areas/workflow-state/cells-completion-judge-and-archive.md` — which arms owe a principle answer.
- `docs/knowledge/areas/workflow-state/dispatch.md` — points to the homes.
- `docs/knowledge/areas/okf-profile/critical-bar.md` — the report arms and the delivery counts (changed by pft-4 and pft-9).
- `docs/knowledge/areas/workflow-state/cells-authoring-and-revision.md` — the `skills` field (changed by pft-2).
- Two files in `docs/knowledge/patterns/` — the line numbers of their sample sources (changed by pft-9).

## Not covered

- No run of a cap answer with the real program; only unit tests cover it.
- No live dispatch to a model worker, so there is no evidence yet that the full texts change what a worker does. The report states the arms comparable at 30 closed cells each, and the owner then decides on the control arm (D5).
- `principles_cap` is read from the worker's checkout and `principles_holdout_percent` from the control root; a cap set only in the main checkout's local overlay does not reach a worktree cell.
- Domain skills for other projects, the hub's use count, and the text of `bee orient` and the session preamble are out of scope.
- The installed `.bee/bin/bee` carries the feature only after a rebuild and reinstall.
- pft-6 reported that `cargo clippy --all-targets` fails in fleet test code that this branch does not change, and that each drivers test run in a worktree adds one gather row to the control root's dispatch log.
