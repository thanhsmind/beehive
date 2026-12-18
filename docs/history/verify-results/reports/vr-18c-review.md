# vr-18c review — critical patterns part 3 of 3

Read when: you need to know how each of these 18 critical patterns is guarded, or why one is not.

Kinds follow D8: signature (printed text), behavioral (an existing test fn that fails when the lesson breaks), doctrine, unguarded.

| pattern | kind | source | reason |
|---|---|---|---|
| 20260818-defaults-merged-into-a-read-erase-the-difference-between-absent-and-refused | unguarded | - | uat_gate_approved in uat.rs ORs the lane record with the default record, and no test or doctrine line tells a planner to check what a read does to absent fields before writing a presence rule |
| 20260819-a-test-that-derives-its-fixture-from-the-constant-under-test-only-proves-the-code-agrees-with-itself | behavioral | `doc_deferral_door_dry_run_detail_caps_the_sample_and_still_names_the_exact_count` | drivers/tests.rs pins 27 files, "and 7 more" and 20 samples as literals, the form the pattern prescribes |
| 20260821-a-door-placed-before-an-older-one-inherits-every-case-the-older-one-answered | behavioral | `a_featureless_default_record_is_refused_without_inventing_a_feature_to_protect` | route_lane_targeting.rs asserts the absence of the shadowed door's false sentence |
| 20260821-a-faked-seam-hides-the-parse | behavioral | `extract_agent_wait_status_reads_the_captured_live_reply` | herding/run.rs pins the extraction to a captured live herdr reply, with no fake in between |
| 20260821-a-platform-job-red-on-a-build-error-is-an-unknown-number-of-failures | unguarded | - | windows.yml runs one cargo test --release step with no cargo test --no-run step before it, so a compile error still arrives as the same red as a failing assertion |
| 20260821-instruction-text-is-an-untested-code-path | behavioral | `every_site_teaching_the_proof_line_shows_a_qualified_result` | proof_gate.rs reads PROOF_RESULT_VALUES as text and requires each teaching site to show one of its values; the verify map list itself stays untested |
| 20260825-a-flake-is-a-defect-in-the-tests-mechanism | behavioral | `binary_freshness_reports_not_ok_on_a_version_mismatch` | doctor/tests.rs asserts the mismatch is not ok, the product bug the flake was reporting; the rename-install helper beside it removes the ETXTBSY race |
| 20260825-a-guard-deleted-with-its-runtime-is-a-guard-removed | behavioral | `statusline_reaches_the_bee_binary` | statusline_contract.rs executes the vendored script against a stub binary, the execution half that byte identity cannot prove |
| 20260825-cargo-test-stops-at-the-first-failing-target | behavioral | `every_ci_lane_runs_the_suite_with_no_fail_fast` | new test in critical_regressions_3.rs reads ci.yml and windows.yml and requires --no-fail-fast on every cargo test line |
| 20260825-plausibility-is-not-evidence-and-only-a-second-reader-catches-it | unguarded | - | the lesson is an author verifying a diagnosis before filing it, and no refusal text, test or doctrine line checks that a second reader or second sample stands behind an attribution |
| 20260826-a-non-event-in-a-mined-stream-teaches-a-lesson-out-of-silence | behavioral | `one_run_a_short_line_and_a_plan_followed_statement_log_nothing` | mailbox_digest.rs shows the plan-followed statement produces no mined lesson |
| 20260826-a-truncated-identifier-is-not-an-identifier | behavioral | `two_long_run_ids_sharing_a_prefix_never_collapse_onto_one_name` | mailbox.rs asserts two run ids with a shared 20-character prefix keep distinct slugs and entry paths |
| 20260826-a-wrapper-on-path-is-not-the-binary-a-derivation-reads | behavioral | `a_wrapper_script_is_never_mistaken_for_the_bundled_payload` | opencode_plugin_contracts.rs refuses a wrapper script as the bundled payload the registry derives from |
| 20260827-a-dead-worker-has-the-code-and-is-missing-the-last-mechanical-step | behavioral | `every_namespace_the_dispatcher_serves_is_declared_in_the_registry` | registry_dispatch.rs compares served verbs with the registry payload, so an undeclared verb fails |
| 20260828-an-allowlist-that-names-a-client-grants-every-subcommand-it-has | behavioral | `supervisor_allowlist_carries_no_write_scope_tool_on_either_transport` | herding/control_loop.rs forbids write tools and requires every Bash entry down to the subcommand |
| 20260829-a-guard-that-fails-open-on-data-it-merely-read | signature | `packages/bee-rs/crates/bee/src/hooks/write_guard/tests.rs:80` | the sfg3 to sfg6 cases panic with this text when a malformed record turns the write guard into Delegate |
| 20260830-existence-is-not-evidence | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/plan_claims.rs:146` | the R139 refusal prints this text when a plan's claims table still holds a guessed row |
| 20260920-an-exit-code-several-paths-produce-cannot-prove-a-side-effect-did-not-happen | behavioral | `replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing` | herding/run.rs asserts no job.json exists after a replay, with a hostile transport configured to refuse a spawn |
