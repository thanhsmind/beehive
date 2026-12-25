import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading
import time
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
        for name in ("CORE_BEE", "CORE_OUT", "CORE_REPO", "CORE_RESULTS"):
            if not os.environ.get(name):
                raise SystemExit(f"{self.name}: {name} is not set; use run-core --only {self.name}")
        self.bee = os.environ["CORE_BEE"]
        self.out = pathlib.Path(os.environ["CORE_OUT"]).resolve()
        self.repo = pathlib.Path(os.environ["CORE_REPO"]).resolve()
        self.results = pathlib.Path(os.environ["CORE_RESULTS"])
        self.home = self.out / "home"
        self.log = self.out / "transcript.txt"
        self.checks = self.out / "checks.jsonl"
        self.lock = threading.Lock()
        self.wrong = []
        self.count = {"refused": 0, "allowed": 0, "state": 0}

        self.fakes = self.out / "fakes"
        self.fakes.mkdir()
        for name in ("paseo", "gh"):
            fake = self.fakes / name
            fake.write_text(f"#!/bin/sh\necho \"{name} $*\" >> '{self.fakes}/calls.log'\nexit 1\n")
            fake.chmod(0o755)

    def env(self, session, extra):
        env = {**os.environ, "BEE_SUPPLY_CHAIN_OSV_BASE": "http://127.0.0.1:9"}
        env["PATH"] = str(self.fakes) + os.pathsep + env["PATH"]
        if session:
            env.update(BEE_SESSION_ID=session, CLAUDE_CODE_SESSION_ID=session)
        env.update(extra or {})
        return env

    def run(self, argv, cwd, stdin="", session="core-session", extra=None):
        argv = [str(part) for part in argv]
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
        file = self.out / "global-config" / "config.json"
        file.write_text(json.dumps({"core_mark": mark}))
        probe = self.out / "tmp" / "probe"
        self.git(self.out, "init", "-q", str(probe))
        seen = self.try_cli(probe, "config", "get", "--global", "--key", "core_mark", "--json").json.get("value")
        file.unlink()
        if seen != mark:
            raise NotRun("bee reads a global config that is not in CORE_OUT")

    def project(self, name="proj", config=None):
        root = self.out / name
        root.mkdir()
        self.git(root, "init", "-q", "-b", "main", ".")
        self.write(root, "README.md", f"# {name}\n")
        self.write(root, "src/a.txt", "a\n")
        self.git(root, "add", "-A")
        self.git(root, "commit", "-q", "-m", "seed the project")
        self.do([self.bee, "onboard", "--repo-root", root, "--apply", "--json"], self.repo)
        inside = root / ".bee" / "bin" / pathlib.Path(self.bee).name
        inside.parent.mkdir(parents=True, exist_ok=True)
        if not inside.exists():
            shutil.copy2(self.bee, inside)
        for key, value in {"worktree_first": "off", **(config or {})}.items():
            self.cli(root, "config", "set", "--key", key, "--value", value, "--json")
        self.git(root, "add", "-A")
        self.git(root, "commit", "-q", "-m", "onboard bee")
        return root

    def start(self, root, feature="demo", mode="standard"):
        self.cli(root, "state", "start-feature", "--feature", feature, "--mode", mode, "--json")
        self.cli(root, "route", "--set", "--class", "feature", "--lane", mode, "--flags", "", "--files", "1", "--json")
        self.cli(root, "gate", "--name", "execution", "--approved", "true", "--json")

    def cell(self, root, name, feature="demo", lane="small", file="src/a.txt", verify="test -f src/a.txt"):
        cell = {
            "id": name, "feature": feature, "title": f"Change {file}", "lane": lane, "role": "code", "deps": [],
            "decisions": [], "files": [file], "read_first": ["README.md"], "affects_skills": [], "affects_specs": [],
            "action": f"Write {file}", "verify": verify, "behavior_change": False,
            "must_haves": {
                "truths": [f"{file} exists"], "artifacts": [{"path": file, "substantive": "holds text"}],
                "key_links": [], "prohibitions": [],
            },
        }
        return self.cli(root, "cells", "add", "--stdin", "--json", stdin=json.dumps(cell))

    def worktree(self, root, feature="demo"):
        self.cli(root, "worktree", "new", "--feature", feature, "--json")
        path = root.parent / f"{root.name}--wt--{feature}"
        if not path.is_dir():
            raise NotRun(f"bee worktree new made no folder {path}")
        return path

    def hook(self, root, name, payload, session="core-session", extra=None):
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
    try:
        case.own_config()
        body(case)
        missing = [kind for kind in need if not case.count[kind]]
        if missing:
            raise NotRun(f"no check of the kind {', '.join(missing)} ran")
    except (Exception, SystemExit) as error:
        traceback.print_exc()
        found = " | ".join([f"did not finish: {error}", *case.wrong[:5]])
        case.finish("fail" if case.wrong else "error", found)
        raise SystemExit(1)
    counts = ", ".join(f"{number} {kind}" for kind, number in case.count.items() if number)
    if case.wrong:
        case.finish("fail", f"{len(case.wrong)} wrong of {counts}: " + " | ".join(case.wrong[:6]))
        raise SystemExit(1)
    case.finish("pass", f"all checks hold: {counts}")
