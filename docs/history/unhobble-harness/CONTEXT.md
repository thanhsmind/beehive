# unhobble-harness — CONTEXT

## Asked

Owner request (2026-12-09, sup-20261209-0c26): "Review và apply vào improve
beehive harness https://claude.dev/blog/unhobbling-agent-harnesses/".

## Found

The article (Lance Martin, 2026-12-08) names harness anti-patterns that
hobble frontier models. Three read-only audits mapped them to bee. The
full map is in `audit.md` in this folder.

- bee is clean on boosters and reasoning scaffolds. Shipped worker and
  leader text has no IMPORTANT, MUST or ALWAYS boosters and no
  "think step by step" scaffold.
- Two passages order a re-run of proof after advice:
  `skills/bee-swarming/references/swarming-reference.md:309` and
  `skills/bee-swarming/references/worker-details.md:292`. They conflict
  with "read the recorded proof; never re-run it" at
  `swarming-reference.md:265`. This is a verification ritual.
- The skill-authoring template tells authors to write "MUST" / "NEVER"
  and "When X, IMMEDIATELY do Y"
  (`skills/bee-writing-skills/references/creation-log-template.md:51-52`).
- Some worker rules have no "when" or "why": the search rule
  (`packages/bee/prompts/worker-cell.md:41`), the comment rule in
  `packages/bee/prompts/peer-boot.md:6`, and the two-attempt limit
  (`worker-details.md:180`).
- A dispatched worker is stopped at a wall-clock ceiling (default 6 h,
  `herding/run.rs:69`) and an idle timeout (default 15 min,
  `herding/run.rs:68`). The brief does not tell the worker either limit.
- The statusline comment says red starts at 65% used. The code makes red
  start at 80% used (`packages/bee/statusline/statusline-command.sh:44-47`).
- Delegation and per-cell tester rules are mandatory and enforced in code
  (`verbs/cells/handlers_close.rs:514-548`, `verbs/cells/proof.rs:119-152`).
  The no-comments rule is the article's own example of a rule decided in
  advance. Both are owner rules.

## Will do (locked)

- D1: The worker brief shows the worker its real time limits: the
  wall-clock ceiling and the idle timeout, with the instruction to use
  the time the task needs and not to stop early to save time. The limits
  stay hard backstops. Article: "Show Claude the real time and token
  limits it should plan around."
- D2: Remove the two re-run rituals. Advice after a consult is checked
  against the fresh proof line of the retry, as every other cap is.
- D3: Each kept worker rule that D-cells touch states when it applies and
  why. Rules are kept, not deleted.
- D4: The skill-authoring template stops teaching boosters. It teaches a
  plain rule with its trigger and its reason.
- D5: A ratchet test keeps booster, reasoning-scaffold and re-run-ritual
  phrases out of shipped agent text (packages/bee prompts, agents,
  AGENTS block, LEADER, playbooks, and skills). A short allowlist holds
  each quoted or labelled use, and it can only shrink.
- D6: The statusline comment that disagrees with its code is deleted
  (rule agents-no-code-comments).
- D7: The two owner rules (mandatory execution workers with a separate
  tester, and no code comments) do not change in this feature. The owner
  was asked on 2026-12-09 (waggledance seq 462). A yes answer is a new
  feature.

## Out of scope

- The handoff mark value (120k, configurable) and the preamble budgets.
- A doctrine ablation eval.
- The audit-B finding F6 (hat seat count). It is wrong: the 5-seat message
  fires for high-risk plans only (`hooks/session_close/obligations.rs:446`).

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/bee-herding/the-run-verb-and-worker-outcomes.md | suspect | how a herding run waits, times out and reports |
| docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md | suspect | what bee injects into agent context and why |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/herding/mailbox.rs` | the worker brief text for every transport |
| `packages/bee-rs/crates/bee/src/herding/run.rs` | the ceiling and idle enforcement and each transport's brief spec |
| `skills/bee-swarming/references/swarming-reference.md` | the leader's goal-check after a worker report |
| `skills/bee-swarming/references/worker-details.md` | the worker's retry and advice rules |
