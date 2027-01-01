use crate::fsutil::write_json_atomic;
use crate::herding::claude_session::{cut_title, leader_name};
use crate::herding::paseo::{self, PaseoCli, PaseoSpec, PaseoState};
use crate::hooks::session_role::{Board, BoardAsk, BoardRequest};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const REQUEST_SCHEMA: &str = "bee-lead-request/1";
pub const MAIL_SCHEMA: &str = "bee-lead-mail/1";
const MAIL_KINDS: [&str; 2] = ["question", "result"];
const NOTE_LINE_MAX: usize = 120;
const PASEO_TIMEOUT_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verb {
    Dispatch,
    Mail,
    Board,
    Task,
}

impl Verb {
    fn name(self) -> &'static str {
        match self {
            Verb::Dispatch => "lead dispatch",
            Verb::Mail => "lead mail",
            Verb::Board => "lead board",
            Verb::Task => "lead task",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Opts {
    verb: Verb,
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

fn parse(args: &[OsString]) -> Option<Opts> {
    if args.first()?.to_str()? != "lead" {
        return None;
    }
    let (verb, flag_names, value_names): (Verb, &[&str], &[&str]) = match args.get(1)?.to_str()? {
        "dispatch" => (Verb::Dispatch, &["steer"], &["request-id", "task", "task-file", "follow-up-of"]),
        "mail" => (Verb::Mail, &[], &["kind", "text", "body-file", "corr"]),
        "board" => (Verb::Board, &["json"], &[]),
        "task" => (Verb::Task, &[], &["text", "id"]),
        _ => return None,
    };
    let mut rest = &args[2..];
    let mut opts = Opts { verb, values: BTreeMap::new(), flags: BTreeSet::new() };
    if verb == Verb::Task {
        for key in ["corr", "action"] {
            if let Some(word) = rest.first().and_then(|a| a.to_str()).filter(|a| !a.starts_with("--")) {
                opts.values.insert(key.to_string(), word.to_string());
                rest = &rest[1..];
            }
        }
    }
    let mut i = 0;
    while i < rest.len() {
        let name = rest[i].to_str()?.strip_prefix("--")?;
        if flag_names.contains(&name) {
            opts.flags.insert(name.to_string());
        } else if value_names.contains(&name) {
            i += 1;
            opts.values.insert(name.to_string(), rest.get(i)?.to_str()?.to_string());
        } else {
            return None;
        }
        i += 1;
    }
    Some(opts)
}

pub(crate) fn lead_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("lead")
}

fn file_id(id: &str) -> String {
    if cfg!(windows) {
        id.replace('%', "%25").replace(':', "%3A")
    } else {
        id.to_string()
    }
}

pub(crate) fn request_path(root: &Path, id: &str) -> PathBuf {
    lead_dir(root).join("requests").join(format!("{}.json", file_id(id)))
}

pub(crate) fn mail_dir(root: &Path, corr: &str) -> PathBuf {
    lead_dir(root).join("mail").join(file_id(corr))
}

pub(crate) fn read_row(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn slug(label: &str, value: &str) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty() || !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!(
            "{label} {value:?} is not a plain id (letters, digits, - and _ only). FIX: pass a short id such as c1."
        ));
    }
    Ok(v.to_string())
}

fn non_blank(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn lead_setting(cfg: &Value, key: &str, default: Option<&str>) -> Option<String> {
    let set = cfg.get("lead").and_then(|l| l.get(key)).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    match set {
        Some(s) if s.eq_ignore_ascii_case("none") => None,
        Some(s) => Some(s.to_string()),
        None => default.map(String::from),
    }
}

fn lead_spec(cfg: &Value) -> PaseoSpec {
    PaseoSpec {
        provider: lead_setting(cfg, "provider", Some("claude")).unwrap_or_else(|| "claude".to_string()),
        model: lead_setting(cfg, "model", None),
        thinking: lead_setting(cfg, "thinking", None),
        mode: lead_setting(cfg, "mode", Some("bypassPermissions")),
        isolated_config: false,
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    line.chars().take(NOTE_LINE_MAX).collect()
}

fn leader_prompt(corr: &str, task: &str) -> String {
    format!(
        "You are the leader for request {corr} of this project. Read .bee/LEADER.md first. Ask the owner with `.bee/bin/bee lead mail --kind question --text <text>` and report with `.bee/bin/bee lead mail --kind result --text <text>`; never wait for the owner in this chat.\n\n{task}\n"
    )
}

static SEND_SEQ: AtomicU64 = AtomicU64::new(0);

fn send_text(cli: &dyn PaseoCli, agent: &str, text: &str) -> Result<(), String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    let seq = SEND_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("bee-lead-{}-{nanos}-{seq}.md", std::process::id()));
    std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    let result = cli.call(&paseo::send_queued_file_argv(agent, &path.to_string_lossy()));
    let _ = std::fs::remove_file(&path);
    result.map(|_| ())
}

pub(crate) struct Ctx<'a> {
    pub root: &'a Path,
    pub cfg: &'a Value,
    pub cli: &'a dyn PaseoCli,
    pub reachable: bool,
    pub supervisor: Option<String>,
    pub corr_env: Option<String>,
    pub ts: &'a str,
}

fn task_text(values: &BTreeMap<String, String>) -> Result<String, String> {
    let text = match (values.get("task"), values.get("task-file")) {
        (Some(_), Some(_)) => return Err("pass --task or --task-file, not both. FIX: keep one.".to_string()),
        (Some(t), None) => t.clone(),
        (None, Some(f)) => std::fs::read_to_string(f).map_err(|e| format!("cannot read --task-file {f}: {e}. FIX: pass a readable file."))?,
        (None, None) => return Err("no task. FIX: pass --task <text> or --task-file <file>.".to_string()),
    };
    if text.trim().is_empty() {
        return Err("the task is empty. FIX: pass a task with text in it.".to_string());
    }
    Ok(text)
}

fn dispatch(ctx: &Ctx, values: &BTreeMap<String, String>, steer: bool) -> Result<Value, String> {
    let task = task_text(values)?;
    match values.get("follow-up-of") {
        Some(parent) => follow_up(ctx, &slug("--follow-up-of", parent)?, &task, steer),
        None if steer => Err("--steer needs --follow-up-of. FIX: name the request whose leader to steer.".to_string()),
        None => {
            let id = values.get("request-id").ok_or("--request-id is required. FIX: pass --request-id <id>, for example c1.")?;
            open_leader(ctx, &slug("--request-id", id)?, &task)
        }
    }
}

fn open_leader(ctx: &Ctx, corr: &str, task: &str) -> Result<Value, String> {
    let path = request_path(ctx.root, corr);
    if let Some(stored) = read_row(&path) {
        return Ok(stored);
    }
    if !ctx.reachable {
        return Err("the Paseo daemon is not reachable, so no leader can open. FIX: start Paseo, then run the same command again.".to_string());
    }
    let spec = lead_spec(ctx.cfg);
    let mut env = vec![("BEE_LEAD_ROLE".to_string(), "leader".to_string()), ("BEE_LEAD_CORR".to_string(), corr.to_string())];
    if let Some(sup) = &ctx.supervisor {
        env.push(("BEE_LEAD_SUPERVISOR".to_string(), sup.clone()));
    }
    let argv = paseo::run_argv(&spec, corr, &ctx.root.to_string_lossy(), &env, &leader_prompt(corr, task), "leader", None, None, &leader_name(ctx.root, &cut_title(&first_line(task))));
    let stdout = ctx
        .cli
        .call_as_caller(&argv)
        .map_err(|e| format!("paseo run failed: {}. FIX: check that Paseo runs, then run the same command again.", e.trim()))?;
    let agent_id = paseo::parse_run_agent_id(&stdout)
        .map_err(|e| format!("paseo run gave no agent id ({e}). FIX: run `paseo ls`, stop any leader labelled bee_job={corr}, then dispatch again."))?;
    let row = json!({
        "schema": REQUEST_SCHEMA,
        "corr": corr,
        "agent_id": agent_id,
        "task_head": first_line(task),
        "supervisor": ctx.supervisor,
        "provider": spec.provider,
        "model": spec.model,
        "mode": spec.mode,
        "thinking": spec.thinking,
        "created_at": ctx.ts,
    });
    write_json_atomic(&path, &row).map_err(|e| {
        format!("the leader {agent_id} is open but {} was not written: {e}. FIX: record the agent id by hand or stop the leader, then dispatch again.", path.display())
    })?;
    Ok(row)
}

fn next_follow_up(root: &Path, parent: &str) -> u32 {
    let prefix = file_id(&format!("{parent}:r"));
    let dir = lead_dir(root).join("requests");
    let taken = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix(&prefix)?.strip_suffix(".json")?.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(1);
    taken + 1
}

fn follow_up(ctx: &Ctx, parent: &str, task: &str, steer: bool) -> Result<Value, String> {
    let stored = read_row(&request_path(ctx.root, parent))
        .ok_or_else(|| format!("no request {parent} in this project. FIX: run `.bee/bin/bee lead dispatch --request-id {parent} --task <text>` first."))?;
    let agent_id = stored
        .get("agent_id")
        .and_then(Value::as_str)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| format!("request {parent} holds no agent id. FIX: dispatch a new request."))?
        .to_string();
    if !ctx.reachable {
        return Err("the Paseo daemon is not reachable, so nothing reaches the leader. FIX: start Paseo, then run the same command again.".to_string());
    }
    let id = format!("{parent}:r{}", next_follow_up(ctx.root, parent));
    let text = if steer { format!("[bee steer]\n{task}") } else { task.to_string() };
    send_text(ctx.cli, &agent_id, &text).map_err(|e| {
        format!("paseo send to {agent_id} failed: {}. FIX: the leader may be gone; open a new one with `.bee/bin/bee lead dispatch --request-id <new id>`.", e.trim())
    })?;
    let row = json!({
        "schema": REQUEST_SCHEMA,
        "corr": id,
        "parent": parent,
        "agent_id": agent_id,
        "steer": steer,
        "created_at": ctx.ts,
    });
    let path = request_path(ctx.root, &id);
    write_json_atomic(&path, &row).map_err(|e| format!("the task reached the leader but {} was not written: {e}.", path.display()))?;
    Ok(row)
}

fn mail(ctx: &Ctx, values: &BTreeMap<String, String>) -> Result<Value, String> {
    let kind = values.get("kind").map(String::as_str).unwrap_or_default();
    if !MAIL_KINDS.contains(&kind) {
        return Err(format!("--kind {kind:?} is not question or result. FIX: pass --kind question or --kind result."));
    }
    let corr = non_blank(values.get("corr").cloned())
        .or_else(|| ctx.corr_env.clone())
        .ok_or("no request id. FIX: pass --corr <id>, or run this from a leader that bee opened (it sets BEE_LEAD_CORR).")?;
    let corr = slug("--corr", &corr)?;
    let text = match (values.get("text"), values.get("body-file")) {
        (Some(_), Some(_)) => return Err("pass --text or --body-file, not both. FIX: keep one.".to_string()),
        (Some(t), None) => t.clone(),
        (None, Some(f)) => std::fs::read_to_string(f).map_err(|e| format!("cannot read --body-file {f}: {e}. FIX: pass a readable file."))?,
        (None, None) => return Err("no message. FIX: pass --text <text> or --body-file <file>.".to_string()),
    };
    if text.trim().is_empty() {
        return Err("the message is empty. FIX: pass text.".to_string());
    }
    let dir = mail_dir(ctx.root, &corr);
    let seq = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().split('-').next()?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let path = dir.join(format!("{seq:03}-{kind}.json"));
    let row = json!({"schema": MAIL_SCHEMA, "corr": corr, "seq": seq, "kind": kind, "text": text, "at": ctx.ts});
    write_json_atomic(&path, &row).map_err(|e| format!("cannot write {}: {e}. FIX: check the disk and run it again.", path.display()))?;
    let supervisor = read_row(&request_path(ctx.root, &corr))
        .and_then(|r| r.get("supervisor").and_then(Value::as_str).map(String::from))
        .filter(|s| !s.is_empty());
    let mut out = json!({"corr": corr, "seq": seq, "kind": kind, "path": path.to_string_lossy(), "notified": false});
    if let Some(agent) = supervisor {
        let note = format!("[bee lead] {corr} {kind}: {}", first_line(&text));
        match send_text(ctx.cli, &agent, &note) {
            Ok(()) => out["notified"] = json!(true),
            Err(e) => out["note_error"] = json!(e.trim()),
        }
    }
    Ok(out)
}

fn answered_path(root: &Path, id: &str) -> PathBuf {
    lead_dir(root).join("answered").join(format!("{}.json", file_id(id)))
}

fn accept_id(corr: &str) -> String {
    format!("accept-{corr}")
}

fn primary_requests(root: &Path) -> Vec<Value> {
    let mut rows: Vec<Value> = std::fs::read_dir(lead_dir(root).join("requests"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| read_row(&e.path()))
        .filter(|r| r.get("parent").is_none() && r.get("corr").and_then(Value::as_str).is_some_and(|c| !c.is_empty()))
        .collect();
    rows.sort_by_key(|r| (str_field(r, "created_at"), str_field(r, "corr")));
    rows
}

fn str_field(row: &Value, key: &str) -> String {
    row.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn mail_rows(root: &Path, corr: &str) -> Vec<Value> {
    let mut rows: Vec<Value> = std::fs::read_dir(mail_dir(root, corr)).into_iter().flatten().flatten().filter_map(|e| read_row(&e.path())).collect();
    rows.sort_by_key(|r| r.get("seq").and_then(Value::as_u64).unwrap_or_default());
    rows
}

fn mail_asks(root: &Path, corr: &str, project: &str) -> Vec<BoardAsk> {
    mail_rows(root, corr)
        .iter()
        .filter_map(|row| {
            let kind = str_field(row, "kind");
            let seq = row.get("seq").and_then(Value::as_u64)?;
            let id = format!("m-{corr}-{seq}");
            if !MAIL_KINDS.contains(&kind.as_str()) || answered_path(root, &id).exists() {
                return None;
            }
            let answer_with = if kind == "question" {
                format!(".bee/bin/bee lead task {corr} reply --text <answer> | .bee/bin/bee lead task {corr} dismiss --id {id}")
            } else {
                format!(".bee/bin/bee lead task {corr} accept | .bee/bin/bee lead task {corr} redo --text <what to change> | .bee/bin/bee lead task {corr} dismiss --id {id}")
            };
            Some(BoardAsk {
                id,
                corr: corr.to_string(),
                project_id: project.to_string(),
                kind,
                summary: first_line(&str_field(row, "text")),
                sent_at: str_field(row, "at"),
                answer_with,
                ..BoardAsk::default()
            })
        })
        .collect()
}

pub(crate) fn open_ask_count(root: &Path) -> usize {
    primary_requests(root)
        .iter()
        .map(|r| str_field(r, "corr"))
        .filter(|corr| !answered_path(root, &accept_id(corr)).exists())
        .map(|corr| mail_asks(root, &corr, "").len())
        .sum()
}

struct LeaderView {
    state: PaseoState,
    updated_at: Option<String>,
    permissions: Vec<(String, String)>,
}

fn inspect_leader(cli: &dyn PaseoCli, agent: &str) -> Result<LeaderView, String> {
    let out = cli.call(&paseo::inspect_argv(agent))?;
    let info = paseo::parse_inspect_full(&out).ok_or_else(|| format!("paseo inspect {agent} gave no state"))?;
    let state = info.state.ok_or_else(|| format!("paseo inspect {agent} gave no state"))?;
    Ok(LeaderView { state, updated_at: info.updated_at, permissions: paseo::parse_pending_permissions(&out) })
}

fn status_word(view: &Result<LeaderView, String>) -> &'static str {
    match view.as_ref().map(|v| v.state) {
        Ok(PaseoState::Working) => "working",
        Ok(PaseoState::Blocked) => "blocked",
        Ok(PaseoState::Idle) => "idle",
        Ok(PaseoState::Dead) | Err(_) => "gone",
    }
}

fn board(ctx: &Ctx) -> Board {
    let project = ctx.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut requests = Vec::new();
    let mut asks = Vec::new();
    for row in primary_requests(ctx.root) {
        let corr = str_field(&row, "corr");
        let mail = mail_rows(ctx.root, &corr);
        let latest = mail.last();
        let mut request = BoardRequest {
            corr: corr.clone(),
            project_id: project.clone(),
            summary: str_field(&row, "task_head"),
            updated_at: latest.map(|m| str_field(m, "at")).unwrap_or_else(|| str_field(&row, "created_at")),
            ..BoardRequest::default()
        };
        if answered_path(ctx.root, &accept_id(&corr)).exists() {
            continue;
        }
        asks.extend(mail_asks(ctx.root, &corr, &project));
        let agent = str_field(&row, "agent_id");
        if !ctx.reachable || agent.is_empty() {
            request.status = "unknown".to_string();
            requests.push(request);
            continue;
        }
        let view = inspect_leader(ctx.cli, &agent);
        request.status = status_word(&view).to_string();
        if let Ok(v) = view {
            if let Some(at) = &v.updated_at {
                request.updated_at.clone_from(at);
            }
            let live_permissions = if v.state == PaseoState::Dead { Vec::new() } else { v.permissions };
            for (req_id, tool) in live_permissions {
                let id = format!("p-{req_id}");
                if answered_path(ctx.root, &id).exists() {
                    continue;
                }
                let what = if tool.is_empty() { String::new() } else { format!(": {tool}") };
                asks.push(BoardAsk {
                    answer_with: format!(".bee/bin/bee lead task {corr} allow --id {req_id} | .bee/bin/bee lead task {corr} deny --id {req_id}"),
                    id,
                    corr: corr.clone(),
                    project_id: project.clone(),
                    kind: "permission".to_string(),
                    summary: format!("permission request {req_id}{what}"),
                    req_id: Some(req_id),
                    sent_at: v.updated_at.clone().unwrap_or_default(),
                    ..BoardAsk::default()
                });
            }
        }
        requests.push(request);
    }
    Board {
        role: "supervisor".to_string(),
        project_id: Some(project),
        requests,
        asks,
        hub: "bee".to_string(),
        ..Board::default()
    }
}

pub(crate) fn board_for_root(root: &Path) -> Board {
    with_ctx(root, true, board)
}

fn mark_answered(ctx: &Ctx, id: &str, corr: &str, action: &str) -> Result<(), String> {
    let path = answered_path(ctx.root, id);
    write_json_atomic(&path, &json!({"ask": id, "corr": corr, "action": action, "at": ctx.ts}))
        .map_err(|e| format!("the answer went out but {} was not written: {e}. FIX: run `.bee/bin/bee lead board`; if the ask is still listed, answer it again.", path.display()))
}

fn answer_open(ctx: &Ctx, corr: &str, kind: &str, action: &str) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    for ask in mail_asks(ctx.root, corr, "").into_iter().filter(|a| a.kind == kind) {
        mark_answered(ctx, &ask.id, corr, action)?;
        done.push(ask.id);
    }
    Ok(done)
}

fn live_leader(ctx: &Ctx, corr: &str, agent: &str) -> Result<(), String> {
    if !ctx.reachable {
        return Err("the Paseo daemon is not reachable, so nothing reaches the leader. FIX: start Paseo, then run the same command again.".to_string());
    }
    match inspect_leader(ctx.cli, agent) {
        Ok(v) if v.state != PaseoState::Dead => Ok(()),
        _ => Err(format!("Paseo reports the leader {agent} of {corr} gone. FIX: open a new one with `.bee/bin/bee lead dispatch --request-id <new id> --task <text>`.")),
    }
}

fn required_text(values: &BTreeMap<String, String>, action: &str) -> Result<String, String> {
    non_blank(values.get("text").cloned()).ok_or_else(|| format!("{action} needs --text. FIX: pass --text <message for the leader>."))
}

fn task(ctx: &Ctx, values: &BTreeMap<String, String>) -> Result<Value, String> {
    let corr = values.get("corr").ok_or("no request id. FIX: run `.bee/bin/bee lead task <id> reply|redo|accept|allow|deny|dismiss`.")?;
    let corr = slug("request id", corr)?;
    let action = values.get("action").map(String::as_str).unwrap_or_default();
    let row = read_row(&request_path(ctx.root, &corr))
        .filter(|r| r.get("parent").is_none())
        .ok_or_else(|| format!("no request {corr} in this project. FIX: run `.bee/bin/bee lead board` to list the request ids."))?;
    let agent = str_field(&row, "agent_id");
    let mut out = json!({"corr": corr, "action": action});
    match action {
        "reply" | "redo" => {
            let text = required_text(values, action)?;
            live_leader(ctx, &corr, &agent)?;
            send_text(ctx.cli, &agent, &format!("[owner {action}]\n{text}")).map_err(|e| {
                format!("paseo send to {agent} failed: {}. FIX: the leader may be gone; open a new one with `.bee/bin/bee lead dispatch --request-id <new id>`.", e.trim())
            })?;
            let kind = if action == "reply" { "question" } else { "result" };
            out["answered"] = json!(answer_open(ctx, &corr, kind, action)?);
        }
        "accept" => {
            let id = accept_id(&corr);
            if answered_path(ctx.root, &id).exists() {
                out["already"] = json!(true);
            } else {
                out["answered"] = json!(answer_open(ctx, &corr, "result", action)?);
                mark_answered(ctx, &id, &corr, action)?;
                match ctx.cli.call(&paseo::archive_argv(&agent)) {
                    Ok(_) => out["archived"] = json!(true),
                    Err(e) => {
                        out["archived"] = json!(false);
                        out["archive_error"] = json!(e.trim());
                    }
                }
            }
        }
        "allow" | "deny" => {
            let req = values.get("id").ok_or_else(|| format!("{action} needs --id. FIX: pass the part after p- of the ask id from `.bee/bin/bee lead board`."))?;
            let req = slug("--id", req)?;
            ctx.cli
                .call(&paseo::permit_argv(&agent, action == "allow", Some(&req), false))
                .map_err(|e| format!("paseo permit {action} failed: {}. FIX: run `.bee/bin/bee lead board`; the request may already be settled.", e.trim()))?;
            let id = format!("p-{req}");
            mark_answered(ctx, &id, &corr, action)?;
            out["answered"] = json!([id]);
        }
        "dismiss" => {
            let ask = values.get("id").ok_or("dismiss needs --id. FIX: pass the ask id from `.bee/bin/bee lead board`.")?;
            let ask = slug("--id", ask)?;
            if !ask.starts_with("p-") && !mail_asks(ctx.root, &corr, "").iter().any(|a| a.id == ask) {
                return Err(format!("no open ask {ask} on {corr}. FIX: run `.bee/bin/bee lead board` to list the asks."));
            }
            mark_answered(ctx, &ask, &corr, action)?;
            out["answered"] = json!([ask]);
        }
        other => return Err(format!("{other:?} is not an answer. FIX: use reply, redo, accept, allow, deny or dismiss.")),
    }
    out["open_asks"] = json!(open_ask_count(ctx.root));
    Ok(out)
}

fn with_ctx<R>(root: &Path, probe: bool, f: impl FnOnce(&Ctx) -> R) -> R {
    let cfg = crate::state::read_config_value(root);
    let cli = paseo::RealPaseoCli::new(paseo::paseo_command(&cfg)).with_timeout(Duration::from_secs(PASEO_TIMEOUT_SECS));
    let env = |key: &str| non_blank(std::env::var(key).ok());
    let ts = crate::hooks::adapter::now_iso();
    let ctx = Ctx {
        root,
        cfg: &cfg,
        cli: &cli,
        reachable: probe && paseo::daemon_reachable(),
        supervisor: env("PASEO_AGENT_ID"),
        corr_env: env("BEE_LEAD_CORR"),
        ts: &ts,
    };
    f(&ctx)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    let opts = parse(args)?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cmd = opts.verb.name();
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee {cmd}: no current directory");
        return ExitCode::FAILURE;
    };
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, cmd, true, t0, &why),
        RootsWt::None => return emit_no_root_error(&cwd, cmd, true, t0),
    };
    let root = roots.main_root();
    let result = match opts.verb {
        Verb::Dispatch => with_ctx(&root, true, |ctx| dispatch(ctx, &opts.values, opts.flags.contains("steer"))),
        Verb::Mail => with_ctx(&root, false, |ctx| mail(ctx, &opts.values)),
        Verb::Board => serde_json::to_value(board_for_root(&root)).map_err(|e| e.to_string()),
        Verb::Task => with_ctx(&root, true, |ctx| task(ctx, &opts.values)),
    };
    match result {
        Ok(out) => {
            println!("{}", jsjson::stringify_pretty(&out));
            record_timing(&roots.root, cmd, t0, true);
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("bee {cmd}: {why}");
            crate::errors::note_refusal(&format!("bee {cmd}: {why}"));
            record_timing(&roots.root, cmd, t0, false);
            ExitCode::FAILURE
        }
    }
}
