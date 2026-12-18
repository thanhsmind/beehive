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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn board(role: &str, project: Option<&str>) -> Board {
        Board {
            role: role.to_string(),
            project_id: project.map(str::to_string),
            ..Board::default()
        }
    }

    fn inputs() -> RoleInputs {
        RoleInputs::default()
    }

    fn resolve_down(
        inputs: &RoleInputs,
        waggledance_board: impl FnOnce() -> Option<Board>,
    ) -> (SessionRole, Option<Board>) {
        let r = resolve_role(inputs, waggledance_board, || false, || panic!("the bee board was built with Paseo down"));
        (r.role, r.board)
    }

    struct Probes {
        waggledance: Cell<bool>,
        paseo: Cell<bool>,
        bee: Cell<bool>,
    }

    fn resolve_with(inputs: &RoleInputs, waggledance: Option<Board>, paseo_up: bool) -> (RoleResolution, Probes) {
        let probes = Probes { waggledance: Cell::new(false), paseo: Cell::new(false), bee: Cell::new(false) };
        let r = resolve_role(
            inputs,
            || {
                probes.waggledance.set(true);
                waggledance
            },
            || {
                probes.paseo.set(true);
                paseo_up
            },
            || {
                probes.bee.set(true);
                Board { role: "supervisor".into(), project_id: Some("beehive".into()), hub: HUB_BEE.into(), ..Board::default() }
            },
        );
        (r, probes)
    }

    fn mixed_board(own: &str) -> Board {
        let req = |p: &str| BoardRequest {
            project_id: p.into(),
            summary: format!("{p} request"),
            ..BoardRequest::default()
        };
        let ask = |p: &str| BoardAsk {
            project_id: p.into(),
            summary: format!("{p} ask"),
            ..BoardAsk::default()
        };
        Board {
            role: "supervisor".into(),
            project_id: Some(own.into()),
            requests: vec![req("beehive"), req("goglbe-tools"), req("agent-works")],
            asks: vec![ask("beehive"), ask("goglbe-tools"), ask("agent-works")],
            hub: HUB_WAGGLEDANCE.into(),
            ..Board::default()
        }
    }

    #[test]
    fn a_waggledance_supervisor_board_keeps_every_row() {
        let (role, got) = resolve_down(&inputs(), || Some(mixed_board("waggledance")));
        assert_eq!(role, SessionRole::Supervisor);
        let b = got.unwrap();
        assert_eq!(b.requests.len(), 3);
        assert_eq!(b.asks.len(), 3);
    }

    #[test]
    fn a_supervisor_board_for_beehive_resolves_leader_with_no_board() {
        let (role, got) = resolve_down(&inputs(), || Some(mixed_board("beehive")));
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
    }

    #[test]
    fn a_supervisor_board_for_goglbe_tools_resolves_leader_with_no_board() {
        let (role, got) = resolve_down(&inputs(), || Some(mixed_board("goglbe-tools")));
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
    }

    #[test]
    fn config_leader_makes_the_waggledance_project_a_leader() {
        let i = RoleInputs { human_session_role: Some("leader".into()), ..inputs() };
        let (role, got, called) = resolve_counting(&i, Some(mixed_board("waggledance")));
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
        assert!(!called);
    }

    fn resolve_counting(inputs: &RoleInputs, b: Option<Board>) -> (SessionRole, Option<Board>, bool) {
        let called = Cell::new(false);
        let (role, got) = resolve_down(inputs, || {
            called.set(true);
            b
        });
        (role, got, called.get())
    }

    #[test]
    fn worker_marker_decides_without_the_board() {
        let i = RoleInputs { worker_marker: true, ..inputs() };
        let (role, got, called) = resolve_counting(&i, Some(board("supervisor", Some("waggledance"))));
        assert_eq!(role, SessionRole::Worker);
        assert!(got.is_none());
        assert!(!called);
    }

    #[test]
    fn env_leader_decides_without_the_board() {
        let i = RoleInputs { waggledance_role_env: Some("leader".into()), ..inputs() };
        let (role, _, called) = resolve_counting(&i, Some(board("supervisor", Some("waggledance"))));
        assert_eq!(role, SessionRole::Leader);
        assert!(!called);
    }

    #[test]
    fn config_leader_decides_without_the_board() {
        let i = RoleInputs { human_session_role: Some("leader".into()), ..inputs() };
        let (role, _, called) = resolve_counting(&i, Some(board("supervisor", Some("waggledance"))));
        assert_eq!(role, SessionRole::Leader);
        assert!(!called);
    }

    #[test]
    fn worker_marker_wins_over_env_and_config() {
        let i = RoleInputs {
            worker_marker: true,
            waggledance_role_env: Some("leader".into()),
            bee_lead_role_env: Some("leader".into()),
            human_session_role: Some("leader".into()),
        };
        assert_eq!(resolve_counting(&i, None).0, SessionRole::Worker);
    }

    #[test]
    fn a_null_project_id_is_a_leader() {
        let (role, got, called) = resolve_counting(&inputs(), Some(board("supervisor", None)));
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
        assert!(called);
    }

    #[test]
    fn a_board_leader_role_is_a_leader() {
        let (role, _, called) = resolve_counting(&inputs(), Some(board("leader", Some("p"))));
        assert_eq!(role, SessionRole::Leader);
        assert!(called);
    }

    #[test]
    fn a_missing_board_is_a_leader() {
        let (role, got, called) = resolve_counting(&inputs(), None);
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
        assert!(called);
    }

    #[test]
    fn an_unknown_board_role_is_a_leader() {
        let (role, _, _) = resolve_counting(&inputs(), Some(board("other", Some("p"))));
        assert_eq!(role, SessionRole::Leader);
    }

    #[test]
    fn a_config_value_other_than_leader_still_asks_the_board() {
        let i = RoleInputs { human_session_role: Some("supervisor".into()), ..inputs() };
        let (role, _, called) = resolve_counting(&i, Some(board("supervisor", Some("waggledance"))));
        assert_eq!(role, SessionRole::Supervisor);
        assert!(called);
    }

    #[test]
    fn a_supervisor_board_with_a_project_returns_the_board() {
        let (role, got, called) = resolve_counting(&inputs(), Some(board("supervisor", Some("waggledance"))));
        assert_eq!(role, SessionRole::Supervisor);
        assert_eq!(got.unwrap().project_id.as_deref(), Some("waggledance"));
        assert!(called);
    }

    #[test]
    fn a_waggledance_leader_board_with_paseo_up_is_a_leader_without_probing_paseo() {
        let (r, probes) = resolve_with(&inputs(), Some(board("leader", Some("waggledance"))), true);
        assert_eq!(r.role, SessionRole::Leader);
        assert!(r.board.is_none());
        assert_eq!(r.off_reason, None);
        assert!(probes.waggledance.get() && !probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn a_waggledance_board_with_an_unknown_role_with_paseo_up_is_a_leader_without_probing_paseo() {
        let (r, probes) = resolve_with(&inputs(), Some(board("other", Some("waggledance"))), true);
        assert_eq!(r.role, SessionRole::Leader);
        assert_eq!(r.off_reason, None);
        assert!(!probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn a_leader_board_for_another_project_with_paseo_up_still_follows_the_paseo_rule() {
        let (r, probes) = resolve_with(&inputs(), Some(board("leader", Some("beehive"))), true);
        assert_eq!(r.role, SessionRole::Supervisor);
        assert_eq!(r.board.unwrap().hub, HUB_BEE);
        assert!(probes.paseo.get() && probes.bee.get());
    }

    #[test]
    fn a_project_other_than_waggledance_with_paseo_up_is_a_bee_supervisor() {
        let (r, probes) = resolve_with(&inputs(), Some(mixed_board("beehive")), true);
        assert_eq!(r.role, SessionRole::Supervisor);
        assert_eq!(r.board.unwrap().hub, HUB_BEE);
        assert_eq!(r.off_reason, None);
        assert!(probes.paseo.get() && probes.bee.get());
    }

    #[test]
    fn a_project_without_a_waggledance_board_with_paseo_up_is_a_bee_supervisor() {
        let (r, _) = resolve_with(&inputs(), None, true);
        assert_eq!(r.role, SessionRole::Supervisor);
        assert_eq!(r.board.unwrap().hub, HUB_BEE);
    }

    #[test]
    fn paseo_down_is_a_leader_that_names_the_reason() {
        let (r, probes) = resolve_with(&inputs(), None, false);
        assert_eq!(r.role, SessionRole::Leader);
        assert!(r.board.is_none());
        assert_eq!(r.off_reason, Some("Supervisor off: the Paseo daemon is not reachable."));
        assert!(!probes.bee.get());
    }

    #[test]
    fn bee_lead_role_leader_decides_without_any_probe() {
        let i = RoleInputs { bee_lead_role_env: Some(" leader ".into()), ..inputs() };
        let (r, probes) = resolve_with(&i, Some(mixed_board("waggledance")), true);
        assert_eq!(r.role, SessionRole::Leader);
        assert_eq!(r.off_reason, None);
        assert!(!probes.waggledance.get() && !probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn a_leader_opt_out_never_names_the_paseo_reason() {
        let i = RoleInputs { human_session_role: Some("leader".into()), ..inputs() };
        let (r, probes) = resolve_with(&i, None, false);
        assert_eq!(r.role, SessionRole::Leader);
        assert_eq!(r.off_reason, None);
        assert!(!probes.paseo.get());
    }

    #[test]
    fn the_waggledance_project_never_probes_paseo() {
        let (r, probes) = resolve_with(&inputs(), Some(mixed_board("waggledance")), false);
        assert_eq!(r.role, SessionRole::Supervisor);
        assert_eq!(r.board.unwrap().hub, HUB_WAGGLEDANCE);
        assert!(!probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn the_beehive_inputs_that_gave_leader_on_main_give_a_bee_supervisor_with_paseo_up() {
        for project in ["beehive", "goglbe-tools"] {
            let (down, _) = resolve_with(&inputs(), Some(mixed_board(project)), false);
            assert_eq!(down.role, SessionRole::Leader, "{project}");
            let (up, probes) = resolve_with(&inputs(), Some(mixed_board(project)), true);
            assert_eq!(up.role, SessionRole::Supervisor, "{project}");
            let b = up.board.unwrap();
            assert_eq!(b.hub, HUB_BEE, "{project}");
            assert_eq!(b.project_id.as_deref(), Some("beehive"), "{project}");
            assert!(probes.waggledance.get() && probes.paseo.get() && probes.bee.get(), "{project}");
        }
    }

    #[test]
    fn waggledance_role_leader_with_paseo_up_decides_without_any_probe() {
        let i = RoleInputs { waggledance_role_env: Some("leader".into()), ..inputs() };
        let (r, probes) = resolve_with(&i, Some(mixed_board("beehive")), true);
        assert_eq!(r.role, SessionRole::Leader);
        assert_eq!(r.off_reason, None);
        assert!(r.board.is_none());
        assert!(!probes.waggledance.get() && !probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn the_config_opt_out_with_paseo_up_is_a_leader_without_any_probe() {
        let i = RoleInputs { human_session_role: Some("leader".into()), ..inputs() };
        let (r, probes) = resolve_with(&i, Some(mixed_board("beehive")), true);
        assert_eq!(r.role, SessionRole::Leader);
        assert_eq!(r.off_reason, None);
        assert!(r.board.is_none());
        assert!(!probes.waggledance.get() && !probes.paseo.get() && !probes.bee.get());
    }

    #[test]
    fn a_recorded_role_is_kept_on_resume_and_compact() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".bee").join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("w.json"), r#"{"id":"w","role":"worker"}"#).unwrap();
        std::fs::write(dir.join("l.json"), r#"{"id":"l","role":"leader"}"#).unwrap();
        std::fs::write(dir.join("b.json"), r#"{"id":"b","role":"supervisor","hub":"bee"}"#).unwrap();
        for source in ["resume", "compact"] {
            let worker = resolve_for_session(tmp.path(), Some("w"), source);
            assert_eq!(worker.role, SessionRole::Worker);
            let leader = resolve_for_session(tmp.path(), Some("l"), source);
            assert_eq!(leader.role, SessionRole::Leader);
            assert_eq!(leader.off_reason, None);
            let bee = resolve_for_session(tmp.path(), Some("b"), source);
            assert_eq!(bee.role, SessionRole::Supervisor);
            assert_eq!(bee.board.unwrap().hub, HUB_BEE);
        }
    }

    #[test]
    fn the_hub_of_a_record_defaults_to_waggledance() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".bee").join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.json"), r#"{"role":"supervisor","hub":"bee"}"#).unwrap();
        std::fs::write(dir.join("b.json"), r#"{"role":"supervisor"}"#).unwrap();
        assert_eq!(read_hub_for_session(tmp.path(), "a"), HUB_BEE);
        assert_eq!(read_hub_for_session(tmp.path(), "b"), HUB_WAGGLEDANCE);
        assert_eq!(read_hub_for_session(tmp.path(), "none"), HUB_WAGGLEDANCE);
    }

    #[test]
    fn a_full_board_parses() {
        let json = r#"{
            "role": "supervisor",
            "project_id": "beehive",
            "run_id": null,
            "requests": [{"corr": "c1", "run_id": "r1", "project_id": "beehive",
                "summary": "do it", "status": "running", "updated_at": "2026-12-09T00:00:00Z"}],
            "asks": [{"id": "a1", "corr": "c1", "run_id": "r1", "project_id": "beehive",
                "kind": "question", "summary": "which?", "req_id": null,
                "sent_at": "2026-12-09T00:01:00Z",
                "answer_with": "waggledance task c1 reply --text <answer>"}]
        }"#;
        let b: Board = serde_json::from_str(json).unwrap();
        assert_eq!(b.role, "supervisor");
        assert_eq!(b.project_id.as_deref(), Some("beehive"));
        assert_eq!(b.run_id, None);
        assert_eq!(b.requests.len(), 1);
        assert_eq!(b.requests[0].status, "running");
        assert_eq!(b.asks.len(), 1);
        assert_eq!(b.asks[0].req_id, None);
        assert!(b.asks[0].answer_with.starts_with("waggledance task c1"));
    }

    #[test]
    fn a_board_with_null_strings_parses() {
        let json = r#"{"role":"supervisor","project_id":"p","run_id":null,
            "requests":[{"corr":null,"run_id":"r","project_id":null,"summary":"s","status":"working","updated_at":null}],
            "asks":[{"id":null,"corr":null,"kind":"question","summary":"q","req_id":null,"answer_with":null}]}"#;
        let b = parse_board(json.as_bytes()).unwrap();
        assert_eq!(b.requests[0].corr, "");
        assert_eq!(b.requests[0].run_id, "r");
        assert_eq!(b.asks[0].corr, "");
        assert_eq!(b.asks[0].kind, "question");
    }

    #[test]
    fn the_real_captured_board_shape_parses() {
        let json = r#"{"role":"supervisor","project_id":"beehive","run_id":null,"requests":[{"corr":"sup-1","run_id":"run-1","project_id":"waggledance","summary":"x","status":"working","updated_at":"2026-12-09T07:52:42.757786626Z"},{"corr":null,"run_id":"run-2","project_id":"goglbe-tools","summary":"y","status":"working","updated_at":"2026-10-10T09:00:14.604762446Z"}],"asks":[]}"#;
        let b = parse_board(json.as_bytes()).unwrap();
        assert_eq!(b.requests.len(), 2);
        assert_eq!(b.requests[1].corr, "");
    }

    #[test]
    fn a_minimal_board_parses() {
        let b: Board = serde_json::from_str(r#"{"role":"leader"}"#).unwrap();
        assert_eq!(b.role, "leader");
        assert!(b.project_id.is_none());
        assert!(b.requests.is_empty());
        assert!(b.asks.is_empty());
        let partial: Board =
            serde_json::from_str(r#"{"asks":[{"corr":"c"}]}"#).unwrap();
        assert_eq!(partial.asks[0].corr, "c");
    }

    #[test]
    fn a_non_object_board_fails() {
        assert!(parse_board(b"[]").is_none());
        assert!(parse_board(b"null").is_none());
        assert!(parse_board(b"\"x\"").is_none());
        assert!(parse_board(b"{broken").is_none());
        assert!(parse_board(br#"{"role":"leader"}"#).is_some());
    }

    #[test]
    fn a_parsed_board_is_on_the_waggledance_hub_whatever_its_json_says() {
        for json in [r#"{"role":"leader"}"#, r#"{"role":"supervisor","hub":"bee"}"#, r#"{"hub":null}"#] {
            assert_eq!(parse_board(json.as_bytes()).unwrap().hub, HUB_WAGGLEDANCE, "{json}");
        }
    }

    #[test]
    fn role_strings_round_trip() {
        for r in [SessionRole::Worker, SessionRole::Leader, SessionRole::Supervisor] {
            assert_eq!(SessionRole::from_record_str(r.as_str()), Some(r));
        }
        assert_eq!(SessionRole::from_record_str("boss"), None);
    }

    #[test]
    fn the_session_record_role_is_read() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".bee").join("sessions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("s1.json"), r#"{"role":"supervisor"}"#).unwrap();
        std::fs::write(dir.join("s2.json"), r#"{"id":"s2"}"#).unwrap();
        assert_eq!(read_role_for_session(tmp.path(), "s1"), Some(SessionRole::Supervisor));
        assert_eq!(read_role_for_session(tmp.path(), "s2"), None);
        assert_eq!(read_role_for_session(tmp.path(), "nope"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_hung_board_command_is_killed_at_the_timeout() {
        let mut cmd = Command::new("sleep");
        cmd.arg("30");
        let start = Instant::now();
        assert!(run_with_timeout(cmd, Duration::from_millis(200)).is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_board_command_reads_as_none() {
        let cmd = Command::new("false");
        assert!(run_with_timeout(cmd, Duration::from_secs(2)).is_none());
    }

    #[cfg(unix)]
    struct FakeBoard {
        _env_lock: std::sync::MutexGuard<'static, ()>,
        _cwd_lock: std::sync::MutexGuard<'static, ()>,
        _bin: tempfile::TempDir,
        project: tempfile::TempDir,
        argv_file: std::path::PathBuf,
        search: std::ffi::OsString,
        prior_agent: Option<std::ffi::OsString>,
    }

    #[cfg(unix)]
    impl FakeBoard {
        fn install(body: &str, agent: Option<&str>) -> Self {
            use std::os::unix::fs::PermissionsExt;
            let cwd_lock = crate::verbs::drivers::TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let env_lock = crate::hooks::herding_env_lock();
            let bin = tempfile::tempdir().unwrap();
            let project = tempfile::tempdir().unwrap();
            let argv_file = bin.path().join("argv.txt");
            let script = format!(
                "#!/bin/sh\ncase \" $* \" in *\" {} \"*) for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}';; esac\n{}\n",
                project.path().display(),
                argv_file.display(),
                body
            );
            let exe = bin.path().join("waggledance");
            std::fs::write(&exe, script).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
            let prior_path = std::env::var_os("PATH");
            let prior_agent = std::env::var_os("PASEO_AGENT_ID");
            let mut dirs = vec![bin.path().to_path_buf()];
            if let Some(p) = &prior_path {
                dirs.extend(std::env::split_paths(p));
            }
            let search = std::env::join_paths(dirs).unwrap();
            unsafe {
                match agent {
                    Some(a) => std::env::set_var("PASEO_AGENT_ID", a),
                    None => std::env::remove_var("PASEO_AGENT_ID"),
                }
            }
            Self { _env_lock: env_lock, _cwd_lock: cwd_lock, _bin: bin, project, argv_file, search, prior_agent }
        }

        fn root(&self) -> &Path {
            self.project.path()
        }

        fn resolve(&self) -> (SessionRole, Option<Board>) {
            resolve_down(&RoleInputs::default(), || self.fetch())
        }

        fn fetch(&self) -> Option<Board> {
            let binary = crate::hooks::write_guard::waggledance_binary_for_root_in(self.root(), &self.search)?;
            fetch_board_from(binary, self.root())
        }

        fn argv(&self) -> Vec<String> {
            std::fs::read_to_string(&self.argv_file)
                .unwrap()
                .lines()
                .map(str::to_string)
                .collect()
        }
    }

    #[cfg(unix)]
    impl Drop for FakeBoard {
        fn drop(&mut self) {
            unsafe {
                match &self.prior_agent {
                    Some(v) => std::env::set_var("PASEO_AGENT_ID", v),
                    None => std::env::remove_var("PASEO_AGENT_ID"),
                }
            }
        }
    }

    #[cfg(unix)]
    const SUPERVISOR_BOARD: &str = r#"echo '{"role":"supervisor","project_id":"waggledance","run_id":null,"requests":[{"corr":"c1","run_id":"r1","project_id":"beehive","summary":"do it","status":"running","updated_at":"2026-12-09T00:00:00Z"}],"asks":[]}'"#;

    const REAL_SHAPED_BOARD: &str = r#"{"role":"supervisor","project_id":"waggledance","run_id":null,"requests":[{"corr":"sup-20261209-8aa6-wd-rest","run_id":"run-2813cfcc61e6ad61","project_id":"waggledance","summary":"Finish the open items","status":"working","updated_at":"2026-12-09T07:52:42.757786626Z"},{"corr":null,"run_id":"run-8cf749c6b2bdc882","project_id":"goglbe-tools","summary":"Close the approved lanes","status":"working","updated_at":"2026-10-10T09:00:14.604762446Z"}],"asks":[{"id":"q-142","corr":"t-cff974","run_id":"run-fae4f895f8b5177a","project_id":"agent-works","kind":"question","summary":"Which path should the guard allow","req_id":null,"sent_at":"2026-11-17T05:53:49.960240153Z","answer_with":"waggledance task t-cff974 reply --text \"<answer>\""}]}"#;

    fn assert_real_shaped(b: &Board) {
        assert_eq!(b.role, "supervisor");
        assert_eq!(b.project_id.as_deref(), Some("waggledance"));
        assert_eq!(b.run_id, None);
        assert_eq!(b.requests.len(), 2);
        assert_eq!(b.requests[0].corr, "sup-20261209-8aa6-wd-rest");
        assert_eq!(b.requests[1].corr, "");
        assert_eq!(b.requests[1].run_id, "run-8cf749c6b2bdc882");
        assert_eq!(b.asks.len(), 1);
        assert_eq!(b.asks[0].id, "q-142");
        assert_eq!(b.asks[0].corr, "t-cff974");
        assert_eq!(b.asks[0].req_id, None);
        assert_eq!(b.asks[0].answer_with, r#"waggledance task t-cff974 reply --text "<answer>""#);
    }

    #[test]
    fn a_real_shaped_board_with_null_corr_and_req_id_parses() {
        assert_real_shaped(&parse_board(REAL_SHAPED_BOARD.as_bytes()).unwrap());
    }

    #[test]
    fn a_real_shaped_supervisor_board_resolves_supervisor_with_every_row() {
        let (role, got) = resolve_down(&RoleInputs::default(), || parse_board(REAL_SHAPED_BOARD.as_bytes()));
        assert_eq!(role, SessionRole::Supervisor);
        let b = got.unwrap();
        assert_eq!(b.project_id.as_deref(), Some("waggledance"));
        assert_eq!(b.requests.len(), 2);
        assert_eq!(b.asks.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_waggledance_printing_the_real_shaped_board_resolves_supervisor() {
        let fake = FakeBoard::install(&format!("cat <<'JSON'\n{REAL_SHAPED_BOARD}\nJSON"), None);
        let (role, got) = fake.resolve();
        assert_eq!(role, SessionRole::Supervisor);
        let b = got.unwrap();
        assert_eq!(b.requests.len(), 2);
        assert_eq!(b.asks.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_board_that_sleeps_past_the_timeout_resolves_leader_in_time() {
        let fake = FakeBoard::install("sleep 10", None);
        let start = Instant::now();
        let (role, got) = fake.resolve();
        let took = start.elapsed();
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
        assert!(took >= Duration::from_millis(2900), "returned before the timeout: {took:?}");
        assert!(took < Duration::from_secs(4), "took {took:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_board_that_exits_non_zero_resolves_leader() {
        let fake = FakeBoard::install(&format!("{SUPERVISOR_BOARD}\nexit 3"), None);
        let (role, got) = fake.resolve();
        assert_eq!(role, SessionRole::Leader);
        assert!(got.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_supervisor_board_with_a_project_resolves_supervisor() {
        let fake = FakeBoard::install(SUPERVISOR_BOARD, None);
        let (role, got) = fake.resolve();
        assert_eq!(role, SessionRole::Supervisor);
        let b = got.unwrap();
        assert_eq!(b.project_id.as_deref(), Some("waggledance"));
        assert_eq!(b.requests.len(), 1);
        assert_eq!(b.requests[0].corr, "c1");
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_supervisor_board_with_a_null_project_resolves_leader() {
        let fake = FakeBoard::install(r#"echo '{"role":"supervisor","project_id":null}'"#, None);
        assert_eq!(fake.resolve(), (SessionRole::Leader, None));
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_leader_board_resolves_leader() {
        let fake = FakeBoard::install(r#"echo '{"role":"leader","project_id":"beehive","run_id":"r9"}'"#, None);
        assert_eq!(fake.resolve(), (SessionRole::Leader, None));
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_board_that_prints_bad_json_resolves_leader() {
        let fake = FakeBoard::install("echo 'usage: waggledance <verb>'", None);
        assert_eq!(fake.resolve(), (SessionRole::Leader, None));
    }

    #[cfg(unix)]
    #[test]
    fn the_board_argv_carries_cwd_and_no_agent_id_without_paseo() {
        let fake = FakeBoard::install(SUPERVISOR_BOARD, None);
        fake.resolve();
        let root = fake.root().to_string_lossy().to_string();
        assert_eq!(fake.argv(), vec!["board", "--json", "--cwd", root.as_str()]);
    }

    #[cfg(unix)]
    #[test]
    fn the_board_argv_carries_the_paseo_agent_id_when_set() {
        let fake = FakeBoard::install(SUPERVISOR_BOARD, Some("agent-42"));
        fake.resolve();
        let root = fake.root().to_string_lossy().to_string();
        assert_eq!(
            fake.argv(),
            vec!["board", "--json", "--cwd", root.as_str(), "--agent-id", "agent-42"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_blank_paseo_agent_id_is_left_out_of_the_argv() {
        let fake = FakeBoard::install(SUPERVISOR_BOARD, Some("  "));
        fake.resolve();
        assert!(!fake.argv().iter().any(|a| a == "--agent-id"));
    }

    #[cfg(unix)]
    #[test]
    fn no_waggledance_on_path_resolves_leader() {
        let mut fake = FakeBoard::install(SUPERVISOR_BOARD, None);
        let empty = tempfile::tempdir().unwrap();
        fake.search = empty.path().as_os_str().to_owned();
        assert_eq!(fake.resolve(), (SessionRole::Leader, None));
    }
    #[cfg(unix)]
    #[test]
    fn paseo_up_with_paseo_agent_id_unset_is_a_bee_supervisor() {
        let fake = FakeBoard::install(r#"echo '{"role":"leader","project_id":"beehive","run_id":null}'"#, None);
        let r = resolve_role(
            &RoleInputs::default(),
            || fake.fetch(),
            || true,
            || Board { role: "supervisor".into(), project_id: Some("beehive".into()), hub: HUB_BEE.into(), ..Board::default() },
        );
        assert_eq!(r.role, SessionRole::Supervisor);
        assert_eq!(r.board.unwrap().hub, HUB_BEE);
        assert_eq!(r.off_reason, None);
        assert!(!fake.argv().iter().any(|a| a == "--agent-id"));
    }
}
