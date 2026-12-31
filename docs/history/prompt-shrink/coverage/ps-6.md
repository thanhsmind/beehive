# Coverage: ps-6

Base `9f253eb96`. Each file was read one time, in full. 37 files: 25 changed, 12 kept. Words in the 36 markdown files: 21739 before, 17459 after.

| path | changed or kept | reason or what left |
|---|---|---|
| skills/bee-planning/playbooks/LICENSE.pstack | kept | Third-party license text; its notice must stay in full. |
| skills/bee-planning/playbooks/bugfix.md | kept | Class page compiled into the program. It holds only the situation line, the route for no fit and the proof floor. |
| skills/bee-planning/playbooks/content.md | kept | Compiled class page of one situation line and two routing and proof lines; nothing repeats inside it. |
| skills/bee-planning/playbooks/docs.md | kept | Compiled class page; the two situation lines are the triggers and deliverables. |
| skills/bee-planning/playbooks/feature.md | kept | Compiled class page; the two situation lines are the triggers and deliverables. |
| skills/bee-planning/playbooks/perf.md | kept | Compiled class page; already dense. |
| skills/bee-planning/playbooks/refactor.md | kept | Compiled class page; already dense. |
| skills/bee-planning/playbooks/release.md | kept | Compiled class page of one situation line and two routing and proof lines. |
| skills/bee-planning/playbooks/research.md | kept | Compiled class page; the four situation lines separate four read-only routes. |
| skills/bee-planning/playbooks/spike.md | kept | Holds the spike limit that `bee-planning` and the routing contract cite as `playbooks/spike.md`. |
| skills/bee-planning/playbooks/bugfix/bug-fix.md | changed | Left: reasons behind the steps, one second copy of the revert rule. Fixed a wrong pointer: the formal verify rerun is step 9 of the feature playbook, not step 8. |
| skills/bee-planning/playbooks/content/content.md | changed | Left: reasons in steps 2 and 3 and the long reason for naming no tool. Decision `8fd45bbb` stays. |
| skills/bee-planning/playbooks/docs/authoring-a-skill.md | changed | Left: reasons, "match tone to scope", the merge sentence in long form. The landing now points to `opening-a-pr.md` step 6. |
| skills/bee-planning/playbooks/docs/docs.md | changed | Left: the reason behind each step. The closing line on a second document stays. |
| skills/bee-planning/playbooks/feature/feature.md | changed | Left: reasons, one repeat of the class line, the second copy of the reason for delegation. Both formal skill names that a test pins stay. |
| skills/bee-planning/playbooks/feature/multi-phase-plan.md | changed | Left: the grouping rules that `plan-artifact.md` holds, the verify rules that the skeleton holds, reasons. The skeleton lost one reason clause only. |
| skills/bee-planning/playbooks/perf/hillclimb.md | changed | Left: trigger list, reasons, the second copy of the stop predicate and of the plateau and revert rules. |
| skills/bee-planning/playbooks/perf/perf-issue.md | changed | Left: general craft text in the eight strategy families and reasons. Each family name, its signal and its condition stay. |
| skills/bee-planning/playbooks/refactor/refactoring.md | changed | Left: trigger list, reasons, metaphors. |
| skills/bee-planning/playbooks/refactor/visual-parity.md | changed | Left: trigger list and reasons. |
| skills/bee-planning/playbooks/release/release.md | kept | Already short. Each reason in it is a project fact: the script is the release, a pushed tag is public, a rerun is safe. |
| skills/bee-planning/playbooks/research/eval.md | changed | Left: the reason behind each blinding rule, and rubric and label rules said two times. |
| skills/bee-planning/playbooks/research/investigation.md | changed | Left: trigger examples, reasons, and the status note that no guard enforces read-only (backlog `p-69bee217`). Decisions D3 and `f1ffa7bd` stay. |
| skills/bee-planning/playbooks/research/runtime-forensics.md | changed | Left: trigger examples and reasons. |
| skills/bee-planning/playbooks/research/trace-forensics.md | changed | Left: reasons and the general tool list. The artifact and symptom list stays, because the class line does not name leak or crash. |
| skills/bee-planning/playbooks/session/autonomous-run.md | changed | Left: reasons behind the steps, the long form of the uat rule. The merge and uat rule points to `opening-a-pr.md` step 6. |
| skills/bee-planning/playbooks/session/autopilot-full.md | changed | Left: trigger list, reasons, the long form of the uat rule. This file is now the home of the owner loop, the verdict lanes and the audit tick. |
| skills/bee-planning/playbooks/session/autopilot-stack.md | changed | Left: copies of the owner loop, audit tick, verdict lanes, patch-id check and countersign rule. Each is a pointer to `autopilot-full` or `shipping` now. |
| skills/bee-planning/playbooks/session/babysit.md | changed | Left: trigger list, history of past failures, reasons, the triage order said two times. |
| skills/bee-planning/playbooks/session/index.md | kept | Ten situation lines with a fixed format, one route to the steer recipes and the route for no fit. |
| skills/bee-planning/playbooks/session/opening-a-pr.md | changed | Left: reasons and the writing rules that `bee-technical-writing` holds. Step 6 is the home of the merge and uat rule and keeps its full text. |
| skills/bee-planning/playbooks/session/orchestrate.md | changed | Left: the measured anecdote, the summary of three rules, reasons, second copies of the window, audit and verifier rules. Fixed: the standing orders said both "every spawn verbatim" and "a local spawn may use the path". |
| skills/bee-planning/playbooks/session/pause-safely.md | changed | Left: reasons only. |
| skills/bee-planning/playbooks/session/session-pickup.md | changed | Left: the opening essay and reasons. "This playbook ends here" left, because step 5 follows it. |
| skills/bee-planning/playbooks/session/shipping.md | changed | Left: trigger list, metaphors, history, reasons, the long form of the uat rule. |
| skills/bee-planning/playbooks/session/worktree-cleanup.md | changed | Left: reasons and history. Each delete guard stays. |
| skills/bee-planning/playbooks/spike/prototype.md | changed | Left: trigger list, reasons, one of two copies of the closing line. The spike limits stay here too, because `bee orient` sends the reader to this file and not to the class page. |

## Lines that `compare.py` prints

- `bee close and worktree`, `bee close and` (four files): prose, not a command. The sentence "the bee close and worktree merge path" now names `bee worktree merge` and `bee close`.
- `69bee217` (investigation): a backlog id inside a status note, not a decision id.
- `bee herding` (autonomous-run): the command is still there; it was split over two lines and now reads `bee herding control-loop`.
- `--kind`, `bee dispatch prepare`, `bee writes no comment` (autopilot-stack): steps 1 and 4 point to `autopilot-full` steps 2 and 4, which hold them.
