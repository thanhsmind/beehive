# Delivery of parts A and B

**Verdict: FAIL.** The two defects of the first check are corrected. A further defect is open: three texts that agents read still open lanes with no owner ask. This breaks D7 and the pass criterion of `CONTEXT.md`: "No live text orders a principle name, a hat run by file count, a second blocker pass or an automatic blind lane." The program does what D1, D2, D3, D6 and D9 ask.

Candidate: `71c10caafa152ecf03d6f7fcb623122a55c7c659` on `wt/hat-once`. Base: `c4f619b1b` (main). Date: 2026-12-31. Tester: cell `hatonce-3`. The testers did not write the code.

The first check used `af916f5f9`. The second check looked only at the corrections, the live texts, the affected checks and the undo. It used the other results again: `git diff --stat 410c980da 71c10caaf` shows 32 files, all of them texts or generated files. `git diff --name-only 410c980da 71c10caaf -- packages scripts` is empty, so no Rust source changed.

## Open defect

### 3. Three live texts still open lanes with no owner ask (part B, D7)

- `skills/bee-figure-it-out/SKILL.md:47`. "For one-way-door design decisions, run `bee-architect` (it runs `bee-arena`) with diverse, isolated, opinionated candidates. Each runner goes out as `bee dispatch prepare … --role lane-1 --json`, then `--role lane-2` and `--role lane-3`, and `bee blind check` checks each blind brief."
- An agent gets there with no owner ask. `skills/bee-planning/playbooks/feature.md:10` and the same line in nine other index pages say: "No situation fits, or the work is large and cross-cutting: use bee-figure-it-out."
- What is wrong: `gates-and-delegation.md:157` says "No lane opens on the leader's own judgment". `bee-architect/SKILL.md:42` says that a playbook or another skill opens no lane unless the owner asked. Line 47 orders the lanes by name.
- Same cause: `skills/bee-planning/playbooks/feature/feature.md:58-61` ("When the implementation admits several valid shapes … run `bee-arena` instead") and `skills/bee-planning/playbooks/session/orchestrate.md:134-135` ("one-way door goes through `bee-arena`"). `bee-arena` sends one brief to `lane-1`, `lane-2` and `lane-3` and then runs a judge. PRD section 4.5 says that the leader does not open several independent solutions and cross-critique by itself.
- How to see it: `git grep -n -E "role lane-1|run .bee-arena|through .bee-arena" -- skills`.
- The four generated copies of `bee-figure-it-out` are equal to the source and hold the same order.
- State on main: the same text. The branch did not change these three files. The first check did not name them.

## Corrected defects

| Defect of the first check | Correction | What the second check saw |
|---|---|---|
| 1. `expertise/thinking.md:294` and `expertise/planning.md:84` ordered blind lanes and parallel workers | `71c10caaf` | Both pages now tell the leader to sketch the candidates alone. Lanes run only when the owner asks, and the pages point to "Blind lanes and convergence". This agrees with `gates-and-delegation.md:157`. |
| 2. `rationale-template.md:15` and `design-sketch.md:118` ordered a principle name | `5e9d50c64` | Both now ask for the reason of each decision. `expertise/architecture.md:3` now calls a principle name optional. |
| Note: `plan-artifact.md` said that the plan check IS the hat wave | `71c10caaf` | It now says that the plan check is the one self-check of the leader, and that the hats answer on the sketch. This agrees with the home text. |

A search for the old sentences in the source and in all generated copies finds nothing. The copies of the seven corrected files are equal to the source.

## What each step showed

The first check made these results on `af916f5f9`. They still hold, because no Rust source changed.

"Control" is the installed 2.141.0 on the same data. The candidate program was built from this checkout.

### Part A

| Step | Command | Output line |
|---|---|---|
| (a) Silent cap, arm `full` | `bee cells finish --id demo-4 …` with proof `green:unit` | `status capped`; the trace has no principle key |
| (a) Silent cap, arm `summary` | the same for `demo-1` | `status capped`; the trace has no principle key |
| (a) Silent cap, old arm `principles` | the same for `demo-11` and `demo-9` | `status capped`; the trace has no principle key |
| (a) Control, `demo-4` and `demo-11` | the same command in 2.141.0 | "the cap must answer which principle changed a decision"; the cell stays claimed |
| (b) Real principle, result `red` | `… --principle-used "bee-principle-the-deletion-test — …"` | "a red is fix-first, never a cap" |
| (b) Real principle, result `unverified` | the same | "the result must be one of green:live, green:unit, green:static, green:red-first" |
| (b) Real principle, result too weak | the same with `green:static` | "weaker than this cell's floor green:unit" |
| (b) Real principle, empty proof | the same | "must be a proof string" |
| (c) `--principle-used` | `demo-6`, valid proof | `principles_used: [{slug: bee-principle-the-deletion-test, changed: …}]` |
| (c) `--no-principle-used` | `demo-7`, valid proof | `no_principles_used: True` |
| (d) Report, one silent cell | `bee knowledge report` | "1 given cell(s) closed silent about principles"; no "never used" line. The control prints seven "never used" lines |
| (d) Report, silent, used and none | the same | "given to 3 cell(s), 2 answered" |
| (d) Old record that 2.141.0 wrote (`demo-10`) | the same | "given to 5 cell(s), 3 answered"; "earlier arms, not compared: principles 2 cell(s)" |
| (g) Reply after `bee orient`, no principle | `bee hook session-close`, event Stop | Only the playbook warning. The control gives both warnings |
| (g) The same, playbook opened | the same | No warning |

The arms `full` and `summary` came from real prepare records. The program no longer writes the arm `principles`, so those rows were added to the log by hand.

### Part B

| Step | Command | Output line |
|---|---|---|
| (e) High-risk gate, no ref | `bee gate --merge --approved true` | "Reason(s): no advisor_ref recorded. FIX: if the hats already answered for this scope, finish the plan and record their synthesis, with no new run … If no seat answered, run the five hats one time" |
| (e) After a plan edit | the same | "plan.md changed since the consult (sha256 mismatch)", with the same FIX |
| (e) Stale ref, automatic approval with bypass on | the same with `--actor auto` | The same refusal |
| (e) Same digest recorded again | `bee state advisor-ref record`, then the gate | `stale=false`; "Gates "shape" and "execution" set to true" |
| (f) Stale ref | `bee hook session-close` with `obligations_only` | "record their synthesis with no new run … If no seat answered, run the five hats one time" |
| (f) Bypass | `bee hook session-close`, event Stop, `gate_bypass` on | The same two cases. The control orders one advisor and `bee decisions log` |

(h) The home text is `gates-and-delegation.md`, "Hat wave". It has each point: the sketch before a solution, one answer for each seat, one plan by the leader, five seats for high-risk work also with an approved scope or a bypass, no trigger by file count, and the ref after the last plan edit. The generated copies are equal to the source, apart from the blocks that belong to one runtime.

(i) The second check searched `skills`, `packages/bee`, `expertise`, `docs/handbook`, `docs/knowledge/areas`, the Rust sources and the generated copies again. It found defect 3. It found no order to name a principle, and no order for one advisor in place of the hats, a second round, a second blocker pass or a follow-up spike.

(j) The diff weakens no proof floor and no gate condition. In `handlers_close.rs` only the refusal for silence and its helper are gone. In `set_gate.rs` only the text changed. No test was removed. The one changed fixture, `knowledge_ratchet.json`, became stricter (332 to 331).

## Affected checks

`bee test --affected --base main`, one run on `71c10caaf` with the program of this checkout: exit 0. The record `.bee/logs/test-results.json` names this commit and `green: true`.

- clippy with `-D warnings`: passed, 11.9 s.
- cargo test: passed, 36.5 s. It ran the full suite because no impact rule matches `knowledge_ratchet.json`.

No check is red, so no comparison with main was necessary.

## Undo

The tester reverted the commits of each part one at a time, newest first, with `git revert --no-commit`. At each conflict in a generated file, the trial kept the current version of that file and continued.

- **A alone** (`5e9d50c64`, then `134eb19a3`): no source file conflicts. Six generated files conflict, as expected: four `.bee-render.json`, `.bee/onboarding.json` and `release-manifest.json`.
- **B alone** (`71c10caaf`, `03c2c6476`, then `f8c5ceb96`): no source file conflicts. The same six generated files conflict, as expected.

After a real undo, generate these six files again. After each trial the exact files were restored, HEAD was the same and the worktree was clean. The reverted trees were not built or tested.

## Source lines outside parts A and B

None. `skills/bee-swarming/SKILL.md:69` (the removed `map_action` promise) and the handbook pages look separate, but PRD section 6 gives the first to part B, and the second points to the hat home.

## Not proven

- Codex and Windows. No run used them.
- That a real leader asks the hats at the correct time.
- The time that this change saves.
- That a digest came from hats. bee cannot check it.
- The stale-ref text in a live Pi session. Only the Pi extension sends `obligations_only`; the tester sent the same payload to the real hook command.

## Notes, not defects

- `skills/bee-blast-radius/SKILL.md:47` also uses `bee-arena`, but the owner asks for that skill by name or by its question.
- `skills/bee-planning/playbooks/research/eval.md:46` runs parallel candidates because the comparison is the task.

## Throwaway project

`.bee/tmp/hat-once-tester` in this worktree: 4.7 MB, 634 files without `.git`. The onboarding wrote its skills. The scripts and outputs are in `.bee/tmp/hat-once-tester-out` (1 MB). Nothing was removed.
