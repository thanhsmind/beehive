# cite-shapes — Context

## Feature Boundary

The Stop hook `bee hook session-close` blocks a reply with "reports checked results from tool calls but cites no source" when the reply has `[n]` markers and a Sources block. The owner asked for a fix in bee so that a correctly cited reply passes the first time (supervisor drop sup-20261212-1ea9, 2026-12-12).

A scan of the local Claude transcripts found 2152 blocks with this text. In 44 of them, the blocked reply had an inline `[n]` and a `Sources:` or `Nguồn:` line. The parser in `claims.rs` (`is_sources_heading`, `leading_number`, `is_cited`) accepts only one shape: a heading line alone, then lines that start with `[n]`. The 44 cases split into these shapes:

| Shape | Count | Example | Cited? |
|-------|-------|---------|--------|
| B: sources on the heading line | 10 | `Sources: [1] auth.go:175 · [2] admin.go:198` | yes, false block |
| C: bullet before the number | 5 | `Sources:` then `- [1] waggledance await …` | yes, false block |
| D: numbered list | 14 | `Nguồn:` then `1. git log …` | yes, false block |
| A: Sources list, no inline marker in the body | 15 | `Nguồn:` then `[1] …`, body has no `[1]` | no, true block, wrong message |

Two other cases had a matching shape and still blocked. The cause is not known. A possible cause is that the hook read the transcript before the last message was written. This feature does not change them.

## Locked Decisions

- D1: After a `Sources` or `Nguồn` heading, a line is a source entry when it starts with `[n]`, `[n]:`, `n.` or `n)`, with an optional `-`, `*` or `+` bullet before it. The entry's number is `n`; its rest is the text after the marker.
- D2: A heading line can carry entries after the heading word (`Sources: [1] a · [2] b`, `**Nguồn:** [1] a`). Each `[n]` on that line after the heading word starts one entry. The entry's rest runs to the next `[m]` marker on the line.
- D3: `is_cited` and `citation_source_warning` use one shared parser in `claims.rs`. The two checks always agree on which lines are sources.
- D4: The block message names the real defect. No Sources entries and no inline markers keep the current text. Sources entries with no inline marker that matches get a message that says to put the `[n]` next to the claim. Inline markers with no Sources entries get a message that says to add the Sources block. All three still block.
- D5: The rule does not get weaker. An uncited reply still blocks. A `[1] path` line with no heading above it is still not a source. A marker that matches no listed number still blocks. The supervisor exemption and the 400-character floor do not change.

### Agent's Discretion

Function names, the exact message wording in ASD-STE100, and the test layout.

## Read set

### Knowledge

| Concept | Why it matters |
|---------|----------------|
| docs/knowledge/areas/hook-runtime/overview.md | B2 and B2c describe the accepted citation shape. |

### Code

| Path | What it decides |
|------|-----------------|
| `packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs` | `is_cited`, the heading and entry parse, the block text. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/citations.rs` | The per-source check that reads the same block. |
| `packages/bee-rs/crates/bee/src/hooks/session_close/tests.rs` | The existing citation tests. |

## Outstanding Questions

None.

## Deferred Ideas

- The two unexplained blocks on a reply with a matching shape (session 72b7ed4f, 2026-12-04).
- Interim progress lines with `[n]` and no Sources block in a long turn.
