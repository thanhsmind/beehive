#![cfg(unix)]

use serde_json::{json, Value};
use std::io::Write;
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
const CLOCK: &str = "BEE_STORAGE_TEST_CLOCK";

struct Project {
    base: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new() -> Project {
        let base = std::fs::canonicalize(tempfile::tempdir().unwrap().keep()).unwrap();
        let root = base.join("project");
        for dir in [root.join(".bee/tmp"), base.join("t"), base.join("config")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(root.join(".bee/onboarding.json"), "{}").unwrap();
        Project { base, root }
    }

    fn declare(&self, test: &str) {
        let config = json!({"commands": {"test": test}, "storage": {"test_data_bytes": 300_000}});
        std::fs::write(self.root.join(".bee/config.json"), config.to_string()).unwrap();
    }

    fn bee(&self, args: &[&str], clock: Option<&str>, stdin: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command.current_dir(&self.root).args(args).env("BEEHIVE_CONFIG_DIR", self.base.join("config")).env_remove(CLOCK);
        for var in AGENT_VARS {
            command.env_remove(var);
        }
        if let Some(clock) = clock {
            command.env(CLOCK, clock);
        }
        command.env("CLAUDECODE", "1").env("TMPDIR", self.base.join("t")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    }

    fn record(&self) -> Value {
        read_json(&self.root.join(".bee/logs/test-results.json"))
    }

    fn guard(&self, command: &str) -> (i32, String) {
        let event = json!({"cwd": self.root, "hook_event_name": "PreToolUse", "tool_name": "Bash", "session_id": "s", "tool_input": {"command": command}});
        let out = self.bee(&["hook", "write-guard"], None, &event.to_string());
        (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
    }

    fn age_the_stored_measurement(&self) -> u64 {
        let file = self.root.join(".bee/test-runs/growth.json");
        let mut stored = read_json(&file);
        stored["seen_at_millis"] = json!(0);
        std::fs::write(&file, stored.to_string()).unwrap();
        stored["baseline"].as_u64().unwrap()
    }

    fn runs(&self, feature: &str) -> Vec<PathBuf> {
        let listing = std::fs::read_dir(self.root.join(".bee/test-runs").join(feature));
        listing.map(|entries| entries.map(|e| e.unwrap().path()).collect()).unwrap_or_default()
    }
}

fn read_json(file: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

fn text(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

#[test]
fn bee_test_the_guard_and_the_session_start_keep_the_limit() {
    let project = Project::new();

    project.declare("echo small > \"$BEE_RUN_DIR/out\"");
    let passed = project.bee(&["test"], None, "");
    assert_eq!(passed.status.code(), Some(0), "{}", text(&passed));
    let runs = project.runs("bee-test");
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(runs[0].join("owner.json").is_file());

    project.declare("head -c 600000 /dev/urandom > \"$BEE_RUN_DIR/big\"");
    let stopped = project.bee(&["test"], None, "");
    assert_eq!(stopped.status.code(), Some(90), "{}", text(&stopped));
    let record = project.record();
    assert_eq!(record["green"], false, "{record}");
    assert!(record["commands"][0]["failure_excerpt"].as_str().unwrap().starts_with("storage_limit:"), "{record}");

    project.declare("echo ran > ran-after-the-limit");
    let refused = project.bee(&["test"], None, "");
    assert_eq!(refused.status.code(), Some(90), "{}", text(&refused));
    assert!(text(&refused).contains("storage_limit:"), "{}", text(&refused));
    assert!(!project.root.join("ran-after-the-limit").exists());

    std::fs::write(project.root.join(".bee/tmp/old"), vec![1u8; 600_000]).unwrap();
    let (code, said) = project.guard("mkdir -p .bee/tmp/new");
    assert_eq!(code, 0, "old data is the baseline: {said}");
    std::fs::write(project.root.join(".bee/tmp/grown"), vec![1u8; 600_000]).unwrap();
    assert!(project.age_the_stored_measurement() >= 600_000);
    let (code, said) = project.guard("mkdir -p .bee/tmp/new");
    assert_eq!(code, 2, "{said}");
    for named in ["storage_limit:", "`bee storage status`", "`bee storage run --feature"] {
        assert!(said.contains(named), "{said}");
    }
    for passes in ["cat .bee/tmp/old", "rm .bee/tmp/grown", "bee storage status", "ls"] {
        let (code, said) = project.guard(passes);
        assert_eq!(code, 0, "{passes}: {said}");
    }

    let growth = project.root.join(".bee/test-runs/growth.json");
    std::fs::write(&growth, "not json").unwrap();
    let (code, said) = project.guard("mkdir -p .bee/tmp/new");
    assert!(code == 0 && said.contains("baseline_lost"), "{code}: {said}");
    assert_eq!(std::fs::read_to_string(&growth).unwrap(), "not json");

    let shown = project.bee(&["storage", "status", "--json"], None, "");
    let scratch: Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(scratch["scratch"]["state"], "baseline_lost", "{}", text(&shown));
    assert!(scratch["scratch"]["charge"].as_u64().unwrap() > 0, "{}", text(&shown));
    let own = project.bee(&["storage", "clean", "--new-baseline", "--apply"], None, "");
    assert_eq!(own.status.code(), Some(1), "{}", text(&own));
    assert!(text(&own).contains("owner_only"), "{}", text(&own));
    assert_eq!(std::fs::read_to_string(&growth).unwrap(), "not json");

    let script = "echo x > \"$BEE_RUN_DIR/f\"; exit 1";
    let args = ["storage", "run", "--feature", "old", "--", "sh", "-c", script];
    let failed = project.bee(&args, Some("2030-01-01T00:00:00Z"), "");
    assert_eq!(failed.status.code(), Some(1), "{}", text(&failed));
    let state = project.runs("old")[0].join("state.json");
    let due = |state: &Value| state["waits_for_owner"] == true || !state["data_freed_at"].is_null();
    assert!(!due(&read_json(&state)));
    let event = json!({"cwd": project.root, "hook_event_name": "SessionStart", "source": "startup", "session_id": "s"});
    let started = project.bee(&["hook", "session-init"], Some("2030-01-02T01:00:00Z"), &event.to_string());
    assert_eq!(started.status.code(), Some(0), "{}", text(&started));
    let began = Instant::now();
    while !due(&read_json(&state)) {
        assert!(began.elapsed() < Duration::from_secs(60), "the session start did not reclaim: {}", read_json(&state));
        std::thread::sleep(Duration::from_millis(50));
    }
}
