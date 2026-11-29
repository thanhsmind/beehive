---
artifact_contract: bee-plan/v1
mode: small
---

# Plan: verify-map-upkeep-4

## Summary

Ship the proven corrections from the 2026-11-29 `bee-verify-upkeep` pass to the
`verify-app` source under `.bee/verify/verify-app/`: the tester cell in the v2
role-plan fixture, and the doc drift in the feature files. Then re-render the
runtime copies with `bee onboard --verify-only --apply`.

Live evidence (main checkout, read only):
`~/.local/state/bee-verify/evidence/drive-semantic-role-routing-20261129-113647-2537660/`
(the red drive), `~/.local/state/bee-verify/evidence/20261129-113726-2553308/`
(the fixed fixture driven green).
Source-wave reports: `/mnt/data/Projects/goglbe/beehive/.bee/mailbox/vu-<feature>-<n>/report-1.md`,
indexed by `report_path` in `/mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-upkeep/wave/<feature>.json`.
The proven fixture draft: `/mnt/data/Projects/goglbe/beehive/.bee/tmp/verify-upkeep/role-plan-v2.md`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | gate preview refuses a code cell with no dependent test cell | read | packages/bee-rs/crates/bee/src/verbs/state_group/plan_packets.rs:214 | has role \"{role}\" with no role \"test\" cell depending on it |
| 2 | both uat keys absent resolve to Close | read | packages/bee-rs/crates/bee/src/uat.rs:44 | None => Some(UatStop::Close), |

## Proven corrections

- M1 `fixtures/role-plan-v2.md` (CONTEXT D1): copy the proven draft. It adds
  cell `demo-note-3` (role `test`, deps `["demo-note-2"]`, verify
  `grep -q note NOTE2.md`) and makes stage `test-and-live-proof` `required`
  with reason `demo-note-3 checks the note demo-note-2 writes.`
- M2 `features/README.md` Fixtures: say `role-plan-v2.md` carries the code cell
  `demo-note-2` and its tester `demo-note-3`. Add an Upkeep log line:
  `2026-11-29, run 20261129-113631-2537176: the feature files were audited against source and driven live; the corrections shipped in verify-map-upkeep-4.`
- M3 `features/pi-runtime.md`, bullet "Doctor reports unknown on invalid
  transport configuration": live drive on default roles gives exit 0,
  `overall_status` `ready`, row `herding_transport` `ok` with detail
  `every team.pi role runs a Pi process with --no-pane; no pane multiplexer is needed`.
  Rewrite the bullet to that observed outcome. Add a Gotcha: the `unknown`
  row with `herding.transport is "<value>"` needs a `team.pi` slot whose agent
  is not a Pi agent; this pass did not reach that state.
- M4 `features/comment-guard.md` Gotchas: an `apply_patch` refusal names
  `<path>:added line N` (the index of the added line in the patch), not a file
  line number. Edit, Write and MultiEdit name `<path>:<line>`.
- M5 `features/worker-outward-guard.md`: `outward-launch-exempt` reads a
  `team.<runtime>.<role>` or `models.<runtime>.<role>` slot with
  `kind: "cli"` and a non-empty `command` prefix. In "Leader and herded-pane
  boundaries", the grant holder is exempt only while it holds no claimed cell;
  a grant holder with a claimed cell is refused.
- M6 `features/worktree-and-close.md`: in the merge-debt bullet, the
  unapproved-uat refusal fires only when `uat_stop` resolves to `"merge"`
  (default is `"close"`), matching the existing Gotcha; add
  `WORKTREE_MERGE_LEADER_CHECK_DEBT` to the code list (five codes plus
  `WORKTREE_MERGE_UAT_PENDING`). Replace the stale anchors
  `worktree/handlers.rs:413-437`, `verbs/worktree/phases.rs:432`,
  `worktree/prune.rs:769-805` with file names only (CONTEXT D3).
- M7 `features/cells-and-proof.md`: replace the stale anchors
  `cells/finish_support.rs:81-89` and `cells/handlers_write.rs:1248-1436` with
  file names only (CONTEXT D3).
- M8 `features/onboard.md`: "which of five states" becomes "which of four
  states". The top-level `design_offer` key is a boolean (whether the offer is
  due); the offer text itself is a line in `notices`. In the `blocked_*` set,
  add `blocked_not_onboarded` (the `--verify-only` refusal) and drop the
  `(onboard/apply.rs)` attribution.
- M9 `features/semantic-role-routing.md`, "Preview legacy v1 plan": the payload
  carries no `role_plan` key at all (not `role_plan: null`).
- M10 `features/codex-runtime.md` (`codex-turn-completion` line and the
  turn-end bullet and gotcha): the Stop hook writes `turn-end` to the workflow
  record the waiting-on resolver picks (the session's own record first, then
  the live feature's); only when neither resolves does it land in
  `.bee/state.json`. Drop "stored in repository state, not per-session
  records".

## Cells, current slice preview

```json
[
  {
    "id": "vmu4-1",
    "feature": "verify-map-upkeep-4",
    "title": "Correct the verify fixture and feature map drift",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      ".bee/verify/verify-app/fixtures/role-plan-v2.md",
      ".bee/verify/verify-app/features/README.md",
      ".bee/verify/verify-app/features/pi-runtime.md",
      ".bee/verify/verify-app/features/comment-guard.md",
      ".bee/verify/verify-app/features/worker-outward-guard.md",
      ".bee/verify/verify-app/features/worktree-and-close.md",
      ".bee/verify/verify-app/features/cells-and-proof.md",
      ".bee/verify/verify-app/features/onboard.md",
      ".bee/verify/verify-app/features/semantic-role-routing.md",
      ".bee/verify/verify-app/features/codex-runtime.md"
    ],
    "read_first": [
      "docs/history/verify-map-upkeep-4/plan.md",
      "docs/history/verify-map-upkeep-4/CONTEXT.md",
      ".bee/verify/verify-app/features/README.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Apply M1-M10 from docs/history/verify-map-upkeep-4/plan.md to the fixture and the feature files",
    "verify": "rg -c demo-note-3 .bee/verify/verify-app/fixtures/role-plan-v2.md",
    "must_haves": {
      "truths": [
        "every M item is reflected in its file",
        "role-plan-v2.md has a role test cell depending on demo-note-2"
      ],
      "artifacts": [
        {
          "path": ".bee/verify/verify-app/features/README.md",
          "substantive": "2026-11-29 upkeep log line"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "feature entry contract keeps its four H2 sections",
        "no product code changes"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vmu4-2",
    "feature": "verify-map-upkeep-4",
    "title": "Drive the corrected fixture and map live",
    "lane": "small",
    "role": "test",
    "deps": [
      "vmu4-1"
    ],
    "decisions": [],
    "files": [
      ".bee/verify/verify-app/fixtures/role-plan-v2.md"
    ],
    "read_first": [
      "docs/history/verify-map-upkeep-4/plan.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Run drive --full and check 13 ok lines and exit 0; run drive --bogus and check exit 2",
    "verify": "bash .bee/verify/verify-app/control-bee drive --full",
    "must_haves": {
      "truths": [
        "drive --full prints 13 ok lines and exits 0"
      ],
      "artifacts": [
        {
          "path": ".bee/verify/verify-app/fixtures/role-plan-v2.md",
          "substantive": "fixture semantic-role-routing drives green"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no edits to the feature map or the fixtures"
      ]
    },
    "behavior_change": false
  }
]
```
