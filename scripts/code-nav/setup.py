#!/usr/bin/env python3
import argparse
import contextlib
import dataclasses
import gzip
import hashlib
import http.client
import json
import os
import platform
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

sys.dont_write_bytecode = True

SWELSP_GIT = "git+https://github.com/THU-WingTecher/swelsp.git"
SWELSP_COMMIT = "7248816ac053cc0fb774b542f06b0954fd16cae0"
SERENA_GIT = "git+https://github.com/Gwihwan-Go/serena.git"
SERENA_COMMIT = "daa98c404a96a9b2afc0a307defb3e872cc797b4"
SERVER_VERSION = "5.1.3"
TYPESCRIPT_VERSION = "5.9.3"
PYRIGHT_VERSION = "1.1.403"
RUST_ANALYZER_RELEASE = "2026-12-21"
RUST_ANALYZER_VERSION = "0.3.3162-standalone"
RUST_ANALYZER_URL = "https://github.com/rust-lang/rust-analyzer/releases/download"
GOPLS_VERSION = "v0.25.0"
GOPLS_MODULE = "golang.org/x/tools/gopls"

HERE = Path(__file__).resolve().parent
MARKER = ".bee-code-nav"
UNFINISHED = ".unfinished"
AGENT_SIGNS = (
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "BEE_SESSION_ID",
    "PI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID",
    "BEE_HERDING_WORKER",
    "PASEO_AGENT_ID",
    "BEE_DISPATCH_ID",
)
PASSED_ENV = (
    "HOME", "USER", "LOGNAME", "LANG", "LC_ALL", "TMPDIR", "XDG_RUNTIME_DIR",
    "http_proxy", "https_proxy", "no_proxy", "all_proxy",
    "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "ALL_PROXY",
    "SSL_CERT_FILE", "SSL_CERT_DIR", "REQUESTS_CA_BUNDLE", "NODE_EXTRA_CA_CERTS", "GIT_SSL_CAINFO",
    "PIP_INDEX_URL", "PIP_EXTRA_INDEX_URL", "PIP_CERT", "npm_config_registry",
    "RUSTUP_HOME", "CARGO_HOME",
)
RUNTIME_KEYS = ("python", "node", "typescript_language_server", "tsserver")
RETRY = "Run the same install command again to try again."


@dataclasses.dataclass(frozen=True)
class Group:
    name: str
    ids: tuple
    label: str
    keys: tuple
    file: str
    symbol: str


GROUPS = (
    Group("script", ("typescript", "javascript"), "TypeScript and JavaScript", ("node", "typescript_language_server", "tsserver"), "script/proof.ts", "beeProof"),
    Group("python", ("python",), "Python", ("node", "pyright"), "python/proof.py", "bee_proof"),
    Group("rust", ("rust",), "Rust", ("rust_analyzer", "cargo", "rustc"), "src/lib.rs", "bee_proof"),
    Group("go", ("go",), "Go", ("gopls", "go"), "proof.go", "BeeProof"),
)

PROOF_FILES = {
    "script/proof.ts": "export function beeProof(): number {\n  return 1;\n}\n\nexport const used = beeProof();\n",
    "python/proof.py": "def bee_proof() -> int:\n    return 1\n\n\nUSED = bee_proof()\n",
    "Cargo.toml": '[package]\nname = "beeproof"\nversion = "0.0.0"\nedition = "2021"\n',
    "Cargo.lock": 'version = 4\n\n[[package]]\nname = "beeproof"\nversion = "0.0.0"\n',
    "src/lib.rs": "pub fn bee_proof() -> u32 {\n    1\n}\n\npub fn used() -> u32 {\n    bee_proof()\n}\n",
    "go.mod": "module beeproof\n\ngo 1.21\n",
    "proof.go": "package beeproof\n\nfunc BeeProof() int {\n\treturn 1\n}\n\nvar Used = BeeProof()\n",
}


class Stop(Exception):
    pass


class Ended(BaseException):
    pass


def end_on_signal(number, _frame):
    for name in (signal.SIGHUP, signal.SIGTERM):
        signal.signal(name, signal.SIG_IGN)
    raise Ended(signal.Signals(number).name)


def say(text=""):
    print(f"code-nav {text}".rstrip(), flush=True)


def key_state(present, problem, ours):
    if not present:
        return "need"
    if problem is None:
        return "keep"
    return "need" if ours else "owner"


def inside(path, roots):
    text = os.path.normpath(str(path))
    return any(text == root or text.startswith(root.rstrip(os.sep) + os.sep) for root in roots)


def rust_triple(system, machine, libc):
    arch = {"x86_64": "x86_64", "amd64": "x86_64", "aarch64": "aarch64", "arm64": "aarch64"}.get(machine.lower())
    if arch is None:
        return None
    if system == "darwin":
        return f"{arch}-apple-darwin"
    return f"{arch}-unknown-linux-{'gnu' if libc == 'glibc' else 'musl'}"


def gopls_modules_problem(report, listed):
    seen_gopls = False
    for line in report.splitlines():
        fields = line.split()
        if fields[:1] == ["=>"]:
            return f"a module of gopls is replaced: {line.strip()}"
        if fields[:1] not in (["mod"], ["dep"]):
            continue
        if len(fields) != 4 or listed.get(fields[1]) != (fields[2], fields[3]):
            return f"the module {fields[1]} of the built gopls is not the pinned one"
        seen_gopls = seen_gopls or (fields[0] == "mod" and fields[1] == GOPLS_MODULE)
    return None if seen_gopls else "the built program does not report the gopls module"


def with_backend(config, additions):
    merged = dict(config)
    code_nav = dict(merged.get("code_nav") or {})
    backend = dict(code_nav.get("backend") or {})
    backend.setdefault("kind", "swelsp")
    backend.update(additions)
    code_nav["backend"] = backend
    merged["code_nav"] = code_nav
    return merged


def kill_group(process):
    with contextlib.suppress(OSError):
        os.killpg(process.pid, signal.SIGKILL)
    process.wait()


def run(command, *, cwd, env, limit, log=None):
    sink = open(log, "ab") if log else subprocess.PIPE
    try:
        process = subprocess.Popen(
            [str(part) for part in command], cwd=str(cwd), env=env, stdin=subprocess.DEVNULL,
            stdout=sink, stderr=sink, start_new_session=True,
        )
        try:
            out, err = process.communicate(timeout=limit)
        except subprocess.TimeoutExpired:
            kill_group(process)
            return 124, "", f"no end after {limit} seconds"
        except BaseException:
            kill_group(process)
            raise
        if process.returncode != 0:
            kill_group(process)
        return process.returncode, (out or b"").decode("utf-8", "replace"), (err or b"").decode("utf-8", "replace")
    except OSError as error:
        return 127, "", str(error)
    finally:
        if log:
            sink.close()


def last_line(text):
    lines = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith(("[notice]", "npm notice"))]
    return lines[-1][:300] if lines else "no output"


def sha256_of(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def nearest(path):
    current = Path(path)
    while not current.exists() and current != current.parent:
        current = current.parent
    return current


def read_object(path):
    try:
        raw = Path(path).read_bytes()
    except FileNotFoundError:
        return None, {}
    value = json.loads(raw.decode("utf-8"))
    if not isinstance(value, dict):
        raise ValueError("it is not a JSON object")
    return raw, value


def marked_folder(path):
    for parent in Path(path).parents:
        if (parent / MARKER).is_file():
            return parent
    return None


def package_version(script):
    try:
        return json.loads((Path(script).parent / "package.json").read_text(encoding="utf-8")).get("version")
    except (OSError, ValueError, AttributeError):
        return None


def is_rustup_proxy(path):
    real = Path(os.path.realpath(path))
    if real.name.startswith("rustup"):
        return True
    for folder in {Path(path).parent, real.parent}:
        with contextlib.suppress(OSError):
            if os.path.samefile(folder / "rustup", real) or (folder / "rustup").stat().st_size == real.stat().st_size:
                return True
    return False


class Setup:
    def __init__(self, options):
        self.project = os.path.abspath(options.project)
        self.roots = tuple(dict.fromkeys((self.project, os.path.realpath(self.project))))
        self.bee = os.path.abspath(options.bee)
        self.work = Path(os.path.abspath(options.work))
        home = os.environ.get("HOME") or os.path.expanduser("~")
        if os.environ.get("BEEHIVE_CONFIG_DIR"):
            config_dir = Path(os.environ["BEEHIVE_CONFIG_DIR"])
        elif os.environ.get("XDG_CONFIG_HOME"):
            config_dir = Path(os.environ["XDG_CONFIG_HOME"]) / "beehive"
        else:
            config_dir = Path(home) / ".config" / "beehive"
        self.config = Path(os.path.abspath(config_dir / "config.json"))
        data = os.environ.get("XDG_DATA_HOME") or ""
        default = Path(data if os.path.isabs(data) else Path(home) / ".local" / "share") / "bee-nav"
        self.folder = Path(os.path.abspath(options.dir or default))
        self.named = bool(os.environ.get("BEEHIVE_CONFIG_DIR")) and bool(options.dir)
        self.shared = False
        self.checks = {}
        self.built = set()
        self.blocked = None
        self.links = {}
        self.folders = set()
        self.sequence = 0

    def walk(self, path):
        parts = str(path).split(os.sep)[::-1]
        current, followed = os.sep, 0
        while parts:
            part = parts.pop()
            if part in ("", "."):
                continue
            if part == "..":
                current = os.path.dirname(current)
                continue
            step = os.path.join(current, part)
            if inside(step, self.roots):
                return None, True
            if step in self.folders:
                current = step
                continue
            try:
                mode = os.lstat(step).st_mode
                target = os.readlink(step) if stat.S_ISLNK(mode) else None
            except (FileNotFoundError, NotADirectoryError):
                current = step
                continue
            except OSError:
                return None, False
            if target is None:
                if stat.S_ISDIR(mode):
                    self.folders.add(step)
                current = step
                continue
            followed += 1
            if followed > 40:
                return None, False
            parts.extend(target.split(os.sep)[::-1])
            if os.path.isabs(target):
                current = os.sep
        return current, False

    def safe_dirs(self):
        parts = os.environ.get("PATH", "").split(os.pathsep)
        return [part for part in parts if os.path.isabs(part) and self.walk(part)[0] is not None]

    def holds_project_link(self, folder):
        if folder not in self.links:
            try:
                with os.scandir(folder) as entries:
                    self.links[folder] = any(entry.is_symlink() and self.walk(entry.path)[1] for entry in entries)
            except OSError:
                self.links[folder] = True
        return self.links[folder]

    def link(self, name, target):
        folder = self.work / "bin"
        folder.mkdir(parents=True, exist_ok=True)
        if target and not os.path.lexists(folder / name):
            os.symlink(os.path.realpath(target), folder / name)
        return folder

    def trust_problem(self, value):
        if not isinstance(value, str) or not os.path.isabs(value) or inside(value, self.roots):
            return "it is not an absolute path outside the project"
        if not os.path.exists(value):
            return "nothing is at this path"
        end, _ = self.walk(value)
        if end is None or not os.path.isfile(end):
            return "it is inside the project or it is not a file"
        return None

    def tool(self, name):
        for folder in self.safe_dirs():
            found = os.path.join(folder, name)
            if os.path.isfile(found) and os.access(found, os.X_OK) and self.trust_problem(found) is None:
                return found
        return None

    def env(self, first=(), **more):
        env = {name: os.environ[name] for name in PASSED_ENV if name in os.environ}
        folders = [str(folder) for folder in first] + self.safe_dirs() + ["/usr/bin", "/bin"]
        kept = [folder for folder in folders if not self.holds_project_link(folder)]
        env["PATH"] = os.pathsep.join(dict.fromkeys([str(self.link("git", self.tool("git"))), *kept]))
        env.update(GIT_TERMINAL_PROMPT="0", GIT_ASKPASS="/bin/false", GIT_SSH_COMMAND="ssh -oBatchMode=yes", RUSTUP_AUTO_INSTALL="0")
        env.update(more)
        return env

    def ask(self, command, limit=60, **more):
        code, out, _ = run(command, cwd="/", env=self.env(**more), limit=limit)
        return out.strip() if code == 0 else None

    def scratch(self, label):
        self.sequence += 1
        folder = self.work / f"{label}-{self.sequence}"
        folder.mkdir(parents=True)
        return folder

    def git_project(self, label, files):
        root = self.scratch(label)
        for name, body in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(body, encoding="utf-8")
        git = self.tool("git")
        if git is None:
            raise Stop("git is not on PATH. Install git.")
        code, _, err = run([git, "init", "-q", "--template="], cwd=root, env=self.env(), limit=60)
        if code != 0:
            raise Stop(f"git init failed in a scratch folder: {last_line(err)}")
        return root

    def bee_config(self, backend, **settings):
        folder = self.scratch("config")
        backend = {
            key: value if key == "kind" or self.trust_problem(value) is None else str(self.work / "absent" / key)
            for key, value in backend.items()
        }
        (folder / "config.json").write_text(json.dumps({"code_nav": {**settings, "backend": backend}}), encoding="utf-8")
        return str(folder)

    def capabilities(self, backend):
        asked = dict(backend)
        asked.setdefault("kind", "swelsp")
        for key in RUNTIME_KEYS:
            asked.setdefault(key, str(self.work / "absent" / key))
        memo = json.dumps(asked, sort_keys=True)
        if memo not in self.checks:
            if not hasattr(self, "check_root"):
                self.check_root = self.git_project("check", {})
            env = self.env(BEE_NAV="off", BEEHIVE_CONFIG_DIR=self.bee_config(asked, start_secs=120))
            code, out, err = run([self.bee, "nav", "capabilities", "--json"], cwd=self.check_root, env=env, limit=600)
            try:
                data = json.loads(out)["data"]
                ids = {row["id"] for row in data["languages"]}
                rows = {}
                for row in data["programs"]:
                    rows[row["name"]] = row
            except (ValueError, KeyError, TypeError):
                raise Stop(f"this release has no code navigation: `bee nav capabilities` gave no answer ({last_line(err or out)})") from None
            self.checks[memo] = ids, rows
        return self.checks[memo]

    def own_problem(self, key, value):
        if key == "pyright":
            return None if package_version(value) == PYRIGHT_VERSION else f"it is not pyright {PYRIGHT_VERSION}"
        if key == "rust_analyzer":
            folder = marked_folder(value)
            if folder is not None:
                recorded = (folder / MARKER).read_text(encoding="utf-8").strip()
                if recorded and recorded != sha256_of(value):
                    return "the file is not the one that was unpacked"
            answer = self.ask([value, "--version"])
            return None if answer and RUST_ANALYZER_VERSION in answer else f"it is not rust-analyzer {RUST_ANALYZER_VERSION}"
        if key == "gopls":
            answer = self.ask([value, "version"], GOTOOLCHAIN="local")
            return None if answer and re.search(rf"{re.escape(GOPLS_MODULE)} {re.escape(GOPLS_VERSION)}\b", answer) else f"it is not gopls {GOPLS_VERSION}"
        if key in ("cargo", "rustc") and is_rustup_proxy(value):
            return "it is a rustup proxy, which can install a toolchain"
        word = "version" if key == "go" else "--version"
        return None if self.ask([value, word], GOTOOLCHAIN="local") else "it does not run"

    def problem(self, key, backend, pinned):
        value = backend.get(key)
        found = self.trust_problem(value)
        if found:
            return found
        _, rows = self.capabilities(backend)
        if key == "python":
            for name in ("python", "swelsp-workspace", "serena-agent"):
                row = rows.get(name)
                if not row or not row.get("ok"):
                    return f"{name} does not pass the check of bee"
            if pinned:
                for name, commit in (("swelsp-workspace", SWELSP_COMMIT), ("serena-agent", SERENA_COMMIT)):
                    if rows[name].get("commit") != commit:
                        return f"{name} is not installed from the pinned commit"
            return None
        row = rows.get(key)
        if row and (row.get("ok") or row.get("path")):
            return None if row.get("ok") else f"bee does not accept it (version {row.get('version')})"
        return self.own_problem(key, value)

    def pyright_of(self, python):
        venv = Path(python).parent.parent
        for found in sorted(venv.glob("lib/python3.*/site-packages/pyright/dist/langserver.index.js")):
            if self.trust_problem(str(found)) is None and package_version(found) == PYRIGHT_VERSION:
                return str(found)
        return None

    def account(self):
        me = os.geteuid()
        for what, path in (("config folder", self.config), ("backend folder", self.folder), ("project", Path(self.project))):
            if what == "project":
                continue
            end, in_project = self.walk(path)
            if in_project:
                raise Stop(f"the {what} {path} is inside the project. A project never holds the programs or the global config.")
            if end is None:
                raise Stop(f"the links of the {what} {path} cannot be followed. Correct them.")
        foreign = nearest(os.path.realpath(self.project)).stat().st_uid != me
        hint = "Run the installer as the account that uses the project, or set BEEHIVE_CONFIG_DIR and --code-nav-dir."
        if foreign and not self.named:
            raise Stop(f"the project belongs to another account. {hint}")
        self.shared = foreign
        targets = [("backend folder", self.folder)]
        if not foreign:
            targets.append(("config file", self.config))
        for what, path in targets:
            parent = nearest(os.path.realpath(path))
            if parent.stat().st_uid != me:
                raise Stop(f"the {what} {path} belongs to another account. {hint}")

    def read_config(self):
        try:
            raw, value = read_object(self.config)
        except (OSError, ValueError) as error:
            raise Stop(f"{self.config} cannot be read as a JSON object ({error}). Nothing is changed; correct the file.") from None
        code_nav = value.get("code_nav", {})
        if not isinstance(code_nav, dict) or not isinstance(code_nav.get("backend", {}), dict):
            raise Stop(f"`code_nav` or `code_nav.backend` in {self.config} is not an object. Nothing is changed; correct the file.")
        return raw, value

    def config_blocker(self):
        real = Path(os.path.realpath(self.config))
        parent = nearest(real.parent)
        if not os.access(parent, os.W_OK | os.X_OK):
            return f"{parent} is not writable"
        if real.exists() and not os.access(real, os.W_OK):
            return f"{self.config} is not writable"
        owner = (real if real.exists() else parent).stat()
        if os.geteuid() != 0 and (owner.st_uid != os.geteuid() or owner.st_gid not in {os.getegid(), *os.getgroups()}):
            return f"a new {self.config} cannot keep its owner and group"
        return None

    def mode(self):
        found = "off"
        for path in (self.config, Path(self.project) / ".bee" / "config.json", Path(self.project) / ".bee" / "config.local.json"):
            with contextlib.suppress(OSError, ValueError, AttributeError):
                found = read_object(path)[1].get("code_nav", {}).get("mode", found)
        return found if found in ("off", "auto", "shadow") else "off"

    def assess(self):
        raw, config = self.read_config()
        backend = dict(config.get("code_nav", {}).get("backend", {}))
        if backend and backend.get("kind", "swelsp") != "swelsp":
            raise Stop(f"{self.config} names another backend. It is kept as it is.")
        named, _ = self.capabilities({})
        groups = [group for group in GROUPS if named.intersection(group.ids)]
        states, reasons = {}, {}
        for key in dict.fromkeys(("python", *(key for group in groups for key in group.keys))):
            value = backend.get(key)
            ours = isinstance(value, str) and (marked_folder(value) is not None or self.missing_below_folder(value))
            found = self.problem(key, backend, ours) if key in backend else None
            states[key] = key_state(key in backend, found, ours)
            if found:
                reasons[key] = f"{key} {value}: {found}"
        if states["python"] == "owner":
            _, rows = self.capabilities(backend)
            for name in ("python", "swelsp-workspace", "serena-agent"):
                row = rows.get(name, {})
                say(f"{name}: version {row.get('version')}, {'passes' if row.get('ok') else 'does not pass'}")
            raise Stop(f"{reasons['python']}. You named it, so it is kept as it is and nothing is installed.")
        if states["python"] == "keep" and marked_folder(backend["python"]) is None:
            _, rows = self.capabilities(backend)
            if not all(rows.get(name, {}).get("commit") for name in ("swelsp-workspace", "serena-agent")):
                say("note: the commit of your SWELSP install is not proven")
        return raw, config, backend, groups, states, reasons

    def plan(self, groups, states, reasons):
        say(f"backend folder: {self.folder}")
        say(f"config file: {self.config}")
        unnamed = [group.label for group in GROUPS if group not in groups]
        if unnamed:
            say(f"this bee does not read {', '.join(unnamed)}; nothing is installed for them")
        downloads = False
        for group in groups:
            keys = ("python", *group.keys)
            owner = [reasons[key] for key in group.keys if states[key] == "owner"]
            if owner:
                say(f"{group.label}: you named {'; '.join(owner)}. It is kept and the language is not changed.")
            elif all(states[key] == "keep" for key in keys):
                say(f"{group.label}: already there")
            else:
                downloads = True
                say(f"{group.label}: will be set up ({', '.join(key for key in keys if states[key] == 'need')})")
        if downloads:
            say("an existing folder is used when it passes. Else the download needs about 500 MB on disk, and more scratch space while gopls is built.")
        say(f"code_nav.mode is not changed (now: {self.mode()}). --no-code-nav skips this step.")

    def candidates(self, prefix):
        if not self.folder.is_dir():
            return []
        found = sorted(child for child in self.folder.iterdir() if child.is_dir() and child.name.startswith(prefix))
        return [child for child in found if not (child / UNFINISHED).exists()]

    def finished_folders(self):
        if not self.folder.is_dir():
            return []
        children = [self.folder, *sorted(child for child in self.folder.iterdir() if child.is_dir())]
        return [child for child in children if not (child / UNFINISHED).exists()]

    def missing_below_folder(self, value):
        roots = (os.path.normpath(self.folder), os.path.realpath(self.folder))
        return os.path.isabs(value) and not os.path.lexists(value) and inside(value, roots)

    def keys_of_swelsp(self, folder):
        return {"python": str(folder / "venv" / "bin" / "python")}

    def keys_of_servers(self, folder):
        modules = folder / "node" / "node_modules"
        return {
            "typescript_language_server": str(modules / "typescript-language-server" / "lib" / "cli.mjs"),
            "tsserver": str(modules / "typescript" / "lib" / "tsserver.js"),
        }

    def swelsp_problem(self, folder):
        keys = {"kind": "swelsp", **self.keys_of_swelsp(folder)}
        return self.problem("python", keys, (folder / MARKER).is_file())

    def servers_problem(self, folder, node):
        keys = {"kind": "swelsp", "node": node, **self.keys_of_servers(folder)}
        for key in ("typescript_language_server", "tsserver", "node"):
            found = self.problem(key, keys, False)
            if found:
                return f"{key}: {found}"
        return None

    def reuse_swelsp(self):
        return next((folder for folder in self.finished_folders() if self.swelsp_problem(folder) is None), None)

    def reuse_servers(self, node):
        for folder in self.finished_folders():
            if any(self.trust_problem(path) for path in self.keys_of_servers(folder).values()):
                continue
            if self.servers_problem(folder, node) is None:
                return folder
        return None

    def claim(self, base):
        number = 1
        while True:
            folder = self.folder / (base if number == 1 else f"{base}-{number}")
            number += 1
            if folder.exists():
                if not folder.is_dir():
                    continue
                if any(folder.iterdir()):
                    if not (folder / UNFINISHED).is_file():
                        continue
                    if self.unfinished(folder).get("again"):
                        say(f"an unfinished folder failed two times and is left as it is: {folder} (you can delete it)")
                        continue
            folder.mkdir(parents=True, exist_ok=True)
            if not (folder / UNFINISHED).exists():
                (folder / UNFINISHED).write_text("{}", encoding="utf-8")
            (folder / MARKER).touch()
            return folder

    def finish(self, folder):
        (folder / UNFINISHED).unlink(missing_ok=True)
        self.built.add(folder)

    def may_download(self, *programs):
        if self.blocked:
            raise Stop(f"{self.blocked}, so nothing is downloaded. Make it writable.")
        if self.shared:
            self.readable_by_others(self.folder)
            for program in programs:
                self.readable_by_others(program, run_bit=True)

    def unfinished(self, folder):
        try:
            value = json.loads((folder / UNFINISHED).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}
        return value if isinstance(value, dict) else {}

    def failed(self, folder, part):
        if (folder / UNFINISHED).is_file():
            again = self.unfinished(folder).get("failed") == part
            (folder / UNFINISHED).write_text(json.dumps({"failed": part, "again": again}), encoding="utf-8")

    def part(self, folder, name, command, cwd, env, limit):
        log = folder / "install.log"
        say(f"{name} ...")
        offset = log.stat().st_size if log.exists() else 0
        started = time.monotonic()
        code, _, err = run(command, cwd=cwd, env=env, limit=limit, log=log)
        if code != 0:
            self.failed(folder, name)
            with open(log, "rb") as handle:
                handle.seek(offset)
                text = handle.read().decode("utf-8", "replace")
            raise Stop(f"{name} failed: {last_line(err or text)}. Log: {log}")
        say(f"{name} done in {time.monotonic() - started:.0f} s")

    @contextlib.contextmanager
    def lock(self):
        import fcntl

        self.folder.mkdir(parents=True, exist_ok=True)
        with open(self.folder / ".lock", "a") as handle:
            try:
                try:
                    fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    say("another install builds in this folder; waiting for it")
                    fcntl.flock(handle, fcntl.LOCK_EX)
            except OSError as error:
                raise Stop(f"the folder {self.folder} cannot be locked: {error}") from None
            yield

    def find_node(self):
        found = self.tool("node")
        if found is None:
            raise Stop("node is not on PATH. Install node 20 or newer with npm.")
        answer = self.ask([found, "-e", "process.stdout.write(process.execPath+'\\n'+process.versions.node)"])
        lines = (answer or "").splitlines()
        if len(lines) != 2 or int(lines[1].split(".")[0]) < 20:
            raise Stop(f"{found} is not node 20 or newer. Install node 20 or newer with npm.")
        problem = self.trust_problem(lines[0])
        if problem:
            raise Stop(f"the node at {lines[0]} is not used: {problem}")
        return lines[0]

    def npm_command(self, node):
        cli = Path(os.path.realpath(node)).parent.parent / "lib" / "node_modules" / "npm" / "bin" / "npm-cli.js"
        if self.trust_problem(str(cli)) is None:
            return [node, cli]
        found = self.tool("npm")
        if found is None:
            raise Stop("npm is not found. Install npm.")
        return [found]

    def readable_by_others(self, path, run_bit=False):
        real = Path(os.path.realpath(path))
        existing = nearest(real)
        for parent in (existing, *existing.parents):
            mode = parent.stat().st_mode
            if stat.S_ISDIR(mode) and not mode & stat.S_IXOTH:
                raise Stop(f"other accounts cannot reach {path}: {parent} is closed to them. Choose another --code-nav-dir or program.")
        if real.is_file() and not real.stat().st_mode & (stat.S_IXOTH if run_bit else stat.S_IROTH):
            raise Stop(f"other accounts cannot use {path}.")

    def lock_digest(self, *names):
        return hashlib.sha256(b"".join((HERE / name).read_bytes() for name in names)).hexdigest()[:8]

    def check_built(self, folder, problem):
        if problem:
            self.failed(folder, "check")
            raise Stop(f"the built folder does not pass: {problem}. Log: {folder / 'install.log'}")
        self.finish(folder)

    def swelsp(self):
        found = self.reuse_swelsp()
        if found:
            return found
        self.may_download(sys.executable)
        python = f"py{sys.version_info.major}.{sys.version_info.minor}"
        with self.lock():
            found = self.reuse_swelsp()
            if found:
                return found
            folder = self.claim(f"swelsp-{SWELSP_COMMIT[:8]}-{self.lock_digest('build.txt', 'requirements.txt')}-{python}")
            say(f"building in {folder}")
            env = self.env()
            venv = folder / "venv" / "bin" / "python"
            pip = [venv, "-I", "-m", "pip", "install", "--disable-pip-version-check"]
            self.part(folder, "Python environment", [sys.executable, "-I", "-m", "venv", folder / "venv"], folder, env, 600)
            self.part(folder, "build tools", [*pip, "--prefer-binary", "--require-hashes", "-r", HERE / "build.txt"], folder, env, 900)
            self.part(folder, "Python packages", [*pip, "--prefer-binary", "--require-hashes", "--no-build-isolation", "-r", HERE / "requirements.txt"], folder, env, 1800)
            self.part(
                folder, "SWELSP from git (GitHub must still serve the pinned commits)",
                [*pip, "--no-deps", "--no-build-isolation", "--force-reinstall",
                 f"swelsp-workspace @ {SWELSP_GIT}@{SWELSP_COMMIT}", f"serena-agent @ {SERENA_GIT}@{SERENA_COMMIT}"],
                folder, env, 1800,
            )
            self.checks.clear()
            self.check_built(folder, self.swelsp_problem(folder))
            return folder

    def servers(self, node):
        found = self.reuse_servers(node)
        if found:
            return found
        npm = self.npm_command(node)
        self.may_download(node)
        with self.lock():
            found = self.reuse_servers(node)
            if found:
                return found
            folder = self.claim(f"typescript-{SERVER_VERSION}-{TYPESCRIPT_VERSION}-{self.lock_digest('package.json', 'package-lock.json')}")
            (folder / "node").mkdir(exist_ok=True)
            for name in ("package.json", "package-lock.json"):
                shutil.copyfile(HERE / name, folder / "node" / name)
            self.part(folder, "TypeScript server", [*npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund"], folder / "node", self.env(), 900)
            self.checks.clear()
            self.check_built(folder, self.servers_problem(folder, node))
            return folder

    def rust_toolchain(self):
        rustc = self.tool("rustc")
        if rustc is None:
            raise Stop("rustc is not on PATH. Install the Rust toolchain.")
        sysroot = self.ask([rustc, "--print", "sysroot"])
        if not sysroot or not os.path.isabs(sysroot):
            raise Stop(f"{rustc} gave no sysroot. Install a Rust toolchain.")
        found = {}
        for name in ("cargo", "rustc"):
            path = os.path.join(sysroot, "bin", name)
            problem = self.trust_problem(path) or self.own_problem(name, path)
            if problem:
                raise Stop(f"{name} at {path}: {problem}. Install the Rust toolchain with {name}.")
            found[name] = path
        if not os.path.isdir(os.path.join(sysroot, "lib", "rustlib", "src", "rust", "library")):
            say("note: names of the Rust standard library do not resolve; `rustup component add rust-src` adds them")
        return found

    def rust_analyzer(self):
        def usable():
            for folder in self.candidates("rust-analyzer-"):
                path = str(folder / "rust-analyzer")
                if not self.trust_problem(path) and not self.own_problem("rust_analyzer", path):
                    return path
            return None

        found = usable()
        if found:
            return found
        system = "darwin" if sys.platform == "darwin" else "linux"
        triple = rust_triple(system, platform.machine(), platform.libc_ver()[0])
        pins = dict(line.split() for line in (HERE / "rust-analyzer.txt").read_text(encoding="utf-8").splitlines() if line.strip())
        if triple not in pins:
            raise Stop(f"there is no pinned rust-analyzer for this machine ({triple or platform.machine()}).")
        self.may_download()
        with self.lock():
            found = usable()
            if found:
                return found
            folder = self.claim(f"rust-analyzer-{RUST_ANALYZER_RELEASE}")
            say(f"rust-analyzer {RUST_ANALYZER_RELEASE} download ...")
            packed = folder / "rust-analyzer.gz"
            url = f"{RUST_ANALYZER_URL}/{RUST_ANALYZER_RELEASE}/rust-analyzer-{triple}.gz"
            deadline = time.monotonic() + 900
            try:
                with urllib.request.urlopen(url, timeout=60) as source, open(packed, "wb") as target:
                    for block in iter(lambda: source.read(1 << 20), b""):
                        target.write(block)
                        if time.monotonic() > deadline:
                            raise OSError("no end after 900 seconds")
            except (OSError, http.client.HTTPException) as error:
                self.failed(folder, "download")
                raise Stop(f"the download of rust-analyzer failed: {error}") from None
            if sha256_of(packed) != pins[triple]:
                self.failed(folder, "hash")
                raise Stop(f"the download of rust-analyzer has a wrong SHA-256. It is not used: {packed}")
            path = folder / "rust-analyzer"
            with gzip.open(packed, "rb") as source, open(path, "wb") as target:
                shutil.copyfileobj(source, target)
            path.chmod(0o755)
            packed.unlink()
            (folder / MARKER).write_text(sha256_of(path), encoding="utf-8")
            problem = self.own_problem("rust_analyzer", str(path))
            if problem:
                self.failed(folder, "version")
                raise Stop(f"the unpacked rust-analyzer does not pass: {problem}")
            self.finish(folder)
            return str(path)

    def go_toolchain(self):
        go = self.tool("go")
        if go is None:
            raise Stop("go is not on PATH. Install Go 1.21 or newer.")
        answer = self.ask([go, "env", "GOROOT"], GOTOOLCHAIN="local")
        real = os.path.join(answer or "", "bin", "go")
        problem = self.trust_problem(real)
        if problem:
            raise Stop(f"the go of {go}: {problem}. Install Go 1.21 or newer.")
        version = re.match(r"go(\d+)\.(\d+)", self.ask([real, "env", "GOVERSION"], GOTOOLCHAIN="local") or "")
        if not version or (int(version[1]), int(version[2])) < (1, 21):
            raise Stop(f"{real} is older than Go 1.21. Install Go 1.21 or newer.")
        return real

    def gopls(self, go):
        def usable():
            for folder in self.candidates("gopls-"):
                path = str(folder / "gopls")
                if not self.trust_problem(path) and not self.own_problem("gopls", path):
                    return path
            return None

        found = usable()
        if found:
            return found
        user = {name: os.environ[name] for name in ("GOPROXY", "GOENV", "XDG_CONFIG_HOME") if name in os.environ}
        proxy = self.ask([go, "env", "GOPROXY"], GOTOOLCHAIN="local", **user) or "https://proxy.golang.org,direct"
        listed = {}
        for line in (HERE / "gopls-modules.txt").read_text(encoding="utf-8").splitlines():
            if line.strip():
                module, version, digest = line.split()
                listed[module] = (version, digest)
        self.may_download()
        with self.lock():
            found = usable()
            if found:
                return found
            folder = self.claim(f"gopls-{GOPLS_VERSION}")
            scratch = self.scratch("go")
            env = self.env(
                first=[Path(go).parent], GOENV="off", GOPROXY=proxy, GOSUMDB="sum.golang.org", GOFLAGS="-modcacherw",
                GOTOOLCHAIN="auto", GOBIN=str(folder), GOPATH=str(scratch / "path"), GOCACHE=str(scratch / "cache"),
                GOPRIVATE="", GONOSUMDB="", GONOPROXY="", GOINSECURE="",
            )
            self.part(folder, "gopls", [go, "install", f"{GOPLS_MODULE}@{GOPLS_VERSION}"], scratch, env, 1800)
            path = str(folder / "gopls")
            code, report, err = run([go, "version", "-m", path], cwd="/", env=self.env(GOTOOLCHAIN="local"), limit=120)
            problem = last_line(err) if code != 0 else gopls_modules_problem(report, listed)
            if problem:
                self.failed(folder, "modules")
                raise Stop(f"the built gopls is not used: {problem}")
            self.finish(folder)
            return path

    def prove(self, backend, group):
        if not hasattr(self, "proof_root"):
            self.proof_root = self.git_project("proof", PROOF_FILES)
        root = self.proof_root
        env = self.env(BEEHIVE_CONFIG_DIR=self.bee_config(backend, mode="auto", start_secs=120, query_secs=60))
        say(f"one real question for {group.label} ...")
        try:
            code, out, err = run([self.bee, "nav", "references", "--file", group.file, "--symbol", group.symbol, "--json"], cwd=root, env=env, limit=300)
        finally:
            run([self.bee, "nav", "stop"], cwd=root, env=env, limit=60)
        try:
            answer = json.loads(out)
            notes = answer["notes"]
            if marked_folder(backend["python"]) is None:
                notes = [note for note in notes if note != "commit not proven by the install"]
            good = answer["status"] == "ok" and answer["backend"]["name"] == "swelsp" and not notes
            why = None if good else " ".join(str(part) for part in (answer["status"], answer.get("reason") or "", *notes) if part)
        except (ValueError, KeyError, TypeError):
            why = last_line(err or out or f"exit code {code}")
        return why

    def keys_for(self, group, backend, states, python, node_path):
        need = [key for key in group.keys if states[key] == "need"]
        found = {}
        if "node" in need:
            found["node"] = node_path()
        if group.name == "script" and {"typescript_language_server", "tsserver"} & set(need):
            made = self.keys_of_servers(self.servers(node_path()))
            found.update({key: value for key, value in made.items() if key in need})
        if group.name == "python" and "pyright" in need:
            found["pyright"] = self.pyright_of(python)
            if found["pyright"] is None:
                owner = "the venv of the owner" if marked_folder(python) is None else "the venv"
                raise Stop(f"{owner} has no pyright {PYRIGHT_VERSION}. To add it: {python} -m pip install pyright=={PYRIGHT_VERSION}")
        if group.name == "rust":
            tools = self.rust_toolchain() if {"cargo", "rustc"} & set(need) else {}
            found.update({key: value for key, value in tools.items() if key in need})
            if "rust_analyzer" in need:
                found["rust_analyzer"] = self.rust_analyzer()
        if group.name == "go":
            go = self.go_toolchain() if "go" in need else backend["go"]
            if "go" in need:
                found["go"] = go
            if "gopls" in need:
                found["gopls"] = self.gopls(go)
        return found

    def question_failure(self, group, candidate, why):
        folders = {marked_folder(candidate[key]) for key in ("python", *group.keys) if key in candidate}
        old = sorted(str(folder) for folder in folders if folder and folder not in self.built)
        text = f"absent: the real question did not get an answer ({' '.join(why.split())})"
        if old:
            text += f". The finished folder is kept; you can delete it to build it again: {', '.join(old)}"
        return text

    def install(self, backend, groups, states, reasons):
        additions, results = {}, {}
        node = None

        def node_path():
            nonlocal node
            if node is None:
                node = backend["node"] if states.get("node") == "keep" else self.find_node()
                self.link("node", node)
            return node

        wanted = []
        for group in groups:
            owner = [reasons[key] for key in group.keys if states[key] == "owner"]
            if owner:
                results[group.name] = f"absent: you named {'; '.join(owner)}"
            elif all(states[key] == "keep" for key in ("python", *group.keys)):
                results[group.name] = "already there"
            else:
                wanted.append(group)
        if not wanted:
            return additions, results

        if states["python"] == "keep":
            python = backend["python"]
        else:
            python = self.keys_of_swelsp(self.swelsp())["python"]
            additions["python"] = python

        ready = []
        for group in wanted:
            try:
                ready.append((group, self.keys_for(group, backend, states, python, node_path)))
            except Stop as stop:
                results[group.name] = f"absent: {stop}"
            except Exception as error:
                results[group.name] = f"absent: {type(error).__name__}: {error}"

        candidate = {"kind": "swelsp", **backend, **additions}
        for _, found in ready:
            candidate.update(found)
        for group, found in ready:
            try:
                why = self.prove(candidate, group)
                if why:
                    results[group.name] = self.question_failure(group, candidate, why)
                    continue
            except Stop as stop:
                results[group.name] = f"absent: {stop}"
                continue
            except Exception as error:
                results[group.name] = f"absent: {type(error).__name__}: {error}"
                continue
            results[group.name] = "ready"
            additions.update(found)

        if "ready" not in results.values():
            additions = {}
        return additions, results

    def write(self, raw, config, additions):
        now_raw, now = self.read_config()
        if now_raw != raw:
            config = now
            current = config.get("code_nav", {}).get("backend", {})
            first = json.loads(raw).get("code_nav", {}).get("backend", {}) if raw else {}
            for key in list(additions):
                if key in current and current[key] not in (first.get(key), additions[key]):
                    say(f"{key} changed while the step ran; the new value is kept")
                    del additions[key]
        merged = with_backend(config, additions)
        real = Path(os.path.realpath(self.config))
        real.parent.mkdir(parents=True, exist_ok=True)
        old = real.stat() if real.exists() else None
        owner = old or real.parent.stat()
        handle, temporary = tempfile.mkstemp(prefix=".config.", suffix=".tmp", dir=real.parent)
        try:
            with os.fdopen(handle, "w", encoding="utf-8") as target:
                target.write(json.dumps(merged, indent=2, ensure_ascii=False) + "\n")
                target.flush()
                os.fsync(target.fileno())
            os.chmod(temporary, stat.S_IMODE(old.st_mode) if old else 0o644)
            made = os.stat(temporary)
            if (made.st_uid, made.st_gid) != (owner.st_uid, owner.st_gid):
                os.chown(temporary, owner.st_uid, owner.st_gid)
            os.replace(temporary, real)
        finally:
            with contextlib.suppress(FileNotFoundError):
                os.unlink(temporary)

    def report(self, groups, results):
        for group in GROUPS:
            if group not in groups:
                say(f"{group.label}: this bee does not read it")
            elif results[group.name].startswith("absent"):
                say(f"{group.label}: {' '.join(results[group.name].split())}. {RETRY}")
            else:
                say(f"{group.label}: {results[group.name]}")

    def unnamed_folders(self, config):
        named = [value for value in config.get("code_nav", {}).get("backend", {}).values() if isinstance(value, str)]
        if self.folder.is_dir():
            for child in sorted(self.folder.iterdir()):
                if child.is_dir() and (child / MARKER).exists() and not any(inside(value, (str(child),)) for value in named):
                    say(f"the config does not name this folder, you can delete it: {child}")

    def main(self, plan_only):
        if any(os.environ.get(name, "").strip() for name in AGENT_SIGNS):
            say("skipped: this is an agent session. An agent never installs a backend. Run the install command in your own shell.")
            return
        if not (sys.platform.startswith("linux") or sys.platform == "darwin"):
            say("skipped: `bee nav` has no support on this platform. It works on Linux and macOS.")
            return
        if inside(str(HERE), self.roots) or self.walk(self.bee)[1]:
            raise Stop("the bee source is inside the project, so none of its programs is used. Run the installer from a source outside the project.")
        if self.walk(self.work)[1]:
            raise Stop(f"the scratch folder {self.work} is inside the project, so no program runs there. Set TMPDIR to a folder outside the project.")
        self.account()
        raw, config, backend, groups, states, reasons = self.assess()
        if plan_only:
            self.plan(groups, states, reasons)
            return
        self.blocked = blocked = self.config_blocker()
        additions, results = self.install(backend, groups, states, reasons)
        if additions:
            if self.shared:
                for key, value in additions.items():
                    self.readable_by_others(value, run_bit=key in ("python", "node", "rust_analyzer", "gopls", "cargo", "rustc", "go"))
            if blocked:
                self.report(groups, results)
                wanted = json.dumps({"code_nav": {"backend": {"kind": "swelsp", **additions}}}, indent=2, ensure_ascii=False)
                raise Stop(f"{blocked}. The backend is ready; add this to {self.config}:\n{wanted}")
            self.write(raw, config, additions)
        self.report(groups, results)
        _, final = self.read_config()
        ready = [group.label for group in groups if results[group.name] in ("ready", "already there")]
        if additions:
            say(f"ready: {', '.join(ready)}. Config: {self.config}")
        elif len(ready) == len(groups):
            say(f"already set up, nothing installed. Config: {self.config}")
        else:
            say(f"the config is not changed: {self.config}")
        mode = self.mode()
        say(f"code_nav.mode is {mode}." + (" To turn it on for one checkout: bee config set --key code_nav.mode --value auto --local" if mode == "off" else ""))
        self.unnamed_folders(final)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bee", required=True)
    parser.add_argument("--project", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--dir", default="")
    parser.add_argument("--plan", action="store_true")
    options = parser.parse_args()
    os.umask(0o022)
    for name in (signal.SIGHUP, signal.SIGTERM):
        if signal.getsignal(name) != signal.SIG_IGN:
            signal.signal(name, end_on_signal)
    try:
        Setup(options).main(options.plan)
        return
    except Stop as stop:
        reason = str(stop)
    except KeyboardInterrupt:
        reason = "you stopped the step."
    except Ended as ended:
        reason = f"the step got {ended}."
    except Exception as error:
        reason = f"{type(error).__name__}: {error}"
    with contextlib.suppress(OSError):
        say(f"not set up: {reason}")
        if not options.plan:
            say(f"bee itself is installed. {RETRY}")


if __name__ == "__main__":
    main()
