use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Fixture {
    repo: PathBuf,
}

impl Fixture {
    fn new(storage: Value) -> Fixture {
        let base = std::fs::canonicalize(tempfile::tempdir().unwrap().keep()).unwrap();
        let repo = base.join("repo");
        std::fs::create_dir_all(repo.join(".bee/logs")).unwrap();
        std::fs::create_dir_all(base.join("config")).unwrap();
        std::fs::write(repo.join(".bee/onboarding.json"), "{}").unwrap();
        std::fs::write(repo.join(".bee/config.json"), json!({"storage": storage}).to_string()).unwrap();
        let done = Command::new("git").current_dir(&repo).args(["init", "-q"]).env("GIT_TEMPLATE_DIR", "").status().unwrap();
        assert!(done.success());
        Fixture { repo }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = self.isolated(env!("CARGO_BIN_EXE_bee"));
        command.args(args).stdin(Stdio::null());
        command
    }

    fn isolated(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(&self.repo).env("BEEHIVE_CONFIG_DIR", self.repo.with_file_name("config"));
        for var in ["CLAUDE_PROJECT_DIR", "BEE_HERDING_WORKER", "BEE_HERDING_JOB_ID"] {
            command.env_remove(var);
        }
        command
    }

    fn bee(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let out = self.bee(args);
        serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{args:?} printed no JSON ({e}): {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn file(&self, relative: &str) -> PathBuf {
        self.repo.join(".bee").join(relative)
    }

    fn put(&self, relative: &str, content: &str) {
        std::fs::write(self.file(relative), content).unwrap();
    }

    fn get(&self, relative: &str) -> String {
        std::fs::read_to_string(self.file(relative)).unwrap()
    }

    fn has(&self, relative: &str) -> bool {
        self.file(relative).exists()
    }

    fn tool_call(&self, tool: &str) -> Command {
        let payload = json!({"cwd": self.repo, "tool_name": tool}).to_string();
        let mut sh = self.isolated("sh");
        sh.args(["-c", "printf %s \"$1\" | \"$2\" hook tools-logger", "sh", &payload, env!("CARGO_BIN_EXE_bee")]);
        sh
    }

    fn log_tool(&self, tool: &str) {
        assert!(self.tool_call(tool).status().unwrap().success());
    }
}

fn filler(tag: &str, bytes: usize) -> String {
    let empty = json!({"tag": tag, "pad": ""}).to_string().len() + 1;
    format!("{}\n", json!({"tag": tag, "pad": "x".repeat(bytes - empty)}))
}

fn host_permits_agents() -> bool {
    match std::fs::read("/etc/beehive/storage.json") {
        Ok(raw) => serde_json::from_slice::<Value>(&raw).is_ok_and(|v| v["agent_reclaim"] == true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            !Path::new("/etc/claude-code/CLAUDE.md").exists() && !Path::new("/etc/claude-code/managed-settings.json").exists()
        }
        Err(_) => false,
    }
}

fn require_permission_to_remove() {
    assert!(std::env::var("BEE_STORAGE_REMOVAL_TESTS").is_ok_and(|v| v == "1"), "BEE_STORAGE_REMOVAL_TESTS=1 is not set");
    assert!(host_permits_agents() || std::io::stdin().is_terminal(), "this host does not permit a removal without a terminal");
}

#[test]
fn a_log_below_the_limit_does_not_turn() {
    let fixture = Fixture::new(json!({}));
    fixture.put("logs/tools.jsonl", &filler("first", 1000));
    fixture.log_tool("Below");
    assert!(!fixture.has("logs/tools.jsonl.1"));
    assert_eq!(fixture.get("logs/tools.jsonl").lines().count(), 2);
}

#[test]
fn processes_that_append_at_the_limit_lose_no_line_and_make_one_turn() {
    for _ in 0..5 {
        let fixture = Fixture::new(json!({"log_bytes": 20_000}));
        let full = filler("first", 19_990);
        fixture.put("logs/tools.jsonl", &full);
        let names: Vec<String> = (0..16).map(|n| format!("tool-{n}")).collect();
        let children: Vec<_> = names.iter().map(|name| fixture.tool_call(name).stdout(Stdio::null()).spawn().unwrap()).collect();
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        assert_eq!(fixture.get("logs/tools.jsonl.1"), full);
        assert!(!fixture.has("logs/tools.jsonl.2"));
        let current = fixture.get("logs/tools.jsonl");
        assert_eq!(current.lines().count(), names.len());
        for name in &names {
            assert!(current.contains(&format!("\"{name}\"")), "{name} is lost");
        }
    }
}

#[test]
fn a_second_turn_keeps_two_old_copies() {
    let fixture = Fixture::new(json!({"log_bytes": 500}));
    let older = filler("older", 600);
    let newer = filler("newer", 600);
    fixture.put("logs/tools.jsonl.1", &older);
    fixture.put("logs/tools.jsonl", &newer);
    fixture.log_tool("After");
    assert_eq!(fixture.get("logs/tools.jsonl.2"), older);
    assert_eq!(fixture.get("logs/tools.jsonl.1"), newer);
    assert_eq!(fixture.get("logs/tools.jsonl").lines().count(), 1);
    assert!(!fixture.has("logs/tools.jsonl.3"));
}

#[test]
fn with_no_permission_a_full_log_drops_no_old_copy_and_status_names_it() {
    assert!(!host_permits_agents(), "this check needs a host that refuses a removal by an agent");
    let fixture = Fixture::new(json!({"log_bytes": 500}));
    let newer = filler("newer", 600);
    fixture.put("logs/tools.jsonl.2", &filler("oldest", 600));
    fixture.put("logs/tools.jsonl.1", &filler("older", 600));
    fixture.put("logs/tools.jsonl", &newer);
    let sums = || ["logs/tools.jsonl.1", "logs/tools.jsonl.2"].map(|name| format!("{:x}", Sha256::digest(fixture.get(name).as_bytes())));
    let before = sums();
    let agent = |args: &[&str]| fixture.command(args).env("CLAUDECODE", "1").output().unwrap();

    fixture.log_tool("First");
    fixture.log_tool("Second");

    assert_eq!(sums(), before);
    let current = fixture.get("logs/tools.jsonl");
    assert!(current.starts_with(&newer) && current.contains("\"First\"") && current.contains("\"Second\""), "{current}");
    assert_eq!(current.lines().count(), 3);
    assert!(!fixture.has("logs/tools.jsonl.3"));
    let status: Value = serde_json::from_slice(&agent(&["storage", "status", "--json"]).stdout).unwrap();
    let log = &status["logs"][0];
    assert!(log["path"].as_str().unwrap().ends_with("tools.jsonl"), "{status}");
    assert_eq!((log["bytes"].as_u64(), &log["waits_for_owner"]), (Some(current.len() as u64), &json!(true)), "{status}");
    assert!(log["command"].as_str().unwrap().ends_with("bee storage clean --apply"), "{status}");
    let applied = agent(&["storage", "clean", "--apply", "--json"]);
    let out: Value = serde_json::from_slice(&applied.stdout).unwrap();
    assert_eq!((applied.status.code(), &out["logs"][0]["decision"]), (Some(1), &json!("waits_for_owner")), "{out}");
    assert_eq!(sums(), before);

    std::fs::write(fixture.file("config.json"), json!({"storage": {"log_bytes": 500, "log_copies": 0}}).to_string()).unwrap();
    fixture.log_tool("NoCopies");
    assert_eq!(fixture.get("logs/tools.jsonl").lines().count(), 4);
    assert_eq!(sums(), before);
}

#[test]
#[ignore = "NOT RUN: removes data; the owner or CI runs it with BEE_STORAGE_REMOVAL_TESTS=1 and --ignored"]
fn removal_a_third_turn_drops_the_oldest_copy() {
    require_permission_to_remove();
    let fixture = Fixture::new(json!({"log_bytes": 500}));
    fixture.put("logs/tools.jsonl.2", &filler("oldest", 600));
    fixture.put("logs/tools.jsonl.1", &filler("older", 600));
    fixture.put("logs/tools.jsonl", &filler("newer", 600));
    fixture.log_tool("After");
    assert!(fixture.get("logs/tools.jsonl.2").contains("older"));
    assert!(fixture.get("logs/tools.jsonl.1").contains("newer"));
    assert!(!fixture.has("logs/tools.jsonl.3"));
}

#[test]
fn a_dispatch_proof_is_found_in_each_old_copy() {
    let fixture = Fixture::new(json!({}));
    let row = |id: &str| format!("{}\n", json!({"source": "prepare", "dispatch_id": id}));
    fixture.put("logs/dispatch.jsonl.2", &row("in-the-oldest"));
    fixture.put("logs/dispatch.jsonl.1", &row("in-the-newer"));
    for id in ["in-the-oldest", "in-the-newer"] {
        let verified = fixture.json(&["dispatch", "verify", "--dispatch-id", id, "--json"]);
        assert_eq!(verified["ok"], true, "{verified}");
    }
    let missing = fixture.json(&["dispatch", "verify", "--dispatch-id", "nowhere", "--json"]);
    assert_eq!(missing["reason"], "dispatch_not_found", "{missing}");
}

#[test]
fn timings_count_the_rows_of_the_old_copies() {
    let fixture = Fixture::new(json!({}));
    let row = format!("{}\n", json!({"ts": "2026-01-01T00:00:00.000Z", "cmd": "only-old", "ms": 5}));
    fixture.put("logs/timings.jsonl.2", &row);
    fixture.put("logs/timings.jsonl.1", row.trim_end());
    fixture.put("logs/timings.jsonl", &row);
    let report = fixture.json(&["timings", "report", "--json"]);
    let text = report.to_string();
    assert!(text.contains("only-old"), "{text}");
    assert_eq!(report["malformed_count"], 0, "{text}");
    let commands = report["commands"].as_array().unwrap();
    assert_eq!(commands.iter().find(|c| c["command"] == "only-old").unwrap()["count"], 3, "{text}");
}

#[test]
fn records_and_gate_results_never_turn() {
    let fixture = Fixture::new(json!({"log_bytes": 1}));
    let row = filler("record", 200);
    for name in ["decisions.jsonl", "backlog.jsonl", "audit.jsonl", "logs/scribing-runs.jsonl"] {
        fixture.put(name, &row);
    }
    fixture.put("logs/test-results.json", &row);
    let logged = fixture.bee(&["decisions", "log", "--decision", "keep the record", "--rationale", "it is a record", "--relation", "none", "--json"]);
    assert!(logged.status.success(), "{}{}", String::from_utf8_lossy(&logged.stdout), String::from_utf8_lossy(&logged.stderr));
    let added = fixture.bee(&["backlog", "add", "--title", "a row", "--type", "debt", "--severity", "P3", "--layer", "cli", "--json"]);
    assert!(added.status.success(), "{}{}", String::from_utf8_lossy(&added.stdout), String::from_utf8_lossy(&added.stderr));
    fixture.log_tool("Turns");
    fixture.log_tool("TurnsAgain");
    assert!(fixture.has("logs/tools.jsonl.1"));
    assert!(fixture.get("decisions.jsonl").starts_with(&row));
    assert!(fixture.get("backlog.jsonl").starts_with(&row));
    for name in ["decisions.jsonl", "backlog.jsonl", "audit.jsonl", "logs/scribing-runs.jsonl", "logs/test-results.json"] {
        assert!(!fixture.has(&format!("{name}.1")), "{name} turned");
    }
}
