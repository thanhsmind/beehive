#![cfg(unix)]

use serde_json::{json, Value};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const AGENT_VARS: [&str; 8] = [
    "CLAUDECODE",
    "CLAUDE_CODE_SESSION_ID",
    "BEE_SESSION_ID",
    "PI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CODEX_THREAD_ID",
    "BEE_HERDING_WORKER",
    "PASEO_AGENT_ID",
];

fn key(name: &str) -> String {
    format!("{name}-{}", "a1".repeat(32))
}

fn git(dir: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_TEMPLATE_DIR", "")
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).into_owned()
}

struct Projects {
    base: PathBuf,
}

impl Projects {
    fn new() -> Projects {
        let base = std::fs::canonicalize(tempfile::tempdir().unwrap().keep()).unwrap();
        for dir in ["t", "config", "source"] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
        }
        std::fs::write(base.join("source/payload"), "x".repeat(100_000)).unwrap();
        let projects = Projects { base };
        for name in ["one", "two"] {
            let repo = projects.repo(name);
            std::fs::create_dir_all(repo.join(".bee")).unwrap();
            std::fs::write(repo.join(".bee/onboarding.json"), "{}").unwrap();
            projects.limits(name, json!({}));
            git(&repo, &["init", "-q"]);
        }
        projects
    }

    fn repo(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    fn limits(&self, name: &str, storage: Value) {
        std::fs::write(self.repo(name).join(".bee/config.json"), json!({"storage": storage}).to_string()).unwrap();
    }

    fn command(&self, name: &str, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command.current_dir(self.repo(name)).args(args).env("BEEHIVE_CONFIG_DIR", self.base.join("config"));
        for var in AGENT_VARS {
            command.env_remove(var);
        }
        command.env_remove("BEE_RUN_DIR").env("CLAUDECODE", "1").env("TMPDIR", self.base.join("t")).stdin(Stdio::null());
        command
    }

    fn json(&self, name: &str, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        if let Some(at) = all.iter().position(|a| *a == "--") {
            all.insert(at, "--json");
        } else {
            all.push("--json");
        }
        parsed(&self.command(name, &all).output().unwrap())
    }

    fn put(&self, name: &str, entry: &str) -> Value {
        let source = self.base.join("source");
        self.json(name, &["storage", "cache", "put", "--key", &key(entry), "--from", source.to_str().unwrap()])
    }

    fn list(&self, name: &str) -> Value {
        self.json(name, &["storage", "cache", "list"])
    }

    fn entry(&self, name: &str, entry: &str) -> Value {
        let list = self.list(name);
        list["entries"].as_array().unwrap().iter().find(|e| e["key"] == key(entry)).cloned().unwrap_or(Value::Null)
    }

    fn in_a_run(&self, name: &str, script: &str) -> Command {
        let script = format!("set -e; bee='{}'; {script}", env!("CARGO_BIN_EXE_bee"));
        self.command(name, &["storage", "run", "--feature", "f", "--", "sh", "-c", &script])
    }
}

fn parsed(out: &Output) -> Value {
    let text = String::from_utf8_lossy(&out.stdout);
    let last = text.lines().last().unwrap_or_default();
    serde_json::from_str(last).unwrap_or_else(|e| panic!("{e}: {text} / {}", String::from_utf8_lossy(&out.stderr)))
}

fn succeeded(out: Output) {
    assert!(out.status.success(), "{} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

fn wait_for(path: &Path) {
    let began = Instant::now();
    while !path.exists() {
        assert!(began.elapsed() < Duration::from_secs(20), "{} never came", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read_only(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(path).unwrap().permissions().mode() & 0o222 == 0
}

#[test]
fn two_projects_that_ask_at_one_time_get_one_build_and_one_read_only_entry() {
    let projects = Projects::new();
    let log = projects.base.join("builds");
    let build = format!("echo build >> '{}'; sleep 1; echo made > \"$BEE_CACHE_BUILD_DIR/made\"", log.display());
    let children: Vec<_> = ["one", "two"]
        .map(|name| {
            let args = ["storage", "cache", "put", "--key", &key("tool"), "--json", "--", "sh", "-c", &build];
            projects.command(name, &args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
        })
        .into_iter()
        .collect();
    let answers: Vec<Value> = children.into_iter().map(|child| parsed(&child.wait_with_output().unwrap())).collect();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "build\n");
    assert_eq!(answers.iter().filter(|a| a["built"] == true).count(), 1, "{answers:?}");
    assert_eq!(answers[0]["path"], answers[1]["path"], "{answers:?}");
    let tree = PathBuf::from(answers[0]["path"].as_str().unwrap());
    assert!(read_only(&tree) && read_only(&tree.join("made")));
    let entry = projects.entry("one", "tool");
    assert_eq!(entry["projects"], 2, "{entry}");
    let (one, two) = (projects.list("one"), projects.list("two"));
    assert_eq!(one["project_charge"], entry["charge"], "{one}");
    assert_eq!(two["project_charge"], entry["charge"], "{two}");
    assert!(one["charge"].as_u64().unwrap() < 2 * entry["charge"].as_u64().unwrap() + 65_536, "{one}");
}

#[test]
fn a_build_that_stops_leaves_no_entry() {
    let projects = Projects::new();
    let failed = projects.json("one", &["storage", "cache", "put", "--key", &key("tool"), "--", "sh", "-c", "echo half > \"$BEE_CACHE_BUILD_DIR/half\"; exit 3"]);
    assert_eq!(failed["kind"], "build_failed", "{failed}");
    let marker = projects.base.join("started");
    let script = format!("echo half > \"$BEE_CACHE_BUILD_DIR/half\"; touch '{}'; exec sleep 3", marker.display());
    let mut killed = projects.command("one", &["storage", "cache", "put", "--key", &key("tool"), "--", "sh", "-c", &script]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    wait_for(&marker);
    killed.kill().unwrap();
    killed.wait().unwrap();
    let list = projects.list("one");
    assert_eq!(list["entries"], json!([]), "{list}");
    assert_eq!(list["stopped_builds"].as_array().unwrap().len(), 2, "{list}");
    let again = projects.json("one", &["storage", "cache", "put", "--key", &key("tool"), "--", "sh", "-c", "echo whole > \"$BEE_CACHE_BUILD_DIR/whole\""]);
    assert_eq!(again["built"], true, "{again}");
    assert!(!PathBuf::from(again["path"].as_str().unwrap()).join("half").exists());

    projects.limits("one", json!({"project_cache_bytes": 200_000}));
    let finished = projects.base.join("finished");
    let grows = format!(
        "i=0; while [ $i -lt 100 ]; do head -c 10000 /dev/zero >> \"$BEE_CACHE_BUILD_DIR/big\"; i=$((i+1)); sleep 0.05; done; touch '{}'",
        finished.display()
    );
    let stopped = projects.json("one", &["storage", "cache", "put", "--key", &key("big"), "--", "sh", "-c", &grows]);
    assert_eq!(stopped["kind"], "storage_limit", "{stopped}");
    assert!(stopped.to_string().contains("while bee built it"), "{stopped}");
    assert!(!finished.exists(), "the build ran to its end");
    assert_eq!(projects.entry("one", "big"), Value::Null);
}

#[test]
fn a_case_gets_its_own_writable_copy_of_a_sample_repository() {
    let projects = Projects::new();
    let recipe = "cd \"$BEE_CACHE_BUILD_DIR\" && git init -q && echo first > file && git add file && git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -qm first";
    let built = projects.json("one", &["storage", "cache", "put", "--key", &key("sample"), "--", "sh", "-c", recipe]);
    let tree = PathBuf::from(built["path"].as_str().unwrap());
    let take = format!("\"$bee\" storage cache path --key {} --copy", key("sample"));
    let script = format!(
        "{take} case-1; cd \"$BEE_RUN_DIR/case-1\"; echo changed > file; git -c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false commit -qam second; cd \"$BEE_RUN_DIR\"; {take} cases/two; cp cases/two/file seen; if {take} case-1; then exit 9; fi; echo \"$BEE_RUN_DIR\" > '{}'",
        projects.base.join("data").display()
    );
    succeeded(projects.in_a_run("one", &script).output().unwrap());
    let data = PathBuf::from(std::fs::read_to_string(projects.base.join("data")).unwrap().trim());
    assert_eq!(std::fs::read_to_string(data.join("seen")).unwrap(), "first\n");
    assert_eq!(std::fs::read_to_string(tree.join("file")).unwrap(), "first\n");
    assert!(read_only(&tree.join("file")));
    assert_eq!(git(&data.join("case-1"), &["log", "--format=%s"]), "second\nfirst\n");
    assert_eq!(git(&data.join("cases/two"), &["log", "--format=%s"]), "first\n");
}

#[test]
fn a_full_cache_names_the_oldest_free_entry_and_never_a_live_one() {
    let projects = Projects::new();
    assert_eq!(projects.put("one", "held")["built"], true);
    let (ready, go) = (projects.base.join("ready"), projects.base.join("go"));
    let script = format!(
        "\"$bee\" storage cache path --key {}; touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done; \"$bee\" storage cache release --key {}; touch '{}.released'; while [ ! -e '{}.end' ]; do sleep 0.05; done",
        key("held"),
        ready.display(),
        go.display(),
        key("held"),
        go.display(),
        go.display()
    );
    let mut run = projects.in_a_run("one", &script).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    wait_for(&ready);
    projects.put("one", "old");
    projects.put("one", "newer");
    let held = projects.entry("one", "held");
    assert_eq!(held["users"].as_array().unwrap().len(), 1, "{held}");
    let used = |name| projects.entry("one", name)["used"].as_str().unwrap().to_string();
    assert!(used("held") < used("old"), "the live entry must be the oldest");
    let each = held["charge"].as_u64().unwrap();
    projects.limits("one", json!({"project_cache_bytes": 3 * each + 40_000}));

    let refused = projects.put("one", "more");
    let text = refused.to_string();
    assert_eq!(refused["kind"], "storage_limit", "{text}");
    assert!(text.contains(&format!("go first: {};", key("old"))) && text.contains("waits_for_owner") && text.contains("cache put --key"), "{text}");

    std::fs::write(&go, "").unwrap();
    wait_for(&projects.base.join("go.released"));
    assert_eq!(projects.entry("one", "held")["users"], json!([]));
    let released = projects.put("one", "more");
    assert!(released.to_string().contains(&format!("go first: {};", key("held"))), "{released}");
    std::fs::write(projects.base.join("go.end"), "").unwrap();
    assert!(run.wait().unwrap().success());

    projects.limits("one", json!({}));
    projects.limits("two", json!({"machine_cache_bytes": 3 * each}));
    let machine = projects.put("two", "more");
    assert_eq!(machine["kind"], "storage_limit", "{machine}");
    projects.limits("two", json!({"project_cache_bytes": 50_000}));
    let whole = projects.put("two", "more");
    assert!(whole.to_string().contains("free entries are not enough"), "{whole}");

    let list = projects.list("one");
    assert_eq!(list["entries"].as_array().unwrap().len(), 3, "{list}");
    assert_eq!(list["stopped_builds"], json!([]), "{list}");
}

#[test]
fn the_scope_says_account_machine_or_degraded_and_bad_input_makes_no_entry() {
    let projects = Projects::new();
    assert_eq!(projects.list("one")["scope"], "account");
    let shared = projects.base.join("shared");
    let global = |dir: &Path| std::fs::write(projects.base.join("config/config.json"), json!({"storage": {"cache_dir": dir}}).to_string()).unwrap();
    global(&shared);
    let status = projects.json("one", &["storage", "status"]);
    assert_eq!(status["scope"], "degraded", "{status}");
    assert!(status["degraded_reason"].as_str().unwrap().contains("shared"), "{status}");
    assert_eq!(projects.put("one", "tool")["kind"], "degraded");
    assert!(!shared.exists());
    std::fs::create_dir(&shared).unwrap();
    assert_eq!(projects.list("one")["scope"], "machine");

    let outside = projects.base.join("source/out");
    std::os::unix::fs::symlink("../one", &outside).unwrap();
    let linked = projects.put("one", "linked");
    assert_eq!(linked["kind"], "bad_content", "{linked}");
    let short = projects.json("one", &["storage", "cache", "put", "--key", "tool", "--from", "."]);
    assert_eq!(short["kind"], "bad_key", "{short}");
    let alone = projects.json("one", &["storage", "cache", "path", "--key", &key("tool")]);
    assert_eq!(alone["kind"], "no_run", "{alone}");
    let list = projects.list("one");
    assert_eq!((&list["entries"], &list["stopped_builds"]), (&json!([]), &json!([])), "{list}");
}

#[test]
#[ignore = "NOT RUN: removes data; the owner or CI runs it with BEE_STORAGE_REMOVAL_TESTS=1 and --ignored"]
fn removal_the_oldest_free_entry_goes_first_and_a_stopped_build_is_swept() {
    assert!(std::env::var("BEE_STORAGE_REMOVAL_TESTS").is_ok_and(|v| v == "1"), "NOT RUN: set BEE_STORAGE_REMOVAL_TESTS=1");
    let host = std::fs::read("/etc/beehive/storage.json").is_ok_and(|raw| serde_json::from_slice::<Value>(&raw).is_ok_and(|v| v["agent_reclaim"] == true));
    assert!(host || std::io::stdin().is_terminal(), "NOT RUN: it needs a host file or a terminal that permits a removal");
    let projects = Projects::new();
    let source = projects.base.join("source");
    let put = |entry: &str| {
        let mut command = projects.command("one", &["storage", "cache", "put", "--key", &key(entry), "--from", source.to_str().unwrap(), "--json"]);
        command.env_remove("CLAUDECODE").stdin(Stdio::inherit());
        parsed(&command.output().unwrap())
    };
    let failed = projects.json("one", &["storage", "cache", "put", "--key", &key("half"), "--", "sh", "-c", "echo half > \"$BEE_CACHE_BUILD_DIR/half\"; exit 3"]);
    assert_eq!(failed["kind"], "build_failed", "{failed}");
    let stopped = projects.list("one")["stopped_builds"].as_array().unwrap().clone();
    assert_eq!(stopped.len(), 1, "{stopped:?}");

    assert_eq!(put("old")["built"], true);
    assert!(!Path::new(stopped[0].as_str().unwrap()).exists(), "the stopped build is swept");
    assert_eq!(put("newer")["built"], true);
    let each = projects.entry("one", "old")["charge"].as_u64().unwrap();
    projects.limits("one", json!({"project_cache_bytes": 2 * each + 40_000}));
    assert_eq!(put("third")["built"], true);
    assert_eq!(projects.entry("one", "old"), Value::Null);
    assert!(projects.entry("one", "newer").is_object() && projects.entry("one", "third").is_object());
    let audit = projects.json("one", &["storage", "audit"]).to_string();
    assert!(audit.contains("least recently used") && audit.contains("a stopped build"), "{audit}");
}
