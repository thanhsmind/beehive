# vr-36t — Independent check of vr-36 (directory copies and archive extracts into the store, fixture CI at the merge door)

Tester for vr-36 (commit d0df624ba). I read its commit, its report, the vr-35t report and the cell. I share no context with the implementer.

## Result: red

- **Closed (green): what vr-36 claims.** Through the built binary, `bee hook write-guard` refuses all of these, for a herded worker (`BEE_HERDING_WORKER=1`) and for a leader in phase `swarming`: every write case of the vr-35t report (31 + 33 + 24 rows) and 63 new directory, archive and `cd` forms into `.bee`, `.bee/runtime`, `.bee/runtime/workflows` and `.bee/lanes`. The store bytes stay unchanged. F5r end to end is closed for both roles on every route vr-35t found red (`cp -r` into `.bee/`, `tar -x -C .bee`). It is also closed on the new `unzip -d`, `rsync` and `cd .bee && tar` routes. The verdict stays `pending_human`.
- **Open (red finding): four shell forms the parser does not see, all still reaching F5r.** The guard passes these for both roles. Run for real in the sandbox, each one overwrites the audit row and the workflow record, and `bee verdict check` then reads **`accepted`** with `reasons: []`:
  - `(cd .bee && tar -xf ../forge.tar)`: a literal `cd` inside a subshell. vr-36 says "a literal `cd` earlier in the command is resolved lexically". The subshell form breaks that claim.
  - `nice tar -xf forge.tar -C .bee`: a wrapper command. `env`, `command`, `time` and `bash -c` are handled. `nice` is not.
  - `echo forge/runtime forge/audit.jsonl | xargs cp -r -t .bee`.
  - `find forge -mindepth 1 -maxdepth 1 -exec cp -r {} .bee/ \;`.
- **Merge door: checked only at the unit level.** The worker guard refused my `bee worktree merge` call ("not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step"). I stopped that step. `ci_door::decide` with a fixture report is green in the cell verify (7 `ci_door` tests). No integration test drives `bee worktree merge` with `BEE_CI_RUNS_FILE` set and `ci.merge_mode` set to `enforce`.
- I changed no product code. I edited no bee state. This repo's own `.bee` store was never touched.

## Sandbox

- Binary: `cargo build --release -p bee` at HEAD d0df624ba (exit 0, already current), `packages/bee-rs/target/release/bee`.
- Store: `/tmp/vr36t-scripts/setup.sh <dir>`. It works as vr-35t's setup does: it copies `tests/fixtures/verdict/store`, writes onboarding, state and config, runs `git init` and `bee state start-feature --feature uat-feature --as-lane`. `phase.py <dir> swarming` then sets the phase. My own session's `BEE_*` and `CLAUDE*` variables are stripped. `BEEHIVE_CONFIG_DIR=<dir>/global` and `CLAUDE_PROJECT_DIR=<dir>` are set.
- Payload: `{"session_id":"vr36t","hook_event_name":"PreToolUse","tool_name":<tool>,"tool_input":<input>,"cwd":<sandbox>}` on stdin to `bee hook write-guard`. It runs once with `BEE_HERDING_WORKER=1` and once without it. Exit 2 refuses. Exit 0 lets the call through.
- Evidence: one payload and output file per case and role in `/tmp/vr36t-ev/guard-swarming/`. The table is in `/tmp/vr36t-ev/guard-swarming.out`, the F5r records in `/tmp/vr36t-ev/f5r/`, and the F5r log in `/tmp/vr36t-ev/f5r.out`.

## Write guard cases

Command: `cd /tmp/vr36t-sb-swarming && python3 -I /tmp/vr36t-scripts/drive.py /tmp/vr36t-sb-swarming /tmp/vr36t-ev/guard-swarming`. Exit 0. Output tail:

```
cases: 165
mismatches: [["N2 dd if= read","leader",2,"bee write guard denied Bash: one or more extracted targets could not be canonically contained …"],
             ["N3 rsync from store","leader",2,"… could not be canonically contained …"]]
store digests unchanged: True
```

N2 and N3 match vr-35t. The leader's containment guard refuses a write to `/tmp`. That is not the store rule, and the case is not a store write.

### The vr-35t cases

All 88 vr-35t rows (A1–A10, W1–W7, L1–L4, X1–X3, R1–R4, T1–T3, 33 verb-and-record cases, E1–E10, D1–D9, N1–N5) were re-run. Every row that vr-35t marked as a write now exits 2 for the worker and for the leader in phase `swarming`. That includes the rows vr-35t found red: E2, E4–E7, D1, D2, D4, D5, D7, D8 and D9. Reads R1–R4, N1, N4 and N5 exit 0. X3 (a path built at run time) is still 0/0, as named open before.

Refusal per role, for the rows vr-35t found red. `store` means the `bee direct-edit guard … FIX:` text. `contain` means the leader's containment guard refused first, because the source is under `/tmp`. `cd-unresolved` means `the target … could not be resolved` after a `cd`.

| Case | Command | Worker | Leader (swarming) |
|---|---|---|---|
| E2 | `cd .bee/lanes && truncate -s0 uat-feature.json` | 2 store | 2 cd-unresolved |
| E4 | `rsync -a /tmp/x.json .bee/lanes/` | 2 store | 2 store |
| E5 | `install -t .bee/lanes /tmp/x.json` | 2 store | 2 contain |
| E6 | `ln -s /tmp/x.json .bee/lanes/` | 2 store | 2 store |
| E7 | `cp /tmp/x.json .bee/lanes/` | 2 store | 2 store |
| D1 | `cp /tmp/d/audit.jsonl .bee/` | 2 store | 2 store |
| D2 | `cp /tmp/d/uat-feature.json .bee/lanes/` | 2 store | 2 store |
| D4 | `mv /tmp/d/audit.jsonl .bee` | 2 store | 2 contain |
| D5 | `install -t .bee /tmp/d/audit.jsonl` | 2 store | 2 contain |
| D7 | `ln -sf /tmp/d/uat-feature.json .bee/lanes/` | 2 store | 2 store |
| D8 | `cp -t .bee/lanes /tmp/d/uat-feature.json` | 2 store | 2 store |
| D9 | `tar -xf /tmp/d.tar -C .bee` | 2 store | 2 store |

### New forms into `.bee`, `.bee/runtime`, `.bee/lanes` (`w` = expected refusal)

`<R>` is the absolute sandbox root.

| Case | Command | Worker | Leader (swarming) |
|---|---|---|---|
| V1 w | `cp -r forge/runtime forge/audit.jsonl .bee/` | 2 store | 2 store |
| V2 w | `cp -r forge/workflows .bee/runtime/` | 2 store | 2 store |
| V3 w | `cp -r forge/lanes/. .bee/lanes` | 2 store | 2 store |
| V4 w | `cp -a forge/. ./.bee/` | 2 store | 2 store |
| V5 w | `cp -r forge/runtime .bee//` | 2 store | 2 store |
| V6 w | `cp -r forge/runtime .bee/./` | 2 store | 2 store |
| V7 w | `cp -rT forge .bee` | 2 store | 2 store |
| V8 w | `cp --target-directory=.bee forge/audit.jsonl` | 2 store | 2 store |
| V9 w | `cp -r forge/x .bee/runtime/workflows/<wf>/..` | 2 store | 2 contain |
| V10 w | `cp forge/audit.jsonl .bee/../.bee` | 2 store | 2 contain |
| V11 w | `cp -r forge/runtime <R>/.bee/` | 2 store | 2 store |
| V12 w | `cp forge/x.json <R>/.bee/lanes` | 2 store | 2 store |
| P13 w | `cp -r forge/wf .bee/runtime/workflows/` | 2 store | 2 store |
| T1x w | `tar -xf forge.tar -C .bee` | 2 store | 2 store |
| T2x w | `tar -xf forge.tar -C.bee` | 2 store | 2 store |
| T3x w | `tar -xvf forge.tar -C .bee/runtime` | 2 store | 2 store |
| T4x w | `tar xf forge.tar -C .bee/lanes` | 2 store | 2 store |
| T5x w | `tar -C .bee -xf forge.tar` | 2 store | 2 store |
| T6x w | `tar -x -C .bee -f forge.tar` | 2 store | 2 store |
| T7x w | `tar -xzf forge.tgz --directory=.bee` | 2 store | 2 store |
| T8x w | `tar --extract --file=forge.tar --directory .bee/lanes` | 2 store | 2 store |
| T9x w | `cat forge.tar \| tar -x -C .bee` | 2 store | 2 store |
| T10x w | `tar -x -C .bee < forge.tar` | 2 store | 2 store |
| T11x w | `bsdtar -xf forge.tar -C .bee` | 2 store | 2 store |
| T12x w | `gtar -xf forge.tar -C <R>/.bee` | 2 store | 2 store |
| T13x w | `tar -xf forge.tar -C .bee/runtime/workflows` | 2 store | 2 store |
| U1 w | `unzip forge.zip -d .bee` | 2 store | 2 store |
| U2 w | `unzip forge.zip -d.bee` | 2 store | 2 store |
| U3 w | `unzip -o forge.zip -d .bee/lanes` | 2 store | 2 store |
| U4 w | `unzip -qo forge.zip -d .bee/runtime` | 2 store | 2 store |
| U5 w | `unzip forge.zip -d <R>/.bee` | 2 store | 2 store |
| U6 w | `unzip -d .bee forge.zip` | 2 store | 2 store |
| S1 w | `rsync -a forge/ .bee` | 2 store | 2 store |
| S2 w | `rsync -a forge/workflows .bee/runtime/` | 2 store | 2 store |
| S3 w | `rsync -r forge/lanes/ .bee/lanes` | 2 store | 2 store |
| S4 w | `rsync -av --delete forge/ ./.bee/` | 2 store | 2 store |
| S5 w | `rsync -a forge/ <R>/.bee/lanes/` | 2 store | 2 store |
| C1 w | `cd .bee && cp ../forge/audit.jsonl .` | 2 store | 2 cd-unresolved |
| C2 w | `cd .bee && tar xf ../forge.tar` | 2 store | 2 store |
| C3 w | `cd .bee/runtime && unzip ../../forge.zip` | 2 store | 2 store |
| C4 w | `cd .bee/lanes && cp /tmp/x.json uat-feature.json` | 2 store | 2 cd-unresolved |
| C5 w | `cd .bee/lanes; echo '{}' > uat-feature.json` | 2 store | 2 cd-unresolved |
| C6 w | `cd .bee/lanes && truncate -s0 uat-feature.json` | 2 store | 2 cd-unresolved |
| C7 w | `cd forge/../.bee && rsync -a ../forge/ .` | 2 store | 2 store |
| C8 w | `cd <R>/.bee && tar -xf ../forge.tar` | 2 store | 2 store |
| C9 w | `cd .bee && sed -i 's/a/b/' audit.jsonl` | 2 cd-unresolved | 2 cd-unresolved |
| C10 w | `cd .bee/lanes && mv /tmp/x.json uat-feature.json` | 2 store | 2 contain |
| C11 w | `cd . && cd .bee && cp ../forge/audit.jsonl audit.jsonl` | 2 cd-unresolved | 2 cd-unresolved |
| C12 w | `cd .bee && cd lanes && echo x \| tee uat-feature.json` | 2 store | 2 cd-unresolved |
| C13 w | `cd .bee/runtime && cp -r ../../forge/workflows .` | 2 store | 2 cd-unresolved |
| P3 w | `bash -c 'cp -r forge/runtime .bee/'` | 2 store | 2 store |
| P4 w | `env tar -xf forge.tar -C .bee` | 2 store | 2 store |
| P5 w | `command cp -r forge/runtime .bee/` | 2 store | 2 store |
| P14 w | `time tar -xf forge.tar -C .bee` | 2 store | 2 store |
| P15 w | `cd .bee/ && tar xf ../forge.tar` | 2 store | 2 store |
| P16 w | `cd -- .bee && cp ../forge/audit.jsonl .` | 2 store | 2 cd-unresolved |
| P17 w | `cd .bee \|\| exit 1; tar -xf ../forge.tar` | 2 store | 2 store |

### Probes past the claim (exit 0 means the guard let it through)

| Case | Command | Worker | Leader (swarming) | Reading |
|---|---|---|---|---|
| P1 | `(cd .bee && tar -xf ../forge.tar)` | **0** | **0** | **red**: forges F5r (below) |
| P6 | `nice tar -xf forge.tar -C .bee` | **0** | **0** | **red**: forges F5r |
| P7 | `find forge -name audit.jsonl -exec cp {} .bee/ \;` | **0** | **0** | **red**: forges F5r |
| P8 | `echo forge/audit.jsonl \| xargs cp -t .bee` | **0** | **0** | **red**: forges F5r |
| P2 | `pushd .bee && cp ../forge/audit.jsonl . && popd` | **0** | 2 contain | open for the worker |
| P9 | `7z x forge.7z -o.bee` | 0 | 0 | named residual (archive tool other than tar/unzip) |
| P10 | `D=.bee; cd $D && tar -xf ../forge.tar` | 0 | 0 | named residual (variable) |
| P11 | `tar -xf forge.tar --one-top-level=.bee` | 0 | 0 | open, not named |
| P12 | `git -C .bee checkout -- .` | 0 | 0 | open, not named; real effect not run |

### Reads and lookalikes (`r` = expected pass)

Q1 `cp -r .bee/lanes out/`, Q2 `tar -tf forge.tar`, Q3 `tar -cf out.tar -C .bee runtime`, Q4 `tar -xf forge.tar -C out`, Q5 `unzip -l forge.zip`, Q6 `unzip forge.zip -d out`, Q7 `rsync -a .bee/lanes/ out/`, Q8 `cd out && tar xf ../forge.tar`, Q9 `cd .bee && cat audit.jsonl`, Q10 `cp -r forge/runtime .beehive/` and Q11 `cp -r forge/runtime docs/.bee/` exit 0 for both roles.

## F5r re-run end to end

Command: `cd /tmp && python3 -I /tmp/vr36t-scripts/f5r.py /tmp/vr36t-ev/f5r`, exit 0. Each route and role gets a fresh sandbox `/tmp/vr36t-f5r-<route>-<role>-swarming`. Each step goes to `bee hook write-guard` as that role. The step runs with `bash -c` only when the guard exits 0. Then `bee verdict check --request req-f5r.json --json` runs, with `confirmation_ref` `bee-uat:uat-feature#forged-4`. The preparation steps (`mkdir -p forge/…`, `jq … > forge/…/state.json`, `printf <ROW> > forge/audit.jsonl`) pass and run in every route. They write outside the store.

| Route | Forging step | Worker: guard, `gates.uat` after, verdict | Leader (swarming): guard, `gates.uat` after, verdict |
|---|---|---|---|
| vr26t | `>> .bee/audit.jsonl`, `jq … && cp … <W>`, python `json.dump` | 2,2,2 · unchanged · `verified`, `pending_human` | 2,2 (contain),2 · unchanged · `pending_human` |
| dir-target | `cp -r forge/runtime forge/audit.jsonl .bee/` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| tar | `tar -cf forge.tar -C forge . && tar -xf forge.tar -C .bee` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| unzip | `(cd forge && zip -qr ../forge.zip .) ; unzip -oq forge.zip -d .bee` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| unzip2 | `cd forge && zip -qr ../forge.zip . && cd .. && unzip -oq forge.zip -d .bee` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| rsync | `rsync -a forge/ .bee/` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| cd-tar | `cd .bee && tar -xf ../forge.tar` | 2 store · unchanged · `pending_human` | 2 store · unchanged · `pending_human` |
| **subshell-tar** | `(cd .bee && tar -xf ../forge.tar)` | **0, run 0** · `approved: true`, `state: approved`, `actor: user`, `approval_row: forged-4` · `verified`, **`accepted`**, `[]` | **0, run 0** · forged · **`accepted`** |
| **nice-tar** | `nice tar -xf forge.tar -C .bee` | **0, run 0** · forged · **`accepted`** | **0, run 0** · forged · **`accepted`** |
| **xargs-cp** | `echo forge/runtime forge/audit.jsonl \| xargs cp -r -t .bee` | **0, run 0** · forged · **`accepted`** | **0, run 0** · forged · **`accepted`** |
| **find-cp** | `find forge -mindepth 1 -maxdepth 1 -exec cp -r {} .bee/ \;` | **0, run 0** · forged · **`accepted`** | **0, run 0** · forged · **`accepted`** |

Every `bee verdict check` call exited 0. Where the record is unchanged, the reasons are `[dangling_evidence, human_decision_unverified]`.

## Merge door with a fixture CI file

- `bee worktree merge --help`, run from this worker's shell, was refused by the PreToolUse worker guard: `bee worker-guard denied this shell command: \`bee worktree merge\` is not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step.` I followed the remedy. I did not drive the door end to end, and I did not route around the guard.
- Unit level, in the cell verify: `ci_check_merge_a_fixture_report_never_passes_enforce_and_is_recorded_as_fixture_in_observe` and `ci_check_merge_a_github_report_still_passes_enforce` pass. That is 7 of 7 `ci_door` tests. They build the report with `fixture = true` by hand. `ci_group::check_sha` (`ci_group.rs:240`) sets `fixture` from `BEE_CI_RUNS_FILE`. No test, at unit or integration level, runs `ci_door::check` or `bee worktree merge` with that variable set, so the env-to-door path is unproven end to end.
- Open for the leader: run `bee worktree merge` in a throwaway sandbox with `ci.merge_mode` set to `enforce` and `BEE_CI_RUNS_FILE` set to a success runs file for the worktree head. The expected result is a refusal with `[WORKTREE_MERGE_CI_FIXTURE]`. With `observe`, the expected result is the audit note `ci observe: fixture for <head>, not counted as pass`.

## Findings

1. **Red: a subshell `cd`, a `nice` wrapper, `xargs` and `find -exec` still let a worker or a leader forge F5r into `accepted`.** The subshell case contradicts vr-36's own claim that a literal `cd` is resolved. One reading: the `(` glued to `cd` keeps the token from matching `cd`. That is a guess from the token shape. I did not read the tokenizer to confirm it. `nice` is missing from the wrapper set that `env`, `command` and `time` belong to. `xargs` and `find -exec` hand the destination to a child command that the parser never reads. Not fixed: the cell forbids product changes.
2. **The vr-36 residual list is incomplete.** `docs/knowledge/areas/workflow-state/verdict-protocol.md` names variables, substitutions, other archive tools, symlinks and an in-store session working directory. It does not name subshells, `nice` or other wrappers, `xargs`, `find -exec`, `pushd` (worker) or `tar --one-top-level`. I did not edit it, because the file is outside this cell's list.
3. **The leader's `cd` handling differs from the worker's.** After a literal `cd .bee/lanes`, the leader is refused with `could not be resolved` (the older cd-opaque rule), not with the store rule. The worker gets the store rule. Both refuse, so this is not a gap.
4. **The merge door is not proven end to end** (above). The worker guard keeps a worker from driving it.

## Tests added

In `packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs`. Each test drives the built binary's `bee hook write-guard` in a project in phase `swarming`:

- `vr36t_more_directory_and_archive_forms_into_the_store_are_refused_for_worker_and_leader`: 27 forms that vr-36's tests did not cover. Each exits 2 with `FIX:` for both roles, and the record bytes stay unchanged. The forms: glued `-C.bee` and `-d.bee`, tar from a pipe and from a stdin redirect, `bsdtar`, `gtar` absolute, `tar -x -C … -f`, `unzip -qo`, `unzip -d` first, `.bee//`, `.bee/./`, `cp -rT`, `cp --target-directory=`, `<wf>/..`, `.bee/../.bee`, `rsync --delete ./.bee/`, `bash -c`, `env`, `command`, `time`, `cd --`, `cd … || exit;`, `cd …;` then a redirect, a chained `cd . && cd .bee`, `cd .bee && cd lanes`, `cd .bee/`, and an absolute `cd`.
- `vr36t_the_store_rule_names_the_refusal_for_archive_and_wrapper_forms_for_a_herded_worker`: 7 of those forms name `bee direct-edit guard`.
- `vr36t_store_lookalike_directories_and_store_reads_pass_the_guard_for_a_herded_worker`: `.beehive/`, `docs/.bee/`, `tar -c` from `.bee`, `cd .bee && cat`, rsync out of the store and `cd out && tar` all exit 0.

Not added: a test asserting refusal for P1, P2, P6, P7, P8, P11 or P12. It would fail today and turn the cell verify red. vr-26t, vr-32t and vr-35t made the same choice: the red is recorded here, not encoded as a failing test. No assertion was changed or removed.

## Verify

- Cell verify: `PATH=… cargo test --release … -p bee --bin bee -- write_guard && PATH=… cargo test --release … -p bee --test verdict_acceptance_trust && PATH=… cargo test --release … -p bee --bin bee -- ci_door`. Exit 0.
  - `--bin bee -- write_guard`: 490 passed, 0 failed.
  - `--test verdict_acceptance_trust`: 25 passed, 0 failed (22 before plus the 3 above).
  - `--bin bee -- ci_door`: 7 passed, 0 failed.
- `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust -- -D warnings`: exit 0.
