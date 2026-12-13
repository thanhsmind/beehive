#![cfg(unix)]

use assert_cmd::Command;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

struct Fixture {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    fake_dir: PathBuf,
    scratch: PathBuf,
}

fn git(cwd: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.email=t@example.invalid", "-c", "user.name=t"])
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git on PATH");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    let repo = base.join("repo");
    let fake_dir = base.join("fake-bin");
    let scratch = base.join("scratch");
    std::fs::create_dir_all(repo.join(".bee").join("logs")).unwrap();
    std::fs::create_dir_all(fake_dir.join("runs")).unwrap();
    std::fs::create_dir_all(&scratch).unwrap();

    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&repo, &["checkout", "-q", "-b", "wt/feat-x"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "feature work"]);
    git(&repo, &["checkout", "-q", "main"]);

    std::fs::write(
        repo.join(".bee/onboarding.json"),
        r#"{"version":1,"completed":true}"#,
    )
    .unwrap();
    std::fs::write(repo.join(".bee/config.json"), r#"{"commands":{"test":"none"}}"#).unwrap();
    std::fs::write(
        repo.join(".bee/state.json"),
        r#"{"phase":"executing","gates":{},"feature":"feat-x"}"#,
    )
    .unwrap();

    let script = r#"#!/usr/bin/env bash
D="$(cd "$(dirname "$0")" && pwd)"
printf '%s\n' "$*" >> "$D/argv.log"
case "$1" in
  list) printf '{"projects":[{"id":"demo","root_path":"%s"}]}\n' "ROOT" ;;
  *) exit 2 ;;
esac
"#
    .replace("ROOT", &repo.display().to_string());
    let bin = fake_dir.join("waggledance");
    std::fs::write(&bin, script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();

    Fixture {
        _tmp: tmp,
        repo,
        fake_dir,
        scratch,
    }
}

impl Fixture {
    fn cmd(&self) -> Command {
        let mut cmd = Command::cargo_bin("bee").unwrap();
        let raw = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![self.fake_dir.clone()];
        dirs.extend(std::env::split_paths(&raw).filter(|d| !d.join("waggledance").exists()));
        cmd.current_dir(&self.repo)
            .env("PATH", std::env::join_paths(dirs).unwrap())
            .env("BEEHIVE_PERF_DIR", self.scratch.join("perf"))
            .env("CLAUDE_CONFIG_DIR", self.scratch.join("claude"))
            .env("HOME", self.scratch.join("home"))
            .env("BEE_HOOK_NO_DELEGATE", "1")
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_HERDING_JOB_ID")
            .env_remove("BEE_SESSION_ID")
            .env_remove("ANTIGRAVITY_CONVERSATION_ID")
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("PI_SESSION_ID")
            .env_remove("PASEO_AGENT_ID");
        cmd
    }

    fn bee(&self, args: &[&str]) -> (Option<i32>, String) {
        let out = self.cmd().args(args).output().unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    }

    fn argv_log(&self) -> Vec<String> {
        std::fs::read_to_string(self.fake_dir.join("argv.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn ledger_files(&self) -> Vec<PathBuf> {
        let dir = self.repo.join(".bee").join("handoffs");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        out.sort();
        out
    }

    fn write_open_row(&self, request_id: &str, branch: &str) {
        let dir = self.repo.join(".bee").join("handoffs");
        std::fs::create_dir_all(&dir).unwrap();
        let row = json!({
            "request_id": request_id,
            "run_id": "run-old",
            "project_id": "demo",
            "session_id": "sess-a",
            "feature": "feat-x",
            "sent_at": "2026-11-24T10:00:00.000Z",
            "task_file": "",
            "task_text": "finish feat-x",
            "expects": [{"kind": "branch-merged", "branch": branch}],
            "follow_ups": [],
            "status": "open"
        });
        std::fs::write(dir.join(format!("{request_id}.json")), row.to_string()).unwrap();
    }
}

#[test]
fn handoff_send_refuses_with_the_remedy_and_writes_nothing() {
    let fx = fixture();
    let (code, out) = fx.bee(&[
        "state", "handoff", "send", "--task", "finish feat-x", "--session-id", "sess-a",
    ]);
    assert_ne!(code, Some(0), "{out}");
    assert!(
        out.contains("state handoff send: refused — bee hands off to the same session: write the record with bee state handoff write (see .bee/playbooks/handoff.md) and continue here"),
        "{out}"
    );
    assert!(fx.ledger_files().is_empty());
    assert!(fx.argv_log().is_empty(), "{:?}", fx.argv_log());
}

#[test]
fn handoff_check_reports_an_open_row_and_dispatches_nothing() {
    let fx = fixture();
    fx.write_open_row("bee-handoff-sess-a-feat-x-1", "wt/feat-x");
    let (code, out) = fx.bee(&["state", "handoff", "check"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("[handoff_check] bee-handoff-sess-a-feat-x-1 run run-old: unmet: wt/feat-x"),
        "{out}"
    );
    assert!(fx.argv_log().is_empty(), "{:?}", fx.argv_log());
}

#[test]
fn handoff_check_reads_a_merged_branch_without_touching_waggledance() {
    let fx = fixture();
    fx.write_open_row("bee-handoff-sess-a-feat-x-2", "wt/feat-x");
    git(&fx.repo, &["merge", "-q", "--no-edit", "wt/feat-x"]);
    let (code, out) = fx.bee(&["state", "handoff", "check", "--no-dispatch"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("run run-old: pending"), "{out}");
    assert!(fx.argv_log().is_empty(), "{:?}", fx.argv_log());
}

const HOOK_SID: &str = "sess-stop";

fn write_transcript(fx: &Fixture, reply: &str) {
    let transcript = fx.scratch.join(format!("{HOOK_SID}.jsonl"));
    let lines = [
        json!({"type": "user", "sessionId": HOOK_SID, "message": {"role": "user", "content": "keep going"}}),
        json!({"type": "assistant", "sessionId": HOOK_SID, "message": {"role": "assistant", "content": [{"type": "text", "text": reply}]}}),
    ];
    let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(&transcript, body).unwrap();
    let sessions = fx.repo.join(".bee").join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(
        sessions.join(format!("{HOOK_SID}.json")),
        json!({
            "id": HOOK_SID,
            "started_at": "2020-01-01T00:00:00.000Z",
            "last_heartbeat": "2020-01-01T00:00:00.000Z",
            "transcript_path": transcript.to_string_lossy(),
        })
        .to_string(),
    )
    .unwrap();
}

fn stop_hook(fx: &Fixture, stop_hook_active: bool) -> Value {
    let payload = json!({
        "hook_event_name": "Stop",
        "session_id": HOOK_SID,
        "cwd": fx.repo.to_string_lossy(),
        "stop_hook_active": stop_hook_active,
    });
    let out = fx
        .cmd()
        .args(["hook", "session-close"])
        .write_stdin(payload.to_string())
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("stdout not JSON ({e}): {text}"))
    }
}

const OWNER_ASK: &str = "The feature is merged. Please open a new session to continue the next one.";

#[test]
fn stop_net_never_blocks_an_open_a_new_session_reply_and_names_the_handoff_record() {
    let fx = fixture();
    write_transcript(&fx, OWNER_ASK);
    let out = stop_hook(&fx, false);
    assert_ne!(out["decision"], "block", "{out}");
    let message = out["systemMessage"].as_str().unwrap_or_default();
    assert!(message.contains("open a new session"), "{out}");
    assert!(
        message.contains("write the handoff with bee state handoff write and continue in this session"),
        "{out}"
    );
    assert!(!message.contains("handoff send"), "{out}");
    assert!(fx.argv_log().is_empty(), "{:?}", fx.argv_log());
}

#[test]
fn stop_net_passes_a_second_stop_in_the_same_turn() {
    let fx = fixture();
    write_transcript(&fx, OWNER_ASK);
    let out = stop_hook(&fx, true);
    assert_ne!(out["decision"], "block", "{out}");
}
