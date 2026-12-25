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

KEPT_VARIABLES = (
    "PATH", "SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "COMSPEC", "PATHEXT", "PROGRAMFILES", "HOME", "USERPROFILE",
    "TMPDIR", "TEMP", "TMP", "BEEHIVE_CONFIG_DIR", "GIT_CONFIG_NOSYSTEM",
)
NOT_SHOWN = (".bee/logs", ".bee/cache", ".bee/bin/bee")
OPTIONAL_PARTS = {"expertise": ".bee/expertise", ".pi": ".pi/extensions", "packages/bee/playbooks": ".bee/playbooks"}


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
        self.root = pathlib.Path(os.environ["CORE_PROJECT"]).resolve()
        self.results = pathlib.Path(os.environ["CORE_RESULTS"]).resolve()
        self.session = f"{self.name.lower()}-session"
        self.work = self.out / "work"
        self.work.mkdir(parents=True, exist_ok=True)
        self.transcript = self.out / "transcript.txt"
        self.checks = 0
        self.wrong = []
        self.duties = []

    def environment(self, extra=None):
        lost = [name for name in ("HOME", "BEEHIVE_CONFIG_DIR") if name not in os.environ]
        if lost:
            raise RuntimeError(f"start this case through run-core: {', '.join(lost)} is not set")
        base = {name: os.environ[name] for name in KEPT_VARIABLES if name in os.environ}
        base.update({
            "BEE_SESSION_ID": self.session, "CLAUDE_CODE_SESSION_ID": self.session,
            "GIT_TERMINAL_PROMPT": "0", "LANG": "C.UTF-8",
        })
        base.update(extra or {})
        return base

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

    def commit(self, root, message):
        self.git(root, "add", "-A")
        self.git(root, "commit", "-q", "--allow-empty", "-m", f"{self.name}: {message}")
        return self.git(root, "rev-parse", "HEAD")

    def at_the_end(self, duty):
        self.duties.insert(0, duty)

    def configure(self, change):
        path = self.root / ".bee/config.json"
        if not hasattr(self, "first_config"):
            self.first_config = path.read_bytes()
            self.at_the_end(lambda: put(path, self.first_config))
        config = json.loads(self.first_config)
        change(config)
        put(path, json.dumps(config, indent=2))

    def leave(self):
        trouble = []
        for duty in [*self.duties, self.release_session, self.save]:
            try:
                duty()
            except Exception:
                trouble.append(traceback.format_exc().strip().splitlines()[-1])
        return trouble

    def release_session(self):
        self.need(self.bee(self.root, "state", "session", "release", "--session-id", self.session, "--json"), "release the session")

    def save(self):
        if self.git(self.root, "status", "--porcelain"):
            self.commit(self.root, "leave the project clean")

    def light_source(self, name, *more_skills):
        root = self.work / name
        absent = [part for part, place in OPTIONAL_PARTS.items() if not (self.root / place).is_dir()]
        for part, own in ((".", ("packages", "skills", ".git", ".bee", ".ai-trash")), ("packages", ("bee", "bee-rs")), ("packages/bee", ())):
            (root / part).mkdir(parents=True, exist_ok=True)
            for entry in (self.repo / part).iterdir():
                if entry.name not in own and entry.relative_to(self.repo).as_posix() not in absent:
                    borrow(entry, root / part / entry.name)
        for skill in sorted({entry.name for entry in (self.root / ".claude/skills").iterdir()} | set(more_skills)):
            if (self.repo / "skills" / skill).is_dir():
                shutil.copytree(self.repo / "skills" / skill, root / "skills" / skill, symlinks=True)
        return root

    def finish(self, broken=None):
        for line in self.leave():
            self.wrong.append(f"the case could not leave the project clean: {line}")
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


def borrow(real, copy):
    try:
        copy.symlink_to(real, target_is_directory=real.is_dir())
    except OSError:
        if real.is_dir():
            shutil.copytree(real, copy, ignore=shutil.ignore_patterns("target", "node_modules"))
        else:
            shutil.copy2(real, copy)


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


def picture(root):
    return tree(root, NOT_SHOWN)


def contents(root):
    return {name: (root / name).read_bytes() for name in picture(root)}


def put_back(root, before):
    now = picture(root)
    for name in now.keys() - before.keys():
        (root / name).unlink()
        folder = (root / name).parent
        while folder != root and not any(folder.iterdir()):
            folder.rmdir()
            folder = folder.parent
    for name, body in before.items():
        if name not in now or (root / name).read_bytes() != body:
            put(root / name, body)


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
