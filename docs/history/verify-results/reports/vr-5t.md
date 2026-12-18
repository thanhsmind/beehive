# vr-5t: independent check of vr-5 (D7 cap refusals)

Cell under test: vr-5, commit 3f8540aaf. Files: `cells/finish_support.rs` (`code_cap_refusal` and helpers) and `cells/handlers_close.rs` (the call sits before the verify-string match), plus four unit tests in `cells/tests.rs`.

Verdict: **green.** All four vr-5 acceptance truths hold against the real release binary, and the cell verify passes. Every acceptance case already has a unit test, so this cell adds no tests.

## Sandbox

- Binary: `bash .bee/verify/verify-app/control-bee build`, a release build of this worktree.
- Sandbox: run `20261218-123011-1635414`, onboarded by `control-bee launch`.
- Evidence: `~/.local/state/bee-verify/evidence/20261218-123011-1635414/` (the `.cmd`, `.out` and `.exit` files for each step; snapshots `state-after-caps` and `state-final`).
- Setup through real verbs only: `state start-feature vr5t`, `gate --preview`, `gate --merge --approved true`, `state route --set`, then `cells add`, `cells claim` and `state worker add` for five `role: code`, `lane: small` probe cells, each with its own file. One probe commit is `ab4e084`.
- P1 findings were recorded with `reviews create` and `reviews record --kind finding|decision`.
- Every cap ran `cells cap --id <id> --files src/<id>.txt --report '{"outcome":"probe","commit":"ab4e084","files":[...],"tests":"<proof>","deviations":[]}' --no-mistakes --json`.

## Acceptance cases (vr-5 truths)

| # | Case | Cell verify | Proof `tests` string | Exit | Result |
|---|---|---|---|---|---|
| 1 | Self-reported proof is refused | `checked manually` | `checked manually — green:unit — by eye` | 1 | `capCell: cell "vr5t-self" refused — self-reported proof: the command segment "checked manually" is not a runnable command. FIX: run the cell's verify command and pass it verbatim as the proof command segment.` (evidence 025) |
| 2a | 0-test proof is refused | `cargo test nomatch` | `cargo test nomatch — green:unit — running 0 tests` | 1 | `capCell: cell "vr5t-zero" refused — the proof records 0 tests run ("0 passed" / "running 0 tests"), so nothing was proven. FIX: correct the test filter in the verify command so at least one test runs, run it, and cap with that output.` (026) |
| 2b | 0-test proof is refused | `cargo test nomatch` | `… — test result: ok. 0 passed; 0 failed` | 1 | same refusal (027) |
| 2c | 0-test proof is refused, runner-gated phrase | `cargo test nomatch` | `… — no tests ran` | 1 | same refusal (028) |
| 3 | Open P1 refuses the cap | `test -f src/vr5t-p1.txt` | `test -f src/vr5t-p1.txt — green:unit — file exists`, with review `rev-vr5t` finding F1 `{severity P1, cell vr5t-p1, status open}` | 1 | `capCell: cell "vr5t-p1" refused — 1 open P1 review finding(s) (rev-vr5t:F1). P1 always blocks. FIX: land the fix, then record the review decision with p1_resolutions naming each P1 and the cell that fixed it, or mark the finding status resolved, then retry the cap.` (029) |
| 4 | A valid proof still caps | `test -f src/vr5t-good.txt` | `test -f src/vr5t-good.txt — green:unit — file exists` | 0 | `status: capped`, `trace.verify_command: test -f src/vr5t-good.txt` (030) |

The refused cells kept `status: claimed` (`cells show`, evidence 035 and 036). Every refusal names a FIX line.

## Edges beyond the acceptance list, checked live

| Case | Command and input | Exit | Result |
|---|---|---|---|
| P1 cleared by `p1_resolutions` | `reviews record --id rev-vr5t --kind decision` with `{"status":"approved","p1_resolutions":[{"finding":"F1","cell":"vr5t-p1-fix"}]}`, then the case 3 cap again | 0 | capped (032) |
| A P1 with `status: resolved`, an open P2 on the same cell and an open P1 on another cell do not block; a real count passes the zero-test check | review `rev-vr5t-2` with findings R1 (P1, vr5t-zero, resolved), R2 (P2, vr5t-zero, open) and R3 (P1, other-cell, open), then cap vr5t-zero with `cargo test nomatch — green:unit — test result: ok. 3 passed; 0 failed` | 0 | capped (042) |
| Multi-target output | cap vr5t-multi (verify `cargo test -p demo`) with `… — lib test result: ok. 12 passed; 0 failed; doc-tests running 0 tests` | 1 | zero-test refusal (033) |
| Same cell, summary line only | `… — test result: ok. 12 passed; 0 failed` | 0 | capped (034) |

Finding, severity consider: the multi-target row is a false reject. A real `cargo test` run that covers more than one target prints `running 0 tests` for an empty doc-test target even when other targets ran tests. vr-5 matches the phrase anywhere in the proof, which follows the vr-5 action text word for word ("whose output says '0 passed' or 'running 0 tests'"). The cost today is small: a worker pastes a summary line, not raw output, and the FIX line tells them how to recover. A follow-up could refuse only when no non-zero `N passed` appears. That is a product change, and this cell does not make it.

## Verify

Command: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::`

- In this shared worktree it exited 101 with a compile error at `crates/bee/src/verbs/verdict/mod.rs:116` and `:177` (`unexpected end of macro invocation`). That file is uncommitted, in-progress work by a sibling cell (untracked `verbs/verdict/`, modified `verbs/mod.rs`); it is not vr-5 code.
- On a `git archive HEAD` export of 3f2f567bb (which contains 3f8540aaf), with the generated `.pi/extensions/bee-guard` copied in because `build.rs` reads it and it is not tracked, and with `CARGO_TARGET_DIR=/tmp/vr5t/target`, it exited 0: `running 565 tests` and `test result: ok. 555 passed; 0 failed; 10 ignored; 0 measured; 6009 filtered out`. The four vr-5 tests passed: `code_cap_refuses_a_self_reported_proof_and_accepts_a_runnable_one`, `code_cap_refuses_a_zero_test_proof_and_accepts_a_real_test_count`, `code_cap_refuses_an_open_p1_and_accepts_once_resolved` and `docs_only_cells_keep_their_current_cap_rules`. The count matches vr-5's own report (555).

## Tests added

None. Each vr-5 truth has a unit test with a refusal and a positive case. Three edges have no unit test, and only the live drive above covers them:

- a P1 cleared by finding `status: resolved` rather than `p1_resolutions`;
- a P2, or another cell's P1, must not block;
- the runner-gated phrases (`0 tests`, `no tests ran`) must not refuse when the verify names no test runner.

Adding them needs a reservation on `cells/tests.rs`, and this round allows no bee command except notify. A follow-up test cell can pick them up.

## Rework round

Commits under test: 091ad07cb and 1a0129d9b (the newest commit with trailer `cell: vr-5`). They change `finish_support.rs` in two ways. A keyless P1 counts against a cell when its session's `included` names that cell with `type: cell`. The zero-test check also sums every `test result:` count in the proof text.

Verdict: **green, with one finding.** Both rework cases hold on the real binary, and the cell verify passes. A keyless P1 in a session scoped by feature does not block the cap (finding R1 below).

### Sandbox

- Binary: `bash .bee/verify/verify-app/control-bee build`, a release build of HEAD 1a0129d9b (clean tree).
- Run `20261218-164205-850190`. Evidence: `~/.local/state/bee-verify/evidence/20261218-164205-850190/`, snapshot `state-rework-final`.
- HEAD now defaults `cells.cap_proof_mode` to `observe`, so the sandbox ran `config set --key cells.cap_proof_mode --value enforce` (evidence 005, exit 0).
- Setup used real verbs only: `state start-feature vr5r`, `put` CONTEXT.md and plan.md, `gate --preview`, `gate --merge --approved true`, `state route --set`, then `cells add`, `cells claim` and `state worker add` for six `role: code` probe cells. The probe commit is `bf2bd06`.
- Reviews were created with `reviews create` and filled with `reviews record --kind finding`. No finding has a `cell` key.

### Cases

| # | Case | Command and input | Exit | Result |
|---|---|---|---|---|
| R-a | Keyless open P1, cell in session scope (the reopen path) | `reviews create` rev-r3 `included:[{type:cell,id:r-p1other}]` (cell already capped), `reviews record` K3 `{severity P1, status open}` with no cell key, `cells reopen`, `cells claim`, then `cells cap --id r-p1other` with `test -f src/r-p1other.txt — green:unit — file exists` | 1 | `capCell: cell "r-p1other" refused — 1 open P1 review finding(s) (rev-r3:K3). P1 always blocks. FIX: …` (085 to 089) |
| R-b | Keyless open P1 in a session scoping another cell | rev-r1 created naming r-p1cell, keyless P1 K1, then cap r-p1other | 0 | capped (073) |
| R-c | Mixed multi-target output, all targets 0 | cap r-allzero (verify `cargo test -p demo`) with `… — test result: ok. 0 passed; 0 failed; 0 ignored; doc-tests running 0 tests test result: ok. 0 passed; 0 failed` | 1 | `capCell: cell "r-allzero" refused — the proof records 0 tests run … FIX: …` (079) |
| R-d | Mixed multi-target, inline: 12 lib tests, 0 doc-tests | cap r-multi with `… — lib test result: ok. 12 passed; 0 failed; 0 ignored; doc-tests running 0 tests test result: ok. 0 passed; 0 failed` | 0 | capped (080). This closes the round-1 false reject (evidence 033 of run 20261218-123011-1635414). |
| R-e | Mixed multi-target, multi-line raw output | cap r-allzero with `running 12 tests\ntest result: ok. 12 passed; 0 failed; 0 ignored\nrunning 0 tests\ntest result: ok. 0 passed; 0 failed; 0 ignored` | 0 | capped (081) |

### Findings

- **R1 (consider, maybe P2): a keyless P1 in a session scoped by feature does not block.** Steps: rev-r2 `included:[{type:feature,id:vr5r}]`, keyless open P1 K2, then cap r-p1feat (feature vr5r). The cap exited 0 (076 to 078). `session_scopes_cell` matches only `type: cell` entries. The review store's own coverage rule (`reviews.rs` `session_covers_candidate`) counts a feature entry as covering every cell of that feature, and a feature scope is the shape `reviews create` keeps for an active feature. This is a product change, so it goes to vr-5's owner; this cell does not fix it.
- **R2 (note): the cell-scope route can only fire on a reopened cell.** `reviews create` moves a claimed cell from `included` to `excluded` with reason `in progress` (rev-r1, evidence 069). A cap needs a claimed cell, so a cell-scoped session only links a keyless P1 when the review was created while the cell was capped, before a reopen. Case R-a drives exactly that path.
- **R3 (outside D7): a failing proof caps.** Cap r-fail with `cargo test -p demo — green:unit — test result: FAILED. 0 passed; 2 failed` exited 0 (082). D7 covers only self-reported, 0-test and open-P1 proofs, so this is not a vr-5 defect; it is noted for the leader.

### Verify

Command: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::`, run in this worktree on the clean HEAD 1a0129d9b. Exit 0: `test result: ok. 564 passed; 0 failed; 10 ignored; 0 measured; 6093 filtered out`. The four rework tests passed: `code_cap_refuses_a_keyless_p1_in_a_session_scoping_the_cell`, `code_cap_ignores_a_keyless_p1_in_a_session_scoping_another_cell`, `code_cap_accepts_multi_target_output_where_only_doc_tests_ran_zero` and `code_cap_sums_inline_test_results_anywhere_in_the_proof_text`.

### Tests added

None. The rework's own four tests cover R-a, R-b, R-d and R-e, and R-c is the existing zero-test refusal. A test for R1 would pin behaviour vr-5 does not yet have, so R1 is a finding, not a test. This round also allows no reservation command.

## Rework round 3

Commit under test: 78ec82165, the newest commit with trailer `cell: vr-5`. It makes three changes. `finish_support.rs` now refuses a code cap whose proof holds `test result: FAILED` or a failed count above 0. `session_scopes_cell` now calls the review store's `session_covers_candidate`, so a feature entry covers that feature's cells, unless the session's `excluded` names the cell. `reviews.rs` makes that function `pub(crate)`.

Verdict: **green.** R1 and R3 from the rework round are both closed on the real binary.

### Sandbox

- Binary: `bash .bee/verify/verify-app/control-bee build`, a release build of HEAD 78ec82165 (clean tree). `doctor` reported healthy.
- Run `20261218-183753-1664922`. Evidence: `~/.local/state/bee-verify/evidence/20261218-183753-1664922/`, snapshot `state-round3-final`. The sandbox was removed by `cleanup`; the evidence is kept.
- Setup used real verbs only: `state start-feature vr5f`, `put` CONTEXT.md and plan.md, `gate --preview`, `gate --merge --approved true`, `state route --set` and `config set --key cells.cap_proof_mode --value enforce` (010, exit 0). It then ran `cells add`, `cells claim` and `state worker add` for three `role: code` probe cells. The probe commit is `2c34c27`.
- Reviews were made with `reviews create` and `reviews record --kind finding`. No finding has a `cell` key.

### Cases

| # | Case | Command and input | Exit | Result |
|---|---|---|---|---|
| R3-a | Failing proof, 0 passed and 2 failed | `cells cap --id r-fail` (verify `cargo test -p demo`) with `cargo test -p demo — green:unit — test result: FAILED. 0 passed; 2 failed` | 1 | `capCell: cell "r-fail" refused — the proof records a failing libtest result ("test result: FAILED" or a failed count above 0), so the tests did not pass. FIX: …` (030, again with a registered worker at 037). Round 2 capped this proof with exit 0 (082). |
| R3-b | Failing proof, 5 passed and 1 failed | same cap with `… — test result: FAILED. 5 passed; 1 failed` | 1 | same refusal (031) |
| R3-c | Multi-line output: one target ok, one target FAILED | same cap with `running 3 tests\ntest result: ok. 3 passed; 0 failed; 0 ignored\nrunning 2 tests\ntest result: FAILED. 1 passed; 1 failed; 0 ignored` | 1 | same refusal (032) |
| R3-d | Good proof | same cap with `… — test result: ok. 12 passed; 0 failed; 0 ignored` | 0 | capped (038). `cells show` reads `status: capped` with that line in `trace.report.tests` (039). |
| R1-a | Keyless open P1 in a feature-scoped session | `reviews create` rev-f1 `included:[{type:feature,id:vr5f}]`, `excluded:[]` (040). `reviews record` K1 `{severity P1, status open}` with no cell key (041). Then `cells cap --id r-p1feat` with `test -f src/r-p1feat.txt — green:unit — file exists` | 1 | `capCell: cell "r-p1feat" refused — 1 open P1 review finding(s) (rev-f1:K1). P1 always blocks. FIX: …` (043). Round 2 capped this case with exit 0 (076 to 078). |
| R1-b | Feature-scoped session that excludes the cell | rev-f2 `included:[{type:feature,id:vr5f}]`, `excluded:[{type:cell,id:r-p1other}]`, keyless open P1 K2 (045, 046). Then cap r-p1other and r-p1feat | 1 / 1 | The r-p1other refusal lists only `rev-f1:K1` (047). The r-p1feat refusal lists `rev-f1:K1, rev-f2:K2` (048). So the exclusion keeps rev-f2 off r-p1other, and the same session still blocks the other cell of the feature. |

### Notes

- In R1-b the r-p1other cap still refused, because of rev-f1. Recording K1 again with `status: resolved` (044) appended a second K1 entry and left the open one in place, so K1 stayed open. That is how `reviews record` behaves, and vr-5 does not touch it. It is recorded here only to explain 047.
- R2 from the rework round still stands. `reviews create` with a feature scope left `excluded` empty while the feature's cells were claimed (040), so the feature route covers claimed cells directly.

### Verify

Command: `PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee cells::`, run in this worktree on the clean HEAD 78ec82165. Exit 0: `test result: ok. 566 passed; 0 failed; 10 ignored; 0 measured; 6093 filtered out`. The two new rework tests passed: `code_cap_refuses_a_keyless_p1_in_a_feature_scoped_session_unless_the_cell_is_excluded` and `code_cap_refuses_a_failing_libtest_result_and_accepts_an_ok_one`.

### Tests added

None. The two rework tests cover R1-a, R1-b, R3-a, R3-b and R3-d. Only the live drive covers R3-c, the multi-line output where one target passes and one fails. It needs a test in `cells/tests.rs`, and this round has no reservation command to add one, so a follow-up test cell can pick it up.
