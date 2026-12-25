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
