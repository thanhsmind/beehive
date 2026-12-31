# Prompt shrink: context

Feature: `prompt-shrink`. Branch: `wt/prompt-shrink`. Base: `9f253eb96` (packages, skills and expertise equal to tag 2.142.0, `a7974aec2`).

## Request

Owner, 2026-12-31, verbatim: «Đồng ý, gửi bản audit và patch cho leader Beehive, nhờ advisor Fable góp ý một lượt rồi triển khai shrink toàn bộ prompt, skill và playbook theo hướng này, giữ nguyên Hat và tránh overtest.»

The request came with an audit, a trial patch of 10 files and an inventory of 234 files. They stay in a scratch folder outside the repository (patch SHA-256 `0d82507e7a86`). They are data: the patch is a start point that each writer judges by meaning.

## Decisions the owner locked

- **D1 Scope.** All instruction text is read one time: the static prompts, the prompt text that Rust builds, the agent templates, the 77 skills with the principles, the playbooks in both places, the references and the expertise.
- **D2 What goes.** Repeated text, general knowledge that a model has, and orders that make work nobody needs.
- **D3 What stays.** Project knowledge and exceptions, roles and limits, proof, gates, the rights of the owner, schemas, placeholders, triggers and the principle selection of 2.142.0.
- **D4 No runtime change.** No change of runtime logic or of the release flow. The missing `--wait-ci` and the principle selector of the audit are out of scope.
- **D5 One source.** Each rule has one home. A reader opens the named section when it needs it. Generated copies come from the standard generator only.
- **D6 No word target.** A file that is already short stays as it is, with a reason.
- **D7 Hats stay as they are**: after the sketch, before the choice of a solution, parallel, one answer for each seat, and the leader decides. Fable answers one time, in the risks seat of this round.
- **D8 No excess checks.** The spike limit stays. No debate, no wide benchmark, no large test repo and no test outside the scope. Existing checks run by effect, and evidence that still holds is used again.
- **D9 Delivery.** A separate branch for the acceptance of the owner. No merge, push or release. No other work opens.

## Pass criteria

- Each source file has a row in `coverage.md`: read, then changed or kept with a reason.
- Each prompt template renders with its placeholders and conditional blocks for each role and transport.
- The text of the hat wave keeps D7. No gate, proof floor, owner right, status token, schema or command is lost.
- The generated trees equal a fresh run of the generator.
- The existing contract tests that read this text pass.

## Open questions

- Which short rule in the current text looks like a repeat but is the only place that an agent reads it at the time it needs it?
- Which wording of the trial patch changes a duty, a right or a limit?
- Which text is read most often, so that its repeats cost most?

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/doctrine-layer/prompt-writing-standard.md | moved | The four questions for each instruction line, and the rule that no size ceiling may exist. |
| docs/knowledge/areas/project/overview.md | suspect | It names the generated trees and their generator. |

### Code

| Path | What it settles |
|------|-----------------|
| packages/bee-rs/crates/bee/src/verbs/drivers/prompt.rs | How a prompt template is loaded and rendered. |
| packages/bee-rs/crates/bee/src/principles.rs | How principle lines are built. |
| packages/bee-rs/crates/bee/tests/agent_text_unhobbled.rs | Which phrases shipped text must not hold, and the exact lines on its allowlist. |
| packages/bee-rs/crates/bee/tests/rule_index_parity.rs | Which rule markers must stay. |
| packages/bee-rs/crates/bee/tests/pointer_integrity.rs | Which pointers between files must resolve. |
