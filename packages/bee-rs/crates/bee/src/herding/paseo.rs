use serde_json::Value;
use std::path::{Path, PathBuf};

fn discovery_inputs() -> (Option<String>, Option<PathBuf>, PathBuf) {
    let user_home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let home =
        crate::herding::paseo_state::home_from("", std::env::var_os("PASEO_HOME"), user_home);
    (std::env::var("PASEO_CLI").ok(), home, PathBuf::from("/proc"))
}

pub const AGENT_SCOPE_VARS: [&str; 2] = ["PASEO_AGENT_ID", "PASEO_AGENT_CWD"];

pub fn scrubbed_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    for var in AGENT_SCOPE_VARS {
        command.env_remove(var);
    }
    command
}

fn scoped_command(
    program: impl AsRef<std::ffi::OsStr>,
    keep_scope: bool,
) -> std::process::Command {
    if keep_scope {
        std::process::Command::new(program)
    } else {
        scrubbed_command(program)
    }
}

pub fn inside_paseo() -> bool {
    ["PASEO_AGENT_ID", "PASEO_CLI"]
        .iter()
        .any(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()))
}

fn existing_file(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Path::new(value).is_file().then(|| value.to_string())
}

fn daemon_pid(home: &Path) -> Option<u64> {
    let raw = std::fs::read_to_string(home.join("paseo.pid")).ok()?;
    serde_json::from_str::<Value>(&raw).ok()?.get("pid")?.as_u64()
}

fn daemon_env_cli(proc_root: &Path, pid: u64) -> Option<String> {
    let raw = std::fs::read(proc_root.join(pid.to_string()).join("environ")).ok()?;
    let entry = raw
        .split(|b| *b == 0)
        .find_map(|chunk| chunk.strip_prefix(b"PASEO_CLI="))?;
    existing_file(&String::from_utf8_lossy(entry))
}

fn daemon_exe_cli(proc_root: &Path, pid: u64) -> Option<String> {
    let exe = std::fs::read_link(proc_root.join(pid.to_string()).join("exe")).ok()?;
    let candidate = exe.parent()?.join("resources").join("bin").join("paseo");
    candidate.is_file().then(|| candidate.to_string_lossy().into_owned())
}

fn discover(command_env: Option<&str>, paseo_home: Option<&Path>, proc_root: &Path) -> Option<String> {
    if let Some(cli) = command_env.and_then(existing_file) {
        return Some(cli);
    }
    let home = paseo_home?;
    let pid = daemon_pid(home)?;
    daemon_env_cli(proc_root, pid).or_else(|| daemon_exe_cli(proc_root, pid))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaseoSpec {
    pub provider: String,
    pub model: Option<String>,
    pub thinking: Option<String>,
    pub mode: Option<String>,
    pub isolated_config: bool,
}

impl PaseoSpec {
    pub fn from_config(cfg: &Value, agent: &str) -> Option<Result<Self, String>> {
        let agents = cfg
            .get("herding")
            .and_then(|h| h.get("agents"))
            .or_else(|| cfg.get("agents"))?;
        let entry = agents.get(agent)?;
        let entry_obj = entry.as_object()?;
        let paseo_val = entry_obj.get("paseo")?;
        if paseo_val.is_null() {
            return None;
        }
        let paseo_obj = match paseo_val.as_object() {
            Some(obj) => obj,
            None => {
                return Some(Err(format!(
                    "herding agent {agent:?} paseo configuration must be an object"
                )));
            }
        };

        let provider = match paseo_obj.get("provider") {
            Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
            _ => {
                return Some(Err(format!(
                    "herding agent {agent:?} paseo block requires a non-empty string for 'provider'"
                )));
            }
        };

        let model = paseo_obj
            .get("model")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(String::from);
        let thinking = paseo_obj
            .get("thinking")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(String::from);
        let mode = paseo_obj
            .get("mode")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(String::from);
        let isolated_config = if provider.trim().eq_ignore_ascii_case("pi") {
            paseo_obj
                .get("isolated_config")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        } else {
            false
        };

        Some(Ok(Self {
            provider,
            model,
            thinking,
            mode,
            isolated_config,
        }))
    }
}

fn configured_command(cfg: &Value) -> Option<String> {
    cfg.get("herding")
        .and_then(|h| h.get("paseo"))
        .or_else(|| cfg.get("paseo"))
        .and_then(|p| p.get("command"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

pub fn refuses_model_mismatch(cfg: &Value) -> bool {
    cfg.get("herding")
        .and_then(|h| h.get("paseo"))
        .and_then(|p| p.get("on_model_mismatch"))
        .and_then(Value::as_str)
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("refuse"))
}

pub fn paseo_command(cfg: &Value) -> String {
    if let Some(command) = configured_command(cfg) {
        return command;
    }
    let (command_env, paseo_home, proc_root) = discovery_inputs();
    discover(command_env.as_deref(), paseo_home.as_deref(), &proc_root)
        .unwrap_or_else(|| "paseo".to_string())
}

const RENAME_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) fn rename_leader(main_root: &Path, feature: &str) {
    if crate::hooks::herding_worker_marker_set() {
        return;
    }
    let Some(agent) = std::env::var("PASEO_AGENT_ID").ok().filter(|v| !v.trim().is_empty()) else {
        return;
    };
    let name = super::claude_session::leader_name(main_root, feature);
    let argv = ["agent", "update", agent.trim(), "--name", &name].map(str::to_string);
    let cfg = crate::state::read_config_value(main_root);
    let _ = RealPaseoCli::new(paseo_command(&cfg)).with_timeout(RENAME_TIMEOUT).call(&argv);
}

pub fn run_argv(
    spec: &PaseoSpec,
    job_id: &str,
    cwd: &str,
    env: &[(String, String)],
    prompt: &str,
    agent: &str,
    cell_id: Option<&str>,
    workspace: Option<&str>,
    title: &str,
) -> Vec<String> {
    let mut argv = vec![
        "run".to_string(),
        "--no-wait".to_string(),
        "--json".to_string(),
        "--provider".to_string(),
    ];

    if let Some(ref m) = spec.model {
        argv.push(format!("{}/{}", spec.provider, m));
    } else {
        argv.push(spec.provider.clone());
    }

    if let Some(ref t) = spec.thinking {
        argv.push("--thinking".to_string());
        argv.push(t.clone());
    }

    if let Some(ref m) = spec.mode {
        argv.push("--mode".to_string());
        argv.push(m.clone());
    }

    if let Some(w) = workspace {
        argv.push("--workspace".to_string());
        argv.push(w.to_string());
    }

    argv.push("--cwd".to_string());
    argv.push(cwd.to_string());

    argv.push("--title".to_string());
    argv.push(title.to_string());

    argv.push("--label".to_string());
    argv.push(format!("bee_job={job_id}"));

    argv.push("--label".to_string());
    argv.push(format!("bee_agent={agent}"));

    if let Some(c) = cell_id.filter(|c| !c.trim().is_empty()) {
        argv.push("--label".to_string());
        argv.push(format!("bee_cell={c}"));
    }

    for (k, v) in env {
        argv.push("--env".to_string());
        argv.push(format!("{k}={v}"));
    }

    argv.push(prompt.to_string());

    argv
}

fn first_json_from(stdout: &str, starts: &[char]) -> Option<Value> {
    for (i, c) in stdout.char_indices() {
        if starts.contains(&c) {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(value)) = de.next() {
                return Some(value);
            }
        }
    }
    None
}

pub fn first_json_document(stdout: &str) -> Option<Value> {
    first_json_from(stdout, &['{', '['])
}

pub fn parse_run_agent_id(stdout: &str) -> Result<String, String> {
    match first_json_from(stdout, &['{']) {
        Some(Value::Object(map)) => match map.get("agentId").and_then(Value::as_str) {
            Some(id) if !id.trim().is_empty() => Ok(id.to_string()),
            _ => Err("first JSON object in output does not contain non-empty 'agentId'".to_string()),
        },
        _ => Err("no JSON object found in output".to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaseoState {
    Working,
    Idle,
    Blocked,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitStatus {
    Idle,
    Permission,
    Error,
    Timeout,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaseoInspect {
    pub state: Option<PaseoState>,
    pub updated_at: Option<String>,
    pub model: Option<String>,
    pub thinking: Option<String>,
    pub mode: Option<String>,
    pub last_usage: Option<Value>,
}

fn status_is_dead(status: &str) -> bool {
    matches!(status, "error" | "closed")
}

pub fn parse_inspect_full(stdout: &str) -> Option<PaseoInspect> {
    for (i, c) in stdout.char_indices() {
        if c == '{' {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(Value::Object(map))) = de.next() {
                let status = map
                    .get("Status")
                    .or_else(|| map.get("status"))
                    .and_then(Value::as_str);
                let state = match status {
                    Some("running") => {
                        let has_pending = map
                            .get("PendingPermissions")
                            .or_else(|| map.get("pendingPermissions"))
                            .or_else(|| map.get("pending_permissions"))
                            .and_then(Value::as_array)
                            .map(|a| !a.is_empty())
                            .unwrap_or(false);
                        if has_pending {
                            Some(PaseoState::Blocked)
                        } else {
                            Some(PaseoState::Working)
                        }
                    }
                    Some("idle") => Some(PaseoState::Idle),
                    Some(word) if status_is_dead(word) => Some(PaseoState::Dead),
                    _ => None,
                };

                let updated_at = map
                    .get("UpdatedAt")
                    .or_else(|| map.get("updatedAt"))
                    .or_else(|| map.get("updated_at"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);

                let model = map
                    .get("Model")
                    .or_else(|| map.get("model"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "-")
                    .map(String::from);

                let thinking = map
                    .get("Thinking")
                    .or_else(|| map.get("thinking"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
                    .map(String::from);

                let mode = map
                    .get("Mode")
                    .or_else(|| map.get("mode"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "-")
                    .map(String::from);

                let last_usage = map
                    .get("LastUsage")
                    .or_else(|| map.get("lastUsage"))
                    .filter(|v| v.is_object())
                    .cloned();

                return Some(PaseoInspect {
                    state,
                    updated_at,
                    model,
                    thinking,
                    mode,
                    last_usage,
                });
            }
        }
    }
    None
}

pub fn parse_inspect(stdout: &str) -> Option<PaseoState> {
    parse_inspect_full(stdout).and_then(|i| i.state)
}

pub fn parse_wait(stdout: &str) -> Option<WaitStatus> {
    for (i, c) in stdout.char_indices() {
        if c == '{' {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(Value::Object(map))) = de.next() {
                let status_str = map
                    .get("status")
                    .or_else(|| map.get("Status"))
                    .and_then(Value::as_str);
                if let Some(status) = status_str {
                    match status.to_ascii_lowercase().as_str() {
                        "idle" => return Some(WaitStatus::Idle),
                        "permission" => return Some(WaitStatus::Permission),
                        "error" => return Some(WaitStatus::Error),
                        "timeout" => return Some(WaitStatus::Timeout),
                        _ => return None,
                    }
                }
                return None;
            }
        }
    }
    None
}

pub fn version_at_least(output: &str, required: (u64, u64, u64)) -> bool {
    let mut last_semver = None;
    for token in output.split_whitespace() {
        let clean = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let clean = clean
            .strip_prefix('v')
            .or_else(|| clean.strip_prefix('V'))
            .unwrap_or(clean);
        let core = clean.split(['-', '+']).next().unwrap_or(clean);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() == 3
            && let (Ok(maj), Ok(min), Ok(pat)) = (
                parts[0].parse::<u64>(),
                parts[1].parse::<u64>(),
                parts[2].parse::<u64>(),
            ) {
                last_semver = Some((maj, min, pat));
            }
    }

    match last_semver {
        Some(v) => v >= required,
        None => false,
    }
}

pub fn inspect_argv(id: &str) -> Vec<String> {
    vec![
        "inspect".to_string(),
        "--json".to_string(),
        id.to_string(),
    ]
}

pub fn wait_argv(id: &str, timeout_secs: u64) -> Vec<String> {
    vec![
        "agent".to_string(),
        "wait".to_string(),
        id.to_string(),
        "--timeout".to_string(),
        timeout_secs.to_string(),
        "--json".to_string(),
    ]
}

pub fn archive_argv(id: &str) -> Vec<String> {
    vec![
        "archive".to_string(),
        "--force".to_string(),
        id.to_string(),
    ]
}

pub fn send_argv(id: &str, text: &str) -> Vec<String> {
    vec![
        "send".to_string(),
        id.to_string(),
        "--behavior".to_string(),
        "interrupt".to_string(),
        "--no-wait".to_string(),
        "--".to_string(),
        text.to_string(),
    ]
}

pub fn send_queued_file_argv(id: &str, prompt_file: &str) -> Vec<String> {
    vec![
        "send".to_string(),
        id.to_string(),
        "--behavior".to_string(),
        "queue".to_string(),
        "--no-wait".to_string(),
        "--prompt-file".to_string(),
        prompt_file.to_string(),
    ]
}

pub fn send_steer_argv(id: &str, text: &str) -> Vec<String> {
    vec![
        "send".to_string(),
        id.to_string(),
        "--behavior".to_string(),
        "steer".to_string(),
        "--no-wait".to_string(),
        "--".to_string(),
        text.to_string(),
    ]
}

pub fn stop_argv(id: &str) -> Vec<String> {
    vec!["stop".to_string(), id.to_string()]
}

pub fn ls_all_argv() -> Vec<String> {
    vec!["ls".to_string(), "-a".to_string(), "--global".to_string(), "--json".to_string()]
}

pub fn ls_label_argv(key: &str) -> Vec<String> {
    vec![
        "ls".to_string(),
        "-a".to_string(),
        "--global".to_string(),
        "--label".to_string(),
        key.to_string(),
        "--json".to_string(),
    ]
}

pub fn logs_tail_argv(id: &str, n: usize, filter: Option<&str>) -> Vec<String> {
    let mut argv = vec![
        "logs".to_string(),
        id.to_string(),
        "--tail".to_string(),
        n.to_string(),
    ];
    if let Some(f) = filter {
        argv.push("--filter".to_string());
        argv.push(f.to_string());
    }
    argv
}

pub fn workspace_ls_argv() -> Vec<String> {
    vec!["workspace".to_string(), "ls".to_string(), "--background".to_string(), "--json".to_string()]
}

pub fn workspace_ls_plain_argv() -> Vec<String> {
    vec!["workspace".to_string(), "ls".to_string(), "--json".to_string()]
}

pub fn project_ls_argv() -> Vec<String> {
    vec!["project".to_string(), "ls".to_string(), "--json".to_string()]
}

pub fn workspace_create_argv(path: &str, project: Option<&str>) -> Vec<String> {
    let mut argv = vec![
        "workspace".to_string(),
        "create".to_string(),
        "--path".to_string(),
        path.to_string(),
        "--isolation".to_string(),
        "local".to_string(),
    ];
    if let Some(p) = project {
        argv.push("--project".to_string());
        argv.push(p.to_string());
    }
    argv.push("--json".to_string());
    argv
}

pub fn workspace_archive_argv(id: &str) -> Vec<String> {
    vec![
        "workspace".to_string(),
        "archive".to_string(),
        id.to_string(),
        "--json".to_string(),
    ]
}

fn paseo_error_text(raw: &str) -> String {
    first_json_document(raw)
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| raw.trim().to_string())
}

fn rows_with_path<'a>(doc: &'a Option<Value>, path_key: &str, id_key: &str, target: &Path) -> Option<&'a str> {
    doc.as_ref()?.as_array()?.iter().find_map(|row| {
        let path = row.get(path_key)?.as_str()?;
        let id = row.get(id_key)?.as_str().filter(|s| !s.trim().is_empty())?;
        crate::path_identity::canonical_paths_equal(Path::new(path), target).then_some(id)
    })
}

pub fn list_workspaces(cli: &dyn PaseoCli) -> Result<Vec<Value>, String> {
    let listed = cli
        .call(&workspace_ls_argv())
        .or_else(|err| {
            if err.to_ascii_lowercase().contains("unknown option") {
                cli.call(&workspace_ls_plain_argv())
            } else {
                Err(err)
            }
        })
        .map_err(|e| paseo_error_text(&e))?;
    match first_json_document(&listed) {
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(paseo_error_text(&listed)),
    }
}

fn row_workspace_id(row: &Value) -> Option<&str> {
    row.get("workspaceId").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

pub fn workspace_is_listed(rows: &[Value], id: &str) -> bool {
    rows.iter().any(|row| row_workspace_id(row) == Some(id))
}

pub fn workspaces_at<'a>(rows: &'a [Value], dir: &Path) -> Vec<&'a str> {
    let mut found: Vec<(bool, &str)> = rows
        .iter()
        .filter_map(|row| {
            let path = row.get("cwd")?.as_str()?;
            let id = row_workspace_id(row)?;
            let background = row.get("background").and_then(Value::as_bool).unwrap_or(false);
            crate::path_identity::canonical_paths_equal(Path::new(path), dir).then_some((background, id))
        })
        .collect();
    found.sort_by_key(|(background, _)| *background);
    found.into_iter().map(|(_, id)| id).collect()
}

pub fn find_project(cli: &dyn PaseoCli, main_root: &Path) -> Result<Option<String>, String> {
    let projects = cli.call(&project_ls_argv()).map_err(|e| paseo_error_text(&e))?;
    let projects = first_json_document(&projects);
    Ok(rows_with_path(&projects, "path", "projectId", main_root).map(str::to_string))
}

pub fn ensure_workspace(
    cli: &dyn PaseoCli,
    dir: &Path,
    listed: &[Value],
    project: Option<&str>,
) -> Result<String, String> {
    if let Some(id) = workspaces_at(listed, dir).first() {
        return Ok((*id).to_string());
    }
    let created = cli
        .call(&workspace_create_argv(&dir.to_string_lossy(), project))
        .map_err(|e| paseo_error_text(&e))?;
    match first_json_document(&created) {
        Some(doc) => match doc.get("workspaceId").and_then(Value::as_str) {
            Some(id) if !id.trim().is_empty() => Ok(id.to_string()),
            _ => Err(paseo_error_text(&created)),
        },
        None => Err(format!("no JSON in paseo workspace create output: {}", created.trim())),
    }
}

pub fn archive_workspace(cli: &dyn PaseoCli, id: &str) -> Result<(), String> {
    cli.call(&workspace_archive_argv(id))
        .map(|_| ())
        .map_err(|e| paseo_error_text(&e))
}

pub fn permit_argv(agent: &str, allow: bool, request: Option<&str>, all: bool) -> Vec<String> {
    let action = if allow { "allow" } else { "deny" };
    let mut argv = vec!["permit".to_string(), action.to_string(), agent.to_string()];
    if let Some(req) = request {
        argv.push(req.to_string());
    }
    if all {
        argv.push("--all".to_string());
    }
    argv
}

pub fn parse_ls_agents_checked(stdout: &str) -> Option<Vec<(String, String, bool)>> {
    for (i, c) in stdout.char_indices() {
        if c == '[' || c == '{' {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(val)) = de.next() {
                let readable = match &val {
                    Value::Array(_) => true,
                    Value::Object(m) => m.values().any(Value::is_array),
                    _ => false,
                };
                return readable.then(|| parse_ls_agents(stdout));
            }
        }
    }
    None
}

pub fn parse_ls_agents(stdout: &str) -> Vec<(String, String, bool)> {
    parse_ls_agents_where(stdout, |_| true)
}

pub fn parse_ls_agents_not_dead(stdout: &str) -> Vec<(String, String, bool)> {
    parse_ls_agents_where(stdout, |row| {
        !row.get("status")
            .or_else(|| row.get("Status"))
            .and_then(Value::as_str)
            .is_some_and(status_is_dead)
    })
}

fn parse_ls_agents_where(
    stdout: &str,
    keep: impl Fn(&serde_json::Map<String, Value>) -> bool,
) -> Vec<(String, String, bool)> {
    for (i, c) in stdout.char_indices() {
        if c == '[' || c == '{' {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(val)) = de.next() {
                let array_opt = match val {
                    Value::Array(a) => Some(a),
                    Value::Object(m) => m
                        .get("agents")
                        .or_else(|| m.get("Agents"))
                        .and_then(Value::as_array)
                        .cloned()
                        .or_else(|| m.values().find_map(|v| v.as_array().cloned())),
                    _ => None,
                };
                let array = match array_opt {
                    Some(a) => a,
                    None => return Vec::new(),
                };
                let mut out = Vec::new();
                for item in array {
                    let map = match item {
                        Value::Object(m) if keep(&m) => m,
                        _ => continue,
                    };
                    let id = map
                        .get("id")
                        .or_else(|| map.get("Id"))
                        .or_else(|| map.get("agentId"))
                        .or_else(|| map.get("AgentId"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if id.trim().is_empty() {
                        continue;
                    }
                    let mut bee_job = String::new();
                    let labels_val = map
                        .get("labels")
                        .or_else(|| map.get("Labels"))
                        .or_else(|| map.get("label"))
                        .or_else(|| map.get("Label"));
                    if let Some(lv) = labels_val {
                        match lv {
                            Value::Object(lm) => {
                                if let Some(j) = lm
                                    .get("bee_job")
                                    .or_else(|| lm.get("Bee_job"))
                                    .and_then(Value::as_str)
                                {
                                    bee_job = j.to_string();
                                }
                            }
                            Value::Array(la) => {
                                for elem in la {
                                    if let Some(s) = elem.as_str() {
                                        if let Some(stripped) = s.strip_prefix("bee_job=") {
                                            bee_job = stripped.to_string();
                                            break;
                                        } else if let Some(stripped) = s.strip_prefix("bee_job:") {
                                            bee_job = stripped.to_string();
                                            break;
                                        }
                                    } else if let Value::Object(em) = elem {
                                        let k = em
                                            .get("key")
                                            .or_else(|| em.get("name"))
                                            .and_then(Value::as_str);
                                        let v = em.get("value").and_then(Value::as_str);
                                        if k == Some("bee_job")
                                            && let Some(v_str) = v {
                                                bee_job = v_str.to_string();
                                                break;
                                            }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    if bee_job.is_empty()
                        && let Some(j) = map
                            .get("bee_job")
                            .or_else(|| map.get("Bee_job"))
                            .and_then(Value::as_str)
                        {
                            bee_job = j.to_string();
                        }
                    let archived = map
                        .get("archived")
                        .or_else(|| map.get("Archived"))
                        .and_then(|v| {
                            v.as_bool().or_else(|| {
                                v.as_str().map(|s| s == "true" || s == "archived")
                            })
                        })
                        .or_else(|| {
                            map.get("archivedAt")
                                .or_else(|| map.get("ArchivedAt"))
                                .and_then(Value::as_str)
                                .map(|s| !s.trim().is_empty())
                        })
                        .or_else(|| {
                            map.get("status")
                                .or_else(|| map.get("Status"))
                                .and_then(Value::as_str)
                                .map(|s| s == "archived")
                        })
                        .unwrap_or(false);
                    out.push((id.to_string(), bee_job, archived));
                }
                return out;
            }
        }
    }
    Vec::new()
}

pub fn parse_pending_permissions(stdout: &str) -> Vec<(String, String)> {
    for (i, c) in stdout.char_indices() {
        if c == '{' {
            let mut de = serde_json::Deserializer::from_str(&stdout[i..]).into_iter::<Value>();
            if let Some(Ok(Value::Object(map))) = de.next() {
                let pending = map
                    .get("PendingPermissions")
                    .or_else(|| map.get("pendingPermissions"))
                    .or_else(|| map.get("pending_permissions"))
                    .and_then(Value::as_array);
                let array = match pending {
                    Some(a) => a,
                    None => return Vec::new(),
                };
                let mut out = Vec::new();
                for item in array {
                    match item {
                        Value::Object(m) => {
                            let id = m
                                .get("id")
                                .or_else(|| m.get("Id"))
                                .or_else(|| m.get("requestId"))
                                .or_else(|| m.get("RequestId"))
                                .or_else(|| m.get("request_id"))
                                .and_then(Value::as_str);
                            let tool = m
                                .get("tool")
                                .or_else(|| m.get("name"))
                                .or_else(|| m.get("toolName"))
                                .or_else(|| m.get("Tool"))
                                .or_else(|| m.get("Name"))
                                .or_else(|| m.get("ToolName"))
                                .and_then(Value::as_str);
                            if let Some(id_str) = id {
                                out.push((id_str.to_string(), tool.unwrap_or("").to_string()));
                            } else if let Some(tool_str) = tool {
                                out.push((tool_str.to_string(), String::new()));
                            } else {
                                out.push((item.to_string(), String::new()));
                            }
                        }
                        Value::String(s) => {
                            out.push((s.clone(), String::new()));
                        }
                        other => {
                            out.push((other.to_string(), String::new()));
                        }
                    }
                }
                return out;
            }
        }
    }
    Vec::new()
}

pub trait PaseoCli: Send + Sync {
    fn call(&self, args: &[String]) -> Result<String, String>;

    fn call_as_caller(&self, args: &[String]) -> Result<String, String> {
        self.call(args)
    }
}

#[derive(Debug, Clone)]
pub struct RealPaseoCli {
    pub command: String,
    pub timeout: Option<std::time::Duration>,
}

impl RealPaseoCli {
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            timeout: None,
        }
    }

    pub fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    fn run_scoped(&self, args: &[String], keep_scope: bool) -> Result<String, String> {
        let output = match self.timeout {
            Some(t) => run_with_deadline(&self.command, args, t, keep_scope)?,
            None => scoped_command(&self.command, keep_scope)
                .args(args)
                .stdin(std::process::Stdio::null())
                .output()
                .map_err(|e| format!("failed to spawn {}: {e}", self.command))?,
        };

        if output.status.success() {
            String::from_utf8(output.stdout)
                .map_err(|e| format!("invalid utf-8 in stdout from {}: {e}", self.command))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let err_msg = if !stderr.trim().is_empty() {
                stderr
            } else {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                if !stdout.trim().is_empty() {
                    stdout
                } else {
                    format!("{} exited with status {}", self.command, output.status)
                }
            };
            Err(err_msg)
        }
    }
}

pub fn daemon_reachable() -> bool {
    if std::env::var("PASEO_HOST").is_ok_and(|h| !h.trim().is_empty()) {
        return true;
    }
    let addr: std::net::SocketAddr = ([127, 0, 0, 1], 6767).into();
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(300)).is_ok()
}

pub struct FailFastPaseoCli {
    inner: Box<dyn PaseoCli>,
    failed: std::sync::atomic::AtomicBool,
}

impl FailFastPaseoCli {
    pub fn new(inner: Box<dyn PaseoCli>) -> Self {
        Self { inner, failed: std::sync::atomic::AtomicBool::new(false) }
    }
}

impl PaseoCli for FailFastPaseoCli {
    fn call(&self, args: &[String]) -> Result<String, String> {
        if self.failed.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("paseo unreachable earlier in this run".to_string());
        }
        let result = self.inner.call(args);
        if result.is_err() {
            self.failed.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        result
    }
}

fn run_with_deadline(
    command: &str,
    args: &[String],
    timeout: std::time::Duration,
    keep_scope: bool,
) -> Result<std::process::Output, String> {
    use std::io::Read;
    let mut child = scoped_command(command, keep_scope)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn {command}: {e}"))?;
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{command} timed out after {}s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(format!("failed to wait for {command}: {e}")),
        }
    };
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    Ok(std::process::Output { status, stdout, stderr })
}

impl PaseoCli for RealPaseoCli {
    fn call(&self, args: &[String]) -> Result<String, String> {
        self.run_scoped(args, false)
    }

    fn call_as_caller(&self, args: &[String]) -> Result<String, String> {
        self.run_scoped(args, true)
    }
}
