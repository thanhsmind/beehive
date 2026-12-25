import concurrent.futures, json, os, sys, time
from measure import *
BATCHES = {
 "b0": [],
 "b1": "M1 W1 P1 G1 O1 C1 A1 T1 B2".split(),
 "b2": "M3 W2 P2 S1 O2 C2 A2 T2 Q1".split(),
 "b3": "M4 W3 P3 S2 O3 V1 F1 Q3".split(),
 "b4": "M5 G2 S5 V2 F2 B1 Q2".split(),
 "b5": "M2 G3 S3 V3 O4".split(),
 "b6": "X1 S4 D1".split(),
}
def suite(clone, spec, fast):
    out = {}
    files = sorted({x[1:] for x in spec if x.startswith("@")})
    args = ["--bin", "bee"] + [w for f in files for w in ("--test", f)]
    r = cargo(clone, "test", "--no-run", *args, env=fast)
    if r.returncode: return None, r.stderr[-3000:]
    exe = {}
    for line in r.stderr.splitlines():
        got = re.search(r"Executable (?:unittests )?(\S+) \((.+)\)", line)
        if got: exe[pathlib.Path(got[1]).stem] = got[2]
    folder = clone/"packages/bee-rs/crates/bee"
    def run(x):
        binary, args = (exe[x[1:]], []) if x.startswith("@") else (exe["main"], [x])
        r = sh(binary, *args, env={**fast, "CARGO_MANIFEST_DIR": str(folder), "CARGO_BIN_EXE_bee": str(target(clone)/"bee")}, cwd=folder)
        text = r.stdout + "\n" + r.stderr
        failed = sorted(set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED", text, re.M)))
        why = {}
        for n in failed[:4]:
            got = re.search(r"---- " + re.escape(n) + r" stdout ----\n(.*?)(?=\n---- |\nfailures:)", text, re.S)
            if got: why[n] = " ".join(got[1].split())[:400]
        total = (list(re.finditer(r"^test result: \w+\. (\d+) passed; (\d+) failed", text, re.M)) or [None])[-1]
        return x, {"passed": int(total[1]) if total else None, "failed": failed, "why": why, "sha256": hashlib.sha256(open(binary, "rb").read()).hexdigest()[:16]}
    with concurrent.futures.ThreadPoolExecutor(3) as pool: out = dict(pool.map(run, sorted(set(spec))))
    return out, None
def batch(tag, name):
    clone = sync.C[tag]; ids = BATCHES.get(name) if name in BATCHES else name.split("+")
    ok, line = guard(); say(f"[{tag}] {name} {line}")
    left = sync.differs(clone)
    if left: return say(f"STOP: clone {tag} is not clean {left}")
    profile = "CARGO_PROFILE_" + target(clone).name.upper().replace("-", "_")
    fast = {**bare, "CARGO_BUILD_JOBS": "4", profile + "_OPT_LEVEL": "0", profile + "_DEBUG": "0", "RUST_TEST_THREADS": "5"}
    spec = [x for i in (ids or list(table)) for x in table[i][7].split(",")]
    if os.environ.get("ONLY"): spec = [x for x in os.environ["ONLY"].split(",")]
    kept, t = {}, time.time()
    try:
        for i in ids:
            path = clone/table[i][2]; kept.setdefault(path, path.read_text())
            path, text = seed_one(clone, i, len(kept))
        out, error = suite(clone, spec, fast)
        if error: note({"batch": name, "step": "old-tests", "error": error}); return say(f"[{tag}] {name} DID NOT BUILD {error[-1500:]}")
        program = target(clone)/"bee"
        ran = hashlib.sha256(program.read_bytes()).hexdigest()[:16] if program.exists() else None
        note({"batch": name, "step": "old-tests", "faults": ids, "program": ran, "clone": tag, "suites": out})
        say(f"[{tag}] {name} the integration tests start the program {ran}")
        for x, got in out.items():
            say(f"[{tag}] {name} {x}: {got['passed']} passed, {len(got['failed'])} failed " + "; ".join(n.split('::')[-1] for n in got["failed"][:14]))
    finally:
        for path, text in kept.items(): path.write_text(text)
    say(f"[{tag}] {name} undone, differs from {sync.REV}: {sync.differs(clone)}, {time.time() - t:.0f}s")
def seed_one(clone, i, _):
    f = table[i]; path = clone/f[2]; text = path.read_text()
    assert text.count(f[3]) == 1, (i, text.count(f[3]))
    new = text.replace(f[3], f[4], 1); path.write_text(new)
    import difflib
    diff = "".join(difflib.unified_diff(text.splitlines(True), new.splitlines(True), "a/" + f[2], "b/" + f[2]))
    (here/f"{i}.patch").write_text(diff)
    return path, text
if __name__ == "__main__":
    names = iter(sys.argv[1:])
    def worker(tag):
        while True:
            with gate: name = next(names, None)
            if name is None: return
            batch(tag, name)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for x in [pool.submit(worker, t) for t in os.environ.get("TAGS", "ab")]: x.result()
    say("limits " + guard()[1]); say("END")
