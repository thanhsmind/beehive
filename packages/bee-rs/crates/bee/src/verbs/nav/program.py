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


class Python:
    language = "python"
    background = True
    ids = {".py": "python", ".pyi": "python"}

    def __init__(self):
        self.scanned = threading.Event()

    def states(self, root):
        found = {}
        for folder, names, files in os.walk(root):
            names[:] = [name for name in names if name not in (".git", "node_modules", "__pycache__")]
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


GROUPS = {"script": Script, "python": Python}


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

    def refresh(self):
        from pathlib import Path

        before, now = self.states, self.group.states(self.root)
        changes = [(path, 1 if path not in before else 2) for path, state in now.items() if before.get(path) != state]
        changes += [(path, 3) for path in before if path not in now]
        if changes:
            events = [{"uri": Path(path).as_uri(), "type": kind} for path, kind in changes]
            self.server.server.send_notification("workspace/didChangeWatchedFiles", {"changes": events})
        self.states = now

    def query(self, request):
        self.refresh()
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
                    send.definition(dict(target, position={"line": line, "character": character}))
                    for line, character in request["positions"]
                ]
            else:
                target["position"] = {"line": request["line"], "character": request["character"]}
                target["context"] = {"includeDeclaration": False}
                answer["raw"] = send.references(target)
                if request.get("projects"):
                    answer["loaded"] = self.loaded([name for name in names if self.uri(name) in opened])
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
