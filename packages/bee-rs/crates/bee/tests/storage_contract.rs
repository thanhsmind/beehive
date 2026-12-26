#![cfg(unix)]

use serde_json::{json, Value};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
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
const START: &str = "2030-01-01T00:00:00Z";
const NEXT_DAY: &str = "2030-01-02T01:00:00Z";
const SOON: &str = "2030-01-01T23:00:00Z";

fn host_permits_agents() -> bool {
    std::fs::read("/etc/beehive/storage.json").is_ok_and(|raw| serde_json::from_slice::<Value>(&raw).is_ok_and(|v| v["agent_reclaim"] == true))
}

fn removal_tests_asked() -> bool {
    std::env::var("BEE_STORAGE_REMOVAL_TESTS").is_ok_and(|v| v == "1")
}

fn require_a_permitted_removal() {
    assert!(removal_tests_asked(), "NOT RUN: set BEE_STORAGE_REMOVAL_TESTS=1");
    assert!(host_permits_agents() || std::io::stdin().is_terminal(), "NOT RUN: it needs a host file or a terminal that permits a removal");
}

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_TEMPLATE_DIR", "")
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
}

struct Fixture {
    base: PathBuf,
    repo: PathBuf,
}

impl Fixture {
    fn new(limit: u64) -> Fixture {
        Fixture::named(limit, "repo")
    }

    fn named(limit: u64, name: &str) -> Fixture {
        let base = std::fs::canonicalize(tempfile::tempdir().unwrap().keep()).unwrap();
        let repo = base.join(name);
        std::fs::create_dir_all(base.join("t")).unwrap();
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        std::fs::create_dir_all(base.join("config")).unwrap();
        std::fs::write(repo.join(".bee/onboarding.json"), "{}").unwrap();
        let fixture = Fixture { base, repo };
        fixture.configure(json!({"test_data_bytes": limit}));
        git(&fixture.repo, &["init", "-q"]);
        git(&fixture.repo, &["add", "-f", ".bee/onboarding.json", ".bee/config.json"]);
        git(&fixture.repo, &["commit", "-qm", "start"]);
        fixture
    }

    fn configure(&self, storage: Value) {
        std::fs::write(self.repo.join(".bee/config.json"), json!({"storage": storage}).to_string()).unwrap();
    }

    fn command(&self, dir: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bee"));
        command.current_dir(dir).args(args).env("BEEHIVE_CONFIG_DIR", self.base.join("config")).env_remove(CLOCK);
        for var in AGENT_VARS {
            command.env_remove(var);
        }
        command.env("CLAUDECODE", "1").env("TMPDIR", self.base.join("t")).stdin(Stdio::null());
        command
    }

    fn bee(&self, args: &[&str]) -> Output {
        self.command(&self.repo, args).output().unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut all = args.to_vec();
        all.push("--json");
        parsed(&self.bee(&all))
    }

    fn run_in(&self, dir: &Path, feature: &str, extra: &[&str], script: &str) -> Command {
        let mut args = vec!["storage", "run", "--feature", feature, "--json"];
        args.extend_from_slice(extra);
        args.extend(["--", "sh", "-c", script]);
        self.command(dir, &args)
    }

    fn run(&self, feature: &str, extra: &[&str], script: &str) -> (i32, Value) {
        let out = self.run_in(&self.repo, feature, extra, script).output().unwrap();
        (out.status.code().unwrap(), parsed(&out))
    }

    fn run_dir(&self, feature: &str, id: &Value) -> PathBuf {
        self.repo.join(".bee/test-runs").join(feature).join(id.as_str().unwrap())
    }

    fn status_row(&self, id: &Value) -> Value {
        let status = self.json(&["storage", "status"]);
        let rows = status["features"].as_array().unwrap().iter().flat_map(|f| f["runs"].as_array().unwrap());
        rows.clone().find(|r| r["run_id"] == *id).cloned().unwrap_or_else(|| panic!("no run {id} in {status}"))
    }

    fn audit(&self) -> Vec<Value> {
        self.json(&["storage", "audit"])["rows"].as_array().unwrap().clone()
    }
}

fn parsed(out: &Output) -> Value {
    let text = String::from_utf8_lossy(&out.stdout);
    let last = text.lines().last().unwrap_or_default();
    serde_json::from_str(last).unwrap_or_else(|e| panic!("{e}: {text} / {}", String::from_utf8_lossy(&out.stderr)))
}

fn wait_for(path: &Path) {
    let began = Instant::now();
    while !path.exists() {
        assert!(began.elapsed() < Duration::from_secs(20), "{} never came", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn only_run(fixture: &Fixture, feature: &str) -> Value {
    let status = fixture.json(&["storage", "status"]);
    let found = status["features"].as_array().unwrap().iter().find(|f| f["feature"] == feature).unwrap().clone();
    assert_eq!(found["runs"].as_array().unwrap().len(), 1, "{found}");
    found["runs"][0]["run_id"].clone()
}

fn finish(child: Child) -> (i32, Value) {
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), parsed(&out))
}

#[test]
fn defaults_apply_and_a_config_only_lowers() {
    let fixture = Fixture::new(500_000);
    fixture.configure(json!({}));
    let limits = fixture.json(&["storage", "status"])["limits"].clone();
    assert_eq!(
        limits,
        json!({"project_cache_bytes": 200_000_000u64, "machine_cache_bytes": 2_000_000_000u64, "test_data_bytes": 1_000_000_000u64, "log_bytes": 10_000_000u64, "log_copies": 2, "failed_run_hours": 24})
    );
    fixture.configure(json!({"test_data_bytes": 9_000_000_000u64, "log_bytes": 1000, "failed_run_hours": 1}));
    let status = fixture.json(&["storage", "status"]);
    assert_eq!(status["limits"]["test_data_bytes"], 1_000_000_000u64);
    assert_eq!(status["limits"]["log_bytes"], 1000);
    assert_eq!(status["limits"]["failed_run_hours"], 24);
    let ignored = status["ignored"].to_string();
    assert!(ignored.contains("storage.test_data_bytes") && ignored.contains("storage.failed_run_hours"), "{ignored}");
    assert_eq!(status["scope"], "account");
}

#[test]
fn a_guard_past_its_time_has_one_measurement_made_for_the_next_command() {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let fixture = Fixture::new(8_000);
    fixture.json(&["storage", "status"]);
    let stored = fixture.repo.join(".bee/test-runs/growth.json");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&stored).unwrap()).unwrap();
    let mut old = read();
    old["seen_at_millis"] = json!(old["seen_at_millis"].as_i64().unwrap() - 3_600_000);
    std::fs::write(&stored, old.to_string()).unwrap();
    std::fs::create_dir_all(fixture.repo.join(".bee/tmp")).unwrap();
    std::fs::write(fixture.repo.join(".bee/tmp/grown"), vec![1u8; 20_000]).unwrap();
    let held_back = fixture.repo.join(".git/worktrees/slow/gitdir");
    std::fs::create_dir_all(held_back.parent().unwrap()).unwrap();
    assert!(Command::new("mkfifo").arg(&held_back).status().unwrap().success());

    let guard = || {
        let mut child = fixture.command(&fixture.repo, &["hook", "write-guard"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let payload = json!({"cwd": fixture.repo, "hook_event_name": "PreToolUse", "tool_name": "Bash", "session_id": "guard", "tool_input": {"command": "touch .bee/tmp/more"}});
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    let first = guard();
    assert!(first.contains("passed its time limit") && !first.contains("storage_limit"), "{first}");

    let began = Instant::now();
    let mut release = loop {
        match std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&held_back) {
            Ok(file) => break file,
            Err(e) => assert!(began.elapsed() < Duration::from_secs(20), "no measurement went on after the guard: {e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut second = fixture.command(&fixture.repo, &["storage", "status", "--background-measure"]).spawn().unwrap();
    let began = Instant::now();
    while second.try_wait().unwrap().is_none() {
        assert!(began.elapsed() < Duration::from_secs(20), "a second measurement runs beside the first");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::fs::remove_file(&held_back).unwrap();
    release.write_all(b"nowhere").unwrap();
    drop(release);

    let began = Instant::now();
    while read()["charge"].as_u64() == old["charge"].as_u64() {
        assert!(began.elapsed() < Duration::from_secs(20), "the measurement stored nothing: {}", read());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(read()["baseline"], old["baseline"]);
    let later = guard();
    assert!(later.contains("storage_limit"), "{later}");
}

#[test]
fn a_bad_feature_or_keep_path_starts_nothing() {
    let fixture = Fixture::new(500_000);
    let marker = fixture.base.join("ran");
    let script = format!("touch {}", marker.display());
    for feature in ["..", "a/b", ".hidden", ""] {
        let (code, out) = fixture.run(feature, &[], &script);
        assert_eq!((code, out["kind"].as_str()), (1, Some("bad_feature")), "{feature}: {out}");
    }
    for keep in ["/etc/passwd", "../x", "a/../../x", ""] {
        let (code, out) = fixture.run("f", &["--keep", keep], &script);
        assert_eq!((code, out["kind"].as_str()), (1, Some("bad_keep")), "{keep}: {out}");
    }
    assert!(!marker.exists() && !fixture.repo.join(".bee/test-runs/f").exists());
}

#[test]
fn a_run_gets_its_own_folder_and_a_failure_keeps_data_for_24_hours() {
    let fixture = Fixture::new(5_000_000);
    let script = "echo \"$TMPDIR|$BEE_RUN_DIR|$GIT_TEMPLATE_DIR\" > \"$BEE_RUN_DIR/env\"; echo \"$TMP|$TEMP|$(readlink \"$TMPDIR\")\" > \"$BEE_RUN_DIR/temp\"; ls -A \"$GIT_TEMPLATE_DIR\" > \"$BEE_RUN_DIR/template\"; echo r > \"$BEE_RUN_DIR/report\"; exit 7";
    let (code, out) = fixture.run("f", &["--keep", "report"], script);
    assert_eq!((code, out["result"].as_str(), out["data"].as_str()), (7, Some("failed"), Some("retained")), "{out}");
    let dir = fixture.run_dir("f", &out["run_id"]);
    let data = dir.join("data");
    let env = std::fs::read_to_string(data.join("env")).unwrap();
    let record: Value = serde_json::from_slice(&std::fs::read(dir.join("owner.json")).unwrap()).unwrap();
    let link = record["temp_link"].as_str().unwrap();
    assert!(link.starts_with(fixture.base.join("t").to_str().unwrap()), "{record}");
    assert_eq!(env.trim(), format!("{link}|{}|{}", data.display(), dir.join("git-template").display()));
    assert_eq!(std::fs::read_to_string(data.join("temp")).unwrap().trim(), format!("{link}|{link}|{}", data.join("tmp").display()));
    assert_eq!(std::fs::read_to_string(data.join("template")).unwrap(), "");
    assert_eq!(std::fs::read_to_string(dir.join("kept/report")).unwrap(), "r\n");
    assert_eq!(std::fs::read_to_string(fixture.repo.join(".bee/test-runs/.gitignore")).unwrap(), "*\n");

    let row = fixture.status_row(&out["run_id"]);
    let hours = |key: &str| chrono::DateTime::parse_from_rfc3339(row[key].as_str().unwrap()).unwrap();
    assert_eq!((hours("free_at") - hours("ended_at")).num_hours(), 24, "{row}");
    let preview = fixture.command(&fixture.repo, &["storage", "clean", "--json"]).env(CLOCK, "2099-01-01T00:00:00Z").output().unwrap();
    assert_eq!(parsed(&preview)["runs"][0]["decision"], "kept", "a run made without the test clock ignores it");
    assert!(data.join("env").exists());

    assert!(fixture.bee(&["tmp", "sweep", "--all"]).status.success());
    assert!(data.join("env").exists() && dir.join("owner.json").exists());
}

#[test]
fn two_worktrees_count_together_and_only_the_run_that_passes_the_limit_stops() {
    let fixture = Fixture::new(600_000);
    let other = fixture.base.join("other");
    git(&fixture.repo, &["worktree", "add", "-q", "--detach", other.to_str().unwrap()]);
    let (ready, go) = (fixture.base.join("ready"), fixture.base.join("go"));
    let holds = format!("head -c 250000 /dev/urandom > \"$BEE_RUN_DIR/a\"; touch {}; while [ ! -e {} ]; do sleep 0.05; done; exit 1", ready.display(), go.display());
    let first = fixture.run_in(&fixture.repo, "f", &[], &holds).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    wait_for(&ready);
    std::thread::sleep(Duration::from_millis(600));

    let many = "i=0; while [ $i -lt 100 ]; do : > \"$BEE_RUN_DIR/$i\"; i=$((i+1)); done; sleep 30";
    let began = Instant::now();
    let second = fixture.run_in(&other, "f", &[], many).output().unwrap();
    let report = parsed(&second);
    assert_eq!((second.status.code(), report["result"].as_str()), (Some(90), Some("storage_limit")), "{report}");
    assert!(began.elapsed() < Duration::from_secs(20), "the group was not stopped");
    let text = report["error"].as_str().unwrap();
    assert!(text.contains("bee storage clean --run") && text.contains("600000"), "{text}");

    std::fs::write(&go, "").unwrap();
    let (code, first) = finish(first);
    assert_eq!((code, first["result"].as_str()), (1, Some("failed")), "{first}");
    assert!(fixture.audit().iter().any(|row| row["action"] == "stopped" && row["reason"] == "storage_limit"));

    let marker = fixture.base.join("ran");
    let (code, refused) = fixture.run("f", &[], &format!("touch {}", marker.display()));
    assert_eq!((code, refused["kind"].as_str()), (90, Some("storage_limit")), "{refused}");
    assert!(!marker.exists(), "a refused start runs no command");
    assert!(refused["error"].as_str().unwrap().contains(first["run_id"].as_str().unwrap()), "{refused}");
}

#[test]
fn a_fast_command_over_the_limit_is_never_a_pass() {
    let fixture = Fixture::new(200_000);
    let (code, out) = fixture.run("f", &[], "head -c 400000 /dev/urandom > \"$BEE_RUN_DIR/a\"");
    assert_eq!((code, out["result"].as_str(), out["data"].as_str()), (90, Some("storage_limit"), Some("retained")), "{out}");
}

#[cfg(target_os = "linux")]
#[test]
fn the_stop_at_the_limit_ends_a_writer_below_timeout_and_nothing_outside_the_run() {
    let fixture = Fixture::new(200_000);
    let mut outsider = Command::new("sleep").arg("60").spawn().unwrap();
    let script = "timeout 20 sh -c 'i=0; while [ $i -lt 300 ]; do head -c 10000 /dev/zero >> \"$BEE_RUN_DIR/w\"; i=$((i+1)); sleep 0.05; done' >/dev/null 2>&1; :";
    let (code, out) = fixture.run("f", &[], script);
    let written = fixture.run_dir("f", &out["run_id"]).join("data/w");
    let at_stop = std::fs::metadata(&written).unwrap().len();
    std::thread::sleep(Duration::from_millis(600));
    let later = std::fs::metadata(&written).unwrap().len();
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", outsider.id())).unwrap();
    let untouched = outsider.try_wait().unwrap().is_none() && !stat.rsplit_once(')').unwrap().1.trim_start().starts_with(['T', 'Z']);
    outsider.kill().unwrap();
    outsider.wait().unwrap();

    assert_eq!((code, out["result"].as_str()), (90, Some("storage_limit")), "{out}");
    assert_eq!(at_stop, later, "the writer went on after the stop");
    assert!(untouched, "a process outside the run got a signal");
}

#[test]
fn a_held_lock_and_a_crash_keep_the_data() {
    let fixture = Fixture::new(5_000_000);
    let ready = fixture.base.join("ready");
    let script = format!("echo x > \"$BEE_RUN_DIR/x\"; touch {}; sleep 4", ready.display());
    let mut running = fixture.run_in(&fixture.repo, "f", &[], &script).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    wait_for(&ready);
    let id = only_run(&fixture, "f");
    assert_eq!(fixture.status_row(&id)["state"], "live");
    let refused = fixture.bee(&["storage", "clean", "--run", id.as_str().unwrap(), "--apply", "--json"]);
    assert_eq!((refused.status.code(), parsed(&refused)["runs"][0]["kind"].as_str()), (Some(1), Some("live")));

    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(fixture.status_row(&id)["state"], "live", "the orphan command still holds the lock");
    let began = Instant::now();
    let mut row = fixture.status_row(&id);
    while row["state"] == "live" {
        assert!(began.elapsed() < Duration::from_secs(20), "{row}");
        std::thread::sleep(Duration::from_millis(50));
        row = fixture.status_row(&id);
    }
    assert_eq!((row["state"].as_str(), row["data"].as_bool()), (Some("crashed"), Some(true)), "{row}");
    assert_eq!(fixture.status_row(&id)["ended_at"], row["ended_at"], "the end time is written one time");

    let dir = fixture.run_dir("f", &id);
    let held = std::fs::File::options().write(true).open(dir.join("alive.lock")).unwrap();
    held.try_lock().unwrap();
    assert_eq!(fixture.status_row(&id)["state"], "live", "the lock decides, not the dead process id");
    drop(held);
    assert!(dir.join("data/x").exists());
}

#[test]
fn a_signal_stops_the_group_and_keeps_the_data() {
    let fixture = Fixture::new(5_000_000);
    let ready = fixture.base.join("ready");
    let script = format!("echo x > \"$BEE_RUN_DIR/x\"; touch {}; sleep 30", ready.display());
    let running = fixture.run_in(&fixture.repo, "f", &[], &script).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    wait_for(&ready);
    assert!(Command::new("kill").args(["-TERM", &running.id().to_string()]).status().unwrap().success());
    let (code, out) = finish(running);
    assert_eq!((code, out["result"].as_str(), out["data"].as_str()), (130, Some("stopped"), Some("retained")), "{out}");
}

#[test]
fn a_link_a_changed_record_a_lost_lock_and_a_foreign_entry_are_named() {
    let fixture = Fixture::new(5_000_000);
    let outside = fixture.base.join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("precious"), "p").unwrap();

    let through = format!("ln -s {} \"$BEE_RUN_DIR/out\"; exit 1", outside.display());
    let (_, kept) = fixture.run("k", &["--keep", "out/precious"], &through);
    assert!(kept["keep_problems"].to_string().contains("passes through a link"), "{kept}");

    let make = |feature: &str| {
        let (_, out) = fixture.run(feature, &[], "echo x > \"$BEE_RUN_DIR/x\"; exit 1");
        (out["run_id"].clone(), fixture.run_dir(feature, &out["run_id"]))
    };
    let (linked, linked_dir) = make("linked");
    std::fs::rename(linked_dir.join("data"), linked_dir.join("moved")).unwrap();
    std::os::unix::fs::symlink(&outside, linked_dir.join("data")).unwrap();
    let refused = fixture.bee(&["storage", "clean", "--run", linked.as_str().unwrap(), "--apply", "--json"]);
    assert_eq!((refused.status.code(), parsed(&refused)["runs"][0]["kind"].as_str()), (Some(1), Some("link_refused")));
    assert!(fixture.status_row(&linked)["foreign"].to_string().contains("moved"));
    assert!(fixture.audit().iter().any(|row| row["action"] == "refused" && row["reason"] == "link_refused"));

    let (changed, changed_dir) = make("changed");
    let record = std::fs::read_to_string(changed_dir.join("owner.json")).unwrap();
    std::fs::write(changed_dir.join("owner.json"), record.replace("\"test_clock\": false", "\"test_clock\": true")).unwrap();
    let (_, unlocked_dir) = make("unlocked");
    std::fs::rename(unlocked_dir.join("alive.lock"), unlocked_dir.join("gone.lock")).unwrap();
    let copy = fixture.repo.join(".bee/test-runs/copied/r1");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(changed_dir.join("alive.lock"), copy.join("alive.lock")).unwrap();
    std::fs::write(copy.join("owner.json"), &record).unwrap();

    let sweep = fixture.json(&["storage", "clean", "--apply"]);
    let kind_of = |dir: &Path| sweep["runs"].as_array().unwrap().iter().find(|r| r["path"] == *dir.to_string_lossy()).map(|r| r["kind"].clone());
    assert_eq!(kind_of(&changed_dir), Some(json!("not_owner")), "{sweep}");
    assert_eq!(kind_of(&copy), Some(json!("not_owner")), "{sweep}");
    assert_eq!(kind_of(&unlocked_dir), Some(json!("no_lock")), "{sweep}");
    assert!(changed_dir.join("data/x").exists() && unlocked_dir.join("data/x").exists(), "{changed}");
    assert_eq!(std::fs::read_to_string(outside.join("precious")).unwrap(), "p");
}

#[test]
#[ignore = "NOT RUN: removes data; the owner or CI runs it with BEE_STORAGE_REMOVAL_TESTS=1 and --ignored"]
fn an_agent_session_without_permission_removes_nothing_and_names_the_command() {
    assert!(removal_tests_asked(), "NOT RUN: set BEE_STORAGE_REMOVAL_TESTS=1");
    assert!(!host_permits_agents(), "NOT RUN: it needs a host that refuses agent reclaim");
    let fixture = Fixture::new(5_000_000);
    let passed = fixture.run_in(&fixture.repo, "f", &[], "echo x > \"$BEE_RUN_DIR/x\"").env(CLOCK, START).output().unwrap();
    let report = parsed(&passed);
    assert_eq!((passed.status.code(), report["data"].as_str()), (Some(0), Some("waits_for_owner")), "{report}");
    let id = report["run_id"].as_str().unwrap();
    let command = format!("bee storage clean --run {id} --apply");
    assert!(report["data_detail"]["command"].as_str().unwrap().contains(&command), "{report}");
    let dir = fixture.run_dir("f", &report["run_id"]);
    let record: Value = serde_json::from_slice(&std::fs::read(dir.join("owner.json")).unwrap()).unwrap();
    assert_eq!(std::fs::read_link(record["temp_link"].as_str().unwrap()).unwrap(), dir.join("data/tmp"), "a caller that may not remove keeps the link");

    let failed = fixture.run_in(&fixture.repo, "g", &[], "echo y > \"$BEE_RUN_DIR/y\"; exit 1").env(CLOCK, START).output().unwrap();
    let failed_dir = fixture.run_dir("g", &parsed(&failed)["run_id"]);
    let at = |now: &str, args: &[&str]| fixture.command(&fixture.repo, args).env(CLOCK, now).output().unwrap();
    let early = parsed(&at(SOON, &["storage", "clean", "--json"]));
    assert!(early["runs"].as_array().unwrap().iter().any(|r| r["reason"] == "the 24 hours did not end"), "{early}");

    let applied = at(NEXT_DAY, &["storage", "clean", "--apply", "--json"]);
    let out = parsed(&applied);
    assert_eq!((applied.status.code(), out["waits_for_owner"].as_u64()), (Some(1), Some(2)), "{out}");
    assert!(fixture.run_dir("f", &report["run_id"]).join("data/x").exists() && failed_dir.join("data/y").exists());

    let status = fixture.json(&["storage", "status"]);
    assert_eq!((status["may_remove"].as_bool(), status["features"][0]["test_clock"].as_bool()), (Some(false), Some(true)), "{status}");
    let row = fixture.status_row(&report["run_id"]);
    assert_eq!((row["waits_for_owner"].as_bool(), row["test_clock"].as_bool()), (Some(true), Some(true)), "{row}");
    let rows = fixture.audit();
    assert!(!rows.is_empty() && rows.iter().all(|r| r["reason"] == "waits_for_owner" && r["test_clock"] == true), "{rows:?}");
}

#[test]
fn a_long_checkout_gets_a_short_temp_path_and_git_does_not_leave_data() {
    let fixture = Fixture::named(5_000_000, &"long-checkout-".repeat(8));
    let (ready, go) = (fixture.base.join("ready"), fixture.base.join("go"));
    let script = format!(
        "git -C \"$BEE_RUN_DIR\" rev-parse --show-toplevel > \"$BEE_RUN_DIR/at_data\" 2>&1; echo $? >> \"$BEE_RUN_DIR/at_data\"; mkdir \"$TMPDIR/sub\"; git -C \"$TMPDIR/sub\" rev-parse --show-toplevel > /dev/null 2>&1; echo $? > \"$BEE_RUN_DIR/below\"; env -u GIT_CEILING_DIRECTORIES git -C \"$BEE_RUN_DIR\" rev-parse --show-toplevel > \"$BEE_RUN_DIR/without\"; echo \"$TMPDIR\" > {0}.part; mv {0}.part {0}; while [ ! -e {1} ]; do sleep 0.05; done; exit 1",
        ready.display(),
        go.display(),
    );
    let running = fixture.run_in(&fixture.repo, "f", &[], &script).env("TMPDIR", std::env::temp_dir()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    wait_for(&ready);
    let temp = PathBuf::from(std::fs::read_to_string(&ready).unwrap().trim());
    let bound = std::os::unix::net::UnixListener::bind(temp.join("s"));
    let long = std::os::unix::net::UnixListener::bind(std::fs::read_link(&temp).unwrap().join("s2"));
    std::fs::write(&go, "").unwrap();
    let (code, out) = finish(running);
    assert_eq!(code, 1, "{out}");
    assert!(bound.is_ok(), "{}: {bound:?}", temp.display());
    assert!(long.is_err(), "the long path is too long for a socket");
    let data = fixture.run_dir("f", &out["run_id"]).join("data");
    let at_data = std::fs::read_to_string(data.join("at_data")).unwrap();
    assert!(at_data.contains("not a git repository") && at_data.ends_with("128\n"), "{at_data}");
    assert_eq!(std::fs::read_to_string(data.join("below")).unwrap(), "128\n");
    assert_eq!(std::fs::read_to_string(data.join("without")).unwrap().trim(), fixture.repo.to_str().unwrap());
}

#[test]
fn a_temp_link_that_cannot_be_made_leaves_the_long_path_and_the_record_says_so() {
    let fixture = Fixture::new(5_000_000);
    let out = fixture.run_in(&fixture.repo, "f", &[], "echo \"$TMPDIR\" > \"$BEE_RUN_DIR/temp\"; exit 1").env("TMPDIR", fixture.base.join("absent")).output().unwrap();
    let dir = fixture.run_dir("f", &parsed(&out)["run_id"]);
    assert_eq!(std::fs::read_to_string(dir.join("data/temp")).unwrap().trim(), dir.join("data/tmp").to_str().unwrap());
    let record: Value = serde_json::from_slice(&std::fs::read(dir.join("owner.json")).unwrap()).unwrap();
    assert!(record["temp_link"].is_null() && record["temp_long"].as_str().unwrap().contains("cannot make"), "{record}");
    assert_eq!(fixture.status_row(&parsed(&out)["run_id"])["state"], "failed", "the record with the long path is still sealed");
}

#[cfg(target_os = "linux")]
#[test]
fn a_descendant_outside_the_group_keeps_data_and_is_named() {
    let fixture = Fixture::new(5_000_000);
    let pid_file = fixture.base.join("pid");
    let script = format!(
        "echo x > \"$BEE_RUN_DIR/x\"; setsid env -i /bin/sh -c 'echo $$ > {0}.part; mv {0}.part {0}; exec sleep 60' </dev/null >/dev/null 2>&1 & while [ ! -e {0} ]; do sleep 0.02; done",
        pid_file.display(),
    );
    let (code, out) = fixture.run("f", &[], &script);
    let pid = std::fs::read_to_string(&pid_file).unwrap().trim().to_string();
    let named = format!("process {pid}");
    let row = fixture.status_row(&out["run_id"]);
    let refused = parsed(&fixture.bee(&["storage", "clean", "--run", out["run_id"].as_str().unwrap(), "--apply", "--json"]));
    let alive = Command::new("kill").args(["-0", &pid]).status().unwrap().success();
    assert!(Command::new("kill").args(["-KILL", &pid]).status().unwrap().success());

    assert!(alive, "bee never stops the process");
    assert_eq!((code, out["data"].as_str(), out["data_detail"]["kind"].as_str()), (0, Some("kept"), Some("in_use")), "{out}");
    assert!(out["data_detail"]["reason"].as_str().unwrap().contains(&named), "{out}");
    assert_eq!(row["state"], "live", "the descendant holds the lock: {row}");
    assert!(row["processes"].to_string().contains(&pid), "{row}");
    assert!(refused["runs"][0]["reason"].as_str().unwrap().contains(&named), "{refused}");
    assert!(fixture.run_dir("f", &out["run_id"]).join("data/x").exists());
    assert!(fixture.audit().iter().any(|r| r["action"] == "refused" && r["reason"] == "in_use"));

    let began = Instant::now();
    let mut row = fixture.status_row(&out["run_id"]);
    while row["state"] == "live" {
        assert!(began.elapsed() < Duration::from_secs(20), "{row}");
        std::thread::sleep(Duration::from_millis(50));
        row = fixture.status_row(&out["run_id"]);
    }
    let hours = |key: &str| chrono::DateTime::parse_from_rfc3339(row[key].as_str().unwrap()).unwrap();
    assert_eq!((row["state"].as_str(), (hours("free_at") - hours("ended_at")).num_hours()), (Some("passed"), 24), "{row}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_visible_process_that_works_in_data_refuses_a_removal() {
    let fixture = Fixture::new(5_000_000);
    let (_, out) = fixture.run("f", &[], "echo x > \"$BEE_RUN_DIR/x\"; exit 1");
    let id = out["run_id"].as_str().unwrap();
    let data = fixture.run_dir("f", &out["run_id"]).join("data");
    let mut inside = Command::new("sleep").arg("60").current_dir(&data).spawn().unwrap();
    let mut by_name = Command::new("sleep").arg("60").env("BEE_RUN_DIR", &data).current_dir(&fixture.base).spawn().unwrap();
    let preview = parsed(&fixture.bee(&["storage", "clean", "--run", id, "--json"]));
    let applied = fixture.bee(&["storage", "clean", "--run", id, "--apply", "--json"]);
    let still = inside.try_wait().unwrap().is_none() && by_name.try_wait().unwrap().is_none();
    let pids = [inside.id(), by_name.id()];
    for child in [&mut inside, &mut by_name] {
        child.kill().unwrap();
        child.wait().unwrap();
    }

    assert!(still, "bee never stops a process");
    assert_eq!(applied.status.code(), Some(1));
    for sweep in [preview, parsed(&applied)] {
        let row = &sweep["runs"][0];
        assert_eq!((row["decision"].as_str(), row["kind"].as_str()), (Some("kept"), Some("in_use")), "{sweep}");
        for pid in pids {
            assert!(row["reason"].as_str().unwrap().contains(&format!("process {pid}")), "{sweep}");
        }
    }
    assert!(data.join("x").exists());
}

#[test]
fn status_physical_gives_the_btrfs_estimate_or_not_measured() {
    let fixture = Fixture::new(5_000_000);
    let (_, out) = fixture.run("f", &[], "head -c 100000 /dev/urandom > \"$BEE_RUN_DIR/a\"; exit 1");
    let dir = fixture.run_dir("f", &out["run_id"]);
    let has_btrfs = Command::new("btrfs").args(["filesystem", "du", "-s", "--raw"]).arg(&dir).output().is_ok_and(|o| o.status.success());
    let estimates = |status: &Value| [status["features"][0]["usage"]["physical_estimate"].clone(), status["features"][0]["runs"][0]["usage"]["physical_estimate"].clone()];
    let physical = estimates(&fixture.json(&["storage", "status", "--physical"]));
    for estimate in &physical {
        if has_btrfs {
            assert!(estimate.is_u64(), "{physical:?}");
        } else {
            assert_eq!(estimate, "not measured");
        }
    }
    assert_eq!(estimates(&fixture.json(&["storage", "status"])), [json!("not measured"), json!("not measured")]);
    let without = fixture.command(&fixture.repo, &["storage", "status", "--physical", "--json"]).env("PATH", fixture.base.join("t")).output().unwrap();
    assert_eq!(estimates(&parsed(&without)), [json!("not measured"), json!("not measured")]);
}

fn owner(fixture: &Fixture, args: &[&str]) -> Command {
    let mut command = fixture.command(&fixture.repo, args);
    command.env_remove("CLAUDECODE").stdin(Stdio::inherit());
    command
}

#[test]
#[ignore = "NOT RUN: removes data; the owner or CI runs it with BEE_STORAGE_REMOVAL_TESTS=1 and --ignored"]
fn removal_a_pass_frees_data_and_keeps_kept() {
    require_a_permitted_removal();
    let fixture = Fixture::new(5_000_000);
    let outside = fixture.base.join("precious");
    std::fs::write(&outside, "p").unwrap();
    let script = format!("mkdir -p \"$BEE_RUN_DIR/a/b\"; echo x > \"$BEE_RUN_DIR/a/b/x\"; echo r > \"$BEE_RUN_DIR/report\"; ln -s {} \"$BEE_RUN_DIR/a/link\"", outside.display());
    let args = ["storage", "run", "--feature", "f", "--keep", "report", "--json", "--", "sh", "-c", &script];
    let out = parsed(&owner(&fixture, &args).output().unwrap());
    assert_eq!((out["result"].as_str(), out["data"].as_str()), (Some("passed"), Some("freed")), "{out}");
    let dir = fixture.run_dir("f", &out["run_id"]);
    assert!(!dir.join("data").exists() && dir.join("kept/report").exists() && dir.join("owner.json").exists());
    let record: Value = serde_json::from_slice(&std::fs::read(dir.join("owner.json")).unwrap()).unwrap();
    assert!(std::fs::symlink_metadata(record["temp_link"].as_str().unwrap()).is_err(), "the short link is gone: {record}");
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "p");
    let again = parsed(&owner(&fixture, &["storage", "clean", "--apply", "--json"]).output().unwrap());
    assert_eq!(again["runs"], json!([]));
    let removed: Vec<Value> = fixture.audit().into_iter().filter(|r| r["action"] == "removed").collect();
    assert_eq!(removed.len(), 1, "{removed:?}");
    assert!(removed[0]["fs_free_note"].as_str().unwrap().contains("other programs"), "{removed:?}");
    for key in ["path", "files", "bytes", "reason", "time", "actor", "fs_free_before", "fs_free_after"] {
        assert!(!removed[0][key].is_null(), "{key}: {removed:?}");
    }
}

#[test]
#[ignore = "NOT RUN: removes data; the owner or CI runs it with BEE_STORAGE_REMOVAL_TESTS=1 and --ignored"]
fn removal_a_failed_run_is_freed_after_24_hours_or_by_its_name() {
    require_a_permitted_removal();
    let fixture = Fixture::new(5_000_000);
    let fail = |feature: &str| {
        let out = fixture.run_in(&fixture.repo, feature, &[], "echo x > \"$BEE_RUN_DIR/x\"; exit 1").env(CLOCK, START).output().unwrap();
        let id = parsed(&out)["run_id"].clone();
        (id.clone(), fixture.run_dir(feature, &id).join("data"))
    };
    let (_, old) = fail("old");
    let (named, chosen) = fail("named");
    let clean = |now: &str, args: &[&str]| owner(&fixture, args).env(CLOCK, now).output().unwrap();
    assert!(clean(SOON, &["storage", "clean", "--apply"]).status.success());
    assert!(old.exists() && chosen.exists());
    assert!(clean(SOON, &["storage", "clean", "--run", named.as_str().unwrap(), "--apply"]).status.success());
    assert!(old.exists() && !chosen.exists());
    assert!(clean(NEXT_DAY, &["storage", "clean", "--apply"]).status.success());
    assert!(!old.exists());
}
