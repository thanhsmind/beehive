# CONTEXT: owner-rules-enforced

## Ask

The owner, 2026-12-01: "chuyển tất cả các yêu cầu trong memory của project
này vào trong bộ khung để đảm bảo tiêu chuẩn chung cho toàn bộ project sẽ
giống project này, đi kỹ và chi tiết, vì lần trước đã làm 1 lần rồi, nhưng
vẫn lọt". The trigger: a reply in host project haw2026oppo reported checked
data (R2, D1 counts) with no `[n]` citation and no `Nguồn:` block, while every
reply in beehive carries them.

ship-host-standard (2026-11-29) moved the memory text into shipped doctrine.
The leak stayed because text alone binds nothing.

## Red

Audit of the eleven notes in beehive's private memory, 2026-12-01:

| Note | Shipped home | Enforced | Gap |
|------|--------------|----------|-----|
| cite-sources-not-verified-tag | `packages/bee/LEADER.md` rule agents-verify-before-agreeing | Stop hook, advisory only | R1, R2, R3 |
| reply-in-vietnamese | none | none | R4 |
| beehive-feedback-changes-the-framework | rule agents-feedback-changes-framework, scoped "In the bee repo" | none | R5 |
| context-limit-self-handoff | `packages/bee/playbooks/handoff.md` | handoff door refuses claim past the mark | none |
| off-project-request-goes-to-waggledance | `packages/bee/playbooks/cross-project.md` | write guard cross-project refusal | none |
| steer-follow-ups-into-owning-leader | `packages/bee/playbooks/cross-project.md` | waggledance-supervisor skill | none |
| worktree-session-guard, bee-cell-close-mechanics, bee-close-impact-door, cross-project-allow-is-hand-edited, skillstation-authoring-from-beehive | `packages/bee/playbooks/verb-shapes.md`, refusal FIX lines, beehive `LEADER.md` build notes | FIX lines | none |

- R1. The Stop hook's claim findings reach Claude Code as `systemMessage`
  (`hooks/adapter.rs`, `encode_advisory`; `session_close/mod.rs`, the
  `AdvisoryOutcome::Done` arm). Claude Code shows a Stop `systemMessage` to
  the human only; the model never reads it and its turn has already ended.
  Even a firing check changes nothing.
- R2. `unverified_agreement_warning` fires only on agreement phrases
  (`session_close/claims.rs`); `citation_source_warning` returns `None` when
  the reply has no Sources block (`session_close/citations.rs`). A report of
  checked facts with no citation passes both.
- R3. The rule text names "a technical claim about code or behavior";
  checked data (query results, file counts) reads as outside it.
- R4. Reply language lives only in per-project private memory (beehive,
  waggledance, anphabe-goglbe); beehive `LEADER.md` even asks for STE English.
- R5. The feedback rule covers only the bee repo. Host agents save owner
  corrections to private memory: 17 project memory folders hold `type:
  feedback` notes (haw2026oppo 2, anphabe-goglbe 5, survey-platform 4).
- R6. "Done means done" and the rg/fd search rule sit in beehive `AGENTS.md`
  after the shipped bee block (commit 8d9a1cd5e), so no host receives them.

## Locked decisions

- **D1**: the Stop hook turns claim findings into a one-time
  `decision: block` with the finding as reason, so the model rewrites the
  reply in the same turn. It blocks only when `stop_hook_active` is false and
  the session is not a herding worker; otherwise it stays a `systemMessage`.
  No loop is possible: Claude Code sets `stop_hook_active` on the
  continuation.
- **D2**: a new claim check, uncited checked reply: the last turn ran at
  least one tool call, the reply text is at least 400 characters, it has no
  Sources block whose numbers match inline `[n]` markers, and it carries no
  `[unverified]` marker. Then the hook blocks with a reason that names rule
  agents-verify-before-agreeing.
- **D3**: the rule text covers "code, behavior or data this session
  checked", and states that the Stop hook blocks once.
- **D4**: a new shipped rule agents-reply-in-owner-language: a chat reply
  uses the language the owner writes in; code, commands, paths, commits and
  shipped docs keep the project's own language rules. beehive `LEADER.md`
  scopes STE to written artifacts.
- **D5**: agents-feedback-changes-framework applies in every host. A
  correction about how agents work that fits every project goes to the
  beehive leader through waggledance; one that fits only this project goes to
  the project's own `LEADER.md` through the bee chain. A private memory note
  holds only a pointer with a `Home:` line.
- **D6**: the write guard refuses a Write or Edit under
  `<home>/.claude/projects/*/memory/` whose resulting text carries `type:
  feedback` and no line starting `Home:`. The FIX line names D5's two homes.
- **D7**: the shipped `packages/bee/AGENTS.block.md` carries "Done means
  done" and the rg/fd search rule (when installed); beehive `AGENTS.md` drops
  its duplicate copies.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/router-triage-and-the-agents-md-duplication-boundary.md | suspect | what AGENTS.md, CLAUDE.md and LEADER.md may duplicate |
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | confirmed | the request shapes the write guard reads |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_close/mod.rs` | how Stop findings are emitted |
| `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` | the agreement and citation checks |
| `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs` | the source check of cited lines |
| `packages/bee-rs/crates/bee/src/hooks/session_close/owner_ask_net.rs` | the existing one-time Stop block pattern |
| `packages/bee-rs/crates/bee/src/hooks/write_guard/main.rs` | the harness memory surface allowlist |
| `packages/bee/LEADER.md` | the shipped leader doctrine |
| `packages/bee/AGENTS.block.md` | the shipped AGENTS.md block |

## Proof

Each cell's related tests; `bee test` once in the worktree before merge; a
live drive of the built hook with a recorded Stop payload.

## Out of scope

Rewriting other projects' private memory notes: each host leader moves its
own notes once the release reaches it.
