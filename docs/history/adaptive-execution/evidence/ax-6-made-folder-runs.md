# ax-6: the three points of decision ab9e54c6 (commit 09fdedf75)

## What changed
1. herding/rounds.rs `read_rows`: the ledger rows of a job are paired in order into one round for each open row plus its completion row. A result file belongs to a round when it was written before the next dispatch of that job. A label other than done, blocked or question is `hard:<label>`; no completion row and no file is `open`; no completion row with a file keeps the file status (all records from before ax-1). Result files with no ledger row stay rows.
2. `signal`: `enough_evidence` only when the last finished round is `done` and its role is `test`.
3. verbs/cells/rounds.rs: text `tokens N (x of y jobs)`, JSON keys `jobs` and `token_jobs`.

## For ax-7 (it owns the concept page; I did not edit it)
- "a --continue round that ends with no result file gives no row" is no longer true.
- "A hard failure exists only for a job with no usable result file" is no longer true: it is per round.
- `enough_evidence` row and the limit "A done run prints enough_evidence each time" need the `test` role condition.
- A round with no result takes its ledger dispatch time as its row time, not `created_at` of the job.
- Tokens now print the job coverage.

## Departures
- A round number is the result file number, or the previous number plus one for a round with no file. A job that times out in round 2 and is then continued shows rows 1, 2, 3, although the mailbox reuses the number 2 for the next brief and result.
- A hard round whose result file arrived late (before the next dispatch) stays one hard row; the file adds no second row. Read from the code, not exercised.
- No knowledge change in this commit: the page is a file of ax-7, outside this cell.
- No test committed (decisions 376bfeb1, 38094a3d). `bee test --affected` not run: this executor may not run that command. No existing test was run.

## Checks
- `bash scripts/own-profile.sh cargo clippy --release --manifest-path packages/bee-rs/Cargo.toml -- -D warnings`: finished with no warning, on the committed source.
- Old program = the same build with the two files at HEAD before the commit (sha256 2d75234b3c02, equal to the ax-4 program). New program sha256 5a3f50ee2ab3.

## Verify line (exit 0, rows omitted)
```
bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json
{
 "cell": "caf-2",
 "runs": 16,
 "rounds": 16,
 "done": 1,
 "blocked": 14,
 "hard_failures": 0,
 "open": 1,
 "tokens": 20937291,
 "jobs": 16,
 "token_jobs": 15,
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
```

## Stored records, old against new (replay, no run started)
```
old  caf-2: runs 16, rounds 16, done 1, blocked 14, hard_failures 0, open 1, tokens 20937291, ledger_attempts 0
signal: enough_evidence — rounds 16; settle by the settle hint; the guard decides
old  cni-2: runs 7, rounds 7, done 4, blocked 3, hard_failures 0, open 0, tokens 14583156, ledger_attempts 0
signal: enough_evidence — rounds 7; settle by the settle hint; the guard decides
old  hatonce-3: runs 4, rounds 4, done 1, blocked 3, hard_failures 0, open 0, tokens 11551240, ledger_attempts 3
signal: enough_evidence — rounds 4; settle by the settle hint; the guard decides
old  snav-6: runs 18, rounds 18, done 15, blocked 3, hard_failures 0, open 0, tokens 68587031, ledger_attempts 0
signal: enough_evidence — rounds 18; settle by the settle hint; the guard decides
new  caf-2: runs 16, rounds 16, done 1, blocked 14, hard_failures 0, open 1, tokens 20937291 (15 of 16 jobs), ledger_attempts 0
signal: enough_evidence — rounds 16; settle by the settle hint; the guard decides
new  cni-2: runs 7, rounds 7, done 4, blocked 3, hard_failures 0, open 0, tokens 14583156 (7 of 7 jobs), ledger_attempts 0
signal: enough_evidence — rounds 7; settle by the settle hint; the guard decides
new  hatonce-3: runs 4, rounds 4, done 1, blocked 3, hard_failures 0, open 0, tokens 11551240 (4 of 4 jobs), ledger_attempts 3
signal: enough_evidence — rounds 4; settle by the settle hint; the guard decides
new  snav-6: runs 18, rounds 18, done 15, blocked 3, hard_failures 0, open 0, tokens 68587031 (18 of 18 jobs), ledger_attempts 0
signal: enough_evidence — rounds 18; settle by the settle hint; the guard decides
```
Counts and signals are equal. The one row difference: the open row of caf-2 (job-1798239565569-99872-1) now has the ledger time 22:59:26.323 instead of `created_at` 22:59:25.787; its position is the same.

## Made folders: real `herding run` and `--continue` against a fake Paseo command
`bash proof.sh <dir holding old, new and s/>`. The token cases use hand-made job records. A done run exits 1 here because the made cell stays uncapped; old and new are the same.

### fake-paseo
```bash
#!/usr/bin/env bash
mode=$(cat "$HOME/mode")
case "$1 $2" in
  "--version "*) echo 0.12.0 ;;
  run\ *|send\ *)
    brief=$(printf '%s\n' "$@" | grep -o '/[^ "`'"'"']*brief-[0-9]*\.txt' | head -1)
    n=${brief##*brief-}; n=${n%.txt}
    if [ "$mode" != silent ]; then
      printf '{"status":"%s","summary":"round %s","files_changed":[],"proof":"x"}' "$mode" "$n" > "${brief%/*}/result-$n.json"
    fi
    echo '{"agentId":"agent-1"}' ;;
  inspect\ *) echo '{"Status":"idle"}' ;;
  "agent wait") sleep 1; echo '{"status":"timeout"}' ;;
  *) echo ok ;;
esac
```

### proof.sh
```bash
set -u
W=$1
mk() {
  D=$W/made/$1/$2; H=$D/home; mkdir -p $D/.bee/cells $H; cd $D; git init -q
  printf '{"id":"%s","lane":"small","role":"code","status":"claimed","feature":"demo","trace":{}}' "$2" > .bee/cells/$2.json
  printf '{"herding":{"paseo":{"command":"%s"},"agents":{"fk":{"paseo":{"provider":"claude"}}}}}' "$W/s/fake-paseo" > .bee/config.json
}
bee() { env -i HOME="$H" PATH="$PATH" "$W/$P" "$@"; }
go() {
  echo "$1" > $H/mode; shift
  bee herding run --agent fk --cell-id $CELL --main-root "$PWD" --cwd "$PWD" --task demo --idle-timeout 4 "$@" > out 2> err
  echo "exit=$? | $(head -1 out)"; grep -E '^signal:' err || echo '(no signal line)'
}
show() { bee cells rounds --id $CELL | grep -v control_root | sed 's/^/  /'; }
ledger() { python3 -I -c 'import json
for l in open(".bee/wave-ledger.jsonl"): print("  ledger", json.loads(l)["wave_id"], json.loads(l)["workers"][0]["outcome"])'; }
for P in old new; do
  echo "######## $P program"
  CELL=demo-1; mk $P $CELL
  echo '## 1 done round of a code-role job'; go done --role code --job-id job-a
  echo '## 1 continue of it that times out'; go silent --role code --continue job-a; ledger; show
  CELL=demo-2; mk $P $CELL
  echo '## 2 done round of a test-role job'; go done --role test --job-id job-t
  echo '## 2 continue of it that times out'; go silent --role test --continue job-t; ledger; show
  echo '## 2 second continue, done (reuses round number 2)'; go done --role test --continue job-t; ledger; show
done
echo '######## token coverage: three made jobs, two with usage'
for P in old new; do
  echo "## $P"; CELL=demo-3; mk tok-$P $CELL
  for i in 1 2 3; do
    mkdir -p .bee/mailbox/j$i
    u=''; [ $i != 3 ] && u=",\"usage\":{\"total_tokens\":${i}00}"
    printf '{"job_id":"j%s","cell_id":"demo-3","role":"code","created_at":"2027-01-01T00:00:0%sZ"%s}' $i $i "$u" > .bee/mailbox/j$i/job.json
    printf '{"status":"blocked","summary":"x"}' > .bee/mailbox/j$i/result-1.json
  done
  bee cells rounds --id demo-3 | head -1
  bee cells rounds --id demo-3 --json | grep -E '"(tokens|jobs|token_jobs|runs)"'
done
```

### Output (one run in an empty directory)
```
######## old program
## 1 done round of a code-role job
exit=1 | bee herding run job-a: done (pane closed)
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
## 1 continue of it that times out
exit=1 | bee herding run job-a: timed_out_idle
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
  ledger job-a None
  ledger job-a done
  ledger job-a None
  ledger job-a timed_out_idle
  demo-1: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens absent, ledger_attempts 0
  1. 2027-01-01T12:36:22.239Z job-a round 1 role code done findings 0
  signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
## 2 done round of a test-role job
exit=1 | bee herding run job-t: done (pane closed)
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
## 2 continue of it that times out
exit=1 | bee herding run job-t: timed_out_idle
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
  ledger job-t None
  ledger job-t done
  ledger job-t None
  ledger job-t timed_out_idle
  demo-2: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens absent, ledger_attempts 0
  1. 2027-01-01T12:36:28.550Z job-t round 1 role test done findings 0
  signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
## 2 second continue, done (reuses round number 2)
exit=1 | bee herding run job-t: done (pane closed)
signal: enough_evidence — rounds 2; settle by the settle hint; the guard decides
  ledger job-t None
  ledger job-t done
  ledger job-t None
  ledger job-t timed_out_idle
  ledger job-t None
  ledger job-t done
  demo-2: runs 1, rounds 2, done 2, blocked 0, hard_failures 0, open 0, tokens absent, ledger_attempts 0
  1. 2027-01-01T12:36:28.550Z job-t round 1 role test done findings 0
  2. 2027-01-01T12:36:34.853Z job-t round 2 role test done findings 0
  signal: enough_evidence — rounds 2; settle by the settle hint; the guard decides
######## new program
## 1 done round of a code-role job
exit=1 | bee herding run job-a: done (pane closed)
(no signal line)
## 1 continue of it that times out
exit=1 | bee herding run job-a: timed_out_idle
(no signal line)
  ledger job-a None
  ledger job-a done
  ledger job-a None
  ledger job-a timed_out_idle
  demo-1: runs 1, rounds 2, done 1, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:36:35.388Z job-a round 1 role code done findings 0
  2. 2027-01-01T12:36:35.996Z job-a round 2 role code hard:timed_out_idle findings 0
  signal: none
## 2 done round of a test-role job
exit=1 | bee herding run job-t: done (pane closed)
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
## 2 continue of it that times out
exit=1 | bee herding run job-t: timed_out_idle
(no signal line)
  ledger job-t None
  ledger job-t done
  ledger job-t None
  ledger job-t timed_out_idle
  demo-2: runs 1, rounds 2, done 1, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:36:41.697Z job-t round 1 role test done findings 0
  2. 2027-01-01T12:36:42.305Z job-t round 2 role test hard:timed_out_idle findings 0
  signal: none
## 2 second continue, done (reuses round number 2)
exit=1 | bee herding run job-t: done (pane closed)
signal: enough_evidence — rounds 3; settle by the settle hint; the guard decides
  ledger job-t None
  ledger job-t done
  ledger job-t None
  ledger job-t timed_out_idle
  ledger job-t None
  ledger job-t done
  demo-2: runs 1, rounds 3, done 2, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:36:41.697Z job-t round 1 role test done findings 0
  2. 2027-01-01T12:36:42.305Z job-t round 2 role test hard:timed_out_idle findings 0
  3. 2027-01-01T12:36:48.046Z job-t round 3 role test done findings 0
  signal: enough_evidence — rounds 3; settle by the settle hint; the guard decides
######## token coverage: three made jobs, two with usage
## old
demo-3: runs 3, rounds 3, done 0, blocked 3, hard_failures 0, open 0, tokens 300, ledger_attempts 0
  "runs": 3,
  "tokens": 300,
## new
demo-3: runs 3, rounds 3, done 0, blocked 3, hard_failures 0, open 0, tokens 300 (2 of 3 jobs), ledger_attempts 0
  "runs": 3,
  "tokens": 300,
  "jobs": 3,
  "token_jobs": 2,
```

Left in place: /tmp/ax6-edit.py, /tmp/ax6-bin.A9YM, /tmp/ax6-fresh.oY3f.
