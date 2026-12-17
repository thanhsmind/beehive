use crate::hooks::session_role::{SessionRole, HUB_BEE};

pub(crate) fn supervisor_write_refusal(
    role: Option<SessionRole>,
    hub: &str,
    tool_name: &str,
    rel_paths: &[String],
) -> Option<String> {
    if role != Some(SessionRole::Supervisor) {
        return None;
    }
    if !matches!(
        tool_name,
        "Edit" | "Write" | "MultiEdit" | "apply_patch" | "ApplyPatch"
    ) {
        return None;
    }
    let all_scratch =
        !rel_paths.is_empty() && rel_paths.iter().all(|p| p.starts_with(".bee/tmp/"));
    if all_scratch {
        return None;
    }
    let route = if hub == HUB_BEE {
        "bee lead dispatch --request-id <id> --task-file <file under .bee/tmp/>"
    } else {
        "waggledance dispatch --project <id> --leader --task-file <file under .bee/tmp/>"
    };
    Some(format!(
        "bee write guard denied {tool_name}: this is a supervisor session, which routes work and never edits files. FIX: hand the work to the project's leader with {route}; or, if the owner wants this session to build, set human_session_role to \"leader\" in .bee/config.json and start a new session."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::adapter::read_hook_context;
    use crate::jsjson;
    use serde_json::{json, Value};
    use std::path::Path;

    fn paths(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn every_write_tool_is_refused_on_a_source_path() {
        for tool in ["Edit", "Write", "MultiEdit", "apply_patch", "ApplyPatch"] {
            let text = supervisor_write_refusal(
                Some(SessionRole::Supervisor),
                "waggledance",
                tool,
                &paths(&["src/main.rs"]),
            )
            .unwrap_or_else(|| panic!("{tool} not refused"));
            assert!(text.starts_with(&format!("bee write guard denied {tool}:")));
            assert!(text.contains("waggledance dispatch --project <id> --leader"));
            assert!(text.contains("human_session_role to \"leader\""));
        }
    }

    #[test]
    fn scratch_paths_are_allowed() {
        assert_eq!(
            supervisor_write_refusal(
                Some(SessionRole::Supervisor),
                "waggledance",
                "Write",
                &paths(&[".bee/tmp/task.md"])
            ),
            None
        );
    }

    #[test]
    fn one_source_path_among_scratch_paths_is_refused() {
        assert!(supervisor_write_refusal(
            Some(SessionRole::Supervisor),
            "waggledance",
            "apply_patch",
            &paths(&[".bee/tmp/a.md", "src/lib.rs"])
        )
        .is_some());
    }

    #[test]
    fn other_roles_and_no_record_are_never_refused() {
        for role in [Some(SessionRole::Leader), Some(SessionRole::Worker), None] {
            assert_eq!(
                supervisor_write_refusal(role, "bee", "Edit", &paths(&["src/main.rs"])),
                None
            );
        }
    }

    #[test]
    fn bash_is_never_refused() {
        for tool in ["Bash", "exec", "Read"] {
            assert_eq!(
                supervisor_write_refusal(
                    Some(SessionRole::Supervisor),
                    "waggledance",
                    tool,
                    &paths(&["src/main.rs"])
                ),
                None
            );
        }
    }

    #[test]
    fn the_bee_hub_refusal_names_bee_lead_dispatch_and_no_waggledance() {
        let text = supervisor_write_refusal(Some(SessionRole::Supervisor), "bee", "Edit", &paths(&["src/main.rs"])).unwrap();
        assert!(text.contains("bee lead dispatch --request-id <id> --task-file <file under .bee/tmp/>"), "{text}");
        assert!(text.contains("human_session_role to \"leader\""), "{text}");
        assert!(!text.contains("waggledance"), "{text}");
    }

    #[test]
    fn the_waggledance_refusal_text_is_unchanged() {
        let text = supervisor_write_refusal(Some(SessionRole::Supervisor), "waggledance", "Edit", &paths(&["src/main.rs"])).unwrap();
        assert_eq!(
            text,
            "bee write guard denied Edit: this is a supervisor session, which routes work and never edits files. FIX: hand the work to the project's leader with waggledance dispatch --project <id> --leader --task-file <file under .bee/tmp/>; or, if the owner wants this session to build, set human_session_role to \"leader\" in .bee/config.json and start a new session."
        );
    }

    fn fixture(role: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let bee = dir.path().join(".bee");
        std::fs::create_dir_all(bee.join("sessions")).unwrap();
        std::fs::write(bee.join("onboarding.json"), "{}").unwrap();
        if let Some(role) = role {
            std::fs::write(
                bee.join("sessions").join("sup1.json"),
                json!({"id": "sup1", "role": role}).to_string(),
            )
            .unwrap();
        }
        dir
    }

    fn run(root: &Path, payload: Value) -> (u8, String) {
        let mut body = payload.as_object().unwrap().clone();
        body.insert("cwd".into(), Value::String(root.to_string_lossy().into_owned()));
        let stdin = jsjson::stringify(&Value::Object(body));
        let ctx = read_hook_context("write-guard", &[], &stdin);
        let emit = super::super::run_native(&ctx).unwrap_or_else(|_| panic!("delegated"));
        (emit.code, emit.stderr)
    }

    fn payload(tool: &str, path: &str, session: &str) -> Value {
        json!({"tool_name": tool, "tool_input": {"file_path": path}, "session_id": session})
    }

    #[test]
    fn the_guard_refuses_a_supervisor_edit_with_code_2() {
        let dir = fixture(Some("supervisor"));
        let (code, err) = run(dir.path(), payload("Edit", "src/app.rs", "sup1"));
        assert_eq!(code, 2);
        assert!(err.contains("this is a supervisor session"), "{err}");
    }

    #[test]
    fn the_guard_names_the_hub_recorded_on_the_session() {
        let dir = fixture(Some("supervisor"));
        std::fs::write(
            dir.path().join(".bee").join("sessions").join("sup1.json"),
            json!({"id": "sup1", "role": "supervisor", "hub": "bee"}).to_string(),
        )
        .unwrap();
        let (code, err) = run(dir.path(), payload("Edit", "src/app.rs", "sup1"));
        assert_eq!(code, 2);
        assert!(err.contains("bee lead dispatch"), "{err}");
        assert!(!err.contains("waggledance"), "{err}");
    }

    #[test]
    fn the_guard_refuses_a_supervisor_apply_patch() {
        let dir = fixture(Some("supervisor"));
        let patch = "*** Begin Patch\n*** Add File: src/new.rs\n+x\n*** End Patch\n";
        let (code, err) = run(
            dir.path(),
            json!({"tool_name": "apply_patch", "tool_input": {"input": patch}, "session_id": "sup1"}),
        );
        assert_eq!(code, 2);
        assert!(err.contains("this is a supervisor session"), "{err}");
    }

    #[test]
    fn the_guard_lets_a_supervisor_write_under_bee_tmp() {
        let dir = fixture(Some("supervisor"));
        let (_, err) = run(dir.path(), payload("Write", ".bee/tmp/task.md", "sup1"));
        assert!(!err.contains("supervisor session"), "{err}");
    }

    #[test]
    fn the_guard_adds_no_refusal_for_a_leader_or_a_missing_record() {
        let leader = fixture(Some("leader"));
        let (_, err) = run(leader.path(), payload("Edit", "src/app.rs", "sup1"));
        assert!(!err.contains("supervisor session"), "{err}");
        let none = fixture(None);
        let (_, err) = run(none.path(), payload("Edit", "src/app.rs", "sup1"));
        assert!(!err.contains("supervisor session"), "{err}");
        let (_, err) = run(
            none.path(),
            json!({"tool_name": "Edit", "tool_input": {"file_path": "src/app.rs"}}),
        );
        assert!(!err.contains("supervisor session"), "{err}");
    }

    #[test]
    fn the_guard_never_refuses_bash_in_a_supervisor_session() {
        let dir = fixture(Some("supervisor"));
        let (_, err) = run(
            dir.path(),
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "session_id": "sup1"}),
        );
        assert!(!err.contains("supervisor session"), "{err}");
    }
}
