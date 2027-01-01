# tn-2: the session names with the real program

**Verdict: PASS.** No blocking defect.

- Tested commit: `78533d88c771a03c902d8144eec46a02468952e3` (`wt/task-names`). The code is from `8b7995f2f`.
- Program: `bee 2.142.0`, a release build of this worktree.
- Place: a throwaway repository named `hivebox`. Stubs replaced `paseo` and `claude` through `herding.paseo.command` and `herding.claude_command`. Each stub recorded its arguments. No real Paseo or Claude ran.

## Result for each row

| Criterion | Case | Result | Seen |
|---|---|---|---|
| D2 | a run with a cell | PASS | `pr-1 · test · Prove the silent cap · 603-1` |
| D2 | a run with a seat | PASS | `hat-risks · probe · 680-1` |
| D2 | a run with a role only | PASS | `read · probe · 738-1` |
| D3 | a Vietnamese title of 67 characters | PASS | the title part has 40 characters and is valid text |
| D4 | two runs of one cell | PASS | tails `603-1` and `621-1`; `steer_to` equals the full name |
| D1 | `bee feature start` and `bee state start-feature` | PASS | `agent update lead-1 --name "hivebox · fa"` |
| D5 | a worker, or an empty Paseo id | PASS | no `agent update` call, exit 0 |
| D5 | a stub that exits 1, or no Paseo program | PASS | exit 0, no error text |
| D5 | a stub that sleeps 30 seconds | PASS | exit 0 after 5.2 s and 5.0 s |
| Pages | the names in the changed pages | PASS | the pages state the forms seen here |
| Checks | `bee test --affected --base main` | PASS | 20 commands green, exit 0 |

Judge record: tn-1 is confirmed by the D1 to D5 rows. tn-3 is confirmed by the Pages row.

## Limits of this proof

- The stub lists a Paseo session under its `--title`. That the real Claude list shows the same name inside Paseo is not proven here.
- The slow stub sleeps only on `agent update`. The older workspace calls of `bee feature start` have their own limits and are not part of this change.
- `--agent` with a provider that is not Claude records no `steer_to`. The code sets it only for a Claude provider.

## Raw output: worker names (D2, D3, D4)

A run with a cell exits 1 here because the stub worker does not finish its cell. This is the normal refusal of bee, not a name fault. `equal True` compares `steer_to` in `job.json` with the name that the stub got.

```text
## R1 cell, claude --bg
$ bee herding run --session-model sonnet --cell-id pr-1 --role test
  exit 1
bee herding run: worker reported success for cell "pr-1" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-1 --from-job job-1798725087639-603-1 --proof-result <the result that the check showed> --no-mistakes`
  claude --bg  --name 'pr-1 · test · Prove the silent cap · 603-1'
  job job-1798725087639-603-1 transport claude-session steer_to 'pr-1 · test · Prove the silent cap · 603-1' equal True
## R1b cell, role from the record
$ bee herding run --session-model sonnet --cell-id pr-1
  exit 1
bee herding run: worker reported success for cell "pr-1" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-1 --from-job job-1798725088017-621-1 --proof-result <the result that the check showed> --no-mistakes`
  claude --bg  --name 'pr-1 · test · Prove the silent cap · 621-1'
  job job-1798725088017-621-1 transport claude-session steer_to 'pr-1 · test · Prove the silent cap · 621-1' equal True
## R2 second run of the cell is R1b; Paseo route
$ bee herding run --session-model sonnet --cell-id pr-1 --role test
  exit 1
bee herding run: worker reported success for cell "pr-1" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-1 --from-job job-1798725088394-639-1 --proof-result <the result that the check showed> --no-mistakes`
  paseo run  --title 'pr-1 · test · Prove the silent cap · 639-1'
   labels: ['bee_job=job-1798725088394-639-1', 'bee_agent=paseo', 'bee_cell=pr-1']
  job job-1798725088394-639-1 transport paseo steer_to 'pr-1 · test · Prove the silent cap · 639-1' equal True
## R3 seat, claude
$ bee herding run --session-model sonnet --seat hat-risks --role review --feature probe
  exit 0
  claude --bg  --name 'hat-risks · probe · 680-1'
  job job-1798725089180-680-1 transport claude-session steer_to 'hat-risks · probe · 680-1' equal True
## R3p seat, Paseo
$ bee herding run --session-model sonnet --seat hat-risks --feature probe
  exit 0
  paseo run  --title 'hat-risks · probe · 698-1'
   labels: ['bee_job=job-1798725089560-698-1', 'bee_agent=paseo']
  job job-1798725089560-698-1 transport paseo steer_to 'hat-risks · probe · 698-1' equal True
## R4 role only, claude
$ bee herding run --session-model sonnet --role read --feature probe
  exit 0
  claude --bg  --name 'read · probe · 738-1'
  job job-1798725090347-738-1 transport claude-session steer_to 'read · probe · 738-1' equal True
## R4p role only, Paseo
$ bee herding run --session-model sonnet --role read --feature probe
  exit 0
  paseo run  --title 'read · probe · 756-1'
   labels: ['bee_job=job-1798725090727-756-1', 'bee_agent=paseo']
  job job-1798725090727-756-1 transport paseo steer_to 'read · probe · 756-1' equal True
## R5 Vietnamese, claude
$ bee herding run --session-model sonnet --cell-id pr-2
  exit 1
bee herding run: worker reported success for cell "pr-2" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-2 --from-job job-1798725091514-796-1 --proof-result <the result that the check showed> --no-mistakes`
  claude --bg  --name 'pr-2 · code · Đổi tên phiên làm việc của người dẫn đầ… · 796-1'
  job job-1798725091514-796-1 transport claude-session steer_to 'pr-2 · code · Đổi tên phiên làm việc của người dẫn đầ… · 796-1' equal True
## R5p Vietnamese, Paseo
$ bee herding run --session-model sonnet --cell-id pr-2
  exit 1
bee herding run: worker reported success for cell "pr-2" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-2 --from-job job-1798725091893-814-1 --proof-result <the result that the check showed> --no-mistakes`
  paseo run  --title 'pr-2 · code · Đổi tên phiên làm việc của người dẫn đầ… · 814-1'
   labels: ['bee_job=job-1798725091893-814-1', 'bee_agent=paseo', 'bee_cell=pr-2']
  job job-1798725091893-814-1 transport paseo steer_to 'pr-2 · code · Đổi tên phiên làm việc của người dẫn đầ… · 814-1' equal True
## R6 --agent registry, cell
$ bee herding run --agent stubby --cell-id pr-1
  exit 1
bee herding run: worker reported success for cell "pr-1" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
only after a check ran and passed: `bee cells finish --id pr-1 --from-job job-1798725092677-854-1 --proof-result <the result that the check showed> --no-mistakes`
  paseo run  --title 'pr-1 · test · Prove the silent cap · 854-1'
   labels: ['bee_job=job-1798725092677-854-1', 'bee_agent=stubby', 'bee_cell=pr-1']
  job job-1798725092677-854-1 transport paseo steer_to None equal False
```

The cut title:

```text
title part: Đổi tên phiên làm việc của người dẫn đầ… characters: 40
cell title characters: 67 prefix kept: True U+FFFD: False
```

## Raw output: leader rename (D1, D5)

The first run has no wall time, because the timing tool was missing; its two error fragments are removed. The slow rows have a timed run below. No line under `agent update calls` means no call.

```text
## F1 feature start (stub: ok; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee feature start --feature fa --class feature --lane small --files 1
  exit 0
  stdout: /tmp/tn2-NcKIib/hivebox--wt--fa
  stdout: Open a session at /tmp/tn2-NcKIib/hivebox--wt--fa.
  stderr: ▸ paseo: registering workspace…
  stderr: [bee] feature start 184ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fa"]}
## F2 state start-feature, lane (stub: ok; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee state start-feature --feature fb --mode small --as-lane
  exit 0
  stdout: Started feature "fb" as a lane at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 51ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fb"]}
## F3 state start-feature, default (stub: ok; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee state start-feature --feature fc --mode small
  exit 0
  stdout: Started feature "fc" at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 53ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fc"]}
## F4 worker (stub: ok; env: PASEO_AGENT_ID=lead-1 BEE_HERDING_WORKER=1)
$ bee state start-feature --feature fd --mode small --as-lane
  exit 0
  stdout: Started feature "fd" as a lane at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 1ms
  agent update calls:
## F4b worker (stub: ok; env: PASEO_AGENT_ID=lead-1 BEE_HERDING_WORKER=1)
$ bee feature start --feature fd2 --class feature --lane small --files 1
  exit 0
  stdout: /tmp/tn2-NcKIib/hivebox--wt--fd2
  stdout: Open a session at /tmp/tn2-NcKIib/hivebox--wt--fd2.
  stderr: ▸ paseo: registering workspace…
  stderr: [bee] feature start 187ms
  agent update calls:
## F5 empty id (stub: ok; env: PASEO_AGENT_ID= X=1)
$ bee state start-feature --feature fe --mode small --as-lane
  exit 0
  stdout: Started feature "fe" as a lane at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 2ms
  agent update calls:
## F5b empty id (stub: ok; env: PASEO_AGENT_ID= X=1)
$ bee feature start --feature fe2 --class feature --lane small --files 1
  exit 0
  stdout: /tmp/tn2-NcKIib/hivebox--wt--fe2
  stdout: Open a session at /tmp/tn2-NcKIib/hivebox--wt--fe2.
  stderr: warning: 5 open features (wip_limit 5); oldest: fa, fb, fd
  stderr: [bee] feature start 34ms
  agent update calls:
## F6 stub exits 1 (stub: fail; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee state start-feature --feature ff --mode small --as-lane
  exit 0
  stdout: Started feature "ff" as a lane at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 53ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · ff"]}
## F6b stub exits 1 (stub: fail; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee feature start --feature ff2 --class feature --lane small --files 1
  exit 0
  stdout: /tmp/tn2-NcKIib/hivebox--wt--ff2
  stdout: Open a session at /tmp/tn2-NcKIib/hivebox--wt--ff2.
  stderr: ▸ paseo: registering workspace…
  stderr: warning: 7 open features (wip_limit 5); oldest: fa, fb, fd
  stderr: [bee] feature start 186ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · ff2"]}
## F7 stub sleeps 30 s (stub: sleep; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee state start-feature --feature fg --mode small --as-lane
  exit 0
  stdout: Started feature "fg" as a lane at phase "exploring" (mode small); all four gates reset.
  stderr: [bee] state start-feature 5041ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fg"]}
## F7b stub sleeps 30 s (stub: sleep; env: PASEO_AGENT_ID=lead-1 X=1)
$ bee feature start --feature fg2 --class feature --lane small --files 1
  exit 0
  stdout: /tmp/tn2-NcKIib/hivebox--wt--fg2
  stdout: Open a session at /tmp/tn2-NcKIib/hivebox--wt--fg2.
  stderr: ▸ paseo: registering workspace…
  stderr: warning: 9 open features (wip_limit 5); oldest: fa, fb, fd
  stderr: [bee] feature start 188ms
  agent update calls:
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fg2"]}
```

The timed slow rows, and a leader that `bee lead dispatch` opens:

```text
## F7 timed, stub sleeps 30 s
$ bee feature start --feature fh2 --class feature --lane small --files 1
  ▸ paseo: registering workspace…
  warning: 10 open features (wip_limit 5); oldest: fa, fb, fd
  /tmp/tn2-NcKIib/hivebox--wt--fh2
  Open a session at /tmp/tn2-NcKIib/hivebox--wt--fh2.
  [bee] feature start 187ms
  exit 0
  wall 5.231 s
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fh2"]}
$ bee state start-feature --feature fh --mode small --as-lane
  Started feature "fh" as a lane at phase "exploring" (mode small); all four gates reset.
  [bee] state start-feature 5040ms
  exit 0
  wall 5.044 s
    {"program": "paseo", "args": ["agent", "update", "lead-1", "--name", "hivebox · fh"]}
## L1 lead dispatch
$ bee lead dispatch --request-id rq1 --task Fix the login page so that a user with an expired token returns to it
  bee lead dispatch: paseo run failed: Traceback (most recent call last):
    File "<string>", line 1, in <module>
      import sys; sys.argv=["paseo"]+sys.argv[1:]; exec(open("/tmp/tn2-NcKIib/bin/stub.py").read())
                                                   ~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    File "<string>", line 44, in <module>
    File "<string>", line 11, in answer
  AttributeError: 'NoneType' object has no attribute 'group'. FIX: check that Paseo runs, then run the same command again.
  [bee] lead dispatch 101ms
  exit 1
  wall 0.104 s
    {"program": "paseo", "args": ["run", "--no-wait", "--json", "--provider", "claude", "--mode", "bypassPermissions", "--cwd", "/tmp/tn2-NcKIib/hivebox", "--title", "hivebox · Fix the login page so that a user with…", "--label", "bee_job=rq1", "--label", "bee_agent=leader", "--env", "BEE_LEAD_ROLE=leader", "--env", "BEE_LEAD_CORR=rq1", "--env", "BEE_LEAD_SUPERVISOR=lead-1", "You are the leader for request rq1 of thi
```

The `lead dispatch` command failed because the stub expected a worker mailbox in the prompt. The fault is in the stub. The recorded `--title` is `hivebox · Fix the login page so that a user with…`, the form that the page states.

No Paseo program:

```text
## F8 Paseo program missing
   "command": "/tmp/tn2-NcKIib/bin/absent"
$ bee state start-feature --feature fi --mode small --as-lane
  Started feature "fi" as a lane at phase "exploring" (mode small); all four gates reset.
  [bee] state start-feature 4ms
  exit 0
  wall 0.006 s
$ bee feature start --feature fi2 --class feature --lane small --files 1
  ▸ paseo: registering workspace…
  warning: 13 open features (wip_limit 5); oldest: fa, fb, fd
  /tmp/tn2-NcKIib/hivebox--wt--fi2
  Open a session at /tmp/tn2-NcKIib/hivebox--wt--fi2.
  [bee] feature start 34ms
  exit 0
  wall 0.038 s
```

## Raw output: knowledge pages

`claude-session-transport.md` states `<cell id> · <role> · <cell title> · <tail>`, `<seat or role> · <feature> · <tail>` and `<project> · <feature>`. `the-paseo-channel.md` points to that section for `--title`. A search of `docs/knowledge` for the old forms found nothing:

```text
$ grep -rnE 'bee-<(cell|label)|`leader <' docs/knowledge
(no output)
```

## Raw output: affected checks

One run on the tested commit. Each line is a green command; the common command prefix is cut.

```text
scope: affected — 20 command(s) for 11 changed file(s) since 56e299adeb4098b751b71cc260a53612a5aa5599
✓ cargo clippy -- -D warnings (0.1s)
✓ -p bee --test agent_text_unhobbled (44.1s)
✓ -p bee --test agents_block_render_parity (10.7s)
✓ -p bee --test class_playbook_parity (0.5s)
✓ -p bee --test critical_signatures (1.0s)
✓ -p bee --test instruction_laws (0.9s)
✓ -p bee --test knowledge_ratchet (3.0s)
✓ -p bee --test pointer_integrity (0.6s)
✓ -p bee --test principle_index_parity (0.4s)
✓ -p bee --test repository_text_rules (8.8s)
✓ -p bee --test route_class_parity (0.5s)
✓ -p bee --test rule_index_parity (0.5s)
✓ -p bee --test skill_command_refs (0.6s)
✓ -p bee --test skill_triggers (0.6s)
✓ -p bee --test specs_fence (0.4s)
✓ -p bee --test test_impact_map (0.7s)
✓ -p bee --test verb_doctrine_home (0.4s)
✓ -p fleet --test manifest_boundary (2.3s)
✓ -p bee --bin bee -- devtools::comment_baseline (12.1s)
✓ -p bee --test integration_queue_contract (3.3s)
next: green (record: .bee/logs/test-results.json)
[bee] test 92339ms
exit 0
```
