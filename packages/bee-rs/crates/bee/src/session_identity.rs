fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub(crate) const SESSION_ENV_VARS: [&str; 4] = [
    "BEE_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "CLAUDE_CODE_SESSION_ID",
    "PI_SESSION_ID",
];

pub(crate) fn resolve_env_session_id_from<F>(lookup: F) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    for &var in &SESSION_ENV_VARS {
        if let Some(val) = lookup(var) {
            let trimmed = js_trim(&val);
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Ordered environment-only session identity lookup.
pub(crate) fn env_session_id() -> Option<String> {
    resolve_env_session_id_from(|key| {
        let val = std::env::var(key).ok()?;
        Some(val)
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallerSession {
    pub(crate) id: String,
    pub(crate) runtime: String,
}

pub(crate) fn locate_caller_from<F>(lookup: F) -> Option<CallerSession>
where
    F: Fn(&str) -> Option<String>,
{
    if let Some(val) = lookup("ANTIGRAVITY_CONVERSATION_ID") {
        let trimmed = js_trim(&val);
        if !trimmed.is_empty() {
            return Some(CallerSession {
                id: trimmed.to_string(),
                runtime: "agy".to_string(),
            });
        }
    }
    if let Some(val) = lookup("PI_SESSION_ID") {
        let trimmed = js_trim(&val);
        if !trimmed.is_empty() {
            return Some(CallerSession {
                id: trimmed.to_string(),
                runtime: "pi".to_string(),
            });
        }
    }
    if let Some(val) = lookup("CODEX_THREAD_ID") {
        let trimmed = js_trim(&val);
        if !trimmed.is_empty() {
            return Some(CallerSession {
                id: trimmed.to_string(),
                runtime: "codex".to_string(),
            });
        }
    }
    if let Some(val) = lookup("BEE_SESSION_ID") {
        let trimmed_id = js_trim(&val);
        if !trimmed_id.is_empty()
            && let Some(rt_val) = lookup("BEE_RUNTIME") {
                let trimmed_rt = js_trim(&rt_val);
                if !trimmed_rt.is_empty() {
                    return Some(CallerSession {
                        id: trimmed_id.to_string(),
                        runtime: trimmed_rt.to_string(),
                    });
                }
            }
    }
    if let Some(val) = lookup("CLAUDE_CODE_SESSION_ID") {
        let trimmed = js_trim(&val);
        if !trimmed.is_empty() {
            return Some(CallerSession {
                id: trimmed.to_string(),
                runtime: "claude".to_string(),
            });
        }
    }
    None
}

pub(crate) fn locate_caller() -> Option<CallerSession> {
    locate_caller_from(|key| {
        let val = std::env::var(key).ok()?;
        Some(val)
    })
}

pub(crate) fn read_caller_session_cwd(root: &std::path::Path, session_id: &str) -> Option<String> {
    let session = crate::verbs::state_group::store::read_session(root, session_id).ok()??;
    let activity = session.get("activity")?.as_object()?;
    let cwd = activity.get("cwd")?.as_str()?;
    let trimmed = js_trim(cwd);
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[allow(dead_code)]
pub(crate) fn caller_session_cwd(root: &std::path::Path, session_id: &str) -> Option<String> {
    read_caller_session_cwd(root, session_id)
}
