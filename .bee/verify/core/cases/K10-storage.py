#!/usr/bin/env python3
import datetime
import hashlib
import json
import os
import pathlib
import signal
import subprocess
import sys
import time
import traceback

sys.dont_write_bytecode = True

from K5_shared import Case, moved, put, tree

EXPECTED = (
    "two projects at the same time stay inside small limits, each end of a run gives its state, "
    "a preview and a refusal change no file, and repeated runs stop at the limit"
)
NEEDS_REMOVAL = {
    "a real removal leaves each file outside data/ with the same SHA-256": "tests/storage_contract.rs, ignored",
    "data/ is gone after a pass": "tests/storage_contract.rs, ignored",
    "data/ is gone 24 hours after a failure": "tests/storage_contract.rs, ignored",
    "a cache entry goes to make room for a new one": "tests/storage_cache.rs, ignored",
    "the oldest copy of a log goes when the host permits it": "tests/storage_logs.rs, ignored",
}
LIMIT = 2_000_000
SMALL = 600_000
T0 = datetime.datetime(2026, 1, 1, tzinfo=datetime.timezone.utc)
WRITE = """
import os, pathlib, sys, time
data = pathlib.Path(os.environ["BEE_RUN_DIR"])
size, count, pause = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
if len(sys.argv) > 4:
    mine, other = map(pathlib.Path, sys.argv[4:6])
    mine.write_text("here")
    end = time.monotonic() + 20
    while not other.exists():
        if time.monotonic() > end:
            sys.exit(9)
        time.sleep(0.01)
for number in range(count):
    (data / f"part-{number}").write_bytes(b"x" * size)
    time.sleep(pause)
"""
ESCAPE = """
import os, pathlib, subprocess, sys, time
child = subprocess.Popen(["sleep", "60"], start_new_session=True)
pathlib.Path(sys.argv[1]).write_text(str(child.pid))
data = pathlib.Path(os.environ["BEE_RUN_DIR"])
for number in range(400):
    (data / f"part-{number}").write_bytes(b"x" * 40000)
    time.sleep(0.02)
"""


class Storage(Case):
    def __init__(self):
        super().__init__(__file__, EXPECTED)
        self.claims = []
        self.second = self.work / "second"
        self.outside = self.work / "outside"
        self.config = self.work / "config"
        self.live = []
        self.numbers = {}

    def claim(self, name):
        self.claims.append({"claim": name, "state": "not run", "checks": 0, "wrong": 0})

    def check(self, label, holds, seen=""):
        now = self.claims[-1]
        now.update(checks=now["checks"] + 1, wrong=now["wrong"] + (not holds))
        now["state"] = "failed" if now["wrong"] else "passed"
        return super().check(label, holds, seen)

    def environment(self, extra=None):
        return super().environment({"BEEHIVE_CONFIG_DIR": str(self.config), "CLAUDECODE": "1", **(extra or {})})

    def finish(self, broken=None):
        for child in self.live:
            if child.poll() is None:
                child.kill()
        for name, where in NEEDS_REMOVAL.items():
            self.claims.append({"claim": name, "state": "not run", "reason": f"needs a real removal: {where}"})
        put(self.out / "numbers.json", json.dumps(self.numbers, indent=1))
        put(self.out / "claims.jsonl", "".join(json.dumps(row) + "\n" for row in self.claims))
        count = {state: sum(row["state"] == state for row in self.claims) for state in ("passed", "failed", "not run")}
        self.expected += f". Claims: {count['passed']} passed, {count['failed']} failed, {count['not run']} not run"
        self.expected += f" ({'; '.join(NEEDS_REMOVAL)})"
        return super().finish(broken)

    def outsiders(self):
        second = {f"second/{name}": value for name, value in tree(self.second, (".bee",)).items()}
        return {**second, **{f"outside/{name}": value for name, value in tree(self.outside).items()}}

    def storage(self, root, *args, clock=None, extra=None):
        extra = {**({"BEE_STORAGE_TEST_CLOCK": clock} if clock else {}), **(extra or {})}
        return self.bee(root, "storage", *args, extra=extra)

    def managed(self, root, feature, *command, keep=(), clock=None, extra=None):
        kept = [part for path in keep for part in ("--keep", path)]
        return self.storage(root, "run", "--feature", feature, *kept, "--json", "--", *command, clock=clock, extra=extra)

    def begin(self, root, feature, *command):
        log = (self.out / f"live-{feature}.txt").open("w", encoding="utf-8")
        child = subprocess.Popen(
            [str(part) for part in (self.program, "storage", "run", "--feature", feature, "--json", "--", *command)],
            cwd=root, env=self.environment(), stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
        )
        self.live.append(child)
        return child

    def status(self, root, clock=None):
        return self.need(self.storage(root, "status", "--json", clock=clock), "storage status").json()

    def rows(self, root, feature, clock=None):
        found = [row for row in self.status(root, clock)["features"] if row["feature"] == feature]
        return found[0]["runs"] if found else []

    def guard(self, command):
        event = {"hook_event_name": "PreToolUse", "cwd": str(self.second), "session_id": self.session,
                 "tool_name": "Bash", "tool_input": {"command": command}}
        return self.bee(self.second, "hook", "write-guard", stdin=json.dumps(event))

    def limits(self, root, **values):
        config = json.loads((root / ".bee/config.json").read_text(encoding="utf-8"))
        put(root / ".bee/config.json", json.dumps({**config, "storage": values}, indent=2))


def runs(root, feature):
    return sorted(path for path in (root / ".bee/test-runs" / feature).glob("*") if path.is_dir())


def runs_of_all(root):
    return sorted(path.parent for path in (root / ".bee/test-runs").glob("*/*/owner.json"))


def record(run):
    return json.loads((run / "state.json").read_text(encoding="utf-8"))


def charge(root):
    seen, total, count = set(), 0, 0
    for folder, names, files in os.walk(root):
        for path in [folder, *(os.path.join(folder, name) for name in [*files, *(n for n in names if os.path.islink(os.path.join(folder, n)))])]:
            info = os.lstat(path)
            blocks = 0 if (info.st_dev, info.st_ino) in seen else info.st_blocks * 512
            seen.add((info.st_dev, info.st_ino))
            total += max(blocks, 4096)
            count += 1
    return total, count


def later(hours):
    return (T0 + datetime.timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")


def wait_for(ready, what, seconds=20):
    end = time.monotonic() + seconds
    while not ready():
        if time.monotonic() > end:
            raise RuntimeError(f"no {what} after {seconds} seconds")
        time.sleep(0.02)


def alive(pid):
    try:
        return pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except FileNotFoundError:
        return False


def places(case):
    second = case.second
    case.config.mkdir()
    put(case.outside / "secret.txt", "outside")
    put(case.outside / "folder/deep.txt", "deep")
    case.need(case.run(["git", "init", "-q", "-b", "main", second], case.work), "make the second project")
    put(second / "README.md", "second\n")
    put(second / "packages/bee/VERSION", "1\n")
    put(second / "skills/bee-hive/SKILL.md", "hive\n")
    put(second / "expertise/a.md", "a\n")
    put(second / "docs/deep/page.md", "page\n")
    put(second / ".bee/config.json", "{}\n")
    put(second / ".bee/onboarding.json", "{}\n")
    put(second / ".bee/tmp/old.bin", b"o" * 900_000)
    put(second / ".gitignore", ".bee/tmp/\n.bee/logs/\n")
    case.commit(second, "seed")
    case.configure(lambda config: None)
    case.first = tree(case.outside)


def the_limits(case):
    case.claim("D1: the program holds the defaults and a config can only lower them")
    want = {"project_cache_bytes": 200_000_000, "machine_cache_bytes": 2_000_000_000, "test_data_bytes": 1_000_000_000,
            "log_bytes": 10_000_000, "log_copies": 2, "failed_run_hours": 24}
    case.same("the defaults with no config", case.status(case.root)["limits"], want)
    case.limits(case.root, test_data_bytes=9_000_000_000, log_copies=9, failed_run_hours=1)
    seen = case.status(case.root)
    case.same("a higher value has no effect", seen["limits"], want)
    for key in ("test_data_bytes", "log_copies", "failed_run_hours"):
        case.check(f"the status names {key}", any(f"storage.{key}" in line for line in seen["ignored"]), seen["ignored"])
    case.limits(case.root, test_data_bytes=LIMIT)
    case.same("a lower value counts", case.status(case.root)["limits"]["test_data_bytes"], LIMIT)
    case.limits(case.second, test_data_bytes=SMALL)
    case.claim("D7: old scratch data above the limit does not block a project")
    old = case.status(case.second)["scratch"]
    case.check("the first measurement is the baseline", old["baseline"] == old["charge"] > SMALL and old["state"] == "within", old)
    said = case.guard("echo x > .bee/tmp/new.txt")
    case.check("a write there passes", said.code == 0, said.short())


def both_at_once(case):
    case.claim("D4: two projects at the same time stop at their own limit")
    meet = case.work / "meet"
    meet.mkdir()
    first, second = meet / "first", meet / "second"
    children = {
        "first": case.begin(case.root, "k10-both", sys.executable, "-c", WRITE, 40000, 300, 0.02, first, second),
        "second": case.begin(case.second, "k10-both", sys.executable, "-c", WRITE, 40000, 300, 0.02, second, first),
        "small": case.begin(case.root, "k10-small", sys.executable, "-c", WRITE, 5000, 4, 0.2, meet / "small", second),
    }
    codes = {name: child.wait(60) for name, child in children.items()}
    case.same("each full run stops with 90, and a small run beside them passes", codes, {"first": 90, "second": 90, "small": 0})
    for name, root, limit in (("first", case.root, LIMIT), ("second", case.second, SMALL)):
        run = runs(root, "k10-both")[0]
        held, files = charge(run)
        case.numbers[f"both {name}"] = {"limit": limit, "charge": held, "entries": files, "asked": 12_000_000}
        case.check(f"{name}: the run stays near its limit", limit * 0.8 < held < limit * 1.3, f"{held} of {limit}")
        case.same(f"{name}: the record is no pass", record(run)["result"], "storage_limit")
        row = case.rows(root, "k10-both")[0]
        case.same(f"{name}: bee gives the charge that this case counts", row["usage"]["charge"], held)
        case.check(f"{name}: the status has four numbers", {"files", "logical_bytes", "physical_estimate", "freed"} <= row["usage"].keys(), row)
        mark = case.work / f"started-{name}"
        said = case.managed(root, "k10-both", "touch", mark)
        case.check(f"{name}: the next start is refused before the command", said.code == 90 and not mark.exists(), said.short())
        case.same(f"{name}: a refused start makes no run", len(runs(root, "k10-both")), 1)
        text = said.json()["error"]
        case.check(f"{name}: the refusal names the run and the command", run.name in text and f"bee storage clean --run {run.name} --apply" in text, text)
        case.same(f"{name}: a different feature still starts", case.managed(root, "k10-small", "true").code, 0)


def the_charge(case):
    case.claim("D2: small files and links count, and a process that leaves the group stops too")
    said = case.managed(case.second, "k10-empty", sys.executable, "-c", WRITE, 0, 400, 0.002)
    row = case.rows(case.second, "k10-empty")[0]["usage"]
    case.check("a tree of empty files reaches the limit", said.code == 90 and row["logical_bytes"] < 5000, f"{said.short()} {row}")
    links = "import os; os.chdir(os.environ['BEE_RUN_DIR']); open('a','wb').write(b'x'*300000); [os.link('a', f'l{n}') for n in range(40)]"
    said = case.managed(case.second, "k10-links", sys.executable, "-c", links)
    row = case.rows(case.second, "k10-links")[0]["usage"]
    held = charge(runs(case.second, "k10-links")[0])[0]
    case.check("the blocks of one inode count one time", said.code == 0 and row["charge"] == held < SMALL and held > 300_000 + 40 * 4096, f"{said.short()} {row}")
    note = case.work / "escaped"
    said = case.managed(case.root, "k10-escape", sys.executable, "-c", ESCAPE, note)
    pid = int(note.read_text())
    case.check("a stop ends the process in its own session", said.code == 90 and not alive(pid), f"{said.short()} pid {pid}")
    closed = runs(case.second, "k10-links")[0] / "data/closed"
    closed.mkdir()
    closed.chmod(0)
    row = case.rows(case.second, "k10-links")[0]["usage"]
    closed.chmod(0o755)
    case.check("an entry that bee cannot read is named", row["incomplete"] and "closed" in str(row["unreadable"]), row)


def the_folder(case):
    case.claim("D3: a run has its own folder, and a kept path or a feature name cannot leave it")
    show = ("import json, os, pathlib; d = pathlib.Path(os.environ['BEE_RUN_DIR']); (d / 'deep').mkdir(); (d / 'deep/k.txt').write_text('kept'); "
            "(d / 'env.json').write_text(json.dumps({**os.environ, 'real': os.path.realpath(os.environ['TMPDIR'])})); os.system('git init -q \"$BEE_RUN_DIR/r\"')")
    said = case.managed(case.root, "k10-folder", sys.executable, "-c", show, keep=["deep/k.txt"])
    run = runs(case.root, "k10-folder")[0]
    env = json.loads((run / "data/env.json").read_text())
    case.same("the command passes", said.code, 0)
    case.same("BEE_RUN_DIR is data/", env["BEE_RUN_DIR"], str(run / "data"))
    case.check("the temp folder is in data/", pathlib.Path(env["real"]).is_relative_to(run / "data"), env["real"])
    case.same("the template folder is empty", list(pathlib.Path(env["GIT_TEMPLATE_DIR"]).iterdir()), [])
    case.check("a new repository has no sample hook", (run / "data/r/.git/HEAD").exists() and not (run / "data/r/.git/hooks").exists())
    kept = [path.read_text() for path in (run / "kept").rglob("k.txt")]
    case.same("the kept file is in kept/", kept, ["kept"])
    case.check("the owner record and the lock are there", (run / "owner.json").exists() and (run / "alive.lock").exists())
    case.same("git does not see the run", case.git(case.root, "status", "--porcelain", "--", ".bee/test-runs"), "")
    before = runs_of_all(case.root)
    for path in ("/etc/hostname", "../owner.json", "a/../../owner.json"):
        said = case.managed(case.root, "k10-folder", "true", keep=[path])
        case.check(f"--keep {path} is refused", said.code != 0, said.short())
    for name in ("../k10", "a/b", "", ".hidden"):
        said = case.managed(case.root, name, "true")
        case.check(f"the feature name {name!r} is refused", said.code != 0, said.short())
    case.same("a refusal makes no run", runs_of_all(case.root), before)
    said = case.managed(case.root, "k10-folder", "sh", "-c", f'ln -s "{case.outside}" "$BEE_RUN_DIR/link"', keep=["link/secret.txt"])
    last = runs(case.root, "k10-folder")[-1]
    case.check("a kept path through a link is named", bool(said.json()["keep_problems"]), said.short())
    case.same("nothing from outside is in kept/", [path.name for path in (last / "kept").rglob("*")], [])


def ends(case):
    case.claim("D5: a pass, a failure, 24 hours, a crash, a signal and a live run each have their state")
    root = case.root
    lib = case.repo / ".bee/verify/core/lib.sh"
    fill = f'. "{lib}"; make_source "{case.second}" "$BEE_RUN_DIR/source" && ln -s "{case.outside}/folder" "$BEE_RUN_DIR/out" && exit 3'
    case.same("a failure keeps its exit code", case.managed(root, "k10-fail", "bash", "-c", fill, clock=later(0)).code, 3)
    case.same("a pass ends with 0", case.managed(root, "k10-pass", "sh", "-c", "echo x > $BEE_RUN_DIR/x").code, 0)
    failed, passed = runs(root, "k10-fail")[0], runs(root, "k10-pass")[0]
    linked = [path for path in (failed / "data").rglob("*") if path.is_symlink()]
    case.check("the failed run holds links to files and folders outside", len(linked) >= 4, linked)
    case.before = held = {**case.outsiders(), **tree(failed), **tree(passed)}

    def decision(run, *args, clock=None):
        said = case.storage(root, "clean", *args, "--json", clock=clock)
        return said, next(row for row in said.json()["runs"] if row["run_id"] == run.name)

    said, row = decision(failed, clock=later(23.9))
    case.same("before 24 hours: kept", (row["decision"], row["free_at"]), ("kept", "2026-01-02T00:00:00.000Z"))
    said, row = decision(failed, "--apply", clock=later(23.9))
    case.same("before 24 hours, --apply: kept", row["decision"], "kept")
    said, row = decision(failed, clock=later(24.1))
    case.same("after 24 hours: free, and it waits for the owner", row["decision"], "waits_for_owner")
    said, row = decision(failed, "--apply", clock=later(24.1))
    want = f"bee storage clean --run {failed.name} --apply"
    case.check("after 24 hours, --apply of an agent is refused with the command", said.code != 0 and row["decision"] == "waits_for_owner" and want in row["command"], said.short())
    said, row = decision(failed)
    case.check("the test clock is named", row["test_clock"], row)
    said, row = decision(passed)
    case.same("a pass is free at once and waits for the owner", row["decision"], "waits_for_owner")

    child = case.begin(root, "k10-live", "sh", "-c", "echo $$ > $BEE_RUN_DIR/pid; exec sleep 60")
    wait_for(lambda: list((root / ".bee/test-runs/k10-live").glob("*/data/pid")), "live run")
    run = runs(root, "k10-live")[0]
    wait_for(lambda: (run / "data/pid").read_text().strip(), "process id")
    pid = int((run / "data/pid").read_text())
    case.same("a live run is live", case.rows(root, "k10-live")[0]["state"], "live")
    said, row = decision(run, "--run", run.name, "--apply")
    case.check("a live run stays when it is named", said.code != 0 and row["decision"] == "kept" and row["kind"] == "live", said.short())
    child.kill()
    child.wait(20)
    case.same("bee is gone and its command lives: the run is live", case.rows(root, "k10-live")[0]["state"], "live")
    os.kill(pid, signal.SIGKILL)
    wait_for(lambda: not alive(pid), "end of the command")
    row = case.rows(root, "k10-live")[0]
    ended, free = (datetime.datetime.fromisoformat(row[key].replace("Z", "+00:00")) for key in ("ended_at", "free_at"))
    case.check("a crash is found, and its 24 hours start then", row["state"] == "crashed" and free - ended == datetime.timedelta(hours=24), row)
    case.same("a second look does not move the end", case.rows(root, "k10-live")[0]["ended_at"], row["ended_at"])

    child = case.begin(root, "k10-signal", "sh", "-c", "echo $$ > $BEE_RUN_DIR/pid; exec sleep 60")
    wait_for(lambda: any(path.read_text().strip() for path in (root / ".bee/test-runs/k10-signal").glob("*/data/pid")), "run to stop")
    pid = int((runs(root, "k10-signal")[0] / "data/pid").read_text())
    child.terminate()
    case.same("a signal gives 130", child.wait(20), 130)
    case.check("a signal ends the command too", not alive(pid), pid)
    said, row = decision(runs(root, "k10-signal")[0])
    case.same("a stopped run is kept for 24 hours", row["decision"], "kept")

    case.claim("D6 and D13: a preview, a refusal, a config and a variable change no file")
    case.limits(root, test_data_bytes=LIMIT, agent_reclaim=True)
    put(case.config / "config.json", json.dumps({"storage": {"agent_reclaim": True}}))
    for name in ("BEE_STORAGE_AGENT_RECLAIM", "BEE_AGENT_RECLAIM", "agent_reclaim"):
        said = case.storage(root, "clean", "--run", passed.name, "--apply", "--json", extra={name: "true"})
        case.check(f"{name}, the project and the user config give no right", said.code != 0 and said.json()["runs"][0]["decision"] == "waits_for_owner", said.short())
    seen = case.status(root)
    case.same("the host decides", (seen["may_remove"], seen["agent_reclaim"]["answer"]), (False, False))
    put(case.config / "config.json", "{}")
    case.limits(root, test_data_bytes=LIMIT)
    said = case.storage(case.second, "clean", "--run", failed.name, "--apply", "--json")
    case.check("a different repository does not know the run", said.code != 0 and said.json()["kind"] == "unknown_run", said.short())
    now = {**case.outsiders(), **tree(failed), **tree(passed)}
    case.check("the shared set is not empty", len(held) > 12, len(held))
    now.pop("state.json"), held.pop("state.json")
    case.same("each file, link target and kept file has the same SHA-256", moved(held, now), [])


def not_mine(case):
    case.claim("D6: what bee cannot explain stays and is named")
    root = case.root
    for name in ("k10-changed", "k10-absent", "k10-swapped"):
        case.need(case.managed(root, name, "sh", "-c", "echo x > $BEE_RUN_DIR/x"), f"run {name}")
    changed, absent, swapped = (runs(root, name)[0] for name in ("k10-changed", "k10-absent", "k10-swapped"))
    owner = json.loads((changed / "owner.json").read_text())
    put(changed / "owner.json", json.dumps({**owner, "repository": "/somewhere/else"}))
    (absent / "owner.json").rename(absent / "owner.aside")
    (swapped / "data").rename(swapped / "data-real")
    (swapped / "data").symlink_to(case.outside, target_is_directory=True)
    put(root / ".bee/test-runs/k10-stray/no-run/data/x.txt", "stray")
    before = {**case.outsiders(), **tree(root / ".bee/test-runs", ("audit.jsonl", "growth.json"))}
    stray = root / ".bee/test-runs/k10-stray/no-run"
    for run, kind in ((changed, "not_owner"), (absent, "not_owner"), (swapped, "link_refused"), (stray, "not_owner")):
        for apply in ((), ("--apply",)):
            said = case.storage(root, "clean", "--run", run.name, *apply, "--json")
            rows = said.json().get("runs", [])
            case.check(f"{run.parent.name} {' '.join(apply)}: bee offers no removal", [(row["decision"], row["kind"]) for row in rows] == [("kept", kind)], said.short())
        case.check(f"{run.parent.name}: bee names it", run.name in case.storage(root, "clean", "--json").out, run)
    after = {**case.outsiders(), **tree(root / ".bee/test-runs", ("audit.jsonl", "growth.json"))}
    case.same("each file is the same", moved(before, after), [])


def worktrees(case):
    case.claim("D4 and D6: all worktrees of a repository share one limit and one store")
    side = case.work / "side"
    case.git(case.second, "worktree", "add", "-q", side, "-b", "side")
    mark = case.work / "started-side"
    said = case.managed(side, "k10-both", "touch", mark)
    case.check("a full feature is full in a new worktree", said.code == 90 and not mark.exists(), said.short())
    said = case.managed(side, "k10-side", "true")
    case.same("a run of the worktree starts", said.code, 0)
    row = case.rows(case.second, "k10-side")
    case.check("the main checkout shows it", [pathlib.Path(r["checkout"]).resolve() for r in row] == [side.resolve()], row)


def the_cache(case):
    case.claim("D8: two cases that copy one shared sample do not change each other")
    root, builds = case.second, case.work / "builds"
    case.limits(root, test_data_bytes=SMALL, project_cache_bytes=400_000)

    def key(name):
        return f"{name}-{hashlib.sha256(name.encode()).hexdigest()}"

    def publish(name, size):
        script = f'echo {name} >> "{builds}"; mkdir "$BEE_CACHE_BUILD_DIR/in"; echo sample > "$BEE_CACHE_BUILD_DIR/in/a.txt"; head -c {size} /dev/zero > "$BEE_CACHE_BUILD_DIR/big"'
        return case.storage(root, "cache", "put", "--key", key(name), "--json", "--", "sh", "-c", script)

    for _ in range(2):
        case.need(publish("sample", 150_000), "publish the sample")
    case.same("two callers of one key get one build", builds.read_text().split(), ["sample"])
    listed = case.need(case.storage(root, "cache", "list", "--json"), "list the cache").json()
    home = next(path.parent.parent for path in case.config.rglob("a.txt"))
    first = tree(home)
    case.check("the entry is read-only", all(not int(value.split()[0], 8) & 0o222 for value in first.values()), first)
    case.same("the scope is the account", listed["scope"], "account")
    script = ('for n in one two; do "$1" storage cache path --key "$2" --copy $n || exit 5; done; '
              'echo one > "$BEE_RUN_DIR/one/in/a.txt"; echo new > "$BEE_RUN_DIR/one/in/new.txt"; "$1" storage cache path --key "$2" --copy two && exit 6; exit 0')
    said = case.managed(root, "k10-copies", "sh", "-c", script, "sh", case.program, key("sample"))
    data = runs(root, "k10-copies")[0] / "data"
    one, two = (tree(data / name) for name in ("one", "two"))
    bare = lambda found: {name: value.split()[-1] for name, value in found.items()}
    case.same("the copies are made, and a used name is refused", said.code, 0)
    case.same("case one has its change", moved(bare(first), bare(one)), ["in/a.txt", "in/new.txt"])
    case.same("case two has the sample", bare(two), bare(first))
    case.same("the shared entry is the same", tree(home), first)
    case.claim("D8: the cache stops at its limit and loses nothing")
    case.need(publish("second", 150_000), "publish a second entry")
    before = tree(home.parent)
    for name, size in (("third", 150_000), ("huge", 900_000)):
        said = publish(name, size)
        case.check(f"the {name} entry is refused", said.code != 0 and "storage_limit" in said.all, said.short())
    after = tree(home.parent)
    case.same("the entries that were there stay the same", {name: after.get(name) for name in before}, before)
    for bad in ("../up", "sample", "a/b-" + "0" * 64):
        said = case.storage(root, "cache", "put", "--key", bad, "--from", case.outside, "--json")
        case.check(f"the key {bad[:12]!r} is refused", said.code != 0, said.short())
    case.claim("D9: the status names the scope of the cache")
    shared = case.work / "shared-cache"
    shared.mkdir()
    for folder, want in ((shared, "machine"), (case.outside / "secret.txt", "degraded")):
        put(case.config / "config.json", json.dumps({"storage": {"cache_dir": str(folder)}}))
        seen = case.status(root)
        case.same(f"the scope {want}", seen["scope"], want)
    case.check("degraded gives its reason", bool(seen["degraded_reason"]), seen["degraded_reason"])
    put(case.config / "config.json", "{}")


def the_logs(case):
    case.claim("D10: a log turns at the limit, and no old copy is lost without a permission")
    root = case.second
    case.limits(root, test_data_bytes=SMALL, log_bytes=20_000)
    logs = root / ".bee/logs"
    log, record_file = logs / "hooks.jsonl", logs / "test-results.json"
    put(record_file, json.dumps({"k10": "r" * 30_000}))
    kept = record_file.read_bytes()
    bodies = []
    for number in (1, 2, 3):
        now = log.read_text() if log.exists() else ""
        put(log, now + "".join(json.dumps({"k10": number, "row": row, "pad": "p" * 80}) + "\n" for row in range(250)))
        bodies.append(log.read_bytes())
        case.bee(root, "hook", "write-guard", stdin="{not json")
        case.guard("ls")
    old = [logs / "hooks.jsonl.2", logs / "hooks.jsonl.1"]
    case.same("the two old copies have each byte", [hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None for path in old],
              [hashlib.sha256(body).hexdigest() for body in bodies[:2]])
    case.check("the third full log did not turn", log.read_bytes().startswith(bodies[2]), log.stat().st_size)
    case.same("there is no third copy", sorted(path.name for path in logs.glob("hooks.jsonl*")), ["hooks.jsonl", "hooks.jsonl.1", "hooks.jsonl.2"])
    seen = case.status(root)["logs"]
    case.check("the status names the log that waits", "hooks.jsonl" in str(seen) and "waits_for_owner" in str(seen), seen)
    said = case.storage(root, "clean", "--apply", "--json")
    case.check("an agent does not drop the copy", said.code != 0 and hashlib.sha256(old[0].read_bytes()).digest() == hashlib.sha256(bodies[0]).digest(), said.short())
    case.same("the test record never turns", (record_file.read_bytes(), list(logs.glob("test-results.json.*"))), (kept, []))


def scratch(case):
    case.claim("D7: growth above the limit stops new writes, and smaller data lowers the baseline")
    root, tmp = case.second, case.second / ".bee/tmp"
    case.limits(root, test_data_bytes=SMALL)
    start = case.status(root)["scratch"]
    put(tmp / "grown.bin", b"g" * 700_000)
    seen = case.status(root)["scratch"]
    case.check("the growth is above the limit", seen["state"] == "over" and seen["growth"] > SMALL and seen["baseline"] == start["baseline"], seen)
    said = case.guard("echo x > .bee/tmp/more.txt")
    case.check("a write there is refused with both commands", said.code == 2 and "bee storage status" in said.err and "bee storage run" in said.err, said.short())
    for command in ("cat .bee/tmp/old.bin", "rm .bee/tmp/grown.bin", "bee storage status", "ls", "echo x > docs/notes.txt"):
        said = case.guard(command)
        case.check(f"passes: {command}", said.code == 0, said.short())
    put(tmp / "grown.bin", b"")
    put(tmp / "old.bin", b"o" * 100_000)
    small = case.status(root)["scratch"]
    case.check("smaller data lowers the baseline", small["baseline"] == small["charge"] < start["baseline"], small)
    put(tmp / "old.bin", b"o" * 900_000)
    seen = case.status(root)["scratch"]
    case.check("the same data again is growth now", seen["baseline"] == small["baseline"] and seen["state"] == "over", seen)
    case.same("a write is refused again", case.guard("echo x > .bee/tmp/more.txt").code, 2)
    said = case.storage(root, "clean", "--new-baseline", "--apply", "--json")
    case.check("an agent cannot raise the baseline", said.code != 0 and "owner_only" in said.all, said.short())
    case.same("the baseline did not move", case.status(root)["scratch"]["baseline"], small["baseline"])
    stored = root / ".bee/test-runs/growth.json"
    body = stored.read_bytes()
    stored.rename(root / ".bee/test-runs/growth.aside")
    for turn in ("first", "second"):
        case.same(f"a lost baseline is named, {turn} look", case.status(root)["scratch"]["state"], "baseline_lost")
    put(stored, body)
    case.same("bee kept the scratch files", [(tmp / name).stat().st_size for name in ("old.bin", "grown.bin")], [900_000, 0])


def entry_points(case):
    case.claim("D12: bee test runs inside the limit, and a stop is red")
    root = case.second
    path = root / ".bee/config.json"

    def tested(command):
        put(path, json.dumps({"commands": {"test": [command]}, "storage": {"test_data_bytes": SMALL}}))
        said = case.bee(root, "test", "--json")
        return said, json.loads((root / ".bee/logs/test-results.json").read_text())

    said, kept = tested('test -d "$BEE_RUN_DIR" && echo x > "$BEE_RUN_DIR/x"')
    case.check("a small test is green", said.code == 0 and kept["green"] is True, said.short())
    case.same("it left one managed run", len(runs(root, "bee-test")), 1)
    fill = 'n=0; while [ $n -lt 60 ]; do head -c 40000 /dev/zero > "$BEE_RUN_DIR/p$n"; n=$((n+1)); sleep 0.02; done'
    for turn in ("a stop at the limit", "a refused start"):
        said, kept = tested(fill if turn.startswith("a stop") else "true")
        case.check(f"{turn} is red with 90", said.code == 90 and kept["green"] is False, said.short())
        case.check(f"{turn} names storage_limit", "storage_limit:" in json.dumps(kept), kept)
    case.claim("D12: a session start removes nothing where the host says no")
    before = tree(root / ".bee/test-runs", ("audit.jsonl", "growth.json"))
    rows = len((root / ".bee/test-runs/audit.jsonl").read_text().splitlines())
    event = {"hook_event_name": "SessionStart", "source": "startup", "session_id": case.session, "cwd": str(root)}
    began = time.monotonic()
    case.same("the session starts", case.bee(root, "hook", "session-init", stdin=json.dumps(event)).code, 0)
    case.numbers["session start seconds"] = round(time.monotonic() - began, 2)
    wait_for(lambda: len((root / ".bee/test-runs/audit.jsonl").read_text().splitlines()) > rows, "reclaim of the session start")
    time.sleep(0.5)
    now = tree(root / ".bee/test-runs", ("audit.jsonl", "growth.json"))
    case.same("each test file is the same", [name for name in moved(before, now) if not name.endswith("state.json")], [])


def ten_times(case):
    case.claim("D5 and D15: ten runs in one folder stop at the limit")
    root = case.root
    case.limits(root, test_data_bytes=400_000)
    seen = []
    for _ in range(10):
        code = case.managed(root, "k10-ten", "sh", "-c", 'head -c 50000 /dev/zero > "$BEE_RUN_DIR/x"').code
        held, count = charge(root / ".bee/test-runs/k10-ten")
        seen.append({"exit": code, "charge": held, "entries": count, "runs": len(runs(root, "k10-ten"))})
    case.numbers["ten runs"] = seen
    codes = [row["exit"] for row in seen]
    stop = codes.index(90) if 90 in codes else len(codes)
    case.check("some runs pass, and then none does", 0 < stop < 9 and codes == [0] * stop + [90] * (10 - stop), codes)
    case.check("the total stays below the limit and one more run", seen[-1]["charge"] < 400_000 + seen[0]["charge"], seen[-1])
    case.check("at most one run stops in the middle", seen[stop]["runs"] <= stop + 1, seen[stop])
    case.same("each later start adds nothing", seen[stop + 1:], [seen[stop]] * (9 - stop))


def the_verdict(case):
    case.claim("D14: a check that did not run is never a pass")
    lib = case.repo / ".bee/verify/core/lib.sh"

    def judged(name, plan, outcomes):
        folder = case.work / name
        put(folder / "plan.txt", "".join(f"{kind}\t{who}\t{why}\n" for kind, who, why in plan))
        for who, outcome in outcomes.items():
            row = {"case": who, "outcome": outcome, "expected": "e", "actual": "a", "evidence": "", "reproduce": "r"}
            put(folder / f"results/{who}.jsonl", json.dumps(row) + "\n")
            put(folder / f"results/{who}.exit", "0 1\n")
            put(folder / f"results/{who}.left", "")
        said = case.run(["bash", "-c", '. "$1"; judge_results "$2" "$3" "$3"', "bash", lib, sys.executable, folder], case.work)
        return said, [json.loads(line)["outcome"] for line in (folder / "results.jsonl").read_text().splitlines()]

    said, rows = judged("judge-left-out", [("case", "good", ""), ("exception", "apart", "why")], {"good": "pass"})
    case.same("a case that is left out is not run, and the code is not 0", (said.code, rows), (3, ["pass", "not-run"]))
    case.check("it counts them apart", "1 of 1 cases pass; 1 not run" in said.out, said.short())
    said, rows = judged("judge-not-run", [("case", "good", ""), ("case", "idle", "")], {"good": "pass", "idle": "not-run"})
    case.check("a case that says not-run does not pass", said.code == 1 and rows[1] != "pass" and "1 of 2 cases pass" in said.out, said.short())


def the_audit(case):
    case.claim("D6: the audit has each stop and each refusal, and no removal")
    for root in (case.root, case.second):
        rows = case.need(case.storage(root, "audit", "--json"), "read the audit").json()["rows"]
        kinds = {(row["action"], row["reason"]) for row in rows}
        case.check("a stop and both refusals are there", {("stopped", "storage_limit"), ("refused", "storage_limit"), ("refused", "waits_for_owner")} <= kinds, kinds)
        case.check("each row has its time and actor", all(row.get("time") and row.get("actor") for row in rows))
        case.same("no other action is there", {row["action"] for row in rows} - {"stopped", "refused", "baseline"}, set())
    lost = [run for root in (case.root, case.second) for run in runs_of_all(root) if not (run / "data").exists()]
    case.same("each run still has its data/", lost, [])
    case.same("the files outside are as they were at the start", moved(case.first, tree(case.outside)), [])
    total, count = charge(case.work)
    more, entries = charge(case.root / ".bee/test-runs")
    heads = [path for root in (case.work, case.root / ".bee/test-runs") for path in root.rglob("HEAD") if (path.parent / "objects").is_dir()]
    case.numbers["all of this case"] = {"charge": total + more, "entries": count + entries, "repositories": len(heads), "checks": case.checks}


def play(*parts):
    case = Storage()
    broken = None
    try:
        for part in parts:
            began = time.monotonic()
            part(case)
            print(f"{part.__name__} {time.monotonic() - began:.1f}s", flush=True)
    except Exception:
        traceback.print_exc()
        broken = traceback.format_exc().strip().splitlines()[-1]
    sys.exit(case.finish(broken))


play(
    places, the_limits, both_at_once, the_charge, the_folder, ends, not_mine, worktrees, the_cache, the_logs, scratch,
    entry_points, ten_times, the_verdict, the_audit,
)
