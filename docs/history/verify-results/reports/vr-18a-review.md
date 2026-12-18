# vr-18a review — critical patterns part 1 of 3

Read when: you need to know how each of the first 18 critical patterns is guarded, or why one is not.

Order of proof: signature, then behavioral, then doctrine, then unguarded (D8). Behavioral test `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` is new, in `packages/bee-rs/crates/bee/tests/critical_regressions.rs`.

| pattern | kind | source | reason |
|---|---|---|---|
| 20260710-a-boundary-that-lists-field-names-will-leak | unguarded | - | build_entry in verbs/feedback.rs inserts each field by hand and scans only the title; the pitfall is latent there and no map or per-field payload test exists |
| 20260710-a-non-exposure-invariant-needs-a-test-on | unguarded | - | rank output is assembled in verbs/feedback.rs build_ranked_map and no test asserts a stripped cluster key is absent on any output surface |
| 20260710-never-release-another-agents-reservations-on-a-stall | unguarded | - | releasing a live worker's reservations on a stall notice is an orchestrator judgment with no refusal text, test or rule line found in src, tests, scripts, skills or AGENTS.md |
| 20260711-a-control-token-in-free-text-is-injectable | signature | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:989` | the Codex spawn refusal prints that a marker anywhere but the start of the message does not count, which is the anchoring rule of this lesson |
| 20260713-a-guard-that-tests-one-state-is-a | behavioral | `the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits` | new test drives the real write-guard hook in idle and compounding-complete and expects exit 2, with swarming as a control; is_terminal_phase had no test of its own |
| 20260713-a-shared-suite-red-is-not-yours-while | unguarded | - | diagnosing a red by toggling one variable is investigator discipline; no refusal, test or doctrine line encodes the precondition the pattern adds |
| 20260713-promote-an-order-to-the-always-loaded-layer | doctrine | `packages/bee-rs/crates/bee/src/hooks/model_guard.rs:548` | the dispatch door block the model guard injects into every session carries the dispatch prepare command, so the transport rides with the standing order |
| 20260714-a-fail-open-host-swallows-fail-closed-throws | behavioral | `a_write_guard_deny_reaches_the_host_as_exit_two_on_stderr` | hook_contracts proves through the real hook process that a write-guard deny reaches the host as exit 2 on stderr instead of being swallowed into an allow |
| 20260714-a-state-name-that-asserts-history-with-nothing | signature | `packages/bee-rs/crates/bee/src/verbs/state_group/store.rs:230` | check_phase_transition refuses a direct set of phase compounding and prints that it is produced only by recording a real scribing run |
| 20260714-hardcoded-fixture-file-lists-rot-silently | unguarded | - | the hand-listed lib fixtures were Node-era and are gone; no Rust test compares a fixture file list against the directory it mirrors |
| 20260715-shipping-a-lib-file-means-shipping-the-manifest | signature | `packages/bee-rs/crates/bee/src/verbs/cells/obligation.rs:217` | cells add and cells update refuse with REGEN_OBLIGATION when a cell touches a hashed root without its regen check, derived from the code |
| 20260719-with-concurrent-sessions-possible-the-claim-precedes-the | doctrine | `skills/bee-swarming/references/swarming-reference.md:87` | swarming-reference rule 2 orders the orchestrator to claim before spawning and the worker to validate, with session id derived from its own env |
| 20260720-a-structural-review-never-satisfies-the-adversarial-obligation | unguarded | - | whether a validating pass ran the abuse scenario is reviewer behavior; no verb, test or skill line was found that makes the step mandatory or visible |
| 20260721-local-green-is-worthless-if-suites-inherit-harness | signature | `scripts/release.sh:349` | scripts/release.sh refuses to tag until required CI is green on the exact head sha, which is the release gate this lesson names instead of local green |
| 20260722-a-coverage-gate-derives-ground-truth-it-never-compares-two-hand-lists | unguarded | - | the hand-list coverage script was retired with the Node runtime and bee knowledge check has no test pinning that its ground truth is derived |
| 20260722-a-migration-is-not-done-until-its-instructions-are | unguarded | - | counting old and new path mentions in skills and preambles is a manual audit and no check fails when a routing reference never names the new tree |
| 20260723-a-scan-scope-set-from-assumption-passes-green-while-hiding-the-bug | unguarded | - | a scan scoped from memory reports clean like a correct one and nothing measures any census or audit scope against an unrestricted search |
| 20260723-an-append-only-learning-artifact-transmits-obsolete-advice | unguarded | - | the pattern's own enforcement section says no check refuses a recurrence note that leaves the headline stale, and none was found |
