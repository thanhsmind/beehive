import json
import os
import pathlib
import subprocess
import sys
import threading
import traceback
import uuid

LIMIT = 90


class NotRun(Exception):
    pass


class Result:
    def __init__(self, code, out, err):
        self.code = code
        self.out = out
        self.err = err
        self.text = out + "\n" + err

    @property
    def json(self):
        try:
            return json.loads(self.out)
        except ValueError:
            return {}


class Case:
    def __init__(self, expected):
        self.name = pathlib.Path(sys.argv[0]).stem
        self.expected = expected
        for name in ("CORE_BEE", "CORE_OUT", "CORE_REPO", "CORE_PROJECT", "CORE_RESULTS"):
            if not os.environ.get(name):
                raise SystemExit(f"{self.name}: {name} is not set; use run-core --only {self.name}")
        self.mine = self.name.split("-")[0].lower()
        self.bee = os.environ["CORE_BEE"]
        self.out = pathlib.Path(os.environ["CORE_OUT"]).resolve()
        self.repo = pathlib.Path(os.environ["CORE_REPO"]).resolve()
        self.project = pathlib.Path(os.environ["CORE_PROJECT"]).resolve()
        self.shared = self.project.parent
        self.results = pathlib.Path(os.environ["CORE_RESULTS"])
        self.log = self.out / "transcript.txt"
        self.checks = self.out / "checks.jsonl"
        self.lock = threading.Lock()
        self.wrong = []
        self.count = {"refused": 0, "allowed": 0, "state": 0}
        self.config = (self.project / ".bee/config.json").read_bytes()
        self.session = f"{self.name.lower()}-session"
        self.sessions = set()
        self.features = []
        self.agents = set()

        self.fakes = self.shared / "fakes"
        self.fakes.mkdir(exist_ok=True)
        for name in ("paseo", "gh"):
            fake = self.fakes / name
            if not fake.exists():
                fake.write_text(f"#!/bin/sh\necho \"{name} $*\" >> '{self.fakes}/calls.log'\nexit 1\n")
                fake.chmod(0o755)

    def env(self, session, extra):
        env = {**os.environ, "BEE_SUPPLY_CHAIN_OSV_BASE": "http://127.0.0.1:9"}
        env["PATH"] = str(self.fakes) + os.pathsep + env["PATH"]
        if session:
            self.sessions.add(session)
            env.update(BEE_SESSION_ID=session, CLAUDE_CODE_SESSION_ID=session)
        env.update(extra or {})
        return env

    def run(self, argv, cwd, stdin="", session="", extra=None):
        argv = [str(part) for part in argv]
        session = self.session if session == "" else session
        done = subprocess.run(
            argv, cwd=str(cwd), env=self.env(session, extra), input=stdin.encode(),
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=LIMIT,
        )
        result = Result(done.returncode, done.stdout.decode(errors="replace"), done.stderr.decode(errors="replace"))
        with self.lock, self.log.open("a", encoding="utf-8") as log:
            log.write(f"$ {' '.join(argv)}\n  in {cwd}\n")
            if stdin:
                log.write(f"  stdin {stdin}\n")
            log.write(f"  exit {result.code}\n{result.out}{result.err}\n")
        return result

    def do(self, argv, cwd, **more):
        result = self.run(argv, cwd, **more)
        if result.code != 0:
            shown = " ".join(str(part) for part in argv)
            raise NotRun(f"the setup step {shown} gave exit {result.code}: {result.text.strip()[-600:]}")
        return result

    def git(self, cwd, *args):
        return self.do(["git", *args], cwd).out.strip()

    def cli(self, root, *args, **more):
        return self.do([self.bee, *args], root, **more)

    def try_cli(self, root, *args, **more):
        return self.run([self.bee, *args], root, **more)

    def write(self, root, rel, body):
        path = pathlib.Path(root) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(body if isinstance(body, bytes) else body.encode())
        return path

    def commit(self, root, rel, body):
        self.write(root, rel, body)
        self.git(root, "add", "--", rel)
        self.git(root, "commit", "-q", "-m", f"change {rel}")
        return self.git(root, "rev-parse", "HEAD")

    def own_config(self):
        mark = uuid.uuid4().hex
        file = self.shared / "global-config" / "config.json"
        before = file.read_bytes() if file.exists() else None
        file.write_text(json.dumps({"core_mark": mark}))
        seen = self.try_cli(self.project, "config", "get", "--global", "--key", "core_mark", "--json").json.get("value")
        if before is None:
            file.unlink()
        else:
            file.write_bytes(before)
        if seen != mark:
            raise NotRun("bee reads a global config that is not the one of this run")

    def set(self, key, value, root=None):
        self.cli(root or self.project, "config", "set", "--key", key, "--value", value, "--json")

    def save(self, message):
        self.git(self.project, "add", "-A", "--", ".bee", "docs")
        if self.git(self.project, "diff", "--cached", "--name-only"):
            self.git(self.project, "commit", "-q", "-m", message)

    def end(self, feature):
        root = self.project
        for cell in self.cli(root, "cells", "list", "--feature", feature, "--json").json:
            if cell.get("status") in ("open", "claimed", "blocked"):
                self.try_cli(root, "cells", "drop", "--id", cell["id"], "--reason", "the case ends", "--force-ownership", "--json")
        for agent in sorted(self.agents):
            self.try_cli(root, "reservations", "release", "--agent", agent, "--json")
        self.try_cli(root, "state", "worker", "clear", "--json")
        for row in self.cli(root, "state", "workflows", "list", "--json").json:
            if row.get("feature") == feature and row.get("status") != "closed":
                phase = self.state_file().get("phase")
                if self.state_file().get("feature") == feature and phase != "idle":
                    self.cli(root, "state", "set", "--phase", "idle", "--owner", phase, "--no-lane", "--json")
                self.cli(root, "state", "workflows", "close", "--id", row["id"], "--json")
        self.features.remove(feature)

    def state_file(self):
        return json.loads((self.project / ".bee/state.json").read_text(encoding="utf-8"))

    def leave(self):
        for feature in list(self.features):
            self.end(feature)
        (self.project / ".bee/config.json").write_bytes(self.config)
        for session in sorted(self.sessions):
            self.try_cli(self.project, "state", "session", "release", "--session-id", session, "--json", session=None)
        self.save(f"{self.name} ends")

    def start(self, feature, mode="standard"):
        root = self.project
        self.features.append(feature)
        self.cli(root, "state", "start-feature", "--feature", feature, "--mode", mode, "--json")
        self.cli(root, "route", "--set", "--class", "feature", "--lane", mode, "--flags", "", "--files", "1", "--json")
        self.cli(root, "gate", "--name", "execution", "--approved", "true", "--json")

    def cell(self, name, feature, file="README.md", lane="small", verify="test -f src/a.txt"):
        cell = {
            "id": name, "feature": feature, "title": f"Change {file}", "lane": lane, "role": "code", "deps": [],
            "decisions": [], "files": [file], "read_first": ["README.md"], "affects_skills": [], "affects_specs": [],
            "action": f"Write {file}", "verify": verify, "behavior_change": False,
            "must_haves": {
                "truths": [f"{file} exists"], "artifacts": [{"path": file, "substantive": "holds text"}],
                "key_links": [], "prohibitions": [],
            },
        }
        return self.cli(self.project, "cells", "add", "--stdin", "--json", stdin=json.dumps(cell))

    def planned(self, feature, file):
        root = self.project
        self.features.append(feature)
        self.cli(root, "state", "start-feature", "--feature", feature, "--mode", "standard", "--json")
        self.cli(root, "route", "--set", "--class", "feature", "--lane", "small", "--flags", "", "--files", "1", "--json")
        fixtures = self.repo / ".bee/verify/verify-app/fixtures"
        for source, name in (("context-no-read-set.md", "CONTEXT.md"), ("demo-note-plan.md", "plan.md")):
            text = (fixtures / source).read_text(encoding="utf-8")
            text = text.replace("demo-note", feature).replace("NOTE.md", file).replace("# sandbox", "# project")
            self.write(root, f"docs/history/{feature}/{name}", text)
        self.cli(root, "gate", "--preview", "--json")
        self.cli(root, "gate", "--merge", "--approved", "true", "--json")

    def fixture_cell(self, name, feature, file):
        text = (self.repo / ".bee/verify/verify-app/fixtures" / f"demo-note-{name}.json").read_text(encoding="utf-8")
        return text.replace("demo-note", feature).replace("NOTE.md", file)

    def take(self, cell, worker, session=""):
        self.agents.add(worker)
        self.cli(self.project, "cells", "claim", "--id", cell, "--worker", worker, "--json", session=session)
        self.cli(
            self.project, "state", "worker", "add", "--nickname", worker, "--cell", cell,
            "--tier", "generation", "--status", "working", "--json", session=session,
        )

    def cap(self, cell, file, report, session=""):
        return self.try_cli(
            self.project, "cells", "cap", "--id", cell, "--files", file, "--report", json.dumps(report),
            "--no-mistakes", "--json", session=session,
        )

    def worktree(self, feature):
        root = self.project
        self.cli(root, "worktree", "new", "--feature", feature, "--json")
        path = root.parent / f"{root.name}--wt--{feature}"
        if not path.is_dir():
            raise NotRun(f"bee worktree new made no folder {path}")
        return path

    def prune(self, *trees):
        for session in sorted(self.sessions):
            self.try_cli(self.project, "state", "session", "release", "--session-id", session, "--json", session=None)
        result = self.cli(self.project, "worktree", "prune", "--older-than-days", "0", "--json", session=None)
        kept = [tree.name for tree in trees if tree.exists()]
        if kept:
            raise NotRun(f"bee worktree prune kept {', '.join(kept)}: {result.text.strip()[:600]}")

    def hook(self, root, name, payload, session="", extra=None):
        session = session or self.session
        body = {"hook_event_name": "PreToolUse", "cwd": str(root), "session_id": session, **payload}
        return self.run([self.bee, "hook", name], root, stdin=json.dumps(body), session=session, extra=extra)

    def check(self, kind, name, good, expected, actual):
        line = {"kind": kind, "name": name, "pass": bool(good), "expected": expected, "actual": actual}
        with self.lock:
            self.count[kind] += 1
            with self.checks.open("a", encoding="utf-8") as out:
                out.write(json.dumps(line, ensure_ascii=False) + "\n")
            if not good:
                self.wrong.append(f"{name}: {actual}")
        return bool(good)

    def refused(self, name, result, word):
        good = result.code == 2 and word in result.err
        return self.check("refused", name, good, f"exit 2 with '{word}'", f"exit {result.code}: {result.err.strip()[:300]}")

    def allowed(self, name, result):
        return self.check("allowed", name, result.code == 0, "exit 0", f"exit {result.code}: {result.text.strip()[:300]}")

    def state(self, name, good, actual=""):
        return self.check("state", name, good, "true", str(actual)[:400])

    def finish(self, outcome, actual):
        line = {
            "case": self.name,
            "outcome": outcome,
            "expected": self.expected,
            "actual": actual,
            "evidence": str(self.checks if self.checks.exists() else self.log),
            "reproduce": f"bash .bee/verify/core/run-core --bee {self.bee} --only {self.name} --out <dir>",
        }
        with self.results.open("a", encoding="utf-8") as out:
            out.write(json.dumps(line, ensure_ascii=False) + "\n")


def main(expected, body, need=("refused", "allowed")):
    case = Case(expected)
    broken = None
    try:
        case.own_config()
        body(case)
        missing = [kind for kind in need if not case.count[kind]]
        if missing:
            raise NotRun(f"no check of the kind {', '.join(missing)} ran")
    except (Exception, SystemExit) as error:
        traceback.print_exc()
        broken = error
    try:
        case.leave()
    except (Exception, SystemExit) as error:
        traceback.print_exc()
        broken = broken or error
    counts = ", ".join(f"{number} {kind}" for kind, number in case.count.items() if number)
    if broken:
        found = " | ".join([f"did not finish: {broken}", *case.wrong[:5]])
        case.finish("fail" if case.wrong else "error", found)
        raise SystemExit(1)
    if case.wrong:
        case.finish("fail", f"{len(case.wrong)} wrong of {counts}: " + " | ".join(case.wrong[:6]))
        raise SystemExit(1)
    case.finish("pass", f"all checks hold: {counts}")
