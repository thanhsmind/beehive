# Delivery of parts A and B

**Verdict: PASS.** Defects 1 to 6 of the earlier checks are corrected. No defect is open. The affected checks are green on the candidate. A and B each revert alone with no source conflict. "Not proven" names what no run showed.

Candidate: `a5b863a665f1c88464f54a17a5f61ae7487f3812` on `wt/hat-once`. Base: `c4f619b1b` (main). Date: 2026-12-31. Tester: cell `hatonce-3`. The testers did not write the code.

The checks used these commits, in this order: `af916f5f9`, `71c10caaf`, `317e881c7` and `a5b863a66`. This fourth check looked only at defects 4 to 6, the live texts, the affected checks and the undo. It used the other results again: `git diff --stat 2f5486075 a5b863a66` shows 19 files, all of them skill texts or generated files. `git diff --name-only 410c980da a5b863a66 -- packages scripts` is empty, so no Rust source changed after the first check.

## Corrected defects

| Defect of an earlier check | Correction | What the tester saw |
|---|---|---|
| 1. `expertise/thinking.md:294` and `expertise/planning.md:84` ordered blind lanes and parallel workers | `71c10caaf` | Both pages now tell the leader to sketch the candidates alone. Lanes run only when the owner asks, and the pages point to "Blind lanes and convergence". This agrees with `gates-and-delegation.md:157`. |
| 2. `rationale-template.md:15` and `design-sketch.md:118` ordered a principle name | `5e9d50c64` | Both now ask for the reason of each decision. `expertise/architecture.md:3` now calls a principle name optional. |
| 3. `bee-figure-it-out/SKILL.md:47`, `feature.md:58-61` and `orchestrate.md:134-135` opened lanes or an arena with no owner ask | `317e881c7` | The leader now compares the candidates alone. Lanes, runners and `bee-arena` open only when the owner asks. `bee-arena/SKILL.md` and `bee-blast-radius/SKILL.md` have the same rule, and `bug-fix.md`, `refactoring.md`, `multi-phase-plan.md` and `opening-a-pr.md` agree. This agrees with `gates-and-delegation.md:157`. |
| 4. The description of `bee-architect` had 310 characters, so the affected checks were red | `a5b863a66` | The description has 289 characters; the limit is 300. The full suite is green. |
| 5. `bee-architect/SKILL.md:60` ran `bee-interrogate` over the sketch with no owner ask | `a5b863a66` | The leader now presses on the sketch alone, one time. `bee-interrogate` runs only when the owner asks. `go-mode.md:63` now has the same limit for the second opinion. This agrees with "One self-check of the plan" and "When lanes open" in `gates-and-delegation.md`. |
| 6. `trace.md:134-135` ordered a principle name | `54d68aec7` | The text now says "A finding needs its reason, not the name of a principle." |
| Note: `plan-artifact.md` said that the plan check IS the hat wave | `71c10caaf` | It now says that the plan check is the one self-check of the leader, and that the hats answer on the sketch. This agrees with the home text. |

A search for the old sentences of defects 4 to 6 in the generated copies finds nothing. The copies of the three newly corrected files are equal to the source. `.claude/skills/bee-researching` has no `trace.md`: it is a short page that loads the skill from the hub, and main has the same. The third check compared the copies of the files that were corrected before.

The tester read each text that calls `bee-arena`, `bee-architect` or `bee-interrogate`:

- `feature.md`, `bug-fix.md`, `refactoring.md`, `orchestrate.md`, `opening-a-pr.md`, `multi-phase-plan.md`, `bee-figure-it-out` and `bee-blast-radius` open runners or reviewers only when the owner asks.
- `perf-issue.md`, `prototype.md`, `investigation.md` and `bee-comment-review` send the leader to `bee-architect` only. That skill opens no lane and no reviewer without an owner ask.
- `steer-recipes.md` starts from words of the owner. `trace.md` sends reviewers only when the user asks for a verdict on an architecture. `worktree-cleanup.md` names an arena but does not open one.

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

(i) The fourth check searched `skills`, `packages/bee`, `expertise`, `docs/handbook`, `docs/knowledge/areas` and the Rust sources again, also across line breaks. It found no order for a principle name, one advisor in place of the hats, a hat run by file count, a second blocker pass, an automatic blind lane or a follow-up spike.

(j) The diff weakens no proof floor and no gate condition. In `handlers_close.rs` only the refusal for silence and its helper are gone. In `set_gate.rs` only the text changed. No test was removed. The one changed fixture, `knowledge_ratchet.json`, became stricter (332 to 331).

## Affected checks

`bee test --affected --base main`, one run on `a5b863a66` with the program of this checkout: exit 0. The record `.bee/logs/test-results.json` names this commit and `green: true`.

- clippy with `-D warnings`: passed, 11.9 s.
- cargo test: passed, 36.7 s. It ran the full suite because no impact rule matches `knowledge_ratchet.json`.

## Undo

The tester reverted the commits of each part one at a time, newest first, with `git revert --no-commit`. At each conflict in a generated file, the trial kept the current version of that file and continued.

- **A alone** (`54d68aec7`, `5e9d50c64`, then `134eb19a3`): no source file conflicts. Six generated files conflict, as expected: four `.bee-render.json`, `.bee/onboarding.json` and `release-manifest.json`.
- **B alone** (`a5b863a66`, `317e881c7`, `71c10caaf`, `03c2c6476`, then `f8c5ceb96`): no source file conflicts. The same six generated files conflict, as expected.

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

- `skills/bee-architect/SKILL.md:90` says "Return to Phase B and open the lanes again" after a sketch is scrapped. The tester does not count it as a defect: it sends the leader back to Phase B, and line 42 there says "open no lane unless the owner asked". The words "again, when the owner asked for lanes" would be clearer. Main has the same line.
- `skills/bee-planning/playbooks/research/eval.md:46` runs parallel candidates because the comparison is the task.

## Throwaway project

`.bee/tmp/hat-once-tester` in this worktree: 4.7 MB, 634 files without `.git`. The onboarding wrote its skills. The scripts and outputs are in `.bee/tmp/hat-once-tester-out` (1 MB). Nothing was removed.
