import hashlib
import json
import os
import re
import select
import signal
import socket
import stat
import subprocess
import sys
import threading
import time
import tomllib

FILE_LIMIT = 2 * 1024 * 1024


class Fail(Exception):
    def __init__(self, reason, detail=""):
        super().__init__(detail or reason)
        self.reason = reason


def versions():
    from importlib import metadata

    found = {"python": sys.version.split()[0]}
    found["commits"] = {}
    for name in ("serena-agent", "swelsp-workspace"):
        found[name] = None
        found["commits"][name] = None
        try:
            package = metadata.distribution(name)
        except metadata.PackageNotFoundError:
            continue
        found[name] = package.version
        try:
            origin = json.loads(package.read_text("direct_url.json") or "{}")
            found["commits"][name] = origin.get("vcs_info", {}).get("commit_id")
        except (OSError, ValueError, AttributeError):
            pass
    return found


def identity(pid):
    if sys.platform.startswith("linux"):
        try:
            with open(f"/proc/{pid}/stat", "rb") as handle:
                fields = handle.read().rsplit(b")", 1)[1].split()
        except OSError:
            return None
        return None if fields[0] == b"Z" else fields[19].decode()
    out = subprocess.run(["/bin/ps", "-o", "stat=,lstart=", "-p", str(pid)], capture_output=True, text=True).stdout.split(None, 1)
    if len(out) != 2 or out[0].startswith("Z"):
        return None
    return out[1].strip()


def opened_path(descriptor):
    try:
        if sys.platform.startswith("linux"):
            return os.readlink(f"/proc/self/fd/{descriptor}")
        import fcntl

        held = fcntl.fcntl(descriptor, getattr(fcntl, "F_GETPATH", 50), bytes(1024))
        return os.fsdecode(held.split(b"\0", 1)[0])
    except OSError:
        return None


def parents():
    table = {}
    if sys.platform.startswith("linux"):
        for name in os.listdir("/proc"):
            if name.isdigit():
                try:
                    with open(f"/proc/{name}/stat", "rb") as handle:
                        table[int(name)] = int(handle.read().rsplit(b")", 1)[1].split()[1])
                except OSError:
                    pass
        return table
    for line in subprocess.run(["/bin/ps", "-A", "-o", "pid=,ppid="], capture_output=True, text=True).stdout.splitlines():
        pid, parent = line.split()
        table[int(pid)] = int(parent)
    return table


def signal_recorded(known, number):
    own = os.getpgrp()
    for pid, start in list(known.items()):
        if pid == os.getpid() or start is None or identity(pid) != start:
            continue
        try:
            group = os.getpgid(pid)
            if group > 1 and group != own:
                os.killpg(group, number)
            else:
                os.kill(pid, number)
        except OSError:
            pass


def watchdog(lock):
    read_end, write_end = os.pipe()
    child = os.fork()
    if child:
        os.close(read_end)
        return child, os.fdopen(write_end, "w", buffering=1)
    os.setsid()
    os.close(write_end)
    os.close(lock)
    null = os.open(os.devnull, os.O_RDWR)
    for target in (0, 1, 2):
        os.dup2(null, target)
    known = {}
    with os.fdopen(read_end) as pipe:
        for line in pipe:
            pid, _, start = line.rstrip("\n").partition(" ")
            known[int(pid)] = start
    for number in (signal.SIGTERM, signal.SIGKILL):
        until = time.monotonic() + 1.0
        while time.monotonic() < until and any(identity(pid) == start for pid, start in known.items()):
            time.sleep(0.05)
        signal_recorded(known, number)
    os._exit(0)


class Record:
    def __init__(self, config, guard, watcher):
        self.path = os.path.join(config["folder"], "record.json")
        self.guard = guard
        self.lock = threading.RLock()
        self.spawned = {}
        self.watcher = {"pid": watcher, "start": identity(watcher)}
        self.data = {
            "group": config["group"],
            "root": config["root"],
            "pid": os.getpid(),
            "start": identity(os.getpid()),
            "digest": config["digest"],
            "idle_secs": config["idle_secs"],
            "started_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "queries": 0,
            "processes": [],
        }
        self.write()

    def write(self):
        with self.lock:
            own = {"pid": self.data["pid"], "start": self.data["start"]}
            self.data["processes"] = [own, self.watcher] + [{"pid": pid, "start": start} for pid, start in self.spawned.items()]
            temporary = f"{self.path}.{os.getpid()}"
            with open(temporary, "w") as handle:
                json.dump(self.data, handle)
            os.replace(temporary, self.path)

    def add(self, pid):
        start = identity(pid)
        if start is None:
            return
        with self.lock:
            if self.spawned.get(pid) == start:
                return
            self.spawned[pid] = start
            try:
                self.guard.write(f"{pid} {start}\n")
            except OSError:
                pass
            self.write()

    def refresh(self):
        table = parents()
        family = {os.getpid()}
        grew = True
        while grew:
            grew = False
            for pid, parent in table.items():
                if parent in family and pid not in family:
                    family.add(pid)
                    grew = True
        with self.lock:
            family |= set(self.spawned)
        for pid in family - {os.getpid()}:
            if pid != self.watcher["pid"]:
                self.add(pid)

    def owns_file(self):
        try:
            with open(self.path) as handle:
                return json.load(handle).get("pid") == os.getpid()
        except (OSError, ValueError):
            return False


def record_spawns(record):
    original = subprocess.Popen.__init__
    inside = threading.local()

    def init(self, *args, **kwargs):
        original(self, *args, **kwargs)
        if getattr(inside, "busy", False):
            return
        inside.busy = True
        try:
            record.add(self.pid)
        finally:
            inside.busy = False

    subprocess.Popen.__init__ = init


def need(owner, name):
    if not hasattr(owner, name):
        raise Fail("backend_incompatible", f"upstream has no {getattr(owner, '__name__', owner)}.{name}")
    return getattr(owner, name)


class Script:
    language = "typescript"
    background = False
    ids = {
        ".ts": "typescript",
        ".mts": "typescript",
        ".cts": "typescript",
        ".tsx": "typescriptreact",
        ".js": "javascript",
        ".mjs": "javascript",
        ".cjs": "javascript",
        ".jsx": "javascriptreact",
    }

    def check(self, config):
        if not os.path.isfile(config["tsserver"]):
            raise Fail("backend_incompatible", "tsserver.path is not a file")

    def install(self, config):
        from solidlsp.language_servers.typescript_language_server import TypeScriptLanguageServer

        provider = need(TypeScriptLanguageServer, "DependencyProvider")
        need(provider, "_get_or_install_core_dependency")
        need(provider, "_create_launch_command")
        provider._get_or_install_core_dependency = lambda _: config["typescript_language_server"]
        provider._create_launch_command = lambda _, core: [config["node"], core, "--stdio"]
        initialize_params = need(TypeScriptLanguageServer, "_get_initialize_params")

        def params(server, root):
            value = dict(initialize_params(server, root))
            value["initializationOptions"] = {
                "disableAutomaticTypingAcquisition": True,
                "tsserver": {"path": config["tsserver"], "useSyntaxServer": "never"},
            }
            return value

        TypeScriptLanguageServer._get_initialize_params = params

    def states(self, root):
        return {}

    def wait_load(self, deadline, seen):
        pass

    def changed(self, upstream, limit):
        pass

    def load_state(self, upstream, names):
        return None

    def guarded(self, name, call):
        return call()


class Python:
    language = "python"
    background = True
    ids = {".py": "python", ".pyi": "python"}
    skipped = (".git", "node_modules", "__pycache__")

    def __init__(self):
        self.scanned = threading.Event()

    def states(self, root):
        found = {}
        for folder, names, files in os.walk(root):
            names[:] = [name for name in names if name not in self.skipped]
            for name in files:
                if os.path.splitext(name)[1].lower() not in self.ids:
                    continue
                path = os.path.join(folder, name)
                try:
                    held = os.lstat(path)
                except OSError:
                    continue
                found[path] = (held.st_mtime_ns, held.st_ctime_ns, held.st_size, held.st_ino)
        return found

    def check(self, config):
        if not os.path.isfile(config["pyright"]):
            raise Fail("backend_incompatible", "pyright is not a file")

    def install(self, config):
        from solidlsp import ls_process
        from solidlsp.language_servers.pyright_server import PyrightServer

        provider = need(PyrightServer, "DependencyProvider")
        need(provider, "_get_or_install_core_dependency")
        need(provider, "_create_launch_command")
        provider._get_or_install_core_dependency = lambda _: config["pyright"]
        provider._create_launch_command = lambda _, core: [config["node"], core, "--stdio"]
        process = need(ls_process, "LanguageServerProcess")
        register = need(process, "on_notification")
        scanned = self.scanned

        def watched(server, method, callback):
            if method != "window/logMessage":
                return register(server, method, callback)

            def logged(message):
                if re.search(r"Found \d+ source files?|No source files found", str(message.get("message", ""))):
                    scanned.set()
                return callback(message)

            return register(server, method, logged)

        process.on_notification = watched

    def wait_load(self, deadline, seen):
        while not self.scanned.wait(0.05):
            if time.monotonic() > deadline:
                raise Fail("backend_failed", "the server did not report the end of its load")
            seen()

    def changed(self, upstream, limit):
        pass

    def load_state(self, upstream, names):
        return None

    def guarded(self, name, call):
        return call()


SYSROOT_NOTICE = re.compile(r"Workspace `[^`\n]*` has sysroot errors: .*?try installing `rust-src`[^\n]*", re.DOTALL)


def cargo_settings(folder, user_home):
    while True:
        holder = os.path.join(folder, ".cargo")
        if os.path.realpath(holder) != user_home:
            for name in ("config", "config.toml"):
                path = os.path.join(holder, name)
                if os.path.isfile(path):
                    yield path
        above = os.path.dirname(folder)
        if above == folder:
            return
        folder = above


def loads_code(path, seen):
    real = os.path.realpath(path)
    if real in seen:
        return False
    seen.add(real)
    try:
        with open(real, "rb") as handle:
            found = tomllib.load(handle)
        if any(key.startswith(("LD_", "DYLD_")) or key == "GCONV_PATH" for key in found.get("env", {})):
            return True
        included = found.get("include", [])
        for entry in [included] if isinstance(included, str) else included:
            name = entry["path"] if isinstance(entry, dict) else entry
            target = os.path.join(os.path.dirname(path), name)
            if os.path.isfile(target) and loads_code(target, seen):
                return True
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        return True
    return False


class Rust(Python):
    language = "rust"
    ids = {".rs": "rust"}
    skipped = (".git", "node_modules", "target")

    def __init__(self):
        self.status = {}
        self.refused = []

    def check(self, config):
        for key in ("rust_analyzer", "cargo", "rustc"):
            if not os.path.isfile(config[key]):
                raise Fail("backend_incompatible", f"{key} is not a file")

    def environment(self, config):
        folder = config["folder"]
        user_home = os.environ["CARGO_HOME"]
        own_home = os.path.join(folder, "cargo")
        os.makedirs(own_home, exist_ok=True)
        for name in ("registry", "git", "config", "config.toml"):
            held, link = os.path.join(user_home, name), os.path.join(own_home, name)
            if os.path.islink(link):
                os.unlink(link)
            if os.path.exists(held) and not os.path.lexists(link):
                os.symlink(held, link)
        target = os.path.join(folder, "target")
        os.environ.update(
            CARGO=config["cargo"],
            RUSTC=config["rustc"],
            CARGO_BUILD_RUSTC=config["rustc"],
            RUSTC_WRAPPER="",
            RUSTC_WORKSPACE_WRAPPER="",
            CARGO_BUILD_RUSTC_WRAPPER="",
            CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER="",
            CARGO_ENCODED_RUSTFLAGS="",
            CARGO_ENCODED_RUSTDOCFLAGS="",
            CARGO_HOME=own_home,
            CARGO_TARGET_DIR=target,
            CARGO_BUILD_BUILD_DIR=target,
            CARGO_NET_OFFLINE="true",
        )
        return os.path.realpath(user_home)

    def linked(self, config, user_home):
        root = config["root"]
        listed = {os.path.join(root, name) for name in config["manifests"] if os.path.basename(name) == "Cargo.toml"}
        found = []
        for manifest in sorted(listed):
            command = [config["cargo"], "locate-project", "--workspace", "--message-format", "plain", "--manifest-path", manifest]
            try:
                out = subprocess.run(command, cwd=config["folder"], capture_output=True, text=True, timeout=config["start_secs"])
                held = out.stdout.strip() if out.returncode == 0 else manifest
            except (OSError, subprocess.TimeoutExpired):
                held = manifest
            if held not in listed:
                self.refused.append(f"the workspace of {manifest} is {held}, which git does not list")
            elif held not in found:
                found.append(held)
        safe = []
        for manifest in found:
            if any(loads_code(path, set()) for path in cargo_settings(os.path.dirname(manifest), user_home)):
                self.refused.append(f"a cargo config of {manifest} sets a loader variable or cannot be read")
            else:
                safe.append(manifest)
        return safe or [{"crates": []}]

    def install(self, config):
        from solidlsp import ls_process
        from solidlsp.language_servers.rust_analyzer import RustAnalyzer

        projects = self.linked(config, self.environment(config))
        provider = need(RustAnalyzer, "DependencyProvider")
        need(provider, "_ensure_rust_analyzer_installed")
        need(provider, "_get_or_install_core_dependency")
        need(provider, "_create_launch_command")
        provider._ensure_rust_analyzer_installed = staticmethod(lambda: config["rust_analyzer"])
        provider._get_or_install_core_dependency = lambda _: config["rust_analyzer"]
        provider._create_launch_command = lambda _, core: [core]
        initialize_params = need(RustAnalyzer, "_get_initialize_params")

        def params(root):
            value = dict(initialize_params(root))
            options = value["initializationOptions"]
            options["linkedProjects"] = projects
            options["cargo"]["buildScripts"] = {"enable": False}
            options["cargo"]["metadataExtraArgs"] = ["--locked", "--offline"]
            options["procMacro"] = {"enable": False}
            options["checkOnSave"] = False
            return value

        RustAnalyzer._get_initialize_params = staticmethod(params)
        process = need(ls_process, "LanguageServerProcess")
        register = need(process, "on_notification")
        group = self

        def watched(server, method, callback):
            if method != "experimental/serverStatus":
                return register(server, method, callback)

            def reported(message):
                group.status = dict(message)
                return callback(message)

            return register(server, method, reported)

        process.on_notification = watched

    def quiet(self, deadline, seen):
        while not self.status.get("quiescent"):
            if time.monotonic() > deadline:
                raise Fail("loading", "the server has not finished its load")
            seen()
            time.sleep(0.05)

    def wait_load(self, deadline, seen):
        self.quiet(deadline, seen)

    def changed(self, upstream, limit):
        upstream.server.server.send_request("rust-analyzer/analyzerStatus", {})
        self.quiet(time.monotonic() + limit, lambda: None)

    def load_state(self, upstream, names):
        notice = SYSROOT_NOTICE.sub("", str(self.status.get("message") or "")).strip()
        reduced = bool(self.refused or notice or self.status.get("health") == "error")
        orphans = []
        for name in names:
            position = {"textDocument": {"uri": upstream.uri(name)}, "position": {"line": 0, "character": 0}}
            if not upstream.server.server.send_request("experimental/parentModule", position):
                orphans.append(name)
        return {"reduced": reduced, "orphans": orphans, "detail": (self.refused + [notice])[0][:400]}


class Go(Python):
    language = "go"
    ids = {".go": "go"}
    skipped = (".git", "node_modules")

    def __init__(self):
        self.refused = []
        self.modules = []
        self.folders = []
        self.listing = None
        self.loading = set()
        self.ended = 0
        self.last = 0.0
        self.guard = threading.Lock()

    def check(self, config):
        for key in ("gopls", "go"):
            if not os.path.isfile(config[key]):
                raise Fail("backend_incompatible", f"{key} is not a file")

    def printed(self, program):
        out = subprocess.run([program, "version"], capture_output=True, text=True)
        return out.stdout.strip() if out.returncode == 0 else None

    def workspace(self, config, modules):
        root = config["root"]
        works = sorted(name for name in config["manifests"] if os.path.basename(name) == "go.work")
        chosen = "go.work" if "go.work" in works else works[0] if len(works) == 1 else None
        self.refused += [f"{name} is not the workspace that Bee loads" for name in works if name != chosen]
        os.environ["GOWORK"] = "off"
        if chosen is None:
            return None, set()
        work = os.path.join(root, chosen)
        above = os.path.dirname(work)

        def resolve(path):
            return os.path.normpath(os.path.join(above, path))

        def quoted(*words):
            return " ".join(json.dumps(word, ensure_ascii=False) for word in words if word)

        command = [config["go"], "work", "edit", "-json", work]
        try:
            out = subprocess.run(command, cwd=config["folder"], capture_output=True, text=True, timeout=config["start_secs"])
            held = json.loads(out.stdout)
        except (OSError, ValueError, subprocess.TimeoutExpired):
            self.refused.append(f"{chosen} cannot be read")
            return None, set()
        uses = [resolve(entry["DiskPath"]) for entry in held.get("Use") or []]
        used = [folder for folder in uses if folder in modules]
        self.refused += [f"{chosen} uses {folder}, which has no listed go.mod" for folder in uses if folder not in modules]
        if len(used) == len(uses) and os.path.isfile(os.path.join(above, "vendor", "modules.txt")):
            os.environ["GOWORK"] = work
            return above, set(used)
        lines = [f"go {held['Go']}"] if held.get("Go") else []
        lines += [f"godebug {entry['Key']}={entry['Value']}" for entry in held.get("Godebug") or []]
        lines += [f"use {quoted(folder)}" for folder in used]
        for entry in held.get("Replace") or []:
            old, new = entry["Old"], entry["New"]
            target = new["Path"] if new.get("Version") else resolve(new["Path"])
            lines.append(f"replace {quoted(old['Path'], old.get('Version'))} => {quoted(target, new.get('Version'))}")
        copy = os.path.join(config["folder"], "work")
        os.makedirs(copy, mode=0o700, exist_ok=True)
        with open(os.path.join(copy, "go.work"), "w") as handle:
            handle.write("\n".join(lines) + "\n")
        sums = os.path.join(copy, "go.work.sum")
        if os.path.lexists(sums):
            os.unlink(sums)
        if f"{chosen}.sum" in config["manifests"] and os.path.isfile(f"{work}.sum"):
            with open(f"{work}.sum", "rb") as source, open(sums, "wb") as handle:
                handle.write(source.read(FILE_LIMIT))
        os.environ["GOWORK"] = os.path.join(copy, "go.work")
        return above, set(used)

    def install(self, config):
        from pathlib import Path

        from solidlsp import ls_process
        from solidlsp.language_servers import gopls

        root = self.root = config["root"]
        self.go = config["go"]
        modules = sorted({os.path.dirname(os.path.join(root, name)) for name in config["manifests"] if os.path.basename(name) == "go.mod"})
        above, used = self.workspace(config, set(modules))
        self.modules = [(folder, os.environ["GOWORK"] if folder in used else "off") for folder in modules]
        self.folders = ([above] if used else []) + [folder for folder in modules if folder not in used] or [root]
        adapter = need(gopls, "Gopls")
        for name in ("_setup_runtime_dependency", "_get_go_version", "_get_gopls_version", "is_reference_file"):
            need(adapter, name)
        initialize_params = need(adapter, "_get_initialize_params")
        launch = need(gopls, "ProcessLaunchInfo")
        gopls.ProcessLaunchInfo = lambda cmd, **rest: launch(cmd=[config["gopls"]], **rest)
        adapter._get_go_version = staticmethod(lambda: self.printed(config["go"]))
        adapter._get_gopls_version = staticmethod(lambda: self.printed(config["gopls"]))
        adapter.is_reference_file = lambda server, name: os.path.join(root, name) in self.listed_files()[0]

        def params(server, path):
            value = dict(initialize_params(server, path))
            value["workspaceFolders"] = [{"uri": Path(folder).as_uri(), "name": os.path.basename(folder)} for folder in self.folders]
            value["capabilities"] = dict(value["capabilities"], window={"workDoneProgress": True})
            return value

        adapter._get_initialize_params = params
        process = need(ls_process, "LanguageServerProcess")
        register = need(process, "on_notification")
        answer = need(process, "on_request")
        group = self

        def watched(server, method, callback):
            if method != "$/progress":
                return register(server, method, callback)
            answer(server, "window/workDoneProgress/create", lambda _: None)

            def reported(message):
                group.progress(message)
                return callback(message)

            return register(server, method, reported)

        process.on_notification = watched

    def progress(self, message):
        token, value = message.get("token"), message.get("value") or {}
        with self.guard:
            if value.get("kind") == "begin" and value.get("title") == "Setting up workspace":
                self.loading.add(token)
            elif value.get("kind") == "end" and token in self.loading:
                self.loading.discard(token)
                self.ended += 1
            self.last = time.monotonic()

    def wait_load(self, deadline, seen):
        began = time.monotonic()
        while True:
            now = time.monotonic()
            with self.guard:
                silent = not self.ended and now - began > 5
                settled = self.ended >= len(self.folders) or (self.ended and now - self.last > 2)
                if not self.loading and (settled or silent):
                    break
            if now > deadline:
                raise Fail("backend_failed", "the server did not report the end of its load")
            seen()
            time.sleep(0.05)
        self.listed_files()

    def changed(self, upstream, limit):
        self.listing = None

    def listed_files(self):
        if self.listing is not None:
            return self.listing
        found, problems = set(), []
        fields = "-json=Dir,GoFiles,TestGoFiles,XTestGoFiles,Error,DepsErrors"
        for folder, work in self.modules:
            command = [self.go, "list", "-e", "-deps", "-test", fields, "./..."]
            out = subprocess.run(command, cwd=folder, env=dict(os.environ, GOWORK=work), capture_output=True, text=True, timeout=60)
            if out.returncode:
                problems.append(f"go list failed in {folder}: {out.stderr.strip()}")
            decoder, at = json.JSONDecoder(), 0
            text = out.stdout.strip()
            while at < len(text):
                package, at = decoder.raw_decode(text, at)
                while at < len(text) and text[at].isspace():
                    at += 1
                for key in ("GoFiles", "TestGoFiles", "XTestGoFiles"):
                    found.update(os.path.join(package.get("Dir", ""), name) for name in package.get(key) or [])
                problem = package.get("Error") or next(iter(package.get("DepsErrors") or []), None)
                if problem:
                    problems.append(str(problem.get("Err", "")))
        self.listing = found, problems
        return self.listing

    def guarded(self, name, call):
        try:
            return call()
        except Exception:
            if os.path.join(self.root, name) in self.listed_files()[0]:
                raise
            return None

    def load_state(self, upstream, names):
        found, problems = self.listed_files()
        orphans = [
            name for name in names if os.path.join(self.root, name) not in found and "vendor" not in name.split("/")[:-1]
        ]
        problems = self.refused + problems
        return {"reduced": bool(problems), "orphans": orphans, "detail": (problems + [""])[0][:400]}


GROUPS = {"script": Script, "python": Python, "rust": Rust, "go": Go}


class Upstream:
    def __init__(self, config, group, seen, deadline):
        self.root = config["root"]
        self.group = group
        self.commits = versions()["commits"]
        self.encoding = "utf-16"
        folder = os.path.join(os.environ["SERENA_HOME"], "projects", "nav")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "project.yml"), "w") as handle:
            handle.write(f"project_name: nav\nlanguages: [{group.language}]\nread_only: true\n")
        try:
            import serena.config.serena_config as serena_config
            import swelsp_core.analysis_scope as analysis_scope
            from serena_agent import bridge
            from solidlsp import ls_process

            group.install(config)
        except ImportError as error:
            raise Fail("backend_incompatible", str(error))
        base = need(serena_config, "SerenaConfig")

        class Private(base):
            def __init__(self, *args, **kwargs):
                super().__init__(*args, **kwargs)
                self.project_serena_folder_location = folder

        serena_config.SerenaConfig = Private
        need(analysis_scope, "prepare")
        analysis_scope.prepare = lambda project: ({}, "")
        process = need(ls_process, "LanguageServerProcess")
        send_request = need(process, "send_request")
        upstream = self

        def watched(server, method, params=None):
            result = send_request(server, method, params)
            if method == "initialize":
                upstream.encoding = result.get("capabilities", {}).get("positionEncoding") or "utf-16"
            return result

        process.send_request = watched
        self.states = group.states(self.root)
        build = need(bridge, "_build_agent")
        self.agent = build(self.root)
        ready = need(self.agent, "get_language_server_manager")
        while (manager := ready()) is None:
            project = getattr(self.agent, "get_active_project", lambda: None)()
            failure = getattr(project, "_language_server_manager_init_error", None)
            if failure is not None:
                raise Fail("backend_failed", str(failure))
            if time.monotonic() > deadline:
                raise Fail("backend_failed", "the language server did not start")
            seen()
            time.sleep(0.05)
        self.server = manager.get_language_server(config["sample"])

    def uri(self, relative):
        from pathlib import Path

        return Path(self.root, relative).as_uri()

    def read(self, relative):
        full = os.path.join(self.root, relative)
        try:
            descriptor = os.open(full, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        except OSError as error:
            raise Fail("content_changed", str(error))
        with os.fdopen(descriptor, "rb") as handle:
            if not stat.S_ISREG(os.fstat(handle.fileno()).st_mode):
                raise Fail("content_changed", "not a regular file")
            if opened_path(handle.fileno()) != full:
                raise Fail("content_changed", "the path changed")
            data = handle.read(FILE_LIMIT + 1)
        if len(data) > FILE_LIMIT:
            raise Fail("content_changed", "the file grew")
        return data

    def refresh(self, limit):
        from pathlib import Path

        before, now = self.states, self.group.states(self.root)
        changes = [(path, 1 if path not in before else 2) for path, state in now.items() if before.get(path) != state]
        changes += [(path, 3) for path in before if path not in now]
        if changes:
            events = [{"uri": Path(path).as_uri(), "type": kind} for path, kind in changes]
            self.server.server.send_notification("workspace/didChangeWatchedFiles", {"changes": events})
            self.group.changed(self, limit)
        self.states = now

    def query(self, request):
        self.refresh(float(request.get("limit", 30)) * 0.8)
        operation = request["op"]
        relative = request["file"]
        names = [relative] + [name for name in request.get("open", []) if name != relative]
        digests = {}
        opened = []
        try:
            for name in names:
                data = self.read(name)
                digests[name] = hashlib.sha256(data).hexdigest()
                try:
                    text = data.decode("utf-8-sig")
                except UnicodeDecodeError:
                    if name == relative:
                        raise Fail("encoding")
                    continue
                uri = self.uri(name)
                language = self.group.ids.get(os.path.splitext(name)[1].lower(), self.group.language)
                self.server.server.notify.did_open_text_document(
                    {"textDocument": {"uri": uri, "languageId": language, "version": 0, "text": text}}
                )
                opened.append(uri)
            at = request.get("at", relative)
            if at != relative and self.uri(at) not in opened:
                raise Fail("content_changed", "the file of the position is not open")
            target = {"textDocument": {"uri": self.uri(at)}}
            send = self.server.server.send
            answer = {"ok": True, "encoding": self.encoding, "files": digests, "commits": self.commits}
            if operation == "symbols":
                if request.get("outline"):
                    answer["outlines"] = {
                        name: send.document_symbol({"textDocument": {"uri": self.uri(name)}})
                        for name in names
                        if self.uri(name) in opened
                    }
                else:
                    answer["raw"] = send.document_symbol({"textDocument": {"uri": self.uri(relative)}})
            elif operation == "definition":
                answer["raw"] = [
                    self.group.guarded(at, lambda: send.definition(dict(target, position={"line": line, "character": character})))
                    for line, character in request["positions"]
                ]
            else:
                target["position"] = {"line": request["line"], "character": request["character"]}
                target["context"] = {"includeDeclaration": False}
                answer["raw"] = self.group.guarded(at, lambda: send.references(target))
                if request.get("projects"):
                    answer["loaded"] = self.loaded([name for name in names if self.uri(name) in opened])
            if "load" in request:
                answer["load"] = self.group.load_state(self, request["load"])
            return answer
        finally:
            for uri in opened:
                try:
                    self.server.server.notify.did_close_text_document({"textDocument": {"uri": uri}})
                except Exception:
                    pass

    def loaded(self, names):
        found = set()
        for name in names:
            full = os.path.join(self.root, name)
            if full in found:
                continue
            arguments = ["projectInfo", {"file": full, "needFileNameList": True}]
            reply = self.server.server.send_request(
                "workspace/executeCommand", {"command": "typescript.tsserverRequest", "arguments": arguments}
            )
            body = (reply or {}).get("body") or {}
            if not body.get("languageServiceDisabled"):
                found.update(body.get("fileNames") or [])
        return sorted(found)

    def cancel(self):
        server = self.server.server
        for number, pending in list(getattr(server, "_pending_requests", {}).items()):
            try:
                server.send_notification("$/cancelRequest", {"id": number})
                pending.on_error(RuntimeError("cancelled"))
            except Exception:
                pass

    def stop(self):
        self.agent.on_shutdown(timeout=2.0)


class Backend:
    def __init__(self, config, record, group):
        self.config = config
        self.record = record
        self.group = group
        self.upstream = None
        self.loaded = threading.Event()
        self.failure = None
        self.worker = threading.Lock()
        self.active = 0
        self.last = time.monotonic()
        self.state = threading.Lock()
        self.stopping = False
        self.lock = config["lock"]

    def load(self):
        deadline = time.monotonic() + self.config["load_secs"]
        upstream = Upstream(self.config, self.group, self.record.refresh, deadline)
        self.record.refresh()
        self.group.wait_load(deadline, self.record.refresh)
        self.upstream = upstream
        with self.state:
            self.last = time.monotonic()
        self.loaded.set()

    def refuse(self, reason, detail):
        if not self.loaded.is_set():
            self.failure = {"ok": False, "reason": reason, "detail": detail}
            self.loaded.set()

    def stop(self):
        with self.state:
            if self.stopping:
                return
            self.stopping = True
        if self.record.owns_file():
            try:
                os.unlink(self.config["socket"])
            except OSError:
                pass
        os.close(self.lock)
        if self.upstream is not None:
            polite = threading.Thread(target=self.upstream.stop, daemon=True)
            polite.start()
            polite.join(2.0)
        with self.record.lock:
            known = dict(self.record.spawned)
        signal_recorded(known, signal.SIGTERM)
        time.sleep(0.3)
        signal_recorded(known, signal.SIGKILL)
        if self.record.owns_file():
            try:
                os.unlink(self.record.path)
            except OSError:
                pass
        os._exit(0)

    def gone(self, connection):
        try:
            readable, _, _ = select.select([connection], [], [], 0)
            return bool(readable) and not connection.recv(1, socket.MSG_PEEK)
        except OSError:
            return True

    def answer(self, connection, value):
        connection.sendall(json.dumps(value).encode() + b"\n")

    def serve(self, connection):
        with self.state:
            self.active += 1
        try:
            with connection:
                connection.settimeout(10)
                with connection.makefile("rb") as reader:
                    line = reader.readline(1 << 20)
                if not line:
                    return
                request = json.loads(line)
                operation = request.get("op")
                if operation == "ping":
                    self.answer(connection, {"ok": True})
                elif operation == "shutdown":
                    self.answer(connection, {"ok": True})
                    self.stop()
                elif operation in ("symbols", "definition", "references"):
                    self.query(connection, request)
                else:
                    self.answer(connection, {"ok": False, "reason": "backend_failed", "detail": "unknown operation"})
        except (OSError, ValueError):
            pass
        finally:
            with self.state:
                self.active -= 1
                self.last = time.monotonic()

    def query(self, connection, request):
        began = time.monotonic()
        limit = float(request.get("limit", 30))
        announced = not self.loaded.is_set()
        if announced:
            self.answer(connection, {"event": "started"})
            until = began + limit - min(0.5, limit * 0.2)
            while not self.loaded.wait(0.05):
                if self.gone(connection):
                    return
                if time.monotonic() > until:
                    self.answer(connection, {"ok": False, "reason": "loading"})
                    return
        if self.failure is not None:
            if not announced:
                self.answer(connection, {"event": "started"})
            self.answer(connection, self.failure)
            return
        waited = time.monotonic() - began if announced else 0.0
        while not self.worker.acquire(timeout=0.05):
            if self.gone(connection):
                return
        try:
            if self.gone(connection):
                return
            if not announced:
                self.answer(connection, {"event": "started"})
            outcome = []

            def run():
                try:
                    outcome.append(self.upstream.query(request))
                except Fail as error:
                    outcome.append({"ok": False, "reason": error.reason, "detail": str(error)})
                except BaseException as error:
                    outcome.append({"ok": False, "reason": "backend_failed", "detail": repr(error)[:400]})

            deadline = time.monotonic() + limit - waited + 1.0
            thread = threading.Thread(target=run, daemon=True)
            thread.start()
            cancelled = False
            while thread.is_alive():
                thread.join(0.02)
                if not cancelled and self.gone(connection):
                    cancelled = True
                    self.upstream.cancel()
                if time.monotonic() > deadline:
                    self.stop()
            with self.record.lock:
                self.record.data["queries"] += 1
                self.record.write()
            self.record.refresh()
            if not cancelled:
                self.answer(connection, outcome[0])
        finally:
            self.worker.release()

    def beat(self):
        path = os.path.join(self.config["folder"], "beat")
        try:
            os.utime(path)
        except OSError:
            with open(path, "a"):
                pass

    def run(self, listening):
        listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        early = self.config["socket"] + "~"
        for path in (early, self.config["socket"]):
            try:
                os.unlink(path)
            except OSError:
                pass
        listener.bind(early)
        os.chmod(early, 0o600)
        listener.listen(32)
        self.beat()
        os.rename(early, self.config["socket"])
        listening()
        listener.settimeout(0.2)
        self.last = time.monotonic()
        while True:
            self.beat()
            try:
                connection, _ = listener.accept()
            except socket.timeout:
                with self.state:
                    idle = self.active == 0 and self.loaded.is_set() and time.monotonic() - self.last > self.config["idle_secs"]
                gone = not (os.path.isdir(self.config["root"]) and os.path.exists(self.config["socket"]))
                if idle or gone or not self.record.owns_file():
                    self.stop()
                continue
            connection.setblocking(True)
            threading.Thread(target=self.serve, args=(connection,), daemon=True).start()


def abandon(record):
    with record.lock:
        known = dict(record.spawned)
    signal_recorded(known, signal.SIGKILL)
    os._exit(1)


def give_up(record):
    try:
        record.refresh()
    finally:
        abandon(record)


def named(limit):
    ready, _, _ = select.select([0], [], [], limit)
    word = os.read(0, 3) if ready else b""
    null = os.open(os.devnull, os.O_RDONLY)
    os.dup2(null, 0)
    os.close(null)
    return word == b"go\n"


def serve(config):
    if not named(config["start_secs"]):
        os._exit(0)
    os.set_inheritable(config["lock"], False)
    watcher, guard = watchdog(config["lock"])
    record = Record(config, guard, watcher)
    record_spawns(record)
    late = threading.Timer(config["start_secs"] + 1, give_up, (record,))
    late.daemon = True
    late.start()
    try:
        found = versions()
        for name, (pinned, commit) in config["pins"].items():
            if found.get(name) != pinned:
                raise Fail("backend_version", f"{name} is {found.get(name)}, the pin is {pinned}")
            if found["commits"].get(name) not in (None, commit):
                raise Fail("backend_version", f"{name} is at commit {found['commits'][name]}, the pin is {commit}")
        group = GROUPS[config["group"]]()
        group.check(config)
        backend = Backend(config, record, group)
        signal.signal(signal.SIGTERM, lambda *_: threading.Thread(target=backend.stop).start())
        if group.background:
            load_while_listening(backend, late)
        else:
            backend.load()
            backend.run(late.cancel)
    except BaseException as error:
        reason = error.reason if isinstance(error, Fail) else "backend_failed"
        with open(os.path.join(config["folder"], "start-error.json"), "w") as handle:
            json.dump({"reason": reason, "detail": repr(error)[:400]}, handle)
        print(repr(error), file=sys.stderr)
        abandon(record)


def load_while_listening(backend, late):
    listening = threading.Event()

    def listen():
        try:
            backend.run(lambda: (late.cancel(), listening.set()))
        except BaseException as error:
            print(repr(error), file=sys.stderr)
            abandon(backend.record)

    server = threading.Thread(target=listen)
    server.start()
    listening.wait()
    limit = threading.Timer(backend.config["load_secs"] + 1, backend.refuse, ("backend_failed", "the load passed load_secs"))
    limit.daemon = True
    limit.start()
    try:
        backend.load()
    except BaseException as error:
        print(repr(error), file=sys.stderr)
        reason = error.reason if isinstance(error, Fail) else "backend_failed"
        backend.refuse(reason, repr(error)[:400])
    server.join()


def main(arguments):
    if arguments[0] == "probe":
        print(json.dumps(versions()))
        return
    serve(json.loads(arguments[1]))


main(sys.argv[1:])
