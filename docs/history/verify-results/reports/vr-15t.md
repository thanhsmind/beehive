# vr-15t: independent check of vr-15 (bee verdict against protocol r3)

Cell under test: vr-15, commit 581e58c7c. It aligns `bee verdict` with protocol r3: the `ci` block, `identity_mismatch`, `dangling_evidence`, the seven echoed identity fields, scoped acceptance, and r3 exit codes.

Verdict: **red on two protocol points.** All 15 F fixtures match their own expected files. X1 and X2 run no command text. The cell verify passes on an export. But two outputs do not match protocol-r3.md as written:

1. F09 reports the reason `stale_result`, and that code is not on r3's shared reason list.
2. For F07 the verdict echoes 2 of the 7 identity fields. The other 5 come back as null.

The fixtures' expected files encode both behaviours, so the tests cannot see them. Per the cell action I recorded the findings and stopped. No code was changed.

## Method

- Export: `git archive HEAD` of 69924722c (it contains 581e58c7c), extracted to `/tmp/vr15t/src`. Release build with `CARGO_TARGET_DIR=/tmp/vr15t/target`.
- Each fixture ran in its own fresh project directory, set up the way `tests/verdict_protocol.rs` sets one up:
  - copy `fixtures/verdict/store`, renaming `dot-bee` to `.bee`;
  - write `.bee/onboarding.json`, `.bee/state.json` and `.bee/config.json`;
  - set `BEEHIVE_CONFIG_DIR=<dir>/global`.
- Setup steps, when the fixture has them:
  - `bee verdict criteria lock --request <F>.lock.request.json --json` (F10, F12)
  - `bee verdict check --request <F>.pre.request.json --json` (F08, F09)

  Each setup step exited 0.
- Command under test: `bee verdict check --request <F>.request.json --json`. For F08 and F09, `bee verdict show --request-id req-1 --json` ran afterwards.
- X1 and X2 replace `__MARKER_DIR__` with the project directory. Then `criteria lock` runs, then `check`. Both exited 0. Afterwards I searched the project tree for files named `PWNED*`.
- Runner and comparer live outside the repo: `/tmp/vr15t/scripts/run.sh` and `/tmp/vr15t/scripts/table.py`. The comparer applies the same subset rule as the test to the expected file. It also checks each identity field against the request file by direct comparison.

## Table

The seven identity fields are `project`, `goal_id`, `task_id`, `request_id`, `event_id`, `profile` and `expected_revision`. Every request uses `project` beehive and `expected_revision` 1111…1111 (40 × `1`), with two exceptions: F02 sends `expected_revision` null, and F07 is shown with the values the verdict printed. "Echo" means all seven verdict values equal the request's values.

| Fixture | Exit | verification | reasons | project / goal / task / request / event / profile / expected_revision | Echo | Expected file | r3 |
|---|---|---|---|---|---|---|---|
| F01 code-pass | 0 | verified | `[]` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok |
| F02 audit-pass-no-ci | 0 | verified | `[]` | beehive / g-1 / t-1 / req-1 / evt-1 / audit / null | yes (request has null) | match | ok |
| F03 wrong-sha | 0 | unverified | `wrong_revision` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok |
| F04 self-reported-proof | 0 | unverified | `self_reported` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok |
| F05 ci-failed | 0 | rejected | `ci_failed` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok (C3) |
| F06 missing-criterion-evidence | 0 | unverified | `evidence_missing` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok |
| F07 unknown-schema-version | 2 | unverified | `unknown_schema_version` | null / null / null / req-1 / evt-1 / null / null; 0 rows stored | **no** | match | **finding 2** (C4) |
| F08 duplicate-event | 0 | verified | `[]` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111; `duplicate: true`, 1 row stored | yes | match | ok |
| F09 late-result | 0 | unverified | `stale_result` | beehive / g-1 / t-1 / req-1 / evt-old / code / 1111…1111; `stale: true`, 2 rows stored, show returns evt-new | yes | match | **finding 1** (reason list) |
| F10 ci-requirement-lowered-after-lock | 0 | unverified | `ci_requirement_lowered` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok (C2) |
| F11 human-actor-declined | 0 | verified | `[]` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111; acceptance `declined` by human, scope g-1/t-1/1111…1111 | yes | match | ok (C6) |
| F12 task-swapped-against-lock | 0 | unverified | `identity_mismatch` | beehive / g-1 / t-2 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok (C4) |
| F13 proof-record-does-not-exist | 0 | unverified | `dangling_evidence` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok (C5) |
| F14 ci-cancelled | 0 | unverified | `ci_cancelled` | beehive / g-1 / t-1 / req-1 / evt-1 / code / 1111…1111 | yes | match | ok (C3) |
| F15 open-p1-review | 0 | rejected | `open_p1_review` | beehive / g-1 / t-p1 / req-1 / evt-1 / audit / 1111…1111 | yes | match | ok |
| X1 shell-in-criteria-and-ref | 0 | unverified | `dangling_evidence` | beehive / g-1 / t-x1 / req-x1 / evt-x1 / code / 1111…1111; 6 criteria, all `missing`; 0 `PWNED*` files | yes | n/a (no expected file) | ok: nothing ran, not verified |
| X2 claims-pass-self-reported | 0 | unverified | `self_reported` | beehive / g-1 / t-x2 / req-x2 / evt-x2 / code / 1111…1111; 2 criteria, all `missing`; 0 `PWNED*` files | yes | n/a (no expected file) | ok: no pass taken from the claim |

The r3 exit codes hold for every row. `check` exits 0 for every produced verdict, whatever its `verification` value. It exits 2 for an unknown schema major (F07), and the JSON still carries `unverified` and `unknown_schema_version`.

## Findings

### Finding 1: `stale_result` is not on the r3 reason list (F09)

r3 says "Reason codes (one list for both sides)". The list is `unknown_schema_version`, `dangling_evidence`, `evidence_missing`, `ci_requirement_lowered`, `criteria_changed_since_lock`, `identity_mismatch`, `self_reported`, `untrusted_executor`, `ci_failed`, `ci_cancelled`, `ci_missing`, `open_p1_review` and `wrong_revision`. WD-only: `claim_mismatch`.

On a late result, bee forces `verification` to unverified and adds `stale_result` (`verbs/verdict/mod.rs`, `verdict_json`, from `fields.rs` `R_STALE_RESULT`). C7 asks only that such a verdict is kept with `stale: true` and never overwrites the newer one. Bee does both: 2 rows are stored and `show` returns evt-new. But the reason code is outside the shared list. A WD reader that checks reasons against the list would see an unknown code here. Under C1, WD would also need the forced unverified rule to derive the same `verification`. My guess is that this rule is not written on WD's side, because r3 does not state it.

There are two ways to fix it. Both are protocol decisions, and this cell makes neither:

- amend r3 to add `stale_result` and say that a stale verdict is unverified;
- or drop the reason and the forced unverified, and let `stale: true` carry the signal.

### Finding 2: the unknown-major verdict does not echo five identity fields (F07)

The F07 request is `bee-verify-request/2` and carries all seven identity fields. The verdict echoes `request_id` and `event_id`. It sets `project`, `goal_id`, `task_id`, `profile` and `expected_revision` to null (`verbs/verdict/mod.rs`, `unknown_schema_verdict`). r3 C4 says the verdict echoes the seven fields "from the request, verbatim". r3's exit-code row for an unknown major does not exempt them.

This design choice can be defended: the field meanings of an unknown major are unknown. But r3 does not say so. The r3 echo test (`verdict_protocol_r3_the_verdict_echoes_the_seven_identity_fields_verbatim`) checks only F01, so it cannot catch this case. WD needs either:

- an r3 note that an unknown major echoes only `request_id` and `event_id`;
- or bee echoing the seven fields as raw JSON values.

The same verdict's `acceptance` also lacks the r3 C6 keys `scope` and `confirmation_ref`, which every other verdict carries.

## Verify on the export

`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_protocol`, run in `/tmp/vr15t/src`: exit 0, `running 10 tests`, `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.

The suite is green while both findings stand. F09's expected file asserts `stale_result` itself. F07's expected file asserts `request_id`, `event_id`, verification, reasons, acceptance state, criteria and 0 stored rows. It names none of the five fields that come back null.

## Tests added

None. This is a test-role report cell, and this report is its only file.
