# Bee ↔ WD verify protocol v1 — revision r2 (supersedes r1 where they differ)

Sources: r1 (protocol-proposal-r1.md), WD draft run-2195b05b07c8d2d4, coordinator steers run-b9e4f0eb2633e810 and run-786f8a66e20e5416.

## Interface (locked by the coordinator)

- One CLI: `bee verdict check --request <file> --json` reads `bee-verify-request/1` and prints `bee-verdict/1`.
- Lookup: `bee verdict show --request-id <id> [--task-id <id>] --json` prints the newest stored `bee-verdict/1` for that request.
- Lock: `bee verdict criteria lock --request <file> --json` stores the criteria, project, goal_id, task_id and expected_revision with a revision number in `.bee/verdict-criteria.jsonl`.
- Field names are the r1 names: `criterion_id`, `verification` (separate from `run_state`), `acceptance`, `evidence_ref`, `executor`.
- Schema policy: the major number changes on a breaking change; a minor change only adds fields. A reader refuses an unknown major.

## Decision rules (changes from r1 in bold)

1. `rejected` when a required criterion has outcome `fail`: a red test, **CI conclusion failure or timed_out on the exact sha**, exit code not 0, an open P1 review finding.
2. **CI cancelled or missing on a required CI criterion gives outcome `missing` and `unverified`, never `rejected`. A release still refuses on it.**
3. `verified` only when every required criterion passes with a trusted executor (`bee-test`, `ci:github`, `rerun:isolated-worktree`, `reviewer`) and the revision matches.
4. **Bee checks that each evidence_ref resolves to a real record: the bee test record file exists and carries that sha and exit 0; the CI run id exists for that sha; the artifact digest matches. A ref that does not resolve gives `unverified` with reason `evidence_not_found`.**
5. **Bee decides with the locked request, never with flags in a result. When the request in hand differs from the locked revision in project, goal_id, task_id, expected_revision, or drops or lowers a required criterion (for example a required CI criterion made optional), the verdict is `unverified` with reason `criteria_changed_since_lock` or `task_mismatch`.**
6. `self-reported` executor is never trusted: a cap proof line with no runner record (no exit code, no sha) is self-reported.
7. **`acceptance.state` is `accepted` only when a human approval for that request and that revision exists. `declined` stays declined even with actor human. Auto gate approvals (gate_bypass) never count as accepted.**
8. **A late or older result never overwrites a newer verdict. It is stored with `stale: true`.** A duplicate `(request_id, event_id)` returns the stored verdict with `duplicate: true` and writes nothing.

## Fixtures (packages/bee-rs/crates/bee/tests/fixtures/verdict/)

| ID | Case | Expected |
|---|---|---|
| F01 | code pass | verified |
| F02 | audit pass, no CI | verified |
| F03 | wrong sha | unverified |
| F04 | self-reported proof | unverified |
| F05 | CI failed | rejected |
| F06 | missing criterion evidence | unverified |
| F07 | unknown schema version | unverified, exit 2 |
| F08 | duplicate event | one stored row, duplicate true |
| F09 | late result | stored stale, newer verdict kept |
| F10 | CI requirement lowered after lock | unverified, criteria_changed_since_lock |
| F11 | actor human but declined | acceptance declined, not accepted |
| F12 | task swapped against the lock | unverified, task_mismatch |
| F13 | proof points to a record that does not exist | unverified, evidence_not_found |
| F14 | CI cancelled | unverified (release still refused) |

WD copies the fixtures with the beehive source sha. Both sides record fixture id, command, result and sha.
