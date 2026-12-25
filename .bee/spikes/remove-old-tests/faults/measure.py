import concurrent.futures, hashlib, json, os, pathlib, re, shutil, subprocess, sys, threading, time
here = pathlib.Path(__file__).resolve().parent
top = here.parents[3]
sys.path[:0] = [str(here)]
from faults import FAULTS
import sync
REPO = pathlib.Path("/srv/ai-workspaces/goglbe/beehive")
LOG = top/".bee/tmp/rot-6/results.jsonl"
MEM = pathlib.Path("/tmp/rot-6")
CASES = ",".join(sorted(p.stem for p in (top/".bee/verify/core/cases").glob("K*-*")))
START = json.loads((top/".bee/tmp/rot-6/round-2.json").read_text())["entries"]
LIMIT = 27500
gate, talk = threading.Lock(), threading.Lock()
table = {f[0]: f for f in FAULTS}
env = {**os.environ, "CARGO_BUILD_JOBS": "4", "PATH": os.environ["CARGO_HOME"] + "/bin:" + os.environ["PATH"]}
bare = {k: v for k, v in env.items() if not k.startswith(("BEE_", "PASEO_", "CLAUDE")) and k != "AI_WORKSPACE_DIR"}
def sh(*a, **k): return subprocess.run([str(x) for x in a], capture_output=True, text=True, **k)
def say(m):
    with talk: print(time.strftime("%H:%M:%S"), m, flush=True)
def note(row):
    with talk, LOG.open("a") as f: f.write(json.dumps({"at": time.strftime("%H:%M:%S"), **row}) + "\n")
def count(*roots): return sum(len(d) + len(f) for r in roots for _, d, f in os.walk(r))
def guard():
    with gate:
        u = sh("btrfs", "filesystem", "usage", "/").stdout
        free, unit = re.search(r"Device unallocated:\s+([\d.]+)(\w+)", u).groups()
        meta = re.search(r"Metadata,\w+:.*\(([\d.]+)%\)", u)[1]
        shallow = sh("git", "-C", top, "rev-parse", "--is-shallow-repository").stdout.strip()
        main = int(sh("git", "-C", top, "rev-list", "--count", "main").stdout)
        made = count(top/".bee/tmp/rot-6", MEM) - START
        line = f"unallocated {free} {unit}, metadata {meta} %, shallow {shallow}, main {main}, new entries of this round {made}"
        ok = (unit == "TiB" or (unit == "GiB" and float(free) >= 8)) and float(meta) <= 85 and shallow == "false" and main >= 9360 and made < LIMIT
        return ok, line
def target(clone): return pathlib.Path(sh("bash", clone/"scripts/own-profile.sh", "--dir", env=env).stdout.strip())
def cargo(clone, *a, **k): return sh("bash", clone/"scripts/own-profile.sh", "cargo", *a[:1], "--release", "--manifest-path", clone/"packages/bee-rs/Cargo.toml", "-p", "bee", *a[1:], env=k.get("env", env))
