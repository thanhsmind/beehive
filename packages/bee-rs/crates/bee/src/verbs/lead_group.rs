use crate::fsutil::write_json_atomic;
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
    let argv = paseo::run_argv(&spec, corr, &ctx.root.to_string_lossy(), &env, &leader_prompt(corr, task), "leader", None, None);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const TS: &str = "2026-12-17T00:00:00.000Z";

    struct FakeCli {
        calls: Mutex<Vec<(bool, Vec<String>, Option<String>)>>,
        run_reply: Result<String, String>,
        send_reply: Result<String, String>,
    }

    impl FakeCli {
        fn ok() -> Self {
            FakeCli { calls: Mutex::new(Vec::new()), run_reply: Ok("{\"agentId\":\"agent-1\"}".to_string()), send_reply: Ok(String::new()) }
        }

        fn record(&self, caller: bool, args: &[String]) -> Option<String> {
            let file = args.iter().position(|a| a == "--prompt-file").and_then(|i| args.get(i + 1)).and_then(|p| std::fs::read_to_string(p).ok());
            self.calls.lock().unwrap().push((caller, args.to_vec(), file.clone()));
            file
        }

        fn calls(&self) -> Vec<(bool, Vec<String>, Option<String>)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl PaseoCli for FakeCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            self.record(false, args);
            if args[0] == "send" { self.send_reply.clone() } else { self.run_reply.clone() }
        }

        fn call_as_caller(&self, args: &[String]) -> Result<String, String> {
            self.record(true, args);
            self.run_reply.clone()
        }
    }

    fn empty() -> &'static Value {
        static EMPTY: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        EMPTY.get_or_init(|| json!({}))
    }

    fn vals(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn ctx<'a>(root: &'a Path, cfg: &'a Value, cli: &'a FakeCli, supervisor: Option<&str>, corr_env: Option<&str>) -> Ctx<'a> {
        Ctx { root, cfg, cli, reachable: true, supervisor: supervisor.map(String::from), corr_env: corr_env.map(String::from), ts: TS }
    }

    fn lead_files(root: &Path) -> Vec<String> {
        fn walk(dir: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push(e.path().to_string_lossy().into_owned());
                }
            }
        }
        let mut out = Vec::new();
        walk(&lead_dir(root), &mut out);
        out.sort();
        out
    }

    #[test]
    fn leader_prompt_names_the_repo_local_bee_binary_for_mail() {
        let p = leader_prompt("c1", "fix it");
        assert!(p.contains("`.bee/bin/bee lead mail --kind question --text <text>`"));
        assert!(p.contains("`.bee/bin/bee lead mail --kind result --text <text>`"));
        assert!(!p.contains("`bee lead mail"));
    }

    #[test]
    fn dispatch_runs_one_paseo_run_with_the_lead_labels_and_env() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let cfg = json!({});
        let row = dispatch(&ctx(tmp.path(), &cfg, &cli, Some("sup-9"), None), &vals(&[("request-id", "c1"), ("task", "fix it")]), false).unwrap();
        let calls = cli.calls();
        assert_eq!(calls.len(), 1);
        let (caller, argv, _) = &calls[0];
        assert!(caller);
        assert_eq!(argv[0], "run");
        for want in ["bee_job=c1", "bee_agent=leader", "BEE_LEAD_ROLE=leader", "BEE_LEAD_CORR=c1", "BEE_LEAD_SUPERVISOR=sup-9"] {
            assert!(argv.iter().any(|a| a.ends_with(want)), "{want} missing in {argv:?}");
        }
        assert_eq!(argv.iter().position(|a| a == "--cwd").map(|i| argv[i + 1].as_str()), Some(tmp.path().to_str().unwrap()));
        assert!(argv.last().unwrap().contains("fix it"));
        assert_eq!(row["agent_id"], "agent-1");
        assert_eq!(row["supervisor"], "sup-9");
    }

    #[test]
    fn dispatch_sends_the_leader_a_prompt_that_mails_through_the_repo_local_bee() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "c7"), ("task", "fix it")]), false).unwrap();
        let (_, argv, file) = cli.calls().remove(0);
        let sent = file.unwrap_or_else(|| argv.last().unwrap().clone());
        assert!(sent.contains("c7") && sent.contains("fix it"), "{sent}");
        assert!(sent.contains(".bee/bin/bee lead mail --kind question"), "{sent}");
        assert!(sent.contains(".bee/bin/bee lead mail --kind result"), "{sent}");
        assert_eq!(sent.matches("bee lead mail").count(), sent.matches(".bee/bin/bee lead mail").count(), "{sent}");
    }

    #[test]
    fn dispatch_without_a_caller_agent_sets_no_supervisor_env() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let cfg = json!({});
        let row = dispatch(&ctx(tmp.path(), &cfg, &cli, None, None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        assert!(!cli.calls()[0].1.iter().any(|a| a.contains("BEE_LEAD_SUPERVISOR")));
        assert!(row["supervisor"].is_null());
    }

    #[test]
    fn dispatch_takes_provider_model_mode_and_thinking_from_config_or_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "d1"), ("task", "t")]), false).unwrap();
        let argv = cli.calls()[0].1.clone();
        let at = |flag: &str| argv.iter().position(|a| a == flag).map(|i| argv[i + 1].clone());
        assert_eq!(at("--provider").as_deref(), Some("claude"));
        assert_eq!(at("--mode").as_deref(), Some("bypassPermissions"));
        assert_eq!(at("--thinking"), None);

        let cfg = json!({"lead": {"provider": "codex", "model": "m1", "mode": "default", "thinking": "high"}});
        dispatch(&ctx(tmp.path(), &cfg, &cli, None, None), &vals(&[("request-id", "d2"), ("task", "t")]), false).unwrap();
        let argv = cli.calls()[1].1.clone();
        let at = |flag: &str| argv.iter().position(|a| a == flag).map(|i| argv[i + 1].clone());
        assert_eq!(at("--provider").as_deref(), Some("codex/m1"));
        assert_eq!(at("--mode").as_deref(), Some("default"));
        assert_eq!(at("--thinking").as_deref(), Some("high"));
    }

    #[test]
    fn dispatch_stores_the_agent_id_under_the_control_root() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let stored = read_row(&tmp.path().join(".bee/lead/requests/c1.json")).unwrap();
        assert_eq!(stored["agent_id"], "agent-1");
        assert_eq!(stored["corr"], "c1");
    }

    #[test]
    fn a_repeat_request_id_spawns_nothing_and_returns_the_stored_row() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let c = ctx(tmp.path(), empty(), &cli, None, None);
        let first = dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let again = dispatch(&c, &vals(&[("request-id", "c1"), ("task", "other")]), false).unwrap();
        assert_eq!(cli.calls().len(), 1);
        assert_eq!(first, again);
    }

    #[test]
    fn dispatch_with_paseo_unreachable_refuses_with_a_fix_line_and_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let mut c = ctx(tmp.path(), empty(), &cli, None, None);
        c.reachable = false;
        let err = dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(cli.calls().is_empty());
        assert!(lead_files(tmp.path()).is_empty());
    }

    #[test]
    fn a_failed_spawn_refuses_and_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut cli = FakeCli::ok();
        cli.run_reply = Err("boom".to_string());
        let err = dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(lead_files(tmp.path()).is_empty());
    }

    #[test]
    fn follow_up_sends_a_queued_file_into_the_leader_and_stores_r2() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let c = ctx(tmp.path(), empty(), &cli, None, None);
        dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let row = dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "more work")]), false).unwrap();
        let calls = cli.calls();
        let (caller, argv, file) = &calls[1];
        assert!(!caller);
        assert_eq!(&argv[..6], ["send", "agent-1", "--behavior", "queue", "--no-wait", "--prompt-file"]);
        assert_eq!(file.as_deref(), Some("more work"));
        assert_eq!(row["corr"], "c1:r2");
        assert_eq!(row["parent"], "c1");
        assert!(read_row(&request_path(tmp.path(), "c1:r2")).is_some());
        let third = dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "again")]), false).unwrap();
        assert_eq!(third["corr"], "c1:r3");
    }

    #[test]
    fn steer_prefixes_the_first_line() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let c = ctx(tmp.path(), empty(), &cli, None, None);
        dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "stop that")]), true).unwrap();
        let file = cli.calls()[1].2.clone().unwrap();
        assert_eq!(file.lines().next(), Some("[bee steer]"));
        assert!(file.contains("stop that"));
    }

    #[test]
    fn follow_up_of_an_unknown_corr_refuses_with_a_fix_line() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let err = dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("follow-up-of", "nope"), ("task", "t")]), false).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(cli.calls().is_empty());
    }

    #[test]
    fn mail_writes_a_numbered_file_and_sends_one_queued_note_to_the_supervisor() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, Some("sup-9"), None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let c = ctx(tmp.path(), empty(), &cli, None, Some("c1"));
        let out = mail(&c, &vals(&[("kind", "question"), ("text", "which db?\nmore")])).unwrap();
        assert_eq!(out["seq"], 1);
        assert_eq!(out["notified"], true);
        let stored = read_row(&tmp.path().join(".bee/lead/mail/c1/001-question.json")).unwrap();
        assert_eq!(stored["text"], "which db?\nmore");
        let calls = cli.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(&calls[1].1[..2], ["send", "sup-9"]);
        assert_eq!(calls[1].2.as_deref(), Some("[bee lead] c1 question: which db?"));
        let second = mail(&c, &vals(&[("kind", "result"), ("text", "done")])).unwrap();
        assert_eq!(second["seq"], 2);
        assert!(tmp.path().join(".bee/lead/mail/c1/002-result.json").is_file());
    }

    #[test]
    fn mail_sends_no_note_when_the_request_names_no_supervisor() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let out = mail(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("kind", "result"), ("corr", "c1"), ("text", "x")])).unwrap();
        assert_eq!(out["notified"], false);
        assert_eq!(cli.calls().len(), 1);
    }

    #[test]
    fn mail_with_no_corr_anywhere_refuses_with_a_fix_line() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let err = mail(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("kind", "question"), ("text", "q")])).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(lead_files(tmp.path()).is_empty());
    }

    #[test]
    fn mail_rejects_a_kind_outside_question_and_result() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let err = mail(&ctx(tmp.path(), empty(), &cli, None, Some("c1")), &vals(&[("kind", "chat"), ("text", "q")])).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
    }

    #[test]
    fn a_failed_note_keeps_the_mail_and_reports_the_error() {
        let tmp = tempfile::tempdir().unwrap();
        let mut cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, Some("sup-9"), None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        cli.send_reply = Err("gone".to_string());
        let out = mail(&ctx(tmp.path(), empty(), &cli, None, Some("c1")), &vals(&[("kind", "question"), ("text", "q")])).unwrap();
        assert_eq!(out["notified"], false);
        assert_eq!(out["note_error"], "gone");
        assert!(tmp.path().join(".bee/lead/mail/c1/001-question.json").is_file());
    }

    #[test]
    fn parse_takes_dispatch_and_mail_and_skips_other_lead_verbs() {
        let os = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let d = parse(&os(&["lead", "dispatch", "--request-id", "c1", "--task", "t", "--steer"])).unwrap();
        assert_eq!(d.verb, Verb::Dispatch);
        assert!(d.flags.contains("steer"));
        assert_eq!(d.values["request-id"], "c1");
        assert_eq!(parse(&os(&["lead", "mail", "--kind", "result", "--text", "x"])).unwrap().verb, Verb::Mail);
        assert!(parse(&os(&["lead", "bogus"])).is_none());
        assert!(parse(&os(&["lead", "dispatch", "--bogus", "x"])).is_none());
        assert!(parse(&os(&["bench", "run"])).is_none());
    }

    #[test]
    fn dispatch_argv_is_exactly_the_run_argv_of_job_c1_and_agent_leader() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, Some("sup-9"), None), &vals(&[("request-id", "c1"), ("task", "fix it")]), false).unwrap();
        let spec = PaseoSpec { provider: "claude".to_string(), model: None, thinking: None, mode: Some("bypassPermissions".to_string()), isolated_config: false };
        let env = [
            ("BEE_LEAD_ROLE".to_string(), "leader".to_string()),
            ("BEE_LEAD_CORR".to_string(), "c1".to_string()),
            ("BEE_LEAD_SUPERVISOR".to_string(), "sup-9".to_string()),
        ];
        let want = paseo::run_argv(&spec, "c1", tmp.path().to_str().unwrap(), &env, &leader_prompt("c1", "fix it"), "leader", None, None);
        assert_eq!(cli.calls()[0].1, want);
    }

    #[test]
    fn config_lead_none_clears_model_and_mode_and_the_row_records_the_spec() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let row = dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "d1"), ("task", "t")]), false).unwrap();
        assert_eq!(row["provider"], "claude");
        assert!(row["model"].is_null());
        assert_eq!(row["mode"], "bypassPermissions");
        assert!(row["thinking"].is_null());

        let cfg = json!({"lead": {"model": "none", "mode": "none", "thinking": " "}});
        let row = dispatch(&ctx(tmp.path(), &cfg, &cli, None, None), &vals(&[("request-id", "d2"), ("task", "t")]), false).unwrap();
        let argv = cli.calls()[1].1.clone();
        assert!(!argv.iter().any(|a| a == "--mode" || a == "--thinking"), "{argv:?}");
        assert_eq!(argv.iter().position(|a| a == "--provider").map(|i| argv[i + 1].as_str()), Some("claude"));
        assert!(row["model"].is_null());
        assert!(row["mode"].is_null());
    }

    #[test]
    fn follow_up_with_paseo_unreachable_refuses_and_writes_no_row() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let mut c = ctx(tmp.path(), empty(), &cli, None, None);
        dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        c.reachable = false;
        let err = dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "more")]), false).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert_eq!(cli.calls().len(), 1);
        assert_eq!(lead_files(tmp.path()), vec![request_path(tmp.path(), "c1").to_string_lossy().into_owned()]);
    }

    #[test]
    fn a_repeat_request_id_spawns_nothing_even_when_paseo_is_unreachable() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let mut c = ctx(tmp.path(), empty(), &cli, None, None);
        let first = dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        c.reachable = false;
        assert_eq!(dispatch(&c, &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap(), first);
        assert_eq!(cli.calls().len(), 1);
    }

    #[test]
    fn follow_up_and_mail_note_use_the_queued_file_send_builder_exactly() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        dispatch(&ctx(tmp.path(), empty(), &cli, Some("sup-9"), None), &vals(&[("request-id", "c1"), ("task", "t")]), false).unwrap();
        let c = ctx(tmp.path(), empty(), &cli, None, Some("c1"));
        dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "more")]), false).unwrap();
        mail(&c, &vals(&[("kind", "result"), ("text", "shipped")])).unwrap();
        let calls = cli.calls();
        assert_eq!(calls.len(), 3);
        for (i, agent) in [(1, "agent-1"), (2, "sup-9")] {
            let (caller, argv, file) = &calls[i];
            assert!(!caller);
            assert_eq!(argv, &paseo::send_queued_file_argv(agent, &argv[6]));
            assert!(file.is_some(), "prompt file missing at call time for {agent}");
            assert!(!Path::new(&argv[6]).exists(), "temp prompt file left behind");
        }
        assert_eq!(calls[2].2.as_deref(), Some("[bee lead] c1 result: shipped"));
    }

    #[test]
    fn mail_corr_flag_wins_over_bee_lead_corr() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let out = mail(&ctx(tmp.path(), empty(), &cli, None, Some("env-c")), &vals(&[("kind", "question"), ("corr", "flag-c"), ("text", "q")])).unwrap();
        assert_eq!(out["corr"], "flag-c");
        assert!(mail_dir(tmp.path(), "flag-c").join("001-question.json").is_file());
        assert!(!mail_dir(tmp.path(), "env-c").exists());
    }

    #[test]
    fn steer_without_a_follow_up_refuses_and_spawns_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let err = dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "c1"), ("task", "t")]), true).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(cli.calls().is_empty());
        assert!(lead_files(tmp.path()).is_empty());
    }

    #[test]
    fn ids_with_path_characters_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let cli = FakeCli::ok();
        let err = dispatch(&ctx(tmp.path(), empty(), &cli, None, None), &vals(&[("request-id", "../x"), ("task", "t")]), false).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
    }

    struct ScriptCli {
        calls: Mutex<Vec<(Vec<String>, Option<String>)>>,
        inspect: Mutex<String>,
    }

    impl ScriptCli {
        fn with_inspect(reply: &str) -> Self {
            ScriptCli { calls: Mutex::new(Vec::new()), inspect: Mutex::new(reply.to_string()) }
        }

        fn set_inspect(&self, reply: &str) {
            *self.inspect.lock().unwrap() = reply.to_string();
        }

        fn calls(&self) -> Vec<(Vec<String>, Option<String>)> {
            self.calls.lock().unwrap().clone()
        }

        fn verbs(&self) -> Vec<String> {
            self.calls().into_iter().map(|(a, _)| a[0].clone()).collect()
        }

        fn clear(&self) {
            self.calls.lock().unwrap().clear();
        }

        fn reply(&self, args: &[String]) -> Result<String, String> {
            let file = args.iter().position(|a| a == "--prompt-file").and_then(|i| args.get(i + 1)).and_then(|p| std::fs::read_to_string(p).ok());
            self.calls.lock().unwrap().push((args.to_vec(), file));
            match args[0].as_str() {
                "run" => Ok("{\"agentId\":\"agent-1\"}".to_string()),
                "inspect" => Ok(self.inspect.lock().unwrap().clone()),
                _ => Ok(String::new()),
            }
        }
    }

    impl PaseoCli for ScriptCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            self.reply(args)
        }

        fn call_as_caller(&self, args: &[String]) -> Result<String, String> {
            self.reply(args)
        }
    }

    const RUNNING: &str = r#"{"status":"running","updatedAt":"2026-12-17T01:00:00Z"}"#;

    fn sctx<'a>(root: &'a Path, cli: &'a ScriptCli) -> Ctx<'a> {
        Ctx { root, cfg: empty(), cli, reachable: true, supervisor: Some("sup-1".to_string()), corr_env: Some("c1".to_string()), ts: TS }
    }

    fn project(tmp: &tempfile::TempDir) -> PathBuf {
        let root = tmp.path().join("myproj");
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn open_c1(c: &Ctx) {
        dispatch(c, &vals(&[("request-id", "c1"), ("task", "fix it")]), false).unwrap();
    }

    fn ask_ids(b: &Board) -> Vec<String> {
        b.asks.iter().map(|a| a.id.clone()).collect()
    }

    fn task_of(c: &Ctx, pairs: &[(&str, &str)]) -> Result<Value, String> {
        task(c, &vals(pairs))
    }

    #[test]
    fn board_json_is_the_board_shape_with_hub_bee_and_the_root_name_as_project() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        let v = serde_json::to_value(board(&c)).unwrap();
        assert_eq!(v["role"], "supervisor");
        assert_eq!(v["project_id"], "myproj");
        assert_eq!(v["hub"], "bee");
        assert_eq!(v["requests"][0]["corr"], "c1");
        assert_eq!(v["requests"][0]["project_id"], "myproj");
        assert!(v["asks"].as_array().unwrap().is_empty());
        let back: Board = serde_json::from_value(v).unwrap();
        assert_eq!(back.hub, "bee");
    }

    #[test]
    fn request_status_comes_from_paseo_inspect_of_the_stored_agent_with_no_label_scan() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        for (reply, want) in [
            (RUNNING, "working"),
            (r#"{"status":"idle"}"#, "idle"),
            (r#"{"status":"running","pendingPermissions":[{"id":"r9","tool":"Bash"}]}"#, "blocked"),
            (r#"{"status":"closed"}"#, "gone"),
            ("not json", "gone"),
        ] {
            cli.set_inspect(reply);
            cli.clear();
            let b = board(&c);
            assert_eq!(b.requests[0].status, want, "{reply}");
            let calls = cli.calls();
            assert_eq!(calls.len(), 1, "{calls:?}");
            assert_eq!(calls[0].0, paseo::inspect_argv("agent-1"));
        }
        cli.set_inspect(RUNNING);
        assert_eq!(board(&c).requests[0].updated_at, "2026-12-17T01:00:00Z");
    }

    #[test]
    fn an_accepted_request_is_off_the_board_without_asking_paseo() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        task_of(&c, &[("corr", "c1"), ("action", "accept")]).unwrap();
        cli.clear();
        let b = board(&c);
        assert!(b.requests.is_empty(), "{:?}", b.requests);
        assert!(cli.calls().is_empty(), "{:?}", cli.calls());
    }

    #[test]
    fn a_request_summary_is_the_task_first_line_and_ignores_the_leader_mail() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        dispatch(&c, &vals(&[("request-id", "c1"), ("task", "\n  fix the login\nthen more")]), false).unwrap();
        assert_eq!(board(&c).requests[0].summary, "fix the login");
        mail(&c, &vals(&[("kind", "question"), ("text", "which db?")])).unwrap();
        assert_eq!(board(&c).requests[0].summary, "fix the login");
    }

    #[test]
    fn every_answer_command_and_fix_line_names_the_bee_wrapper() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(r#"{"status":"running","pendingPermissions":[{"id":"r9","tool":"Bash"}]}"#);
        let c = sctx(&root, &cli);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "question"), ("text", "which db?")])).unwrap();
        mail(&c, &vals(&[("kind", "result"), ("text", "done it")])).unwrap();
        for ask in board(&c).asks {
            for part in ask.answer_with.split(" | ") {
                assert!(part.starts_with(".bee/bin/bee lead task"), "{part}");
            }
        }
    }

    #[test]
    fn a_closed_leader_lists_no_permission_asks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        cli.set_inspect(r#"{"status":"closed","pendingPermissions":[{"id":"r9","tool":"Bash"}]}"#);
        let b = board(&c);
        assert_eq!(b.requests[0].status, "gone");
        assert!(ask_ids(&b).is_empty(), "{:?}", ask_ids(&b));
    }

    #[test]
    fn concurrent_sends_in_one_process_never_share_a_temp_prompt_file() {
        let cli = ScriptCli::with_inspect(RUNNING);
        let threads = 16;
        let per_thread = 100;
        let start = std::sync::Barrier::new(threads);
        std::thread::scope(|s| {
            for t in 0..threads {
                let (cli, start) = (&cli, &start);
                s.spawn(move || {
                    start.wait();
                    for i in 0..per_thread {
                        send_text(cli, "agent-1", &format!("{t}-{i}")).unwrap();
                    }
                });
            }
        });
        let calls = cli.calls();
        let paths: BTreeSet<String> = calls
            .iter()
            .filter_map(|(a, _)| a.iter().position(|x| x == "--prompt-file").and_then(|i| a.get(i + 1).cloned()))
            .collect();
        let texts: BTreeSet<String> = calls.iter().filter_map(|(_, f)| f.clone()).collect();
        assert_eq!(paths.len(), threads * per_thread);
        assert_eq!(texts.len(), threads * per_thread);
    }

    #[test]
    fn asks_list_open_questions_unaccepted_results_and_live_permissions_with_answer_commands() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(r#"{"status":"running","pendingPermissions":[{"id":"r9","tool":"Bash"}]}"#);
        let c = sctx(&root, &cli);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "question"), ("text", "which db?")])).unwrap();
        mail(&c, &vals(&[("kind", "result"), ("text", "done it")])).unwrap();
        let b = board(&c);
        assert_eq!(ask_ids(&b), ["m-c1-1", "m-c1-2", "p-r9"]);
        let q = &b.asks[0];
        assert_eq!((q.kind.as_str(), q.summary.as_str(), q.corr.as_str(), q.project_id.as_str()), ("question", "which db?", "c1", "myproj"));
        assert!(q.answer_with.contains(".bee/bin/bee lead task c1 reply --text"), "{}", q.answer_with);
        let r = &b.asks[1];
        assert_eq!(r.kind, "result");
        assert!(r.answer_with.contains(".bee/bin/bee lead task c1 accept") && r.answer_with.contains(".bee/bin/bee lead task c1 redo --text"), "{}", r.answer_with);
        let p = &b.asks[2];
        assert_eq!(p.kind, "permission");
        assert_eq!(p.req_id.as_deref(), Some("r9"));
        assert!(p.summary.contains("Bash"), "{}", p.summary);
        assert!(p.answer_with.contains(".bee/bin/bee lead task c1 allow --id r9") && p.answer_with.contains(".bee/bin/bee lead task c1 deny --id r9"), "{}", p.answer_with);
    }

    #[test]
    fn reply_and_redo_send_the_owner_prefix_into_the_leader_and_mark_the_ask_answered() {
        for (action, kind, prefix) in [("reply", "question", "[owner reply]"), ("redo", "result", "[owner redo]")] {
            let tmp = tempfile::tempdir().unwrap();
            let root = project(&tmp);
            let cli = ScriptCli::with_inspect(RUNNING);
            let c = sctx(&root, &cli);
            open_c1(&c);
            mail(&c, &vals(&[("kind", kind), ("text", "over to you")])).unwrap();
            cli.clear();
            let out = task_of(&c, &[("corr", "c1"), ("action", action), ("text", "use postgres")]).unwrap();
            let sent: Vec<_> = cli.calls().into_iter().filter(|(a, _)| a[0] == "send").collect();
            assert_eq!(sent.len(), 1, "{action}");
            assert_eq!(sent[0].0[1], "agent-1");
            assert_eq!(sent[0].1.as_deref(), Some(format!("{prefix}\nuse postgres").as_str()));
            assert_eq!(out["answered"], json!(["m-c1-1"]));
            assert!(answered_path(&root, "m-c1-1").exists());
            assert!(board(&c).asks.is_empty(), "{action}");
        }
    }

    #[test]
    fn reply_without_text_refuses_and_sends_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        cli.clear();
        let err = task_of(&c, &[("corr", "c1"), ("action", "reply")]).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        assert!(cli.calls().is_empty());
    }

    #[test]
    fn accept_closes_the_request_answers_its_results_and_archives_the_leader_once() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "result"), ("text", "shipped")])).unwrap();
        cli.clear();
        let out = task_of(&c, &[("corr", "c1"), ("action", "accept")]).unwrap();
        assert_eq!(cli.calls().into_iter().map(|(a, _)| a).collect::<Vec<_>>(), vec![paseo::archive_argv("agent-1")]);
        assert_eq!(out["archived"], true);
        assert_eq!(out["answered"], json!(["m-c1-1"]));
        assert_eq!(out["open_asks"], 0);
        assert!(board(&c).asks.is_empty());
        cli.clear();
        let again = task_of(&c, &[("corr", "c1"), ("action", "accept")]).unwrap();
        assert_eq!(again["already"], true);
        assert!(cli.calls().is_empty());
    }

    #[test]
    fn allow_and_deny_run_paseo_permit_on_the_leader_and_close_the_permission_ask() {
        for (action, allow) in [("allow", true), ("deny", false)] {
            let tmp = tempfile::tempdir().unwrap();
            let root = project(&tmp);
            let cli = ScriptCli::with_inspect(r#"{"status":"running","pendingPermissions":[{"id":"r9","tool":"Bash"}]}"#);
            let c = sctx(&root, &cli);
            open_c1(&c);
            cli.clear();
            let out = task_of(&c, &[("corr", "c1"), ("action", action), ("id", "r9")]).unwrap();
            assert_eq!(cli.calls()[0].0, paseo::permit_argv("agent-1", allow, Some("r9"), false), "{action}");
            assert_eq!(out["answered"], json!(["p-r9"]));
            assert!(ask_ids(&board(&c)).iter().all(|id| id != "p-r9"), "{action}");
        }
    }

    #[test]
    fn dismiss_closes_one_ask_and_refuses_an_ask_that_is_not_open() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "question"), ("text", "a?")])).unwrap();
        mail(&c, &vals(&[("kind", "question"), ("text", "b?")])).unwrap();
        cli.clear();
        task_of(&c, &[("corr", "c1"), ("action", "dismiss"), ("id", "m-c1-1")]).unwrap();
        assert!(cli.calls().iter().all(|(a, _)| a[0] != "send"));
        assert_eq!(ask_ids(&board(&c)), ["m-c1-2"]);
        let err = task_of(&c, &[("corr", "c1"), ("action", "dismiss"), ("id", "m-c1-9")]).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
    }

    #[test]
    fn task_on_an_unknown_corr_refuses_with_a_fix_line_and_calls_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        let err = task_of(&c, &[("corr", "c9"), ("action", "reply"), ("text", "x")]).unwrap_err();
        assert!(err.contains("no request c9") && err.contains("FIX:"), "{err}");
        assert!(cli.calls().is_empty());
        assert!(lead_files(&root).is_empty());
    }

    #[test]
    fn task_refuses_a_follow_up_id_and_an_unknown_action() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        dispatch(&c, &vals(&[("follow-up-of", "c1"), ("task", "more")]), false).unwrap();
        let err = task_of(&c, &[("corr", "c1:r2"), ("action", "accept")]).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
        let err = task_of(&c, &[("corr", "c1"), ("action", "approve")]).unwrap_err();
        assert!(err.contains("FIX:"), "{err}");
    }

    #[test]
    fn reply_to_a_leader_paseo_reports_gone_refuses_naming_bee_lead_dispatch_and_sends_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "question"), ("text", "q?")])).unwrap();
        cli.set_inspect(r#"{"status":"closed"}"#);
        cli.clear();
        let err = task_of(&c, &[("corr", "c1"), ("action", "reply"), ("text", "x")]).unwrap_err();
        assert!(err.contains("FIX:") && err.contains("bee lead dispatch"), "{err}");
        assert_eq!(cli.verbs(), ["inspect"]);
        assert!(!answered_path(&root, "m-c1-1").exists());
        assert_eq!(open_ask_count(&root), 1);
    }

    #[test]
    fn open_ask_count_reads_the_store_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(r#"{"status":"running","pendingPermissions":[{"id":"r9"}]}"#);
        let c = sctx(&root, &cli);
        assert_eq!(open_ask_count(&root), 0);
        open_c1(&c);
        mail(&c, &vals(&[("kind", "question"), ("text", "q?")])).unwrap();
        mail(&c, &vals(&[("kind", "result"), ("text", "r")])).unwrap();
        dispatch(&c, &vals(&[("request-id", "c2"), ("task", "other")]), false).unwrap();
        mail(&c, &vals(&[("kind", "question"), ("text", "q2?"), ("corr", "c2")])).unwrap();
        cli.clear();
        assert_eq!(open_ask_count(&root), 3);
        task_of(&c, &[("corr", "c1"), ("action", "dismiss"), ("id", "m-c1-1")]).unwrap();
        assert_eq!(open_ask_count(&root), 2);
        task_of(&c, &[("corr", "c2"), ("action", "accept")]).unwrap();
        assert_eq!(open_ask_count(&root), 1);
        assert!(cli.verbs().iter().all(|v| v != "inspect"), "{:?}", cli.verbs());
    }

    #[test]
    fn board_for_root_returns_the_bee_board_of_a_control_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        task_of(&c, &[("corr", "c1"), ("action", "accept")]).unwrap();
        let b: Board = board_for_root(&root);
        assert_eq!(b.role, "supervisor");
        assert_eq!(b.hub, "bee");
        assert_eq!(b.project_id.as_deref(), Some("myproj"));
        assert!(b.requests.is_empty());
    }

    #[test]
    fn a_full_loop_on_a_fake_paseo_ends_with_no_open_asks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp);
        let cli = ScriptCli::with_inspect(RUNNING);
        let c = sctx(&root, &cli);
        open_c1(&c);
        let note = mail(&c, &vals(&[("kind", "question"), ("text", "which db?")])).unwrap();
        assert_eq!(note["notified"], true);
        let before = board(&c);
        assert_eq!(ask_ids(&before), ["m-c1-1"]);
        assert_eq!(open_ask_count(&root), 1);
        let out = task_of(&c, &[("corr", "c1"), ("action", "reply"), ("text", "postgres")]).unwrap();
        assert_eq!(out["open_asks"], 0);
        let after = board(&c);
        assert!(after.asks.is_empty(), "{:?}", after.asks);
        assert_eq!(after.requests[0].status, "working");
        assert_eq!(open_ask_count(&root), 0);
        assert_eq!(cli.verbs(), ["run", "send", "inspect", "inspect", "send", "inspect"]);
    }

    #[test]
    fn parse_takes_board_json_and_task_positionals() {
        let a = |s: &[&str]| s.iter().map(OsString::from).collect::<Vec<_>>();
        let b = parse(&a(&["lead", "board", "--json"])).unwrap();
        assert_eq!(b.verb, Verb::Board);
        assert!(b.flags.contains("json"));
        let t = parse(&a(&["lead", "task", "c1", "allow", "--id", "r9"])).unwrap();
        assert_eq!(t.verb, Verb::Task);
        assert_eq!(t.values, vals(&[("corr", "c1"), ("action", "allow"), ("id", "r9")]));
    }
}
