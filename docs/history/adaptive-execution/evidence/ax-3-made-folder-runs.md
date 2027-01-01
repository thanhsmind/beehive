# ax-3: signal line after a herding run (commit d82bbdcaa)

## Changed
- herding/run.rs: after the result is printed, a run with --cell-id (not a dry run) prints the signal line, and the arm line, on stderr. No exit code, refusal or settle command changed.
- herding/rounds.rs: off switch, trial arm, trial row (once per cell and streak), run_lines.
- verbs/cells/rounds.rs: same arm text when the trial is on; JSON key signal.model_trial; writes nothing.
- Both #[cfg(test)] modules from ax-2 are deleted.

## One expectation not met: caf-2 does not print stalled
The verify command exits 0 but prints enough_evidence, rounds 16. The last stored round (job-1798241284981-223607-1) is done, and contract:next-step-signal gives enough_evidence for that. The old program prints the same. I did not change the contract.
On a temp copy of the caf-2 records without that final run, the new program prints:

    caf-2: runs 15, rounds 15, done 0, blocked 14, hard_failures 0, open 1, tokens 19229483, ledger_attempts 0
    signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15; shared phrases "blocked wrong changed", "wrong changed sentence"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set

The stalled line lists every round of the streak, so it gets long.

## Gaps
- A run with --inbox-session detaches with stdout and stderr set to null (run.rs, spawn_detached_runner). Neither the settle hint nor this signal reaches the leader there. The trial row is still written. Delivering it would need the result-inbox envelope, outside this cell.
- The line is on every run for a cell, not only beside the settle hint: a blocked run never prints that hint.
- The arm line repeats on each stalled run; only the row is written once.
- adaptive.signal off does not remove the signal line of bee cells rounds, which had it before this cell. D6 could be read to include it.
- Two runs of one cell ending at the same moment could both write a trial row (not exercised).
- A replayed receipt prints no signal.

## Departures
- No knowledge concept in this commit: cell ax-5 owns the page.
- No test committed (decisions 376bfeb1, 38094a3d). bee test --affected not run: no bee command allowed to this executor. No existing test run.
- The safe-rm guard refused rm on /tmp. Left in place: /tmp/ax3-edit.py and /tmp/ax3-proof.YTH7Qm.

## Checks
- clippy --release -D warnings: passed after one fix (is_multiple_of).
- Made folders, --no-pane runs with a fake worker command that writes a blocked result. Sections A-D ran with /tmp/ax3-proof.YTH7Qm/proof.sh, the off comparison with /tmp/ax3-proof.YTH7Qm/proofb.sh. "old" is the program built from HEAD~1.

Command per run:

    <program> herding run --no-pane --cell-id <cell> --job-id <job> --main-root <dir> --cwd <dir> --task demo
    <program> cells rounds --id <cell>

### Script
```bash
set -u
T=$1
WORDS='the guard refuses writes'
worker='for d in .bee/mailbox/*/; do [ -e "$d/result-1.json" ] || printf "%s" "{\"status\":\"blocked\",\"summary\":\"the guard refuses writes\",\"files_changed\":[],\"proof\":\"x\"}" > "$d/result-1.json"; done'
mk() {
  mkdir -p "$T/run2/$1/.bee/cells"; cd "$T/run2/$1"; git init -q
  printf '{"id":"%s","lane":"small","role":"code","status":"claimed","feature":"demo","trace":{}}' "$2" > .bee/cells/$2.json
  for i in $(seq 1 $3); do
    mkdir -p .bee/mailbox/old-$i
    printf '{"job_id":"old-%s","cell_id":"%s","role":"code","created_at":"2027-01-01T00:00:0%sZ"}' $i $2 $i > .bee/mailbox/old-$i/job.json
    printf '{"status":"blocked","summary":"%s"}' "$WORDS" > .bee/mailbox/old-$i/result-1.json
    touch -d "2027-01-01T00:00:0$i" .bee/mailbox/old-$i/result-1.json
  done
  config "$4"
}
config() {
  python3 -I -c 'import json,sys; c={"herding":{"agent_command":["bash","-c",sys.argv[1]]}}; c.update(json.loads("{"+sys.argv[2]+"}")); open(".bee/config.json","w").write(json.dumps(c))' "$worker" "$1"
}
run() {
  env -i HOME="$T" PATH="$PATH" "$T/$1" herding run --no-pane --cell-id $2 --job-id $3 --main-root "$PWD" --cwd "$PWD" --task demo > $T/$3.$1.out 2> $T/$3.$1.err
  echo "exit=$?"; echo '  stdout:'; sed 's/^/    /' $T/$3.$1.out; echo '  stderr:'; sed 's/^/    /' $T/$3.$1.err
}
rows() { echo "trial rows: $(grep -c adaptive-trial .bee/logs/dispatch.jsonl)"; grep adaptive-trial .bee/logs/dispatch.jsonl; }

echo '## A same_cause: two seeded blocked rounds + one run, config default'
mk a demo-1 2 ''; run new demo-1 job-a
echo '## B adaptive.signal off, old and new program on equal folders'
mk b demo-1 2 '"adaptive":{"signal":"off","model_trial":"on"}'; run old demo-1 job-b
mk b demo-1 2 '"adaptive":{"signal":"off","model_trial":"on"}'; run new demo-1 job-b; rows
cmp $T/job-b.old.out $T/job-b.new.out && cmp $T/job-b.old.err $T/job-b.new.err && echo 'byte-equal: stdout and stderr'
for id in demo-1 demo-2; do
  echo "## C trial on, stalled, cell $id, two runs of one streak (byte sum $(printf %s $id | od -An -tu1 | awk '{for(i=1;i<=NF;i++)s+=$i}END{print s}'))"
  mk c-$id $id 3 '"adaptive":{"model_trial":"on"}'; run new $id job-c1-$id; run new $id job-c2-$id; rows
  echo '  cells rounds:'; env -i HOME="$T" PATH="$PATH" $T/new cells rounds --id $id | tail -2; rows
done
echo '## D key absent, stalled'
mk d demo-1 3 ''; run new demo-1 job-d; rows
```
### Output, sections A, C, D (section B there reused one folder and replayed a receipt: discarded, redone below)
```
## A same_cause: two seeded blocked rounds + one run, config default
exit=1
  stdout:
    bee herding run job-a: blocked
  stderr:
    signal: same_cause — rounds 1, 2, 3; shared phrases "guard refuses writes"; if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files
## C trial on, stalled, cell demo-1, two runs of one streak (byte sum 515)
exit=1
  stdout:
    bee herding run job-c1-demo-1: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
    model trial: arm control; keep the model of the next round
exit=1
  stdout:
    bee herding run job-c2-demo-1: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4, 5; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
    model trial: arm control; keep the model of the next round
trial rows: 1
{"ts":"2027-01-01T12:19:52.421Z","source":"adaptive-trial","cell":"demo-1","arm":"control","rounds":4,"streak":"old-1#1"}
  cells rounds:
signal: stalled — rounds 1, 2, 3, 4, 5; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
model trial: arm control; keep the model of the next round
trial rows: 1
{"ts":"2027-01-01T12:19:52.421Z","source":"adaptive-trial","cell":"demo-1","arm":"control","rounds":4,"streak":"old-1#1"}
## C trial on, stalled, cell demo-2, two runs of one streak (byte sum 516)
exit=1
  stdout:
    bee herding run job-c1-demo-2: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
    model trial: arm trial; send the next round one tier up
exit=1
  stdout:
    bee herding run job-c2-demo-2: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4, 5; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
    model trial: arm trial; send the next round one tier up
trial rows: 1
{"ts":"2027-01-01T12:19:52.568Z","source":"adaptive-trial","cell":"demo-2","arm":"trial","rounds":4,"streak":"old-1#1"}
  cells rounds:
signal: stalled — rounds 1, 2, 3, 4, 5; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
model trial: arm trial; send the next round one tier up
trial rows: 1
{"ts":"2027-01-01T12:19:52.568Z","source":"adaptive-trial","cell":"demo-2","arm":"trial","rounds":4,"streak":"old-1#1"}
## D key absent, stalled
exit=1
  stdout:
    bee herding run job-d: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
trial rows: 
```
### Off switch, old against new (separate folders, stalled cell, trial on)
```
## off, old program
exit=1
  stdout:
    bee herding run job-e: blocked
  stderr:
trial rows: 
## off, new program
exit=1
  stdout:
    bee herding run job-e: blocked
  stderr:
trial rows: 
byte-equal: exit code, stdout and stderr
## default, same folders: exit code against old
exit=1
  stdout:
    bee herding run job-g: blocked
  stderr:
    signal: stalled — rounds 1, 2, 3, 4; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
```
### Verify line
```
bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json   (rows omitted)
{
 "cell": "caf-2",
 "runs": 16,
 "rounds": 16,
 "done": 1,
 "blocked": 14,
 "hard_failures": 0,
 "open": 1,
 "tokens": 20937291,
 "ledger_attempts": 0,
 "signal": {
  "name": "enough_evidence",
  "rounds": [
   16
  ],
  "phrases": [],
  "next_step": "settle by the settle hint; the guard decides"
 },
 "control_root": "/srv/ai-workspaces/goglbe/beehive"
}
exit 0
```

Progress lines: I wrote only the final one, not one at each step.
