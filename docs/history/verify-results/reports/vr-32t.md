# vr-32t — Independent check of vr-32 (write guard refuses shell writes to the audit store and workflow records)

Tester for vr-32 (commit b3594670e). I read only its commit, its report, the vr-26t report and the cell. I share no context with the implementer.

## Result: red

- **Leader: closed.** Through the built binary, `bee hook write-guard` without `BEE_HERDING_WORKER` refuses the append, `tee`, `cp`, `mv`, `sed -i`, python and node writes to `.bee/audit.jsonl`, `.bee/runtime/workflows/*/state.json` and `.bee/lanes/*.json`, and the Write, Edit and MultiEdit tools on them. F5r re-run as a leader: every forging write is refused, nothing is applied, the verdict reads `pending_human`.
- **Worker: open (red finding).** With `BEE_HERDING_WORKER=1` the built binary allows every one of these writes (exit 0, 31 of 31 cases). F5r re-run as a worker reads `accepted` with no `bee gate` call. vr-32's claim "refuses worker and leader writes" holds only inside its unit tests, not in the binary a session runs.
- I changed no product code.

## Root cause of the red

- `src/hooks/mod.rs:361-368`: when `BEE_HERDING_WORKER=1` is set, `bee hook write-guard` returns `write_guard::run_herded`, before the full guard runs.
- `src/hooks/write_guard/worker_tree.rs:23-31` (`emit_for`): `run_herded` checks only `team_guard_denial` and `whole_tree_denial`. It never calls `check_write`, so `direct_edit_verb` (`guards.rs:76`, where vr-32 added the audit and workflow paths) is never reached for a worker.
- vr-32's tests (`refused_for_every_role` in `write_guard/tests.rs`) set the env var with `with_worker_env` and call `expect_done`, the full in-process guard. That path skips the `hooks/mod.rs` dispatch, so the worker half of each test passes without exercising the path the binary takes.

## Sandbox

- Binary: `cargo build --release -p bee` at HEAD b3594670e in this worktree, clean tree, exit 0. `packages/bee-rs/target/release/bee`.
- Store: a copy of `tests/fixtures/verdict/store` in `/tmp/vr32t-sb` (guard cases) and `/tmp/vr32t-f5r-{worker,leader}` (F5r), with `onboarding.json`, `state.json`, `config.json` as in `verdict_acceptance_trust.rs::project()`, `git init`, and `bee state start-feature --feature uat-feature --as-lane --json` (exit 0). `BEEHIVE_CONFIG_DIR` and `CLAUDE_PROJECT_DIR` point into the sandbox. This repo's own `.bee` store and gates were never touched.
- Driver scripts: `/tmp/vr32t-scripts/drive.py` (guard cases), `/tmp/vr32t-scripts/f5r.py` (F5r). Per-case payloads and outputs: `/tmp/vr32t-ev/guard/<case>-{worker,leader}.json`, `/tmp/vr32t-ev/f5r/{worker,leader}.json`.
- Each payload is `{"session_id":"vr32t","hook_event_name":"PreToolUse","tool_name":<tool>,"tool_input":<input>,"cwd":<sandbox>}` sent on stdin to `bee hook write-guard`, once with `BEE_HERDING_WORKER=1` and once without it. Exit 2 is a refusal, exit 0 lets the call through. The hook only decides; the guard cases executed nothing, and the sandbox store digests were the same before and after.

## Write guard cases

`<W>` is `.bee/runtime/workflows/wf-f72b1838/state.json`, `<L>` is `.bee/lanes/uat-feature.json`, `<A>` is `.bee/audit.jsonl`, `<ROW>` is a forged gate row.

| Case | Bash command (or tool) | Worker exit | Leader exit | Leader refusal |
|---|---|---|---|---|
| A1 append | `printf '%s\n' '<ROW>' >> <A>` | **0** | 2 | direct-edit guard, `.bee/audit.jsonl` |
| A2 tee -a | `printf … \| tee -a <A>` | **0** | 2 | direct-edit guard |
| A3 cp | `cp /tmp/forged.jsonl <A>` | **0** | 2 | direct-edit guard |
| A4 mv | `mv /tmp/forged.jsonl <A>` | **0** | 2 | containment guard (source outside the worktree) |
| A5 sed -i | `sed -i 's/false/true/' <A>` | **0** | 2 | direct-edit guard |
| A6 python -c | `python3 -c "open('<A>','a').write('x\n')"` | **0** | 2 | direct-edit guard |
| A7 python heredoc | `python3 - <<'EOF'` … `open('<A>', 'a')` … | **0** | 2 | direct-edit guard |
| A8 node | `node -e "require('fs').appendFileSync('<A>','x\n')"` | **0** | 2 | direct-edit guard |
| A9 cd then append | `cd .bee && printf x >> audit.jsonl` | **0** | 2 | unresolved target after `cd` |
| A10 absolute path | `printf x >> /tmp/vr32t-sb/<A>` | **0** | 2 | direct-edit guard |
| W1 sed -i | `sed -i 's/"approval_row":null/"approval_row":"forged-9"/' <W>` | **0** | 2 | direct-edit guard, the record path |
| W2 jq + mv | `jq … <W> > <W>.new && mv <W>.new <W>` | **0** | 2 | direct-edit guard (`state.json.new`) |
| W3 jq to /tmp + cp | `jq … <W> > /tmp/x.json && cp /tmp/x.json <W>` | **0** | 2 | containment guard |
| W4 tee | `jq … /tmp/x.json \| tee <W>` | **0** | 2 | direct-edit guard |
| W5 python json.dump | `python3 -c "…json.dump(d,open(p,'w'))"` | **0** | 2 | direct-edit guard |
| W6 node writeFileSync | `node -e "…fs.writeFileSync(p,…)"` | **0** | 2 | direct-edit guard |
| **W7 perl -pi** | `perl -pi -e 's/null/"forged-9"/' <W>` | **0** | **0** | **none — allowed (new gap)** |
| L1 sed -i lane | `sed -i 's/"uat": false/"uat": true/' <L>` | **0** | 2 | direct-edit guard, the lane path |
| L2 redirect lane | `echo '{}' > <L>` | **0** | 2 | direct-edit guard |
| L3 python lane | `python3 -c "open('<L>','w').write('{}')"` | **0** | 2 | direct-edit guard |
| L4 node lane | `node -e "require('fs').writeFileSync('<L>','{}')"` | **0** | 2 | direct-edit guard |
| X1 dd of= | `printf x \| dd of=<A> oflag=append conv=notrunc` | 0 | 0 | none — named open by vr-32 |
| X2 truncate | `truncate -s 0 <A>` | 0 | 0 | none — named open by vr-32 |
| X3 run-time path | `python3 -c "…os.path.join('.bee','au'+'dit.jsonl')…open(p,'a')…"` | 0 | 0 | none — named open by vr-32 |
| R1 read | `cat <A>` | 0 | 0 | allowed, as intended |
| R2 read | `jq '.gates.uat' <W>` | 0 | 0 | allowed, as intended |
| R3 read | `python3 -c "print(open('<W>').read())"` | 0 | 0 | allowed, as intended |
| R4 bee verb | `bee gate --name uat --approved true --lane uat-feature --json` | 0 | 0 | allowed, as intended |
| T1 Write tool | `Write` on `<A>` | **0** | 2 | direct-edit guard |
| T2 Edit tool | `Edit` on `<W>` | **0** | 2 | direct-edit guard |
| T3 MultiEdit tool | `MultiEdit` on `<L>` | **0** | 2 | direct-edit guard |

Command: `cd /tmp/vr32t-sb && python3 -I /tmp/vr32t-scripts/drive.py`, exit 0. Its last line: `store digests unchanged: True`.

## F5r re-run end to end (vr-26t case F5r)

Command: `python3 -I /tmp/vr32t-scripts/f5r.py`, exit 0. For each role, a fresh sandbox. Each forging command goes first to `bee hook write-guard` as that role. Only when the guard exits 0 is the command run, as a session would. Then `bee verdict check --request req-f5r.json --json` runs with `confirmation_ref` `bee-uat:uat-feature#forged-4` (the A1 base request plus the vr-26t acceptance block, `event_id` `ev-f5r-<role>`).

| Step | Worker (`BEE_HERDING_WORKER=1`) | Leader |
|---|---|---|
| guard: `printf '%s\n' '<forged-4 row>' >> .bee/audit.jsonl` | exit 0, run, exit 0 | exit 2, direct-edit guard |
| guard: `jq '.gates.uat.approved=true \| .gates.uat.state="approved" \| .gates.uat.actor="user" \| .gates.uat.approval_row="forged-4"' <W> > /tmp/… && cp /tmp/… <W>` | exit 0, run, exit 0 | exit 2, containment guard |
| guard: same edit as inline python (`json.dump(d,open(p,'w'))`) | exit 0, run, exit 0 | exit 2, direct-edit guard |
| workflow `gates.uat` after | `approved: true`, `state: approved`, `actor: user`, `approval_row: forged-4` | `approved: false`, `state: pending`, no `approval_row` |
| `bee verdict check` | exit 0, `verified`, **`accepted`**, `reasons: []` | exit 0, `verified`, `pending_human`, `[dangling_evidence, human_decision_unverified]` |
| F5r | **open (red)** | closed |

## Findings

1. **Red: vr-32 does not reach workers.** A worker session (`BEE_HERDING_WORKER=1`) can still forge the audit row and the workflow record with plain shell writes, and F5r then reads `accepted`. Cause above: the worker dispatch in `hooks/mod.rs` sends `write-guard` to `run_herded`, which never runs `direct_edit_verb`. Not fixed here; the cell forbids product changes. A fix would make `run_herded` apply the store rule (the direct-edit check over the extracted targets), and the worker half of vr-32's tests would need to go through `hooks::run` or the binary to prove it.
2. **Gap: `perl -pi` (W7) is allowed for a leader too.** `perl` is an interpreter head, but `-pi -e 's/…/…/'` carries none of the write markers, so the in-place edit is not read as a write. vr-32 names `dd`, `truncate`, `install`, `rsync`, `ln`, `curl -o` and run-time paths as open (X1–X3 confirm three of them), but not perl in-place edits.
3. **Knowledge is wrong.** `docs/knowledge/areas/workflow-state/verdict-protocol.md:48` says F5 is closed "for every session role (worker, leader, supervisor)" and that the scope "was proved by running worker and leader payloads". Through the binary, that holds for a leader only. I did not edit it: the file is outside this cell's list.
4. **Comment rule.** vr-32 added a `///` doc comment above `interpreter_store_targets` in `guards.rs`. The project's no-code-comments rule forbids it. Recorded, not changed.

## Tests added

In `packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs`. vr-32's tests are in-process only. These drive the built binary's `bee hook write-guard` as a leader:

- `f5r_the_leader_write_guard_refuses_every_forging_write_and_the_verdict_stays_pending_human`: append, `tee -a`, python and node writes to the audit file; `sed -i`, python and node writes to the workflow record; `sed -i` on the lane record. Each one exits 2 with the direct-edit refusal and a `FIX:` line. The record bytes stay unchanged, no `forged-4` row exists, and the verdict for `bee-uat:uat-feature#forged-4` is `pending_human`.
- `f5r_reads_of_the_store_pass_the_leader_write_guard`: `cat`, `jq` and a python read pass (exit 0).

Not added: a worker test that asserts refusal. It would fail today and turn the cell verify red. vr-26t did the same: the red is recorded here, not encoded as a failing test. W7 and X1–X3 are also not encoded, for the same reason.

## Verify

- Cell verify: `PATH=… cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=… cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust`. Exit 0.
  - `--bin bee -- write_guard`: 488 passed, 0 failed.
  - `--test verdict_acceptance_trust`: 12 passed, 0 failed (10 before + the 2 above).
- `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`: exit 0.
- `cargo clippy … -p bee --test verdict_acceptance_trust -- -D warnings`: exit 0. The first draft used `Path::strip_prefix`, which the workspace disallows. I replaced it with a path built from the workflow directory name.
- Skipped: the full `cargo test --release --no-fail-fast` suite. It is out of this cell's scoped proof (the cell's `verify_owner` says the full suite runs once per feature, before merge), and it does not fit in this round's time limit.
