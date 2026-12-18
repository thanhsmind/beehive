# vr-6 review — every critical pattern, one by one

Read when: you need to know how each critical pattern is guarded, or why one is not.

Rule (D8): a signature is a Rust regex over text printed when the failure recurs, and its sample is verbatim at `signature_source`. A pattern with no printed text is `behavioral` and names an existing cargo test. A pattern with neither is `unguarded`.

Totals: 3 signature, 3 behavioral, 54 unguarded (60 critical).

Method: for each of the 60 I extracted the quoted strings of the body and searched `packages/bee-rs/crates/bee/{src,tests}` and `scripts/` for the printed refusal or log line and for a guarding cargo test (`rg` on the symptom words and the keywords of the title). The 54 unguarded rows found neither. That is a keyword search, not a per-pattern code audit, so an `unguarded` row means no guard was found, not that none exists.

| pattern | kind | source | reason |
|---|---|---|---|
| 20260710-a-boundary-that-lists-field-names-will-leak | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260710-a-non-exposure-invariant-needs-a-test-on | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260710-never-release-another-agents-reservations-on-a-stall | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260711-a-control-token-in-free-text-is-injectable | signature | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:989` | signature printed on recurrence at the cited line |
| 20260713-a-guard-that-tests-one-state-is-a | behavioral | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` | regression test fails when the lesson is broken |
| 20260713-a-shared-suite-red-is-not-yours-while | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260713-promote-an-order-to-the-always-loaded-layer | doctrine | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:548` | doctrine line that encodes the lesson |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | behavioral | `a_write_guard_deny_reaches_the_host_as_exit_two_on_stderr` | regression test fails when the lesson is broken |
| 20260714-a-state-name-that-asserts-history-with-nothing | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/store.rs:230` | signature printed on recurrence at the cited line |
| 20260714-hardcoded-fixture-file-lists-rot-silently | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `packages/bee-rs/crates/bee/src/verbs/cells/obligation.rs:217` | signature printed on recurrence at the cited line |
| 20260719-with-concurrent-sessions-possible-the-claim-precedes-the | doctrine | `skills/bee-swarming/references/swarming-reference.md:87` | doctrine line that encodes the lesson |
| 20260720-a-structural-review-never-satisfies-the-adversarial-obligation | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260721-local-green-is-worthless-if-suites-inherit-harness | signature | `scripts/release.sh:349` | signature printed on recurrence at the cited line |
| 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260722-a-migration-is-not-done-until-its-instructions-are | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260723-an-append-only-learning-artifact-transmits-obsolete-advice | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | behavioral | `store_lock_serializes_concurrent_state_mutators_with_no_lost_update` | concurrency.rs test races state mutators under the store lock |
| 20260724-canonical-source-tests-cannot-see-vendoring-drift | behavioral | `canonical_and_vendored_statusline_are_byte_identical` | compares canonical and vendored copies byte for byte |
| 20260724-scheduler-blind-to-regen-side-effects | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260724-worktree-inherits-stale-cells | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/policy.rs:558` | start-feature refuses and prints this line when a claimed cell is inherited |
| 20260725-a-resolver-added-beside-the-old-one-is-dead-code | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260812-a-guard-and-its-tests-are-one-model-so-green-proves-only-that-the-model-agrees-with-itself | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260813-a-refusal-from-one-verb-of-a-family-does-not-speak-for-the-verb-the-contract-rests-on | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260814-a-phase-record-that-drifts-is-caught-by-the-guard-that-counts-things-not-the-one-that-reads-state | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260814-probing-a-mutating-verb-against-the-default-record-is-still-a-write | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-a-green-count-is-not-evidence-that-your-new-test-ran | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-a-never-do-x-twice-constraint-is-invisible-to-a-suite-that-only-asserts-outcomes | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-a-rule-checked-at-two-points-needs-one-shared | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-a-sweep-proven-by-a-matcher-inherits-the-matchers-blind-spots | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-a-write-placed-before-a-self-check-makes-the | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land | behavioral | `vendored_binary_planned_when_host_binary_stale` | onboard plans the vendored binary copy when the host binary is stale |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | signature | `packages/bee-rs/crates/bee/src/verbs/cells/tests.rs:10739` | sync door prints this diff line when a predicted file was never touched |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha | signature | `scripts/release.sh:349` | release.sh refuses to tag when required CI is not green on the head sha |
