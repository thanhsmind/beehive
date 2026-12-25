#!/usr/bin/env python3
import hashlib
import json
import os
import pathlib
import shutil
import stat
import subprocess
import sys
import traceback

sys.dont_write_bytecode = True

KEPT_VARIABLES = ("PATH", "SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "COMSPEC", "PATHEXT", "PROGRAMFILES")
BEE_SESSION = "core-journeys"
LIGHT_SKILL = "skills/bee-hive"
LEFT_OUT = ("packages", "skills", "expertise", ".pi", ".git", ".bee", ".ai-trash")


class Said:
    def __init__(self, code, out, err):
        self.code, self.out, self.err = code, out, err
        self.all = out + err

    def json(self):
        return json.loads(self.out)

    def short(self):
        text = " ".join(self.all.split())
        return f"exit {self.code}: {text[:400]}"


class Case:
    def __init__(self, file, expected):
        self.name = pathlib.Path(file).stem
        self.expected = expected
        self.program = pathlib.Path(os.environ["CORE_BEE"]).resolve()
        self.out = pathlib.Path(os.environ["CORE_OUT"]).resolve()
        self.repo = pathlib.Path(os.environ["CORE_REPO"]).resolve()
        self.results = pathlib.Path(os.environ["CORE_RESULTS"]).resolve()
        self.work = self.out / "work"
        self.work.mkdir(parents=True, exist_ok=True)
        self.transcript = self.out / "transcript.txt"
        self.checks = 0
        self.wrong = []
        for folder in ("home", "tmp", "global-config"):
            (self.work / folder).mkdir(exist_ok=True)

    def environment(self, extra=None):
        base = {name: os.environ[name] for name in KEPT_VARIABLES if name in os.environ}
        home, scratch = str(self.work / "home"), str(self.work / "tmp")
        base.update({
            "HOME": home, "USERPROFILE": home, "APPDATA": home, "LOCALAPPDATA": home,
            "TMPDIR": scratch, "TEMP": scratch, "TMP": scratch,
            "BEEHIVE_CONFIG_DIR": str(self.work / "global-config"),
            "BEE_SESSION_ID": BEE_SESSION, "CLAUDE_CODE_SESSION_ID": BEE_SESSION,
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_TERMINAL_PROMPT": "0", "LANG": "C.UTF-8",
        })
        base.update(extra or {})
        return {name: value for name, value in base.items() if value is not None}

    def run(self, command, cwd, stdin=None, extra=None):
        command = [str(part) for part in command]
        raw = subprocess.run(
            command, cwd=str(cwd), env=self.environment(extra), capture_output=True,
            input=(stdin or "").encode("utf-8"), check=False,
        )
        said = Said(raw.returncode, raw.stdout.decode("utf-8", "replace"), raw.stderr.decode("utf-8", "replace"))
        with self.transcript.open("a", encoding="utf-8") as log:
            log.write(f"$ {' '.join(command)}\n  in {cwd}\n")
            if stdin:
                log.write(f"--- stdin\n{stdin}\n")
            log.write(f"--- stdout\n{said.out}\n--- stderr\n{said.err}\n--- exit {said.code}\n\n")
        return said

    def bee(self, cwd, *args, stdin=None, extra=None):
        return self.run([self.program, *args], cwd, stdin, extra)

    def git(self, cwd, *args):
        said = self.run(["git", *args], cwd)
        if said.code != 0:
            raise RuntimeError(f"git {' '.join(map(str, args))} failed in {cwd}: {said.short()}")
        return said.out.strip()

    def need(self, said, what):
        if said.code != 0:
            raise RuntimeError(f"the setup step '{what}' failed: {said.short()}")
        return said

    def check(self, label, holds, seen=""):
        self.checks += 1
        with self.transcript.open("a", encoding="utf-8") as log:
            log.write(f"{'ok   ' if holds else 'WRONG'} {label}{'' if holds else f' | saw {seen}'}\n\n")
        if not holds:
            self.wrong.append(f"{label} (saw: {str(seen)[:500]})")
        return holds

    def same(self, label, actual, wanted):
        return self.check(label, actual == wanted, f"{actual!r} instead of {wanted!r}")

    def seed(self, name, files):
        root = self.work / name
        root.mkdir(parents=True)
        self.git(root, "init", "-q", "--template=", "-b", "main")
        for key, value in (
            ("user.name", "core journeys"), ("user.email", "core@example.invalid"),
            ("commit.gpgsign", "false"), ("tag.gpgsign", "false"), ("core.autocrlf", "false"),
        ):
            self.git(root, "config", key, value)
        for path, text in files.items():
            put(root / path, text)
        self.commit(root, "Seed the project")
        return root

    def commit(self, root, message):
        self.git(root, "add", "-A")
        self.git(root, "commit", "-q", "--allow-empty", "-m", message)
        return self.git(root, "rev-parse", "HEAD")

    def light_release(self):
        root = self.work / "light-release"
        if not root.exists():
            (root / "packages/bee").mkdir(parents=True)
            for part, own in ((".", LEFT_OUT), ("packages", ("bee",)), ("packages/bee", ("playbooks",))):
                for entry in (self.repo / part).iterdir():
                    if entry.name not in own:
                        (root / part / entry.name).symlink_to(entry)
            shutil.copytree(self.repo / LIGHT_SKILL, root / LIGHT_SKILL, symlinks=True)
        return root

    def onboard(self, root, *extra):
        return self.bee(self.repo, "onboard", "--repo-root", root, "--json", *extra)

    def project(self, name, files=None, config=None, full=False):
        root = self.seed(name, files or {"README.md": "# sample\n"})
        source = self.repo if full else self.light_release()
        said = self.need(self.bee(source, "onboard", "--repo-root", root, "--json", "--apply"), "onboard")
        if said.json().get("status") != "applied":
            raise RuntimeError(f"onboard did not apply: {said.short()}")
        for key, value in (config or {}).items():
            text = value if isinstance(value, str) else json.dumps(value)
            self.need(self.bee(root, "config", "set", "--key", key, "--value", text, "--json"), f"config {key}")
        self.git(root, "-c", "core.bigFileThreshold=1", "add", "-A")
        self.commit(root, "Onboard bee")
        return root

    def finish(self, broken=None):
        if broken:
            outcome, actual = "error", broken
        elif self.wrong:
            outcome, actual = "fail", f"{len(self.wrong)} of {self.checks} checks are wrong: " + "; ".join(self.wrong)
        elif not self.checks:
            outcome, actual = "error", "the case made no check"
        else:
            outcome, actual = "pass", f"all {self.checks} checks hold"
        row = {
            "case": self.name, "outcome": outcome, "expected": self.expected, "actual": actual,
            "evidence": str(self.transcript),
            "reproduce": f"bash .bee/verify/core/run-core --build --only {self.name} --out <dir>",
        }
        self.results.parent.mkdir(parents=True, exist_ok=True)
        with self.results.open("a", encoding="utf-8") as results:
            results.write(json.dumps(row, ensure_ascii=False) + "\n")
        print(f"{outcome.upper()} {self.name}: {actual}")
        return 0 if outcome == "pass" else 1


def put(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))


def tool(path, text):
    put(path, text)
    path.chmod(0o755)


def tree(root, skip=()):
    found = {}
    for folder, names, files in os.walk(root):
        here = pathlib.Path(folder)
        names[:] = [n for n in names if (here / n).relative_to(root).as_posix() not in (".git", *skip)]
        for name in files:
            path = here / name
            rel = path.relative_to(root).as_posix()
            if rel in skip:
                continue
            if path.is_symlink():
                found[rel] = f"link to {os.readlink(path)}"
            else:
                found[rel] = f"{stat.S_IMODE(path.stat().st_mode):o} {hashlib.sha256(path.read_bytes()).hexdigest()}"
    return found


def moved(before, after):
    return sorted(p for p in before.keys() | after.keys() if before.get(p) != after.get(p))


def holding(root, needle):
    wanted = needle.encode("utf-8")
    return sorted(
        path.relative_to(root).as_posix()
        for path in pathlib.Path(root).rglob("*")
        if path.is_file() and not path.is_symlink() and wanted in path.read_bytes()
    )


def play(file, expected, *parts):
    case = Case(file, expected)
    try:
        for part in parts:
            part(case)
    except Exception:
        with case.transcript.open("a", encoding="utf-8") as log:
            log.write(traceback.format_exc())
        if not case.wrong:
            sys.exit(case.finish(traceback.format_exc().strip().splitlines()[-1]))
        case.wrong.append(f"the case stopped: {traceback.format_exc().strip().splitlines()[-1]}")
    sys.exit(case.finish())
