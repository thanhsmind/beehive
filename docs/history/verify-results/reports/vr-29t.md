# vr-29t — independent check of vr-29 (BEE-07, D12)

Subject: commit 50320679f (`cell: vr-29`), report `reports/vr-29.md`. I share no context with its implementer.

Binary: `cargo build --release -p bee --bin bee` in this worktree at HEAD 50320679f, exit 0. The tree also held another worker's uncommitted `verbs/bench_group.rs`, `tests/verdict_acceptance_trust.rs` and `bench.md`; the bench_group diff adds no command, so the command surface the preamble renders is HEAD's.

## Cases

| # | Case | Command | Exit | Result |
|---|---|---|---|---|
| 1 | Probe file unchanged from 04f6e279a | `git diff --quiet 04f6e279a -- packages/bee-rs/crates/bee/tests/fixtures/preamble_probes.json`; `sha256sum` of the file and of `git show 04f6e279a:<file>` | 0 | unchanged; both sha256 `a2458f95…4c7703`; last commit to touch it is 64093318d |
| 2 | Fresh onboarded project (temp dir, `.bee/onboarding.json` completed, `.bee/state.json` idle, no docs/knowledge, not a git repo) | `bee report context --preamble --json` | 0 | full 4281 B / 1070 t, 20/20 hits, 20 rendered; layered 2728 B / 682 t, 20/20 hits, 20 rendered; layers core 2619, project 109, task 0, reference 1553 |
| 3 | This checkout | `bee report context --preamble --json` | 0 | full 8581 B / 2145 t, 20/20, 20 rendered; layered 7028 B / 1757 t, 20/20, 20 rendered; layers core 3399, project 2062, task 1567, reference 1553 |
| 4 | Fresh project: hits come only from the rendered text | `jq` over case 2 | 0 | every probe `full_rendered` and `layered_rendered` true, `via_route` and `via_knowledge` false |
| 5 | Cell verify, unit half | `cargo test --release … -p bee --bin bee -- report_context preamble` | 0 | 127 passed, 0 failed |
| 6 | Cell verify, integration half | `cargo test --release … -p bee --test preamble_layers` | 0 | 6 passed, 0 failed (2 from vr-29, 4 added here) |
| 7 | clippy on the test target | `cargo clippy … -p bee --test preamble_layers -- -D warnings` | 0 | no warnings |

Every number in cases 2 and 3 equals the vr-29 table: bytes, tokens, hits and rendered hits, and the 1553-byte reference delta. Layered sits 1553 B below full in both places (18% here, 36% in the fresh project).

## Tests added (`tests/preamble_layers.rs`)

- `layer_sizes_sum_to_each_mode_and_tokens_are_bytes_over_four`: in a fresh project, core+project+task bytes equal layered bytes, all four equal full bytes, reference bytes equal full minus layered and are above 0, tokens are bytes/4 for every layer and mode, each mode counts 20 probes.
- `fresh_project_hits_come_only_from_the_rendered_preamble`: 20/20 is not propped up by the route or knowledge corpus.
- `the_report_is_the_same_on_a_second_run`: the measure is deterministic.
- `the_report_measures_the_probe_fixture_and_every_probe_is_a_real_command`: the report's probes equal the fixture's question and verb pairs in order, 20 distinct verbs, and `bee <verb> --help --brief` exits 0 for each, so a probe cannot hit on a name that is not a command.

## Findings

- Green. vr-29's claims hold: 20/20 in layered mode in both places, the byte and token numbers, the probe file unchanged.
- vr-29 loosened two unit assertions in `verbs/report_context.rs`: `reference.bytes > 3000` became `> 1000`, and `layered.rendered_hits < full.rendered_hits` became equality. Both pinned the behaviour this cell fixed; the reference delta is now 1553 B. Equality is stricter than before, and vr-29 added `layered.bytes < full.bytes`. I judge the change justified, not a weakening of the probe check.
- The 20 probes cover all 14 `LEADER_VERB_GROUPS` (backlog, cells, config, decisions, dispatch, knowledge, mailbox, orient, policy, report, state, status, test, worktree). If a group were renamed out of the catalog, its names-only line would drop and a probe would go red, so the list cannot drift silently.

## Skipped

- Mutation check (drop `config` from `LEADER_VERB_GROUPS`, rerun, restore): the concurrent-worker git guard refused the restore step because 4 workers are live in this tree. I did not edit the shared product file; `budget.rs` is unchanged (`git diff --quiet` exit 0).
- An end-to-end `bee hook session-init` run: role resolution can call an external board, so a run here depends on the machine. The default-layer path of `build_session_preamble_within` is covered by the budget.rs unit test `default_layers_drop_the_command_name_list_and_point_at_help_and_list_leader_verbs`.
- The checkout measure (case 3) read the real user-global config, because the write guard refused a shell line that set `BEEHIVE_CONFIG_DIR`. The integration test sets it to a temp dir and passes, and the numbers match vr-29's.

## Unknown

- The real hook caps the preamble at `PREAMBLE_BUDGET_BYTES` (9500). Layered is 7028 B here, so nothing is cut. I did not test a project whose layered text passes that cap.

## Full suite (red, one test)

Command: `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`, exit 101. clippy passed. Tests: 7414 passed, 1 failed. Sibling workers committed 1105ecf5b, b2571ed2b and 0ec16668e on this branch during the run.

```
test knowledge_check_findings_never_exceed_the_baseline ... FAILED
crates/bee/tests/knowledge_ratchet.rs:73:5
dangling_code_path: 351 findings, baseline 349
```

Finding (red, against vr-29): vr-29's edit to `docs/knowledge/areas/hook-runtime/token-economy-of-injected-context.md` names the code span `tests/preamble_layers.rs` in the body. `code_path_of_span` takes it as a repo path, because it contains `/` and has an extension, and `git ls-files` has no such path. The tracked file is `packages/bee-rs/crates/bee/tests/preamble_layers.rs`. That is one of the two new findings. I could not attribute the other. The parent of 50320679f has no such span. The fix is to spell the full tracked path in that concept. That file is outside this cell's scope, so I did not change it.
