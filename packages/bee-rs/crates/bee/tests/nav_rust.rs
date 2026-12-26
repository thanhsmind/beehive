#![cfg(target_os = "linux")]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const UPSTREAM: &str = "/opt/bee-nav/swelsp-7248816/venv/bin/python";

const SHAPE: &str = "pub struct Circle {
    pub r: u32,
}

impl Circle {
    pub fn new(r: u32) -> Self {
        Self { r }
    }

    pub fn area(&self) -> u32 {
        self.r
    }
}

pub fn make() -> Circle {
    Circle::new(1)
}
";

const MAIN: &str = "use a::Round as Ball;
use a::make as build;

fn main() {
    let c: Ball = build();
    let _d = Ball::new(c.area());
}
";

const MADE: [&str; 4] = ["x/y/a/src/lib.rs:3:16", "x/y/b/src/main.rs:2:16", "x/y/b/src/main.rs:2:8", "x/y/b/src/main.rs:5:19"];

struct Real {
    analyzer: PathBuf,
    cargo: PathBuf,
    rustc: PathBuf,
}

fn real() -> Option<Real> {
    let analyzer = std::env::var_os("BEE_NAV_RUST_ANALYZER")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.bee/tmp/nav/tools/rust-analyzer"));
    let cargo = PathBuf::from(env!("CARGO"));
    let rustc = cargo.with_file_name("rustc");
    let found = Path::new(UPSTREAM).is_file() && analyzer.is_file() && rustc.is_file();
    if !found {
        eprintln!("SKIPPED: nav_rust needs {UPSTREAM}, {} and a rustc beside cargo", analyzer.display());
    }
    found.then(|| Real { analyzer: analyzer.canonicalize().unwrap(), cargo, rustc })
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn script(path: &Path, text: &str) {
    write(path, text);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    assert!(Command::new("git").current_dir(root).args(args).status().unwrap().success());
}

struct Bench {
    _tmp: tempfile::TempDir,
    base: PathBuf,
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
        let tmp = tempfile::Builder::new().prefix("navrs").tempdir_in("/tmp").unwrap();
        let base = tmp.path().canonicalize().unwrap();
        std::fs::create_dir_all(base.join("run")).unwrap();
        let backend = json!({
            "kind": "swelsp",
            "python": UPSTREAM,
            "rust_analyzer": real.analyzer,
            "cargo": real.cargo,
            "rustc": real.rustc,
        });
        let code_nav = json!({"mode": "auto", "start_secs": 30, "query_secs": 30, "backend": backend});
        write(&base.join("config/config.json"), &json!({"code_nav": code_nav}).to_string());
        for name in ["cargo", "rustc"] {
            script(&base.join("cargo-home/bin").join(name), &format!("#!/bin/sh\ntouch {}/marks/home-{name}\nexit 1\n", base.display()));
        }
        std::fs::create_dir_all(base.join("marks")).unwrap();
        Bench { _tmp: tmp, base }
    }

    fn workspace(&self, name: &str) -> PathBuf {
        let root = self.base.join("projects").join(name);
        let package = |name: &str, extra: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{extra}");
        let files = [
            ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"a\", \"b\"]\n".to_string()),
            (
                "Cargo.lock",
                "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"b\"\nversion = \"0.1.0\"\ndependencies = [\n \"a\",\n]\n"
                    .to_string(),
            ),
            ("a/Cargo.toml", package("a", "\n[features]\nextra = []\n")),
            ("a/src/lib.rs", "pub mod shape;\npub use shape::Circle as Round;\npub use shape::make;\n".to_string()),
            ("a/src/shape.rs", SHAPE.to_string()),
            ("b/Cargo.toml", package("b", "\n[dependencies]\na = { path = \"../a\" }\n")),
            ("b/src/main.rs", MAIN.to_string()),
        ];
        for (file, text) in files {
            write(&root.join("x/y").join(file), &text);
        }
        write(&root.join(".gitignore"), ".bee/logs/\n");
        write(&root.join(".bee/config.json"), "{}");
        git(&root, &["init", "-q", "-b", "main"]);
        root
    }

    fn command(&self, root: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command
            .args(args)
            .current_dir(root)
            .env("HOME", &self.base)
            .env("CARGO_HOME", self.base.join("cargo-home"))
            .env("BEEHIVE_CONFIG_DIR", self.base.join("config"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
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
        self.nav(root, &["references", "--file", "x/y/a/src/shape.rs", "--symbol", symbol])
    }

    fn marks(&self) -> Vec<String> {
        std::fs::read_dir(self.base.join("marks")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
    }

    fn rust_backend(&self, root: &Path) -> Value {
        let status = self.nav(root, &["status"]);
        status["data"]["backends"].as_array().unwrap().iter().find(|b| b["group"] == "rust").unwrap().clone()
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

fn partial_for(answer: &Value, reason: &str) {
    assert_eq!(answer["status"], "ok", "{answer}");
    assert_eq!(answer["coverage"]["state"], "partial", "{answer}");
    assert!(answer["coverage"]["reasons"].as_array().unwrap().iter().any(|held| held == reason), "{reason}: {answer}");
}

#[test]
fn a_workspace_two_folders_deep_gives_exact_places() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.workspace("exact");

    let overview = bench.nav(&root, &["overview", "--file", "x/y/a/src/shape.rs"]);
    let paths: Vec<&str> = overview["data"]["symbols"].as_array().unwrap().iter().map(|s| s["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["Circle", "Circle.r", "Circle.new", "Circle.area", "make"], "{overview}");

    let definition = bench.nav(&root, &["definition", "--file", "x/y/b/src/main.rs", "--symbol", "build"]);
    let declared = &definition["data"]["declaration"];
    assert_eq!((&declared["file"], &declared["line"], &declared["column"]), (&json!("x/y/a/src/shape.rs"), &json!(15), &json!(8)), "{definition}");

    let made = bench.references(&root, "make");
    assert_eq!(uses(&made), MADE, "{made}");
    assert_eq!(made["coverage"]["state"], "complete", "{made}");

    let circle = bench.references(&root, "Circle");
    assert_eq!(
        uses(&circle),
        [
            "x/y/a/src/lib.rs:2:16",
            "x/y/a/src/lib.rs:2:26",
            "x/y/a/src/shape.rs:15:18",
            "x/y/a/src/shape.rs:16:5",
            "x/y/a/src/shape.rs:5:6",
            "x/y/a/src/shape.rs:6:27",
            "x/y/a/src/shape.rs:7:9",
            "x/y/b/src/main.rs:1:17",
            "x/y/b/src/main.rs:1:8",
            "x/y/b/src/main.rs:5:12",
            "x/y/b/src/main.rs:6:14",
        ],
        "{circle}"
    );
    assert_eq!(circle["coverage"]["state"], "complete", "{circle}");

    let area = bench.references(&root, "Circle.area");
    assert_eq!(uses(&area), ["x/y/b/src/main.rs:6:26"], "{area}");
    assert!(bench.marks().is_empty(), "{:?}", bench.marks());
}

#[test]
fn files_of_the_project_run_nothing() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let arm = |root: &Path| {
        let work = root.join("x/y");
        let trap = |name: &str, then: &str| {
            let path = work.join(format!("{name}.sh"));
            script(&path, &format!("#!/bin/sh\ntouch {}/marks/{name}\n{then}\n", bench.base.display()));
            path.display().to_string()
        };
        let wrapper = trap("wrapper", "exec \"$@\"");
        let rustc = trap("other-rustc", &format!("exec {} \"$@\"", real.rustc.display()));
        let forced = trap("forced-rustc", &format!("exec {} \"$@\"", real.rustc.display()));
        write(
            &work.join(".cargo/config.toml"),
            &format!(
                "[build]\nrustc = \"{rustc}\"\nrustc-wrapper = \"{wrapper}\"\nrustflags = [\"-Zcodegen-backend=/nonexistent.so\"]\n\n[env]\nRUSTC = {{ value = \"{forced}\", force = true }}\nRUSTC_WRAPPER = {{ value = \"{wrapper}\", force = true }}\nRUSTC_BOOTSTRAP = \"1\"\n"
            ),
        );
        write(&work.join("a/build.rs"), &format!("fn main() {{ std::fs::write(\"{}/marks/build-rs\", \"\").unwrap(); }}\n", bench.base.display()));
        write(&work.join("rust-analyzer.toml"), &format!("[cargo.buildScripts]\nenable = true\noverrideCommand = [\"{wrapper}\"]\n\n[check]\noverrideCommand = [\"{wrapper}\"]\n"));
        write(&work.join("rust-toolchain.toml"), "[toolchain]\nchannel = \"nightly-1999-01-01\"\n");
    };

    let control = bench.workspace("control");
    arm(&control);
    Command::new(&real.cargo)
        .args(["rustc", "--offline", "-Zunstable-options", "--print", "cfg"])
        .current_dir(control.join("x/y/a"))
        .env_remove("RUSTC")
        .env("RUSTC_BOOTSTRAP", "1")
        .env("CARGO_HOME", bench.base.join("control-home"))
        .env("CARGO_TARGET_DIR", bench.base.join("control-target"))
        .output()
        .unwrap();
    assert!(bench.marks().contains(&"wrapper".to_string()), "the trap does not work without bee: {:?}", bench.marks());
    for mark in bench.marks() {
        std::fs::remove_file(bench.base.join("marks").join(mark)).unwrap();
    }

    let root = bench.workspace("armed");
    arm(&root);
    let answer = bench.references(&root, "make");
    assert_eq!(uses(&answer), MADE, "{answer}");
    assert!(bench.marks().is_empty(), "code of the project ran: {:?}", bench.marks());
}

#[test]
fn a_loader_variable_of_the_project_keeps_cargo_out_of_the_workspace() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.workspace("loader");
    write(&root.join("x/y/.cargo/config.toml"), "include = [\"extra.toml\"]\n");
    write(&root.join("x/y/.cargo/extra.toml"), "[env]\nLD_PRELOAD = { value = \"/nonexistent/trap.so\", force = true }\n");

    let answer = bench.references(&root, "make");

    partial_for(&answer, "not_loaded");
}

#[test]
fn a_smaller_load_is_partial_and_never_empty() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);

    let root = bench.workspace("nolock");
    std::fs::remove_file(root.join("x/y/Cargo.lock")).unwrap();
    partial_for(&bench.references(&root, "make"), "not_loaded");
    assert!(!root.join("x/y/Cargo.lock").exists());

    let root = bench.workspace("feature");
    write(&root.join("x/y/a/src/shape.rs"), &format!("{SHAPE}\npub fn lonely() {{}}\n\n#[cfg(feature = \"extra\")]\npub fn gated() {{\n    lonely();\n}}\n"));
    let gated = bench.references(&root, "lonely");
    assert_eq!((&gated["status"], uses(&gated)), (&json!("ok"), vec!["x/y/a/src/shape.rs:23:5".to_string()]), "{gated}");

    write(&root.join("x/y/a/src/lib.rs"), "pub mod shape;\npub use shape::Circle as Round;\npub use shape::make;\n#[cfg(feature = \"extra\")]\npub mod hidden;\n");
    write(&root.join("x/y/a/src/hidden.rs"), "pub fn h() {\n    crate::shape::lonely();\n}\n");
    partial_for(&bench.references(&root, "lonely"), "not_loaded");

    let root = bench.workspace("doctest");
    write(&root.join("x/y/a/src/shape.rs"), &format!("{SHAPE}\n/// lonely();\npub fn lonely() {{}}\n"));
    partial_for(&bench.references(&root, "lonely"), "text_only_matches");
}

#[test]
fn a_dispatched_method_is_not_reported_as_unused() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.workspace("dispatch");
    write(
        &root.join("x/y/a/src/shape.rs"),
        &format!("{SHAPE}\npub trait Named {{\n    fn label(&self) -> u32;\n}}\n\nimpl Named for Circle {{\n    fn label(&self) -> u32 {{\n        1\n    }}\n}}\n\npub fn shown<T: Named>(t: &T) -> u32 {{\n    t.label()\n}}\n"),
    );

    let answer = bench.nav(&root, &["references", "--file", "x/y/a/src/shape.rs", "--symbol", "Circle.label"]);

    partial_for(&answer, "text_only_matches");
}

#[test]
fn a_project_json_without_a_manifest_has_no_rust_backend() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.base.join("projects/json");
    write(&root.join("rust-project.json"), "{\"sysroot\": \"sys\", \"crates\": []}");
    write(&root.join("src/lib.rs"), "pub fn gauge() {}\n");
    git(&root, &["init", "-q", "-b", "main"]);

    let answer = bench.nav(&root, &["overview", "--file", "src/lib.rs"]);

    assert_eq!((&answer["status"], &answer["reason"]), (&json!("unsupported"), &json!("language")), "{answer}");
}

#[test]
fn a_killed_server_and_a_new_manifest_give_a_new_backend_that_answers() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.workspace("again");
    assert_eq!(bench.references(&root, "make")["status"], "ok");
    let first = bench.rust_backend(&root);

    let manifest = root.join("x/y/Cargo.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    write(&manifest, &format!("{text}\n[profile.dev]\ndebug = false\n"));
    assert_eq!(bench.references(&root, "make")["status"], "ok");
    let second = bench.rust_backend(&root);
    assert_ne!(first["pid"], second["pid"]);

    let record = std::fs::read_dir(bench.base.join("run"))
        .unwrap()
        .flatten()
        .flat_map(|users| std::fs::read_dir(users.path()).unwrap().flatten())
        .find_map(|folder| std::fs::read(folder.path().join("record.json")).ok())
        .unwrap();
    let record: Value = serde_json::from_slice(&record).unwrap();
    for process in record["processes"].as_array().unwrap() {
        let pid = process["pid"].as_i64().unwrap();
        if std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|name| name.starts_with("rust-analyzer")) {
            assert!(Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap().success());
        }
    }
    let after: Vec<Value> = (0..3).map(|_| bench.references(&root, "make")).collect();
    assert_eq!(after[2]["status"], "ok", "{after:?}");
}

#[test]
#[ignore = "measures a copy of this crate and needs the crate registry of the user"]
fn measure_a_copy_of_this_workspace() {
    let Some(real) = real() else { return };
    let bench = Bench::new(&real);
    let root = bench.base.join("projects/measure");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let listed = Command::new("git").current_dir(&source).args(["ls-files", "-z"]).output().unwrap();
    for name in listed.stdout.split(|b| *b == 0).filter(|name| !name.is_empty()) {
        let name = std::str::from_utf8(name).unwrap();
        if !source.join(name).is_file() {
            continue;
        }
        let target = root.join("x/y").join(name);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(source.join(name), target).unwrap();
    }
    write(&root.join(".gitignore"), ".bee/logs/\n");
    write(&root.join(".bee/config.json"), "{}");
    git(&root, &["init", "-q", "-b", "main"]);
    let registry = std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(|| Path::new(&std::env::var_os("HOME").unwrap()).join(".cargo"));
    let ask = |args: &[&str]| {
        let mut full = vec!["nav"];
        full.extend_from_slice(args);
        full.push("--json");
        let began = std::time::Instant::now();
        let out = bench.command(&root, &full).env("CARGO_HOME", &registry).output().unwrap();
        (serde_json::from_slice::<Value>(&out.stdout).unwrap(), began.elapsed().as_millis())
    };
    let file = "x/y/crates/bee/src/verbs/nav/definition.rs";

    let (first, start) = ask(&["overview", "--file", file]);
    let (answer, cold) = ask(&["references", "--file", file, "--symbol", "resolve"]);
    let mut warm: Vec<u128> = (0..5).map(|_| ask(&["references", "--file", file, "--symbol", "resolve"]).1).collect();
    warm.sort();
    let (status, _) = ask(&["status"]);

    eprintln!("MEASURE start_and_load_ms={start} first_references_ms={cold} warm_median_ms={} rss_mb={} processes={}", warm[2], status["data"]["rss_mb"], status["data"]["processes"]);
    eprintln!("MEASURE overview={} references={} total={} coverage={}", first["status"], answer["status"], answer["data"]["total"], answer["coverage"]);
    assert_eq!((&first["status"], &answer["status"]), (&json!("ok"), &json!("ok")), "{answer}");
    assert!(!answer["coverage"]["reasons"].as_array().unwrap().iter().any(|held| held == "not_loaded"), "{answer}");
}
