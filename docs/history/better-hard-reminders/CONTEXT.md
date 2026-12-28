# Better hard reminders: context

Feature: `better-hard-reminders`. Branch: `wt/better-hard-reminders`. Base: `38dda9ff1`. Request: sup-20261228-0fcd.

## Request

Owner, 2026-12-28, verbatim: «Nhưng đây là bộ tôi muốn nhue cấm comment và nhqwcs trinthuwcs. Hay crital lại kết luận rất quan trọng chỉ là nên làm nó tốt hơn khôngbohair bỏ». The owner answered «A» to question 001: the rule table and the knowledge-store proposal in `rule-table.md` are approved, with the comment guard switched on again and made to run by the language of each project.

This feature builds Part 2 (H1 to H8), Part 6 and the row K5 of `rule-table.md`. The shorter `LEADER.md`, the skills and the hook processes are separate features of the same request.

## Decisions

- **D1 No reminder goes.** The comment guard, the knowledge reminder, the leader read cap, the multi-file cat guard, the memory-note rule, the citation check, the wording check and the handoff mark line stay on (decision 5054e5b5).
- **D2 A better reminder** carries information, fires only where it applies, costs one retry with an exact fix, and names the place that holds its consequence.
- **D3 The comment guard** reads the language from the file, in any folder of a project, for each common language. A comment that a tool reads (a lint, type, build or format directive) is allowed. The switch `no_code_comments` stays, with its default of off for a host; it is on again in this repo. The bookkeeping commit of a merge never commits `.bee/config.json`.
- **D4 The trust grade** is computed for each page and file pair: `unchanged`, `changed, not in a named part`, `named part changed` with the names. The page grade is the worst state of its files. A name match is a sign, not proof, so the middle state never reads as confirmed.
- **D5 The knowledge reminder** does the lookup. It names at most two pages for the file, with the state of the pair, one time for each file in a session. It is silent when no page names the file.
- **D6 The cap door** asks only when this cell changed a named part of an anchored file.
- **D7 One read guard** with one limit for each role. Its refusal carries an outline.
- **D8 The stop checks** keep: a cited file exists, a cited line is in the file, a cited command ran. Evidence in plain prose counts. One message holds all findings. No done/green check is added.
- **D9 The handoff verb** fills what state holds. The mark line appears one time for each 20,000 tokens.
- **D10 Secret files** are deny rules in the Claude settings, which also cover `cat`.
- **D11 No new test, limit or check layer** (owner, 2026-12-27). An existing test changes only when its asserted text changes.
- **D12** The rule of the separate tester and the gates keep their behavior. The owner has question 002.

## Read set

### Knowledge

| Concept | Grade at read | Why it matters |
|---------|---------------|----------------|
| docs/knowledge/areas/okf-profile/freshness-and-document-homes.md | suspect | It holds the grade rule and the cap door. |
| docs/knowledge/areas/hook-runtime/advisories-and-turn-control.md | suspect | It holds the reminder and the stop checks. |
| docs/knowledge/areas/hook-runtime/write-guard-request-shapes.md | suspect | It holds the comment guard and its switch. |

### Code

| Path | What it decides |
|------|-----------------|
| packages/bee-rs/crates/bee/src/comments.rs | Which files and lines the comment guard sees. |
| packages/bee-rs/crates/bee/src/verbs/knowledge/freshness.rs | The grade. |
| packages/bee-rs/crates/bee/src/hooks/write_guard/knowledge_first.rs | The reminder. |
| packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs | The stop checks. |
