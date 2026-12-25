import concurrent.futures, os, sys, time
from measure import *
FULL = "all"
PROGRAMS = {
 "clean": [],
 "quiet": "A1 A2 D1 V1 V2 V3 M1 M3 M4 M5 F2 P2 P3 X1 T2 S1 S3 S4 S5 O1 O2 O3 O4 Q3".split(),
 "still": "W1 M2 P1 G2 G3 Q1 Q2 B2 G1".split(),
 "F1": ["F1"], "M2": ["M2"], "W1": ["W1"], "W2": ["W2"], "W3": ["W3"], "P1": ["P1"], "G2": ["G2"], "G3": ["G3"],
 "Q1": ["Q1"], "Q2": ["Q2"], "B2": ["B2"], "G1-C1": ["G1", "C1"], "S2-T1": ["S2", "T1"], "B1-C2": ["B1", "C2"],
}
def seed_one(clone, i):
    f = table[i]; path = clone/f[2]; text = path.read_text()
    assert text.count(f[3]) == 1, (i, text.count(f[3]))
    path.write_text(text.replace(f[3], f[4], 1))
def holds(clone, ids):
    changed = {str(table[i][2]) for i in ids}
    return sorted(sync.differs(clone)) == sorted(changed) and all(table[i][4] in (clone/table[i][2]).read_text() for i in ids)
def core(name, clone, bee, only):
    out = MEM/"out"/f"{name}-{only.replace(',', '+')}"
    want = ["--with-exceptions"] if only == FULL else ["--only", only]
    r = sh("bash", clone/".bee/verify/core/run-core", "--bee", bee, *want, "--out", out, env=env)
    if not (out/"latest").exists(): return {"exit": r.returncode, "said": (r.stdout + r.stderr)[-900:], "cases": {}, "entries": 0, "run": None}
    run = pathlib.Path((out/"latest").read_text().strip())
    rows = [json.loads(l) for l in (run/"results.jsonl").read_text().splitlines()] if (run/"results.jsonl").exists() else []
    got = {}
    for row in rows:
        checks = run/"cases"/row["case"]/"checks.jsonl"
        every = [json.loads(l) for l in checks.read_text().splitlines()] if checks.exists() else []
        bad = [c for c in every if not c.get("pass", True)]
        one = got.setdefault(row["case"], {"outcome": row["outcome"], "wrong": [f"{c.get('name')} | want {str(c.get('expected'))[:160]} | got {' '.join(str(c.get('actual')).split())[:260]}" for c in bad[:12]], "bad": len(bad), "checks": len(every), "actual": []})
        if row["outcome"] != "pass": one["outcome"] = row["outcome"]; one["actual"].append(" ".join(str(row.get("actual")).split())[:900])
    return {"exit": r.returncode, "said": (r.stdout + r.stderr)[-300:], "cases": got, "entries": count(run), "run": str(run)}
def program(tag, name, only):
    clone = sync.C[tag]; ids = PROGRAMS.get(name) or ([] if name == "clean" else name.split("+"))
    ok, line = guard(); say(f"[{tag}] {name} {line}")
    if not ok: return say("STOP: a limit is reached")
    left = sync.differs(clone)
    if left: return say(f"STOP: clone {tag} is not clean {left}")
    kept, t = {}, time.time()
    bee = MEM/"bin"/name/"bee"
    guests = [clone/".bee/verify/core/cases"/f.name for f in (here/"scenarios").glob(os.environ.get("GUESTS", "K9?-*.py"))] if only.startswith("K9") or os.environ.get("GUESTS") else []
    try:
        for f in guests: shutil.copy2(here/"scenarios"/f.name, f); f.chmod(0o755)
        for i in ids:
            path = clone/table[i][2]; kept.setdefault(path, path.read_text()); seed_one(clone, i)
        there = holds(clone, ids)
        if not there: return say(f"STOP: {name} does not hold its faults {sync.differs(clone)}")
        if not bee.exists():
            r = cargo(clone, "build")
            if r.returncode: note({"program": name, "step": "build", "error": r.stderr[-3000:]}); return say(f"{name} DID NOT BUILD {r.stderr[-1500:]}")
            bee.parent.mkdir(parents=True, exist_ok=True); shutil.copy2(target(clone)/"bee", bee)
        sha = hashlib.sha256(bee.read_bytes()).hexdigest()
        row = core(name, clone, bee, only)
        run = pathlib.Path(row["run"]) if row["run"] else None
        vendored = run/"project/.bee/bin/bee" if run else None
        same = bool(vendored and vendored.exists() and hashlib.sha256(vendored.read_bytes()).hexdigest() == sha)
        note({"program": name, "step": "core-2", "faults": ids, "only": only, "clone": tag, "sha256": sha, "the_project_holds_this_program": same, "the_clone_held_the_faults": there, **row})
        with talk:
            print(time.strftime("%H:%M:%S"), f"[{tag}] {name} {only} exit {row['exit']}, {row['entries']} entries, program {sha[:12]}, the project holds this program: {same}, {time.time() - t:.0f}s")
            for c, got in row["cases"].items():
                if got["outcome"] == "pass": print(f"   ok {c} {got['checks']}"); continue
                print(f"   {got['outcome']} {c} {got['bad']}/{got['checks']} {' // '.join(got['actual'])[:700]}")
                for w in got["wrong"]: print("      -", w.replace(row["run"] or "?", "<run>")[:300], flush=True)
            if not row["cases"]: print(row["said"], flush=True)
    finally:
        for path, text in kept.items(): path.write_text(text)
        for f in guests: f.unlink()
        say(f"[{tag}] {name} undone, differs from {sync.REV}: {sync.differs(clone)}, extra {sync.extra(clone)}")
if __name__ == "__main__":
    jobs = iter([n.split(":") for n in sys.argv[1:]])
    def worker(tag):
        while True:
            with gate: job = next(jobs, None)
            if job is None: return
            program(tag, *job)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for x in [pool.submit(worker, t) for t in os.environ.get("TAGS", "ab")]: x.result()
    say("limits " + guard()[1]); say("END")
