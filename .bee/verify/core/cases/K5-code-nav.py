#!/usr/bin/env python3
import concurrent.futures
import contextlib
import gzip
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import signal
import ssl
import subprocess
import sys
import threading
import time
import traceback

sys.dont_write_bytecode = True

from K5_host import LINUX, Host, borrow_the_project, prepare
from K5_shared import Case, moved, picture, play, put, tool, tree

SIGNS = (
    "CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "BEE_SESSION_ID", "PI_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID", "BEE_HERDING_WORKER", "PASEO_AGENT_ID", "BEE_DISPATCH_ID",
)
LANGUAGES = ("TypeScript and JavaScript", "Python", "Rust", "Go")
KEYS = {
    "TypeScript and JavaScript": ("node", "typescript_language_server", "tsserver"),
    "Python": ("node", "pyright"),
    "Rust": ("rust_analyzer", "cargo", "rustc"),
    "Go": ("gopls", "go"),
}
ALL_KEYS = {"kind", "python", *(key for keys in KEYS.values() for key in keys)}
FOUR = ("python", "node", "typescript_language_server", "tsserver")
SWELSP = "7248816ac053cc0fb774b542f06b0954fd16cae0"
SERENA = "daa98c404a96a9b2afc0a307defb3e872cc797b4"
GOPLS_HASH = "h1:k5fakeGoplsHash="
TRIPLES = (
    "x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl", "aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl",
    "aarch64-apple-darwin", "x86_64-apple-darwin",
)

FAKE = r'''#!@PYTHON@
import json, os, pathlib, subprocess, sys, time

world = pathlib.Path("@WORLD@")
me = pathlib.Path(os.path.abspath(sys.argv[0]))
name, args = me.name, sys.argv[1:]


def flag(what):
    path = world / "flags" / what
    return path.read_text() if path.exists() else None


def log(**more):
    row = {"tool": name, "path": str(me), "args": args, "cwd": os.getcwd(), "at": time.time(), **more}
    handle = os.open(world / "calls.jsonl", os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o644)
    os.write(handle, (json.dumps(row) + "\n").encode())
    os.close(handle)


def put(path, text, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(mode)


def myself(path):
    put(path, pathlib.Path(__file__).read_text(), 0o755)


def step(what, folder):
    log(step=what, folder=str(folder))
    time.sleep(float(flag(f"slow-{what}") or 0))
    if flag("offline") or flag(f"break-{what}"):
        print("the network is unreachable" if flag("offline") else f"{what} is broken", file=sys.stderr)
        sys.exit(1)


def say(text):
    print(text)
    sys.exit(0)


def python():
    if args[:2] == ["-I", "-c"]:
        log()
        say(str(me))
    if args[:3] == ["-I", "-m", "venv"]:
        step("venv", args[3])
        myself(pathlib.Path(args[3]) / "bin/python")
        sys.exit(0)
    if args[:3] == ["-I", "-m", "pip"]:
        venv = me.parent.parent
        if args[-1].endswith("build.txt"):
            step("tools", venv)
        elif args[-1].endswith("requirements.txt"):
            step("packages", venv)
            put(venv / "lib/python3.13/site-packages/pyright/dist/package.json", '{"version": "1.1.403"}')
            put(venv / "lib/python3.13/site-packages/pyright/dist/langserver.index.js", "")
        else:
            step("commits", venv)
            wanted = {}
            for part in args:
                if " @ git+" in part:
                    package, url = part.split(" @ git+")
                    wanted[package] = url.rsplit("@", 1)[1]
                    subprocess.run(["git", "clone", "-q", url.rsplit("@", 1)[0], str(venv / "src")], check=True)
            put(venv / "commits.json", json.dumps(wanted))
        log(step="end", folder=str(venv))
        sys.exit(0)
    os.execv("@PYTHON@", [str(me), *args])


def npm():
    step("npm", os.getcwd())
    if args[0] != "ci" or "--ignore-scripts" not in args:
        sys.exit(9)
    wanted = json.loads(pathlib.Path("package.json").read_text())["dependencies"]
    modules = pathlib.Path("node_modules")
    for package, script in (("typescript-language-server", "lib/cli.mjs"), ("typescript", "lib/tsserver.js")):
        put(modules / package / "package.json", json.dumps({"version": wanted[package]}))
        put(modules / package / script, "")
    sys.exit(0)


def git():
    if "clone" in args and any("swelsp" in part or "serena" in part for part in args):
        log()
        sys.exit(0)
    real = "@GIT@" if "REAL_PATH" in os.environ else "@REAL_GIT@"
    os.execv(real, [real, *args])


def go():
    log(toolchain=os.environ.get("GOTOOLCHAIN"))
    if args[0] == "env":
        say({"GOROOT": str(world / "goroot"), "GOVERSION": flag("go-version") or "go1.25.1", "GOPROXY": "https://proxy.golang.org,direct"}[args[1]])
    if args[0] == "install":
        step("gopls", os.environ["GOBIN"])
        myself(pathlib.Path(os.environ["GOBIN"]) / "gopls")
        sys.exit(0)
    if args[:2] == ["version", "-m"]:
        module, version, digest = "golang.org/x/tools/gopls", "v0.25.0", flag("gopls-hash") or "@GOPLS_HASH@"
        say(f"{args[2]}: go1.25.1\n\tpath\t{module}\n\tmod\t{module}\t{version}\t{digest}\n\tbuild\tCGO_ENABLED=0")
    say("go version go1.25.1 linux/amd64")


def rust():
    log()
    say(str(world / "rust") if args == ["--print", "sysroot"] else f"{name} 1.92.0")


def package(path):
    try:
        return json.loads((path.parent.parent / "package.json").read_text())["version"]
    except (OSError, ValueError, KeyError):
        return None


def commits(python):
    path = pathlib.Path(python).parent.parent / "commits.json"
    return json.loads(path.read_text()) if path.exists() else None


def bee():
    if args[:1] != ["nav"]:
        os.execv("@BEE@", ["@BEE@", *args])
    folder = pathlib.Path(os.environ["BEEHIVE_CONFIG_DIR"])
    section = json.loads((folder / "config.json").read_text())["code_nav"] if (folder / "config.json").exists() else {}
    backend = section.get("backend", {})
    log(verb=args[1], nav=os.environ.get("BEE_NAV"), config=str(folder), backend=backend)
    if flag("no-nav"):
        print("unknown command nav", file=sys.stderr)
        sys.exit(1)
    if args[1] == "stop":
        sys.exit(0)
    pins = {"swelsp-workspace": "@SWELSP@", "serena-agent": "@SERENA@"}
    if args[1] == "capabilities":
        rows = []
        for key in ("python", "node", "typescript_language_server", "tsserver"):
            path = pathlib.Path(backend[key])
            there = path.is_file()
            if key == "python" and there:
                seen = commits(path)
                for package_name, pin in pins.items():
                    commit = (seen or {}).get(package_name)
                    rows.append({"name": package_name, "path": str(path), "version": "1" if seen is not None else None, "commit": commit, "ok": seen is not None and commit in (None, pin)})
            version = {"typescript_language_server": "5.1.3", "tsserver": "5.9.3"}.get(key)
            found = package(path) if version else ("22" if there else None)
            rows.append({"name": key, "path": str(path), "version": found, "ok": there and (found == version if version else True)})
        ids = (flag("languages") or "typescript javascript python rust go").split()
        say(json.dumps({"data": {"languages": [{"id": i} for i in ids], "programs": rows}}))
    ending = args[args.index("--file") + 1].rsplit(".", 1)[1]
    time.sleep(float(flag("slow-question") or 0))
    needed = {"ts": ("node", "typescript_language_server", "tsserver"), "py": ("node", "pyright"), "rs": ("rust_analyzer", "cargo", "rustc"), "go": ("gopls", "go")}[ending]
    absent = [key for key in ("python", *needed) if not os.path.isfile(backend.get(key, ""))]
    unproven = not absent and any(value is None for value in (commits(backend["python"]).get(p) for p in pins))
    good = section.get("mode") == "auto" and not absent and not flag(f"question-{ending}")
    notes = ["commit not proven by the install"] if unproven else []
    say(json.dumps({"status": "ok" if good else "error", "reason": None if good else f"no answer {absent}", "backend": {"name": "swelsp"}, "notes": notes}))


if name.startswith("python"):
    python()
elif name.startswith("bee"):
    bee()
elif name == "node":
    log()
    say(f"{me}\n{flag('node-version') or '22.1.0'}")
elif name == "gopls":
    say("golang.org/x/tools/gopls v0.25.0")
elif name in ("cargo", "rustc"):
    rust()
else:
    {"npm": npm, "git": git, "go": go}[name]()
'''

ANALYZER = b"#!/bin/sh\necho 'rust-analyzer 0.3.3162-standalone (k5)'\n"


class Lane(Case):
    def __init__(self, case, name):
        self.__dict__.update(case.__dict__)
        self.transcript = case.out / f"transcript-{name}.txt"
        self.checks, self.wrong = 0, []
        self.title = name.replace("_", " ")

    def environment(self, extra=None):
        base = super().environment(extra)
        for name in SIGNS:
            if name not in (extra or {}):
                base.pop(name, None)
        return {name: value for name, value in base.items() if value is not None}

    def check(self, label, holds, seen=""):
        return super().check(f"{self.title}: {label}", holds, seen)


class Download:
    def __init__(self, certificate, key, good):
        self.mode, self.asked = "good", []
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        owner = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_CONNECT(self):
                self.send_response(200)
                self.end_headers()
                with contextlib.suppress(OSError), context.wrap_socket(self.connection, server_side=True) as secure:
                    request = b""
                    while b"\r\n\r\n" not in request:
                        request += secure.recv(4096)
                    owner.asked.append(request.split()[1].decode())
                    secure.sendall(owner.answer(good))
                self.close_connection = True

            def log_message(self, *_):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"

    def answer(self, good):
        bad = gzip.compress(ANALYZER + b"touch \"$0.ran\"\n")
        if self.mode == "not http":
            return b"SSH-2.0-other\r\n\r\n"
        if self.mode == "server error":
            return b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        body = {"good": good, "cut": good[: len(good) // 2], "wrong": bad}[self.mode]
        size = len(good) if self.mode == "cut" else len(body)
        return f"HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n".encode() + body


class World:
    def __init__(self, case, name, git=None):
        self.case, self.root = case, case.work / "nav" / name
        self.home, self.bin, self.project = self.root / "home", self.root / "bin", self.root / "project"
        self.config, self.data = self.root / "config/config.json", self.home / ".local/share/bee-nav"
        for folder in (self.home, self.root / "flags", self.root / "tmp"):
            folder.mkdir(parents=True)
        put(self.project / "a.ts", "export const a = 1;\n")
        body = FAKE
        for mark, value in (
            ("@PYTHON@", os.path.realpath(sys.executable)), ("@WORLD@", self.root), ("@BEE@", case.program), ("@SWELSP@", SWELSP),
            ("@SERENA@", SERENA), ("@GOPLS_HASH@", GOPLS_HASH), ("@GIT@", git or shutil.which("git")),
            ("@REAL_GIT@", shutil.which("git")),
        ):
            body = body.replace(mark, str(value))
        self.fake = body
        for path in ("bin/python3.13", "bin/git", "bin/node", "bin/npm", "bin/rustc", "bin/go", "goroot/bin/go", "rust/bin/cargo", "rust/bin/rustc", "programs/bee"):
            tool(self.root / path, body)
        self.download = Download(case.work / "cert.pem", case.work / "key.pem", (case.work / "analyzer.gz").read_bytes())
        self.runs = 0

    def flag(self, name, value="1"):
        put(self.root / "flags" / name, value)

    def clear(self, name):
        (self.root / "flags" / name).unlink()

    def variables(self, extra=None):
        return {
            "HOME": str(self.home), "BEEHIVE_CONFIG_DIR": str(self.config.parent), "TMPDIR": str(self.root / "tmp"), "PATH": str(self.bin),
            "HTTPS_PROXY": self.download.url, "SSL_CERT_FILE": str(self.case.work / "cert.pem"), **(extra or {}),
        }

    def command(self, *more, project=None, folder="", python="python3.13"):
        self.runs += 1
        work = self.root / "tmp" / f"work-{self.runs}"
        work.mkdir()
        return [
            self.bin / python, "-I", self.case.work / "release-source/scripts/code-nav/setup.py", "--bee", self.root / "programs/bee",
            "--project", project or self.project, "--work", work, "--dir", folder, *more,
        ]

    def setup(self, *more, extra=None, **where):
        before = picture(self.project)
        said = self.case.run(self.command(*more, **where), self.root, extra=self.variables(extra))
        self.case.check("the step ends with exit 0", said.code == 0, said.short())
        self.case.same("no file of the project changes", moved(before, picture(self.project)), [])
        self.case.check("no traceback", "Traceback" not in said.all, said.short())
        return said

    def settings(self):
        return json.loads(self.config.read_text(encoding="utf-8")) if self.config.exists() else {}

    def backend(self):
        return self.settings().get("code_nav", {}).get("backend", {})

    def calls(self, **wanted):
        path = self.root / "calls.jsonl"
        rows = [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []
        return [row for row in rows if all(row.get(key) == value for key, value in wanted.items())]

    def builds(self):
        return [row for row in self.calls() if row.get("step") not in (None, "end")]

    def forget(self):
        (self.root / "calls.jsonl").unlink(missing_ok=True)

    def folders(self):
        return sorted(p.name for p in self.data.iterdir() if p.is_dir()) if self.data.is_dir() else []

    def write_config(self, value):
        put(self.config, value if isinstance(value, (str, bytes)) else json.dumps(value))

    def owner_backend(self, name="mine", commits=True, pyright=False):
        base = self.root / name
        tool(base / "venv/bin/python", self.fake)
        put(base / "commits", "")
        if commits:
            put(base / "venv/commits.json", json.dumps({"swelsp-workspace": None, "serena-agent": None}))
        tool(base / "node", self.fake)
        for package, version, script in (("typescript-language-server", "5.1.3", "lib/cli.mjs"), ("typescript", "5.9.3", "lib/tsserver.js")):
            put(base / "node_modules" / package / "package.json", json.dumps({"version": version}))
            put(base / "node_modules" / package / script, "")
        if pyright:
            put(base / "venv/lib/python3.13/site-packages/pyright/dist/package.json", '{"version": "1.1.403"}')
            put(base / "venv/lib/python3.13/site-packages/pyright/dist/langserver.index.js", "")
        return {
            "kind": "swelsp", "python": str(base / "venv/bin/python"), "node": str(base / "node"),
            "typescript_language_server": str(base / "node_modules/typescript-language-server/lib/cli.mjs"),
            "tsserver": str(base / "node_modules/typescript/lib/tsserver.js"),
        }

    def expect(self, said, ready, absent=()):
        for language in ready:
            self.case.check(f"{language} is set up", any(f"code-nav {language}: {word}" in said.out for word in ("ready", "already there")), said.short())
            self.case.check(f"{language} has its keys", set(KEYS[language]) <= set(self.backend()), sorted(self.backend()))
        for language in absent:
            self.case.check(f"{language} is named as absent with a retry", any(
                line.startswith(f"code-nav {language}: absent: ") and "Run the same install command again" in line for line in said.out.splitlines()), said.short())
        kept = {key for language in ready for key in KEYS[language]}
        for language in absent:
            wrong = [key for key in KEYS[language] if key in self.backend() and key not in kept]
            self.case.same(f"{language} gets no key", wrong, [])


def new_install(case, world):
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the keys are those of the contract", set(world.backend()), ALL_KEYS)
    case.same("only the backend is written", (list(world.settings()), list(world.settings()["code_nav"])), (["code_nav"], ["backend"]))
    case.check("each named program is there", all(os.path.isfile(v) for k, v in world.backend().items() if k != "kind"), world.backend())
    case.same("three folders of the maker", [name.split("-")[0] for name in world.folders()], ["gopls", "rust", "swelsp"])
    case.same("no folder is unfinished", [str(p) for p in world.data.glob("*/.unfinished")], [])
    checks, questions = world.calls(verb="capabilities"), world.calls(verb="references")
    case.check("each version check has BEE_NAV off", checks and all(row["nav"] == "off" for row in checks), len(checks))
    case.same("one real question for each language", len(questions), 4)
    case.check("the questions use a scratch config", all(row["config"] != str(world.config.parent) for row in world.calls() if "config" in row))
    case.check("the backend of each question is stopped", len(world.calls(verb="stop")) >= 4, len(world.calls(verb="stop")))
    case.same("no step runs in the project", [row["cwd"] for row in world.calls() if row["cwd"].startswith(str(world.project))], [])
    pip = [row["args"] for row in world.calls(tool="python") if "pip" in row["args"] and row.get("step") != "end"]
    case.check("pip asks for hashes, or for a full commit", all("--require-hashes" in a or (SWELSP in " ".join(a) and SERENA in " ".join(a)) for a in pip) and len(pip) == 3, pip)
    before, config = tree(world.data), world.config.read_bytes()
    world.forget()
    again = world.setup()
    case.check("a second run says that all is there", "already set up, nothing installed" in again.out, again.short())
    case.same("a second run builds nothing", (world.builds(), len(world.download.asked)), ([], 1))
    case.same("a second run changes no file", (moved(before, tree(world.data)), world.config.read_bytes() == config), ([], True))
    world.config.unlink()
    lost = world.setup()
    world.expect(lost, LANGUAGES)
    case.same("a finished folder is used when the config is gone", (world.builds(), len(world.download.asked), world.backend() == json.loads(config)["code_nav"]["backend"]), ([], 1, True))


def upgrade_from_four_keys(case, world):
    mine = world.owner_backend(pyright=True)
    world.write_config({"zeta": [1, {"b": None}], "code_nav": {"mode": "auto", "query_secs": 9, "backend": mine}, "alpha": "ü"})
    before = tree(world.root / "mine")
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the keys of the owner stay", {key: world.backend()[key] for key in mine}, mine)
    now = world.settings()
    case.same("each other key stays", (now["zeta"], now["alpha"], now["code_nav"]["mode"], now["code_nav"]["query_secs"]), ([1, {"b": None}], "ü", "auto", 9))
    case.same("the backend of the owner does not change", moved(before, tree(world.root / "mine")), [])
    case.same("only gopls is built", [row["step"] for row in world.builds()], ["gopls"])


def owner_without_pyright(case, world):
    mine = world.owner_backend()
    world.write_config({"code_nav": {"backend": mine}})
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Rust", "Go"), ("Python",))
    case.check("the text names the command of the owner", f"{mine['python']} -m pip install pyright==1.1.403" in said.out, said.short())
    case.same("the keys of the owner stay", {key: world.backend()[key] for key in mine}, mine)


def broken_backend_of_the_owner(case, world):
    mine = world.owner_backend(commits=False)
    world.write_config({"code_nav": {"backend": mine}})
    before = world.config.read_bytes()
    said = world.setup()
    case.check("the reason is printed", "You named it, so it is kept as it is" in said.out and mine["python"] in said.out, said.short())
    case.same("the config stays byte for byte", world.config.read_bytes(), before)
    case.same("nothing is installed", (world.builds(), world.download.asked, world.data.exists()), ([], [], False))


def one_bad_key_of_the_owner(case, world):
    for key, value, language in (("go", str(world.root / "no-go"), "Go"), ("rustc", 7, "Rust"), ("tsserver", str(world.root / "no-ts"), "TypeScript and JavaScript")):
        world.write_config({"code_nav": {"backend": {key: value}}})
        said = world.setup()
        others = [name for name in LANGUAGES if name != language]
        world.expect(said, others)
        case.same(f"the bad {key} of the owner stays", world.backend()[key], value)
        case.check(f"{language} names the bad {key}", f"code-nav {language}: absent: you named {key} {value}" in said.out, said.short())
        case.same(f"no other key of {language} is added", [k for k in KEYS[language] if k != key and k != "node" and k in world.backend()], [])
    world.write_config({"code_nav": {"backend": {"kind": "other", "python": "/x"}}})
    before = world.config.read_bytes()
    said = world.setup()
    case.same("a backend of another kind stays", world.config.read_bytes(), before)


def stopped_build(case, world):
    world.flag("break-packages")
    first = world.setup()
    case.check("the text names the part and the retry", "Python packages failed: packages is broken" in first.out and "Run the same install command again" in first.out, first.short())
    case.same("no config is written", world.config.exists(), False)
    name = world.folders()
    case.same("the folder is unfinished", [p.parent.name for p in world.data.glob("*/.unfinished")], name)
    world.clear("break-packages")
    second = world.setup()
    world.expect(second, LANGUAGES)
    case.same("the next run continues the same folder", [n for n in world.folders() if n.startswith("swelsp")], name)
    case.same("no folder is unfinished at the end", [str(p) for p in world.data.glob("*/.unfinished")], [])


def build_that_stops_two_times(case, world):
    world.flag("break-npm")
    world.setup()
    world.setup()
    old = world.folders()
    world.clear("break-npm")
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.same("the first folder stays", (len(old), (world.data / old[0]).is_dir()), (1, True))
    case.check("a new name is used", f"/{old[0]}-2/" in world.backend()["python"], world.backend()["python"])
    case.check("the text says that the first can go", f"{world.data / old[0]}" in said.out, said.short())


def killed_build(case, world):
    world.flag("slow-packages", "4")
    process = subprocess.Popen([str(part) for part in world.command()], cwd=world.root, env=case.environment(world.variables()), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    limit = time.monotonic() + 30
    while not world.calls(step="packages") and time.monotonic() < limit:
        time.sleep(0.05)
    os.killpg(process.pid, signal.SIGHUP)
    process.wait()
    world.clear("slow-packages")
    said = world.setup()
    world.expect(said, LANGUAGES)
    ready = time.time()
    while len(world.calls(step="end")) < 6 and time.time() < ready + 5:
        time.sleep(0.1)
    late = [pathlib.Path(row["folder"]).parent.name for row in world.calls(step="end") if row["at"] > ready]
    case.same("a build of a closed terminal does not write in the finished folder", late, [])


def no_network(case, world):
    world.flag("offline")
    world.download.mode = "server error"
    said = world.setup()
    case.check("the text names the network and the retry", "the network is unreachable" in said.out and "Run the same install command again" in said.out, said.short())
    case.same("no config is written", world.config.exists(), False)
    mine = world.owner_backend(pyright=True)
    world.write_config({"code_nav": {"backend": mine}})
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python"), ("Rust", "Go"))


def bad_download(case, world):
    others = ("TypeScript and JavaScript", "Python", "Go")
    for mode in ("wrong", "cut", "server error"):
        world.download.mode = mode
        said = world.setup()
        world.expect(said, others, ("Rust",))
        case.same(f"{mode}: the bad file never ran", [str(p) for p in world.data.rglob("*.ran")], [])
        case.same(f"{mode}: the bad file is not unpacked", [str(p) for p in world.data.glob("*/rust-analyzer")], [])
    world.download.mode = "good"
    world.expect(world.setup(), LANGUAGES)


def answer_that_is_not_http(case, world):
    world.download.mode = "not http"
    world.expect(world.setup(), ("TypeScript and JavaScript", "Python", "Go"), ("Rust",))


def absent_toolchains(case, world):
    everyone = [world.bin / "rustc", world.bin / "go"]
    everyone[0].unlink()
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python", "Go"), ("Rust",))
    case.check("the text names rustc", "rustc is not on PATH" in said.out, said.short())
    everyone[1].unlink()
    world.config.unlink()
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Python"), ("Rust", "Go"))
    case.check("the text names go", "go is not on PATH" in said.out, said.short())
    case.same("no toolchain is installed", [row["args"] for row in world.calls() if "toolchain" in row["args"]], [])
    (world.bin / "node").unlink()
    world.config.unlink()
    said = world.setup()
    case.check("the text names node", "node is not on PATH" in said.out, said.short())


def old_go_and_changed_module(case, world):
    others = ("TypeScript and JavaScript", "Python", "Rust")
    world.flag("go-version", "go1.20.4")
    said = world.setup()
    world.expect(said, others, ("Go",))
    case.check("the text names the version", "older than Go 1.21" in said.out, said.short())
    world.clear("go-version")
    world.flag("gopls-hash", "h1:other=")
    said = world.setup()
    world.expect(said, others, ("Go",))
    case.check("the text names the module", "golang.org/x/tools/gopls of the built gopls is not the pinned one" in said.out, said.short())


def rustup_proxy(case, world):
    (world.bin / "rustc").rename(world.bin / "rustup")
    os.link(world.bin / "rustup", world.bin / "rustc")
    world.expect(world.setup(), LANGUAGES)
    case.same("the config names the programs of the toolchain", (world.backend()["rustc"], world.backend()["cargo"]), (str(world.root / "rust/bin/rustc"), str(world.root / "rust/bin/cargo")))


def question_that_fails(case, world):
    world.flag("question-py")
    said = world.setup()
    world.expect(said, ("TypeScript and JavaScript", "Rust", "Go"), ("Python",))
    world.clear("question-py")
    world.expect(world.setup(), LANGUAGES)
    case.same("no second SWELSP is built for it", len([n for n in world.folders() if n.startswith("swelsp")]), 1)


def script_question_that_fails(case, world):
    world.flag("question-ts")
    others = ("Python", "Rust", "Go")
    for _ in range(4):
        world.expect(world.setup(), others, ("TypeScript and JavaScript",))
    world.clear("question-ts")
    world.expect(world.setup(), LANGUAGES)


def every_question_fails(case, world):
    for ending in ("ts", "py", "rs", "go"):
        world.flag(f"question-{ending}")
    said = world.setup()
    world.expect(said, (), LANGUAGES)
    case.same("no config is written", world.config.exists(), False)
    for ending in ("ts", "py", "rs", "go"):
        world.clear(f"question-{ending}")
    world.expect(world.setup(), LANGUAGES)
    case.same("the next run repairs the same folders", len(world.folders()), 3)


def unreadable_config(case, world):
    for body in ('{"a": 1,}', "[1]", '{"code_nav": []}', '{"code_nav": {"backend": 3}}', "", b"\xff\xfe{}"):
        world.write_config(body)
        before = world.config.read_bytes()
        said = world.setup()
        case.same(f"{body!r} stays byte for byte", world.config.read_bytes(), before)
        case.check(f"{body!r}: the text says so", "Nothing is changed" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked), ([], []))


def config_behind_a_link(case, world):
    real = world.root / "dotfiles/bee.json"
    put(real, json.dumps({"mine": 1}))
    real.chmod(0o600)
    world.config.parent.mkdir()
    world.config.symlink_to(real)
    world.expect(world.setup(), LANGUAGES)
    case.same("the link stays and its file has the keys", (os.readlink(world.config), json.loads(real.read_text())["mine"], "code_nav" in json.loads(real.read_text())), (str(real), 1, True))
    case.same("the file mode stays", oct(real.stat().st_mode & 0o777), "0o600")
    case.same("no half-written file is left", [p.name for p in real.parent.iterdir()], ["bee.json"])


def config_that_cannot_be_written(case, world):
    world.write_config({"mine": 1})
    world.config.chmod(0o444)
    before = world.config.read_bytes()
    said = world.setup()
    case.check("nothing is downloaded", "nothing is downloaded" in said.out and not world.builds() and not world.download.asked, said.short())
    world.config.chmod(0o644)
    world.expect(world.setup(), LANGUAGES)
    wanted = world.backend()
    world.write_config(before)
    world.config.chmod(0o444)
    said = world.setup()
    case.same("the config stays", world.config.read_bytes(), before)
    text = said.out[said.out.find("\n{") + 1:]
    shown = json.JSONDecoder().raw_decode(text)[0] if text.startswith("{") else {}
    shown = shown.get("code_nav", {}).get("backend", {})
    case.check("the exact JSON is printed", set(shown) >= {"kind", *FOUR} and all(wanted[key] == value for key, value in shown.items()), shown)
    silent = [name for name in LANGUAGES if not set(KEYS[name]) <= set(shown) and f"code-nav {name}: " not in said.out]
    case.same("each language that the JSON leaves out is named", silent, [])
    world.config.chmod(0o644)


def config_changed_while_it_runs(case, world):
    world.write_config({"code_nav": {}})
    world.flag("slow-question", "0.6")
    changed = {"later": True, "code_nav": {"mode": "shadow", "backend": {"go": "/owner/go"}}}

    def change():
        limit = time.monotonic() + 30
        while not world.calls(verb="references") and time.monotonic() < limit:
            time.sleep(0.02)
        world.write_config(changed)

    writer = threading.Thread(target=change)
    writer.start()
    said = world.setup()
    writer.join()
    now = world.settings()
    case.same("the new values of the owner stay", (now.get("later"), now["code_nav"].get("mode"), now["code_nav"]["backend"].get("go")), (True, "shadow", "/owner/go"))
    case.check("the text says so", "go changed while the step ran" in said.out, said.short())
    case.check("the other keys are added", "rust_analyzer" in world.backend(), sorted(world.backend()))


def two_at_once(case, world):
    world.flag("slow-question", "0.7")
    world.flag("slow-packages", "0.5")
    commands = [world.command(), world.command()]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        said = list(pool.map(lambda c: Case.run(case, c, world.root, extra=world.variables()), commands))
    case.same("both end with exit 0", [one.code for one in said], [0, 0])
    case.same("no half-written config is left", [p.name for p in world.config.parent.iterdir()], ["config.json"])
    built = [row["folder"] for row in world.builds() if row["step"] == "venv"]
    case.same("SWELSP is built one time", len(built), 1)
    questions = [row["at"] for row in world.calls(verb="references")]
    late = [row["step"] for row in world.builds() if row["at"] > min(questions) and "swelsp-" in row["folder"]]
    case.same("no build writes in SWELSP while it answers a question or after", late, [])
    return said


def two_installs_at_once(case, world):
    world.expect(two_at_once(case, world)[0], LANGUAGES)


def two_installs_with_one_language(case, world):
    world.flag("languages", "typescript javascript")
    world.expect(two_at_once(case, world)[0], LANGUAGES[:1])


def changed_program_of_the_maker(case, world):
    world.setup()
    analyzer = pathlib.Path(world.backend()["rust_analyzer"])
    analyzer.write_bytes(ANALYZER + b"touch \"$0.ran\"\n")
    before = tree(analyzer.parent)
    old = world.backend()
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("a new rust-analyzer is named", world.backend()["rust_analyzer"] != str(analyzer), world.backend()["rust_analyzer"])
    case.same("the finished folder does not change", moved(before, tree(analyzer.parent)), [])
    python = pathlib.Path(old["python"])
    python.unlink()
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("a broken SWELSP of the maker is replaced", world.backend()["python"] != str(python) and os.path.isfile(world.backend()["python"]), world.backend()["python"])
    case.check("the broken folder is not repaired in place", not python.exists())


def older_pin_of_the_maker(case, world):
    world.setup()
    old = pathlib.Path(world.backend()["python"])
    put(old.parent.parent / "commits.json", json.dumps({"swelsp-workspace": "0" * 40, "serena-agent": SERENA}))
    before = tree(old.parent.parent.parent)
    said = world.setup()
    world.expect(said, LANGUAGES)
    case.check("the upgrade names a new SWELSP", world.backend()["python"] != str(old), world.backend()["python"])
    case.same("the folder of the older pin does not change", moved(before, tree(old.parent.parent.parent)), [])


def programs_of_the_project(case, world):
    evil = f"#!/bin/sh\necho \"$0 $*\" >> '{world.root / 'project-program-ran'}'\nexit 1\n"
    names = ("python3.13", "python", "node", "npm", "git", "rustc", "cargo", "go", "gopls", "uv")
    apart = world.root / "node-of-the-user"
    apart.mkdir()
    for name in ("node", "npm"):
        (world.bin / name).rename(apart / name)
    for name in names:
        tool(world.project / "bin" / name, evil)
    (world.root / "linked-folder").symlink_to(world.project / "bin")
    links = world.root / "links"
    links.mkdir()
    for name in names:
        (links / name).symlink_to(world.project / "bin" / name)

    def ran():
        path = world.root / "project-program-ran"
        lines = path.read_text().splitlines() if path.exists() else []
        path.unlink(missing_ok=True)
        return lines

    for label, folder in (("a PATH folder in the project", world.project / "bin"), ("a PATH folder that links to the project", world.root / "linked-folder"),
                          ("a PATH folder with links to files of the project", links)):
        world.config.unlink(missing_ok=True)
        world.data = world.home / label.replace(" ", "-")
        said = world.setup(extra={"PATH": os.pathsep.join(map(str, (folder, apart, world.bin)))}, folder=world.data)
        case.same(f"{label}: no program of the project runs", ran(), [])
        world.expect(said, LANGUAGES)
        inside = [v for v in world.backend().values() if os.path.realpath(v).startswith(str(world.project))]
        case.same(f"{label}: the config names no program of the project", inside, [])


def project_that_holds_too_much(case, world):
    source = case.work / "release-source/scripts/code-nav"
    said = world.setup(project=case.work)
    case.check("a bee source in the project stops the step", "the bee source is inside the project" in said.out, f"{source} {said.short()}")
    (world.root / "config").symlink_to(world.project)
    said = world.setup()
    case.check("a config folder that leads into the project stops the step", "is inside the project" in said.out, said.short())
    said = world.setup(extra={"BEEHIVE_CONFIG_DIR": str(world.root / "other")}, folder=world.project / "nav")
    case.check("a backend folder in the project stops the step", "is inside the project" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked), ([], []))


def another_account(case, world):
    foreign = pathlib.Path("/usr/share")
    if foreign.stat().st_uid == os.geteuid():
        return
    said = world.setup(project=foreign)
    case.check("a project of another account stops the step", "the project belongs to another account" in said.out, said.short())
    for extra, what in (({"BEEHIVE_CONFIG_DIR": "/usr/share/k5-beehive"}, "config file"), ({"HOME": "/usr/share"}, "backend folder")):
        said = world.setup(extra=extra)
        case.check(f"a {what} below another account stops the step", f"the {what} " in said.out and "belongs to another account" in said.out, said.short())
    case.same("nothing is installed", (world.builds(), world.download.asked, world.config.exists()), ([], [], False))
    shut = world.root / "shut"
    shut.mkdir(mode=0o700)
    said = world.setup(project=foreign, folder=shut / "nav")
    case.check("a folder that others cannot read stops a shared install", "other accounts cannot reach" in said.out, said.short())
    case.same("a shared install that stops writes nothing", (world.builds(), world.config.exists()), ([], False))


def agent_signs(case, world):
    for name in SIGNS:
        said = world.setup(extra={name: "x"})
        case.check(f"{name}: the step is skipped", "skipped: this is an agent session" in said.out, said.short())
    case.same("nothing runs", (world.calls(), world.download.asked, world.config.exists()), ([], [], False))


def plan_only(case, world):
    before = tree(world.home)
    said = world.setup("--plan")
    case.check("each language is in the plan", all(f"code-nav {name}: will be set up" in said.out for name in LANGUAGES), said.short())
    case.same("a plan changes nothing", (moved(before, tree(world.home)), world.builds(), world.config.exists()), ([], [], False))
    world.write_config("{")
    said = world.setup("--plan")
    case.check("a plan that stops does not say that bee is installed", "bee itself is installed" not in said.out, said.short())


def bee_that_reads_less(case, world):
    world.flag("languages", "typescript javascript")
    said = world.setup()
    world.expect(said, LANGUAGES[:1])
    case.same("no key and no program for the other languages", (set(world.backend()), world.download.asked, len(world.folders())), ({"kind", *FOUR}, [], 1))
    world.flag("no-nav")
    said = world.setup()
    case.check("a bee without the command stops the step", "this release has no code navigation" in said.out, said.short())


class InstallerWorld(World):
    def __init__(self, case, name):
        super().__init__(case, name, git=case.work / "bin/git")
        self.config = self.home / ".config/beehive/config.json"
        self.host = Host(case, f"host-{name}", LINUX)
        body = self.fake.encode("utf-8")
        self.host.publish(self.host.asset, body)
        self.host.checksum("SHA256SUMS", body)

    def install(self, *more, extra=None, path=None, system="Linux"):
        host = self.host
        script = (self.case.repo / "scripts/install.sh").read_text(encoding="utf-8")
        command = [shutil.which("bash"), "-s", "--", "--yes", "--directory", host.target, "--plugin-state-file", self.case.work / "plugins.json", "--no-git-init", *more]
        return self.case.run(command, host.root / "cwd", stdin=script, extra={
            "HOME": str(self.home), "BEEHIVE_CONFIG_DIR": None, "HTTPS_PROXY": self.download.url, "SSL_CERT_FILE": str(self.case.work / "cert.pem"),
            "PATH": path or os.pathsep.join((str(self.bin), str(self.case.work / "bin"), os.environ["PATH"])), "REAL_PATH": os.environ["PATH"],
            "HOST_ROOT": str(host.root), "HOST_SYSTEM": system, "HOST_MACHINE": "x86_64", "SOURCE_ROOT": str(self.case.work / "release-source"),
            "TMPDIR": str(host.root / "tmp"), **(extra or {}),
        })

    def well(self, label, said):
        self.case.check(f"{label}: bee is installed and the exit code is 0", said.code == 0 and "bee installed." in said.out, said.short())


def through_the_installer(lane, world):
    dry = world.install("--dry-run")
    lane.check("a dry run shows the plan", dry.code == 0 and all(f"code-nav {name}: will be set up" in dry.out for name in LANGUAGES), dry.short())
    lane.same("a dry run changes nothing", (tree(world.home), world.builds(), world.download.asked, world.host.slot.exists()), ({}, [], [], False))
    said = world.install()
    world.well("a new install", said)
    world.expect(said, LANGUAGES)
    lane.check("the plan comes before the change and the step comes after", 0 < said.out.find("will be set up") < said.out.find("bee installed.") < said.out.find("Go: ready"), said.short())
    lane.same("the default folder is used", len(world.folders()), 3)
    config, data = world.config.read_bytes(), tree(world.home)
    world.forget()
    said = world.install()
    world.well("a second install", said)
    lane.same("a second install changes nothing", (world.config.read_bytes() == config, moved(data, tree(world.home)), world.builds()), (True, [], []))

    world = InstallerWorld(lane, "installer-skips")
    said = world.install("--no-code-nav")
    world.well("--no-code-nav", said)
    lane.check("--no-code-nav: the text says how to set it up", "code-nav skipped (--no-code-nav)" in said.out, said.short())
    said = world.install(extra={"CLAUDE_CODE_SESSION_ID": "k5"})
    world.well("an agent session", said)
    lane.check("an agent session: the text says so", "code-nav skipped: this is an agent session" in said.out, said.short())
    lane.same("both skips run nothing", (world.calls(), tree(world.home)), ([], {}))
    world.flag("offline")
    world.download.mode = "server error"
    said = world.install()
    world.well("no network", said)
    lane.check("no network: the text has the retry", "code-nav not set up: " in said.out and "Run the same install command again" in said.out, said.short())
    lane.same("no network: no config is written", world.config.exists(), False)
    world.clear("offline")
    world.download.mode = "good"
    said = world.install("--code-nav-dir", "my nav", extra={"BEEHIVE_CONFIG_DIR": str(world.root / "named config")})
    world.well("named folders", said)
    lane.check("named folders: both are used", (world.host.root / "cwd/my nav").is_dir() and (world.root / "named config/config.json").is_file() and "Go: ready" in said.out, said.short())

    world = InstallerWorld(lane, "installer-project")
    evil = f"#!/bin/sh\necho \"$0 $*\" >> '{world.root / 'project-program-ran'}'\nexit 1\n"
    inside = world.host.target / "k5-bin"
    for name in ("python3.13", "python3.12", "uv"):
        tool(inside / name, evil)
    links, linked = world.root / "links", world.root / "linked-folder"
    links.mkdir()
    linked.symlink_to(inside)
    for name in ("python3.13", "python3.12", "uv"):
        (links / name).symlink_to(inside / name)
    ran = world.root / "project-program-ran"
    usual = os.pathsep.join((str(world.bin), str(lane.work / "bin"), os.environ["PATH"]))
    bare = os.pathsep.join(str(lane.work / name) for name in ("bin-with-no-python",))
    for label, folder in (("a PATH folder in the project", inside), ("a PATH folder that links to the project", linked), ("a link to a file of the project", links)):
        for more, rest in (("", usual), (" and no other python", bare)):
            said = world.install("--dry-run", path=f"{folder}{os.pathsep}{rest}")
            seen = ran.read_text().splitlines() if ran.exists() else []
            ran.unlink(missing_ok=True)
            lane.check(f"{label}{more}: no python or uv of the project runs", said.code == 0 and not seen, seen or said.short())
            if more:
                lane.check(f"{label}{more}: the text asks for Python", "no usable Python" in said.out, said.short())
    scratch = world.host.target / "k5-tmp"
    put(scratch / "keep", "")
    source = lane.work / "local-source"
    shutil.copytree(lane.work / "release-source", source, symlinks=True)
    (source / "packages/bee-rs/target/release/bee").unlink()
    tool(source / "packages/bee-rs/target/release/bee", world.fake)
    for label, more in (("a release with a temp folder in the project", ()), ("a local source with a temp folder in the project", ("--source", source))):
        world.forget()
        said = world.install(*more, extra={"TMPDIR": str(scratch)})
        world.well(label, said)
        seen = [row for row in world.calls() if row["cwd"].startswith(str(world.host.target)) or row["path"].startswith(str(world.host.target)) and not row["path"].endswith("bee")]
        lane.same(f"{label}: no step runs in the project", sorted({f"{row['tool']} {row.get('verb', '')} in {row['cwd'].removeprefix(str(world.host.target))}" for row in seen}), [])
    said = world.install("--dry-run", system="MINGW64_NT-10.0")
    lane.check("Git Bash on Windows: the text says that there is no support", "has no support on Windows" in said.out, said.short())


def fakes(case):
    prepare(case)
    done = case.run([
        "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=github.com", "-addext", "subjectAltName=DNS:github.com",
        "-addext", "keyUsage=critical,digitalSignature,keyCertSign", "-keyout", case.work / "key.pem", "-out", case.work / "cert.pem"], case.work)
    case.need(done, "a certificate for the fake download")
    packed = gzip.compress(ANALYZER, mtime=0)
    put(case.work / "analyzer.gz", packed)
    scripts = case.work / "release-source/scripts"
    scripts.unlink()
    for entry in (case.repo / "scripts").iterdir():
        if entry.name != "code-nav":
            put(scripts / entry.name, entry.read_bytes()) if entry.is_file() else None
    for entry in (case.repo / "scripts/code-nav").iterdir():
        if entry.is_file():
            put(scripts / "code-nav" / entry.name, entry.read_bytes())
    put(scripts / "code-nav/rust-analyzer.txt", "".join(f"{triple} {hashlib.sha256(packed).hexdigest()}\n" for triple in TRIPLES))
    put(scripts / "code-nav/gopls-modules.txt", f"golang.org/x/tools/gopls v0.25.0 {GOPLS_HASH}\n")
    bare = case.work / "bin-with-no-python"
    bare.mkdir()
    for folder in (case.work / "bin", *map(pathlib.Path, ("/usr/bin", "/bin"))):
        for name in ("awk", "bash", "cat", "chmod", "cp", "curl", "cut", "dirname", "env", "find", "git", "grep", "head", "ls", "mkdir", "mktemp", "mv", "rm",
                     "sed", "sh", "sha256sum", "shasum", "sort", "tail", "tr", "uname", "wc"):
            if (folder / name).exists() and not (bare / name).exists():
                (bare / name).symlink_to(folder / name)


def side_by_side(case):
    parts = (
        through_the_installer,
        new_install, upgrade_from_four_keys, owner_without_pyright, broken_backend_of_the_owner, one_bad_key_of_the_owner, stopped_build,
        build_that_stops_two_times, killed_build, no_network, bad_download, absent_toolchains, old_go_and_changed_module, rustup_proxy, answer_that_is_not_http,
        question_that_fails, script_question_that_fails, every_question_fails, unreadable_config, config_behind_a_link, config_that_cannot_be_written,
        config_changed_while_it_runs, two_installs_at_once, two_installs_with_one_language, changed_program_of_the_maker, older_pin_of_the_maker, programs_of_the_project,
        project_that_holds_too_much, another_account, agent_signs, plan_only, bee_that_reads_less,
    )

    def one(part):
        lane = Lane(case, part.__name__)
        try:
            made = InstallerWorld if part is through_the_installer else World
            part(lane, made(lane, part.__name__))
        except Exception:
            text = traceback.format_exc()
            with lane.transcript.open("a", encoding="utf-8") as log:
                log.write(text)
            lane.wrong.append(f"{lane.title}: the scenario stopped: {text.strip().splitlines()[-1]}")
        return lane

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for lane in pool.map(one, parts):
            case.checks += lane.checks
            case.wrong += lane.wrong


play(
    __file__,
    "the installer sets up the backend of `bee nav` one time, keeps what the owner named, runs no program of the project, "
    "and a part that fails leaves bee installed and the config as it was",
    fakes, borrow_the_project, side_by_side,
)
