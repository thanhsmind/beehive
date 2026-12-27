#!/usr/bin/env python3
import contextlib
import filecmp
import gzip
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import ssl
import subprocess
import sys
import threading
import time

sys.dont_write_bytecode = True

from K5_shared import Case, contents, moved, picture, put, put_back, tool

LINUX = ("Linux", "x86_64", "bee-x86_64-unknown-linux-gnu")
MAC = ("Darwin", "arm64", "bee-aarch64-apple-darwin")
TAG = "v9.9.9"
STOP_TOOLS = ("bash", "cat", "chmod", "cp", "dirname", "env", "grep", "head", "ls", "mkdir", "mktemp", "mv", "rm", "sed", "sha256sum", "shasum", "tr")

FAKE_CURL = """#!/bin/sh
url="" dest=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) dest="$2"; shift ;;
    http*) url="$1" ;;
  esac
  shift
done
echo "$url" >> "$HOST_ROOT/curl.log"
name="${url##*/}"
if [ -f "$HOST_ROOT/release/$name.503" ]; then
  echo "curl: (22) The requested URL returned error: 503" >&2
  exit 22
elif [ "$name" = latest ]; then
  echo '<a href="https://github.com/thanhsmind/beehive/releases/tag/v9.9.9">v9.9.9</a>' > "$dest"
elif [ -f "$HOST_ROOT/release/$name" ]; then
  cp "$HOST_ROOT/release/$name" "$dest"
else
  echo "curl: (22) The requested URL returned error: 404" >&2
  exit 22
fi
"""

FAKE_GIT = """#!/bin/sh
case " $* " in
  *" clone "*)
    echo "$*" >> "$HOST_ROOT/git.log"
    for dest; do :; done
    exec cp -R "$SOURCE_ROOT" "$dest" ;;
esac
PATH="$REAL_PATH" exec git "$@"
"""

FAKE_CARGO = """#!/bin/sh
echo "$*" >> "$HOST_ROOT/cargo.log"
"""

FAKE_UNAME = """#!/bin/sh
case "$1" in
  -m) echo "$HOST_MACHINE" ;;
  *) echo "$HOST_SYSTEM" ;;
esac
"""

BAD_FILE = b'#!/bin/sh\necho ran >> "$HOST_ROOT/bad-file-ran"\n'


class Host:
    def __init__(self, case, name, system, target=None):
        self.case, self.system, self.asset = case, system[:2], system[2]
        self.root, self.target = case.work / name, target or case.root
        self.slot = self.target / ".bee/bin/bee"
        self.release = self.root / "release"
        for folder in (self.release, self.root / "cwd", self.root / "tmp"):
            folder.mkdir(parents=True)
        self.slot.unlink(missing_ok=True)

    def publish(self, name, body):
        put(self.release / name, body)

    def publish_link(self, name, path):
        (self.release / name).symlink_to(path)

    def checksum(self, name, of):
        self.publish(name, f"{hashlib.sha256(of).hexdigest()}  {self.asset}\n")

    def install(self, cargo=True, *more, code_nav=False):
        tools = self.case.work / ("bin" if cargo else "bin-with-no-cargo")
        path = f"{tools}{os.pathsep}{os.environ['PATH']}" if cargo else str(tools)
        script = (self.case.repo / "scripts/install.sh").read_text(encoding="utf-8")
        command = [
            shutil.which("bash"), "-s", "--", "--yes", "--directory", self.target,
            "--plugin-state-file", self.case.work / "plugins.json", "--no-git-init", *more,
            *([] if code_nav else ["--no-code-nav"]),
        ]
        return self.case.run(command, self.root / "cwd", stdin=script, extra={
            "PATH": path, "REAL_PATH": os.environ["PATH"], "HOST_ROOT": str(self.root), "HOST_SYSTEM": self.system[0],
            "HOST_MACHINE": self.system[1], "SOURCE_ROOT": str(self.case.work / "release-source"), "TMPDIR": str(self.root / "tmp"),
        })

    def log(self, name):
        path = self.root / name
        return path.read_text(encoding="utf-8") if path.exists() else ""

    def installed(self):
        return self.slot.read_bytes() if self.slot.exists() else b""


def local_program(case):
    slot, copy = case.root / ".bee/bin/bee", case.work / "bee"
    same = slot.is_file() and filecmp.cmp(slot, case.program, shallow=False)
    shutil.copyfile(slot if same else case.program, copy)
    copy.chmod(0o755)
    return copy


def prepare(case):
    program = local_program(case)
    source = case.light_source("release-source")
    put(source / "packages/bee-rs/Cargo.toml", "")
    built = source / "packages/bee-rs/target/release/bee"
    built.parent.mkdir(parents=True)
    built.symlink_to(program)
    shutil.copyfile(program, case.work / "good-bee")
    with (case.work / "good-bee").open("ab") as good:
        good.write(b"downloaded")
    put(case.work / "plugins.json", '{"claude":[],"codex":[]}')
    for name in ("bin", "bin-with-no-cargo"):
        for what, body in (("uname", FAKE_UNAME), ("curl", FAKE_CURL), ("git", FAKE_GIT)):
            tool(case.work / name / what, body)
    tool(case.work / "bin/cargo", FAKE_CARGO)
    for name in STOP_TOOLS:
        real = shutil.which(name)
        if real:
            (case.work / "bin-with-no-cargo" / name).symlink_to(real)


def borrow_the_project(case):
    slot = case.root / ".bee/bin/bee"
    first = contents(case.root)
    there, kept = slot.exists(), case.work / "bee"
    if there and not filecmp.cmp(slot, kept, shallow=False):
        kept = case.work / "own-bee"
        shutil.copyfile(slot, kept)

    def back():
        slot.unlink(missing_ok=True)
        if there:
            shutil.copyfile(kept, slot)
            slot.chmod(0o755)
        put_back(case.root, first)

    case.at_the_end(back)
    put(case.root / "k5-keep.txt", "mine\n")
    put(case.root / "AGENTS.md", b"# My rules\n\n" + first["AGENTS.md"])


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
    row = {"tool": name, "path": str(me), "args": args, "cwd": os.getcwd(), "pid": os.getpid(), "at": time.time(), **more}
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
    if flag(f"slow-{what}"):
        child = subprocess.Popen(["/bin/sleep", flag(f"slow-{what}")])
        log(sleeper=True, pid=child.pid)
        child.wait()
    try:
        (world / "flags" / f"once-{what}").unlink()
        print(f"{what} is broken one time", file=sys.stderr)
        sys.exit(1)
    except FileNotFoundError:
        pass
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
    if "clone" in args and any(part.startswith("https://") and ("swelsp" in part or "serena" in part) for part in args):
        log()
        sys.exit(0)
    if "init" in args:
        log()
        if args != ["init", "-q", "--template="]:
            print(f"the arguments of git init are wrong: {args}", file=sys.stderr)
            sys.exit(129)
        if not flag("real-git"):
            put(pathlib.Path(".git"), "")
            sys.exit(0)
    real = "@GIT@" if "REAL_PATH" in os.environ else "@REAL_GIT@"
    os.execv(real, [real, *args])


def go():
    log(toolchain=os.environ.get("GOTOOLCHAIN"))
    if args[0] == "env":
        say({"GOROOT": flag("goroot") or str(world / "goroot"), "GOVERSION": flag("go-version") or "go1.25.1", "GOPROXY": "https://proxy.golang.org,direct"}[args[1]])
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
    say(flag("sysroot") or str(world / "rust") if args == ["--print", "sysroot"] else f"{name} 1.92.0")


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
    if not os.path.exists(".git"):
        print("this folder is not a git project", file=sys.stderr)
        sys.exit(1)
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
    say(f"{flag('node-path') or me}\n{flag('node-version') or '22.1.0'}")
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
        if self.mode == "hang up":
            return b""
        if self.mode == "slow":
            time.sleep(20)
        if self.mode == "bad chunk":
            return b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\nzz\r\nhalf"
        if self.mode == "bad redirect":
            return b"HTTP/1.1 302 Found\r\nLocation: https://github.com:port/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        if self.mode == "server error":
            return b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        body = {"good": good, "slow": good, "cut": good[: len(good) // 2], "wrong": bad}[self.mode]
        size = len(good) if self.mode == "cut" else len(body)
        return f"HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n".encode() + body


class World:
    def __init__(self, case, name, git=None, project=None):
        self.case, self.root = case, case.work / "nav" / name
        self.home, self.bin, self.project = self.root / "home", self.root / "bin", project or self.root / "project"
        self.config, self.data = self.root / "config/config.json", self.home / ".local/share/bee-nav"
        for folder in (self.home, self.root / "flags", self.root / "tmp"):
            folder.mkdir(parents=True)
        if project is None:
            put(self.project / "a.ts", "export const a = 1;\n")
        body = FAKE
        for mark, value in (
            ("@PYTHON@", os.path.realpath(sys.executable)), ("@WORLD@", self.root), ("@BEE@", case.work / "bee"), ("@SWELSP@", SWELSP),
            ("@SERENA@", SERENA), ("@GOPLS_HASH@", GOPLS_HASH), ("@GIT@", git or shutil.which("git")),
            ("@REAL_GIT@", shutil.which("git")),
        ):
            body = body.replace(mark, str(value))
        self.fake = body
        for path in ("bin/python3.13", "bin/git", "bin/node", "bin/npm", "bin/rustc", "bin/go", "goroot/bin/go", "rust/bin/cargo", "rust/bin/rustc", "programs/bee"):
            tool(self.root / path, body)
        self.download = Download(case.work / "cert.pem", case.work / "key.pem", (case.work / "analyzer.gz").read_bytes())
        self.runs = 0
        self.scripts = case.work / "release-source/scripts/code-nav"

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
            self.bin / python, "-I", self.scripts / "setup.py", "--bee", self.root / "programs/bee",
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
        rows = [json.loads(line) for line in path.read_text().split("\n")[:-1]] if path.exists() else []
        return [row for row in rows if all(row.get(key) == value for key, value in wanted.items())]

    def builds(self):
        return [row for row in self.calls() if row.get("step") not in (None, "end")]

    def forget(self):
        (self.root / "calls.jsonl").unlink(missing_ok=True)

    def stamps(self):
        return {str(p): p.lstat().st_mtime_ns for root in (self.home, self.config.parent) for p in (root, *root.rglob("*"))}

    def start(self, *more, **where):
        return subprocess.Popen([str(part) for part in self.command(*more, **where)], cwd=self.root, env=self.case.environment(self.variables()),
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)

    def wait_for(self, seen):
        limit = time.monotonic() + 30
        while not seen() and time.monotonic() < limit:
            time.sleep(0.03)
        return self.case.check("the step comes to the point of the test", seen())

    def alive(self):
        wanted = [str(row["pid"]) for row in self.calls()]
        lines = subprocess.run(["ps", "-o", "pid=,stat=,args=", "-p", ",".join(wanted)], capture_output=True, text=True, check=False).stdout.splitlines() if wanted else []
        return [line for line in lines if " Z" not in line and (str(self.root) in line or "/bin/sleep 20" in line)]

    def all_ended(self):
        limit = time.monotonic() + 2
        while self.alive() and time.monotonic() < limit:
            time.sleep(0.05)
        return self.alive()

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


class InstallerWorld(World):
    def __init__(self, case, name, own_project=False, project=None):
        super().__init__(case, name, git=case.work / "bin/git", project=project)
        self.config = self.home / ".config/beehive/config.json"
        self.host = Host(case, f"host-{name}", LINUX, self.project if own_project else None)
        body = self.fake.encode("utf-8")
        self.host.publish(self.host.asset, body)
        self.host.checksum("SHA256SUMS", body)

    def install(self, *more, extra=None, path=None, system="Linux", target=None, cwd=None):
        host = self.host
        script = (self.case.repo / "scripts/install.sh").read_text(encoding="utf-8")
        command = [shutil.which("bash"), "-s", "--", "--yes", "--directory", target or host.target, "--plugin-state-file", self.case.work / "plugins.json", "--no-git-init", *more]
        return self.case.run(command, cwd or host.root / "cwd", stdin=script, extra={
            "HOME": str(self.home), "BEEHIVE_CONFIG_DIR": None, "HTTPS_PROXY": self.download.url, "SSL_CERT_FILE": str(self.case.work / "cert.pem"),
            "PATH": path or os.pathsep.join((str(self.bin), str(self.case.work / "bin"), os.environ["PATH"])), "REAL_PATH": os.environ["PATH"],
            "HOST_ROOT": str(host.root), "HOST_SYSTEM": system, "HOST_MACHINE": "x86_64", "SOURCE_ROOT": str(self.case.work / "release-source"),
            "TMPDIR": str(host.root / "tmp"), **(extra or {}),
        })

    def well(self, label, said):
        self.case.check(f"{label}: bee is installed and the exit code is 0", said.code == 0 and "bee installed." in said.out, said.short())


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
