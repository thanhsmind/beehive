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
