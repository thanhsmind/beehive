use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct AgentRecord {
    pub id: String,
    pub provider: Option<String>,
    pub cwd: Option<String>,
    pub labels: BTreeMap<String, String>,
    pub last_status: Option<String>,
    pub archived_at: Option<String>,
    pub model: Option<String>,
    pub thinking_option_id: Option<String>,
    pub session_id: Option<String>,
    pub native_handle: Option<String>,
}

fn env_homes() -> (Option<OsString>, Option<PathBuf>) {
    let user = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    (std::env::var_os("PASEO_HOME"), user)
}

pub(crate) fn home_from(command: &str, paseo_home: Option<OsString>, user_home: Option<PathBuf>) -> Option<PathBuf> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let flagged = tokens.iter().enumerate().find_map(|(i, t)| match t.strip_prefix("--home=") {
        Some(v) => Some(v),
        None if *t == "--home" => tokens.get(i + 1).copied(),
        None => None,
    });
    if let Some(path) = flagged.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    if let Some(env) = paseo_home.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(env));
    }
    user_home.map(|h| h.join(".paseo"))
}

pub(crate) fn resolve_home(command: &str) -> Option<PathBuf> {
    let (paseo_home, user_home) = env_homes();
    home_from(command, paseo_home, user_home).filter(|home| home.join("agents").is_dir())
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_string)
}

pub(crate) fn parse_record(raw: &str) -> Option<AgentRecord> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let id = text(v.get("id")).filter(|id| !id.trim().is_empty())?;
    let runtime = v.get("runtimeInfo");
    let labels = v
        .get("labels")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();
    Some(AgentRecord {
        id,
        provider: text(v.get("provider")),
        cwd: text(v.get("cwd")),
        labels,
        last_status: text(v.get("lastStatus")),
        archived_at: text(v.get("archivedAt")),
        model: text(runtime.and_then(|r| r.get("model"))),
        thinking_option_id: text(runtime.and_then(|r| r.get("thinkingOptionId"))),
        session_id: text(runtime.and_then(|r| r.get("sessionId"))),
        native_handle: text(v.get("persistence").and_then(|p| p.get("nativeHandle"))),
    })
}

fn project_dirs(home: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(home.join("agents"))
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default()
}

fn read_record(path: &Path) -> Option<AgentRecord> {
    parse_record(&std::fs::read_to_string(path).ok()?)
}

pub(crate) fn find_agent(home: &Path, id: &str) -> Option<AgentRecord> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") {
        return None;
    }
    project_dirs(home)
        .into_iter()
        .find_map(|dir| read_record(&dir.join(format!("{id}.json"))).filter(|r| r.id == id))
}

pub(crate) fn list_labeled(home: &Path, key: &str) -> Vec<AgentRecord> {
    let mut found: Vec<AgentRecord> = project_dirs(home)
        .into_iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|p| read_record(&p))
        .filter(|r| r.labels.contains_key(key))
        .collect();
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}
