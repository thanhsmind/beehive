# citation-matcher-scope — Context

## Feature Boundary

The owner picked eval proposal `b7ed0604a9f5` at Gate A (decision `72cac794`): 59 session-close `claims` stop-blocks in 24 hours, most on one leader's replies. Each block makes the agent send a correction, which the owner read as duplicated replies.

## What exists today

- For a cited `[n]`, the checker collects every backtick span on every reply line that carries `[n]`, and passes when any span is found in the cited file window (`hooks/session_close/citations.rs:163-196`).
- A line that carries two markers gives both markers all of its spans. A sentence that names a command in backticks (`bee test`) or a commit id next to `[2]` makes that span a token for `[2]`, so a correct `[2]` fails when the cited file does not contain the command name.
- The not-found text shows the first token only, followed by the shared reply-with-only-the-fix sentence (`citations.rs:50-53`). The leader first read that sentence as part of the token and drafted a wrong cause (hook feedback read as reply text). `last_turn_assistant_text` collects assistant text only (`claims.rs:290-330`), so that cause is ruled out.

## Locked Decisions

- D1: Tokens for `[n]` come from the sentence that holds the marker, not the whole line. A sentence ends at `. `, `? `, `! `, `; ` or the line end; a marker after the sentence's final stop belongs to that sentence.
- D2: The `rest` text of the Sources entry still contributes its spans, as today.
- D3: The not-found text quotes the first token in backticks so the shared sentence after it cannot read as part of it.
- D4: The draft record for `b7ed0604a9f5` names a wrong cause; it stays as written and this CONTEXT carries the corrected cause.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| `docs/knowledge/areas/hook-runtime/advisories-and-turn-control.md` | Session-close advisories and stop blocks. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs` | Token collection and the not-found text. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` | Turn text and markers. |

## Outstanding Questions

None.
