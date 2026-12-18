# vr-6 review — every critical pattern, one by one

Read when: you need to know how each critical pattern is guarded, or why one is not.

Rule (D8): a signature is a Rust regex over text printed when the failure recurs, and its sample is verbatim at `signature_source`. A pattern with no printed text is `behavioral` and names an existing cargo test. A pattern whose lesson is a doctrine line is `doctrine`. A pattern with none of these is `unguarded`.

Totals: 10 signature, 27 behavioral, 5 doctrine, 18 unguarded (60 critical).

Method: for each of the 60 I extracted the quoted strings of the body and searched `packages/bee-rs/crates/bee/{src,tests}` and `scripts/` for the printed refusal or log line and for a guarding cargo test (`rg` on the symptom words and the keywords of the title). The 18 unguarded rows are the ones left after vr-18a to vr-18c classified the rest, and each carries the specific reason from its frontmatter. That is a keyword search, not a per-pattern code audit, so an `unguarded` row means no guard was found, not that none exists.

| pattern | kind | source | reason |
|---|---|---|---|
| 20260710-a-boundary-that-lists-field-names-will-leak | unguarded | - | build_entry in the feedback verb inserts each field by hand and scans only the title, with no field-to-validator map and no payload-per-field test |
| 20260710-a-non-exposure-invariant-needs-a-test-on | unguarded | - | no test in the feedback verb asserts that a stripped cluster key is absent from the library return, the rank JSON output and the prompt render |
| 20260710-never-release-another-agents-reservations-on-a-stall | unguarded | - | release by an orchestrator trusting a stalled notice is a human judgment, and no refusal text, test or written rule in the repository checks progress on disk first |
| 20260711-a-control-token-in-free-text-is-injectable | signature | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:989` | signature printed on recurrence at the cited line |
| 20260713-a-guard-that-tests-one-state-is-a | behavioral | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` | regression test fails when the lesson is broken |
| 20260713-a-shared-suite-red-is-not-yours-while | unguarded | - | diagnosing a shared-suite red by toggling one variable is investigator discipline, and no refusal, test or doctrine line in the repository encodes the precondition |
| 20260713-promote-an-order-to-the-always-loaded-layer | doctrine | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:548` | doctrine line that encodes the lesson |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | behavioral | `a_write_guard_deny_reaches_the_host_as_exit_two_on_stderr` | regression test fails when the lesson is broken |
| 20260714-a-state-name-that-asserts-history-with-nothing | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/store.rs:230` | signature printed on recurrence at the cited line |
| 20260714-hardcoded-fixture-file-lists-rot-silently | unguarded | - | the hand-listed lib fixtures were Node-era and retired, and no Rust test compares a fixture file list against the directory it mirrors |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `packages/bee-rs/crates/bee/src/verbs/cells/obligation.rs:217` | signature printed on recurrence at the cited line |
| 20260719-with-concurrent-sessions-possible-the-claim-precedes-the | doctrine | `skills/bee-swarming/references/swarming-reference.md:87` | doctrine line that encodes the lesson |
| 20260720-a-structural-review-never-satisfies-the-adversarial-obligation | unguarded | - | whether a validating pass ran the abuse scenario against the rule is reviewer behavior, and no verb, test or skill line makes that step mandatory or visible |
| 20260721-local-green-is-worthless-if-suites-inherit-harness | signature | `scripts/release.sh:349` | signature printed on recurrence at the cited line |
| 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists | unguarded | - | the hand-list coverage script it diagnoses was retired with the Node runtime, and bee knowledge check has no test pinning that its ground truth is derived |
| 20260722-a-migration-is-not-done-until-its-instructions-are | unguarded | - | the audit counts old and new path mentions in skills and preambles by hand, and no check or test fails when a routing reference never names the new tree |
| 20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug | unguarded | - | a scan whose scope was typed from memory looks identical to a correct one, and nothing in the repository measures any census or audit scope against an unrestricted search |
| 20260723-an-append-only-learning-artifact-transmits-obsolete-advice | unguarded | - | the pattern's own enforcement section says no check refuses a recurrence note that leaves the headline stale, and none exists in the repository |
| 20260724-a-lost-update-race-closes-only-when-both-writers-lock | behavioral | `store_lock_serializes_concurrent_state_mutators_with_no_lost_update` | concurrency.rs test races state mutators under the store lock |
| 20260724-canonical-source-tests-cannot-see-vendoring-drift | behavioral | `canonical_and_vendored_statusline_are_byte_identical` | compares canonical and vendored copies byte for byte |
| 20260724-scheduler-blind-to-regen-side-effects | behavioral | `compute_schedule_serializes_cells_sharing_a_regen_obligation_root` | regression test fails when the lesson is broken |
| 20260724-worktree-inherits-stale-cells | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/policy.rs:558` | signature printed on recurrence at the cited source |
| 20260725-a-resolver-added-beside-the-old-one-is-dead-code | doctrine | `skills/bee-principle-migrate-callers-then-delete/SKILL.md:9` | doctrine line that encodes the lesson |
| 20260728-one-membership-hand-copied-six-times-has-no-owner-and-no-alarm | behavioral | `terminal_phase_membership_copies_agree_and_are_the_known_four` | regression test fails when the lesson is broken |
| 20260729-a-gate-keyed-on-an-annotation-misses-exactly-what-it-exists-to-catch | unguarded | - | the wording-derived every-turn rule check lived in a Node test retired with that runtime, no Rust test or doctrine line now requires a gate trigger to be derived from the artifact instead of an author-applied marker |
| 20260729-an-advisory-check-that-is-wrong-survives-because-it-cannot-cost-anything | unguarded | - | the advisory skill_lint and its blocking reachability suite were both retired with the Node runtime, and no repository rule says a knowingly wrong advisory check must be fixed or deleted, so the lesson lives only in this body |
| 20260805-source-that-ships-without-reinstalling-the-binary-the-hooks-call-is-inert | behavioral | `binary_freshness_reports_not_ok_on_a_newer_source_input` | regression test fails when the lesson is broken |
| 20260806-a-guard-on-the-shared-index-does-not-stop-a-path-scoped-commit-naming-someone-elses-file | unguarded | - | the git commit arm of the write guard only flags --all and -a, and the pathspecs after -- are never checked against another worker's reservation, so a scoped commit naming a sibling's reserved file still passes |
| 20260806-arm-a-refusal-only-after-its-own-remedy-is-proven-to-work | behavioral | `the_lane_guard_holds_git_and_writes_but_never_the_unbind_that_escapes_it` | regression test fails when the lesson is broken |
| 20260807-fix-the-fan-out-not-the-cell-of-it-that-was-reported | behavioral | `bare_id_label_on_a_cell_dispatch_is_rewritten_to_carry_the_title` | regression test fails when the lesson is broken |
| 20260812-a-guard-and-its-tests-are-one-model-so-green-proves-only-that-the-model-agrees-with-itself | unguarded | - | the lesson is a review habit of counting the live lane store and building fixtures from the measured shapes, and only the judge door's own tests exist, so nothing fails when a new guard ships with a one-record fixture |
| 20260813-a-refusal-from-one-verb-of-a-family-does-not-speak-for-the-verb-the-contract-rests-on | behavioral | `finish_caps_at_main_without_running_the_declared_test_and_records_boundary` | regression test fails when the lesson is broken |
| 20260814-a-phase-record-that-drifts-is-caught-by-the-guard-that-counts-things-not-the-one-that-reads-state | signature | `packages/bee-rs/crates/bee/src/verbs/drivers/tests.rs:5964` | signature printed on recurrence at the cited source |
| 20260814-probing-a-mutating-verb-against-the-default-record-is-still-a-write | unguarded | - | bee state gate from an unbound session outside a worktree still writes the default state.json record without refusing, and no doctrine line tells a prober to use --help or a scratch store |
| 20260818-a-green-count-is-not-evidence-that-your-new-test-ran | doctrine | `.bee/expertise/tests/patterns/proving-the-code-under-test-ran.md:58` | doctrine line that encodes the lesson |
| 20260818-a-never-do-x-twice-constraint-is-invisible-to-a-suite-that-only-asserts-outcomes | behavioral | `stop_reads_the_transcript_exactly_once_per_turn` | regression test fails when the lesson is broken |
| 20260818-a-rule-checked-at-two-points-needs-one-shared | behavioral | `uat_door_reads_route_lane_and_is_exempt_when_mode_disagrees_toward_standard` | regression test fails when the lesson is broken |
| 20260818-a-sweep-proven-by-a-matcher-inherits-the-matchers-blind-spots | doctrine | `skills/bee-principle-red-before-green/SKILL.md:25` | doctrine line that encodes the lesson |
| 20260818-a-write-placed-before-a-self-check-makes-the | behavioral | `a_green_merge_of_a_tracked_lane_file_emits_no_mutated_tracked_files_warning` | regression test fails when the lesson is broken |
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused | unguarded | - | uat_gate_approved in uat.rs ORs the lane record with the default record and no test or doctrine line tells a planner to check what a read does to absent fields before writing a rule that turns on presence |
| 20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself | behavioral | `doc_deferral_door_dry_run_detail_caps_the_sample_and_still_names_the_exact_count` | regression test fails when the lesson is broken |
| 20260821-a-door-placed-before-an-older-one-inherits-every-case-the-older-one-answered | behavioral | `a_featureless_default_record_is_refused_without_inventing_a_feature_to_protect` | regression test fails when the lesson is broken |
| 20260821-a-faked-seam-hides-the-parse | behavioral | `extract_agent_wait_status_reads_the_captured_live_reply` | regression test fails when the lesson is broken |
| 20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures | unguarded | - | windows.yml runs one cargo test --release step with no cargo test --no-run step before it, so a compile error still arrives as the same red as a failing assertion and nothing refuses that |
| 20260821-a-vendored-binary-is-a-second-place-the-feature-must-land | behavioral | `vendored_binary_planned_when_host_binary_stale` | onboard plans the vendored binary copy when the host binary is stale |
| 20260821-instruction-text-is-an-untested-code-path | behavioral | `every_site_teaching_the_proof_line_shows_a_qualified_result` | regression test fails when the lesson is broken |
| 20260825-a-flake-is-a-defect-in-the-tests-mechanism | behavioral | `binary_freshness_reports_not_ok_on_a_version_mismatch` | regression test fails when the lesson is broken |
| 20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed | behavioral | `statusline_reaches_the_bee_binary` | regression test fails when the lesson is broken |
| 20260825-a-guard-that-cannot-pass-teaches-agents-to-ack-it | signature | `packages/bee-rs/crates/bee/src/verbs/cells/tests.rs:10739` | signature printed on recurrence at the cited source |
| 20260825-cargo-test-stops-at-the-first-failing-target | behavioral | `every_ci_lane_runs_the_suite_with_no_fail_fast` | regression test fails when the lesson is broken |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | unguarded | - | the lesson is about an author verifying a diagnosis before filing it, and no refusal text, cargo test or doctrine line in the repo checks that a second reader or a second sample stands behind an attribution |
| 20260826-a-non-event-in-a-mined-stream-teaches-a-lesson-out-of-silence | behavioral | `one_run_a_short_line_and_a_plan_followed_statement_log_nothing` | regression test fails when the lesson is broken |
| 20260826-a-truncated-identifier-is-not-an-identifier | behavioral | `two_long_run_ids_sharing_a_prefix_never_collapse_onto_one_name` | regression test fails when the lesson is broken |
| 20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads | behavioral | `a_wrapper_script_is_never_mistaken_for_the_bundled_payload` | regression test fails when the lesson is broken |
| 20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step | behavioral | `every_namespace_the_dispatcher_serves_is_declared_in_the_registry` | regression test fails when the lesson is broken |
| 20260828-an-allowlist-that-names-a-client-grants-every-subcommand-it-has | behavioral | `supervisor_allowlist_carries_no_write_scope_tool_on_either_transport` | regression test fails when the lesson is broken |
| 20260829-a-guard-that-fails-open-on-data-it-merely-read | signature | `packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs:80` | signature printed on recurrence at the cited source |
| 20260830-existence-is-not-evidence | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/plan_claims.rs:146` | signature printed on recurrence at the cited source |
| 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen | behavioral | `replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing` | regression test fails when the lesson is broken |
| 20261218-a-release-tagged-while-required-ci-is-red-on-the-same-sha | signature | `scripts/release.sh:349` | signature printed on recurrence at the cited source |
