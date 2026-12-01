---
artifact_contract: bee-plan/v1
mode: small
---

# Plan: verify-map-upkeep-5

## Summary

Ship the proven corrections from the 2026-12-01 `bee-verify-upkeep` pass to the
`verify-app` source under `.bee/verify/verify-app/`. Then re-render the runtime
copies with `bee onboard --verify-only --apply`.

Live evidence (main checkout, read only): `.bee/tmp/drive-full.log` (13 ok,
exit 0) and `~/.local/state/bee-verify/evidence/20261201-153936-759521/`
(second-start refusal). Source digests: `.bee/tmp/vu-wave/<feature>.result.json`
in the main checkout, each with a `report_path`.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | the gated-phase write allow list has four prefixes | read | packages/bee-rs/crates/bee/src/hooks/write_guard/guards.rs:34-35 | [".bee/", "docs/history/", "plans/", "AGENTS.md"] |
| 2 | repo hooks stay on once recorded | read | packages/bee-rs/crates/bee/src/onboard/mod.rs:472-476 | args.repo_hooks \|\| notices::has_repo_hooks_recorded(&repo_root) |
| 3 | SAFETY is exempt only on Rust lines | read | packages/bee-rs/crates/bee/src/comments.rs:91 | lang == Lang::Rust && comment_text(trimmed).starts_with("SAFETY:") |
| 4 | a paseo job is steered through paseo, not a file | read | packages/bee-rs/crates/bee/src/herding/job_verbs.rs:888 | let is_paseo = job_raw.get("transport").and_then(Value::as_str) == Some("paseo"); |
| 5 | a question result is not injected | read | .pi/extensions/bee-guard/result-inbox.ts:427 | if (result.status === "question") continue |

## Proven corrections

- M1 `features/codex-runtime.md`, sub-feature `codex-write-allow`: while the
  feature is exploring or planning, the allowed write targets are `.bee/`,
  `docs/history/`, `plans/` and `AGENTS.md` (not all of `docs/`).
- M2 `features/codex-runtime.md`, the onboard bullet: on a first onboard,
  `--repo-hooks` is required for `.codex/hooks.json`. After the repo records
  repo hooks once, a re-run without the flag keeps them. `--plugin-source`
  turns repo hooks off.
- M3 `features/comment-guard.md`, sub-features `comment-guard-exceptions` and
  `comment-guard-scope`, and the matching Gotcha: the `SAFETY:` exception holds
  only in Rust files (anywhere in the file). A license header is a run of
  comment lines at the file top that holds `Copyright`,
  `SPDX-License-Identifier` or `Licensed under`. Name the code roots:
  `packages/bee/hooks/`, `packages/bee/lib/`, `scripts/`, `.bee/verify/`, and
  `packages/bee-rs/crates/<crate>/src/`.
- M4 `features/pi-harness-dispatch.md` (CONTEXT D3): add `## Sub-features`
  after the intro paragraph, with short IDs for the leader tool set, the leader
  write lock, `/bee-tools-reopen`, `pi_harness_workflow: false`,
  `bee_dispatch`, the settle obligations and `bee_steer`. Start
  `## Driving it with control-bee` with a `Preconditions:` line. Make
  `Evidence (…)`, `Settle obligations (slice 3)` and `Mid-run input (slice 4)`
  H3 sections under it. Keep `## Gotchas` last. In "How to get to it", say lane
  `small`, `standard` or `high-risk`.
- M5 `features/pi-harness-dispatch.md`, mid-run input: `bee herding steer`
  writes `steer-<n>.json` only for a job whose transport is not `paseo`; a
  paseo job is steered through the paseo daemon and no file is written. A
  refused steer carries one of `job_not_found`, `cell_capped`,
  `result_already_written`, `mailbox_read_failed`, `paseo_steer_unsupported`,
  `paseo_steer_failed`, `json_serialize_failed`, `write_steer_failed` or
  `rename_steer_failed`.
- M6 `features/pi-hat-wave.md`, sub-feature `pi-hat-seat-injection`: the rows
  are `job_id`, `round`, `seat`, `status`, `summary`, `proof` and
  `report_path`, plus `cell_id` and `undelivered_steer` when present. Add a
  Gotcha: a seat result with status `question` is not injected; its marker
  stays pending.
- M7 `features/README.md`, Upkeep log: add at the top
  `2026-12-01, run drive-full 20261201: the feature files were audited against source and driven live; the corrections shipped in verify-map-upkeep-5.`

## Cells — current slice (preview)

```json
[
  {
    "id": "vmu5-1",
    "feature": "verify-map-upkeep-5",
    "title": "Correct the verify feature map drift",
    "lane": "small",
    "role": "docs",
    "deps": [],
    "decisions": [],
    "files": [
      ".bee/verify/verify-app/features/README.md",
      ".bee/verify/verify-app/features/codex-runtime.md",
      ".bee/verify/verify-app/features/comment-guard.md",
      ".bee/verify/verify-app/features/pi-harness-dispatch.md",
      ".bee/verify/verify-app/features/pi-hat-wave.md"
    ],
    "read_first": [
      "docs/history/verify-map-upkeep-5/plan.md",
      "docs/history/verify-map-upkeep-5/CONTEXT.md",
      ".bee/verify/verify-app/features/README.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Apply M1-M7 from docs/history/verify-map-upkeep-5/plan.md to the feature files; the leader re-renders the runtime copies after the cap",
    "verify": "rg -c '^## Sub-features' .bee/verify/verify-app/features/pi-harness-dispatch.md",
    "must_haves": {
      "truths": [
        "every M item is reflected in its file",
        "pi-harness-dispatch.md has the four H2 sections of the feature entry contract in order"
      ],
      "artifacts": [
        {
          "path": ".bee/verify/verify-app/features/README.md",
          "substantive": "2026-12-01 upkeep log line"
        }
      ],
      "key_links": [],
      "prohibitions": [
        "no product code changes",
        "no hand edits to the rendered copies under .claude, .agents or .opencode"
      ]
    },
    "behavior_change": false
  },
  {
    "id": "vmu5-2",
    "feature": "verify-map-upkeep-5",
    "title": "Drive the corrected map live",
    "lane": "small",
    "role": "test",
    "deps": [
      "vmu5-1"
    ],
    "decisions": [],
    "files": [
      ".bee/verify/verify-app/features/pi-harness-dispatch.md"
    ],
    "read_first": [
      "docs/history/verify-map-upkeep-5/plan.md"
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
          "path": ".bee/verify/verify-app/features/pi-harness-dispatch.md",
          "substantive": "the corrected map drives green"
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
