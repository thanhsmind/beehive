import datetime
import hashlib
import json
import pathlib
import shutil
import subprocess
import time

HERE = pathlib.Path(__file__).resolve().parent
LIB = HERE.parent / "lib.sh"
SAMPLE = HERE.parent / "sample"
CRITERIA = {
    "AC-01": ("After a user resumes an interrupted task, the task has exactly one result", "resume-once"),
    "AC-02": ("After a user resumes an interrupted task, the task ends", "resume-finishes"),
}


class NotRun(Exception):
    pass


def dig(value, *path):
    for step in path:
        if isinstance(value, dict):
            value = value.get(step)
        elif isinstance(value, list) and isinstance(step, int) and step < len(value):
            value = value[step]
        else:
            return None
    return value


def rows(path):
    return path.read_text().splitlines() if path.exists() else []


class Result:
    def __init__(self, exit_code, out, err):
        self.exit = exit_code
        self.out = out
        self.text = out + "\n" + err
        try:
            self.json = json.loads(out)
        except ValueError:
            self.json = {}

    def __getitem__(self, key):
        return dig(self.json, key)

    def has_reason(self, reason):
        return reason in (self["reasons"] or [])

    def criteria(self):
        return {row.get("criterion_id"): row.get("outcome") for row in self["criteria"] or []}

    def case(self, name):
        for row in self["criteria"] or []:
            for case in row.get("cases") or []:
                if case.get("case") == name:
                    return case
        return {}


class Sandbox:
    def __init__(self, run, repo, bee, old_bee):
        self.run = pathlib.Path(run)
        self.repo = pathlib.Path(repo)
        self.bee = bee
        self.old_bee = old_bee
        self.project = self.run / "project"
        self.store = self.project / ".bee"
        self.gh = self.run / "gh" / "runs"
        self.builds = dict(line.split("\t") for line in rows(self.run / "builds.tsv"))
        self.ticks = 0
        self.folder = None
        self.steps = 0

    def open_case(self, name):
        self.folder = self.run / "cases" / name
        self.folder.mkdir(parents=True)
        self.steps = 0

    def record(self, command, cwd):
        self.steps += 1
        done = subprocess.run([str(part) for part in command], cwd=cwd, capture_output=True, text=True, errors="replace")
        with open(self.folder / "transcript.txt", "a") as out:
            out.write(f"[{self.steps}] {cwd}$ {' '.join(str(part) for part in command)}\n{done.stdout}")
            out.write(f"--- stderr\n{done.stderr}--- exit {done.returncode}\n\n")
        return Result(done.returncode, done.stdout, done.stderr)

    def cli(self, *args, cwd=None, bee=None):
        return self.record([bee or self.bee, *args], cwd or self.project)

    def need(self, result, what):
        if result.exit != 0:
            raise NotRun(f"{what} failed with exit {result.exit}: {result.text.strip()[:400]}")
        return result

    def shell(self, function, *args):
        done = self.need(self.record(["bash", "-c", '. "$0"; "$@"', LIB, function, *args], self.run), function)
        return done.out.strip()

    def stamp(self):
        self.ticks += 1
        moment = datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(seconds=self.ticks)
        return moment.strftime("%Y-%m-%dT%H:%M:%SZ")

    def write(self, name, value):
        path = self.folder / f"{self.steps + 1:03d}-{name}.json"
        path.write_text(json.dumps(value, indent=1) + "\n")
        return path

    def mode(self, word):
        self.need(self.cli("config", "set", "--key", "acceptance.mode", "--value", word, "--json"), f"acceptance.mode {word}")

    def ci(self, sha, conclusion):
        path = self.gh / f"{sha}.json"
        if conclusion is None:
            path.write_text("[]\n")
            return
        pending = conclusion == "pending"
        path.write_text(json.dumps([{
            "name": "CI", "headSha": sha, "databaseId": 1000 + self.ticks, "event": "push",
            "status": "in_progress" if pending else "completed", "conclusion": "" if pending else conclusion,
        }]) + "\n")

    def plan(self, request, script="resume.sh", feature="taskrun", texts=None):
        texts = texts or {}
        return {
            "schema": "bee-acceptance-plan/1", "request_id": request, "project": "sample", "goal_id": "g-resume",
            "task_id": f"t-{request}", "feature": feature, "profile": "code",
            "goal": "A user can resume an interrupted task and gets one result", "author": "verifier-1",
            "criteria": [
                {"criterion_id": key, "text": texts.get(key, text), "required": True, "evidence_kind": "e2e", "cases": [case]}
                for key, (text, case) in CRITERIA.items()
            ],
            "harness": ["journeys"],
            "journeys": [{"id": "J1", "command": f"bash journeys/{script}", "covers": list(CRITERIA), "timeout_secs": 120}],
            "ci": {"required": True, "checks": ["CI"]},
            "uat_required": True,
            "e2e_not_applicable": None,
            "rollout": {
                "off_switch": "bee config set --key acceptance.mode --value off", "metric": "false accepts",
                "alert": "one proved wrong verdict", "owner": "sample owner", "recovery": "turn off, then revoke the verdict",
            },
        }

    def lock(self, plan, *flags):
        return self.cli("verdict", "plan", "lock", "--file", self.write("plan", plan), *flags, "--json")

    def submit(self, request, sha):
        return self.cli("verdict", "submit", "--request-id", request, "--revision", sha, "--worker", "worker-1", "--json")

    def go(self, request):
        return self.cli("verdict", "run", "--request-id", request, "--json")

    def decide(self, request, event=None):
        extra = ["--event-id", event] if event else []
        return self.cli("verdict", "decide", "--request-id", request, *extra, "--json")

    def show(self, request):
        return self.cli("verdict", "show", "--request-id", request, "--json")

    def report(self, request):
        return self.cli("verdict", "report", "--request-id", request)

    def revoke(self, request, sha, reason):
        return self.cli("verdict", "revoke", "--request-id", request, "--revision", sha, "--reason", reason, "--by", "sample owner", "--json")

    def ready(self, request, sha, ci="success", **plan):
        self.need(self.lock(self.plan(request, **plan)), "plan lock")
        self.ci(sha, ci)
        self.need(self.submit(request, sha), "submit")

    def judge(self, request, sha, ci="success", **plan):
        self.ready(request, sha, ci, **plan)
        run = self.need(self.go(request), "run")
        return run, self.need(self.decide(request), "decide")

    def request(self, request, event, sha, evidence, kind="e2e", criteria=None, ci=True, acceptance=None):
        body = {
            "schema": "bee-verify-request/1", "request_id": request, "event_id": event, "project": "sample",
            "goal_id": "g-resume", "task_id": f"t-{request}", "profile": "code", "expected_revision": sha,
            "criteria": criteria or [
                {"criterion_id": key, "text": text, "required": True, "evidence_kind": kind} for key, (text, _) in CRITERIA.items()
            ],
            "evidence": [{"criterion_id": key, "evidence_ref": ref, "executor": who} for key, (ref, who) in evidence.items()],
            "issued_at": self.stamp(),
        }
        if ci:
            body["ci"] = {"required": True, "checks": ["CI"]}
        if acceptance:
            body["acceptance"] = acceptance
        return body

    def check(self, body, cwd=None, bee=None):
        return self.cli("verdict", "check", "--request", self.place("request", body, cwd), "--json", cwd=cwd, bee=bee)

    def place(self, name, body, cwd=None):
        source = self.write(name, body)
        if cwd is None:
            return source
        target = pathlib.Path(cwd) / source.name
        shutil.copy(source, target)
        return target.name

    def of_run(self, run, sha, who="runner:bee-acceptance"):
        return {key: (f"acceptance-run:{run['run_id']}@{sha}", who) for key in CRITERIA}

    def stored(self):
        return rows(self.store / "verdicts.jsonl")

    def acceptance_rows(self):
        found = []
        for line in rows(self.store / "audit.jsonl"):
            row = json.loads(line)
            if row.get("kind") == "merge" and any(isinstance(v, str) and v.startswith("acceptance observe:") for v in row.values()):
                found.append(line)
        return found

    def history(self):
        names = ("verdict-events.jsonl", "verdicts.jsonl", "verdict-criteria.jsonl")
        return {name: (self.store / name).read_bytes() if (self.store / name).exists() else b"" for name in names}

    def history_kept(self, before):
        after = self.history()
        return bool(before["verdict-events.jsonl"]) and all(after[name].startswith(old) for name, old in before.items())

    def run_records(self):
        base = self.store / "verdict-runs"
        return {str(path.relative_to(base)): digest(path) for path in sorted(base.rglob("*")) if path.is_file()}

    def opens(self, run_id, item):
        name, wanted = item.get("path"), item.get("sha256")
        if not name or not wanted or not run_id:
            return False
        base = self.store / "verdict-runs" / run_id
        for path in (self.project / name, base / name, base / "evidence" / name):
            if path.is_file() and digest(path) == wanted:
                return True
        return False

    def technical_record(self, sha, name):
        copy = self.run / "copies" / name
        copy.parent.mkdir(exist_ok=True)
        self.need(self.record(["git", "clone", "-q", self.project, copy], self.run), "git clone")
        self.need(self.record(["git", "checkout", "-q", "--detach", sha], copy), "git checkout")
        result = self.cli("test", "--json", cwd=copy)
        record = copy / ".bee" / "logs" / "test-results.json"
        if not record.exists():
            raise NotRun(f"bee test wrote no record in {copy}")
        target = self.store / "logs" / f"{name}.json"
        target.parent.mkdir(exist_ok=True)
        shutil.copy(record, target)
        return result, f"bee-test-record:.bee/logs/{name}.json#{sha}"

    def old_policy(self, request, sha):
        _, ref = self.technical_record(sha, request)
        body = self.request(request, f"{request}-e1", sha, {key: (ref, "bee-test") for key in CRITERIA}, kind="test")
        return self.need(self.check(body), "verdict check")

    def drive_as_user(self, sha, name):
        copy = self.run / "copies" / name
        copy.parent.mkdir(exist_ok=True)
        self.need(self.record(["git", "clone", "-q", self.project, copy], self.run), "git clone")
        self.need(self.record(["git", "checkout", "-q", "--detach", sha], copy), "git checkout")
        store = self.run / "copies" / f"{name}-store"
        base = ["python3", "app/tasks.py", "--store", store]
        self.record([*base, "start", "t1", "--interrupt"], copy)
        self.record([*base, "resume", "t1"], copy)
        return f"results: {self.need(self.record([*base, 'results', 't1'], copy), 'results')['results']}"

    def feature_tree(self, feature):
        self.shell("commit_all", self.project, f"Save the store before {feature}")
        self.need(self.cli("worktree", "new", "--feature", feature, "--json"), "worktree new")
        tree = self.run / f"project--wt--{feature}"
        if not tree.is_dir():
            raise NotRun(f"worktree new made no folder {tree}")
        now = (tree / "app" / "ledger.py").read_bytes()
        for label in ("A", "C"):
            source = SAMPLE / "builds" / label / "app" / "ledger.py"
            if source.read_bytes() != now:
                shutil.copy(source, tree / "app" / "ledger.py")
                break
        return tree, self.shell("commit_all", tree, f"Change the ledger in {feature}")

    def merge(self, feature):
        self.shell("commit_all", self.project, f"Save the store before the merge of {feature}")
        before = len(self.acceptance_rows())
        result = self.cli("worktree", "merge", "--id", self.tree_id(feature), "--json")
        return result, self.acceptance_rows()[before:]

    def tree_id(self, feature):
        listing = self.need(self.cli("worktree", "list", "--json"), "worktree list")
        name = f"project--wt--{feature}"
        for row in find_rows(listing.json):
            if any(isinstance(value, str) and value.rstrip("/").endswith(name) for value in row.values()):
                for key in ("id", "worktree_id", "worktreeId"):
                    if row.get(key):
                        return row[key]
        return name

    def on_main(self, sha):
        done = subprocess.run(["git", "merge-base", "--is-ancestor", sha, "main"], cwd=self.project)
        return done.returncode == 0

    def lane(self, feature):
        self.need(self.cli("state", "start-feature", "--as-lane", "--feature", feature, "--mode", "standard", "--json"), "start-feature")

    def gate(self, feature, name, *flags):
        return self.cli("gate", "--lane", feature, "--name", name, "--approved", "true", *flags, "--json")


def find_rows(value):
    if isinstance(value, dict):
        yield value
        for item in value.values():
            yield from find_rows(item)
    elif isinstance(value, list):
        for item in value:
            yield from find_rows(item)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def clock():
    return time.monotonic()
