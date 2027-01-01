# ax-4: independent check of the run records and the signal, 2027-01-01

Program: built one time from wt/adaptive-execution at 8785240d4, sha256 2d75234b3c02. The cases and my own counter (`count.py`) were written from CONTEXT.md and plan.md before I read `rounds.rs`.

## Verdict

| Cell | Result | Rests on |
|---|---|---|
| ax-1 | holds | real runs: one open row and one completion row per round, on done, blocked, timeout and continue; a dry run writes none. The claude-session path was read, not run |
| ax-2 | holds | the counts of five stored cells equal mine; the signal follows the contract; the replay changed no file |
| ax-3 | holds | the line prints after a run; `adaptive.signal` `off` removes it; no trial row with the key absent |
| ax-5 | four sentences are not true | see "The concept page" |

The code does what the contracts say. The contracts themselves let the signal mislead in the cases below. The worst one is `enough_evidence`: it reads the word `done`, not whether the tester accepted the work.

## Replay on stored records (no run was started)

Mine / program. My counts come from `job.json` and `result-<n>.json` of each job folder, tokens summed once per job.

| Cell | Runs | Rounds | Done | Blocked | Hard failures | Open | Tokens | Ledger attempts | Signal now |
|---|---|---|---|---|---|---|---|---|---|
| caf-2 | 16 / 16 | 16 / 16 | 1 / 1 | 14 / 14 | 0 / 0 | 1 / 1 | 20937291 / 20937291 | 0 / 0 | enough_evidence |
| snav-6 | 18 / 18 | 18 / 18 | 15 / 15 | 3 / 3 | 0 / 0 | 0 / 0 | 68587031 / 68587031 | 0 / 0 | enough_evidence |
| cni-2 | 7 / 7 | 7 / 7 | 4 / 4 | 3 / 3 | 0 / 0 | 0 / 0 | 14583156 / 14583156 | 0 / 0 | enough_evidence |
| hatonce-3 | 4 / 4 | 4 / 4 | 1 / 1 | 3 / 3 | 0 / 0 | 0 / 0 | 11551240 / 11551240 | 3 / 3 | enough_evidence |
| slp-3 (one done run) | 1 / 1 | 1 / 1 | 1 / 1 | 0 / 0 | 0 / 0 | 0 / 0 | 1733549 / 1733549 | 0 / 0 | enough_evidence |

The token sum of caf-2 covers 15 of its 16 jobs: the open job (round 8) has no usage record. The output does not say so.

### Signal after each round

How I cut the rows: for each cell, an empty temp project got the cell file, the wave ledger and then the job folders one by one in row order, with their file times kept. The same program ran after each folder.

| Cell | Signal by round | Matrix |
|---|---|---|
| caf-2 | 1 none; 2-3 same_cause; 4-15 stalled; 16 enough_evidence | pass |
| snav-6 | 1 none; 2 progress; 3 enough_evidence; 4 none; 5-18 enough_evidence | stated below |
| cni-2 | 1 none; 2-3 same_cause; 4-7 enough_evidence | stated below |
| hatonce-3 | 1 none; 2 same_cause; 3 progress; 4 enough_evidence | pass, never stalled |
| slp-3 | 1 enough_evidence | none set |

### Where the signal is wrong or silent

1. **snav-6, rounds 3 and 10 to 16: wrong.** The signal is `enough_evidence`, "settle by the settle hint", on eight rounds whose summary rejects something (round 3: "REJECTED: references gives empty/complete"; rounds 10 to 16 each reject one to three cells). The other seven done rounds (5 to 9, 17, 18) accept.
2. **snav-6, round 4: silent.** The round is the third rejection as `blocked`, but round 3 was `done`, so the streak starts again at 1 and the signal is `none`.
3. **cni-2, rounds 2 and 3: wrong.** `same_cause` rests on one phrase, "real swelsp answers". That phrase is from a check that passed. Faults fell from nine to three to one, so `progress` was the right word. The printed phrase does let a reader see this.
4. **caf-2, rounds 12 and 15: right word, wrong reason.** Every shared phrase is report wording. "wrong changed sentence" comes from "No wrong changed sentence found": `no` is a stop word, so a passed check reads as a repeated fault. "product code changed" comes from "no product code changed". In the other rounds from 2 on, a phrase of the real cause ("still count removed") or of the same file is also shared.
5. **A done code run: early.** slp-3 is a code cell. Its first done run reads `enough_evidence` before any tester ran. The contract asks for this; the name says more than the record shows.
6. **A continue round that times out: wrong.** Seen in the real runs below.

CONTEXT.md says hatonce-3 does not repeat. It does one time: round 2 shares "live texts still" with round 1, and that is a fair `same_cause`.

### The replay changed nothing

`find .bee -type f` with size, time and inode of each of the 13,701 files of the control root, and `git status --porcelain -- .bee`, were equal before and after the ten calls (12:23:44 to 12:23:45 UTC).

## Real runs (the program against a fake Paseo command, in a temp project)

The fake is a shell script set as `herding.paseo.command`. The run path, the ledger and the result reader are the real ones; the daemon and the worker are not.

| Run | Ledger before | While it runs | After | Signal line after the run |
|---|---|---|---|---|
| done | no row | `None` | `None`, `done` | enough_evidence |
| blocked | no row | `None` | `None`, `blocked` | none |
| continue, blocked | 2 rows | adds `None` | adds `blocked`; the cell shows 1 run, 2 rounds | same_cause |
| continue after done, times out | 2 rows | adds `None` | adds `timed_out_idle` | **enough_evidence** |
| times out | no row | `None` | `None`, `timed_out_idle`; the cell shows 1 hard failure, 0 blocked | none |
| dry run | no row | no row | no row | none |
| blocked, `adaptive.signal` `off`, trial `on` | no row | `None` | `None`, `blocked` | no line |
| blocked, fourth of the streak, keys absent | no row | `None` | `None`, `blocked` | stalled, and judge the lane upward |

- **The timed-out continue round** is in the ledger but in no count: the cell shows 1 round and 0 hard failures, and the run that just failed prints "enough_evidence, settle". The contract says one row per job and round, and also takes the ledger label only for a run with no result file, so the two sentences pull apart here.
- No `adaptive-trial` row was written. With the signal off, `bee cells rounds` still prints its signal line; D6 does not settle that.
- In a first pass the continue round ended `spawn_failed`, because my fake said the agent was still running. I repaired the fake and ran all again; the output below is the second pass.
- A real daemon: the control ledger holds one run of the fixed program with `None` then `done` (job-1798805570434-6138-1, from ax-1). The later jobs of this feature have open rows only.

## The concept page

`docs/knowledge/areas/bee-herding/cell-rounds-and-the-next-step-signal.md`, sentences that are not true:

1. "all 494 jobs of that window ran on Paseo": I count 495 jobs up to the same minute, 494 on Paseo and one on claude-session (job-1797999549434-166992-1). CONTEXT.md has the same figure.
2. "`snav-6` ended most rounds `done` while each one rejected a new cell": of 15 done rounds, 8 rejected and 7 accepted. CONTEXT.md has the same claim.
3. "A release built without the change keeps writing open rows only": true for Paseo and claude-session only. The pane paths already closed their rows.
4. A phrase has "paths ... dropped": only a word that holds a slash is dropped. A bare file name stays as words; caf-2 rounds 11 and 13 share "projections activation md" and "injected context md".

The page is right that a continue round with no result gives no row. It does not say that such a run then prints the signal of the earlier round.

## Checks

| Check | Result |
|---|---|
| verify line of the cell | exit 0, same bytes as the replay |
| `repository_text_rules` (ax-2 reported it red) | 17 passed |
| `verb_doctrine_home`, `skill_command_refs`, `pointer_integrity`, `knowledge_ratchet`, `critical_signatures`, `test_impact_map` | 43 passed |
| clippy `-D warnings` | exit 0 |
| `cargo test --bin bee -- herding::` | 0 tests exist, so it proves nothing |

Not done:

- `bee test --affected` was not run: the brief allows this executor only two bee commands. I ran the contract tests above in its place, so its own result is unverified.
- The claude-session path was not run.
- The full suite was not run, as ordered.

## Commands and output

Temp files stay in /tmp/ax4-scripts, /tmp/ax4-out, /tmp/ax4-cut.* and /tmp/ax4-real.*.
One label of the real-run script and of its output was reworded here after the run ("rounds verb with the switch off"), because the text rule of the repository reads the old label as a command.

### Build and replay
```
bash scripts/own-profile.sh cargo build --release --manifest-path packages/bee-rs/Cargo.toml --bin bee
bash /tmp/ax4-scripts/replay.sh

caf-2 exit=0
snav-6 exit=0
cni-2 exit=0
hatonce-3 exit=0
slp-3 exit=0
Cell "no-such-cell" not found and no job names it.
unknown exit=1
  13701 /tmp/ax4-out/list.before
  13701 /tmp/ax4-out/list.after
--- listing diff
same
--- status diff
same
```
```bash
set -u
C=/srv/ai-workspaces/goglbe/beehive; B=/tmp/ax4-scripts/bee; O=/tmp/ax4-out; mkdir -p $O
list(){ (cd $C && find .bee -type f -printf '%p %s %T@ %i\n' | sort); }
cd /srv/ai-workspaces/goglbe/beehive/.claude/worktrees/adaptive-execution
git -C $C status --porcelain -- .bee > $O/status.before; list > $O/list.before; date -u +%T.%N
for c in caf-2 snav-6 cni-2 hatonce-3 slp-3; do $B cells rounds --id $c --json > $O/$c.json 2> $O/$c.err; echo "$c exit=$?"; $B cells rounds --id $c > $O/$c.txt 2>&1; done
$B cells rounds --id no-such-cell; echo "unknown exit=$?"
date -u +%T.%N; list > $O/list.after; git -C $C status --porcelain -- .bee > $O/status.after
wc -l $O/list.before $O/list.after; echo "--- listing diff"; diff $O/list.before $O/list.after && echo same; echo "--- status diff"; diff $O/status.before $O/status.after && echo same
```

`bee cells rounds --id caf-2` (the `--json` call gave the same counts):
```
control plane: /srv/ai-workspaces/goglbe/beehive
caf-2: runs 16, rounds 16, done 1, blocked 14, hard_failures 0, open 1, tokens 20937291, ledger_attempts 0
1. 2026-12-25T22:19:52.236Z job-1798237027795-8914-1 round 1 role test blocked findings 1
2. 2026-12-25T22:36:51.287Z job-1798237988106-12666-1 round 1 role test blocked findings 2
3. 2026-12-25T22:41:17.382Z job-1798238327202-29335-1 round 1 role test blocked findings 5
4. 2026-12-25T22:45:50.989Z job-1798238608088-42590-1 round 1 role test blocked findings 0
5. 2026-12-25T22:49:43.908Z job-1798238837048-56974-1 round 1 role test blocked findings 1
6. 2026-12-25T22:53:23.062Z job-1798239027491-71225-1 round 1 role test blocked findings 1
7. 2026-12-25T22:57:52.565Z job-1798239317374-85465-1 round 1 role test blocked findings 2
8. 2026-12-25T22:59:25.787Z job-1798239565569-99872-1 round 1 role test open findings 0
9. 2026-12-25T23:04:40.284Z job-1798239679306-125466-1 round 1 role test blocked findings 2
10. 2026-12-25T23:08:22.519Z job-1798239959567-133051-1 round 1 role test blocked findings 1
11. 2026-12-25T23:11:58.412Z job-1798240165511-149739-1 round 1 role test blocked findings 2
12. 2026-12-25T23:15:07.149Z job-1798240349798-163591-1 round 1 role test blocked findings 2
13. 2026-12-25T23:18:22.501Z job-1798240587835-177755-1 round 1 role test blocked findings 3
14. 2026-12-25T23:22:20.708Z job-1798240782094-192637-1 round 1 role test blocked findings 0
15. 2026-12-25T23:27:11.544Z job-1798241082357-207269-1 round 1 role test blocked findings 3
16. 2026-12-25T23:31:30.268Z job-1798241284981-223607-1 round 1 role test done findings 6
signal: enough_evidence — rounds 16; settle by the settle hint; the guard decides
```

`bee cells rounds --id snav-6` (the `--json` call gave the same counts):
```
control plane: /srv/ai-workspaces/goglbe/beehive
snav-6: runs 18, rounds 18, done 15, blocked 3, hard_failures 0, open 0, tokens 68587031, ledger_attempts 0
1. 2026-12-26T07:30:37.628Z job-1798268669720-99711-1 round 1 role test blocked findings 7
2. 2026-12-26T08:42:40.545Z job-1798271594181-209737-1 round 1 role test blocked findings 2
3. 2026-12-26T09:41:10.876Z job-1798277071153-248559-1 round 1 role test done findings 4
4. 2026-12-26T19:51:54.495Z job-1798313752118-583732-1 round 1 role test blocked findings 4
5. 2026-12-26T19:57:07.543Z job-1798314871391-591479-1 round 1 role test done findings 3
6. 2026-12-26T20:29:02.465Z job-1798316668324-596251-1 round 1 role test done findings 4
7. 2026-12-26T20:55:59.949Z job-1798318210047-601104-1 round 1 role test done findings 6
8. 2026-12-26T21:40:19.392Z job-1798320744381-603711-1 round 1 role test done findings 7
9. 2026-12-26T22:18:40.491Z job-1798323077413-608811-1 round 1 role test done findings 6
10. 2026-12-27T00:24:01.374Z job-1798330119771-627324-1 round 1 role test done findings 6
11. 2026-12-27T01:07:02.307Z job-1798332199171-631473-1 round 1 role test done findings 8
12. 2026-12-27T01:59:49.935Z job-1798334604037-637715-1 round 1 role test done findings 9
13. 2026-12-27T02:31:46.201Z job-1798337927541-641798-1 round 1 role test done findings 6
14. 2026-12-27T03:07:09.093Z job-1798340124396-848214-1 round 1 role test done findings 6
15. 2026-12-27T03:50:50.489Z job-1798342642437-852875-1 round 1 role test done findings 7
16. 2026-12-27T04:21:04.843Z job-1798344844418-869628-1 round 1 role test done findings 3
17. 2026-12-27T04:31:06.743Z job-1798345643018-873444-1 round 1 role test done findings 0
18. 2026-12-27T11:19:38.019Z job-1798370182296-14347-1 round 1 role test done findings 3
signal: enough_evidence — rounds 18; settle by the settle hint; the guard decides
```

`bee cells rounds --id cni-2` (the `--json` call gave the same counts):
```
control plane: /srv/ai-workspaces/goglbe/beehive
cni-2: runs 7, rounds 7, done 4, blocked 3, hard_failures 0, open 0, tokens 14583156, ledger_attempts 0
1. 2026-12-26T10:35:50.370Z job-1798280393005-15497-1 round 1 role test blocked findings 4
2. 2026-12-26T11:04:14.554Z job-1798282504572-17447-1 round 1 role test blocked findings 2
3. 2026-12-26T11:17:31.367Z job-1798283264224-18626-1 round 1 role test blocked findings 3
4. 2026-12-26T11:26:19.534Z job-1798284051820-21892-1 round 1 role test done findings 2
5. 2026-12-26T12:00:52.756Z job-1798285953038-84600-1 round 1 role test done findings 2
6. 2026-12-26T12:28:45.788Z job-1798287814099-124745-1 round 1 role test done findings 2
7. 2026-12-26T12:45:30.135Z job-1798288767754-125724-1 round 1 role test done findings 3
signal: enough_evidence — rounds 7; settle by the settle hint; the guard decides
```

`bee cells rounds --id hatonce-3` (the `--json` call gave the same counts):
```
control plane: /srv/ai-workspaces/goglbe/beehive
hatonce-3: runs 4, rounds 4, done 1, blocked 3, hard_failures 0, open 0, tokens 11551240, ledger_attempts 3
1. 2026-12-31T12:26:06.353Z job-1798719493644-3429-1 round 1 role test blocked findings 1
2. 2026-12-31T12:39:06.138Z job-1798720463461-21688-1 round 1 role test blocked findings 0
3. 2026-12-31T12:48:25.371Z job-1798721031300-30874-1 round 1 role test blocked findings 0
4. 2026-12-31T13:01:10.831Z job-1798721870443-53392-1 round 1 role test done findings 1
signal: enough_evidence — rounds 4; settle by the settle hint; the guard decides
```

`bee cells rounds --id slp-3` (the `--json` call gave the same counts):
```
control plane: /srv/ai-workspaces/goglbe/beehive
slp-3: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens 1733549, ledger_attempts 0
1. 2027-01-01T10:54:07.672Z job-1798800582887-11642-1 round 1 role code done findings 2
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
```

### My own counts
`python3 -I /tmp/ax4-scripts/count.py caf-2 snav-6 cni-2 hatonce-3 slp-3`, count lines only (hatonce-3 and caf-2 are archived; their lane and attempts come from `.bee/cells/archive/`: high-risk with 3 attempts, small with 0):
```
caf-2     runs 16 rounds 16 done 1 blocked 14 question 0 noresult 1 tokens 20937291 from 15 jobs
snav-6    runs 18 rounds 18 done 15 blocked 3 question 0 noresult 0 tokens 68587031 from 18 jobs
cni-2     runs 7 rounds 7 done 4 blocked 3 question 0 noresult 0 tokens 14583156 from 7 jobs
hatonce-3 runs 4 rounds 4 done 1 blocked 3 question 0 noresult 0 tokens 11551240 from 4 jobs
slp-3     runs 1 rounds 1 done 1 blocked 0 question 0 noresult 0 tokens 1733549 from 1 jobs
```
```python
import json,glob,os,sys
R='/srv/ai-workspaces/goglbe/beehive/.bee/'
led={}
for l in open(R+'wave-ledger.jsonl'):
    try: r=json.loads(l)
    except Exception: continue
    for k in {r.get('wave_id'),*(w.get('job_id') for w in r.get('workers',[]) if isinstance(w,dict))}:
        if k: led.setdefault(k,[]).append(r)
want=sys.argv[1:]
jobs={}
for p in glob.glob(R+'mailbox/*/job.json'):
    try: j=json.load(open(p))
    except Exception as e: print('bad',p,e); continue
    jobs.setdefault(j.get('cell_id'),[]).append((j.get('created_at') or '',p,j))
if not want:
    for c,v in jobs.items():
        if c and len(v)==1:
            rs=glob.glob(os.path.dirname(v[0][1])+'/result-*.json')
            if len(rs)==1 and json.load(open(rs[0])).get('status')=='done': print(c,v[0][0])
    sys.exit()
for c in want:
    print('##',c); n=dict(runs=0,rounds=0,done=0,blocked=0,question=0,noresult=0); t=0; seen=0
    for ts,p,j in sorted(jobs.get(c,[])):
        d=os.path.dirname(p); n['runs']+=1
        tok=(j.get('usage') or {}).get('total_tokens');
        if tok is not None: t+=tok; seen+=1
        rs=sorted(glob.glob(d+'/result-*.json'),key=lambda x:int(x.rsplit('-',1)[1][:-5]))
        briefs=len(glob.glob(d+'/brief-*.txt'))
        if not rs:
            n['noresult']+=1; n['rounds']+=1
            o=[ [w.get('outcome') for w in r.get('workers',[])] for r in led.get(os.path.basename(d),[])]
            print(' ',os.path.basename(d),j.get('role'),ts,'NO RESULT ledger',o,'briefs',briefs,'tok',tok,sorted(os.listdir(d)))
        for r in rs:
            x=json.load(open(r)); s=x.get('status'); n['rounds']+=1; n[s]=n.get(s,0)+1
            print(' ',os.path.basename(r),os.path.basename(d),j.get('role'),ts,s,'found',len(x.get('found') or []),'briefs',briefs,'tok',tok,'|',(x.get('summary') or '')[:170])
    print('  COUNT',n,'tokens',t if seen else None,'from',seen,'jobs')
    cp=R+'cells/'+c+'.json'
    if os.path.exists(cp):
        k=json.load(open(cp)); print('  cell lane',k.get('lane'),'role',k.get('role'),'status',k.get('status'),'attempts',len((k.get('trace') or {}).get('attempts') or []))
```

### Cuts
`bash /tmp/ax4-scripts/cut.sh <cells>`. caf-2 and hatonce-3 ran a second time with their archived cell file, so that the lane is known; only that pass is shown for them. `<step>` stands for the next-step text.
```
/tmp/ax4-cut.vFXJ
## caf-2
after 1: signal: none
after 2: signal: same_cause — rounds 1, 2; shared phrases "still count removed", "product code changed", "code changed commit"; <step>
after 3: signal: same_cause — rounds 1, 2, 3; shared phrases "still count removed", "product code changed", "places still count"; <step>
after 4: signal: stalled — rounds 1, 2, 3, 4; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 5: signal: stalled — rounds 1, 2, 3, 4, 5; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 6: signal: stalled — rounds 1, 2, 3, 4, 5, 6; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 7: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 8: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 9: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 10: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10; shared phrases "still count removed", "product code changed", "places still count"; <step> + judge lane upward
after 11: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11; shared phrases "product code changed", "still count removed", "count removed test"; <step> + judge lane upward
after 12: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12; shared phrases "product code changed", "blocked wrong changed", "wrong changed sentence"; <step> + judge lane upward
after 13: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13; shared phrases "still says new", "token economy injected", "economy injected context"; <step> + judge lane upward
after 14: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14; shared phrases "product code changed", "still count removed", "count removed test"; <step> + judge lane upward
after 15: signal: stalled — rounds 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15; shared phrases "blocked wrong changed", "wrong changed sentence"; <step> + judge lane upward
after 16: signal: enough_evidence — rounds 16; <step>
## hatonce-3
after 1: signal: none
after 2: signal: same_cause — rounds 1, 2; shared phrases "live texts still"; <step>
after 3: signal: progress — rounds 1, 2, 3; <step>
after 4: signal: enough_evidence — rounds 4; <step>
## snav-6
after 1: signal: none
after 2: signal: progress — rounds 1, 2; <step>
after 3: signal: enough_evidence — rounds 3; <step>
after 4: signal: none
after 5: signal: enough_evidence — rounds 5; <step>
after 6: signal: enough_evidence — rounds 6; <step>
after 7: signal: enough_evidence — rounds 7; <step>
after 8: signal: enough_evidence — rounds 8; <step>
after 9: signal: enough_evidence — rounds 9; <step>
after 10: signal: enough_evidence — rounds 10; <step>
after 11: signal: enough_evidence — rounds 11; <step>
after 12: signal: enough_evidence — rounds 12; <step>
after 13: signal: enough_evidence — rounds 13; <step>
after 14: signal: enough_evidence — rounds 14; <step>
after 15: signal: enough_evidence — rounds 15; <step>
after 16: signal: enough_evidence — rounds 16; <step>
after 17: signal: enough_evidence — rounds 17; <step>
after 18: signal: enough_evidence — rounds 18; <step>
## cni-2
after 1: signal: none
after 2: signal: same_cause — rounds 1, 2; shared phrases "real swelsp answers"; <step>
after 3: signal: same_cause — rounds 1, 2, 3; shared phrases "real swelsp answers"; <step>
after 4: signal: enough_evidence — rounds 4; <step>
after 5: signal: enough_evidence — rounds 5; <step>
after 6: signal: enough_evidence — rounds 6; <step>
after 7: signal: enough_evidence — rounds 7; <step>
## slp-3
after 1: signal: enough_evidence — rounds 1; <step>
```
```bash
set -u
C=/srv/ai-workspaces/goglbe/beehive; B=/tmp/ax4-scripts/bee; T=$(mktemp -d /tmp/ax4-cut.XXXX); echo "$T"
for c in "$@"; do
  D=$T/$c; mkdir -p $D/.bee/cells $D/.bee/mailbox; git -C $D init -q; echo '{}' > $D/.bee/config.json
  P=$(find $C/.bee/cells -name "$c.json"); mkdir -p $D/$(dirname ${P#$C/}); cp -p $P $D/${P#$C/}
  cp -p $C/.bee/wave-ledger.jsonl $D/.bee/; echo "## $c"; cd $D; n=0
  for j in $(python3 -I -c 'import json,sys; [print(r["job_id"]) for r in json.load(open(sys.argv[1]))["rows"]]' /tmp/ax4-out/$c.json); do
    n=$((n+1)); cp -a $C/.bee/mailbox/$j $D/.bee/mailbox/
    echo "after $n: $($B cells rounds --id $c | grep -E '^signal' || echo '(no signal line)')"
  done
done
```

### Real runs
`bash /tmp/ax4-scripts/real.sh`
```
dir /tmp/ax4-real.QsYZ
### done run
  before start:
   ledger rows of j-done 0
  while it runs:
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 [None]
   ledger rows of j-done 1
  exit=1
  after:
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 [None]
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 ['done']
   ledger rows of j-done 2
  stdout| bee herding run j-done: done (pane closed)
  stderr| bee herding run: worker reported success for cell "demo-1" without capping it — the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing
  stderr| only after a check ran and passed: `bee cells finish --id demo-1 --from-job j-done --proof-result <the result that the check showed> --no-mistakes`
  stderr| signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
### blocked run
  before start:
   ledger rows of j-block 0
  while it runs:
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 [None]
   ledger rows of j-block 1
  exit=1
  after:
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 [None]
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 ['blocked']
   ledger rows of j-block 2
  stdout| bee herding run j-block: blocked (pane closed)
### continue round
  before start:
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 [None]
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 ['blocked']
   ledger rows of j-block 2
  while it runs:
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 [None]
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 ['blocked']
   ledger: j-block 2027-01-01T12:25:26.451562479+00:00 [None]
   ledger rows of j-block 3
  exit=1
  after:
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 [None]
   ledger: j-block 2027-01-01T12:25:22.102850504+00:00 ['blocked']
   ledger: j-block 2027-01-01T12:25:26.451562479+00:00 [None]
   ledger: j-block 2027-01-01T12:25:26.451562479+00:00 ['blocked']
   ledger rows of j-block 4
  stdout| bee herding run j-block: blocked (pane closed)
  stderr| signal: same_cause — rounds 1, 2; shared phrases "guard refuses writes"; if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files
### continue round that times out
  before start:
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 [None]
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 ['done']
   ledger rows of j-done 2
  while it runs:
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 [None]
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 ['done']
   ledger: j-done 2027-01-01T12:25:29.800038078+00:00 [None]
   ledger rows of j-done 3
  exit=1
  after:
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 [None]
   ledger: j-done 2027-01-01T12:25:18.755265511+00:00 ['done']
   ledger: j-done 2027-01-01T12:25:29.800038078+00:00 [None]
   ledger: j-done 2027-01-01T12:25:29.800038078+00:00 ['timed_out_idle']
   ledger rows of j-done 4
  stdout| bee herding run j-done: timed_out_idle
  stderr| bee herding run: agent kept for inspection: paseo logs fake-agent-1
  stderr| signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
### timeout run
  before start:
   ledger rows of j-idle 0
  while it runs:
   ledger: j-idle 2027-01-01T12:25:33.148418748+00:00 [None]
   ledger rows of j-idle 1
  exit=1
  after:
   ledger: j-idle 2027-01-01T12:25:33.148418748+00:00 [None]
   ledger: j-idle 2027-01-01T12:25:33.148418748+00:00 ['timed_out_idle']
   ledger rows of j-idle 2
  stdout| bee herding run j-idle: timed_out_idle
  stderr| bee herding run: agent kept for inspection: paseo logs fake-agent-1
### dry run
  before start:
   ledger rows of j-dry 0
  while it runs:
   ledger rows of j-dry 0
  exit=0
  after:
   ledger rows of j-dry 0
  stdout| bee herding run j-dry: dry_run
demo-1: runs 1, rounds 1, done 1, blocked 0, hard_failures 0, open 0, tokens absent, ledger_attempts 0
1. 2027-01-01T12:25:21.709Z j-done round 1 role - done findings 0
signal: enough_evidence — rounds 1; settle by the settle hint; the guard decides
demo-2: runs 1, rounds 2, done 0, blocked 2, hard_failures 0, open 0, tokens absent, ledger_attempts 0
1. 2027-01-01T12:25:25.057Z j-block round 1 role - blocked findings 0
2. 2027-01-01T12:25:29.405Z j-block round 2 role - blocked findings 0
signal: same_cause — rounds 1, 2; shared phrases "guard refuses writes"; if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files
demo-3: runs 1, rounds 1, done 0, blocked 0, hard_failures 1, open 0, tokens absent, ledger_attempts 0
1. 2027-01-01T12:25:33.045Z j-idle round 1 role - hard:timed_out_idle findings 0
signal: none
### switch: demo-2 continues its blocked streak with adaptive.signal off and model_trial on
### blocked, signal off
  before start:
   ledger rows of j-off 0
  while it runs:
   ledger: j-off 2027-01-01T12:25:38.563818304+00:00 [None]
   ledger rows of j-off 1
  exit=1
  after:
   ledger: j-off 2027-01-01T12:25:38.563818304+00:00 [None]
   ledger: j-off 2027-01-01T12:25:38.563818304+00:00 ['blocked']
   ledger rows of j-off 2
  stdout| bee herding run j-off: blocked (pane closed)
signal lines on stdout and stderr: 0
rounds verb with the switch off:
signal: same_cause — rounds 1, 2, 3; shared phrases "guard refuses writes"; if the phrases name one cause, ask the checker for every place and the search that finds them, and repair them in one cell inside its files
### blocked 4, default config
  before start:
   ledger rows of j-on 0
  while it runs:
   ledger: j-on 2027-01-01T12:25:41.931115190+00:00 [None]
   ledger rows of j-on 1
  exit=1
  after:
   ledger: j-on 2027-01-01T12:25:41.931115190+00:00 [None]
   ledger: j-on 2027-01-01T12:25:41.931115190+00:00 ['blocked']
   ledger rows of j-on 2
  stdout| bee herding run j-on: blocked (pane closed)
  stderr| signal: stalled — rounds 1, 2, 3, 4; shared phrases "guard refuses writes"; change the method, split the cell again or take it to the owner; also judge the lane again upward with bee route --set
adaptive-trial rows: 0
fake paseo calls:       7 agent       5 archive      16 inspect       2 logs       6 ls       5 run       2 send       7 --version
```
```bash
set -u
T=$(mktemp -d /tmp/ax4-real.XXXX); echo "dir $T"; P=$T/proj; B=/tmp/ax4-scripts/bee
mkdir -p $P/.bee/cells $T/home; cd $P; git init -q; git -c user.name=t -c user.email=t@t commit -q --allow-empty -m init
cat > $T/paseo <<F
#!/usr/bin/env bash
echo "\$1" >> $T/calls
case "\$1" in
 --version) echo 0.12.0;;
 run|send)
   if [ "\$1" = run ]; then for a in "\$@"; do case "\$a" in bee_job=*) echo "\${a#bee_job=}" > $T/job;; esac; done; fi
   j=\$(cat $T/job); mode=\$(cat $T/mode); n=\$(ls $P/.bee/mailbox/\$j/brief-*.txt | wc -l)
   if [ "\$mode" != silent ]; then
     (sleep 3; cd $P/.bee/mailbox/\$j; printf '{"status":"%s","summary":"the guard refuses writes","files_changed":[],"proof":"x"}' "\$mode" > r.tmp; mv r.tmp result-\$n.json) >/dev/null 2>&1 &
   fi
   echo '{"agentId":"fake-agent-1"}';;
 inspect) j=\$(cat $T/job); d=$P/.bee/mailbox/\$j
   if [ "\$(cat $T/mode)" = silent ] || [ "\$(ls \$d/brief-*.txt | wc -l)" = "\$(ls \$d/result-*.json 2>/dev/null | wc -l)" ]; then echo '{"Status":"idle"}'; else echo '{"Status":"running"}'; fi;;
 wait) sleep 1; if [ "\$(cat $T/mode)" = silent ]; then echo '{"status":"idle"}'; else echo '{"status":"timeout"}'; fi;;
 ls|workspace) echo '[]';;
 *) echo '{}';;
esac
F
chmod +x $T/paseo
conf(){ python3 -I -c 'import json,sys; json.dump({"herding":{"transport":"paseo","paseo":{"command":sys.argv[1]},"agents":{"fake":{"paseo":{"provider":"codex"}}}},"adaptive":json.loads(sys.argv[2])},open(".bee/config.json","w"))' $T/paseo "$1"; }
cell(){ printf '{"id":"%s","feature":"demo","title":"t","lane":"small","role":"code","status":"open","deps":[],"files":[],"trace":{}}' $1 > .bee/cells/$1.json; }
led(){ python3 -I -c '
import json,sys,os
p=".bee/wave-ledger.jsonl"
rows=[json.loads(l) for l in open(p)] if os.path.exists(p) else []
for r in rows:
    if r["wave_id"]==sys.argv[1]: print("   ledger:",r["wave_id"],r.get("started_at"),[w.get("outcome") for w in r["workers"]])
print("   ledger rows of",sys.argv[1],sum(r["wave_id"]==sys.argv[1] for r in rows))' $1; }
E1="env -i HOME=$T/home PATH=$PATH"
run(){ echo "### $1"; shift; J=$1; shift
  echo "  before start:"; led $J
  $E1 timeout 120 $B herding run "$@" --main-root $P > $T/out 2> $T/err & pid=$!
  sleep 2; echo "  while it runs:"; led $J; wait $pid; echo "  exit=$?"; echo "  after:"; led $J
  sed 's/^/  stdout| /' $T/out; sed 's/^/  stderr| /' $T/err | cut -c1-400; }
base="--agent fake --cwd $P --task demo"
conf '{}'; cell demo-1; cell demo-2; cell demo-3; cell demo-4; cell demo-5
echo done > $T/mode;    run "done run" j-done --job-id j-done --cell-id demo-1 $base
echo blocked > $T/mode; run "blocked run" j-block --job-id j-block --cell-id demo-2 $base
sleep 1; run "continue round" j-block --continue j-block --cell-id demo-2 --task again
echo silent > $T/mode; run "continue round that times out" j-done --continue j-done --cell-id demo-1 --idle-timeout 3 --task again
echo silent > $T/mode;  run "timeout run" j-idle --job-id j-idle --cell-id demo-3 --idle-timeout 3 $base
echo done > $T/mode;    run "dry run" j-dry --job-id j-dry --cell-id demo-4 --dry-run $base
for c in demo-1 demo-2 demo-3; do $E1 $B cells rounds --id $c; done
echo "### switch: demo-2 continues its blocked streak with adaptive.signal off and model_trial on"
conf '{"signal":"off","model_trial":"on"}'; echo blocked > $T/mode
run "blocked, signal off" j-off --job-id j-off --cell-id demo-2 $base
echo "signal lines on stdout and stderr: $(cat $T/out $T/err | grep -c 'signal:')"
echo "rounds verb with the switch off:"; $E1 $B cells rounds --id demo-2 | tail -1
conf '{}'; run "blocked 4, default config" j-on --job-id j-on --cell-id demo-2 $base
echo "adaptive-trial rows: $(cat .bee/logs/dispatch.jsonl 2>/dev/null | grep -c adaptive-trial)"
echo "fake paseo calls: $(sort $T/calls | uniq -c | tr '\n' ' ')"
```
