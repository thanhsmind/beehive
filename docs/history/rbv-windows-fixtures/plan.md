---
artifact_contract: bee-plan/v2
mode: tiny
---

# Plan: rbv-windows-fixtures

## Summary

Build the paths of three test fixtures for the host (D1). The proof is the three test groups on Linux and the Windows run of the branch.

## Load-bearing claims

| # | Claim | Label | Anchor | Verbatim evidence |
|---|---|---|---|---|
| 1 | The unit test expects a Linux path | read | packages/bee-rs/crates/bee/src/herding/mailbox.rs:1225 | `'/r/.bee/bin/bee' test --cell c-1` |
| 2 | Three tests fail on Windows | ran | `gh run view 53169937932 --log-failed` | `test result: FAILED. 33 passed; 3 failed; 0 ignored` |

## Cells (current slice)

```json
[
  {
    "id": "rwf-1",
    "feature": "rbv-windows-fixtures",
    "title": "Build the fixture paths of three unit tests for the host",
    "lane": "tiny",
    "role": "code",
    "deps": [],
    "decisions": [
      "0c17cab4-5986-4c9f-97ed-b181d6f8d959",
      "97d1bf11-b27d-4319-9295-612f7432a8eb"
    ],
    "files": [
      "packages/bee-rs/crates/bee/src/herding/mailbox.rs",
      "packages/bee-rs/crates/bee/src/verbs/session_learning/verification.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/caches.rs",
      "packages/bee-rs/crates/bee/src/verbs/worktree/full_suite.rs",
      "packages/bee-rs/crates/bee/src/verbs/cells/cell_run.rs",
      "packages/bee-rs/crates/bee/src/verbs/test_runner.rs"
    ],
    "read_first": [
      "docs/history/rbv-windows-fixtures/CONTEXT.md"
    ],
    "affects_skills": [],
    "affects_specs": [],
    "action": "Change the three named test functions, so that their paths fit Windows and Linux. In the code of risk-based-verification use dunce::canonicalize and not the one of std, as decision 97d1bf11 says.",
    "verify": "bash scripts/own-profile.sh cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- cell_check_command verification_upkeep build_caches",
    "must_haves": {
      "truths": [
        "The three tests pass on Windows and on Linux",
        "The new code of risk-based-verification holds no std canonicalize"
      ],
      "prohibitions": [
        "Do not skip a test on Windows"
      ]
    },
    "behavior_change": false
  }
]
```
