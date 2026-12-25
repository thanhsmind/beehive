use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BOARD_TIMEOUT: Duration = Duration::from_secs(3);
const WAGGLEDANCE_PROJECT: &str = "waggledance";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionRole {
    Worker,
    Leader,
    Supervisor,
}

impl SessionRole {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            SessionRole::Worker => "worker",
            SessionRole::Leader => "leader",
            SessionRole::Supervisor => "supervisor",
        }
    }

    pub(crate) fn from_record_str(s: &str) -> Option<SessionRole> {
        match s.trim() {
            "worker" => Some(SessionRole::Worker),
            "leader" => Some(SessionRole::Leader),
            "supervisor" => Some(SessionRole::Supervisor),
            _ => None,
        }
    }
}

fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Board {
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) role: String,
    pub(crate) project_id: Option<String>,
    pub(crate) run_id: Option<String>,
    pub(crate) requests: Vec<BoardRequest>,
    pub(crate) asks: Vec<BoardAsk>,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) hub: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct BoardRequest {
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) corr: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) run_id: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) project_id: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) summary: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) status: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) updated_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct BoardAsk {
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) id: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) corr: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) run_id: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) project_id: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) kind: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) summary: String,
    pub(crate) req_id: Option<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) sent_at: String,
    #[serde(deserialize_with = "null_as_default")]
    pub(crate) answer_with: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RoleInputs {
    pub(crate) worker_marker: bool,
    pub(crate) waggledance_role_env: Option<String>,
    pub(crate) bee_lead_role_env: Option<String>,
    pub(crate) human_session_role: Option<String>,
}

pub(crate) const HUB_BEE: &str = "bee";
pub(crate) const HUB_WAGGLEDANCE: &str = "waggledance";
pub(crate) const SUPERVISOR_OFF_LINE: &str = "Supervisor off: the Paseo daemon is not reachable.";

#[derive(Debug)]
pub(crate) struct RoleResolution {
    pub(crate) role: SessionRole,
    pub(crate) board: Option<Board>,
    pub(crate) off_reason: Option<&'static str>,
}

impl RoleResolution {
    fn plain(role: SessionRole) -> RoleResolution {
        RoleResolution { role, board: None, off_reason: None }
    }
}

fn is_leader(value: &Option<String>) -> bool {
    value.as_deref().map(str::trim) == Some("leader")
}

pub(crate) fn resolve_role(
    inputs: &RoleInputs,
    waggledance_board: impl FnOnce() -> Option<Board>,
    paseo_up: impl FnOnce() -> bool,
    bee_board: impl FnOnce() -> Board,
) -> RoleResolution {
    if inputs.worker_marker {
        return RoleResolution::plain(SessionRole::Worker);
    }
    if is_leader(&inputs.waggledance_role_env)
        || is_leader(&inputs.bee_lead_role_env)
        || is_leader(&inputs.human_session_role)
    {
        return RoleResolution::plain(SessionRole::Leader);
    }
    match waggledance_board() {
        Some(b) if b.project_id.as_deref() == Some(WAGGLEDANCE_PROJECT) => {
            return if b.role == "supervisor" {
                RoleResolution { role: SessionRole::Supervisor, board: Some(b), off_reason: None }
            } else {
                RoleResolution::plain(SessionRole::Leader)
            };
        }
        _ => {}
    }
    if paseo_up() {
        RoleResolution { role: SessionRole::Supervisor, board: Some(bee_board()), off_reason: None }
    } else {
        RoleResolution { role: SessionRole::Leader, board: None, off_reason: Some(SUPERVISOR_OFF_LINE) }
    }
}

pub(crate) fn resolve_for_session(control_root: &Path, session_id: Option<&str>, source: &str) -> RoleResolution {
    if matches!(source, "resume" | "compact")
        && let Some(sid) = session_id
        && let Some(kept) = recorded_resolution(control_root, sid)
    {
        return kept;
    }
    let inputs = RoleInputs {
        worker_marker: crate::hooks::herding_worker_marker_set(),
        waggledance_role_env: std::env::var("WAGGLEDANCE_ROLE").ok(),
        bee_lead_role_env: std::env::var("BEE_LEAD_ROLE").ok(),
        human_session_role: crate::hooks::compaction::read_config_failopen(control_root)
            .get("human_session_role")
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    resolve_role(
        &inputs,
        || fetch_board(control_root),
        crate::herding::paseo::daemon_reachable,
        || crate::verbs::lead_group::board_for_root(control_root),
    )
}

fn recorded_resolution(control_root: &Path, session_id: &str) -> Option<RoleResolution> {
    let role = read_role_for_session(control_root, session_id)?;
    if role != SessionRole::Supervisor {
        return Some(RoleResolution::plain(role));
    }
    let board = if read_hub_for_session(control_root, session_id) == HUB_BEE {
        crate::verbs::lead_group::board_for_root(control_root)
    } else {
        fetch_board(control_root)?
    };
    Some(RoleResolution { role, board: Some(board), off_reason: None })
}

pub(crate) fn read_role_for_session(control_root: &Path, session_id: &str) -> Option<SessionRole> {
    let record = crate::hooks::compaction::read_session_record(control_root, session_id)?;
    SessionRole::from_record_str(record.get("role")?.as_str()?)
}

pub(crate) fn read_hub_for_session(control_root: &Path, session_id: &str) -> String {
    crate::hooks::compaction::read_session_record(control_root, session_id)
        .and_then(|record| record.get("hub").and_then(Value::as_str).map(str::to_string))
        .filter(|hub| hub == HUB_BEE)
        .unwrap_or_else(|| HUB_WAGGLEDANCE.to_string())
}

fn fetch_board(control_root: &Path) -> Option<Board> {
    let binary = crate::hooks::write_guard::waggledance_binary_for_root(control_root)?;
    fetch_board_from(binary, control_root)
}

fn fetch_board_from(binary: std::path::PathBuf, control_root: &Path) -> Option<Board> {
    let mut cmd = Command::new(binary);
    cmd.args(["board", "--json", "--cwd"]).arg(control_root);
    if let Some(agent) = std::env::var("PASEO_AGENT_ID").ok().filter(|v| !v.trim().is_empty()) {
        cmd.arg("--agent-id").arg(agent);
    }
    let bytes = run_with_timeout(cmd, BOARD_TIMEOUT)?;
    parse_board(&bytes)
}

fn parse_board(bytes: &[u8]) -> Option<Board> {
    match serde_json::from_slice::<Value>(bytes).ok()? {
        value @ Value::Object(_) => {
            let mut board: Board = serde_json::from_value(value).ok()?;
            board.hub = HUB_WAGGLEDANCE.to_string();
            Some(board)
        }
        _ => None,
    }
}

fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Option<Vec<u8>> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let read = stdout.read_to_end(&mut buf).map(|_| buf);
        let _ = tx.send(read);
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    let left = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(200));
    rx.recv_timeout(left).ok()?.ok()
}
