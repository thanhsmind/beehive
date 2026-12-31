# Delivery of parts A and B

**Verdict: FAIL.** The program does what D1, D2, D3, D6 and D9 ask. Two texts that agents read still break a pass criterion of `CONTEXT.md`: "No live text orders a principle name, a hat run by file count, a second blocker pass or an automatic blind lane."

Candidate: `af916f5f9` on `wt/hat-once`. Base: `c4f619b1b` (main). Date: 2026-12-31. Tester: cell `hatonce-3`. The tester did not write the code.

## Defects

### 1. A live text still orders blind lanes with no owner ask (part B, D7)

- `expertise/thinking.md:294`, and its copy `.bee/expertise/thinking.md:294`.
- What is wrong: "In bee the candidates go out as blind lanes, each as `bee dispatch prepare --runtime claude --kind advisor --role lane-1 --json`". The skill `bee-principle-exhaust-the-design-space` now says that lanes run only when the owner asks. Its Depth line sends the reader to this section, which says the opposite.
- Same cause: `expertise/planning.md:84` and its copy. "Fan out 2-3 parallel read-only workers" for each open standard or high-risk shape. `thinking.md:298` calls these constraints "the lane constraints".
- How to see it: run `bee principle show bee-principle-exhaust-the-design-space`, then open the section that its Depth line names. The onboarding also put this text in the throwaway project.
- State on main: the same text. Commit `03c2c6476` corrected the skill and not this page.

### 2. Two live texts still order a principle name (part A, D1)

- `skills/bee-architect/references/rationale-template.md:15`: "Cite the principle behind each decision (e.g., `per boundary-discipline`)".
- `skills/bee-planning/references/design-sketch.md:118`: "Cite the principle behind each decision; never restate it."
- The four generated copies of each file hold the same line.
- What is wrong: D1 says that the texts that order a leader, a worker or a tester to name principles go. These two order it in a design document. The effect is small: no command refuses a design without the name.
- How to see it: `git grep -n "Cite the principle" -- skills`.
- State on main: the same text.

## What each step showed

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

(i) The search covered `skills`, `packages/bee`, `expertise`, `docs/handbook`, `docs/knowledge/areas`, the Rust sources and the generated copies. It found the two defects above. It found no order for one advisor in place of the hats, a second round, a second blocker pass or a follow-up spike.

(j) The diff weakens no proof floor and no gate condition. In `handlers_close.rs` only the refusal for silence and its helper are gone. In `set_gate.rs` only the text changed. No test was removed. The one changed fixture, `knowledge_ratchet.json`, became stricter (332 to 331).

## Affected checks

`bee test --affected --base main`, one run with the candidate program: exit 0.

- clippy with `-D warnings`: passed, 13.8 s.
- cargo test: passed, 36.5 s. It ran the full suite because no impact rule matches `knowledge_ratchet.json`.

No check is red, so no comparison with main was necessary.

## Undo

- **A alone** (`git revert --no-commit 134eb19a3`): no source file conflicts. Six generated files conflict, as expected: four `.bee-render.json`, `.bee/onboarding.json` and `release-manifest.json`. Then `git revert --abort`.
- **B alone** (`git revert --no-commit 03c2c6476 f8c5ceb96`): no conflict. Outside this folder the tree is equal to `134eb19a3`. Then a restore of the 88 files.

The worktree was clean after each one. The reverted trees were not built or tested.

## Source lines outside parts A and B

None. `skills/bee-swarming/SKILL.md:69` (the removed `map_action` promise) and the handbook pages look separate, but PRD section 6 gives the first to part B, and the second points to the hat home.

## Not proven

- Codex and Windows. No run used them.
- That a real leader asks the hats at the correct time.
- The time that this change saves.
- That a digest came from hats. bee cannot check it.
- The stale-ref text in a live Pi session. Only the Pi extension sends `obligations_only`; the tester sent the same payload to the real hook command.

## Note, not a defect

`skills/bee-planning/references/plan-artifact.md:280` still says that the plan check for standard and high-risk work IS the hat wave. The next lines and the home text make it the self-check of the leader.

## Throwaway project

`.bee/tmp/hat-once-tester` in this worktree: 4.7 MB, 634 files without `.git`. The onboarding wrote its skills. The scripts and outputs are in `.bee/tmp/hat-once-tester-out` (1 MB). Nothing was removed.
