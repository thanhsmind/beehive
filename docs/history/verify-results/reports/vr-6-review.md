# vr-6 review — every critical pattern, one by one

Read when: you need to know how each critical pattern is guarded, or why one is not.

Rule (D8): a signature is a Rust regex over text printed when the failure recurs, and its sample is verbatim at `signature_source`. A pattern with no printed text is `behavioral` and names an existing cargo test, or `core:<case>` for a core case file. A pattern with neither is `unguarded`.

Totals of the table rows: 8 signature, 2 behavioral, 2 doctrine, 43 unguarded (55 rows).

Method: for each of the 60 I extracted the quoted strings of the body and searched `packages/bee-rs/crates/bee/{src,tests}` and `scripts/` for the printed refusal or log line and for a guarding cargo test (`rg` on the symptom words and the keywords of the title). The unguarded rows of that search found neither; a row that names a removed test lost its guard on 2026-12-25. That is a keyword search, not a per-pattern code audit, so an `unguarded` row means no guard was found, not that none exists.

| pattern | kind | source | reason |
|---|---|---|---|
| 20260710-a-boundary-that-lists-field-names-will-leak | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260710-a-non-exposure-invariant-needs-a-test-on | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260710-never-release-another-agents-reservations-on-a-stall | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260711-a-control-token-in-free-text-is-injectable | signature | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:947` | signature printed on recurrence at the cited line |
| 20260713-a-guard-that-tests-one-state-is-a | unguarded | - | the test of both terminal phases was removed, and the core write guard case drives only the idle phase |
| 20260713-a-shared-suite-red-is-not-yours-while | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260713-promote-an-order-to-the-always-loaded-layer | doctrine | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:548` | doctrine line that encodes the lesson |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | behavioral | `core:K1-write-guard` | each refused row of the case asserts exit 2 with its reason on stderr |
| 20260714-a-state-name-that-asserts-history-with-nothing | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/store.rs:226` | signature printed on recurrence at the cited line |
| 20260714-hardcoded-fixture-file-lists-rot-silently | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `packages/bee-rs/crates/bee/src/verbs/cells/obligation.rs:217` | signature printed on recurrence at the cited line |
| 20260719-with-concurrent-sessions-possible-the-claim-precedes-the | doctrine | `skills/bee-swarming/references/swarming-reference.md:87` | doctrine line that encodes the lesson |
| 20260720-a-structural-review-never-satisfies-the-adversarial-obligation | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260721-local-green-is-worthless-if-suites-inherit-harness | signature | `scripts/release.sh:349` | signature printed on recurrence at the cited line |
| 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260722-a-migration-is-not-done-until-its-instructions-are | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260723-an-append-only-learning-artifact-transmits-obsolete-advice | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | behavioral | `core:K4-claims-and-caps` | eight writers at once lose no row |
| 20260724-canonical-source-tests-cannot-see-vendoring-drift | unguarded | - | the byte comparison of both statusline copies was removed, and the core onboard case runs with the statusline off |
| 20260724-worktree-inherits-stale-cells | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/policy.rs:558` | start-feature refuses and prints this line when a claimed cell is inherited |
| 20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260812-a-guard-and-its-tests-are-one-model-so-green-proves-only-that-the-model-agrees-with-itself | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260814-probing-a-mutating-verb-against-the-default-record-is-still-a-write | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land | unguarded | - | the test of a stale host binary was removed, and no core case checks that onboard plans a new binary copy |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | signature | `body` | sync door prints this diff line when a predicted file was never touched |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | unguarded | - | a design or process lesson with no text printed on recurrence and no cargo test that guards it |
| 20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha | signature | `scripts/release.sh:349` | release.sh refuses to tag when required CI is not green on the head sha |
| 20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself | unguarded | - | the sample cap test of the deferral door was removed, and no core case reads the detail of that door |
| 20260821-a-door-placed-before-an-older-one-inherits-every-case-the-older-one-answered | unguarded | - | the test of the featureless default record was removed, and no core case drives that record through both doors |
| 20260821-a-faked-seam-hides-the-parse | unguarded | - | the test that parsed a captured live reply was removed, and every core case uses a fake for the agent service |
| 20260821-instruction-text-is-an-untested-code-path | unguarded | - | the test that read each site teaching the proof line was removed, and no kept repository rule reads those sites |
| 20260825-a-flake-is-a-defect-in-the-tests-mechanism | unguarded | - | the binary freshness test that this pattern named was removed, and no core case compares the program version with its source |
| 20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed | unguarded | - | the test that ran the vendored statusline script was removed, and no core case executes that script |
| 20260825-cargo-test-stops-at-the-first-failing-target | unguarded | - | the test that read every CI lane for the no fail fast flag was removed, and no kept rule reads the workflow files for it |
| 20260826-a-non-event-in-a-mined-stream-teaches-a-lesson-out-of-silence | unguarded | - | the test of the mined stream was removed, and no core case runs the miner over a short line |
| 20260826-a-truncated-identifier-is-not-an-identifier | unguarded | - | the test of two long run ids with one shared prefix was removed, and no core case starts such runs |
| 20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads | unguarded | - | the test of a wrapper script in front of the agent program was removed, and no core case runs the readiness check of the doctor |
| 20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step | unguarded | - | the test that compared dispatcher namespaces with the registry was removed, and no core case lists them |
| 20260828-an-allowlist-that-names-a-client-grants-every-subcommand-it-has | unguarded | - | the test of the supervisor tool allowlist on both transports was removed, and the core role case drives only shell commands |
| 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen | unguarded | - | the replay test that counted started processes was removed, and no core case or contract test counts them |
| 20261224-a-shared-cargo-target-dir-runs-another-checkouts-program | signature | packages/bee-rs/crates/bee/build.rs | the build step of the bee crate prints this refusal for a shared target folder |
| 20260724-scheduler-blind-to-regen-side-effects | unguarded | - | the schedule test for cells sharing a regeneration root was removed, and no core case computes a schedule |
| 20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm | unguarded | - | the test that compared the copies of the terminal phase list was removed, and no kept rule reads them |
| 20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert | unguarded | - | the test of a newer source than the installed program was removed, and no core case changes the source |
| 20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work | unguarded | - | the lane guard test with its unbind escape was removed, and no core case drives a bound lane through that guard |
| 20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported | unguarded | - | the test that rewrote a bare id label was removed, and the core role case checks only a refused dispatch |
| 20260813-a-refusal-from-one-verb-of-a-family-does-not-speak-for-the-verb-the-contract-rests-on | unguarded | - | the test of cells finish on the main branch was removed, and no core case runs that verb there |
| 20260818-a-never-do-x-twice-constraint-is-invisible-to-a-suite-that-only-asserts-outcomes | unguarded | - | the test that counted transcript reads of one stop event was removed, and no core case can count file reads |
| 20260818-a-rule-checked-at-two-points-needs-one-shared | unguarded | - | the test of the acceptance door reading the route lane was removed, and no core case makes lane and mode disagree |
| 20260818-a-write-placed-before-a-self-check-makes-the | unguarded | - | the merge test of a tracked lane file was removed, and no core merge case carries such a file |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | unguarded | - | the check that drove a refusal through a fail-open host was removed, and no automatic check covers this throw path now |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | unguarded | - | the check that raced two writers of claims and reservations was removed, and no automatic check runs that race now |
