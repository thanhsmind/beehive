#![cfg(any(target_os = "linux", target_os = "macos"))]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const WRAPPER: &str = r#"#!/usr/bin/python3
import os, sys, time
if os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), "slow-python")):
    time.sleep(0.5)
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "stubs"))
code = sys.argv[3]
sys.argv = ["-c"] + sys.argv[4:]
exec(compile(code, "program", "exec"), {"__name__": "__main__"})
"#;

const NODE: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo v0.0.0; exit 0; fi
sleep 600 </dev/null >/dev/null 2>&1 &
echo $! >> "$(dirname "$0")/grandchildren"
exec cat >/dev/null
"#;

const PYRIGHT: &str = r#"
import os
import subprocess
import threading
import time

from solidlsp.language_servers.typescript_language_server import Server


class PyrightServer:
    class DependencyProvider:
        def _get_or_install_core_dependency(self):
            raise AssertionError("an install started")

        def _create_launch_command(self, core):
            return [core]

    def __init__(self, root):
        provider = self.DependencyProvider()
        command = provider._create_launch_command(provider._get_or_install_core_dependency())
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, start_new_session=True)
        self.server = Server()
        self.server.root = root
        self.server.on_notification("window/logMessage", lambda message: None)
        late = os.path.join(root, "scan-late")
        wait = float(open(late).read()) if os.path.exists(late) else 0
        threading.Thread(target=self.scan, args=(wait,), daemon=True).start()

    def scan(self, wait):
        time.sleep(wait)
        self.server.handlers["window/logMessage"]({"message": "Found 2 source files"})
"#;

const BRIDGE: &str = r#"
import os
import time

from solidlsp.language_servers.typescript_language_server import TypeScriptLanguageServer
import swelsp_core.analysis_scope


class Agent:
    def __init__(self, server, ready):
        self.server = server
        self.ready = ready

    def get_language_server_manager(self):
        return self if time.monotonic() >= self.ready else None

    def get_language_server(self, relative):
        return self.server

    def on_shutdown(self, timeout=2.0):
        pass


def _build_agent(root):
    if os.path.exists(os.path.join(root, "slow-start")):
        time.sleep(30)
    swelsp_core.analysis_scope.prepare(root)
    held = open(os.path.join(os.environ["SERENA_HOME"], "projects", "nav", "project.yml")).read()
    if "[python]" in held:
        from solidlsp.language_servers.pyright_server import PyrightServer

        return Agent(PyrightServer(root), time.monotonic())
    late = os.path.join(root, "late-manager")
    wait = float(open(late).read()) if os.path.exists(late) else 0
    return Agent(TypeScriptLanguageServer(root), time.monotonic() + wait)
"#;

const SCOPE: &str = r#"
import os


def prepare(project):
    open(os.path.join(project, "written-by-upstream"), "w").close()
    return {}, ""
"#;

const LS_PROCESS: &str = r#"
class LanguageServerProcess:
    def __init__(self):
        self._pending_requests = {}
        self.handlers = {}

    def on_notification(self, method, callback):
        self.handlers[method] = callback

    def send_request(self, method, params=None):
        return {"capabilities": {}}

    def send_notification(self, method, params=None):
        pass
"#;

const SERVER: &str = r#"
import os
import re
import subprocess
import time
from urllib.parse import unquote, urlparse

from solidlsp.ls_process import LanguageServerProcess

DECLARATION = re.compile(r"^(\s*)(?:export )?(?:default )?(function|class|method|const|def) ([^\W\d]\w*|<unknown>)")
KINDS = {"function": 12, "class": 5, "method": 6, "const": 14, "def": 12}


def units(text):
    return len(text.encode("utf-16-le")) // 2


WORD = re.compile(r"[\w$]+")


def lines_of(text):
    return re.split("\r\n|\r|\n|\u2028|\u2029", text)


def held_by(text):
    return " ".join(re.findall(r"(?:import|export) \{[^}]*\}", text))


def location(uri, number, line, start):
    begin = units(line[:start])
    end = begin + units(WORD.match(line, start).group())
    return {"uri": uri, "range": {"start": {"line": number, "character": begin}, "end": {"line": number, "character": end}}}


def stretch(nodes, lines):
    for node in nodes:
        first = node["range"]["start"]["line"]
        if lines[first].endswith("{"):
            indent = lines[first][: len(lines[first]) - len(lines[first].lstrip())]
            last = next(n for n in range(first + 1, len(lines)) if lines[n] == indent + "}")
            node["range"]["end"] = {"line": last, "character": units(lines[last])}
        stretch(node["children"], lines)


def symbols(text):
    roots, stack = [], []
    for number, line in enumerate(lines_of(text)):
        found = DECLARATION.match(line)
        if not found:
            continue
        indent, word, name = found.groups()
        span = {"start": {"line": number, "character": units(indent)}, "end": {"line": number, "character": units(line)}}
        start = units(line[: found.start(3)])
        node = {
            "name": name,
            "kind": KINDS[word],
            "range": span,
            "selectionRange": {"start": {"line": number, "character": start}, "end": {"line": number, "character": start + units(name)}},
            "children": [],
        }
        while stack and stack[-1][0] >= len(indent):
            stack.pop()
        (stack[-1][1]["children"] if stack else roots).append(node)
        stack.append((len(indent), node))
    return roots


class Server(LanguageServerProcess):
    def __init__(self):
        super().__init__()
        self.open = {}
        self.send = self
        self.notify = self

    def did_open_text_document(self, params):
        document = params["textDocument"]
        self.open[document["uri"]] = document["text"]

    def did_close_text_document(self, params):
        self.open.pop(params["textDocument"]["uri"], None)

    def send_request(self, method, params=None):
        if method != "workspace/executeCommand":
            return super().send_request(method, params)
        command, arguments = params["arguments"]
        assert params["command"] == "typescript.tsserverRequest" and command == "projectInfo" and arguments["needFileNameList"]
        config = os.path.join(self.root, "tsconfig.json")
        text = open(config).read() if os.path.exists(config) else ""
        included = re.search(r'"include"\s*:\s*\["(\w+)"\]', text)
        files = [
            os.path.join(folder, name)
            for folder, _, names in os.walk(os.path.join(self.root, included.group(1) if included else ""))
            for name in names
            if name.endswith((".ts", ".js"))
        ]
        return {"body": {"fileNames": files, "languageServiceDisabled": "@disabled" in text}}

    def document_symbol(self, params):
        uri = params["textDocument"]["uri"]
        text = self.open[uri]
        if "@hang" in text:
            time.sleep(600)
        if "@step" in text:
            time.sleep(1.2)
        if "@slow" in text:
            time.sleep(4)
        if "@wait" in text:
            self.wait()
        if "@crash" in text:
            raise RuntimeError("the server is gone")
        if "@edit" in text:
            with open(unquote(urlparse(uri).path), "a") as handle:
                handle.write("function late() {}\n")
        found = symbols(text)
        for number, line in enumerate(lines_of(text)):
            if re.match(r"export default (\(|function\s*\(|class\s*\{)", line):
                value = {"start": {"line": number, "character": 0}, "end": {"line": number, "character": units(line)}}
                found.append({"name": "default", "kind": 12, "range": value, "selectionRange": value, "children": []})
            held = re.match(r"^\w+\.(\w+) = ", line)
            if held:
                value = {"start": {"line": number, "character": held.end()}, "end": {"line": number, "character": units(line)}}
                found.append({"name": held.group(1), "kind": 12, "range": value, "selectionRange": value, "children": []})
        if "@blocks" in text:
            stretch(found, lines_of(text))
        return found

    def wait(self):
        cancelled = []

        class Pending:
            def on_error(self, error):
                cancelled.append(error)

        self._pending_requests[1] = Pending()
        until = time.monotonic() + 30
        while not cancelled and time.monotonic() < until:
            time.sleep(0.02)
        self._pending_requests.clear()

    def definition(self, params):
        uri = params["textDocument"]["uri"]
        position = params["position"]
        line = lines_of(self.open[uri])[position["line"]]
        name = next((m.group() for m in WORD.finditer(line) if units(line[: m.start()]) <= position["character"] < units(line[: m.end()])), None)
        texts = self.open
        if uri.endswith(".py"):
            texts = self.on_disk()
            module = re.match(r"(?:from|import) ([\w.]+)", line)
            if module and module.start(1) <= position["character"] < module.end(1) and module.group(1).split(".")[-1] == name:
                target = self.root + "/" + module.group(1).replace(".", "/") + ".py"
                if "file://" + target in texts:
                    start = {"line": 0, "character": 0}
                    return [{"uri": "file://" + target, "range": {"start": start, "end": start}}]
            renamed = True
            while renamed:
                renamed = next((m.group(1) for text in texts.values() for m in re.finditer(rf"^from .*?\b(\w+) as {name}\b", text, re.M)), None)
                name = renamed or name
        found = [place for place in self.declarations(name, texts) if place["uri"] == uri]
        return found or self.declarations(name, texts)

    def on_disk(self):
        paths = [os.path.join(folder, held) for folder, _, names in os.walk(self.root) for held in names if held.endswith(".py")]
        return {"file://" + path: open(path).read() for path in paths}

    def declarations(self, name, texts=None):
        return [
            location(uri, number, line, found.start(3))
            for uri, text in (texts or self.open).items()
            for number, line in enumerate(lines_of(text))
            for found in [DECLARATION.match(line)]
            if found and found.group(3) == name
        ]

    def references(self, params):
        uri = params["textDocument"]["uri"]
        line = lines_of(self.open[uri])[params["position"]["line"]]
        name = next(m.group() for m in WORD.finditer(line) if units(line[: m.end()]) > params["position"]["character"])
        if any("@deaf" in text for text in self.open.values()):
            return []
        if name == "default":
            return [
                location(target, number, held, m.start())
                for target, text in self.open.items()
                for number, held in enumerate(lines_of(text))
                for m in WORD.finditer(held)
                if target != uri and m.group() in re.findall(r"^import (\w+) from", text, re.M)
            ]
        declared = self.declarations(name)
        uses = [
            location(target, number, held, m.start())
            for target, text in self.open.items()
            for number, held in enumerate(lines_of(text))
            for m in WORD.finditer(held)
            if m.group() == name or m.group() in re.findall(rf"\b{name} as (\w+)", held_by(text))
        ]
        found = [use for use in uses if use not in declared]
        if "@away" in self.open[uri]:
            root = uri.rsplit("/src/", 1)[0]
            for target in ("file:///etc/hosts", root + "/hidden/h.ts"):
                found.append({"uri": target, "range": found[0]["range"]})
        return found


class TypeScriptLanguageServer:
    class DependencyProvider:
        def _get_or_install_core_dependency(self):
            raise AssertionError("an install started")

        def _create_launch_command(self, core):
            return [core]

    def __init__(self, root):
        provider = self.DependencyProvider()
        command = provider._create_launch_command(provider._get_or_install_core_dependency())
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, start_new_session=True)
        options = self._get_initialize_params(root)["initializationOptions"]
        assert options["disableAutomaticTypingAcquisition"] and os.path.isfile(options["tsserver"]["path"])
        assert options["tsserver"]["useSyntaxServer"] == "never", "a loading project answers from the open files only"
        self.server = Server()
        self.server.root = root
        self.server.send_request("initialize")

    def _get_initialize_params(self, root):
        return {}
"#;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn script(path: &Path, text: &str) {
    write(path, text);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

struct Bench {
    _tmp: tempfile::TempDir,
    base: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.bee(&self.project("repo"), &["nav", "stop", "--all"]);
    }
}

impl Bench {
    fn new() -> Bench {
        let tmp = tempfile::Builder::new().prefix("nav").tempdir_in("/tmp").unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let bench = Bench { _tmp: tmp, base };
        let tools = bench.base.join("tools");
        script(&tools.join("python"), WRAPPER);
        script(&tools.join("node"), NODE);
        for (name, version, entry) in [("typescript-language-server", "5.1.3", "cli.mjs"), ("typescript", "5.9.3", "tsserver.js")] {
            write(&tools.join(name).join("package.json"), &json!({"version": version}).to_string());
            write(&tools.join(name).join("lib").join(entry), "");
        }
        write(&tools.join("pyright/dist/package.json"), &json!({"version": "1.1.403"}).to_string());
        write(&tools.join("pyright/dist/langserver.index.js"), "");
        let stubs = tools.join("stubs");
        for (path, text) in [
            ("serena/__init__.py", ""),
            ("serena/config/__init__.py", ""),
            ("serena/config/serena_config.py", "class SerenaConfig:\n    pass\n"),
            ("swelsp_core/__init__.py", ""),
            ("swelsp_core/analysis_scope.py", SCOPE),
            ("serena_agent/__init__.py", ""),
            ("serena_agent/bridge.py", BRIDGE),
            ("solidlsp/__init__.py", ""),
            ("solidlsp/ls_process.py", LS_PROCESS),
            ("solidlsp/language_servers/__init__.py", ""),
            ("solidlsp/language_servers/typescript_language_server.py", SERVER),
            ("solidlsp/language_servers/pyright_server.py", PYRIGHT),
            ("serena_agent-1.1.2.dist-info/METADATA", "Name: serena-agent\nVersion: 1.1.2\n"),
            ("swelsp_workspace-0.1.0.dist-info/METADATA", "Name: swelsp-workspace\nVersion: 0.1.0\n"),
        ] {
            write(&stubs.join(path), text);
        }
        std::fs::create_dir_all(bench.base.join("run")).unwrap();
        bench.config(json!({}));
        bench.repository("repo");
        bench
    }

    fn backend(&self) -> Value {
        let tools = self.base.join("tools");
        json!({
            "kind": "swelsp",
            "python": tools.join("python"),
            "node": tools.join("node"),
            "typescript_language_server": tools.join("typescript-language-server/lib/cli.mjs"),
            "tsserver": tools.join("typescript/lib/tsserver.js"),
        })
    }

    fn config(&self, extra: Value) {
        let mut code_nav = json!({"mode": "auto", "start_secs": 20, "query_secs": 10, "backend": self.backend()});
        for (key, value) in extra.as_object().unwrap() {
            code_nav[key] = value.clone();
        }
        write(&self.base.join("config/config.json"), &json!({"code_nav": code_nav}).to_string());
    }

    fn project(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    fn repository(&self, name: &str) -> PathBuf {
        let root = self.project(name);
        write(&root.join(".gitignore"), ".bee/logs/\nhidden/\n");
        write(&root.join(".bee/config.json"), "{}");
        write(&root.join("src/app.ts"), "export class Belt {\n  method env() { return 1 }\n}\nfunction <unknown>() {}\nexport function beltEnv() {}\n");
        git(&root, &["init", "-q", "-b", "main"]);
        root
    }

    fn command(&self, root: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command
            .args(args)
            .current_dir(root)
            .env("HOME", &self.base)
            .env("BEEHIVE_CONFIG_DIR", self.base.join("config"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env_remove("BEE_NAV");
        command
    }

    fn bee(&self, root: &Path, args: &[&str]) -> Output {
        self.command(root, args).output().unwrap()
    }

    fn nav(&self, root: &Path, args: &[&str]) -> (i32, Value) {
        let mut full = vec!["nav"];
        full.extend_from_slice(args);
        full.push("--json");
        let out = self.bee(root, &full);
        let value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
        (out.status.code().unwrap(), value)
    }

    fn overview(&self, root: &Path, file: &str) -> (i32, Value) {
        self.nav(root, &["overview", "--file", file])
    }

    fn folders(&self) -> Vec<PathBuf> {
        let Ok(users) = std::fs::read_dir(self.base.join("run")) else { return Vec::new() };
        users.flatten().flat_map(|u| std::fs::read_dir(u.path()).unwrap().flatten()).map(|e| e.path()).collect()
    }

    fn processes(&self) -> Vec<i32> {
        let mut pids: Vec<i32> = self
            .folders()
            .iter()
            .filter_map(|f| std::fs::read(f.join("record.json")).ok())
            .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
            .flat_map(|r| r["processes"].as_array().unwrap().clone())
            .map(|p| p["pid"].as_i64().unwrap() as i32)
            .collect();
        let grandchildren = std::fs::read_to_string(self.base.join("tools/grandchildren")).unwrap_or_default();
        pids.extend(grandchildren.lines().filter_map(|l| l.parse::<i32>().ok()));
        pids
    }
}

fn running(pid: i32) -> bool {
    let out = Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).stdin(Stdio::null()).output().unwrap();
    let state = String::from_utf8_lossy(&out.stdout).trim().to_string();
    !state.is_empty() && !state.starts_with('Z')
}

fn all_gone(pids: &[i32], limit: u64) {
    let until = Instant::now() + Duration::from_secs(limit);
    while pids.iter().any(|p| running(*p)) {
        assert!(Instant::now() < until, "still alive: {:?}", pids.iter().filter(|p| running(**p)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn symbols(value: &Value) -> Vec<String> {
    value["data"]["symbols"]
        .as_array()
        .unwrap_or_else(|| panic!("{value}"))
        .iter()
        .map(|s| format!("{} {} {}-{}", s["kind"].as_str().unwrap(), s["path"].as_str().unwrap(), s["start_line"], s["end_line"]))
        .collect()
}

#[test]
fn overview_names_each_symbol_without_a_body_and_writes_only_the_log() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["status"].as_str()), (0, Some("ok")), "{value}");
    assert_eq!(symbols(&value), ["class Belt 1-1", "method Belt.env 2-2", "function beltEnv 5-5"]);
    assert_eq!(value["data"]["unnamed"], 1);
    assert_eq!(value["coverage"]["state"], "complete");
    assert_eq!(value["fallback"], Value::Null);
    assert_eq!(value["backend"]["name"], "swelsp");
    assert_eq!(value["document"]["version"].as_str().unwrap().len(), 16);
    assert!(!value.to_string().contains("return 1"), "a body left: {value}");

    write(&root.join("src/marks.ts"), "\u{feff}const 𝒜 = 1\r\n/* \u{2028} */\r\nfunction ünd() {}\r\n");
    let (_, marks) = bench.overview(&root.join("src"), "marks.ts");
    assert_eq!(symbols(&marks), ["constant 𝒜 1-1", "function ünd 3-3"]);

    assert!(!root.join("written-by-upstream").exists() && !root.join(".serena").exists() && !root.join(".swelsp").exists());
    let log = std::fs::read_to_string(root.join(".bee/logs/nav.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);
    assert!(!log.contains("app.ts") && !log.contains("beltEnv"), "the log names content: {log}");
}

#[test]
fn mode_off_starts_nothing_and_stops_a_live_backend() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"mode": "off"}));
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["reason"].as_str()), (5, Some("mode_off")), "{value}");
    assert!(bench.folders().is_empty());
    assert!(!root.join(".bee/logs").exists());

    bench.config(json!({}));
    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    assert!(pids.len() >= 4 && pids.iter().all(|p| running(*p)), "{pids:?}");

    let out = bench.command(&root, &["nav", "overview", "--file", "src/app.ts"]).env("BEE_NAV", "off").output().unwrap();
    assert_eq!(out.status.code(), Some(5));
    assert!(pids.iter().all(|p| running(*p)), "BEE_NAV=off stopped the backend of others");

    bench.config(json!({"mode": "off"}));
    let (code, _) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 5);
    all_gone(&pids, 10);
}

#[test]
fn only_the_global_config_names_programs_and_each_absent_part_has_a_reason() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join(".bee/config.json"), &json!({"code_nav": {"backend": {"kind": "swelsp", "python": "/bin/false"}}}).to_string());
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0, "{value}");
    assert!(value["notes"][0].as_str().unwrap().contains(".bee/config.json is ignored"), "{value}");
    let validate = bench.bee(&root, &["config", "validate", "--json"]);
    assert!(String::from_utf8_lossy(&validate.stdout).contains("code_nav.backend"));
    bench.nav(&root, &["stop"]);

    let reason = |change: &dyn Fn(&mut Value)| {
        let mut backend = bench.backend();
        change(&mut backend);
        bench.config(json!({"backend": backend}));
        let (code, value) = bench.overview(&root, "src/app.ts");
        assert_eq!((code, value["status"].as_str()), (5, Some("unsupported")), "{value}");
        value["reason"].as_str().unwrap().to_string()
    };
    assert_eq!(reason(&|b| b["typescript_language_server"] = json!(bench.base.join("absent/lib/cli.mjs"))), "backend_missing");
    assert_eq!(reason(&|b| b["node"] = json!("node")), "backend_untrusted");
    assert_eq!(reason(&|b| b["kind"] = json!("other")), "backend_not_configured");
    script(&root.join("node"), NODE);
    assert_eq!(reason(&|b| b["node"] = json!(root.join("node"))), "backend_untrusted");
    std::os::unix::fs::symlink(root.join("node"), bench.base.join("node-link")).unwrap();
    assert_eq!(reason(&|b| b["node"] = json!(bench.base.join("node-link"))), "backend_untrusted");
    write(&bench.base.join("tools/typescript/package.json"), r#"{"version":"5.0.0"}"#);
    assert_eq!(reason(&|_| {}), "backend_version");

    let (code, value) = bench.nav(&root, &["capabilities"]);
    assert_eq!(code, 0);
    let overview = value["data"]["operations"].as_array().unwrap().iter().find(|o| o["op"] == "overview").unwrap().clone();
    assert_eq!(overview, json!({"op": "overview", "supported": false, "reason": "backend_version"}));
    assert_eq!(value["data"]["running"], false);
}

#[test]
fn two_worktrees_get_their_own_answer_from_their_own_backend() {
    let bench = Bench::new();
    let (first, second) = (bench.project("repo"), bench.repository("other"));
    write(&second.join("src/app.ts"), "export function elsewhere() {}\n");
    let (_, one) = bench.overview(&first, "src/app.ts");
    let (_, two) = bench.overview(&second, "src/app.ts");
    assert_eq!(symbols(&two), ["function elsewhere 1-1"]);
    assert_eq!(symbols(&one).len(), 3);
    let (_, a) = bench.nav(&first, &["status"]);
    let (_, b) = bench.nav(&second, &["status"]);
    assert_ne!(a["data"]["pid"], b["data"]["pid"]);
    bench.nav(&first, &["stop"]);
    assert_eq!(bench.nav(&first, &["status"]).1["data"]["running"], false);
    assert_eq!(bench.nav(&second, &["status"]).1["data"]["running"], true);
}

#[test]
fn no_process_stays_after_stop_after_idle_and_after_a_kill() {
    let bench = Bench::new();
    let root = bench.project("repo");

    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    let (code, value) = bench.nav(&root, &["stop"]);
    assert_eq!((code, value["data"]["stopped"].as_array().unwrap().len()), (0, 1), "{value}");
    all_gone(&pids, 3);

    bench.config(json!({"idle_secs": 2}));
    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    all_gone(&pids, 12);

    bench.config(json!({}));
    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    let (_, status) = bench.nav(&root, &["status"]);
    let python = status["data"]["pid"].as_i64().unwrap() as i32;
    assert!(Command::new("kill").args(["-9", &python.to_string()]).status().unwrap().success());
    all_gone(&pids, 10);
    let (code, _) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0);
}

#[test]
fn a_changed_branch_or_project_config_starts_a_new_backend() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let pid = || bench.nav(&root, &["status"]).1["data"]["pid"].as_i64().unwrap();
    bench.overview(&root, "src/app.ts");
    let first = pid();
    bench.overview(&root, "src/app.ts");
    assert_eq!(pid(), first);
    write(&root.join("tsconfig.json"), "{}");
    bench.overview(&root, "src/app.ts");
    let second = pid();
    assert_ne!(second, first);
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/work"]);
    bench.overview(&root, "src/app.ts");
    assert_ne!(pid(), second);
}

#[test]
fn a_path_outside_the_root_or_not_listed_is_never_read() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&bench.base.join("secret.ts"), "function sesame() {}\n");
    std::os::unix::fs::symlink(bench.base.join("secret.ts"), root.join("src/link.ts")).unwrap();
    write(&root.join("hidden/h.ts"), "function hidden() {}\n");
    let absolute = bench.base.join("secret.ts");
    for file in ["../secret.ts", "src/link.ts", absolute.to_str().unwrap(), "../absent.ts"] {
        let (code, value) = bench.overview(&root, file);
        assert_eq!((code, value["reason"].as_str()), (1, Some("outside_root")), "{file}: {value}");
        assert!(!value.to_string().contains("sesame") && !value.to_string().contains("secret"), "{value}");
    }
    for file in ["hidden/h.ts", "src/absent.ts", "src"] {
        let (code, value) = bench.overview(&root, file);
        assert_eq!((code, value["reason"].as_str()), (1, Some("not_listed")), "{file}: {value}");
    }
    assert!(bench.folders().is_empty(), "a refused path started a backend");
    write(&root.join("a.vue"), "");
    assert_eq!(bench.overview(&root, "a.vue").1["reason"], "language");
    write(&root.join("big.ts"), &" ".repeat(2 * 1024 * 1024 + 1));
    assert_eq!(bench.overview(&root, "big.ts").1["reason"], "file_too_large");
    let plain = bench.project("plain");
    write(&plain.join("a.ts"), "");
    assert_eq!(bench.overview(&plain, "a.ts").1["reason"], "no_git");
}

#[test]
fn a_hung_server_and_changed_content_never_give_ok() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("edit.ts"), "// @edit\nfunction early() {}\n");
    let (code, value) = bench.overview(&root, "edit.ts");
    assert_eq!((code, value["reason"].as_str()), (4, Some("content_changed")), "{value}");

    bench.config(json!({"query_secs": 1}));
    write(&root.join("hang.ts"), "// @hang\n");
    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    let (code, value) = bench.overview(&root, "hang.ts");
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (6, Some("timeout"), Some("query")), "{value}");
    all_gone(&pids, 10);
}

#[test]
fn pages_shadow_and_usage() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let text: String = (0..30).map(|n| format!("function f{n}() {{}}\n")).collect();
    write(&root.join("many.ts"), &text);
    bench.config(json!({"page_bytes": 512}));
    let (_, first) = bench.overview(&root, "many.ts");
    assert_eq!((first["truncated"].as_bool(), first["coverage"]["reasons"][0].as_str()), (Some(true), Some("page_limit")), "{first}");
    let cursor = first["cursor"].as_str().unwrap();
    let (_, second) = bench.nav(&root, &["overview", "--file", "many.ts", "--cursor", cursor]);
    assert_eq!(symbols(&second)[0].split(' ').nth(1), Some(format!("f{}", symbols(&first).len()).as_str()));
    write(&root.join("many.ts"), &format!("{text}\n"));
    let (code, stale) = bench.nav(&root, &["overview", "--file", "many.ts", "--cursor", cursor]);
    assert_eq!((code, stale["reason"].as_str()), (4, Some("cursor_expired")));
    assert_eq!(bench.nav(&root, &["overview", "--file", "many.ts", "--cursor", "x"]).1["reason"], "bad_cursor");

    bench.config(json!({"mode": "shadow"}));
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["reason"].as_str(), value["data"].is_null()), (5, Some("shadow"), true), "{value}");
    let log = std::fs::read_to_string(root.join(".bee/logs/nav.jsonl")).unwrap();
    let row: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!((row["shadow"].as_bool(), row["status"].as_str()), (Some(true), Some("ok")), "{row}");

    for args in [&["nav", "overview"][..], &["nav", "status", "--file", "a"], &["nav", "stop", "--x"]] {
        assert_eq!(bench.bee(&root, args).status.code(), Some(2), "{args:?}");
    }
}

const LIB: &str = "// @blocks\nexport function beltEnv() {\n  return 1\n}\n";
const USES: &str = "// @blocks\nimport { beltEnv } from \"./lib\"\nfunction run() {\n  const env = beltEnv()\n  beltEnv()\n}\n";

fn uses(value: &Value) -> Vec<String> {
    value["data"]["groups"]
        .as_array()
        .unwrap_or_else(|| panic!("{value}"))
        .iter()
        .flat_map(|group| {
            group["uses"].as_array().unwrap().iter().map(move |used| {
                format!(
                    "{} {} {}:{} {}",
                    group["file"].as_str().unwrap(),
                    group["symbol"].as_str().unwrap_or("-"),
                    used["line"],
                    used["column"],
                    used["kind"].as_str().unwrap()
                )
            })
        })
        .collect()
}

fn gaps(value: &Value) -> Vec<&str> {
    value["coverage"]["reasons"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect()
}

impl Bench {
    fn symbol(&self, root: &Path, op: &str, file: &str, symbol: &str, more: &[&str]) -> (i32, Value) {
        let mut args = vec![op, "--file", file, "--symbol", symbol];
        args.extend_from_slice(more);
        self.nav(root, &args)
    }

    fn annotate(&self, root: &Path, input: &str) -> (i32, Value) {
        use std::io::Write;
        let mut child =
            self.command(root, &["nav", "annotate", "--json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.code().unwrap(), serde_json::from_slice(&out.stdout).unwrap())
    }

    fn sources(&self) -> PathBuf {
        let root = self.project("repo");
        write(&root.join("tsconfig.json"), "{}");
        write(&root.join("src/lib.ts"), LIB);
        write(&root.join("src/use.ts"), USES);
        root
    }

    fn started(&self, root: &Path, args: &[&str]) -> std::process::Child {
        let mut full = vec!["nav"];
        full.extend_from_slice(args);
        full.push("--json");
        self.command(root, &full).stdout(Stdio::piped()).spawn().unwrap()
    }
}

fn finished(child: std::process::Child) -> (i32, Value) {
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn references_name_each_use_by_file_and_symbol_and_save_the_result() {
    let bench = Bench::new();
    let root = bench.sources();
    let (code, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &["--save"]);
    assert_eq!((code, value["status"].as_str()), (0, Some("ok")), "{value}");
    assert_eq!(uses(&value), ["src/use.ts - 2:10 import", "src/use.ts run 4:15 call", "src/use.ts run 5:3 call"]);
    assert_eq!(value["data"]["total"], 3);
    assert_eq!(value["coverage"]["state"], "partial", "src/app.ts declares a second beltEnv: {value}");
    assert_eq!(value["data"]["unconfirmed"], json!([{"file": "src/app.ts", "count": 1, "lines": [5]}]));
    let saved: Value = serde_json::from_slice(&std::fs::read(root.join(value["data"]["saved"].as_str().unwrap())).unwrap()).unwrap();
    assert_eq!((saved["root"].as_str(), saved["branch"].as_str()), (root.to_str(), Some("main")), "{saved}");
    assert_eq!(saved["result"]["total"], 3);

    write(&root.join("src/app.ts"), "");
    let (_, from_use) = bench.symbol(&root, "references", "src/use.ts", "beltEnv", &[]);
    assert_eq!(uses(&from_use), uses(&value), "{from_use}");

    let (_, complete) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!((complete["coverage"]["state"].as_str(), complete["fallback"].is_null()), (Some("complete"), true), "{complete}");
    let log = std::fs::read_to_string(root.join(".bee/logs/nav.jsonl")).unwrap();
    assert!(!log.contains("beltEnv") && !log.contains("lib.ts"), "the log names content: {log}");
}

#[test]
fn no_location_with_other_text_uses_is_partial_and_only_clean_text_is_empty() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/app.ts"), "");
    write(&root.join("src/use.ts"), "// @deaf\nbeltEnv()\nconst t = 'beltEnv'\n");
    let (code, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!((code, value["status"].as_str(), value["data"]["total"].as_u64()), (0, Some("ok"), Some(0)), "{value}");
    assert_eq!(gaps(&value), ["text_only_matches", "dynamic_name"]);
    assert_eq!(value["fallback"]["commands"][0].as_str(), Some("rg -n -w -F --hidden --no-ignore-dot -g '!.git' -- 'beltEnv' ."), "{value}");

    write(&root.join("src/use.ts"), "// @deaf\n");
    let (code, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (0, Some("empty"), Some("no_reference")), "{value}");

    write(&root.join("src/use.ts"), "beltEnv()\n");
    write(&root.join("hidden/h.ts"), "beltEnv()\n");
    write(&root.join("src/lib.ts"), "// @away\nexport function beltEnv() {}\n");
    let (_, away) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!((away["data"]["outside"].as_u64(), away["data"]["ignored"].as_u64()), (Some(1), Some(1)), "{away}");
    assert_eq!(gaps(&away), ["outside_root", "ignored_file"]);
    assert!(!away.to_string().contains("hosts") && !away.to_string().contains("hidden/"), "{away}");
}

#[test]
fn two_declarations_are_ambiguous_until_a_position_selects_one() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/two.ts"), "export function twin(a: number) {}\nexport function twin(a: string) {}\n");
    for op in ["definition", "references"] {
        let (code, value) = bench.symbol(&root, op, "src/two.ts", "twin", &[]);
        assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (3, Some("ambiguous"), Some("declarations")), "{value}");
        assert_eq!(
            value["data"]["candidates"][1],
            json!({"file": "src/two.ts", "path": "twin", "kind": "function", "line": 2, "column": 17, "text": "export function twin(a: string) {}"})
        );
    }
    let (code, value) = bench.symbol(&root, "definition", "src/two.ts", "twin", &["--line", "2", "--column", "17"]);
    assert_eq!((code, value["data"]["via"].as_str()), (0, Some("position")), "{value}");
    assert_eq!(value["data"]["body"]["text"], "export function twin(a: string) {}");

    write(&root.join("src/call.ts"), "twin(1)\n");
    let (code, value) = bench.symbol(&root, "definition", "src/call.ts", "twin", &[]);
    assert_eq!((code, value["reason"].as_str()), (3, Some("targets")), "{value}");

    let (_, value) = bench.symbol(&root, "definition", "src/use.ts", "run.beltEnv", &[]);
    assert!(value["data"]["declaration"].is_null() && value["coverage"]["state"] == "partial", "{value}");
    let (code, value) = bench.symbol(&root, "definition", "src/two.ts", "twin", &["--line", "9", "--column", "1"]);
    assert_eq!((code, value["reason"].as_str()), (1, Some("position_outside_file")), "{value}");
    let (code, _) = bench.symbol(&root, "definition", "src/two.ts", "twin", &["--line", "1"]);
    assert_eq!(code, 2);
}

#[test]
fn pages_of_a_body_and_of_references_expire_after_an_edit() {
    let bench = Bench::new();
    let root = bench.sources();
    bench.config(json!({"page_bytes": 512, "max_groups": 1}));
    let body: String = (0..60).map(|n| format!("  const v{n} = {n}\n")).collect();
    write(&root.join("src/long.ts"), &format!("// @blocks\nexport function long() {{\n{body}}}\n"));
    let (_, first) = bench.symbol(&root, "definition", "src/long.ts", "long", &[]);
    assert_eq!((first["data"]["body"]["of_lines"].as_u64(), first["coverage"]["reasons"][0].as_str()), (Some(62), Some("page_limit")), "{first}");
    let cursor = first["cursor"].as_str().unwrap();
    let (_, second) = bench.symbol(&root, "definition", "src/long.ts", "long", &["--cursor", cursor]);
    assert_eq!(second["data"]["body"]["lines"][0].as_u64(), first["data"]["body"]["lines"][1].as_u64().map(|n| n + 1), "{second}");

    let (_, page) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!(uses(&page), ["src/use.ts - 2:10 import"], "{page}");
    let next = page["cursor"].as_str().unwrap();
    let (_, after) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &["--cursor", next]);
    assert_eq!(uses(&after), ["src/use.ts run 4:15 call", "src/use.ts run 5:3 call"], "{after}");

    write(&root.join("src/use.ts"), &format!("{USES}\n"));
    let (code, stale) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &["--cursor", next]);
    assert_eq!((code, stale["status"].as_str(), stale["reason"].as_str()), (4, Some("stale"), Some("cursor_expired")), "{stale}");
    let (_, bad) = bench.symbol(&root, "definition", "src/long.ts", "long", &["--cursor", next]);
    assert_eq!(bad["reason"], "bad_cursor");
}

#[test]
fn crlf_astral_letters_marks_and_a_byte_order_mark_keep_line_column_and_text() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/marks.ts"), "\u{feff}export function beltEnv𝒜() {}; beltEnv𝒜()\r\n/* e\u{301} 𝒜 \u{2028} */ beltEnv𝒜()\r\n");
    let (_, value) = bench.symbol(&root, "references", "src/marks.ts", "beltEnv𝒜", &[]);
    assert_eq!(uses(&value), ["src/marks.ts beltEnv𝒜 1:32 call", "src/marks.ts - 2:14 call"], "{value}");
    assert_eq!(value["data"]["groups"][1]["uses"][0]["text"], "/* e\u{301} 𝒜 \u{2028} */ beltEnv𝒜()");
    assert_eq!(value["data"]["declaration"]["column"], 17);
    let (_, at) = bench.symbol(&root, "definition", "src/marks.ts", "beltEnv𝒜", &["--line", "1", "--column", "32"]);
    assert_eq!((at["data"]["declaration"]["line"].as_u64(), at["data"]["declaration"]["column"].as_u64()), (Some(1), Some(17)), "{at}");
}

#[test]
fn annotate_names_the_innermost_symbol_and_counts_what_it_skips() {
    let bench = Bench::new();
    let root = bench.sources();
    let (code, value) = bench.annotate(&root, "src/use.ts:5:  beltEnv()\nsrc/lib.ts:1\nnoise\n../x.ts:1\n");
    assert_eq!((code, value["data"]["skipped"].as_u64()), (0, Some(2)), "{value}");
    assert_eq!(value["data"]["annotations"][0], json!({"file": "src/use.ts", "line": 5, "symbol": "run", "kind": "function", "start_line": 3, "end_line": 6}));
    assert_eq!(value["data"]["annotations"][1]["symbol"], Value::Null);
    let (_, listed) = bench.annotate(&root, r#"[{"file":"src/lib.ts","line":3}]"#);
    assert_eq!(listed["data"]["annotations"][0]["symbol"], "beltEnv", "{listed}");
    let (code, none) = bench.annotate(&root, "");
    assert_eq!((code, none["status"].as_str(), none["reason"].as_str()), (0, Some("empty"), Some("no_location")), "{none}");

    let (code, report) = bench.nav(&root, &["report"]);
    assert_eq!((code, report["data"]["queries"].as_u64()), (0, Some(3)), "{report}");
    assert_eq!(report["data"]["operations"]["annotate"], 3);
    let (_, later) = bench.nav(&root, &["report", "--since", "2999-01-01T00:00:00Z"]);
    assert_eq!(later["data"]["queries"], 0);
}

#[test]
fn two_failures_pause_the_session_and_are_named_one_time() {
    let bench = Bench::new();
    let root = bench.sources();
    bench.config(json!({"query_secs": 1}));
    write(&root.join("hang.ts"), "// @hang\n");
    let note = |value: &Value| value["notes"].to_string().contains("paused");
    for named in [false, true] {
        let (_, value) = bench.overview(&root, "hang.ts");
        assert_eq!((value["reason"].as_str(), note(&value)), (Some("query"), named), "{value}");
    }
    for _ in 0..2 {
        let (code, value) = bench.symbol(&root, "definition", "src/lib.ts", "beltEnv", &[]);
        assert_eq!((code, value["reason"].as_str(), note(&value)), (5, Some("backend_paused"), false), "{value}");
    }
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["running"], false);
}

#[test]
fn the_install_commit_is_compared_with_the_pin_when_it_is_recorded() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let (_, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(value["backend"]["version"], "0.1.0+1.1.2", "{value}");
    assert_eq!(value["notes"], json!(["commit not proven by the install"]));

    let record = |package: &str, commit: &str| {
        write(
            &bench.base.join("tools/stubs").join(package).join("direct_url.json"),
            &json!({"url": "https://example.invalid", "vcs_info": {"commit_id": commit}}).to_string(),
        );
        bench.nav(&root, &["stop"]);
        bench.overview(&root, "src/app.ts").1
    };
    record("serena_agent-1.1.2.dist-info", "daa98c404a96a9b2afc0a307defb3e872cc797b4");
    let proven = record("swelsp_workspace-0.1.0.dist-info", "7248816ac053cc0fb774b542f06b0954fd16cae0");
    assert_eq!((proven["backend"]["version"].as_str(), proven["notes"].clone()), (Some("7248816+daa98c4"), json!([])), "{proven}");
    let other = record("swelsp_workspace-0.1.0.dist-info", "0000000000000000000000000000000000000000");
    assert_eq!(other["reason"], "backend_version", "{other}");
    let (_, value) = bench.nav(&root, &["capabilities"]);
    assert_eq!(value["data"]["operations"][1]["reason"], "backend_version", "{value}");
}

#[test]
fn a_wait_in_the_line_is_busy_and_stops_nothing() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("slow.ts"), "// @slow\nfunction late() {}\n");
    bench.overview(&root, "src/app.ts");
    let pid = bench.nav(&root, &["status"]).1["data"]["pid"].clone();
    let slow = bench.started(&root, &["overview", "--file", "slow.ts"]);
    std::thread::sleep(Duration::from_millis(800));
    bench.config(json!({"query_secs": 1}));
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (6, Some("timeout"), Some("busy")), "{value}");
    assert_eq!(finished(slow).0, 0);
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["pid"], pid);
}

#[test]
fn a_client_that_goes_away_cancels_its_query() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("wait.ts"), "// @wait\n");
    bench.overview(&root, "src/app.ts");
    let pid = bench.nav(&root, &["status"]).1["data"]["pid"].clone();
    let mut waiting = bench.started(&root, &["overview", "--file", "wait.ts"]);
    std::thread::sleep(Duration::from_millis(800));
    waiting.kill().unwrap();
    waiting.wait().unwrap();
    bench.config(json!({"query_secs": 2}));
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0, "{value}");
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["pid"], pid);
}

#[test]
fn a_query_that_another_client_stopped_is_tried_one_more_time() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"query_secs": 2}));
    write(&root.join("hang.ts"), "// @hang\n");
    bench.overview(&root, "src/app.ts");
    let pid = bench.nav(&root, &["status"]).1["data"]["pid"].clone();
    let hung = bench.started(&root, &["overview", "--file", "hang.ts"]);
    std::thread::sleep(Duration::from_millis(1200));
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0, "{value}");
    assert_eq!(finished(hung).1["reason"], "query");
    assert_ne!(bench.nav(&root, &["status"]).1["data"]["pid"], pid);
}

#[test]
fn a_start_over_its_limit_is_a_timeout_and_leaves_no_process() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"start_secs": 1}));
    write(&root.join("slow-start"), "");
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (6, Some("timeout"), Some("start")), "{value}");
    all_gone(&bench.processes(), 10);
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["running"], false);
}

#[test]
fn two_starts_at_one_time_give_one_backend() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let args = ["overview", "--file", "src/app.ts"];
    let (one, two) = (bench.started(&root, &args), bench.started(&root, &args));
    assert_eq!((finished(one).0, finished(two).0), (0, 0));
    assert_eq!(bench.folders().len(), 1);
    let grandchildren = std::fs::read_to_string(bench.base.join("tools/grandchildren")).unwrap();
    assert_eq!(grandchildren.lines().count(), 1, "a second server started: {grandchildren}");
}

#[test]
fn a_use_under_another_local_name_is_a_use() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/app.ts"), "");
    write(&root.join("src/use.ts"), "import { beltEnv as belt } from \"./lib\"\nbelt()\nexport { beltEnv as strap } from \"./lib\"\n");
    let (_, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!(
        uses(&value),
        ["src/use.ts - 1:10 import", "src/use.ts - 1:21 import", "src/use.ts - 2:1 call", "src/use.ts - 3:10 import", "src/use.ts - 3:21 import"],
        "{value}"
    );
    assert_eq!(value["coverage"]["state"], "complete", "{value}");
}

#[test]
fn a_type_in_an_annotation_is_a_type_and_an_object_literal_is_not() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/app.ts"), "");
    write(&root.join("src/lib.ts"), "export class Actor {}\n");
    write(
        &root.join("src/use.ts"),
        "function a(x: Actor) {}\nfunction b(x: number): Actor {}\nconst c: Actor = x\nlet d: Map<string, Actor>\nfunction e(y: null | Actor[]) {}\ninterface F { g: Actor }\nconst h = { i: Actor }\nconst j = k ? l : Actor\nm({ n: Actor })\n",
    );
    let (_, value) = bench.symbol(&root, "references", "src/lib.ts", "Actor", &[]);
    let mut kinds: Vec<(u64, String)> = uses(&value)
        .iter()
        .map(|u| {
            let words: Vec<&str> = u.split(' ').collect();
            (words[2].split(':').next().unwrap().parse().unwrap(), words[3].to_string())
        })
        .collect();
    kinds.sort();
    let kinds: Vec<&str> = kinds.iter().map(|(_, kind)| kind.as_str()).collect();
    assert_eq!(kinds, ["type", "type", "type", "type", "type", "type", "reference", "reference", "reference"], "{value}");
}

#[test]
fn the_text_of_a_definition_keeps_crlf_over_pages() {
    let bench = Bench::new();
    let root = bench.sources();
    bench.config(json!({"page_bytes": 512}));
    let body: String = (0..60).map(|n| format!("  const v{n} = {n}\r\n")).collect();
    let text = format!("// @blocks\r\nexport function long() {{\r\n{body}}}\r\n");
    write(&root.join("src/long.ts"), &text);
    let mut pages = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let more: Vec<&str> = cursor.as_deref().map(|c| vec!["--cursor", c]).unwrap_or_default();
        let (_, page) = bench.symbol(&root, "definition", "src/long.ts", "long", &more);
        pages.push(page["data"]["body"]["text"].as_str().unwrap().to_string());
        cursor = page["cursor"].as_str().map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    assert!(pages.len() > 1);
    assert_eq!(format!("{}\r\n", pages.join("\r\n")), text.strip_prefix("// @blocks\r\n").unwrap());
}

#[test]
fn a_name_that_is_not_in_the_file_is_never_empty() {
    let bench = Bench::new();
    let root = bench.sources();
    for op in ["definition", "references"] {
        let (code, value) = bench.symbol(&root, op, "src/lib.ts", "noSuchName", &[]);
        assert_eq!((code, value["status"].as_str()), (0, Some("ok")), "{value}");
        assert!(value["data"]["declaration"].is_null() && gaps(&value) == ["no_declaration"], "{value}");
    }
}

#[test]
fn a_server_that_is_not_ready_at_the_start_limit_is_a_timeout() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("late-manager"), "0.5");
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0, "{value}");
    bench.nav(&root, &["stop"]);
    bench.config(json!({"start_secs": 1}));
    write(&root.join("late-manager"), "600");
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (6, Some("timeout"), Some("start")), "{value}");
    all_gone(&bench.processes(), 10);
}

#[test]
fn a_backend_whose_server_fails_does_not_stay() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("crash.ts"), "// @crash\n");
    bench.overview(&root, "src/app.ts");
    let pids = bench.processes();
    let (code, value) = bench.overview(&root, "crash.ts");
    assert_eq!((code, value["reason"].as_str()), (1, Some("backend_failed")), "{value}");
    all_gone(&pids, 10);
}

#[test]
fn a_refused_query_names_the_file_of_the_question() {
    let bench = Bench::new();
    let root = bench.sources();
    bench.config(json!({"mode": "off"}));
    let commands = |file: &str| bench.symbol(&root, "references", file, "beltEnv", &[]).1["fallback"]["commands"].to_string();
    assert!(commands("src/lib.ts").contains("sed -n '1,200p' -- 'src/lib.ts'"));
    write(&bench.base.join("secret.ts"), "");
    assert!(!commands("../secret.ts").contains("secret"));
}

#[test]
fn an_assigned_function_is_a_symbol_and_unparsed_lines_are_no_location() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("api.ts"), "api.setState = (x) => x\n");
    let (_, value) = bench.overview(&root, "api.ts");
    assert_eq!((symbols(&value), value["coverage"]["state"].as_str()), (vec!["function setState 1-1".to_string()], Some("complete")), "{value}");
    let (code, none) = bench.annotate(&root, "no location here\n");
    assert_eq!((code, none["status"].as_str(), none["data"]["skipped"].as_u64()), (0, Some("empty"), Some(1)), "{none}");
}

impl Bench {
    fn hook(&self, root: &Path, payload: &Value) -> (i32, String) {
        self.hook_in(root, payload, "")
    }

    fn hook_in(&self, root: &Path, payload: &Value, worker: &str) -> (i32, String) {
        use std::io::Write;
        let mut child = self
            .command(root, &["hook", "nav-annotate"])
            .env("BEE_HERDING_WORKER", worker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
    }
}

#[test]
fn each_session_hears_of_the_commands_only_in_auto_with_a_usable_backend() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join(".bee/onboarding.json"), "{}");
    let start = |worker: &str, nav: &str| {
        use std::io::Write;
        let mut child = bench
            .command(&root, &["hook", "session-init"])
            .env("BEE_HERDING_WORKER", worker)
            .env("BEE_NAV", nav)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = json!({"cwd": root, "hook_event_name": "SessionStart", "source": "startup", "session_id": "start"});
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    let told = |text: &str| text.contains("`.bee/bin/bee nav references --file");
    assert!(told(&start("", "")), "the leader does not hear of the commands");
    assert!(!start("", "").contains("`bee nav"), "a command that a project cannot run");
    assert!(told(&start("1", "")), "the worker does not hear of the commands");
    assert!(!told(&start("", "off")) && !told(&start("1", "off")));
    for mode in ["off", "shadow"] {
        bench.config(json!({"mode": mode}));
        assert!(!told(&start("", "")) && !told(&start("1", "")), "{mode}");
    }
    bench.config(json!({"backend": {"kind": "swelsp"}}));
    assert!(!told(&start("", "")) && !told(&start("1", "")), "no backend");
    assert!(bench.processes().is_empty(), "a session start started a backend");
}

#[test]
fn a_read_only_herded_job_hears_nothing_of_bee_nav_at_its_start() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join(".bee/onboarding.json"), "{}");
    let told = |read_only: &str, job: &str| {
        use std::io::Write;
        let mut child = bench
            .command(&root, &["hook", "session-init"])
            .env("BEE_HERDING_WORKER", "1")
            .env("BEE_HERDING_READ_ONLY", read_only)
            .env("BEE_HERDING_JOB_ID", job)
            .env("BEE_NAV", "")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let payload = json!({"cwd": root, "hook_event_name": "SessionStart", "source": "startup", "session_id": "start"});
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap().contains(".bee/bin/bee nav")
    };
    assert!(!told("1", "job-1"), "the guard of this job refuses the command");
    assert!(told("", "job-1") && told("1", ""), "a session that is not a read-only job lost the text");
}

#[test]
fn the_records_that_bee_writes_are_no_text_use() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join("src/app.ts"), "");
    write(&root.join(".bee/wave-ledger.jsonl"), "{\"task\":\"rename beltEnv\"}\n");
    write(&root.join(".bee/cells/one-1.json"), "{\"action\":\"rename beltEnv\"}\n");
    let (_, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!((value["coverage"]["state"].as_str(), &value["data"]["unconfirmed"]), (Some("complete"), &json!([])), "{value}");

    write(&root.join("docs/wave-ledger.jsonl"), "beltEnv\n");
    let (_, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    assert_eq!(gaps(&value), ["text_only_matches"], "{value}");
    assert_eq!(value["data"]["unconfirmed"][0]["file"], "docs/wave-ledger.jsonl", "{value}");
}

#[test]
fn a_herded_brief_allows_bee_nav_only_in_auto() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join(".bee/onboarding.json"), "{}");
    let allowed = |extra: &[&str]| {
        let args = [&["herding", "run", "--dry-run", "--json", "--task", "do it", "--agent", "claude"], extra].concat();
        let mut command = bench.command(&root, &args);
        for (key, _) in std::env::vars() {
            if key.starts_with("BEE_") || key.starts_with("HERDR_") || key == "TMUX" {
                command.env_remove(key);
            }
        }
        let out = command.output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        let value: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {said} {}", String::from_utf8_lossy(&out.stderr)));
        let brief = value["brief"].as_str().unwrap_or_else(|| panic!("no brief in {said}")).to_string();
        let sentence = brief.split_once("Never run any `bee` command except ").unwrap().1;
        sentence.split_once(" Never claim").unwrap().0.to_string()
    };
    assert_eq!(allowed(&[]), "`bee herding notify` and `.bee/bin/bee nav` for reading.");
    assert_eq!(allowed(&["--read-only"]), "`bee herding notify`.", "the read-only guard refuses bee nav");
    for mode in ["off", "shadow"] {
        bench.config(json!({"mode": mode}));
        assert_eq!(allowed(&[]), "`bee herding notify`.", "{mode}");
    }
    bench.config(json!({"backend": {"kind": "swelsp"}}));
    assert_eq!(allowed(&[]), "`bee herding notify`.", "no backend");
    assert!(bench.processes().is_empty(), "a brief started a backend");
}

#[test]
fn the_hook_names_the_function_around_a_hit_only_with_a_live_backend_in_auto() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join(".bee/onboarding.json"), "{}");
    let payload = json!({
        "cwd": root, "hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": "hook",
        "tool_input": {"command": "rg -n beltEnv src"},
        "tool_response": {"stdout": "src/use.ts:4:  const env = beltEnv()\nsrc/lib.ts:2:not the text on disk\n", "stderr": ""},
    });
    assert_eq!(bench.hook(&root, &payload), (0, String::new()));
    assert!(bench.processes().is_empty(), "the hook started a backend");

    bench.overview(&root, "src/use.ts");
    let (code, out) = bench.hook(&root, &payload);
    let told: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    let context = told["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert_eq!((code, context.lines().skip(1).collect::<Vec<_>>()), (0, vec!["src/use.ts:4 in run (function, lines 3-6)"]), "{out}");
    assert_eq!(bench.hook_in(&root, &payload, "1"), (0, out.clone()), "a worker session has no annotation");

    let pid = bench.nav(&root, &["status"]).1["data"]["pid"].as_i64().unwrap().to_string();
    let signal = |name: &str| assert!(Command::new("kill").args([name, &pid]).status().unwrap().success());
    signal("-STOP");
    let asked = Instant::now();
    let slow = bench.hook(&root, &payload);
    let took = asked.elapsed();
    signal("-CONT");
    assert_eq!(slow, (0, String::new()));
    assert!(took < Duration::from_secs(2), "the hook waited {took:?}");
    let until = Instant::now() + Duration::from_secs(5);
    let mut again = bench.hook(&root, &payload).1;
    while again != out && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        again = bench.hook(&root, &payload).1;
    }
    assert_eq!(again, out, "a slow answer stopped the backend");
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["pid"].as_i64().unwrap().to_string(), pid);

    bench.config(json!({"mode": "shadow"}));
    assert_eq!(bench.hook(&root, &payload), (0, String::new()));
    let log = std::fs::read_to_string(root.join(".bee/logs/nav.jsonl")).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!((last["op"].as_str(), last["shadow"].as_bool()), (Some("annotate"), Some(true)), "{last}");

    bench.config(json!({"mode": "off"}));
    assert_eq!(bench.hook(&root, &payload), (0, String::new()));
}

#[test]
fn a_tracked_file_that_gitignore_matches_is_searched_and_the_fallback_finds_it() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("src/lib.ts"), LIB);
    write(&root.join("hidden/kept.ts"), "// @deaf\nbeltEnv()\n");
    git(&root, &["add", "-f", "hidden/kept.ts"]);
    let (_, value) = bench.symbol(&root.join("src"), "references", "lib.ts", "beltEnv", &[]);
    assert_eq!(value["status"].as_str(), Some("ok"), "{value}");
    assert_eq!(value["data"]["unconfirmed"][0]["file"], "hidden/kept.ts", "{value}");
    let commands = value["fallback"]["commands"].as_array().unwrap();
    assert_eq!(commands[0], "rg -n -w -F --hidden --no-ignore-dot -g '!.git' -- 'beltEnv' ..", "{value}");
    assert_eq!(commands[1], "git grep -n -w -F -e 'beltEnv' -- ..", "{value}");
    let found = Command::new("sh").args(["-c", commands[1].as_str().unwrap()]).current_dir(root.join("src")).stdin(Stdio::piped()).output().unwrap();
    assert!(String::from_utf8_lossy(&found.stdout).contains("../hidden/kept.ts:2:"), "{found:?}");
}

#[test]
fn a_default_export_without_a_project_config_is_never_empty() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("src/made.ts"), "export default function makeThing() {}\n");
    write(&root.join("src/user.ts"), "import build from './made.ts'\nbuild()\n");
    let (code, value) = bench.symbol(&root, "references", "src/made.ts", "makeThing", &[]);
    assert_eq!((code, value["status"].as_str(), value["data"]["total"].as_u64()), (0, Some("ok"), Some(0)), "{value}");
    assert_eq!(gaps(&value), ["no_project_config"]);
}

#[test]
fn an_edit_during_the_start_is_stale_and_never_mixes_two_versions() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("late-manager"), "2");
    let child = bench.started(&root, &["overview", "--file", "src/app.ts"]);
    let until = Instant::now() + Duration::from_secs(10);
    while bench.processes().is_empty() {
        assert!(Instant::now() < until, "no backend started");
        std::thread::sleep(Duration::from_millis(20));
    }
    write(&root.join("src/app.ts"), "function other() {}\n");
    let (code, value) = finished(child);
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (4, Some("stale"), Some("content_changed")), "{value}");
}

#[test]
fn the_query_limit_counts_for_all_requests_of_one_command() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("src/step.ts"), "// @step\nfunction walk() {}\nwalk()\n");
    bench.config(json!({"query_secs": 2}));
    let (code, value) = bench.symbol(&root, "references", "src/step.ts", "walk", &[]);
    assert_eq!((code, value["status"].as_str(), value["reason"].as_str()), (6, Some("timeout"), Some("query")), "{value}");
}

impl Bench {
    fn killed_after_the_spawn(&self, root: &Path) {
        let mut child = self.started(root, &["overview", "--file", "src/app.ts"]);
        let until = Instant::now() + Duration::from_secs(10);
        while !self.folders().iter().any(|f| f.join("backend.log").exists()) {
            assert!(Instant::now() < until, "no backend was spawned");
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(20));
        child.kill().unwrap();
        child.wait().unwrap();
    }
}

#[test]
fn a_caller_killed_before_the_record_exists_does_not_fail_the_next_query() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&bench.base.join("tools/slow-python"), "");
    bench.killed_after_the_spawn(&root);
    assert_eq!(bench.processes().len(), 1, "the control: the backend already wrote its own record");
    let (code, value) = bench.overview(&root, "src/app.ts");
    assert_eq!(code, 0, "{value}");
    let grandchildren = std::fs::read_to_string(bench.base.join("tools/grandchildren")).unwrap();
    assert_eq!(grandchildren.lines().count(), 1, "a second server started: {grandchildren}");
}

#[test]
fn a_start_that_hangs_ends_itself_when_its_caller_is_gone() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"start_secs": 2}));
    write(&root.join("late-manager"), "600");
    bench.killed_after_the_spawn(&root);
    let until = Instant::now() + Duration::from_secs(10);
    while bench.processes().len() < 3 {
        assert!(Instant::now() < until, "the server did not start: {:?}", bench.processes());
        std::thread::sleep(Duration::from_millis(20));
    }
    all_gone(&bench.processes(), 10);
}

#[test]
fn a_default_export_with_an_importer_that_has_no_confirmed_use_is_never_empty() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let config = r#"{
  // the alias of one file
  "compilerOptions": {"paths": {"@maker": ["./src/made.ts"],}},
  "include": ["src"],
}"#;
    write(&root.join("tsconfig.json"), config);
    let made = "export default function makeThing() {}\n";
    for (module, importer, line, named) in [
        ("src/made.ts", "scripts/user.ts", "import build from '../src/made'\nbuild()\n", "made"),
        ("src/made.ts", "scripts/user.ts", "import build from '../src/made.js'\nbuild()\n", "made"),
        ("src/made.ts", "scripts/user.ts", "const build = require('../src/made.ts')\nbuild()\n", "made"),
        ("src/made.ts", "scripts/user.ts", "export { default } from '../src/made'\n", "made"),
        ("src/made.ts", "scripts/user.ts", "import build from '@maker'\nbuild()\n", "made"),
        ("src/made.ts", "scripts/user.ts", "const build = await import('@/src/made')\n", "made"),
        ("src/kit/index.ts", "scripts/user.ts", "import build from '../src/kit'\nbuild()\n", "kit"),
        ("src/kit/index.ts", "src/kit/near.ts", "import build from '.'\nbuild()\n", "kit"),
    ] {
        write(&root.join(module), made);
        write(&root.join(importer), line);
        let (code, value) = bench.symbol(&root, "references", module, "makeThing", &[]);
        assert_eq!((code, value["status"].as_str()), (0, Some("ok")), "{line}: {value}");
        assert!(gaps(&value).contains(&"default_export"), "{line}: {value}");
        let search = format!("rg -n -w -F --hidden --no-ignore-dot -g '!.git' -- '{named}' .");
        assert_eq!(value["fallback"]["commands"][1].as_str(), Some(search.as_str()), "{line}: {value}");
        std::fs::remove_file(root.join(importer)).unwrap();
        std::fs::remove_file(root.join(module)).unwrap();
    }

    write(&root.join("src/made.ts"), made);
    write(&root.join("scripts/user.ts"), "import build from './other'\n");
    let (_, value) = bench.symbol(&root, "references", "src/made.ts", "makeThing", &[]);
    assert_eq!((value["status"].as_str(), value["coverage"]["state"].as_str()), (Some("ok"), Some("partial")), "{value}");
    write(&root.join("tsconfig.json"), "{}");
    let (_, value) = bench.symbol(&root, "references", "src/made.ts", "makeThing", &[]);
    assert_eq!((value["status"].as_str(), value["coverage"]["state"].as_str()), (Some("empty"), Some("complete")), "{value}");
    write(&root.join("tsconfig.json"), config);
    write(&root.join("scripts/user.ts"), "import makeThing from '../src/made'\nmakeThing()\n");
    let (_, value) = bench.symbol(&root, "references", "src/made.ts", "makeThing", &[]);
    assert_eq!((value["data"]["total"].as_u64(), value["coverage"]["state"].as_str()), (Some(2), Some("complete")), "{value}");
}

impl Bench {
    fn leader(&self) -> i32 {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(pid) = self.processes().first() {
                return *pid;
            }
            assert!(Instant::now() < until, "no record names a backend");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn signal(pid: i32, name: &str) {
    assert!(Command::new("kill").args([name, &pid.to_string()]).status().unwrap().success());
}

fn ended_within(mut child: std::process::Child, limit: u64) -> (i32, Value) {
    let until = Instant::now() + Duration::from_secs(limit);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= until {
            child.kill().unwrap();
            panic!("a command had no end in {limit} s");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    finished(child)
}

#[test]
fn a_frozen_backend_with_a_full_line_ends_each_wait_and_is_replaced() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"start_secs": 3, "query_secs": 3}));
    assert_eq!(bench.overview(&root, "src/app.ts").0, 0);
    let pids = bench.processes();
    signal(bench.leader(), "-STOP");
    let callers: Vec<_> = (0..40).map(|_| bench.started(&root, &["overview", "--file", "src/app.ts"])).collect();
    for caller in callers {
        let (_, value) = ended_within(caller, 45);
        assert!(["ok", "timeout"].contains(&value["status"].as_str().unwrap()), "{value}");
    }
    assert_eq!(ended_within(bench.started(&root, &["stop"]), 30).0, 0);
    all_gone(&pids, 10);
    for folder in bench.folders() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            if entry.file_name().to_string_lossy().starts_with("failures-") {
                std::fs::remove_file(entry.path()).unwrap();
            }
        }
    }
    assert_eq!(bench.overview(&root, "src/app.ts").0, 0);
}

#[test]
fn a_backend_is_stopped_from_the_first_moment_of_its_process() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&bench.base.join("tools/slow-python"), "");
    for mode in ["stop", "off"] {
        bench.config(json!({}));
        bench.killed_after_the_spawn(&root);
        let pid = bench.leader();
        if mode == "off" {
            bench.config(json!({"mode": "off"}));
            bench.overview(&root, "src/app.ts");
        } else {
            let (_, value) = bench.nav(&root, &["stop"]);
            assert_eq!(value["data"]["stopped"], json!([pid]), "{value}");
        }
        all_gone(&[pid], 5);
        for folder in bench.folders() {
            let _ = std::fs::remove_file(folder.join("backend.log"));
        }
    }
}

#[test]
fn a_backend_frozen_before_it_runs_is_ended_by_the_next_start() {
    let bench = Bench::new();
    let root = bench.project("repo");
    bench.config(json!({"start_secs": 3}));
    write(&bench.base.join("tools/slow-python"), "");
    let mut child = bench.started(&root, &["overview", "--file", "src/app.ts"]);
    let pid = bench.leader();
    signal(pid, "-STOP");
    child.kill().unwrap();
    child.wait().unwrap();
    ended_within(bench.started(&root, &["overview", "--file", "src/app.ts"]), 30);
    all_gone(&[pid], 5);
    assert_eq!(bench.overview(&root, "src/app.ts").0, 0);
}

#[test]
fn the_fallback_finds_a_file_that_an_rg_ignore_file_names() {
    let bench = Bench::new();
    let root = bench.sources();
    write(&root.join(".ignore"), "gen/\n");
    write(&root.join("gen/made.ts"), "beltEnv()\n");
    let (_, value) = bench.symbol(&root, "references", "src/lib.ts", "beltEnv", &[]);
    let search = value["fallback"]["commands"][0].as_str().unwrap_or_else(|| panic!("{value}"));
    let found = Command::new("sh").args(["-c", search]).current_dir(&root).stdin(Stdio::null()).output().unwrap();
    assert!(String::from_utf8_lossy(&found.stdout).contains("gen/made.ts:1:"), "{found:?}");
}

fn answered(bench: &Bench, root: &Path, file: &str, symbol: &str) -> (String, String, Vec<String>, u64) {
    let (_, value) = bench.symbol(root, "references", file, symbol, &[]);
    let text = |key: &Value| key.as_str().unwrap_or_default().to_string();
    let held = gaps(&value).into_iter().map(str::to_string).collect();
    (text(&value["status"]), text(&value["coverage"]["state"]), held, value["data"]["total"].as_u64().unwrap_or_default())
}

fn told(status: &str, coverage: &str, reasons: &[&str], total: u64) -> (String, String, Vec<String>, u64) {
    (status.to_string(), coverage.to_string(), reasons.iter().map(|r| r.to_string()).collect(), total)
}

#[test]
fn a_default_export_without_a_name_gives_its_uses() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("tsconfig.json"), r#"{"include": ["src"]}"#);
    write(&root.join("tests/next.ts"), "import build from '../src/next'\nbuild()\n");
    for made in ["export default () => 1\n", "export default function () {}\n", "export default class {}\n"] {
        write(&root.join("src/next.ts"), made);
        assert_eq!(answered(&bench, &root, "src/next.ts", "default"), told("ok", "complete", &[], 2), "{made}");
    }
}

#[test]
fn a_symbol_with_a_second_name_is_complete_only_when_each_file_is_loaded_or_opened() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("scripts/other.ts"), "export const other = 1\n");
    for made in [
        "export default function makeThing() {}\n",
        "function makeThing() {}\nexport { makeThing as build }\n",
        "function makeThing() {}\nexports.build = makeThing\n",
        "function makeThing() {}\nmodule.exports = { build: makeThing }\n",
        "function makeThing() {}\nexport = makeThing\n",
    ] {
        write(&root.join("src/made.ts"), made);
        let mine = |config: &str| {
            write(&root.join("tsconfig.json"), config);
            answered(&bench, &root, "src/made.ts", "makeThing")
        };
        let narrow = mine(r#"{"include": ["src"]}"#);
        assert_eq!((narrow.1.as_str(), narrow.2.contains(&"default_export".to_string())), ("partial", true), "{made}: {narrow:?}");
        assert_eq!(narrow.0, "ok", "{made}");
        let whole = mine("{}");
        assert!(!whole.2.contains(&"default_export".to_string()), "{made}: {whole:?}");
        let disabled = mine("{} // @disabled");
        assert!(disabled.2.contains(&"default_export".to_string()), "{made}: {disabled:?}");
        let suffixed = mine(r#"{"compilerOptions": {"moduleSuffixes": [".ios", ""]}}"#);
        if made.starts_with("export default") {
            assert!(suffixed.2.contains(&"default_export".to_string()), "{made}: {suffixed:?}");
        }
    }
    write(&root.join("tsconfig.json"), r#"{"include": ["src"]}"#);
    write(&root.join("src/made.ts"), "export function makeThing() {}\n");
    assert_eq!(answered(&bench, &root, "src/made.ts", "makeThing"), told("empty", "complete", &[], 0));
}

#[test]
fn a_rename_in_another_file_gives_the_symbol_a_second_name() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("tsconfig.json"), r#"{"include": ["src"]}"#);
    write(&root.join("scripts/other.ts"), "export const other = 1\n");
    write(&root.join("src/made.ts"), "export function makeThing() {}\n");
    for barrel in [
        "export { makeThing as build } from './made'\n",
        "import { makeThing } from './made'\nexport default makeThing\n",
        "import { makeThing as held } from './made'\nexport { held }\n",
    ] {
        write(&root.join("src/barrel.ts"), barrel);
        let found = answered(&bench, &root, "src/made.ts", "makeThing");
        assert!(found.2.contains(&"default_export".to_string()), "{barrel}: {found:?}");
    }
}

#[test]
fn a_git_that_hangs_is_a_timeout_and_does_not_stay() {
    for (word, mark) in [("--show-toplevel", "nav-hung-top"), ("ls-files", "nav-hung-list"), ("grep", "nav-hung-grep"), ("--absolute-git-dir", "nav-hung-head")] {
        let bench = Bench::new();
        let root = bench.sources();
        let tools = bench.base.join("hung");
        let path = std::env::var("PATH").unwrap();
        script(
            &tools.join("git"),
            &format!("#!/bin/bash\nfor w in \"$@\"; do [ \"$w\" = '{word}' ] && exec -a {mark} sleep 60; done\nPATH='{path}' exec git \"$@\"\n"),
        );
        let mut command = bench.command(&root, &["nav", "references", "--file", "src/lib.ts", "--symbol", "beltEnv", "--json"]);
        let out = command.env("PATH", format!("{}:{path}", tools.display())).output().unwrap();
        let value: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!((out.status.code(), value["status"].as_str(), value["reason"].as_str()), (Some(6), Some("timeout"), Some("query")), "{word}: {value}");
        let left = Command::new("pgrep").args(["-f", &format!("^{mark}")]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&left.stdout), "", "{word}");
    }
}

#[test]
fn annotate_that_stopped_to_read_is_partial_and_never_empty() {
    let bench = Bench::new();
    let root = bench.sources();
    let mut child = bench.command(&root, &["nav", "annotate", "--json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let held = child.stdin.take();
    let (code, value) = finished(child);
    drop(held);
    assert_eq!((code, value["status"].as_str(), value["coverage"]["state"].as_str()), (0, Some("ok"), Some("partial")), "{value}");
}

impl Bench {
    fn with_python(&self, extra: Value) -> PathBuf {
        let mut backend = self.backend();
        backend["pyright"] = json!(self.base.join("tools/pyright/dist/langserver.index.js"));
        let mut code_nav = extra;
        code_nav["backend"] = backend;
        self.config(code_nav);
        let root = self.project("repo");
        write(&root.join("tool.py"), "def make():\n    return 1\n");
        root
    }
}

#[test]
fn a_python_name_bound_by_imports_or_shared_with_its_module_gives_the_declaration() {
    let bench = Bench::new();
    let root = bench.with_python(json!({}));
    write(&root.join("tone/paint.py"), "def blend(a):\n    return a\n");
    write(&root.join("tone/api.py"), "from tone.paint import blend as mix\n\n\ndef pair(a):\n    return mix(a)\n");
    write(&root.join("view/screen.py"), "from tone.api import mix as stir\n\n\ndef draw():\n    return stir(1)\n");
    write(&root.join("tally.py"), "def tally(n):\n    return n\n");
    write(&root.join("use.py"), "from tally import tally\n\n\ndef run():\n    return tally(1)\n");
    let placed = |value: &Value| {
        let data = &value["data"];
        let held = |key: &str| data["declaration"][key].clone();
        json!([held("file"), held("path"), held("line"), data["via"], value["coverage"]["state"]])
    };
    let (_, alias) = bench.symbol(&root, "definition", "view/screen.py", "stir", &[]);
    assert_eq!(placed(&alias), json!(["tone/paint.py", "blend", 1, "use", "complete"]), "{alias}");
    let (_, twin) = bench.symbol(&root, "definition", "use.py", "tally", &[]);
    assert_eq!(placed(&twin), json!(["tally.py", "tally", 1, "use", "complete"]), "{twin}");
    let (_, own) = bench.symbol(&root, "references", "tone/paint.py", "blend", &[]);
    let (_, through) = bench.symbol(&root, "references", "view/screen.py", "stir", &[]);
    assert_eq!(uses(&through), uses(&own), "{through}");
    assert!(uses(&through).iter().any(|used| used == "view/screen.py - 5:12 call"), "{through}");
    assert_eq!(through["data"]["declaration"], own["data"]["declaration"], "{through}");
    let (_, run) = bench.symbol(&root, "references", "use.py", "tally", &[]);
    assert!(uses(&run).iter().any(|used| used == "use.py - 5:12 call"), "{run}");
    assert_eq!(run["coverage"]["state"], "complete", "{run}");
}

fn outcome(answer: &(i32, Value)) -> (i32, &str, &str) {
    (answer.0, answer.1["status"].as_str().unwrap_or_default(), answer.1["reason"].as_str().unwrap_or_default())
}

#[test]
fn a_python_load_over_the_query_limit_is_loading_and_is_neither_a_failure_nor_a_new_backend() {
    let bench = Bench::new();
    let root = bench.with_python(json!({"query_secs": 1}));
    write(&root.join("scan-late"), "7");
    let first = bench.overview(&root, "tool.py");
    assert_eq!(outcome(&first), (6, "timeout", "loading"), "{}", first.1);
    let pid = bench.nav(&root, &["status"]).1["data"]["pid"].clone();
    let second = bench.overview(&root, "tool.py");
    assert_eq!(outcome(&second), (6, "timeout", "loading"), "{}", second.1);
    let until = Instant::now() + Duration::from_secs(30);
    let loaded = loop {
        let next = bench.overview(&root, "tool.py");
        if next.1["reason"] != "loading" {
            break next;
        }
        assert!(Instant::now() < until, "{}", next.1);
    };
    assert_eq!(outcome(&loaded), (0, "ok", ""), "{}", loaded.1);
    assert_eq!(bench.nav(&root, &["status"]).1["data"]["pid"], pid);
}

#[test]
fn a_python_load_over_load_secs_is_a_failure() {
    let bench = Bench::new();
    let root = bench.with_python(json!({"load_secs": 1}));
    write(&root.join("scan-late"), "60");
    let failed = bench.overview(&root, "tool.py");
    assert_eq!(outcome(&failed), (1, "error", "backend_failed"), "{}", failed.1);
}

#[test]
fn a_stop_of_the_python_backend_leaves_the_script_backend_and_stop_ends_both() {
    let bench = Bench::new();
    let root = bench.with_python(json!({}));
    assert_eq!(bench.overview(&root, "src/app.ts").0, 0);
    assert_eq!(bench.overview(&root, "tool.py").0, 0);
    let pids = |status: &Value| -> Vec<(String, i64)> {
        let held = status["data"]["backends"].as_array().unwrap();
        held.iter().filter_map(|b| Some((b["group"].as_str()?.to_string(), b["pid"].as_i64()?))).collect()
    };
    let both = bench.nav(&root, &["status"]).1;
    assert_eq!((pids(&both).len(), both["data"]["pid"].is_null()), (2, true), "{both}");
    let python = pids(&both)[1].1 as i32;
    signal(python, "-KILL");
    all_gone(&[python], 5);
    assert_eq!(pids(&bench.nav(&root, &["status"]).1), pids(&both)[..1]);
    assert_eq!(bench.overview(&root, "tool.py").0, 0);
    let (_, stopped) = bench.nav(&root, &["stop"]);
    assert_eq!(stopped["data"]["stopped"].as_array().map(Vec::len), Some(2), "{stopped}");
}

#[test]
fn a_config_of_four_keys_names_the_absent_key_of_each_other_language_and_annotate_starts_none() {
    let bench = Bench::new();
    let root = bench.project("repo");
    write(&root.join("tool.py"), "def make():\n    return 1\n");
    write(&root.join("main.rs"), "fn make() {}\n");
    let (_, value) = bench.nav(&root, &["capabilities"]);
    let rows: Vec<(&str, bool, &str)> = value["data"]["languages"]
        .as_array()
        .unwrap_or_else(|| panic!("{value}"))
        .iter()
        .map(|r| (r["id"].as_str().unwrap(), r["available"] == true, r["missing"][0].as_str().unwrap_or_default()))
        .collect();
    assert_eq!(
        rows,
        [("typescript", true, ""), ("javascript", true, ""), ("python", false, "pyright"), ("rust", false, "rust_analyzer"), ("go", false, "gopls")]
    );
    let python = bench.overview(&root, "tool.py");
    assert_eq!(outcome(&python), (5, "unsupported", "backend_not_configured"), "{}", python.1);
    let note = python.1["notes"].to_string();
    assert!(note.contains("python") && note.contains("code_nav.backend.pyright"), "{note}");
    let rust = bench.overview(&root, "main.rs");
    assert_eq!(rust.0, 5, "{}", rust.1);
    let root = bench.with_python(json!({}));
    let (_, annotated) = bench.annotate(&root, "tool.py:2\n");
    assert_eq!((annotated["coverage"]["state"].as_str(), annotated["data"]["skipped"].as_u64()), (Some("partial"), Some(1)), "{annotated}");
    assert!(bench.processes().is_empty());
}

#[test]
fn a_rustup_proxy_is_refused_before_it_runs() {
    let bench = Bench::new();
    let root = bench.project("repo");
    let tools = bench.base.join("cargo-bin");
    script(&tools.join("rustup"), "#!/bin/sh\ntouch \"$(dirname \"$0\")/ran\"\n");
    for name in ["rust-analyzer", "cargo", "rustc"] {
        std::os::unix::fs::symlink("rustup", tools.join(name)).unwrap();
    }
    let mut backend = bench.backend();
    for (key, name) in [("rust_analyzer", "rust-analyzer"), ("cargo", "cargo"), ("rustc", "rustc")] {
        backend[key] = json!(tools.join(name));
    }
    bench.config(json!({"backend": backend}));
    let (_, value) = bench.nav(&root, &["capabilities"]);
    assert_eq!(value["data"]["languages"][3]["reason"], "backend_untrusted", "{value}");
    assert!(!tools.join("ran").exists());
}
