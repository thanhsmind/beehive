# vr-10t — independent check of vr-10 (preamble layers and the preamble measure)

Cell under test: vr-10, commits 64093318d and 3f2f567bb (`git log --grep 'cell: vr-10'`). PRD BEE-07, decision D12.
Tester: vrw-vr-10t. I share no context with the implementer. Date 2026-12-18. Tested revision: HEAD 479eaf5a1 on wt/verify-results, which contains both vr-10 commits.

## Result

vr-10 is green on a clean export of HEAD. The cell verify passes 108/108, and every acceptance case holds, both in the built binary and in unit tests. The verify is red in the shared worktree (106 passed, 2 failed). Uncommitted, in-progress work from another cell (`verdict` verbs) causes those failures, not vr-10 (Findings 1). I added two tests for acceptance cases that had none. Each one goes red under a mutant that breaks the behaviour it covers. I changed no product code.

## Builds and runs

The shared worktree holds another worker's uncommitted edits: `verbs/mod.rs`, `registry_payload.json`, `catalog.rs`, `budget.rs` and new `verbs/verdict/`. So I measured vr-10 on a clean export of HEAD: `git archive HEAD | tar -x -C /tmp/vr10t-clean`, with the worktree's `target/` copied in so the build cache is reused.

| # | Command | Where | Exit | Tests |
|---|---|---|---|---|
| 1 | `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee session_preamble` (cell verify) | shared worktree | 101 | 106 passed, 2 failed |
| 2 | same cell verify | clean export of HEAD | 0 | 108 passed, 0 failed |
| 3 | `cargo test --release ... -p bee --bin bee report_context` (vr-10's second verify) | clean export of HEAD | 0 | 9 passed |
| 4 | `cargo build --release ... -p bee --bin bee` | clean export of HEAD | 0 | — |
| 5 | `bee report context --preamble --json`, the binary from row 4, cwd = this worktree | worktree | 0 | — |
| 6 | `bee report context --preamble` (text) | worktree | 0 | — |
| 7 | `cargo test --release ... -p bee --bin bee report_context` with my two tests | clean export + my test file | 0 | 11 passed |
| 8 | same, under two mutants (below) | clean export, mutated | 101 | 8 passed, 3 failed |
| 9 | proof: `cargo clippy ... -- -D warnings && cargo test --release --no-fail-fast ...` | clean export + my test file | see Full proof | see Full proof |

## Measure: `bee report context --preamble --json` in this worktree

Tokens are bytes/4, as the verb defines them. A layer row is the byte delta that layer adds on top of the layers before it.

| Layer | Bytes | Tokens |
|---|---|---|
| core | 1906 | 476 |
| project | 2006 | 501 |
| task | 1567 | 391 |
| reference | 3023 | 755 |

| Mode | Layers | Bytes | Tokens | Probe hits (any source) | Hits in rendered text |
|---|---|---|---|---|---|
| full | core,project,task,reference | 8502 | 2125 | 20/20 | 20/20 |
| layered (default) | core,project,task | 5479 | 1369 | 19/20 | 8/20 |

The layered default cuts the first-turn preamble by 3023 bytes, about 755 tokens (36%). It costs one probe: `config.get` is found in neither the rendered layered text, the playbooks nor `docs/knowledge`. The text mode prints the same numbers: `full [core,project,task,reference]: 8502 bytes, ~2125 tokens, 20/20 found (20 in the rendered text)` and `layered [core,project,task]: 5479 bytes, ~1369 tokens, 19/20 found (8 in the rendered text)`.

Per probe (full_rendered, layered_rendered, via_route, via_knowledge): only `config.get` is false on every source except `full_rendered`. Seven probes are found only through knowledge text once the reference layer is off: `cells.reopen`, `cells.block`, `cells.dissent`, `state.route`, `decisions.search`, `policy.report`, `report.errors`.

The same binary run from the store checkout (main 973ac3eff) gives core 1892, project 2199, task 2020, reference 3023 bytes; full 9134 bytes 20/20, layered 6111 bytes 19/20 (8 rendered). The reference layer is the same size in both; the other layers depend on the repo's state.

## Acceptance cases

| Case (plan vr-10 action and truths) | Proof | Result |
|---|---|---|
| Default layers are core, project, task; the default preamble omits the reference layer (the command-name list) | unit `default_layers_drop_the_command_name_list_and_point_at_help_and_route` (budget.rs); run 5 layered mode | pass |
| The reference layer is replaced by one pointer line naming `bee <verb> --help --brief` and `bee route` | same unit test (asserts `REFERENCE_POINTER_LINE`) | pass |
| Listing `reference` in `preamble.layers` restores the list | unit `listing_reference_restores_the_command_name_list` | pass |
| Core always loads; an unknown layer name is ignored | unit `core_is_always_loaded_and_unknown_layer_names_are_ignored` | pass |
| The task layer gates task-bound sections | unit `the_task_layer_gates_the_fix_at_block` | pass |
| The project layer gates this repo's commands and links | **added** `the_project_layer_gates_standard_commands_and_doc_links` (report_context.rs) | pass; red under mutant A |
| `--preamble` prints bytes and tokens per layer | unit `preamble_report_has_a_size_row_per_layer_and_hits_for_both_modes`; runs 5 and 6 | pass |
| Probe hits for full vs layered mode, 20 probes from `tests/fixtures/preamble_probes.json` | units `preamble_probe_fixture_names_twenty_verbs_the_catalog_knows`, `preamble_report_has_a_size_row_...`; run 5 | pass |
| A probe is found through route text or knowledge text | unit `preamble_probe_finds_a_verb_through_knowledge_or_route_text` | pass (see Findings 2 on what "route" means here) |
| `--preamble --json` parses | unit `report_context_parse_accepts_the_preamble_flag`; run 5 | pass |
| The measure renders its own layer sets whatever the repo's `preamble.layers` lists, so a repo that turned `reference` on still gets a real full-vs-layered comparison | **added** `the_preamble_measure_renders_its_own_layer_sets_whatever_the_repo_config_lists` | pass; red under mutant B |

Mutants (clean export only, restored after; run 8):
- A: `budget.rs` `if !recorded_keys.is_empty() && on(PreambleLayer::Project)` becomes `if !recorded_keys.is_empty()`. Then `the_project_layer_gates_standard_commands_and_doc_links` fails.
- B: `report_context.rs` `render_layers` passes `None` instead of `Some(layers)`. Then `the_preamble_measure_renders_its_own_layer_sets_whatever_the_repo_config_lists` and the existing `preamble_report_has_a_size_row_...` fail.

## Full proof

Brief proof command, run on the clean export with my test file in place:
`PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings && PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`

clippy exit 0. cargo test exit 101: 7241 passed, 13 failed, 31 ignored, across 56 green test binaries plus 2 red ones. None of the 13 involve vr-10 or the two added tests. All `report_context` and `session_preamble` tests pass.
- 11 come from the export itself: it has no `.git` and sits under the temp dir. The herding `parse_options_*` tests (4) fail because `git rev-parse --git-common-dir` failed. The write_guard `cross_project_*` tests (3) fail because the manifest dir must sit outside the temp dir. The write_guard `git_stash_*`/`git_push_*` tests (2) get NotFound. `drivers::tests::test_release_authorizations_git_ignored` reports not a git repository. `errors_record_..._outside_temp_dir` fails because its "outside" root is inside the temp dir.
- `knowledge_ratchet.rs:73`: `dangling_code_path` 338 findings against a baseline of 349, so the ratchet asks for the baseline to be lowered. This is a tighten request in a no-git export, not new debt.
- `cli_shape::...no_shipped_command_spelling_is_refused_by_the_widened_guard`: all 5 refused spellings are `bee bench run --check-only` (in plan.md and vr-11t.md). This is the vr-11 gap that vr-11t already recorded.

## Findings

1. The verify is red in the shared worktree, from work outside vr-10. `the_command_surface_section_stays_inside_its_character_budget` (tests.rs:422) and `command_surface_header_names_help_brief_and_json_count_within_budget_with_team_verbs` (tests.rs:446) fail with `3205 >= 3200`. The command list grew to 273 names because the uncommitted `verdict` verbs are registered, which pushes the reference section 5 characters past `COMMAND_SURFACE_BUDGET_CHARS`. At HEAD both pass. While I worked, the owning worker began shortening `command_surface_header_note` in `budget.rs` (uncommitted), which looks aimed at this. I left `budget.rs` alone.
2. A departure in wording, not a red result. The plan says a probe verb is found "through `bee route` or knowledge search". The implementation never calls `bee route` or `bee knowledge search`. `via_route` is a substring match for `bee <verb words>` over `.bee/playbooks/**/*.md`, `.bee/LEADER.md` and `LEADER.md`. `via_knowledge` is the same match over `docs/knowledge/**/*.md`. The hit count measures whether the verb is written down somewhere an agent can read, not whether a routing call returns it. The leader decides whether that proxy is enough for D12.
3. `bee report context --preamble` took 8.9 s (JSON) and 13.8 s (text) in this worktree, by the verb's own timing line. It renders the preamble four times and reads every knowledge and playbook file. That is fine for a report verb, but it should stay out of any hook path.
4. One probe, `config.get`, has no home outside the reference layer. A layered session can only reach it through `bee <verb> --help --brief`. Whether to name it in a playbook or a knowledge concept is outside this cell.

## Departures

- I added the two tests to `verbs/report_context.rs`, not `hooks/session_preamble/budget.rs`, and without a reservation. The cell says to reserve first, but this round forbids every bee command except `bee herding notify`, so I could not reserve. `budget.rs` was being edited by another writer during this round, so I kept out of it. The project-layer test goes through `render_layers`, the same entry the measure uses, so it covers the hook's gating without touching that file. I told the leader with `bee herding notify`.
