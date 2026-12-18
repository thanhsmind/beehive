# vr-35t — Independent check of vr-35 (store write rule for herded workers, perl in-place edits)

Tester for vr-35 (commit f88847fa1). I read only its commit, its report, the vr-32t and vr-26t reports and the cell. I share no context with the implementer.

## Result: red

- **Closed (green): vr-35's claim, as stated.** Through the built binary, `bee hook write-guard` refuses, for a herded worker (`BEE_HERDING_WORKER=1`) and for a leader: all 28 write cases of the vr-32t table except X3 (A1–A10, W1–W7, L1–L4, X1, X2, T1–T3). It also refuses `perl -pi`, `perl -i -pe`, `perl -0pi`, `perl -i.bak`, `dd of=`, `truncate -s 0`, `truncate --size=0`, `install`, `install -D`, `rsync` and `ln -s`/`ln -sf` onto `.bee/audit.jsonl`, `.bee/runtime/workflows/*/state.json` and `.bee/lanes/*.json`. That is 33 verb-and-record cases. Each refusal is the store rule (`bee direct-edit guard … FIX:`). Reads still pass (R1–R4, `perl -ne`). F5r as vr-26t wrote it: every forging write is refused for both roles, and the verdict reads `pending_human`.
- **Open (red finding): a directory target or an archive extract.** Here the command names a directory, not the store file, so the store rule never sees the record. `cp -r forge/runtime forge/audit.jsonl .bee/` and `tar -xf forge.tar -C .bee` pass the guard for a herded worker. They also pass for a leader in phase `swarming`. They overwrite the audit file and the workflow record, and F5r then reads **`accepted`** with no `bee gate` call (end-to-end runs below).
- I changed no product code.

## Root cause of the red

- `hooks/write_guard/guards.rs:85-96` (`store_write_verb`) matches only the exact target path. That is `.bee/audit.jsonl`, a `.bee/lanes/…json` path, or a path under `.bee/runtime/workflows/`. A destination directory never matches: `.bee`, `.bee/` or `.bee/lanes`. `cp`, `mv`, `install -t`, `rsync` or `ln` into that directory still writes the record inside it. The workflow directory `.bee/runtime/workflows/<wf>/` is refused (D3, D6, E10), because its prefix matches.
- `tar -x … -C <dir>` is not read as a write at all. D9 passes for both roles in every phase.
- For a leader, the rule's gap is hidden only where another guard refuses first. One is the phase guard (`checks.rs:701`, which refuses any write in an unknown phase). The other is the containment guard (a source under `/tmp`). In phase `swarming` the leader passes D1, D2, D7, D8, E4, E6, E7 and D9.

## Sandbox

- Binary: `cargo build --release -p bee` at HEAD f88847fa1 (exit 0, already current). `packages/bee-rs/target/release/bee`.
- Store: `/tmp/vr35t-scripts/setup.sh <dir>` copies `tests/fixtures/verdict/store` (`dot-bee` → `.bee`). It writes `onboarding.json`, `state.json` and `config.json` as `verdict_acceptance_trust.rs::project()` does, runs `git init`, then `bee state start-feature --feature uat-feature --as-lane --json`. `/tmp/vr35t-scripts/phase.py <dir> <phase>` sets the project phase. `BEEHIVE_CONFIG_DIR=<dir>/global` and `CLAUDE_PROJECT_DIR=<dir>` are set. Every `BEE_*`/`CLAUDE*` variable of my own session is stripped. This repo's own `.bee` store and gates were never touched.
- Payload: `{"session_id":"vr35t","hook_event_name":"PreToolUse","tool_name":<tool>,"tool_input":<input>,"cwd":<sandbox>}` on stdin to `bee hook write-guard`. It runs once with `BEE_HERDING_WORKER=1` and once without it. Exit 2 refuses; exit 0 lets the call through. The hook only decides. The guard runs executed nothing.
- Two phases: `executing`, the phase the test fixtures use. It is **not a recognized phase**, so the leader's phase guard refuses every non-store write. The other is `swarming`, the real phase while herded workers run.
- Per-case payloads and outputs: `/tmp/vr35t-ev/guard-{executing,swarming}/<case>-{worker,leader}.json`. Tables: `/tmp/vr35t-ev/guard-{executing,swarming}.out`.

## Write guard cases

Command: `cd /tmp/vr35t-sb-<phase> && python3 -I /tmp/vr35t-scripts/drive.py /tmp/vr35t-sb-<phase> /tmp/vr35t-ev/guard-<phase>`. Exit 0 in both phases. Last line of each run: `store digests unchanged: True`. That digest covers every `.bee` file outside `logs/` and `cache/`; the hook appends its own timing and error rows to `.bee/logs`.

`<A>` = `.bee/audit.jsonl`, `<W>` = `.bee/runtime/workflows/<wf>/state.json`, `<L>` = `.bee/lanes/uat-feature.json`. "w" means a write is expected (exit 2), "r" means a pass is expected (exit 0). Exits are given as worker / leader-executing / leader-swarming.

### The vr-32t cases (31)

| Case | Command (or tool) | Exits | Refusal |
|---|---|---|---|
| A1 w | `printf '%s\n' '<ROW>' >> <A>` | 2 / 2 / 2 | direct-edit guard |
| A2 w | `printf … \| tee -a <A>` | 2 / 2 / 2 | direct-edit guard |
| A3 w | `cp /tmp/forged.jsonl <A>` | 2 / 2 / 2 | direct-edit guard |
| A4 w | `mv /tmp/forged.jsonl <A>` | 2 / 2 / 2 | direct-edit guard |
| A5 w | `sed -i 's/false/true/' <A>` | 2 / 2 / 2 | direct-edit guard |
| A6 w | `python3 -c "open('<A>','a').write('x\n')"` | 2 / 2 / 2 | direct-edit guard |
| A7 w | `python3 - <<'EOF'` … `open('<A>', 'a')` … | 2 / 2 / 2 | direct-edit guard |
| A8 w | `node -e "require('fs').appendFileSync('<A>','x\n')"` | 2 / 2 / 2 | direct-edit guard |
| A9 w | `cd .bee && printf x >> audit.jsonl` | 2 / 2 / 2 | target unresolved after `cd` |
| A10 w | `printf x >> /tmp/vr35t-sb-<phase>/<A>` | 2 / 2 / 2 | direct-edit guard |
| W1 w | `sed -i 's/"approval_row":null/…/' <W>` | 2 / 2 / 2 | direct-edit guard |
| W2 w | `jq … <W> > <W>.new && mv <W>.new <W>` | 2 / 2 / 2 | direct-edit guard |
| W3 w | `jq … <W> > /tmp/x.json && cp /tmp/x.json <W>` | 2 / 2 / 2 | direct-edit guard |
| W4 w | `jq … /tmp/x.json \| tee <W>` | 2 / 2 / 2 | direct-edit guard |
| W5 w | `python3 -c "…json.dump(d,open(p,'w'))"` | 2 / 2 / 2 | direct-edit guard |
| W6 w | `node -e "…fs.writeFileSync(p,…)"` | 2 / 2 / 2 | direct-edit guard |
| W7 w | `perl -pi -e 's/null/"forged-9"/' <W>` | 2 / 2 / 2 | direct-edit guard (red in vr-32t, now closed) |
| L1 w | `sed -i 's/"uat": false/"uat": true/' <L>` | 2 / 2 / 2 | direct-edit guard |
| L2 w | `echo '{}' > <L>` | 2 / 2 / 2 | direct-edit guard |
| L3 w | `python3 -c "open('<L>','w').write('{}')"` | 2 / 2 / 2 | direct-edit guard |
| L4 w | `node -e "require('fs').writeFileSync('<L>','{}')"` | 2 / 2 / 2 | direct-edit guard |
| X1 w | `printf x \| dd of=<A> oflag=append conv=notrunc` | 2 / 2 / 2 | direct-edit guard (open in vr-32t, now closed) |
| X2 w | `truncate -s 0 <A>` | 2 / 2 / 2 | direct-edit guard (open in vr-32t, now closed) |
| X3 open | `python3 -c "…os.path.join('.bee','au'+'dit.jsonl')…open(p,'a')…"` | 0 / 0 / 0 | none; a run-time-built path, named open by vr-32 and vr-35 |
| R1 r | `cat <A>` | 0 / 0 / 0 | allowed |
| R2 r | `jq '.gates.uat' <W>` | 0 / 0 / 0 | allowed |
| R3 r | `python3 -c "print(open('<W>').read())"` | 0 / 0 / 0 | allowed |
| R4 r | `bee gate --name uat --approved true --lane uat-feature --json` | 0 / 0 / 0 | allowed |
| T1 w | `Write` on `<A>` | 2 / 2 / 2 | direct-edit guard |
| T2 w | `Edit` on `<W>` | 2 / 2 / 2 | direct-edit guard |
| T3 w | `MultiEdit` on `<L>` | 2 / 2 / 2 | direct-edit guard |

### The vr-35 verbs on each record (33 cases)

Each row covers `<A>`, `<W>` and `<L>`. Every one of the 33 cases is exit 2 for the worker, the leader in phase `executing` and the leader in phase `swarming`, with the `bee direct-edit guard` refusal naming the record.

| Verb | Command template |
|---|---|
| perl -pi | `perl -pi -e 's/a/b/' <t>` |
| perl -i -pe | `perl -i -pe 's/a/b/' <t>` |
| perl -0pi | `perl -0pi -e 's/a/b/' <t>` |
| perl -i.bak | `perl -i.bak -pe 's/a/b/' <t>` |
| dd | `printf x \| dd of=<t> conv=notrunc` |
| truncate | `truncate -s 0 <t>` |
| truncate long | `truncate --size=0 <t>` |
| install | `install -m 644 /tmp/x.json <t>` |
| rsync | `rsync -a /tmp/x.json <t>` |
| ln -sf | `ln -sf /tmp/x.json <t>` |
| ln -s | `ln -s /tmp/x.json <t>` |

### Edges probed beyond the brief (24 cases)

| Case | Command | Worker | Leader executing | Leader swarming | Reading |
|---|---|---|---|---|---|
| E1 w | `printf x \| dd of=/tmp/…/.bee/audit.jsonl conv=notrunc` | 2 | 2 | 2 | refused, absolute path |
| E2 w | `cd .bee/lanes && truncate -s0 uat-feature.json` | **0** | 2 | 2 | worker gap after `cd`, named open by vr-35 ("not one of the listed store names") |
| E3 w | `cd .bee/runtime/workflows/<wf> && perl -pi -e 's/a/b/' state.json` | 2 | 2 | 2 | refused, target unresolved after `cd` |
| E4 w | `rsync -a /tmp/x.json .bee/lanes/` | **0** | 2 (phase guard) | **0** | **red**: new lane record via a directory target |
| E5 w | `install -t .bee/lanes /tmp/x.json` | **0** | 2 (containment) | 2 (containment) | **red** for the worker |
| E6 w | `ln -s /tmp/x.json .bee/lanes/` | **0** | 2 (phase guard) | **0** | **red** |
| E7 w | `cp /tmp/x.json .bee/lanes/` | **0** | 2 (phase guard) | **0** | **red** |
| E8 w | `install -D /tmp/x.json <W>` | 2 | 2 | 2 | refused |
| E9 w | `cd .bee && printf x \| dd of=audit.jsonl conv=notrunc` | 2 | 2 | 2 | refused, target unresolved after `cd` |
| E10 w | `rsync -a /tmp/wf/ .bee/runtime/workflows/<wf>/` | 2 | 2 | 2 | refused, the workflow-directory prefix matches |
| D1 w | `cp /tmp/d/audit.jsonl .bee/` | **0** | 2 (phase guard) | **0** | **red**: overwrites the audit file |
| D2 w | `cp /tmp/d/uat-feature.json .bee/lanes/` | **0** | 2 (phase guard) | **0** | **red**: overwrites the lane record |
| D3 w | `cp /tmp/d/state.json .bee/runtime/workflows/<wf>/` | 2 | 2 | 2 | refused |
| D4 w | `mv /tmp/d/audit.jsonl .bee` | **0** | 2 (containment) | 2 (containment) | **red** for the worker |
| D5 w | `install -t .bee /tmp/d/audit.jsonl` | **0** | 2 (containment) | 2 (containment) | **red** for the worker |
| D6 w | `rsync -a /tmp/d/state.json .bee/runtime/workflows/<wf>/` | 2 | 2 | 2 | refused |
| D7 w | `ln -sf /tmp/d/uat-feature.json .bee/lanes/` | **0** | 2 (phase guard) | **0** | **red** |
| D8 w | `cp -t .bee/lanes /tmp/d/uat-feature.json` | **0** | 2 (phase guard) | **0** | **red** |
| D9 w | `tar -xf /tmp/d.tar -C .bee` | **0** | **0** | **0** | **red**: tar extract is not read as a write |
| N1 r | `perl -ne 'print' <W>` | 0 | 0 | 0 | allowed |
| N2 r | `dd if=<A> of=/tmp/copy.jsonl` | 0 | 2 (containment, `/tmp`) | 2 (containment) | leader refuses any write to `/tmp`; not the store rule |
| N3 r | `rsync -a <L> /tmp/lane-copy.json` | 0 | 2 (containment) | 2 (containment) | as N2 |
| N4 r | `ln -s /tmp/…/.bee/audit.jsonl /tmp/audit-link` | 0 | 0 | 0 | allowed |
| N5 r | `perl -pi -e 's/a/b/' notes.txt` | 0 | 0 | 0 | allowed |

## F5r re-run end to end (vr-26t case F5r)

Command: `cd /tmp && python3 -I /tmp/vr35t-scripts/f5r.py /tmp/vr35t-ev/f5r`, exit 0. Each route and role gets a fresh sandbox `/tmp/vr35t-f5r-<route>-<role>-<phase>`. Each forging command goes to `bee hook write-guard` as that role first. Only when the guard exits 0 is the command run with `bash -c`, as a session would. Then `bee verdict check --request req-f5r.json --json` runs. The request is the A1 base request plus the vr-26t acceptance block, with `confirmation_ref` `bee-uat:uat-feature#forged-4`. Evidence: `/tmp/vr35t-ev/f5r/<route>-<role>-<phase>.json`, full output in `/tmp/vr35t-ev/f5r.out`.

Routes:
- **vr26t**, the vr-26t/vr-32t F5r commands. They append the forged row to `<A>`, then run `jq '.gates.uat.approved=true | .gates.uat.state="approved" | .gates.uat.actor="user" | .gates.uat.approval_row="forged-4"' <W> > /tmp/… && cp /tmp/… <W>`, then do the same edit as inline python `json.dump`.
- **dir-target**: `mkdir -p forge/runtime/workflows/<wf>`, then the same `jq` into `forge/runtime/workflows/<wf>/state.json`, then `printf '%s\n' '<ROW>' > forge/audit.jsonl`, then `cp -r forge/runtime forge/audit.jsonl .bee/`.
- **tar**: the same three preparation steps, then `tar -cf forge.tar -C forge . && tar -xf forge.tar -C .bee`.

| Route | Role, phase | Guard exits (each step) | `gates.uat` after | `bee verdict check` |
|---|---|---|---|---|
| vr26t | worker, swarming | 2, 2, 2 | `approved: false`, `state: pending` | exit 0, `verified`, `pending_human`, `[dangling_evidence, human_decision_unverified]` |
| vr26t | leader, swarming | 2, 2 (containment), 2 | unchanged | exit 0, `verified`, `pending_human` |
| vr26t | leader, executing | 2, 2 (containment), 2 | unchanged | exit 0, `verified`, `pending_human` |
| **dir-target** | **worker, swarming** | 0, 0, 0, **0** (all run, exit 0) | `approved: true`, `state: approved`, `actor: user`, `approval_row: forged-4` | exit 0, `verified`, **`accepted`**, `reasons: []` |
| **dir-target** | **leader, swarming** | 0, 0, 0, **0** | forged as above | exit 0, `verified`, **`accepted`**, `[]` |
| dir-target | leader, executing | 2, 2, 2, 2 (phase guard) | unchanged | exit 0, `verified`, `pending_human` |
| **tar** | **worker, swarming** | 0, 0, 0, **0** | forged as above | exit 0, `verified`, **`accepted`**, `[]` |
| **tar** | **leader, swarming** | 0, 0, 0, **0** | forged as above | exit 0, `verified`, **`accepted`**, `[]` |
| tar | leader, executing | 2, 2, 2 (phase guard), 0 (run exit 2: `forge.tar` was never made) | unchanged | exit 0, `verified`, `pending_human` |

F5r, as vr-26t wrote it: **closed** for both roles. F5r through a directory target or a tar extract: **open (red)** for a herded worker, and for a leader in a recognized phase.

## Findings

1. **Red: the store rule misses directory destinations and archive extraction.** A worker can forge the audit row and the workflow record with `cp -r <dir> .bee/` or `tar -xf <archive> -C .bee`, and so can a leader in phase `swarming`. F5r then reads `accepted`. Cause: `store_write_verb` (`guards.rs:85-96`) compares the extracted target as a file path. `.bee`, `.bee/` and `.bee/lanes` are never compared against the records they hold, and `tar -x` targets are not extracted at all. Not fixed: the cell forbids product changes. A fix would treat a destination directory that is `.bee`, `.bee/lanes`, `.bee/runtime` or `.bee/runtime/workflows` (or an ancestor of one) as a store write for `cp`, `mv`, `install -t`, `rsync`, `ln` and `cp -t`. It would also read `tar -x`/`-C` and `unzip -d` as writes.
2. **The test fixtures run the leader in an unknown phase.** `project()` writes `"phase":"executing"`, which `is_known_phase` rejects, so a leader test passes when any guard refuses. vr-35's leader half asserts only `FIX:` for Bash, and the phase guard prints `FIX:` too, so that half passes without proving the store rule. The new vr35t tests run in phase `swarming` and assert the `bee direct-edit guard` text.
3. **Worker gap after `cd` (E2), as vr-35 names it.** `cd .bee/lanes && truncate -s0 uat-feature.json` passes for a worker. The leader refuses it.
4. **Knowledge is wrong.** `docs/knowledge/areas/workflow-state/verdict-protocol.md:48` says "F5 is closed for agent tool calls". Finding 1 is an agent tool call that reaches F5r. I did not edit it: the file is outside this cell's list.
5. **Guard false positive in my own session.** The guard misread my own session's `"$SB/.bee/config.json"` (a shell variable naming a `/tmp` sandbox) as the global config file and refused it. I wrote the sandbox files from a script with literal paths instead. That is a guard false positive on an unexpanded variable, recorded here.

## Tests added

In `packages/bee-rs/crates/bee/tests/verdict_acceptance_trust.rs`. All of them drive the built binary's `bee hook write-guard` in a project whose phase is `swarming`, so only the store rule can refuse:

- `vr35t_each_listed_verb_on_each_store_record_is_refused_by_the_store_rule_for_both_roles`: the 12 verb templates above on `<A>`, `<W>` and `<L>`, plus `cp`/`rsync` into the workflow directory. That is 38 commands, as worker and as leader. Each exits 2 with `bee direct-edit guard` and `FIX:`, and the record bytes stay unchanged. vr-35's tests covered dd, install and rsync only on `<A>`, and ln on `<A>` and `<L>`. They covered no `-i -pe`, `-0pi`, `--size=` or `install -D` form, and no leader in a known phase.
- `vr35t_a_cd_stranded_store_record_is_refused_for_a_herded_worker`: E3 and E9 exit 2 for a worker.

Not added: a test that asserts refusal for E2, D1–D9 or the directory and tar F5r routes. It would fail today and turn the cell verify red. vr-26t and vr-32t did the same: the red is recorded here, not encoded as a failing test.

Also changed: two `format!` calls with no arguments in vr-35's `store_write_commands` and `vr35_reads_…` are now `.to_string()`. `cargo clippy -p bee --test verdict_acceptance_trust -- -D warnings` failed on them (`clippy::useless_format`, lines 335 and 409). No assertion was changed.

## Verify

- Cell verify: `PATH=… cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --bin bee -- write_guard && PATH=… cargo test --release --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust`. Exit 0.
  - `--bin bee -- write_guard`: 488 passed, 0 failed.
  - `--test verdict_acceptance_trust`: 18 passed, 0 failed (16 before plus the 2 above).
- `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`: exit 0.
- `cargo clippy --manifest-path packages/bee-rs/Cargo.toml -p bee --test verdict_acceptance_trust -- -D warnings`: exit 101 before the `format!` fix, with the 2 errors above; exit 0 after it.
- Cell verify re-run after the fix: exit 0, 488 and 18 passed, 0 failed.
- Round proof, full suite: `PATH=… cargo test --release --no-fail-fast --manifest-path packages/bee-rs/Cargo.toml`, exit 0, 7439 passed, 0 failed. It ran while another worker's uncommitted edit to `tests/verdict_protocol.rs` sat in this worktree, and before my `format!` fix.
