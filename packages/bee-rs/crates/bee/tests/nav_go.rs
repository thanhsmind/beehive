#![cfg(target_os = "linux")]

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

const UPSTREAM: &str = "/opt/bee-nav/swelsp-7248816/venv/bin/python";

const SHAPE: &str = "package shape

// Make builds a Circle.
type Circle struct {
\tR int
}

func (c Circle) Area() int {
\treturn c.R
}

func Make() Circle {
\treturn Circle{R: 1}
}
";

const SHAPE_TEST: &str = "package shape

import \"testing\"

func TestArea(t *testing.T) {
\tif Make().Area() != 1 {
\t\tt.Fail()
\t}
}
";

const EXTERNAL_TEST: &str = "package shape_test

import (
\t\"testing\"

\t\"example.com/a/shape\"
)

func TestMake(t *testing.T) {
\t_ = shape.Make()
}
";

const DRAW: &str = "package draw

import \"example.com/a/shape\"

type Square struct{}

func (Square) Area() int { return 4 }

func Draw() int {
\ts := Square{}
\treturn shape.Make().Area() + s.Area()
}
";

const MAIN: &str = "package main

import \"example.com/a/shape\"

func main() {
\tc := shape.Make()
\t_ = c.Area()
}
";

const SHAPE_FILE: &str = "x/y/a/shape/shape.go";

const MADE: [&str; 4] =
    ["x/y/a/draw/draw.go:11:15", "x/y/a/shape/ext_test.go:10:12", "x/y/a/shape/shape_test.go:6:5", "x/y/b/main.go:6:13"];

const MEASURED: [&str; 3] = ["x/y/a/draw/draw.go:11:22", "x/y/a/shape/shape_test.go:6:12", "x/y/b/main.go:7:8"];

struct Real {
    gopls: PathBuf,
    go: PathBuf,
}

fn real() -> Option<Real> {
    let gopls = std::env::var_os("BEE_NAV_GOPLS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/tmp/nav/tools/gopls"));
    let go = std::env::var_os("BEE_NAV_GO").map(PathBuf::from).or_else(|| {
        std::env::split_paths(&std::env::var_os("PATH")?).map(|folder| folder.join("go")).find(|path| path.is_file())
    });
    let found = Path::new(UPSTREAM).is_file() && gopls.is_file() && go.is_some();
    if !found {
        eprintln!("SKIPPED: nav_go needs {UPSTREAM}, {} and a go on the PATH", gopls.display());
    }
    found.then(|| Real { gopls: gopls.canonicalize().unwrap(), go: go.unwrap() })
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    assert!(Command::new("git").current_dir(root).args(args).status().unwrap().success());
}

fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut waiting = vec![(folder.to_path_buf(), String::new())];
    while let Some((next, above)) = waiting.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = format!("{above}{}", entry.file_name().to_string_lossy());
            if name == ".git" || name == ".bee/logs" {
                continue;
            }
            if path.is_dir() {
                waiting.push((path, format!("{name}/")));
            } else {
                found.insert(name, std::fs::read(path).unwrap());
            }
        }
    }
    found
}

struct Bench {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    proxy: TcpListener,
    go: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        for root in std::fs::read_dir(self.base.join("projects")).into_iter().flatten().flatten() {
            self.command(&root.path(), &["nav", "stop", "--all"]).output().ok();
        }
    }
}

impl Bench {
    fn new(real: &Real) -> Bench {
        let tmp = tempfile::Builder::new().prefix("navgo").tempdir_in("/tmp").unwrap();
        let base = tmp.path().canonicalize().unwrap();
        std::fs::create_dir_all(base.join("run")).unwrap();
        std::fs::create_dir_all(base.join("modules")).unwrap();
        let backend = json!({"kind": "swelsp", "python": UPSTREAM, "gopls": real.gopls, "go": real.go});
        let code_nav = json!({"mode": "auto", "start_secs": 30, "query_secs": 30, "backend": backend});
        write(&base.join("config/config.json"), &json!({"code_nav": code_nav}).to_string());
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        Bench { _tmp: tmp, base, proxy, go: real.go.clone() }
    }

    fn project(&self, name: &str) -> PathBuf {
        let root = self.base.join("projects").join(name);
        let files = [
            ("a/go.mod", "module example.com/a\n\ngo 1.24\n\ntoolchain go1.99.0\n"),
            ("a/shape/shape.go", SHAPE),
            ("a/shape/shape_test.go", SHAPE_TEST),
            ("a/shape/ext_test.go", EXTERNAL_TEST),
            ("a/draw/draw.go", DRAW),
            ("b/go.mod", "module example.com/b\n\ngo 1.24\n\nrequire example.com/a v0.0.0\n\nreplace example.com/a => ../a\n"),
            ("b/go.sum", "example.com/unused v1.0.0/go.mod h1:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=\n"),
            ("b/main.go", MAIN),
        ];
        for (file, text) in files {
            write(&root.join("x/y").join(file), text);
        }
        write(&root.join(".gitignore"), ".bee/logs/\n");
        write(&root.join(".bee/config.json"), "{}");
        git(&root, &["init", "-q", "-b", "main"]);
        root
    }

    fn command(&self, root: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        let proxy = format!("http://{}", self.proxy.local_addr().unwrap());
        command
            .args(args)
            .current_dir(root)
            .env("HOME", &self.base)
            .env("BEEHIVE_CONFIG_DIR", self.base.join("config"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env("GOPATH", self.base.join("gopath"))
            .env("GOMODCACHE", self.base.join("modules"))
            .env("GOPROXY", proxy)
            .env("GOTOOLCHAIN", "auto")
            .env("GOFLAGS", "-mod=mod")
            .env_remove("BEE_NAV");
        command
    }

    fn nav(&self, root: &Path, args: &[&str]) -> Value {
        let mut full = vec!["nav"];
        full.extend_from_slice(args);
        full.push("--json");
        let out = self.command(root, &full).output().unwrap();
        serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn references(&self, root: &Path, symbol: &str) -> Value {
        self.nav(root, &["references", "--file", SHAPE_FILE, "--symbol", symbol])
    }

    fn untouched_network(&self) {
        assert!(self.proxy.accept().is_err(), "a request reached the proxy");
        assert!(files(&self.base.join("modules")).is_empty(), "the module cache grew {:?}", files(&self.base.join("modules")).keys());
    }
}

fn uses(answer: &Value) -> Vec<String> {
    let mut found: Vec<String> = answer["data"]["groups"]
        .as_array()
        .unwrap_or_else(|| panic!("{answer}"))
        .iter()
        .flat_map(|group| {
            let file = group["file"].as_str().unwrap();
            group["uses"].as_array().unwrap().iter().map(move |used| format!("{file}:{}:{}", used["line"], used["column"]))
        })
        .collect();
    found.sort();
    found
}

fn complete(answer: &Value) {
    assert_eq!((&answer["status"], &answer["coverage"]["state"]), (&json!("ok"), &json!("complete")), "{answer}");
}

fn partial_for(answer: &Value, reason: &str) {
    assert_eq!(answer["status"], "ok", "{answer}");
    assert_eq!(answer["coverage"]["state"], "partial", "{answer}");
    assert!(answer["coverage"]["reasons"].as_array().unwrap().iter().any(|held| held == reason), "{reason}: {answer}");
}

#[test]
fn two_modules_below_the_root_give_exact_places_and_nothing_changes() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.project("exact");
    let before = files(&root);

    let overview = bench.nav(&root, &["overview", "--file", SHAPE_FILE]);
    let paths: Vec<&str> = overview["data"]["symbols"].as_array().unwrap().iter().map(|s| s["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["Circle", "Circle.R", "Circle.Area", "Make"], "{overview}");

    let definition = bench.nav(&root, &["definition", "--file", "x/y/b/main.go", "--symbol", "Make"]);
    let declared = &definition["data"]["declaration"];
    assert_eq!((&declared["file"], &declared["line"], &declared["column"]), (&json!(SHAPE_FILE), &json!(12), &json!(6)), "{definition}");

    let method = bench.nav(&root, &["definition", "--file", "x/y/b/main.go", "--symbol", "Area"]);
    let declared = &method["data"]["declaration"];
    assert_eq!((&declared["path"], &declared["line"], &declared["column"]), (&json!("Circle.Area"), &json!(8), &json!(17)), "{method}");

    let cold = bench.references(&root, "Make");
    assert_eq!(uses(&cold), MADE, "{cold}");
    complete(&cold);
    let warm = bench.references(&root, "Make");
    assert_eq!(uses(&warm), MADE, "{warm}");

    let area = bench.references(&root, "Circle.Area");
    assert_eq!(uses(&area), MEASURED, "{area}");
    complete(&area);

    assert_eq!(files(&root), before);
    bench.untouched_network();

    write(&root.join("x/y/a/draw/word.go"), "package draw\n\nconst word = \"Make\"\n");
    partial_for(&bench.references(&root, "Make"), "text_only_matches");
}

const DEPENDENCY: [&str; 3] = ["golang.org/x/sync@v0.25.0", "cache/download/golang.org/x/sync", "cache/download/sumdb"];

fn fill(cache: &Path) -> bool {
    let held = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/tmp/nav/tools/gomod");
    if !DEPENDENCY.iter().all(|part| held.join(part).is_dir()) {
        eprintln!("SKIPPED: this case needs golang.org/x/sync in {}", held.display());
        return false;
    }
    for part in DEPENDENCY {
        for (name, bytes) in files(&held.join(part)) {
            let target = cache.join(part).join(name);
            write_bytes(&target, &bytes);
        }
    }
    true
}

#[test]
fn a_workspace_without_sums_is_not_written_and_a_workspace_above_is_not_read() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let cache = bench.base.join("modules");
    if !fill(&cache) {
        return;
    }

    let project = |name: &str| {
        let root = bench.project(name);
        write(&root.join("x/y/go.work"), "go 1.24\n\nuse (\n\t./a\n\t./b\n)\n");
        write(
            &root.join("x/y/b/go.mod"),
            "module example.com/b\n\ngo 1.24\n\nrequire (\n\texample.com/a v0.0.0\n\tgolang.org/x/sync v0.25.0\n)\n\nreplace example.com/a => ../a\n",
        );
        write(&root.join("x/y/b/dep.go"), "package main\n\nimport \"golang.org/x/sync/errgroup\"\n\nvar group errgroup.Group\n");
        root
    };

    let control = project("control");
    let listed = Command::new(&bench.go)
        .args(["list", "-deps", "./..."])
        .current_dir(control.join("x/y/b"))
        .env("GOMODCACHE", &cache)
        .env("GOPATH", bench.base.join("gopath"))
        .env("GOCACHE", bench.base.join("control-cache"))
        .env("GOPROXY", "off")
        .env("GOTOOLCHAIN", "local")
        .env("GOENV", "off")
        .env("GOFLAGS", "")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&listed.stderr);
    assert!(control.join("x/y/go.work.sum").is_file(), "go does not write go.work.sum without bee: {said}");

    let root = project("armed");
    write(&bench.base.join("projects/go.work"), "go 1.24\n\nuse ./nowhere\n");
    let before = files(&root);
    let held = files(&cache);

    let made = bench.references(&root, "Make");

    assert_eq!(uses(&made), MADE, "{made}");
    complete(&made);
    assert_eq!(files(&root), before);
    assert_eq!(files(&cache), held);
    assert!(bench.proxy.accept().is_err(), "a request reached the proxy");
}

#[test]
fn code_that_the_server_does_not_load_is_partial_and_never_empty() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let lonely = format!("{SHAPE}\nfunc Lonely() {{}}\n");

    for (name, file) in [
        ("tag", "//go:build special\n\npackage shape\n\nfunc hidden() { Lonely() }\n"),
        ("cgo", "package shape\n\n// int one(void) { return 1; }\nimport \"C\"\n\nfunc hidden() { Lonely() }\n"),
    ] {
        let root = bench.project(name);
        write(&root.join(SHAPE_FILE), &lonely);
        write(&root.join("x/y/a/shape/hidden.go"), file);
        partial_for(&bench.references(&root, "Lonely"), "not_loaded");
        let inside = bench.nav(&root, &["references", "--file", "x/y/a/shape/hidden.go", "--symbol", "hidden"]);
        partial_for(&inside, "not_loaded");
    }

    let root = bench.project("newer");
    write(&root.join("x/y/a/go.mod"), "module example.com/a\n\ngo 1.99\n");
    write(&root.join(SHAPE_FILE), &lonely);
    let before = files(&root);
    let newer = bench.references(&root, "Lonely");
    partial_for(&newer, "not_loaded");
    assert_eq!(files(&root), before);
    bench.untouched_network();
}

#[test]
fn a_call_through_an_interface_of_another_module_is_not_reported_as_unused() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.project("dispatch");
    write(&root.join(SHAPE_FILE), &format!("{SHAPE}\nfunc (c Circle) Label() string {{\n\treturn \"\"\n}}\n"));
    write(
        &root.join("x/y/b/show.go"),
        "package main\n\nimport \"example.com/a/shape\"\n\ntype named interface{ Label() string }\n\nfunc show(n named) { _ = n.Label() }\n\nfunc both() { show(shape.Make()) }\n",
    );

    let answer = bench.references(&root, "Circle.Label");

    partial_for(&answer, "text_only_matches");
}

fn size_kb(folder: &Path) -> u64 {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            let held = entry.path();
            match std::fs::symlink_metadata(&held) {
                Ok(meta) if meta.is_dir() => size_kb(&held),
                Ok(meta) if meta.is_file() => meta.len().div_ceil(1024),
                _ => 0,
            }
        })
        .sum()
}

#[test]
#[ignore = "measures a copy of golang.org/x/tools and needs its module cache"]
fn measure_a_copy_of_x_tools() {
    let Some(real) = real() else { return };
    let held = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/tmp/nav/tools/gomod");
    let source = std::fs::read_dir(held.join("golang.org/x"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("tools@v0.53")));
    let Some(source) = source else {
        eprintln!("SKIPPED: no golang.org/x/tools in {}", held.display());
        return;
    };
    let bench = Bench::new(&real);
    let root = bench.base.join("projects/measure");
    let uncached = ["github.com/google/go-cmp", "github.com/yuin/goldmark", "golang.org/x/net"];
    let all = files(&source);
    let folder = |name: &str| name.rsplit_once('/').map_or("", |(folder, _)| folder).to_string();
    let importing: BTreeSet<String> = all
        .iter()
        .filter(|(name, _)| name.ends_with(".go"))
        .filter(|(_, bytes)| {
            let text = String::from_utf8_lossy(bytes);
            uncached.iter().any(|module| text.contains(&format!("\"{module}/")))
        })
        .map(|(name, _)| folder(name))
        .collect();
    let complete_copy = std::env::var_os("BEE_NAV_MEASURE_ALL").is_none();
    for (name, bytes) in all {
        if !complete_copy {
            write_bytes(&root.join(&name), &bytes);
        } else if name == "go.mod" {
            let text = String::from_utf8(bytes).unwrap();
            let kept: Vec<&str> = text.lines().filter(|line| !uncached.iter().any(|module| line.contains(&format!("{module} ")))).collect();
            write(&root.join(&name), &(kept.join("\n") + "\n"));
        } else if !importing.contains(&folder(&name)) {
            write_bytes(&root.join(&name), &bytes);
        }
    }
    write(&root.join(".gitignore"), ".bee/logs/\n");
    write(&root.join(".bee/config.json"), "{}");
    git(&root, &["init", "-q", "-b", "main"]);
    let held = held.canonicalize().unwrap();
    let ask = |args: &[&str]| {
        let mut full = vec!["nav"];
        full.extend_from_slice(args);
        full.push("--json");
        let began = std::time::Instant::now();
        let out = bench.command(&root, &full).env("GOMODCACHE", &held).output().unwrap();
        (serde_json::from_slice::<Value>(&out.stdout).unwrap(), began.elapsed().as_millis())
    };
    let file = "go/ast/astutil/enclosing.go";

    let (first, start) = ask(&["overview", "--file", file]);
    let (answer, cold) = ask(&["references", "--file", file, "--symbol", "PathEnclosingInterval"]);
    let mut warm: Vec<u128> = (0..5).map(|_| ask(&["references", "--file", file, "--symbol", "PathEnclosingInterval"]).1).collect();
    warm.sort();
    let (again, _) = ask(&["references", "--file", file, "--symbol", "PathEnclosingInterval"]);
    let (status, _) = ask(&["status"]);

    let mut sizes = Vec::new();
    for user in std::fs::read_dir(bench.base.join("run")).unwrap().flatten() {
        for folder in std::fs::read_dir(user.path()).unwrap().flatten() {
            sizes.push(["gocache", "gopls", "home"].map(|part| size_kb(&folder.path().join(part))));
        }
    }
    eprintln!("MEASURE start_and_load_ms={start} first_references_ms={cold} warm_median_ms={} rss_mb={} processes={}", warm[2], status["data"]["rss_mb"], status["data"]["processes"]);
    eprintln!("MEASURE overview={} references={} total={} coverage={}", first["status"], answer["status"], answer["data"]["total"], answer["coverage"]);
    eprintln!("MEASURE gocache_gopls_home_kb={sizes:?}");
    assert_eq!((&first["status"], &answer["status"]), (&json!("ok"), &json!("ok")), "{answer}");
    assert_eq!(uses(&answer), uses(&again), "cold and warm differ");
}
