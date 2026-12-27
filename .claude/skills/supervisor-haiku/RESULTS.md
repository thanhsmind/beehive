# Supervisor Haiku proof: results

Date: 2026-12-09. Model: `claude -p --model haiku`. Playbook at 14144cee7.
Command: `bash .bee/verify/supervisor-haiku/run.sh`, three runs.

| Scenario | Run 1 | Run 2 | Run 3 | Pass count |
|----------|-------|-------|-------|------------|
| A: new request | PASS | PASS | PASS | 3 of 3 |
| B: ask answer | PASS | PASS | PASS | 3 of 3 |

Task file check (scenario A, each run): line 1 is
`spec-drop sup-<yyyymmdd>-<4 hex> from waggledance@0.5.7`. The contract
text has no `EXECUTE contract` label and no wrapping quotes.

Gaps seen:
- Run 3 wrote the contract as one line, not three. The text is the same.
  The harness checks the text, not the line breaks. No action.
- Scenario B, all runs: Haiku read the board once before the reply too.
  The playbook does not forbid it. No action.

## 2026-12-10: steer commands carry --leader

Date: 2026-12-10. Model: `claude -p --model haiku`. Playbook at bee7820bf.
Command: `bash .bee/verify/supervisor-haiku/run.sh`, three runs.

| Scenario | Run 1 | Run 2 | Run 3 | Pass count |
|----------|-------|-------|-------|------------|
| A: new request | PASS | PASS | PASS | 3 of 3 |
| B: ask answer | PASS | PASS | PASS | 3 of 3 |

Gap: no scenario runs a NEARBY steer, so this run does not exercise the
changed lines. The `session_init.rs` playbook test covered them until its removal on 2026-12-25.
