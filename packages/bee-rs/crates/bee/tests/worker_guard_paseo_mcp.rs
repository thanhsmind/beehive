use std::io::Write;
use std::process::{Command, Output, Stdio};

const MODE_A_DENIAL: &str = "bee worker-guard denied this shell command: `mcp__paseo__create_agent` is not allowed for a Paseo worker. FIX: stop and report blocked; the leader does this step.";

fn run_worker_guard(tool_name: &str, mode_a: bool) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let payload = serde_json::json!({
        "hook_event_name": "PreToolUse",
        "tool_name": tool_name,
        "tool_input": {},
        "cwd": dir.path().to_string_lossy(),
    })
    .to_string();
    let mut command = Command::new(assert_cmd::cargo::cargo_bin("bee"));
    command
        .args(["hook", "worker-guard"])
        .current_dir(dir.path())
        .env("HOME", dir.path())
        .env("BEE_HOOK_NO_DELEGATE", "1")
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("PASEO_AGENT_ID")
        .env_remove("BEE_SUPERVISOR_ALLOWED")
        .env_remove("BEE_HERDING_READ_ONLY")
        .env_remove("BEE_HERDING_JOB_ID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if mode_a {
        command.env("BEE_HERDING_WORKER", "1").env("PASEO_AGENT_ID", "agent-under-test");
    }
    let mut child = command.spawn().expect("bee hook worker-guard launches");
    child.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
    child.wait_with_output().expect("bee hook worker-guard exits")
}

#[test]
fn mode_a_denies_a_paseo_mcp_tool() {
    let out = run_worker_guard("mcp__paseo__create_agent", true);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), MODE_A_DENIAL);
}

#[test]
fn outside_mode_a_a_paseo_mcp_tool_passes() {
    let out = run_worker_guard("mcp__paseo__create_agent", false);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
}

#[test]
fn mode_a_lets_another_mcp_server_through() {
    let out = run_worker_guard("mcp__other__x", true);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty());
}
