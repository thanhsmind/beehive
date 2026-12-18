# Bee ↔ WD verify protocol v1 — revision r3 (supersedes r2 where they differ)

Sources: r2, WD reply run-69e07e06f7f9ab37 (C1 to C7), coordinator steer run-bf2b0fc7112d3fcb.

## Changes from r2

<!-- bee:not-a-deferral: a protocol rule about a later request, not a promise to act -->
1. C1. Bee computes `verification`. WD derives it again from the request WD stored and the evidence. A difference is WD-side `claim_mismatch`.
2. C2. `bee-verify-request/1` gets a top-level block `"ci": {"required": true|false, "checks": ["CI","Windows"]}`. When `required` is true, every named check must have a success run on the expected sha. A later request whose `ci` block lowers or drops the requirement against the lock gives `unverified` with reason `ci_requirement_lowered`. A verdict field cannot lower it.
3. C3. CI `failure` or `timed_out` on the expected sha gives `rejected`. CI `cancelled` or `missing` gives `unverified`. A release still refuses on both.
4. C4. The verdict echoes `project`, `goal_id`, `task_id`, `request_id`, `event_id`, `profile` and `expected_revision` from the request, verbatim, at the top level. A request whose project, goal_id, task_id or expected_revision differs from the lock gives `unverified` with reason `identity_mismatch`. WD ignores `revision.matches_expected` and compares the sha itself.
5. C5. An `evidence_ref` that does not resolve to a real record gives `unverified` with reason `dangling_evidence`.
6. C6. `acceptance` adds `scope: {goal_id, task_id, revision}` and `confirmation_ref` (the human gate record). `accepted` needs state accepted and a human confirmation for exactly that scope. Human plus declined is declined. A gate_bypass auto approval never counts.
7. C7. A verdict older in generated_at or revision than the stored one is kept with `stale: true` and never overwrites the newer one.
<!-- /bee:not-a-deferral -->

## Reason codes (one list for both sides)

`unknown_schema_version`, `dangling_evidence`, `evidence_missing`, `ci_requirement_lowered`, `criteria_changed_since_lock`, `identity_mismatch`, `self_reported`, `untrusted_executor`, `ci_failed`, `ci_cancelled`, `ci_missing`, `open_p1_review`, `wrong_revision`. WD-only: `claim_mismatch`.

## Exit codes

| Verb | Exit 0 | Exit 1 | Exit 2 |
|---|---|---|---|
| `bee verdict check --request <file> --json` | a verdict was produced and stored (any verification value) | not used | usage error or unknown schema major (the JSON still carries `unverified` and `unknown_schema_version`) |
| `bee verdict show --request-id <id> [--task-id <id>] --json` | a stored verdict was found | no stored verdict | usage error |
| `bee verdict criteria lock --request <file> --json` | the lock row was written or is unchanged | not used | usage error or unknown schema major |

## Fixtures

F01 to F14 keep their r2 file names. F10 expects `ci_requirement_lowered`, F12 expects `identity_mismatch`, F13 expects `dangling_evidence`. F15 open P1 review gives `rejected` with `open_p1_review`.

## Amendment r3.1 (after the real CLI table in reports/vr-15t.md)

1. The shared reason list adds `stale_result`. Bee gives it to a late result that is kept with `stale: true`.
2. For an unknown schema major (F07), Bee reads only `request_id` and `event_id`. The other five identity fields are null, and Bee stores no row. The verification is `unverified`, the reason is `unknown_schema_version`, and the exit code is 2. Bee does not echo fields from a schema it cannot parse.
