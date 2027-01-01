# ax-8: check of the two repairs, 2027-01-01

Program: this checkout at e1f964d71, last code commit 09fdedf75, sha256 5a3f50ee2ab3. The build found it already up to date.

## Verdict

| Point of ab9e54c6 | Result | Rests on |
|---|---|---|
| A continue round that times out after a done round counts one hard failure and prints no `enough_evidence` | holds | real run, on a test cell and on a code cell |
| A done run of a code cell prints no signal line; a done run of a test cell prints `enough_evidence` | holds | real run |
| `bee cells rounds` names its token coverage | holds | stored records: caf-2 shows 15 of 16 jobs |

- The counts of the four stored cells equal the table of ax-4.md.
- The four sentences that ax-4 named are corrected and true.
- One sentence of the rounds page is not true in one case. Six points of the waves page are not true; all six are older than ax-7.

## Real runs (the program against a fake Paseo command, in a temp project)

The run path, the ledger and the result reader are the real ones. The daemon and the worker are not.

`bash /tmp/ax8/real.sh`
```
### test cell, done
exit=1
  stdout| bee herding run j-t1: done (pane closed)
  stderr| <settle hint, two lines>
  stderr| signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
  signal lines: 1
### test cell, continue times out
exit=1
  stdout| bee herding run j-t1: timed_out_idle
  stderr| bee herding run: agent kept for inspection: paseo logs agent-1
  signal lines: 0
  t-1: runs 1, rounds 2, done 1, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:39:59.858Z j-t1 round 1 role test done findings 0
  2. 2027-01-01T12:40:00.467Z j-t1 round 2 role test hard:timed_out_idle findings 0
  signal: none
  ledger j-t1 2027-01-01T12:39:59.955224342+00:00 None
  ledger j-t1 2027-01-01T12:39:59.955224342+00:00 done
  ledger j-t1 2027-01-01T12:40:00.467248202+00:00 None
  ledger j-t1 2027-01-01T12:40:00.467248202+00:00 timed_out_idle
### code cell, done
exit=1
  stdout| bee herding run j-c1: done (pane closed)
  stderr| <settle hint, two lines>
  signal lines: 0
  c-1: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:40:06.164Z j-c1 round 1 role code done findings 0
  signal: none
  ledger j-c1 2027-01-01T12:40:06.261233470+00:00 None
  ledger j-c1 2027-01-01T12:40:06.261233470+00:00 done
### code cell, continue times out
exit=1
  stdout| bee herding run j-c1: timed_out_idle
  stderr| bee herding run: agent kept for inspection: paseo logs agent-1
  signal lines: 0
  c-1: runs 1, rounds 2, done 1, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:40:06.164Z j-c1 round 1 role code done findings 0
  2. 2027-01-01T12:40:06.790Z j-c1 round 2 role code hard:timed_out_idle findings 0
  signal: none
  ledger j-c1 2027-01-01T12:40:06.261233470+00:00 None
  ledger j-c1 2027-01-01T12:40:06.261233470+00:00 done
  ledger j-c1 2027-01-01T12:40:06.790966199+00:00 None
  ledger j-c1 2027-01-01T12:40:06.790966199+00:00 timed_out_idle
### test cell, done, run without --role
exit=1
  stdout| bee herding run j-t2: done (pane closed)
  stderr| <settle hint, two lines>
  signal lines: 0
  t-2: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
  1. 2027-01-01T12:40:12.489Z j-t2 round 1 role - done findings 0
  signal: none
  ledger j-t2 2027-01-01T12:40:12.585736272+00:00 None
  ledger j-t2 2027-01-01T12:40:12.585736272+00:00 done
```

- Both timed-out rounds show `hard_failures 1`, `signal: none` and no signal line.
- Exit 1 on a done run comes from the uncapped made cell, not from the signal.
- The role is the one of the run (`--role`), not of the cell. A test cell run by hand without `--role` prints no signal (last case). `bee dispatch prepare` always writes `--role`, so the normal path is not affected. The page does not say this.

A late result: I wrote `result-2.json` (status done, file time 12:41:14 UTC) into the timed-out round 2 of `j-t1`. The page calls this case "not exercised"; its claim holds, no second row appears:
```
t-1: runs 1, rounds 2, done 1, blocked 0, hard_failures 1, open 0, tokens absent (0 of 1 jobs), ledger_attempts 0
1. 2027-01-01T12:39:59.858Z j-t1 round 1 role test done findings 0
2. 2027-01-01T12:40:00.467Z j-t1 round 2 role test hard:timed_out_idle findings 0
signal: none
```

## Replay on stored records (no run was started)

Verify line of the cell, exit 0 (rows and signal left out):
```
bash scripts/own-profile.sh cargo run --release --manifest-path packages/bee-rs/Cargo.toml --bin bee -- cells rounds --id caf-2 --json
"runs": 16, "rounds": 16, "done": 1, "blocked": 14, "hard_failures": 0, "open": 1,
"tokens": 20937291, "jobs": 16, "token_jobs": 15, "ledger_attempts": 0
```

`bee cells rounds --id <cell>` for each cell, count line and signal line:
```
caf-2: runs 16, rounds 16, done 1, blocked 14, hard_failures 0, open 1, tokens 20937291 (15 of 16 jobs), ledger_attempts 0
signal: enough_evidence — rounds 16; settle by the settle hint; the guard decides
snav-6: runs 18, rounds 18, done 15, blocked 3, hard_failures 0, open 0, tokens 68587031 (18 of 18 jobs), ledger_attempts 0
signal: enough_evidence — rounds 18; settle by the settle hint; the guard decides
cni-2: runs 7, rounds 7, done 4, blocked 3, hard_failures 0, open 0, tokens 14583156 (7 of 7 jobs), ledger_attempts 0
signal: enough_evidence — rounds 7; settle by the settle hint; the guard decides
hatonce-3: runs 4, rounds 4, done 1, blocked 3, hard_failures 0, open 0, tokens 11551240 (4 of 4 jobs), ledger_attempts 3
signal: enough_evidence — rounds 4; settle by the settle hint; the guard decides
```

I compared the full output with the output stored in ax-4.md. There are two differences, and the repair explains both:

1. Each count line now has the token coverage.
2. Row 8 of caf-2, the open round, has the time 22:59:26.323 and not 22:59:25.787. A round with no result now takes its ledger time. Its place is the same.

## The two pages against the code

### cell-rounds-and-the-next-step-signal.md

Not true in one case:

1. "Rows are ordered by the modification time of each result file; a round with no result uses its ledger dispatch time". A hard failure that has a late result file also uses the ledger dispatch time. In the case above the file time is 12:41:14 and the row time is 12:40:00 (`read_rows` in `rounds.rs`). The effect is small: a hard failure never counts in a streak.

The corrected sentences are true:

| Sentence | Check |
|---|---|
| 495 jobs, 494 on Paseo and one on claude-session | my count, cut a few minutes later: 497 jobs, 496 and one; 1,258 open rows against 1,255 |
| 8 of 15 done rounds of snav-6 rejected a cell, 7 accepted | I read the 15 summaries: 8 and 7 |
| open rows only for Paseo and claude-session runs | read from the code: the pane paths call `record_outcome` too; release 2.144.0 not run again |
| only a token with a slash or backslash is dropped as a path | `content_words` in `rounds.rs` |

### waves-and-occupancy.md

The sentence that ax-7 changed is true: each run path that writes an opening row writes the completion row when it ends, with no return between the two.

These sentences are not true. ax-7 did not write them and was not asked to repair them:

1. "A wave is recorded twice. The first record is written when its workers are dispatched ..." and, in the Data Dictionary, "written at the moment of the spawn rather than at the end". True for `bee herding run` only. `bee herding wave` writes one row, after the wave ends, with no evidence (`run_wave_and_record` in `wave.rs`). The page itself also says "exactly ONE ledger row".
2. The list of buckets, and "A worker that fails does not stop the others". The bucket `resolution_failed` is missing. One target that does not resolve stops the whole wave before any send (`run_wave` in `choreography.rs`).
3. "`true` for `send_failed` and `flipped_before_send`" and "`false` for `refused_preflight`". `resolution_failed` is also `true`, and the real name of the last one is `unsafe_at_preflight` (`outcome_retryable` in `wave.rs`).
4. "By marking dead panes as `interrupted`, the sweep ensures dead workers ... do not leak into active occupancy counts." The count never reads the mark. A dead worker is left out because its pane is not in the live list (`live_worker_count` in `wave_ledger.rs`).
5. "bee never caps here, so the cap comes from whoever closes the cell during the run." The child `bee herding run` caps the cell itself when the result has a valid proof and the commit is there (`try_cap_finished_cell` in `run.rs`).
6. Pointers: "the ledger's read and write sides are in ... `wave.rs`". They are in `herding/wave_ledger.rs`, which is not in the anchors.

Two sentences are incomplete. The orphan sweep finds a Paseo job by `paseo_agent_id`, not by `pane_id`. `--explain` also prints an `effort` check.

I did not check the history of older decisions or the live Linux run that this page tells about.

### CONTEXT.md

The Facts list still says "All 494 jobs of the window ran on Paseo" and that snav-6 "rejected a new cell each time". The Amendments part below it corrects both, so the file holds both versions.

## Judge record

```json ax-6
{"schema":"judge-verdict/1","verdict":"PASS","checks":[{"id":"continue-timeout-is-one-hard-failure","status":"PASS","evidence":"real run j-t1 and j-c1: continue ends timed_out_idle, hard_failures 1, signal none, 0 signal lines"},{"id":"done-code-cell-prints-no-signal","status":"PASS","evidence":"real run j-c1: done, 0 signal lines; j-t1 of role test: done, enough_evidence"},{"id":"token-sum-names-its-jobs","status":"PASS","evidence":"cells rounds --id caf-2: tokens 20937291 (15 of 16 jobs), JSON jobs 16 and token_jobs 15"}],"failure_signature":null,"fixability":"automatic","confidence":"high"}
```

ax-7 is a writer cell, so it gets no record. Its first truth holds. Its second, "the page matches the code after ax-6", holds except for the one sentence named above.

## Other check

`cargo test -p bee --test repository_text_rules`, with this report in the tree: 17 passed, 0 failed.

## Not done

- `bee test --affected`: the brief allows this executor only two other bee commands, so its result is unverified.
- The full suite, as ordered.
- A real Paseo daemon, and the pane and claude-session paths, were not run.

## Scripts

`/tmp/ax8/fake-paseo`
```bash
#!/usr/bin/env bash
mode=$(cat "$HOME/mode")
case "$1" in
  --version) echo 0.12.0 ;;
  run|send)
    brief=$(printf '%s\n' "$@" | grep -oE '/[^ "`'"'"']*brief-[0-9]+\.txt' | head -1)
    n=${brief##*brief-}; n=${n%.txt}; d=${brief%/*}
    if [ "$mode" != silent ]; then
      printf '{"status":"%s","summary":"the check ran","files_changed":[],"proof":"x"}' "$mode" > "$d/r.tmp"
      mv "$d/r.tmp" "$d/result-$n.json"
    fi
    echo '{"agentId":"agent-1"}' ;;
  inspect) echo '{"Status":"idle"}' ;;
  agent|wait) sleep 1; echo '{"status":"timeout"}' ;;
  ls|workspace) echo '[]' ;;
  *) echo '{}' ;;
esac
```

`/tmp/ax8/real.sh`
```bash
set -u
P=$(mktemp -d /tmp/ax8/real.XXXX); H=$P/home; mkdir -p $H $P/.bee/cells; cd $P; git init -q
printf '{"herding":{"transport":"paseo","paseo":{"command":"/tmp/ax8/fake-paseo"},"agents":{"fk":{"paseo":{"provider":"claude"}}}}}' > .bee/config.json
cell(){ printf '{"id":"%s","feature":"demo","title":"t","lane":"small","role":"%s","status":"open","deps":[],"files":[],"trace":{}}' $1 $2 > .bee/cells/$1.json; }
bee(){ env -i HOME=$H PATH="$PATH" timeout 120 /tmp/ax8/bee "$@"; }
go(){ echo "### $1"; echo $2 > $H/mode; c=$3; shift 3
  bee herding run --cell-id $c --main-root $P --task demo --idle-timeout 4 "$@" > out 2> err; echo "exit=$?"
  sed 's/^/  stdout| /' out; cut -c1-200 err | sed 's/^/  stderr| /'; echo "  signal lines: $(cat out err | grep -c '^signal:')"; }
show(){ bee cells rounds --id $1 | sed 's/^/  /'
  python3 -I -c 'import json,sys
for l in open(".bee/wave-ledger.jsonl"):
  r=json.loads(l)
  if r["wave_id"] in sys.argv[1:]: print("  ledger",r["wave_id"],r["started_at"],r["workers"][0].get("outcome"))' $2; }
new="--agent fk --cwd $P"
cell t-1 test; cell c-1 code; cell t-2 test
go "test cell, done" done t-1 --role test --job-id j-t1 $new
go "test cell, continue times out" silent t-1 --role test --continue j-t1; show t-1 j-t1
go "code cell, done" done c-1 --role code --job-id j-c1 $new; show c-1 j-c1
go "code cell, continue times out" silent c-1 --role code --continue j-c1; show c-1 j-c1
go "test cell, done, run without --role" done t-2 --job-id j-t2 $new; show t-2 j-t2
```
