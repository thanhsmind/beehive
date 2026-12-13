# error-ledger-coverage — delivery

Class: bugfix. Decisions: D1–D4 (CONTEXT.md in this directory). Code commits: f307214af, 22dd55de6, ba47f2fe6, 400b95e78.

## Concepts changed

- `docs/knowledge/areas/workflow-state/error-ledger.md` — states the session source (D1), the third code rule and its surface input (D2), the refusal slots filled by `blind check`, `backlog add` and the knowledge verbs (D3), and that report groups split at the merge.
- `docs/knowledge/areas/hook-runtime/agent-activity-record.md` — records the fallback-directory input and the test-root isolation of the adversarial hook tests (D4), and clears a `dangling_code_path` finding by naming the log file without a path.

## After the merge

- Old rows keep `unclassified` and a null session, so one failure reads as two groups across the merge; use `bee report errors --since <merge time>`.
- Live check still owed: one refused verb from a Claude Code shell should write a row with a session, a feature and a code that is not `unclassified`.
