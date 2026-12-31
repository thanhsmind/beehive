use super::paseo;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub(crate) fn claude_command(cfg: &Value) -> String {
    cfg.get("herding")
        .and_then(|h| h.get("claude_command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .unwrap_or("claude")
        .to_string()
}

pub(crate) trait ClaudeCli: Send + Sync {
    fn spawn(&self, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String>;
    fn call(&self, args: &[String]) -> Result<String, String>;
}

pub(crate) struct RealClaudeCli {
    command: String,
    timeout: Duration,
}

impl RealClaudeCli {
    pub(crate) fn new(command: impl Into<String>) -> Self {
        Self { command: command.into(), timeout: Duration::from_secs(30) }
    }

    fn run(&self, mut command: std::process::Command) -> Result<String, String> {
        use std::io::Read;
        let mut child = command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", self.command))?;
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
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{} timed out after {}s", self.command, self.timeout.as_secs()));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => return Err(format!("failed to wait for {}: {e}", self.command)),
            }
        };
        let stdout = String::from_utf8_lossy(&out_reader.join().unwrap_or_default()).into_owned();
        let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).into_owned();
        if status.success() {
            Ok(stdout)
        } else if !stderr.trim().is_empty() {
            Err(stderr)
        } else if !stdout.trim().is_empty() {
            Err(stdout)
        } else {
            Err(format!("{} exited with status {status}", self.command))
        }
    }
}

impl ClaudeCli for RealClaudeCli {
    fn spawn(&self, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String> {
        let mut command = std::process::Command::new(&self.command);
        command.args(args).current_dir(cwd).env_clear().envs(env);
        self.run(command)
    }

    fn call(&self, args: &[String]) -> Result<String, String> {
        let mut command = paseo::scrubbed_command(&self.command);
        command.args(args);
        self.run(command)
    }
}

const TITLE_MAX_CHARS: usize = 40;

fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn cut_title(text: &str) -> String {
    let clean = one_line(text);
    if clean.chars().count() <= TITLE_MAX_CHARS {
        return clean;
    }
    let kept: String = clean.chars().take(TITLE_MAX_CHARS - 1).collect();
    format!("{}…", kept.trim_end())
}

fn join_name(parts: &[&str]) -> String {
    let joined = parts.iter().map(|p| one_line(p)).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    joined.trim_start_matches(['-', ' ', '·']).to_string()
}

pub(crate) fn leader_name(main_root: &Path, task: &str) -> String {
    let project = main_root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    join_name(&[&project, task])
}

fn job_tail(job_id: &str) -> String {
    let groups: Vec<&str> = job_id.split('-').collect();
    if let ["job", stamp, pid, count] = groups[..]
        && [stamp, pid, count].iter().all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()))
    {
        return format!("{pid}-{count}");
    }
    let safe: String = job_id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let safe = safe.trim_matches('-');
    safe[safe.len().saturating_sub(12)..].trim_start_matches('-').to_string()
}

pub(crate) fn session_name(
    cell_id: Option<&str>,
    seat: Option<&str>,
    role: Option<&str>,
    feature: Option<&str>,
    title: Option<&str>,
    job_id: &str,
) -> String {
    let known = |part: Option<&str>| part.map(one_line).filter(|p| !p.is_empty());
    let tail = job_tail(job_id);
    match known(cell_id) {
        Some(cell) => join_name(&[&cell, role.unwrap_or_default(), &cut_title(title.unwrap_or_default()), &tail]),
        None => {
            let who = known(seat).or_else(|| known(role)).unwrap_or_else(|| "run".to_string());
            join_name(&[&who, feature.unwrap_or_default(), &tail])
        }
    }
}

pub(crate) fn settings_json(env: &BTreeMap<String, String>) -> String {
    let mut settings = json!({ "worktree": { "bgIsolation": "none" } });
    if !env.is_empty() {
        let pairs: Map<String, Value> = env.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
        settings["env"] = Value::Object(pairs);
    }
    settings.to_string()
}

pub(crate) const THIN_CLAUDE_FLAGS: [&str; 3] = ["--disable-slash-commands", "--disallowedTools", "Agent"];

pub(crate) fn spawn_argv(
    name: &str,
    model: &str,
    effort: Option<&str>,
    settings: &str,
    thin: bool,
    prompt: &str,
) -> Vec<String> {
    let mut argv: Vec<String> = ["--bg", "--name", name, "--model", model].iter().map(|s| s.to_string()).collect();
    if let Some(effort) = effort {
        argv.push("--effort".to_string());
        argv.push(effort.to_string());
    }
    for part in ["--permission-mode", "bypassPermissions", "--settings", settings] {
        argv.push(part.to_string());
    }
    if thin {
        argv.extend(THIN_CLAUDE_FLAGS.iter().map(|s| s.to_string()));
    }
    argv.push(prompt.to_string());
    argv
}

pub(crate) fn agents_argv() -> Vec<String> {
    ["agents", "--json", "--all"].iter().map(|s| s.to_string()).collect()
}

pub(crate) fn stop_argv(session_id: &str) -> Vec<String> {
    vec!["stop".to_string(), session_id.to_string()]
}

pub(crate) fn parse_backgrounded(output: &str) -> Result<(String, String), String> {
    for line in output.lines() {
        let parts: Vec<&str> = line.splitn(3, '·').map(str::trim).collect();
        if parts.len() == 3 && parts[0].ends_with("backgrounded") && !parts[1].is_empty() {
            return Ok((parts[1].to_string(), parts[2].to_string()));
        }
    }
    Err(format!("no `backgrounded · <id> · <name>` line in claude output: {}", output.trim()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentRow {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) cwd: String,
    pub(crate) state: String,
    pub(crate) status: String,
    pub(crate) started_at_ms: Option<i64>,
}

fn text(item: &Map<String, Value>, key: &str) -> String {
    item.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn instant_ms(value: &Value) -> Option<i64> {
    match value {
        Value::String(s) => chrono::DateTime::parse_from_rfc3339(s.trim()).ok().map(|dt| dt.timestamp_millis()),
        Value::Number(n) => n.as_i64().map(|n| if n > 100_000_000_000 { n } else { n.saturating_mul(1000) }),
        _ => None,
    }
}

pub(crate) fn parse_agents(listed: &str) -> Option<Vec<AgentRow>> {
    let doc = paseo::first_json_document(listed)?;
    let items = match &doc {
        Value::Array(items) => items,
        other => other.get("agents")?.as_array()?,
    };
    Some(
        items
            .iter()
            .filter_map(Value::as_object)
            .map(|item| AgentRow {
                id: text(item, "id"),
                name: text(item, "name"),
                cwd: text(item, "cwd"),
                state: text(item, "state"),
                status: text(item, "status"),
                started_at_ms: item.get("startedAt").and_then(instant_ms),
            })
            .filter(|row| !row.id.is_empty())
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    Working,
    Idle,
    Gone,
    Unknown,
}

pub(crate) fn seen_in(listed: Option<&str>, session_id: &str) -> Seen {
    let Some(rows) = listed.and_then(parse_agents) else {
        return Seen::Unknown;
    };
    let Some(row) = rows.iter().find(|r| r.id == session_id) else {
        return Seen::Gone;
    };
    let state = row.state.to_ascii_lowercase();
    if state == "failed" || state == "stopped" {
        Seen::Gone
    } else if row.status.eq_ignore_ascii_case("idle") || state == "idle" {
        Seen::Idle
    } else {
        Seen::Working
    }
}

#[derive(Debug, Default)]
pub(crate) struct Watch {
    idle_streak: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Signals {
    pub(crate) working: bool,
    pub(crate) gone: bool,
    pub(crate) unknown: bool,
    pub(crate) silent_idle: bool,
}

impl Watch {
    pub(crate) fn observe(&mut self, seen: Seen) -> Signals {
        self.idle_streak = if seen == Seen::Idle { self.idle_streak + 1 } else { 0 };
        Signals {
            working: seen == Seen::Working,
            gone: seen == Seen::Gone,
            unknown: seen == Seen::Unknown,
            silent_idle: self.idle_streak >= 2,
        }
    }
}

fn same_dir(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

pub(crate) fn sole_session_since(rows: &[AgentRow], cwd: &Path, spawned_at_ms: i64) -> Option<String> {
    let cwd = cwd.to_string_lossy();
    let mut matching = rows
        .iter()
        .filter(|r| same_dir(&r.cwd, &cwd) && r.started_at_ms.is_some_and(|at| at > spawned_at_ms));
    let first = matching.next()?;
    if matching.next().is_some() || first.name.is_empty() {
        return None;
    }
    Some(first.name.clone())
}

pub(crate) fn steer_name_after_spawn(cli: &dyn ClaudeCli, cwd: &Path, spawned_at_ms: i64) -> Option<String> {
    let listed = cli.call(&agents_argv()).ok()?;
    sole_session_since(&parse_agents(&listed)?, cwd, spawned_at_ms)
}
