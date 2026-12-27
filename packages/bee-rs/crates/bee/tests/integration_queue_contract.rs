#![cfg(target_os = "linux")]

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HOST_ENV: [&str; 2] = ["PASEO_AGENT_ID", "PASEO_CLI"];
const LONG_AGO: &str = "2000-01-01T00:00:00.000Z";

struct Project {
    tmp: tempfile::TempDir,
    root: PathBuf,
}

impl Project {
    fn new() -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        let project = Project { tmp, root };
        project.write(".bee/onboarding.json", r#"{"version":1,"completed":true}"#);
        project.write(".bee/config.json", r#"{"uat_stop":"off"}"#);
        project.write(".gitignore", ".bee/*\n!.bee/config.json\n!.bee/onboarding.json\n");
        git(&project.root, &["init", "-q", "-b", "main"]);
        git(&project.root, &["config", "user.email", "t@example.com"]);
        git(&project.root, &["config", "user.name", "t"]);
        git(&project.root, &["config", "core.hooksPath", ".git/hooks"]);
        git(&project.root, &["add", "-A"]);
        git(&project.root, &["commit", "-q", "-m", "start"]);
        project.hook();
        project
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn hook(&self) {
        let path = self.root.join(".git/hooks/post-commit");
        let log = self.beside("landed");
        let hold = self.beside("hold");
        self.write(
            ".git/hooks/post-commit",
            &format!(
                "#!/bin/sh\ngit rev-parse -q --verify HEAD^2 >/dev/null || exit 0\ngit log -1 --format=%s >>'{}'\nwhile [ -e '{}' ]; do sleep 0.02; done\n",
                log.display(),
                hold.display()
            ),
        );
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn hold(&self) {
        std::fs::write(self.beside("hold"), "").unwrap();
    }

    fn release(&self) {
        std::fs::remove_file(self.beside("hold")).unwrap();
    }

    fn landed(&self) -> Vec<String> {
        std::fs::read_to_string(self.beside("landed")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        HOST_ENV.iter().for_each(|name| {
            command.env_remove(name);
        });
        command.current_dir(&self.root).env("HOME", self.tmp.path()).env("BEEHIVE_CONFIG_DIR", self.beside("config"));
        command
    }

    fn branch(&self, feature: &str) -> String {
        let out = self.command(env!("CARGO_BIN_EXE_bee")).args(["worktree", "new", "--feature", feature, "--json"]).output().unwrap();
        let made: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        let at = PathBuf::from(made["worktreeRoot"].as_str().or_else(|| made["path"].as_str()).unwrap_or_else(|| panic!("{made}")));
        std::fs::write(at.join(format!("{feature}.txt")), feature).unwrap();
        git(&at, &["add", "-A"]);
        git(&at, &["commit", "-q", "-m", feature]);
        made["id"].as_str().unwrap().to_string()
    }

    fn merge_words(&self, mut command: Command, id: &str, wait_ms: u32) -> Child {
        command
            .args(["worktree", "merge", "--id", id, "--json", "--queue-wait-ms", &wait_ms.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap()
    }

    fn spawn(&self, id: &str, wait_ms: u32) -> Child {
        self.merge_words(self.command(env!("CARGO_BIN_EXE_bee")), id, wait_ms)
    }

    fn merge(&self, id: &str, wait_ms: u32) -> Value {
        answer(self.spawn(id, wait_ms))
    }

    fn queue(&self) -> PathBuf {
        self.root.join(".bee/runtime/integration/queue")
    }

    fn records(&self) -> Vec<Value> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(self.queue())
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        paths.iter().filter_map(|path| serde_json::from_slice(&std::fs::read(path).ok()?).ok()).collect()
    }

    fn statuses(&self) -> Vec<String> {
        self.records().iter().map(|record| record["status"].as_str().unwrap().to_string()).collect()
    }

    fn plant(&self, seq: u32, status: &str, since: &str, owned: bool) -> PathBuf {
        let mut record = json!({"seq": seq, "worktree_id": format!("gone-{seq}"), "feature": null, "requested_by_session": "gone", "requested_at": since, "status": status});
        if status == "processing" {
            record["processing_started_at"] = json!(since);
        }
        if owned {
            record["owner_lock"] = json!(true);
        }
        let lock = self.queue().join(format!("{seq:06}.lock"));
        std::fs::create_dir_all(self.queue()).unwrap();
        std::fs::write(self.queue().join(format!("{seq:06}.json")), record.to_string()).unwrap();
        if owned {
            std::fs::write(&lock, "").unwrap();
        }
        lock
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn answer(child: Child) -> Value {
    let out = child.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "never came: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn signal(child: &Child, signal: i32, group: bool) {
    let id = child.id() as i32;
    assert_eq!(unsafe { libc::kill(if group { -id } else { id }, signal) }, 0);
}

fn stop_outside_the_short_lock(project: &Project, child: &Child) {
    let locks = project.root.join(".bee/locks");
    until("a stop while the merge only waits", || {
        signal(child, libc::SIGSTOP, false);
        std::thread::sleep(Duration::from_millis(20));
        let waits = !std::fs::read_dir(&locks).unwrap().any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with("integration-queue-"));
        if !waits {
            signal(child, libc::SIGCONT, false);
        }
        waits
    });
}

fn kill(mut child: Child) {
    signal(&child, libc::SIGKILL, true);
    child.wait().unwrap();
}

fn expire_leases(dir: &Path) {
    for path in std::fs::read_dir(dir).into_iter().flatten().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            expire_leases(&path);
        } else if let Ok(mut lease) = serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap())
            && lease.get("expires_at").is_some()
        {
            lease["expires_at"] = json!(LONG_AGO);
            std::fs::write(&path, lease.to_string()).unwrap();
        }
    }
}

fn pass_the_lease_time(root: &Path) {
    expire_leases(&root.join(".bee/runtime/leases"));
    let then = std::time::SystemTime::now() - Duration::from_secs(121);
    for path in std::fs::read_dir(root.join(".bee/locks")).unwrap().map(|entry| entry.unwrap().path()) {
        if path.extension().is_some_and(|ext| ext == "lock") {
            std::fs::File::options().write(true).open(path).unwrap().set_modified(then).unwrap();
        }
    }
}

fn line_up(project: &Project, count: usize) -> (Vec<String>, Vec<Child>) {
    let ids: Vec<String> = (1..=count).map(|n| project.branch(&format!("part-{n}"))).collect();
    project.hold();
    let mut running = Vec::new();
    for (at, id) in ids.iter().enumerate() {
        running.push(project.spawn(id, 60_000));
        until("the record of the merge", || project.records().len() == at + 1);
        if at == 0 {
            until("the first merge in its commit", || project.landed().len() == 1);
        }
    }
    (ids, running)
}

fn each_living_one_ran_once_in_order(project: &Project, count: usize, killed: usize) {
    let (ids, mut running) = line_up(project, count);
    assert_eq!(project.records().len(), count);
    kill(running.remove(killed));
    if killed == 0 {
        pass_the_lease_time(&project.root);
    }
    project.release();
    for child in running {
        let value = answer(child);
        assert_eq!(value["ok"], true, "{value}");
    }
    let landed = project.landed();
    let wanted: Vec<usize> = (1..=count).filter(|n| killed == 0 || *n != killed + 1).collect();
    assert_eq!(landed.len(), wanted.len(), "{landed:?}");
    for (line, n) in landed.iter().zip(&wanted) {
        assert!(line.contains(&format!("part-{n}")), "{landed:?}");
    }
    let statuses = project.statuses();
    assert_eq!(statuses.len(), ids.len());
    for (at, status) in statuses.iter().enumerate() {
        assert_eq!(status, if at == killed { "abandoned" } else { "done" }, "{statuses:?}");
    }
}

#[test]
fn a_dead_processor_keeps_its_place_while_its_git_runs_and_then_loses_the_lease_at_once() {
    let project = Project::new();
    let (_, mut running) = line_up(&project, 2);
    let mut dead = running.remove(0);
    signal(&dead, libc::SIGKILL, false);
    dead.wait().unwrap();
    let then = std::time::SystemTime::now() - Duration::from_secs(121);
    for path in std::fs::read_dir(project.root.join(".bee/locks")).unwrap().map(|entry| entry.unwrap().path()) {
        if path.extension().is_some_and(|ext| ext == "lock") {
            std::fs::File::options().write(true).open(path).unwrap().set_modified(then).unwrap();
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(project.statuses(), ["processing", "queued"]);
    project.release();
    let value = answer(running.remove(0));
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(project.statuses(), ["abandoned", "done"]);
    assert_eq!(project.landed().len(), 2);
}

#[test]
fn two_merges_with_the_waiting_one_killed_leave_no_open_record() {
    each_living_one_ran_once_in_order(&Project::new(), 2, 1);
}

#[test]
fn two_merges_with_the_running_one_killed_let_the_other_land() {
    each_living_one_ran_once_in_order(&Project::new(), 2, 0);
}

#[test]
fn five_merges_with_one_waiting_merge_killed_run_each_living_one_once_in_order() {
    each_living_one_ran_once_in_order(&Project::new(), 5, 2);
}

#[test]
fn five_merges_with_the_running_one_killed_run_each_living_one_once_in_order() {
    each_living_one_ran_once_in_order(&Project::new(), 5, 0);
}

#[test]
fn the_next_merge_takes_each_dead_record_by_itself() {
    let project = Project::new();
    let id = project.branch("part-1");
    project.plant(1, "queued", LONG_AGO, true);
    project.plant(2, "processing", LONG_AGO, true);
    project.plant(3, "queued", LONG_AGO, false);
    project.plant(4, "processing", LONG_AGO, false);
    assert_eq!(project.records().len(), 4);
    let value = project.merge(&id, 20_000);
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(project.statuses(), ["abandoned", "abandoned", "abandoned", "abandoned", "done"]);
}

#[test]
fn a_young_record_of_an_older_bee_stays_and_the_timeout_names_it() {
    let project = Project::new();
    let id = project.branch("part-1");
    let now = chrono::Utc::now();
    let young = (now - chrono::Duration::minutes(59)).to_rfc3339();
    project.plant(1, "queued", &young, false);
    let value = project.merge(&id, 600);
    assert_eq!(value["code"], "INTEGRATION_QUEUE_TIMEOUT", "{value}");
    assert!(value["message"].as_str().unwrap().contains("Request 1 of worktree gone-1"), "{value}");
    assert_eq!(value["queue"]["status"], "timed_out", "{value}");
    assert_eq!(project.statuses(), ["queued", "timed_out"]);
    project.plant(1, "queued", &(now - chrono::Duration::minutes(61)).to_rfc3339(), false);
    let value = project.merge(&id, 20_000);
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(project.statuses(), ["abandoned", "timed_out", "done"]);
}

#[test]
fn a_living_owner_keeps_its_place_however_old_its_record_is() {
    let project = Project::new();
    let id = project.branch("part-1");
    let lock = project.plant(1, "queued", LONG_AGO, true);
    let owner = std::fs::File::options().write(true).open(lock).unwrap();
    owner.lock().unwrap();
    let value = project.merge(&id, 600);
    assert_eq!(value["code"], "INTEGRATION_QUEUE_TIMEOUT", "{value}");
    assert_eq!(project.statuses(), ["queued", "timed_out"]);
    assert!(project.landed().is_empty());
    let waiting = project.spawn(&id, 20_000);
    until("the record of the merge", || project.records().len() == 3);
    drop(owner);
    let value = answer(waiting);
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(project.statuses(), ["abandoned", "timed_out", "done"]);
}

#[test]
fn a_stopped_merge_keeps_its_place() {
    let project = Project::new();
    let (first, second) = (project.branch("part-1"), project.branch("part-2"));
    let third = project.branch("part-3");
    project.hold();
    let running = project.spawn(&first, 60_000);
    until("the first merge in its commit", || project.landed().len() == 1);
    let stopped = project.spawn(&second, 60_000);
    until("the record of the second merge", || project.records().len() == 2);
    stop_outside_the_short_lock(&project, &stopped);
    project.release();
    let value = answer(running);
    assert_eq!(value["ok"], true, "{value}");
    let value = project.merge(&third, 1_200);
    assert_eq!(value["code"], "INTEGRATION_QUEUE_TIMEOUT", "{value}");
    assert_eq!(project.statuses(), ["done", "queued", "timed_out"]);
    assert_eq!(project.landed().len(), 1);
    signal(&stopped, libc::SIGCONT, false);
    assert_eq!(answer(stopped)["ok"], true);
    assert_eq!(project.statuses(), ["done", "done", "timed_out"]);
}

#[test]
fn a_living_owner_in_another_process_namespace_is_not_taken() {
    let apart = ["--user", "--map-root-user", "--pid", "--fork", "--kill-child"];
    if !Command::new("unshare").args(apart).arg("true").status().is_ok_and(|status| status.success()) {
        eprintln!("not run: unshare cannot make a process namespace here");
        return;
    }
    let project = Project::new();
    let (first, second) = (project.branch("part-1"), project.branch("part-2"));
    let third = project.branch("part-3");
    project.hold();
    let running = project.spawn(&first, 60_000);
    until("the first merge in its commit", || project.landed().len() == 1);
    let outside = project.spawn(&second, 60_000);
    until("the record of the second merge", || project.records().len() == 2);
    let mut command = project.command("unshare");
    command.args(apart).arg(env!("CARGO_BIN_EXE_bee"));
    let value = answer(project.merge_words(command, &third, 1_200));
    assert_eq!(value["code"], "INTEGRATION_QUEUE_TIMEOUT", "{value}");
    assert_eq!(project.statuses(), ["processing", "queued", "timed_out"]);
    project.release();
    assert_eq!(answer(running)["ok"], true);
    assert_eq!(answer(outside)["ok"], true);
    assert_eq!(project.statuses(), ["done", "done", "timed_out"]);
}

fn main_head(project: &Project) -> String {
    let out = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&project.root).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn refused(value: &Value, code: &str) -> String {
    let message = value["error"].as_str().unwrap_or_else(|| panic!("{value}"));
    assert!(message.starts_with(&format!("[{code}]")), "{message}");
    message.to_string()
}

#[test]
fn a_merge_whose_output_file_cannot_be_made_names_the_cause_and_leaves_main() {
    let project = Project::new();
    let id = project.branch("part-1");
    std::fs::create_dir(project.root.join(".git/bee-merge.out")).unwrap();
    let head = main_head(&project);
    let message = refused(&project.merge(&id, 20_000), "WORKTREE_MERGE_OUTPUT_UNWRITABLE");
    assert!(message.contains("bee-merge.out"), "{message}");
    assert_eq!(main_head(&project), head);
    assert!(!project.root.join(".git/MERGE_HEAD").exists());
}

#[test]
fn a_merge_of_a_person_with_a_clean_tree_is_not_aborted() {
    let project = Project::new();
    let id = project.branch("part-1");
    project.branch("part-2");
    git(&project.root, &["merge", "-s", "ours", "--no-ff", "--no-commit", "wt/part-2"]);
    let message = refused(&project.merge(&id, 20_000), "WORKTREE_MERGE_MAIN_DIRTY");
    assert!(message.contains("`git merge --abort`"), "{message}");
    assert!(project.root.join(".git/MERGE_HEAD").exists());
}

#[test]
fn the_door_refuses_a_config_layer_that_is_there_and_unclear() {
    let unclear: [(&str, &[u8]); 3] = [("not JSON", b"{\"uat_stop\": \"off\",}"), ("no object", b"[]"), ("not text", b"{\"note\": \"caf\xe9\"}")];
    for layer in ["repo/.bee/config.local.json", "config/config.json"] {
        for (what, bytes) in unclear {
            let project = Project::new();
            let id = project.branch("part-1");
            let file = project.beside(layer);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, bytes).unwrap();
            let head = main_head(&project);
            let message = refused(&project.merge(&id, 20_000), "WORKTREE_MERGE_CONFIG_UNREADABLE");
            assert!(message.contains(layer.rsplit('/').next().unwrap()), "{layer} {what}: {message}");
            assert_eq!(main_head(&project), head, "{layer} {what}");
        }
    }
}

#[test]
fn a_user_gate_in_a_workflow_record_with_a_byte_order_mark_is_read() {
    let project = Project::new();
    let id = project.branch("part-1");
    project.write(".bee/config.json", r#"{"uat_stop":"merge"}"#);
    git(&project.root, &["commit", "-q", "-am", "the stop"]);
    refused(&project.merge(&id, 20_000), "WORKTREE_MERGE_UAT_PENDING");
    let gates = json!({"uat": {"approved": true}});
    project.write(".bee/runtime/workflows/part-1/state.json", &format!("\u{feff}{}", json!({"id": "part-1", "feature": "part-1", "status": "open", "gates": gates})));
    let value = project.merge(&id, 20_000);
    assert_eq!(value["ok"], true, "{value}");
}
