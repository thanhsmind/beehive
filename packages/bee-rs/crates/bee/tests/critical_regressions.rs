use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bee_bin() -> PathBuf {
    assert_cmd::cargo::cargo_bin("bee")
}

fn root_in_phase(phase: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(dir.path()).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
    std::fs::create_dir_all(root.join(".bee").join("cells")).unwrap();
    std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
    let state = serde_json::json!({
        "phase": phase,
        "mode": "standard",
        "feature": "demo",
        "approved_gates": { "context": true, "shape": true, "execution": true, "review": true }
    });
    std::fs::write(root.join(".bee").join("state.json"), serde_json::to_string_pretty(&state).unwrap() + "\n").unwrap();
    (dir, root)
}

fn write_guard(root: &Path, payload: &serde_json::Value) -> Output {
    let mut child = Command::new(bee_bin())
        .args(["hook", "write-guard"])
        .current_dir(root)
        .env("HOME", root.join(".bee").join("scratch-home"))
        .env("BEE_HOOK_NO_DELEGATE", "1")
        .env_remove("BEE_HERDING_WORKER")
        .env_remove("BEE_HERDING_JOB_ID")
        .env_remove("BEE_SESSION_ID")
        .env_remove("ANTIGRAVITY_CONVERSATION_ID")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("PI_SESSION_ID")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn edit_source(root: &Path) -> serde_json::Value {
    serde_json::json!({
        "tool_name": "Edit",
        "tool_input": { "file_path": "src/new.rs", "old_string": "a", "new_string": "b" },
        "cwd": root.to_string_lossy(),
    })
}

#[test]
fn the_write_guard_treats_both_terminal_phases_as_closed_for_source_edits() {
    for phase in ["idle", "compounding-complete"] {
        let (_dir, root) = root_in_phase(phase);
        let out = write_guard(&root, &edit_source(&root));
        assert_eq!(
            out.status.code(),
            Some(2),
            "phase {phase} must deny a source edit; stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!out.stderr.is_empty(), "phase {phase}: a deny must carry its reason");
    }
}

#[test]
fn the_terminal_phase_deny_is_not_a_blanket_deny_of_every_phase() {
    let (_dir, root) = root_in_phase("swarming");
    let out = write_guard(&root, &edit_source(&root));
    assert_eq!(out.status.code(), Some(0), "stderr={}", String::from_utf8_lossy(&out.stderr));
}
