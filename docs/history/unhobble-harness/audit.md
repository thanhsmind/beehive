# unhobble-harness — audit of bee against "Unhobbling agent harnesses"

Source: https://claude.dev/blog/unhobbling-agent-harnesses/ (2026-12-08).
Method: three read-only audits on 2026-12-09, one per slice (resource
signals; delegation and review mandates; prompt text). The leader checked
each finding used here against the file.

Verdicts: KEEP (bee already follows the guidance, or the rule enforces a
boundary), FIX (this feature changes it), OWNER (an owner rule; the owner
decides), LATER (valid, not in this feature).

| Article anti-pattern | bee today | Evidence | Verdict |
|---|---|---|---|
| Verification rituals | Proof is checked once at the cap and at close; "never re-run a recorded proof". Two passages still order a re-run after advice. | `swarming-reference.md:265`, `:309`; `worker-details.md:292` | FIX (D2) |
| Redundant review steps | Independent review is user-invoked only. The per-cell semantic judge is sampled (about 1 in 3) and refuses only at close. | `routing-and-contracts.md:88`; `gates-and-delegation.md:394`; `drivers/close.rs:2858` | KEEP |
| Reasoning scaffolds | None found in prompts, agent templates or skills. | rg sweep, 0 hits | KEEP; D5 guards it |
| Fixed process guidance | Situation playbooks give numbered steps. Step order matters for gates (gate before code). Some worker rules have no when or why. | `skills/bee-planning/playbooks/feature/feature.md`; `worker-cell.md:41`; `peer-boot.md:6` | FIX the missing why (D3); KEEP gate order |
| Narrow tools | The bee CLI is the one door for state. It enforces a boundary (state changes go through checks). | `AGENTS.md` | KEEP (article: keep narrow tools that enforce a boundary) |
| Mis-calibrated sub-agents | Every code cell needs a dispatched implementer and a separate tester, enforced at cap, close and merge. Mechanical reads delegate down-tier (prose). Agent roles are a fixed set. | `handlers_close.rs:514-548`; `proof.rs:119-152`; `leader-detail.md:243-248`; `model_guard.rs:1203` | OWNER (D7) |
| Undersized token budgets | The leader handoff mark is 120k tokens, configurable, 0 turns it off. A claim past the mark is refused unless `--same-session`. | `hooks/prompt_context.rs:92`; `verbs/feature_group.rs:224-330` | LATER: size the mark from the model's window |
| No sense of time | A worker is stopped at a 6 h ceiling or a 15 min idle timeout and is not told either limit. The leader sees no elapsed time. | `herding/run.rs:68-69`, `:3401-3405`; `mailbox.rs:287` | FIX for workers (D1); LATER for the leader |
| Boosters | No IMPORTANT, MUST or ALWAYS boosters in shipped worker or leader text. The skill-authoring template teaches "MUST" / "NEVER" / "IMMEDIATELY". | `creation-log-template.md:51-52` | FIX (D4); D5 guards it |
| No problem-report channel in unattended runs | Workers return `[BLOCKED]` with the cause, and `bee mailbox reflect` records friction. Herding reports carry a "found" section. | `packages/bee/prompts/worker-cell.md`; `.bee/mailbox/*/report-1.md` | KEEP |
| Rules decided in advance | The no-comments rule is the article's own example. bee enforces it with the write guard where `no_code_comments` is on. | `hooks/write_guard/main.rs:851` | OWNER (D7) |

## Found on the way

- The statusline comment disagrees with its code (red at 80% used, not
  65%). `packages/bee/statusline/statusline-command.sh:44-47`. FIX (D6).
- The 120k mark appears as a Rust const and twice in prose
  (`packages/bee/playbooks/handoff.md:17`, `worker-cell.md:89`). LATER.
- Audit finding "hat seat count conflict" is wrong. The 5-seat message is
  for high-risk plans only (`hooks/session_close/obligations.rs:446`).
