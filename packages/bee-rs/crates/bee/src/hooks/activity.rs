// bee hook activity — agent-activity-hook D1/D2/D3/D5.
//
// The WRITER side of "what is this agent session doing right now". A dashboard
// (waggledance) reads `.bee/sessions/<id>.json` and wants `working` /
// `waiting_input` / `blocked` / `idle` / `exited` without screen-scraping a
// pane. This hook is the only thing that writes that field.
//
// POSTURE (D1). Passive measurement, zero enforcement, exactly like
// `tools_logger`: it can never deny, never writes a verdict, never prints on
// stdout, and ALWAYS exits 0. Every failure — an unusable payload, a busy
// lock, a refused `waiting_on` target — is swallowed into
// `.bee/logs/hooks.jsonl` (log_crash) plus one line in the hook's own capped
// `.bee/logs/hook-activity.log`. A non-zero exit here would block a PreToolUse
// call, i.e. freeze a whole session over a bookkeeping bug.
//
// STATE MACHINE (D3). The mapping is in `map_event`; the two STICKY rules are
// in `sticky_suppresses`. `blocked` and `waiting_input` are the states that
// mean "a human is needed", so ordinary tool traffic must NOT wash them away:
//   * `blocked` survives PreToolUse/PostToolUse/PostToolUseFailure unless the
//     event names the SAME `tool_use_id` that blocked (or, when no id was
//     recorded, the same `tool_name`) — a suppressed event is not a
//     transition and writes nothing at all;
//   * `waiting_input` survives everything except a turn boundary
//     (UserPromptSubmit / Stop) or a stronger human-needed signal
//     (`blocked` / `exited`).
//
// STORE (D2). `activity{state,event,tool_name?,tool_use_id?,at,pane?,cwd}` on
// the session record, plus the last 50 TRANSITIONS in
// `<id>.activity.jsonl` (every session enumerator filters on `.json`, so the
// sidecar is invisible to them). A repeat of the same state refreshes
// `at`/`event` on the record but is NOT a transition, or the sidecar would be
// a tool log instead of a state history.
//
// HERDED SINK (herding-activity-hook D1/D2). In a pane `bee herding run`
// opened — `BEE_HERDING_WORKER=1` plus `BEE_HERDING_JOB_ID` — this is the ONE
// hook that still runs (D1), and it writes somewhere else: the job mailbox,
// `.bee/mailbox/<job-id>/activity.json`, tmp-then-rename, stamped with the
// job id and the round. That pane gets NO `.bee/sessions/<id>.json` record,
// no `.activity.jsonl` sidecar, and no `waiting_on` mark — a foreign agent in
// a herded pane is not a bee session, and one truth per job beside
// `ack-N.json` / `result-N.json` is the whole contract. The STATE MACHINE is
// identical on both sinks: only where the record lands changes.
//
// waiting_on (D5). A transition INTO `waiting_input`/`blocked` also sets the
// record's waiting mark (`question`/`gate`) through the SAME store functions
// `bee state waiting-on set` uses — no second writer. `activity
// .waiting_on_set_by_hook` records that the hook owns that mark: the hook
// clears it at the next turn boundary, and never overwrites a live
// gate/question mark it did not set (the agent's own question always wins).

use crate::fsutil::{append_jsonl, read_json, ReadJson};
use crate::hooks::adapter::{bee_installed, log_crash, now_iso, read_hook_context, HookContext};
use crate::hooks::Outcome;
use crate::lock::{acquire_store_lock_once, AcquireOnce};
use crate::state::hook_enabled;
use crate::verbs::decisions::scanners::SECRET_PATTERNS;
use crate::verbs::reservations::Err2;
use crate::verbs::state_group::store::set_default_state_waiting_on;
use crate::verbs::state_group::waiting_on::resolve_waiting_on_target;
use crate::verbs::workflow_store::{
    clear_default_state_waiting_on, clear_workflow_waiting_on, read_workflow_record,
    rebuild_lane_projection, rebuild_state_projection, set_workflow_waiting_on, waiting_on_is_live,
};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HOOK_NAME: &str = "activity";
/// D1's "capped log": past this the file is cut down to its last half.
const LOG_CAP_BYTES: u64 = 256 * 1024;
/// D2's transition window.
const MAX_TRANSITIONS: usize = 50;
/// The verb name the `waiting_on` target resolver puts in its refusals.
const WAITING_ON_VERB: &str = "hook activity";
/// The board shows a title, so a pasted wall of text never reaches it whole.
const WORK_TITLE_CAP: usize = 200;
/// How much of the conversation the record keeps. Past this the OLDEST text
/// goes: the newest prompt is the one that says what the session is doing now.
const WORK_TEXT_CAP: usize = 8000;
/// What a secret-shaped prompt is stored as (D5). Never a partial redaction —
/// keeping "the rest" keeps whatever the matcher did not model.
const WORK_REDACTED: &str = "[redacted]";

// ── the five states (D3) ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Working,
    Blocked,
    WaitingInput,
    Idle,
    Exited,
}

impl State {
    fn as_str(self) -> &'static str {
        match self {
            State::Working => "working",
            State::Blocked => "blocked",
            State::WaitingInput => "waiting_input",
            State::Idle => "idle",
            State::Exited => "exited",
        }
    }

    fn parse(s: &str) -> Option<State> {
        match s {
            "working" => Some(State::Working),
            "blocked" => Some(State::Blocked),
            "waiting_input" => Some(State::WaitingInput),
            "idle" => Some(State::Idle),
            "exited" => Some(State::Exited),
            _ => None,
        }
    }
}

/// D3's event → state table. `None` means "this event says nothing about the
/// agent's state" — SubagentStop (never handled, by decision), a
/// `SessionEnd` that is really a `/clear` or a `--resume`, an unrecognised
/// `Notification`, and every event bee was not told about.
fn map_event(event: &str, notification_type: Option<&str>, reason: Option<&str>) -> Option<State> {
    match event {
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => {
            Some(State::Working)
        }
        "PermissionRequest" => Some(State::Blocked),
        "Notification" => match notification_type.unwrap_or("") {
            "permission_prompt" => Some(State::Blocked),
            "agent_needs_input" => Some(State::WaitingInput),
            "idle_prompt" | "agent_completed" => Some(State::Idle),
            _ => None,
        },
        "Stop" => Some(State::Idle),
        // `clear` and `resume` end a TRANSCRIPT, not a session: the same
        // session id keeps working right after, so marking it exited would
        // make a live agent read as gone.
        "SessionEnd" => match reason.unwrap_or("") {
            "clear" | "resume" => None,
            _ => Some(State::Exited),
        },
        _ => None,
    }
}

/// A turn boundary — the human just spoke, or the agent just finished
/// speaking. Both end any wait the hook itself recorded (D5).
fn is_turn_boundary(event: &str) -> bool {
    event == "UserPromptSubmit" || event == "Stop"
}

// ── entry point ─────────────────────────────────────────────────────────────

pub fn run(argv: &[String], stdin: &str) -> Outcome {
    Outcome::Done(run_inner(argv, stdin))
}

fn run_inner(argv: &[String], stdin: &str) -> ExitCode {
    run_with(read_hook_context(HOOK_NAME, argv, stdin))
}

fn run_with(ctx: HookContext) -> ExitCode {
    let Some(root) = ctx.root.clone() else {
        return ExitCode::SUCCESS; // not in a bee repo — decide nothing
    };
    if !bee_installed(&root) {
        return ExitCode::SUCCESS;
    }
    if !hook_enabled(&root, HOOK_NAME) {
        return ExitCode::SUCCESS;
    }
    let shell_call = matches!(
        field(&ctx.payload, "hook_event_name").as_deref(),
        Some("PostToolUse" | "PostToolUseFailure")
    ) && matches!(
            field(&ctx.payload, "tool_name").as_deref(),
            Some("Bash" | "exec" | "apply_patch" | "ApplyPatch")
        );
    let note_check = if shell_call {
        harness_home().map(|home| {
            let ctrl = ctx.control_root.clone().unwrap_or_else(|| root.clone());
            let session_id = field(&ctx.payload, "session_id");
            let since = session_start(&ctrl, session_id.as_deref());
            let listed = named_notes(&ctrl, session_id.as_deref());
            let scope = crate::hooks::write_guard::memory_scope(&[ctx.cwd.as_path(), root.as_path(), ctrl.as_path()]);
            (since, listed, home, ctrl, session_id, scope)
        })
    } else {
        None
    };
    if let Err(message) = record_activity(&ctx, &root) {
        log_crash(Some(&root), HOOK_NAME, &message, ctx.source);
        append_activity_log(&root, &message);
    }
    if field(&ctx.payload, "hook_event_name").as_deref() == Some("PostToolUseFailure") {
        let store = ctx.store_root.as_deref().unwrap_or(&root);
        let tool = field(&ctx.payload, "tool_name").unwrap_or_default();
        let error = ctx.payload.get("error").and_then(Value::as_str);
        crate::errors::record_tool_failure(store, &tool, error, field(&ctx.payload, "session_id").as_deref());
    }
    if let Some((since, listed, home, ctrl, session_id, scope)) = note_check
        && let Some(reason) = unhomed_note_reason(&home, since, &ctrl, session_id.as_deref(), &listed, &scope)
    {
        crate::hooks::adapter::write_hook_stdout(&crate::hooks::adapter::encode_block(&reason));
    }
    ExitCode::SUCCESS
}

pub(crate) fn harness_home() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    } else {
        std::env::var_os("HOME")
    };
    home.map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

pub(crate) fn snapshot_home() -> Option<PathBuf> {
    let home = harness_home()?;
    #[cfg(test)]
    if !home.starts_with(std::env::temp_dir()) {
        return None;
    }
    Some(home)
}

pub(crate) fn session_start(ctrl: &Path, session_id: Option<&str>) -> SystemTime {
    session_id
        .and_then(|id| read_session_failopen(ctrl, id))
        .and_then(|record| record.get("started_at").and_then(Value::as_str).and_then(iso_to_ms))
        .filter(|ms| ms.is_finite() && *ms >= 0.0)
        .map(|ms| UNIX_EPOCH + Duration::from_millis(ms as u64))
        .unwrap_or_else(|| SystemTime::now() - Duration::from_secs(600))
}

pub(crate) fn named_notes(ctrl: &Path, session_id: Option<&str>) -> Vec<String> {
    session_id
        .and_then(|id| read_session_failopen(ctrl, id))
        .and_then(|record| record.get(NAMED_NOTES_KEY).and_then(Value::as_array).cloned())
        .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn persist_session_notes(
    ctrl: &Path,
    session_id: &str,
    notes: Option<&[String]>,
    snapshot: Option<&crate::hooks::write_guard::NoteSnapshot>,
) {
    if !well_formed_id(session_id) {
        return;
    }
    let AcquireOnce::Acquired(mut guard) = acquire_store_lock_once(ctrl, "sessions") else {
        return;
    };
    if let Some(mut record) = read_session_failopen(ctrl, session_id) {
        if let Some(notes) = notes {
            record.insert(
                NAMED_NOTES_KEY.into(),
                Value::Array(notes.iter().cloned().map(Value::String).collect()),
            );
        }
        if let Some(snapshot) = snapshot {
            record.insert(NOTE_SNAPSHOT_KEY.into(), snapshot_value(snapshot));
        }
        let _ = write_json_atomic_retry(&session_file(ctrl, session_id), &Value::Object(record));
    }
    guard.release();
}

pub(crate) fn snapshot_value(snapshot: &crate::hooks::write_guard::NoteSnapshot) -> Value {
    Value::Object(snapshot.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect())
}

fn note_snapshot(ctrl: &Path, session_id: Option<&str>) -> Option<crate::hooks::write_guard::NoteSnapshot> {
    let record = read_session_failopen(ctrl, session_id?)?;
    let map = record.get(NOTE_SNAPSHOT_KEY)?.as_object()?;
    Some(map.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
}

pub(crate) fn unhomed_note_reason(
    home: &Path,
    since: SystemTime,
    ctrl: &Path,
    session_id: Option<&str>,
    listed: &[String],
    scope: &[String],
) -> Option<String> {
    note_reason(home, since, ctrl, session_id, listed, scope, true)
}

pub(crate) fn unhomed_note_reason_at_stop(
    home: &Path,
    since: SystemTime,
    ctrl: &Path,
    session_id: Option<&str>,
    listed: &[String],
    scope: &[String],
) -> Option<String> {
    note_reason(home, since, ctrl, session_id, listed, scope, false)
}

fn note_reason(
    home: &Path,
    since: SystemTime,
    ctrl: &Path,
    session_id: Option<&str>,
    listed: &[String],
    scope: &[String],
    write_snapshot: bool,
) -> Option<String> {
    let snapshot = note_snapshot(ctrl, session_id);
    let notes = crate::hooks::write_guard::unhomed_memory_notes_listed(home, since, snapshot.as_ref(), listed, scope);
    if let Some(id) = session_id {
        let fresh = (write_snapshot && snapshot.is_none()).then(|| crate::hooks::write_guard::memory_note_snapshot(home, scope));
        let named = (notes.as_slice() != listed).then_some(notes.as_slice());
        if fresh.is_some() || named.is_some() {
            persist_session_notes(ctrl, id, named, fresh.as_ref());
        }
    }
    if notes.is_empty() {
        return None;
    }
    Some(crate::hooks::write_guard::unhomed_memory_notes_reason(&notes))
}

const NOTE_SNAPSHOT_KEY: &str = "memory_notes_snapshot";
const NAMED_NOTES_KEY: &str = "memory_notes_named";

// ── payload helpers ─────────────────────────────────────────────────────────

/// A trimmed, non-empty string field; every other JSON shape reads as absent.
fn field(payload: &Map<String, Value>, key: &str) -> Option<String> {
    match payload.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// Session ids address files, so the same shape check every other session
/// writer makes (state_sync's `well_formed_id`).
pub(crate) fn well_formed_id(id: &str) -> bool {
    !id.is_empty() && !id.contains('/') && !id.contains('\\') && !id.contains("..")
}

// ── the run, once the gates are open ────────────────────────────────────────

struct Prior {
    state: Option<State>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    marker: bool,
    /// The record's own `lane` — the session's bound feature, when it has one.
    /// Read here so the work stamp costs no second read of the same file.
    lane: Option<String>,
}

fn record_activity(ctx: &HookContext, root: &Path) -> Result<(), String> {
    let event = field(&ctx.payload, "hook_event_name").unwrap_or_default();
    // No session id, no record to write: this is the empty/garbage/huge-stdin
    // case the contract matrix feeds us, and it earns its own log line.
    let Some(session_id) = field(&ctx.payload, "session_id") else {
        return Err(format!(
            "unusable payload \u{2014} no session_id (hook_event_name \"{event}\"); nothing recorded"
        ));
    };
    if !well_formed_id(&session_id) {
        return Err(format!(
            "session_id {} is not a plain id (no path separators); nothing recorded",
            crate::jsjson::stringify(&Value::String(session_id))
        ));
    }

    // D1/D5: WHAT this session was asked to do. A prompt is a fact about the
    // session independent of anything the state machine concludes about the
    // event, so it is read here, above every branch below. `UserPromptSubmit`
    // maps to `working` and is a turn boundary, so it reaches the write past
    // both the no-transition return and the sticky suppression — pinned by
    // `a_prompt_arriving_while_the_prior_state_is_blocked_is_still_recorded`.
    let prompt = if event == "UserPromptSubmit" {
        field(&ctx.payload, "prompt")
            .map(|raw| sanitize_prompt(&raw, root))
            .filter(|text| !text.is_empty())
    } else {
        None
    };

    let notification_type = field(&ctx.payload, "notification_type");
    let reason = field(&ctx.payload, "reason");
    let Some(target) = map_event(&event, notification_type.as_deref(), reason.as_deref()) else {
        return Ok(()); // no transition this event describes — silent, exit 0
    };

    let ctrl = ctx.control_root.clone().unwrap_or_else(|| root.to_path_buf());
    let tool_name = field(&ctx.payload, "tool_name");
    let tool_use_id = field(&ctx.payload, "tool_use_id");
    // D2: which sink this pane writes to is decided ONCE, here, and the same
    // decision picks where the prior state is read from — a state machine
    // that read one sink and wrote the other would forget every block.
    let herded = herded_job();
    let prior = match &herded {
        Some(job) => read_prior_herded(&ctrl, job),
        None => read_prior(&ctrl, &session_id),
    };

    if sticky_suppresses(&prior, &event, target, tool_name.as_deref(), tool_use_id.as_deref()) {
        return Ok(()); // D3: the human-needed state stands; not a transition
    }
    let is_transition = match prior.state {
        Some(s) if s == target => {
            // A repeat is not history — EXCEPT a second, different block: two
            // permission prompts in a row are two things to approve.
            target == State::Blocked
                && tool_use_id.is_some()
                && tool_use_id != prior.tool_use_id
        }
        _ => true,
    };

    // D5 runs OUTSIDE the sessions lock: its setters take the `state` /
    // workflow locks of their own, and nesting store locks is how a hook
    // deadlocks a session. A refusal here is logged and the activity write
    // still happens — the mark is a courtesy, the state is the contract.
    // D2: a herded pane sets NO waiting mark. `waiting_on` is the bee
    // session's own pending ask, and a foreign agent in a herded pane holds
    // no bee session — its wait travels to the orchestrator in the mailbox
    // record's own `state`, which is the whole point of the herded sink.
    let mut marker = prior.marker;
    if herded.is_none() {
        let waiting_on = sync_waiting_on(
            root,
            &session_id,
            &event,
            target,
            is_transition,
            marker,
            tool_name.as_deref(),
            field(&ctx.payload, "message").as_deref(),
        );
        match waiting_on {
            Ok(Some(next)) => marker = next,
            Ok(None) => {}
            Err(message) => append_activity_log(root, &format!("waiting_on: {message}")),
        }
    }

    let mut activity = Map::new();
    activity.insert("state".into(), Value::String(target.as_str().to_string()));
    activity.insert("event".into(), Value::String(event.clone()));
    if let Some(name) = &tool_name {
        activity.insert("tool_name".into(), Value::String(name.clone()));
    }
    if let Some(id) = &tool_use_id {
        activity.insert("tool_use_id".into(), Value::String(id.clone()));
    }
    activity.insert("at".into(), Value::String(now_iso()));
    if let Some((transport, pane)) = pane_from_env(|key| std::env::var(key).ok()) {
        activity.insert("pane".into(), Value::String(pane));
        activity.insert("pane_transport".into(), Value::String(transport));
    }
    activity.insert("cwd".into(), Value::String(ctx.cwd.to_string_lossy().into_owned()));
    // WHAT this session is working on (D2, additive). Both fields are
    // resolved fresh on every write and are fail-open: unknown means the key
    // is simply absent — never an error, never a non-zero exit. Neither takes
    // part in the transition test, so a session that changes lane or picks up
    // a new cell without changing state refreshes the record and appends
    // nothing to the sidecar; the sidecar stays a state history.
    if let Some(feature) = resolve_feature(&ctrl, prior.lane.as_deref(), herded.as_deref()) {
        activity.insert("feature".into(), Value::String(feature));
    }
    if let Some(cell) = resolve_cell(&ctrl, &session_id) {
        activity.insert("cell".into(), Value::String(cell));
    }
    if marker {
        activity.insert("waiting_on_set_by_hook".into(), Value::Bool(true));
    }

    match &herded {
        // D2's record: the sessions record's own activity block, plus the two
        // fields that address it — the job it belongs to, and the round it
        // speaks about (an older round is ignored by the reader).
        Some(job) => {
            activity.insert("job_id".into(), Value::String(job.clone()));
            activity.insert("round".into(), Value::Number(current_round(&ctrl, job).into()));
            if let Some(path) = field(&ctx.payload, "transcript_path") {
                activity.insert("transcript_path".into(), Value::String(path));
            }
            write_activity_herded(&ctrl, job, &activity, prompt.as_deref())
        }
        None => {
            write_activity(ctx, &ctrl, &session_id, &activity, is_transition, prompt.as_deref())
        }
    }
}

/// The pane this session runs in, and the name of the multiplexer that named
/// it: `("herdr", id)` from `HERDR_PANE_ID`, else `("tmux", id)` from
/// `TMUX_PANE`, else nothing. This is identity recording — it reports the pane
/// the session is ALREADY inside — so it reads no config and selects no
/// transport; D1 governs transport choice and is untouched here.
fn pane_from_env(lookup: impl Fn(&str) -> Option<String>) -> Option<(String, String)> {
    for (transport, key) in [("herdr", "HERDR_PANE_ID"), ("tmux", "TMUX_PANE")] {
        if let Some(id) = lookup(key).filter(|p| !p.trim().is_empty()) {
            return Some((transport.to_string(), id.trim().to_string()));
        }
    }
    None
}

/// D3's two sticky rules. `true` means "leave the record exactly as it is".
fn sticky_suppresses(
    prior: &Prior,
    event: &str,
    target: State,
    tool_name: Option<&str>,
    tool_use_id: Option<&str>,
) -> bool {
    match prior.state {
        Some(State::Blocked)
            if matches!(event, "PreToolUse" | "PostToolUse" | "PostToolUseFailure") =>
        {
            // Only the tool call that BLOCKED can unblock: any other tool
            // traffic in the same turn is a different call, and letting it
            // through would report "working" while a prompt still waits.
            let clears = match &prior.tool_use_id {
                Some(blocked_id) => tool_use_id == Some(blocked_id.as_str()),
                None => match &prior.tool_name {
                    Some(blocked_name) => tool_name == Some(blocked_name.as_str()),
                    None => false,
                },
            };
            !clears
        }
        Some(State::WaitingInput) => {
            // A question stands until the human answers (UserPromptSubmit),
            // the turn ends (Stop), or something stronger happens.
            !is_turn_boundary(event) && target != State::Exited && target != State::Blocked
        }
        _ => false,
    }
}

// ── session-record reads / writes (D2) ──────────────────────────────────────

/// Fail-open display read, `state_sync::read_session_failopen`'s shape: a
/// missing, corrupt, or id-mismatched record reads as "no session".
fn read_session_failopen(ctrl: &Path, session_id: &str) -> Option<Map<String, Value>> {
    if !well_formed_id(session_id) {
        return None;
    }
    let file = session_file(ctrl, session_id);
    let session = match read_json(&file) {
        ReadJson::Parsed(Value::Object(m)) => m,
        _ => return None,
    };
    if session.get("id") != Some(&Value::String(session_id.to_string())) {
        return None;
    }
    Some(session)
}

fn sessions_dir(ctrl: &Path) -> PathBuf {
    ctrl.join(".bee").join("sessions")
}

fn session_file(ctrl: &Path, session_id: &str) -> PathBuf {
    sessions_dir(ctrl).join(format!("{session_id}.json"))
}

fn read_prior(ctrl: &Path, session_id: &str) -> Prior {
    let record = read_session_failopen(ctrl, session_id);
    let activity = record
        .as_ref()
        .and_then(|r| r.get("activity"))
        .and_then(Value::as_object);
    let lane = record
        .as_ref()
        .and_then(|r| r.get("lane"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    prior_from_activity(activity, lane)
}

/// The state machine's inputs, read off whichever activity block is the prior
/// one: the session record's under the sessions sink, the mailbox file's
/// whole body under the herded sink (D2). Same fields, same rules — the state
/// machine never learns which sink it runs over.
fn prior_from_activity(activity: Option<&Map<String, Value>>, lane: Option<String>) -> Prior {
    let str_of = |key: &str| {
        activity
            .and_then(|a| a.get(key))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
    };
    Prior {
        state: str_of("state").as_deref().and_then(State::parse),
        tool_name: str_of("tool_name"),
        tool_use_id: str_of("tool_use_id"),
        marker: activity.and_then(|a| a.get("waiting_on_set_by_hook")) == Some(&Value::Bool(true)),
        lane,
    }
}

/// The minimal record D2 promises when the hook meets a session no
/// `SessionStart` ever registered (a `--resume`d agent, or hooks installed
/// mid-session). Deliberately NOT a heartbeat: this hook measures, it does
/// not vouch for the session being alive.
fn minimal_record(session_id: &str, payload: &Map<String, Value>) -> Map<String, Value> {
    let mut record = Map::new();
    record.insert("id".into(), Value::String(session_id.to_string()));
    record.insert("started_at".into(), Value::String(now_iso()));
    if let Some(path) = field(payload, "transcript_path") {
        record.insert("transcript_path".into(), Value::String(path));
    }
    // The hook context carries no workspace classification and re-deriving one
    // costs a git walk per event; "main" is the default every unclassified
    // record already reads as.
    record.insert("workspace_id".into(), Value::String("main".into()));
    record.insert("source".into(), Value::String("activity".into()));
    record
}

/// Read-modify-write under the sessions store lock, tried ONCE: a busy lock
/// means another writer is mid-flight, and the next event (never more than a
/// tool call away) records the state anyway.
fn write_activity(
    ctx: &HookContext,
    ctrl: &Path,
    session_id: &str,
    activity: &Map<String, Value>,
    is_transition: bool,
    prompt: Option<&str>,
) -> Result<(), String> {
    let dir = sessions_dir(ctrl);
    std::fs::create_dir_all(&dir).map_err(|e| format!("ensureDir({}): {e}", dir.display()))?;
    match acquire_store_lock_once(ctrl, "sessions") {
        AcquireOnce::Busy { .. } => Ok(()), // typed refusal, never a throw
        AcquireOnce::Acquired(mut guard) => {
            let result = (|| -> Result<(), String> {
                // Re-read inside the lock so a concurrent heartbeat's fields
                // survive: only `activity` is ours to set.
                let mut record = read_session_failopen(ctrl, session_id)
                    .unwrap_or_else(|| minimal_record(session_id, &ctx.payload));
                record.insert("activity".into(), Value::Object(activity.clone()));
                // D1/D3: `work` is a top-level sibling of `activity`, merged
                // under the same lock and the same re-read, so a concurrent
                // heartbeat can never drop it.
                if let Some(text) = prompt {
                    let merged = merge_work(record.get("work"), text, &now_iso());
                    record.insert("work".into(), merged);
                }
                write_json_atomic_retry(&session_file(ctrl, session_id), &Value::Object(record))?;
                if is_transition {
                    append_transition(ctrl, session_id, activity)?;
                }
                Ok(())
            })();
            guard.release();
            result
        }
    }
}

// ── the work record (D1, D3, D5) ────────────────────────────────────────────

/// D5. The user's wording survives; their filesystem layout and their
/// credentials do not. Only the SECRET half of the decisions scanners runs
/// here: `assert_safe_content` also refuses instruction-like content ("ignore
/// previous instructions", "[system]"), which is ordinary English in a prompt
/// and must never redact real work.
fn sanitize_prompt(prompt: &str, root: &Path) -> String {
    let text = prompt.trim();
    if text.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    for (matcher, _) in SECRET_PATTERNS {
        if matcher(&chars) {
            return WORK_REDACTED.to_string();
        }
    }
    scrub_abs_paths(text, root)
}

/// Absolute paths reduced the way the cockpit already reduces `next_action`: a
/// path under the repo root becomes repo-relative, any other absolute path
/// becomes `<path>`. The record is a shareable surface, and where the user
/// keeps their files is not part of what they asked for.
pub(crate) fn scrub_abs_paths(text: &str, root: &Path) -> String {
    let root_prefix = root.to_string_lossy().into_owned();
    text.split_inclusive(char::is_whitespace)
        .map(|piece| {
            let end = piece.find(char::is_whitespace).unwrap_or(piece.len());
            let (token, tail) = piece.split_at(end);
            let bare = token.trim_matches(|c: char| "\"'`(),;:".contains(c));
            if bare.is_empty() || !is_absolute_path(bare) {
                return piece.to_string();
            }
            let replacement = match bare.strip_prefix(root_prefix.as_str()) {
                Some(rest) => {
                    let rest = rest.trim_start_matches(['/', '\\']);
                    if rest.is_empty() { ".".to_string() } else { rest.to_string() }
                }
                None => "<path>".to_string(),
            };
            format!("{}{tail}", token.replacen(bare, &replacement, 1))
        })
        .collect()
}

fn is_absolute_path(token: &str) -> bool {
    if token.starts_with('/') || token.starts_with("\\\\") {
        return true;
    }
    let bytes = token.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

/// D3. The first prompt names the work and keeps naming it; every later prompt
/// of a still-open record is more of the same conversation, never a second
/// record. A record the agent has moved out of `open` is finished, so the next
/// prompt opens a fresh one.
fn merge_work(prior: Option<&Value>, prompt: &str, now: &str) -> Value {
    let open_prior = prior
        .and_then(Value::as_object)
        .filter(|work| work.get("status").and_then(Value::as_str) == Some("open"));
    let mut work = match open_prior {
        Some(work) => work.clone(),
        None => {
            let title = prompt.lines().next().unwrap_or(prompt).trim();
            let mut fresh = Map::new();
            fresh.insert("title".into(), Value::String(cap_head(title, WORK_TITLE_CAP)));
            fresh.insert("text".into(), Value::String(String::new()));
            fresh.insert("status".into(), Value::String("open".into()));
            fresh.insert("opened_at".into(), Value::String(now.to_string()));
            fresh.insert("turns".into(), Value::Number(0u64.into()));
            fresh
        }
    };
    let prior_text = work.get("text").and_then(Value::as_str).unwrap_or_default();
    let joined = if prior_text.is_empty() {
        prompt.to_string()
    } else {
        format!("{prior_text}\n\n{prompt}")
    };
    work.insert("text".into(), Value::String(keep_tail(&joined, WORK_TEXT_CAP)));
    let turns = work.get("turns").and_then(Value::as_u64).unwrap_or(0) + 1;
    work.insert("turns".into(), Value::Number(turns.into()));
    work.insert("updated_at".into(), Value::String(now.to_string()));
    Value::Object(work)
}

fn cap_head(text: &str, cap: usize) -> String {
    if text.chars().count() <= cap {
        return text.to_string();
    }
    let head: String = text.chars().take(cap).collect();
    format!("{head}\u{2026}")
}

fn keep_tail(text: &str, cap: usize) -> String {
    let total = text.chars().count();
    if total <= cap {
        return text.to_string();
    }
    let tail: String = text.chars().skip(total - cap).collect();
    format!("\u{2026}{tail}")
}

fn transitions_file(ctrl: &Path, session_id: &str) -> PathBuf {
    sessions_dir(ctrl).join(format!("{session_id}.activity.jsonl"))
}

fn append_transition(
    ctrl: &Path,
    session_id: &str,
    activity: &Map<String, Value>,
) -> Result<(), String> {
    let mut row = activity.clone();
    row.insert("session_id".into(), Value::String(session_id.to_string()));
    let file = transitions_file(ctrl, session_id);
    append_jsonl(&file, &Value::Object(row))
        .map_err(|e| format!("append {}: {e}", file.display()))?;
    trim_transitions(&file)
}

/// D2's window: the file never grows past the last 50 transitions, and the
/// rewrite is atomic (write a sibling temp, rename over) so a reader never
/// sees a half-file.
fn trim_transitions(file: &Path) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Ok(()); // unreadable: nothing to trim, and never an error here
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() <= MAX_TRANSITIONS {
        return Ok(());
    }
    let kept = &lines[lines.len() - MAX_TRANSITIONS..];
    let mut body = kept.join("\n");
    body.push('\n');
    let tmp = file.with_file_name(format!(
        "{}.{}.tmp",
        file.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    with_transient_fs_retry(|| std::fs::write(&tmp, &body).and_then(|()| std::fs::rename(&tmp, file)))
        .map_err(|e| format!("trim {}: {e}", file.display()))
}

// ── the herded sink (herding-activity-hook D1/D2) ───────────────────────────

#[cfg(test)]
static AMBIENT_HERDING_JOB_ID: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

#[cfg(test)]
fn read_initial_herding_job_id() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Some(bytes) = (std::env::var_os("BEE_TEST_FORCE_ENV_FALLBACK").is_none())
            .then(|| std::fs::read("/proc/self/environ").ok()).flatten() {
            for entry in bytes.split(|&b| b == 0) {
                if let Ok(s) = std::str::from_utf8(entry) {
                    if let Some(val) = s.strip_prefix("BEE_HERDING_JOB_ID=") {
                        let trimmed = val.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
            return None;
        }
    }
    std::env::var("BEE_HERDING_JOB_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
fn ambient_herding_job_id() -> Option<&'static str> {
    AMBIENT_HERDING_JOB_ID
        .get_or_init(read_initial_herding_job_id)
        .as_deref()
}

/// The job this pane works for, or `None` when this is not a herded worker
/// pane at all. BOTH halves are required: the marker says the pane is herded
/// (herding/run.rs D2), the job id says which mailbox is its own. A marker
/// with no job id addresses no mailbox, so that pane keeps today's sessions
/// sink rather than losing its record to nowhere.
fn herded_job() -> Option<String> {
    if !crate::hooks::herding_worker_marker_set() {
        return None;
    }
    let job = std::env::var("BEE_HERDING_JOB_ID").ok()?;
    let job = job.trim().to_string();
    #[cfg(test)]
    if let Some(ambient) = ambient_herding_job_id() {
        if job == ambient {
            return None;
        }
    }
    // A job id addresses a directory, so the same shape check `well_formed_id`
    // makes for a session id: no separators, no `..`, never empty.
    well_formed_id(&job).then_some(job)
}

/// `.bee/mailbox/<job-id>/` — resolved off the control root the same way
/// `sessions_dir` resolves its own directory. Restated here rather than
/// borrowed from `herding::mailbox`: that module is private to `herding`, and
/// a hook must not need the herding runtime to write one file.
fn mailbox_dir(ctrl: &Path, job_id: &str) -> PathBuf {
    ctrl.join(".bee").join("mailbox").join(job_id)
}

/// D2's file: one activity record per job, beside `ack-N.json` /
/// `result-N.json`.
fn mailbox_activity_file(ctrl: &Path, job_id: &str) -> PathBuf {
    mailbox_dir(ctrl, job_id).join("activity.json")
}

/// The round the pane is in: the highest N with a `brief-N.txt` in the job's
/// mailbox. The orchestrator writes the brief BEFORE it delivers the pointer,
/// so the newest brief on disk already names the round the pane is being
/// asked about — no second environment variable to keep in step with it, and
/// nothing to go stale across a re-brief. No brief yet reads as round 0: the
/// pane is open and nothing has been asked of it.
fn current_round(ctrl: &Path, job_id: &str) -> u64 {
    let Ok(entries) = std::fs::read_dir(mailbox_dir(ctrl, job_id)) else {
        return 0; // no mailbox directory yet: nothing asked, never an error
    };
    entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let digits = name.strip_prefix("brief-")?.strip_suffix(".txt")?;
            digits.parse::<u64>().ok()
        })
        .max()
        .unwrap_or(0)
}

/// The prior state, read back off the mailbox record. Missing or corrupt
/// reads as "no prior" — the same fail-open collapse `read_session_failopen`
/// makes, and the next event records the state anyway.
fn read_prior_herded(ctrl: &Path, job_id: &str) -> Prior {
    let record = match read_json(&mailbox_activity_file(ctrl, job_id)) {
        ReadJson::Parsed(Value::Object(m)) => Some(m),
        _ => None,
    };
    prior_from_activity(record.as_ref(), None)
}

/// D2's write: tmp-then-rename, no store lock. The mailbox record has exactly
/// one writer — the hook inside this one pane — so the atomic rename is the
/// whole safety story, and a hook that took a store lock could stall behind
/// an orchestrator holding it.
fn write_activity_herded(
    ctrl: &Path,
    job_id: &str,
    activity: &Map<String, Value>,
    prompt: Option<&str>,
) -> Result<(), String> {
    let mut record = activity.clone();
    // The activity map is rebuilt from scratch on every event, so `work` — the
    // one key an unrelated event says nothing about — is read back off the
    // prior file instead of being overwritten out of existence.
    let prior = match read_json(&mailbox_activity_file(ctrl, job_id)) {
        ReadJson::Parsed(Value::Object(m)) => m,
        _ => Map::new(),
    };
    match prompt {
        Some(text) => {
            record.insert("work".into(), merge_work(prior.get("work"), text, &now_iso()));
        }
        None => {
            if let Some(work) = prior.get("work") {
                record.insert("work".into(), work.clone());
            }
        }
    }
    let round = record
        .get("round")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| current_round(ctrl, job_id));
    let result_file = mailbox_dir(ctrl, job_id).join(format!("result-{round}.json"));
    if result_file.is_file()
        && let Some(Value::Object(work)) = record.get_mut("work") {
            work.insert("status".into(), Value::String("done".into()));
        }
    write_json_atomic_retry(&mailbox_activity_file(ctrl, job_id), &Value::Object(record))
}

// ── transient-FS retry (state_sync's posture, same window) ──────────────────

#[cfg(windows)]
fn is_transient_fs_error(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(4 | 5 | 32 | 33 | 145))
}

#[cfg(unix)]
fn is_transient_fs_error(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(code) if {
        code == libc::EBUSY || code == libc::EPERM || code == libc::ENOTEMPTY
            || code == libc::EMFILE || code == libc::ENFILE
    })
}

fn with_transient_fs_retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut attempt = 0;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                attempt += 1;
                if !is_transient_fs_error(&e) || attempt >= 15 {
                    return Err(e);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
}

fn write_json_atomic_retry(file: &Path, value: &Value) -> Result<(), String> {
    with_transient_fs_retry(|| crate::fsutil::write_json_atomic(file, value))
        .map_err(|e| format!("write {}: {e}", file.display()))
}

// ── what this session is working on (D2, additive) ──────────────────────────

fn feature_from_worktree_name(name: &str) -> Option<String> {
    let (repo, slug) = name.split_once("--wt--")?;
    let slug = slug.trim();
    if !repo.is_empty() && !slug.is_empty() {
        Some(slug.to_string())
    } else {
        None
    }
}

fn resolve_herded_feature(ctrl: &Path, job_id: &str) -> Option<String> {
    let job_file = mailbox_dir(ctrl, job_id).join("job.json");
    let ReadJson::Parsed(Value::Object(job)) = read_json(&job_file) else {
        return None;
    };
    if let Some(f) = job.get("feature").and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty()) {
        return Some(f.to_string());
    }
    let cwd_str = job.get("cwd").and_then(Value::as_str)?.trim();
    if cwd_str.is_empty() {
        return None;
    }
    let cwd_path = Path::new(cwd_str);
    let dir_name = cwd_path.file_name()?.to_str()?.trim();
    if dir_name.is_empty() {
        return None;
    }

    // 1. The granted worktree record in .bee/runtime/worktree-grants.json
    let grants_file = ctrl.join(".bee").join("runtime").join("worktree-grants.json");
    if let ReadJson::Parsed(Value::Object(grants)) = read_json(&grants_file)
        && let Some(grant) = grants.get(dir_name).or_else(|| grants.get(cwd_str)) {
            match grant {
                Value::Object(obj) => {
                    if let Some(f) = obj.get("feature").and_then(Value::as_str) {
                        let f = f.trim();
                        if !f.is_empty() {
                            return Some(f.to_string());
                        }
                    }
                }
                Value::String(s) => {
                    let s = s.trim();
                    if !s.is_empty() {
                        return Some(s.to_string());
                    }
                }
                _ => {}
            }
            if let Some(f) = feature_from_worktree_name(dir_name) {
                return Some(f);
            }
        }

    // 2. <repo>--wt--<slug> directory name as fallback
    feature_from_worktree_name(dir_name)
}

/// The feature this session is on: in a herded session, the job's own feature
/// first; its OWN bound lane second — a lane-bound session is working on that
/// lane whatever the shared default says — and the control root's default
/// `state.json` feature only when it has none. A missing or corrupt
/// `state.json` reads as "unknown", the same fail-open collapse every other
/// display read here makes.
fn resolve_feature(ctrl: &Path, lane: Option<&str>, herded: Option<&str>) -> Option<String> {
    if let Some(job) = herded
        && let Some(f) = resolve_herded_feature(ctrl, job) {
            return Some(f);
        }
    if let Some(lane) = lane.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(lane.to_string());
    }
    let ReadJson::Parsed(Value::Object(state)) = read_json(&ctrl.join(".bee").join("state.json"))
    else {
        return None;
    };
    state
        .get("feature")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The cell this session is executing: the first ACTIVE claim in
/// `<control_root>/.bee/claims/` whose `session` is ours. Same shape and same
/// activity rule the worker rows of `bee status` use (`activeWorkers` /
/// `isClaimActive` in `verbs/status_full/cells.rs`), re-stated here because
/// those readers take a `Ctx` no hook has.
///
/// Cost is one readdir plus one small read per claim file — a claim record
/// already carries the cell id, so no cell file is ever opened.
fn resolve_cell(ctrl: &Path, session_id: &str) -> Option<String> {
    let Ok(entries) = std::fs::read_dir(ctrl.join(".bee").join("claims")) else {
        return None; // no claims directory at all: nothing is claimed, not an error
    };
    let now = now_ms();
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".json") else { continue };
        if !well_formed_id(stem) {
            continue; // a filename readClaim's requireId would refuse
        }
        let ReadJson::Parsed(Value::Object(claim)) = read_json(&entry.path()) else {
            continue; // missing or corrupt: reads as no claim, never a failure
        };
        if claim.get("session").and_then(Value::as_str).map(str::trim) != Some(session_id) {
            continue;
        }
        if !claim_is_active(&claim, now) {
            continue; // expired: the session no longer holds this cell
        }
        return claim
            .get("cell")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }
    None
}

/// `isClaimActive`: a claim without a usable TTL, or without a usable
/// `claimed_at`, is active — only a claim whose own numbers say it expired is
/// dropped.
fn claim_is_active(claim: &Map<String, Value>, now_ms: f64) -> bool {
    let Some(ttl) = claim.get("ttl_seconds").and_then(Value::as_f64) else {
        return true;
    };
    if !ttl.is_finite() || ttl <= 0.0 {
        return true;
    }
    let Some(claimed) = claim.get("claimed_at").and_then(Value::as_str).and_then(iso_to_ms) else {
        return true;
    };
    claimed + ttl * 1000.0 > now_ms
}

fn now_ms() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(f64::NAN)
}

/// Date.parse for the ISO shape bee's own writers emit.
fn iso_to_ms(s: &str) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|dt| dt.timestamp_millis() as f64)
}

// ── the waiting mark (D5) ───────────────────────────────────────────────────

fn err2_text(e: Err2) -> String {
    match e {
        Err2::Msg(m) => m,
        Err2::Ex => "an exotic record shape this hook does not model".to_string(),
    }
}

/// Returns the marker's new value when it changed, `None` when nothing about
/// the mark moved.
fn sync_waiting_on(
    root: &Path,
    session_id: &str,
    event: &str,
    target: State,
    is_transition: bool,
    marker: bool,
    tool_name: Option<&str>,
    message: Option<&str>,
) -> Result<Option<bool>, String> {
    if is_turn_boundary(event) {
        // The hook clears ONLY what the hook set — an agent's own pending
        // question is not this hook's to end.
        if !marker {
            return Ok(None);
        }
        clear_mark(root)?;
        return Ok(Some(false));
    }
    if !is_transition {
        return Ok(None);
    }
    let (kind, subject) = match target {
        State::WaitingInput => (
            "question",
            message.unwrap_or("agent needs input").to_string(),
        ),
        State::Blocked => (
            "gate",
            tool_name.or(message).unwrap_or("permission prompt").to_string(),
        ),
        _ => return Ok(None),
    };
    if set_mark(root, session_id, kind, &subject, marker)? {
        return Ok(Some(true));
    }
    Ok(None)
}

/// `.bee/state.json`'s own `waiting_on`, read fail-open (a missing or corrupt
/// file reads as "no mark", exactly what `read_state_peek` collapses to).
fn default_state_waiting_on(root: &Path) -> Option<Value> {
    match read_json(&root.join(".bee").join("state.json")) {
        ReadJson::Parsed(Value::Object(m)) => m.get("waiting_on").cloned(),
        _ => None,
    }
}

/// `false` when an agent-set mark is standing and the hook stepped back.
fn set_mark(
    root: &Path,
    session_id: &str,
    kind: &str,
    subject: &str,
    marker: bool,
) -> Result<bool, String> {
    let target = resolve_waiting_on_target(root, WAITING_ON_VERB, None, false, Some(session_id))
        .map_err(err2_text)?;
    let live = match &target {
        Some((id, _)) => read_workflow_record(root, id)
            .ok()
            .and_then(|record| record.get("waiting_on").cloned()),
        None => default_state_waiting_on(root),
    };
    // D5's one hard rule: a live gate/question the hook did not set is the
    // agent's own pending ask, and the hook never speaks over it.
    if !marker && waiting_on_is_live(live.as_ref()) {
        let existing_kind = live
            .as_ref()
            .and_then(|v| v.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if existing_kind == "gate" || existing_kind == "question" {
            return Ok(false);
        }
    }
    match target {
        Some((id, feature)) => {
            set_workflow_waiting_on(root, &id, kind, subject, session_id).map_err(err2_text)?;
            rebuild_lane_projection(root, &feature).map_err(err2_text)?;
            rebuild_state_projection(root).map_err(err2_text)?;
        }
        None => {
            set_default_state_waiting_on(root, kind, subject, session_id).map_err(err2_text)?;
        }
    }
    Ok(true)
}

fn clear_mark(root: &Path) -> Result<(), String> {
    let target = resolve_waiting_on_target(root, WAITING_ON_VERB, None, false, None)
        .map_err(err2_text)?;
    match target {
        Some((id, feature)) => {
            clear_workflow_waiting_on(root, &id).map_err(err2_text)?;
            rebuild_lane_projection(root, &feature).map_err(err2_text)?;
            rebuild_state_projection(root).map_err(err2_text)?;
        }
        None => {
            clear_default_state_waiting_on(root).map_err(err2_text)?;
        }
    }
    Ok(())
}

// ── the hook's own capped log (D1) ──────────────────────────────────────────

/// One line per failure, in `.bee/logs/hook-activity.log`. Capped by cutting
/// the file back to its last half at a line boundary — the oldest lines are
/// the least useful, and an unbounded log in a passive hook is a disk leak.
/// Every failure here is swallowed: logging never changes a hook's exit code.
fn append_activity_log(root: &Path, message: &str) {
    let logs_dir = root.join(".bee").join("logs");
    if std::fs::create_dir_all(&logs_dir).is_err() {
        return;
    }
    let file = logs_dir.join("hook-activity.log");
    if std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0) > LOG_CAP_BYTES {
        cap_log(&file);
    }
    use std::io::Write;
    if let Ok(mut handle) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = handle.write_all(format!("{} {}\n", now_iso(), message.replace('\n', " ")).as_bytes());
    }
}

fn cap_log(file: &Path) {
    let Ok(text) = std::fs::read_to_string(file) else {
        let _ = std::fs::remove_file(file); // unreadable bytes: start clean
        return;
    };
    let cut = text.len() / 2;
    let keep = match text[cut..].find('\n') {
        Some(offset) => &text[cut + offset + 1..],
        None => "",
    };
    let _ = std::fs::write(file, keep);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::adapter::read_hook_context_in;

    struct Repo {
        _dir: tempfile::TempDir,
        root: PathBuf,
    }

    fn repo() -> Repo {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        crate::hooks::adopt_root(&root);
        Repo { _dir: dir, root }
    }

    /// Drive the hook exactly as the dispatcher does: argv tail + raw stdin.
    ///
    /// The herding env vars are PROCESS state and pick the sink (D2), so
    /// every ordinary firing holds the shared lock for the length of the run:
    /// otherwise a herded test's marker, set on another thread, would send
    /// this record to a mailbox. `fire_herded` is the ONE caller that sets
    /// them, and it takes the same lock — never call it from inside `fire`.
    fn fire(repo: &Repo, payload: Value) -> ExitCode {
        let _home = crate::hooks::ScratchHome::ensure();
        fire_locked(repo, payload)
    }

    fn fire_locked(repo: &Repo, payload: Value) -> ExitCode {
        let mut payload = payload;
        payload["cwd"] = Value::String(repo.root.to_string_lossy().into_owned());
        run_inner(&[], &payload.to_string())
    }

    /// Fire inside a herded worker pane: `BEE_HERDING_WORKER=1`, plus the job
    /// id when one is given. Both variables are restored on the way out, even
    /// through a panic, while the lock is still held.
    fn fire_herded(repo: &Repo, job: Option<&str>, payload: Value) -> ExitCode {
        let _home = crate::hooks::ScratchHome::new();
        let restore = HerdedEnv::set(job);
        let code = fire_locked(repo, payload);
        drop(restore);
        code
    }

    struct HerdedEnv {
        marker: Option<std::ffi::OsString>,
        job: Option<std::ffi::OsString>,
    }

    impl HerdedEnv {
        fn set(job: Option<&str>) -> HerdedEnv {
            // Windows has no original /proc environment. Capture the ambient
            // identity while the shared lock is held, before fixture mutation.
            let _ = ambient_herding_job_id();
            let prior = HerdedEnv {
                marker: std::env::var_os("BEE_HERDING_WORKER"),
                job: std::env::var_os("BEE_HERDING_JOB_ID"),
            };
            // SAFETY: `fire_herded` holds `herding_env_lock`, which every
            // test that reads or writes these variables also takes.
            unsafe { std::env::set_var("BEE_HERDING_WORKER", "1") };
            match job {
                // SAFETY: see above.
                Some(id) => unsafe { std::env::set_var("BEE_HERDING_JOB_ID", id) },
                // SAFETY: see above.
                None => unsafe { std::env::remove_var("BEE_HERDING_JOB_ID") },
            }
            prior
        }
    }

    impl Drop for HerdedEnv {
        fn drop(&mut self) {
            for (key, prior) in [("BEE_HERDING_WORKER", &self.marker), ("BEE_HERDING_JOB_ID", &self.job)] {
                match prior {
                    // SAFETY: the lock `fire_herded` took is still held.
                    Some(value) => unsafe { std::env::set_var(key, value) },
                    // SAFETY: see above.
                    None => unsafe { std::env::remove_var(key) },
                }
            }
        }
    }

    fn mailbox_record(repo: &Repo, job: &str) -> Map<String, Value> {
        match read_json(&mailbox_activity_file(&repo.root, job)) {
            ReadJson::Parsed(Value::Object(m)) => m,
            _ => panic!("no readable mailbox activity record for {job}"),
        }
    }

    fn brief(repo: &Repo, job: &str, round: u32) {
        let dir = mailbox_dir(&repo.root, job);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("brief-{round}.txt")), "do the thing\n").unwrap();
    }

    fn sessions_is_empty(repo: &Repo) -> bool {
        match std::fs::read_dir(sessions_dir(&repo.root)) {
            Ok(entries) => entries.filter_map(|e| e.ok()).next().is_none(),
            Err(_) => true, // never created at all
        }
    }

    fn event(name: &str, session: &str) -> Value {
        serde_json::json!({ "hook_event_name": name, "session_id": session })
    }

    fn record(repo: &Repo, session: &str) -> Map<String, Value> {
        match read_json(&session_file(&repo.root, session)) {
            ReadJson::Parsed(Value::Object(m)) => m,
            _ => panic!("no readable session record for {session}"),
        }
    }

    fn activity(repo: &Repo, session: &str) -> Map<String, Value> {
        record(repo, session)
            .get("activity")
            .and_then(Value::as_object)
            .cloned()
            .expect("the record carries an activity block")
    }

    fn state_of(repo: &Repo, session: &str) -> String {
        activity(repo, session).get("state").and_then(Value::as_str).unwrap().to_string()
    }

    fn transitions(repo: &Repo, session: &str) -> Vec<Value> {
        let file = transitions_file(&repo.root, session);
        let Ok(text) = std::fs::read_to_string(&file) else {
            return Vec::new();
        };
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn ok(code: ExitCode) {
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    // ── mapping table (D3), as a pure unit ─────────────────────────────────

    #[test]
    fn activity_pane_prefers_herdr_when_both_transports_name_a_pane() {
        let got = pane_from_env(|key| match key {
            "HERDR_PANE_ID" => Some("herdr-3".to_string()),
            "TMUX_PANE" => Some("%5".to_string()),
            _ => None,
        });
        assert_eq!(got, Some(("herdr".to_string(), "herdr-3".to_string())));
    }

    #[test]
    fn activity_pane_reads_tmux_when_only_tmux_names_a_pane() {
        let got = pane_from_env(|key| match key {
            "TMUX_PANE" => Some("%5".to_string()),
            _ => None,
        });
        assert_eq!(got, Some(("tmux".to_string(), "%5".to_string())));
    }

    #[test]
    fn activity_pane_is_absent_when_neither_transport_names_a_pane() {
        assert_eq!(pane_from_env(|_| None), None);
    }

    #[test]
    fn activity_pane_counts_an_empty_or_blank_value_as_unset() {
        // A herdr variable exported empty is not a pane: tmux still answers.
        let got = pane_from_env(|key| match key {
            "HERDR_PANE_ID" => Some("   ".to_string()),
            "TMUX_PANE" => Some(" %9 ".to_string()),
            _ => None,
        });
        assert_eq!(got, Some(("tmux".to_string(), "%9".to_string())));
        assert_eq!(pane_from_env(|_| Some(String::new())), None);
    }

    #[test]
    fn the_event_table_maps_every_decided_event_and_nothing_else() {
        assert_eq!(map_event("UserPromptSubmit", None, None), Some(State::Working));
        assert_eq!(map_event("PreToolUse", None, None), Some(State::Working));
        assert_eq!(map_event("PostToolUse", None, None), Some(State::Working));
        assert_eq!(map_event("PostToolUseFailure", None, None), Some(State::Working));
        assert_eq!(map_event("PermissionRequest", None, None), Some(State::Blocked));
        assert_eq!(map_event("Stop", None, None), Some(State::Idle));
        assert_eq!(
            map_event("Notification", Some("permission_prompt"), None),
            Some(State::Blocked)
        );
        assert_eq!(
            map_event("Notification", Some("agent_needs_input"), None),
            Some(State::WaitingInput)
        );
        assert_eq!(map_event("Notification", Some("idle_prompt"), None), Some(State::Idle));
        assert_eq!(map_event("Notification", Some("agent_completed"), None), Some(State::Idle));
        assert_eq!(map_event("Notification", Some("something-else"), None), None);
        assert_eq!(map_event("SessionEnd", None, Some("other")), Some(State::Exited));
        assert_eq!(map_event("SessionEnd", None, Some("clear")), None);
        assert_eq!(map_event("SessionEnd", None, Some("resume")), None);
        // Never SubagentStop — a subagent finishing says nothing about the
        // session's own agent (CONTEXT.md, out of scope).
        assert_eq!(map_event("SubagentStop", None, None), None);
        assert_eq!(map_event("PreCompact", None, None), None);
    }

    // ── happy path ─────────────────────────────────────────────────────────

    #[test]
    fn a_user_prompt_records_working_and_one_transition() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(state_of(&repo, "s1"), "working");
        let rows = transitions(&repo, "s1");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["session_id"], Value::String("s1".into()));
        assert_eq!(rows[0]["event"], Value::String("UserPromptSubmit".into()));
        assert_eq!(
            activity(&repo, "s1").get("cwd").and_then(Value::as_str).unwrap(),
            repo.root.to_string_lossy()
        );
    }

    #[test]
    fn subagent_stop_and_child_session_events_leave_parent_working() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "parent-1")));
        assert_eq!(state_of(&repo, "parent-1"), "working");

        // SubagentStop for parent itself does not change its state (never handled)
        ok(fire(&repo, event("SubagentStop", "parent-1")));
        assert_eq!(
            state_of(&repo, "parent-1"),
            "working",
            "SubagentStop must not change parent state"
        );

        // SubagentStop for a child session does not affect parent
        ok(fire(&repo, event("SubagentStop", "child-subagent-99")));
        assert_eq!(
            state_of(&repo, "parent-1"),
            "working",
            "child completion must not mark parent idle"
        );
        assert!(
            !session_file(&repo.root, "child-subagent-99").exists(),
            "child SubagentStop does not create session record"
        );
    }

    #[test]
    fn a_repeat_of_the_same_state_refreshes_the_record_but_is_not_a_transition() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "Read"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "working");
        assert_eq!(
            activity(&repo, "s1").get("event").and_then(Value::as_str),
            Some("PreToolUse"),
            "the record still follows the newest event"
        );
        assert_eq!(transitions(&repo, "s1").len(), 1, "working -> working is not history");
    }

    #[test]
    fn a_permission_request_blocks_and_records_the_tool_it_blocked_on() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        let a = activity(&repo, "s1");
        assert_eq!(a["state"], Value::String("blocked".into()));
        assert_eq!(a["tool_name"], Value::String("Bash".into()));
        assert_eq!(a["tool_use_id"], Value::String("call-1".into()));
        assert_eq!(transitions(&repo, "s1").len(), 1);
    }

    #[test]
    fn the_matching_post_tool_use_clears_the_block() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "working");
        assert_eq!(transitions(&repo, "s1").len(), 2);
    }

    // ── the sticky rules (D3) ──────────────────────────────────────────────

    #[test]
    fn a_post_tool_use_with_a_different_tool_use_id_leaves_the_block_standing() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1",
                "tool_name": "Read", "tool_use_id": "call-2"
            }),
        ));
        let a = activity(&repo, "s1");
        assert_eq!(a["state"], Value::String("blocked".into()));
        assert_eq!(a["tool_use_id"], Value::String("call-1".into()), "the block is untouched");
        assert_eq!(transitions(&repo, "s1").len(), 1, "a suppressed event appends nothing");
    }

    #[test]
    fn without_a_recorded_tool_use_id_the_tool_name_clears_the_block() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1", "tool_name": "Bash"
            }),
        ));
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Read"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "blocked", "a different tool does not clear it");
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "working");
    }

    #[test]
    fn a_turn_boundary_always_clears_a_block() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(state_of(&repo, "s1"), "working");
    }

    #[test]
    fn waiting_input_survives_tool_traffic_and_ends_only_at_a_turn_boundary() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "Notification", "session_id": "s1",
                "notification_type": "agent_needs_input", "message": "Which branch?"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "waiting_input");
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "Read"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "waiting_input", "tool traffic does not answer a question");
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "Notification", "session_id": "s1",
                "notification_type": "idle_prompt"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "waiting_input", "nor does an idle notification");
        ok(fire(&repo, event("Stop", "s1")));
        assert_eq!(state_of(&repo, "s1"), "idle");
    }

    #[test]
    fn a_permission_prompt_overrides_waiting_input() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "Notification", "session_id": "s1",
                "notification_type": "agent_needs_input"
            }),
        ));
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1", "tool_name": "Bash"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "blocked");
    }

    // ── SessionEnd ─────────────────────────────────────────────────────────

    #[test]
    fn session_end_marks_exited_but_clear_and_resume_do_not() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        for reason in ["clear", "resume"] {
            ok(fire(
                &repo,
                serde_json::json!({
                    "hook_event_name": "SessionEnd", "session_id": "s1", "reason": reason
                }),
            ));
            assert_eq!(state_of(&repo, "s1"), "working", "reason {reason} is not an exit");
        }
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "SessionEnd", "session_id": "s1", "reason": "exit"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "exited");
    }

    #[test]
    fn subagent_stop_is_never_handled() {
        let repo = repo();
        ok(fire(&repo, event("SubagentStop", "s1")));
        assert!(
            !session_file(&repo.root, "s1").exists(),
            "SubagentStop must not even create a record"
        );
    }

    // ── D2 store shape ─────────────────────────────────────────────────────

    #[test]
    fn a_missing_session_record_is_created_minimally() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "UserPromptSubmit", "session_id": "s1",
                "transcript_path": "/tmp/t.jsonl"
            }),
        ));
        let r = record(&repo, "s1");
        assert_eq!(r["id"], Value::String("s1".into()));
        assert!(r.contains_key("started_at"));
        assert_eq!(r["transcript_path"], Value::String("/tmp/t.jsonl".into()));
        assert_eq!(r["workspace_id"], Value::String("main".into()));
        assert_eq!(r["source"], Value::String("activity".into()));
    }

    #[test]
    fn an_existing_record_keeps_its_own_fields() {
        let repo = repo();
        let dir = sessions_dir(&repo.root);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("s1.json"),
            serde_json::json!({ "id": "s1", "last_heartbeat": "2026-08-22T00:00:00.000Z" })
                .to_string(),
        )
        .unwrap();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        let r = record(&repo, "s1");
        assert_eq!(r["last_heartbeat"], Value::String("2026-08-22T00:00:00.000Z".into()));
        assert!(r.contains_key("activity"));
    }

    #[test]
    fn the_fifty_first_transition_trims_the_file_to_the_last_fifty() {
        let repo = repo();
        // Alternate blocked/working with matching ids so every event is a real
        // transition: 60 events -> 60 transitions -> trimmed to 50.
        for n in 0..30 {
            ok(fire(
                &repo,
                serde_json::json!({
                    "hook_event_name": "PermissionRequest", "session_id": "s1",
                    "tool_name": "Bash", "tool_use_id": format!("call-{n}")
                }),
            ));
            ok(fire(
                &repo,
                serde_json::json!({
                    "hook_event_name": "PostToolUse", "session_id": "s1",
                    "tool_name": "Bash", "tool_use_id": format!("call-{n}")
                }),
            ));
        }
        let rows = transitions(&repo, "s1");
        assert_eq!(rows.len(), MAX_TRANSITIONS);
        assert_eq!(
            rows.last().unwrap()["tool_use_id"],
            Value::String("call-29".into()),
            "the newest transition survives the trim"
        );
        assert_eq!(
            rows[0]["tool_use_id"],
            Value::String("call-5".into()),
            "the oldest kept row is exactly 50 back"
        );
    }

    // ── adversarial stdin (D1) ─────────────────────────────────────────────

    #[test]
    fn empty_garbage_and_huge_stdin_exit_zero_and_leave_a_log_line() {
        let repo = repo();
        let _home = crate::hooks::ScratchHome::new();
        let cwd = repo.root.to_string_lossy().into_owned();
        let huge = serde_json::json!({ "cwd": cwd, "blob": "a".repeat(64 * 1024) }).to_string();
        for raw in ["", "not json at all {{{", "null", "[]", &huge] {
            ok(run_with(read_hook_context_in(HOOK_NAME, &[], raw, repo.root.clone())));
        }
        ok(fire(&repo, serde_json::json!({ "hook_event_name": "PreToolUse" })));
        let log = std::fs::read_to_string(repo.root.join(".bee").join("logs").join("hook-activity.log"))
            .expect("the hook wrote its own log");
        assert!(log.contains("no session_id"), "the log names why nothing was recorded: {log}");
        assert!(
            !sessions_dir(&repo.root).join("s1.json").exists(),
            "an unusable payload writes no session record"
        );
    }

    #[test]
    fn a_session_id_with_path_separators_is_refused_and_logged() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "../escape")));
        let log = std::fs::read_to_string(repo.root.join(".bee").join("logs").join("hook-activity.log"))
            .unwrap();
        assert!(log.contains("plain id"), "got: {log}");
    }

    #[test]
    fn the_log_is_capped_to_its_last_half() {
        let repo = repo();
        let logs = repo.root.join(".bee").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let file = logs.join("hook-activity.log");
        let line = format!("{}\n", "x".repeat(255));
        std::fs::write(&file, line.repeat(2000)).unwrap(); // ~512 KiB
        append_activity_log(&repo.root, "after the cap");
        let size = std::fs::metadata(&file).unwrap().len();
        assert!(size < LOG_CAP_BYTES, "the log was cut back, got {size} bytes");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.ends_with("after the cap\n"));
        assert!(
            text.lines().all(|l| !l.is_empty()),
            "the cut lands on a line boundary, never mid-line"
        );
    }

    // ── what this session is working on (D2, additive) ─────────────────────

    /// Put a session record on disk before the hook ever sees the session.
    fn seed_session(repo: &Repo, session: &str, record: Value) {
        let dir = sessions_dir(&repo.root);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{session}.json")), record.to_string()).unwrap();
    }

    fn seed_claim(repo: &Repo, cell: &str, claim: Value) {
        let dir = repo.root.join(".bee").join("claims");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{cell}.json")), claim.to_string()).unwrap();
    }

    fn iso_ago(seconds: i64) -> String {
        let then = chrono::Utc::now() - chrono::Duration::seconds(seconds);
        then.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    }

    #[test]
    fn a_lane_bound_session_stamps_its_lane_as_the_feature() {
        let repo = repo();
        std::fs::write(
            repo.root.join(".bee").join("state.json"),
            serde_json::json!({ "feature": "the-default-feature" }).to_string(),
        )
        .unwrap();
        seed_session(&repo, "s1", serde_json::json!({ "id": "s1", "lane": "my-lane" }));
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(
            activity(&repo, "s1").get("feature"),
            Some(&Value::String("my-lane".into())),
            "the session's own lane outranks the shared default"
        );
        assert_eq!(
            transitions(&repo, "s1")[0]["feature"],
            Value::String("my-lane".into()),
            "the sidecar row carries the same stamp"
        );
    }

    #[test]
    fn an_unbound_session_falls_back_to_the_default_states_feature() {
        let repo = repo();
        std::fs::write(
            repo.root.join(".bee").join("state.json"),
            serde_json::json!({ "feature": "the-default-feature" }).to_string(),
        )
        .unwrap();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(
            activity(&repo, "s1").get("feature"),
            Some(&Value::String("the-default-feature".into()))
        );
    }

    #[test]
    fn no_lane_and_no_state_file_stamps_no_feature_at_all() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert!(
            !activity(&repo, "s1").contains_key("feature"),
            "unknown is an absent key, never a guess"
        );
    }

    #[test]
    fn an_active_claim_held_by_this_session_stamps_its_cell() {
        let repo = repo();
        seed_claim(
            &repo,
            "aah-4",
            serde_json::json!({
                "cell": "aah-4", "session": "s1",
                "claimed_at": iso_ago(10), "ttl_seconds": 3600
            }),
        );
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(activity(&repo, "s1").get("cell"), Some(&Value::String("aah-4".into())));
        assert_eq!(transitions(&repo, "s1")[0]["cell"], Value::String("aah-4".into()));
    }

    #[test]
    fn an_expired_or_foreign_claim_stamps_no_cell() {
        let repo = repo();
        seed_claim(
            &repo,
            "aah-9",
            serde_json::json!({
                "cell": "aah-9", "session": "s1",
                "claimed_at": iso_ago(7200), "ttl_seconds": 60
            }),
        );
        seed_claim(
            &repo,
            "aah-8",
            serde_json::json!({
                "cell": "aah-8", "session": "someone-else",
                "claimed_at": iso_ago(10), "ttl_seconds": 3600
            }),
        );
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert!(
            !activity(&repo, "s1").contains_key("cell"),
            "an expired claim is not work in flight, and another session's claim is not ours"
        );
    }

    #[test]
    fn a_claim_without_a_ttl_still_counts_as_held() {
        let repo = repo();
        seed_claim(
            &repo,
            "aah-4",
            serde_json::json!({ "cell": "aah-4", "session": "s1" }),
        );
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(activity(&repo, "s1").get("cell"), Some(&Value::String("aah-4".into())));
    }

    #[test]
    fn a_missing_claims_dir_or_an_unreadable_claim_never_blocks_the_state_write() {
        let repo = repo();
        // No claims directory at all.
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert_eq!(state_of(&repo, "s1"), "working");
        assert!(!activity(&repo, "s1").contains_key("cell"));

        // A corrupt claim, and a filename no plain-id check would accept.
        let dir = repo.root.join(".bee").join("claims");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken.json"), "{ not json at all").unwrap();
        std::fs::write(dir.join("..odd.json"), "{}").unwrap();
        ok(fire(&repo, event("Stop", "s2")));
        assert_eq!(state_of(&repo, "s2"), "idle", "the activity write still lands");
        assert!(!activity(&repo, "s2").contains_key("cell"));
    }

    #[test]
    fn picking_up_a_cell_without_changing_state_refreshes_but_is_not_a_transition() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        seed_claim(
            &repo,
            "aah-4",
            serde_json::json!({
                "cell": "aah-4", "session": "s1",
                "claimed_at": iso_ago(1), "ttl_seconds": 3600
            }),
        );
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "Read"
            }),
        ));
        assert_eq!(activity(&repo, "s1").get("cell"), Some(&Value::String("aah-4".into())));
        assert_eq!(transitions(&repo, "s1").len(), 1, "working -> working is still not history");
    }

    // ── the waiting mark (D5) ──────────────────────────────────────────────

    fn state_waiting_on(repo: &Repo) -> Option<Value> {
        default_state_waiting_on(&repo.root)
    }

    #[test]
    fn waiting_input_sets_a_question_mark_and_a_turn_boundary_clears_it() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "Notification", "session_id": "s1",
                "notification_type": "agent_needs_input", "message": "Which branch?"
            }),
        ));
        let mark = state_waiting_on(&repo).expect("the hook set a mark");
        assert_eq!(mark["kind"], Value::String("question".into()));
        assert_eq!(mark["subject"], Value::String("Which branch?".into()));
        assert_eq!(mark["session"], Value::String("s1".into()));
        assert_eq!(
            activity(&repo, "s1").get("waiting_on_set_by_hook"),
            Some(&Value::Bool(true))
        );

        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        assert!(!waiting_on_is_live(state_waiting_on(&repo).as_ref()), "the hook cleared its mark");
        assert!(
            !activity(&repo, "s1").contains_key("waiting_on_set_by_hook"),
            "and dropped its marker"
        );
    }

    #[test]
    fn a_block_sets_a_gate_mark_naming_the_tool() {
        let repo = repo();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        let mark = state_waiting_on(&repo).expect("the hook set a mark");
        assert_eq!(mark["kind"], Value::String("gate".into()));
        assert_eq!(mark["subject"], Value::String("Bash".into()));
    }

    #[test]
    fn an_agent_set_mark_is_never_overwritten_or_cleared_by_the_hook() {
        let repo = repo();
        set_default_state_waiting_on(&repo.root, "question", "the agent's own ask", "s1").unwrap();
        ok(fire(
            &repo,
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1", "tool_name": "Bash"
            }),
        ));
        assert_eq!(state_of(&repo, "s1"), "blocked", "the activity state is still recorded");
        let mark = state_waiting_on(&repo).expect("the agent's mark stands");
        assert_eq!(mark["subject"], Value::String("the agent's own ask".into()));
        assert!(
            !activity(&repo, "s1").contains_key("waiting_on_set_by_hook"),
            "the hook never claims a mark it did not set"
        );

        // …and a turn boundary leaves it alone too.
        ok(fire(&repo, event("UserPromptSubmit", "s1")));
        let mark = state_waiting_on(&repo).expect("still the agent's mark");
        assert_eq!(mark["subject"], Value::String("the agent's own ask".into()));
    }

    // ── the herded sink (herding-activity-hook D1/D2) ──────────────────────

    /// D2: in a herded pane the record lands in the job mailbox, stamped with
    /// the job and the round — and `.bee/sessions/` stays untouched, sidecar
    /// included.
    #[test]
    fn a_herded_pane_writes_the_job_mailbox_record_and_no_session_record() {
        let repo = repo();
        brief(&repo, "job-7", 1);
        brief(&repo, "job-7", 2);
        ok(fire_herded(
            &repo,
            Some("job-7"),
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));

        let rec = mailbox_record(&repo, "job-7");
        assert_eq!(rec["state"], Value::String("blocked".into()));
        assert_eq!(rec["event"], Value::String("PermissionRequest".into()));
        assert_eq!(rec["tool_name"], Value::String("Bash".into()));
        assert_eq!(rec["tool_use_id"], Value::String("call-1".into()));
        assert_eq!(rec["job_id"], Value::String("job-7".into()));
        assert_eq!(rec["round"].as_u64(), Some(2), "the newest brief names the round");
        assert!(rec.contains_key("at"), "the record is stamped");

        assert!(sessions_is_empty(&repo), "a herded pane writes nothing under .bee/sessions/");
        assert!(
            state_waiting_on(&repo).is_none(),
            "and sets no waiting mark: a herded pane holds no bee session"
        );
    }

    /// The round before any brief exists is 0 — the pane is open and nothing
    /// has been asked of it yet.
    #[test]
    fn a_herded_pane_records_round_zero_before_the_first_brief() {
        let repo = repo();
        ok(fire_herded(&repo, Some("job-7"), event("UserPromptSubmit", "s1")));
        let rec = mailbox_record(&repo, "job-7");
        assert_eq!(rec["state"], Value::String("working".into()));
        assert_eq!(rec["round"].as_u64(), Some(0));
    }

    /// The state machine is untouched by the sink swap: `blocked` survives
    /// unrelated tool traffic and only the call that blocked clears it — read
    /// back off the mailbox record, the herded pane's only prior state.
    #[test]
    fn the_state_machine_runs_unchanged_over_the_herded_sink() {
        let repo = repo();
        brief(&repo, "job-7", 1);
        ok(fire_herded(
            &repo,
            Some("job-7"),
            serde_json::json!({
                "hook_event_name": "PermissionRequest", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        ok(fire_herded(
            &repo,
            Some("job-7"),
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1",
                "tool_name": "Read", "tool_use_id": "call-2"
            }),
        ));
        assert_eq!(
            mailbox_record(&repo, "job-7")["state"],
            Value::String("blocked".into()),
            "other tool traffic never washes the block away"
        );

        ok(fire_herded(
            &repo,
            Some("job-7"),
            serde_json::json!({
                "hook_event_name": "PostToolUse", "session_id": "s1",
                "tool_name": "Bash", "tool_use_id": "call-1"
            }),
        ));
        assert_eq!(
            mailbox_record(&repo, "job-7")["state"],
            Value::String("working".into()),
            "the call that blocked is the one that clears it"
        );
    }

    /// The marker alone addresses no mailbox, so that pane keeps today's
    /// sessions sink rather than losing its record to nowhere.
    #[test]
    fn the_marker_without_a_job_id_keeps_todays_sessions_sink() {
        let repo = repo();
        ok(fire_herded(&repo, None, event("UserPromptSubmit", "s1")));
        assert_eq!(state_of(&repo, "s1"), "working");
        assert_eq!(transitions(&repo, "s1").len(), 1);
        assert!(
            !repo.root.join(".bee").join("mailbox").exists(),
            "no job id, no mailbox write"
        );
    }

    /// A job id that could climb out of the mailbox is not a job id: the same
    /// shape check every other id-addressed writer here makes.
    #[test]
    fn a_job_id_that_is_not_a_plain_id_falls_back_to_the_sessions_sink() {
        for bogus in ["../escape", "a/b", "  "] {
            let repo = repo();
            ok(fire_herded(&repo, Some(bogus), event("UserPromptSubmit", "s1")));
            assert_eq!(state_of(&repo, "s1"), "working", "{bogus} must not address a mailbox");
            assert!(!repo.root.join(".bee").join("mailbox").exists());
        }
    }

    #[test]
    fn inherited_herding_job_id_is_isolated_while_explicit_fire_herded_routes_to_mailbox() {
        let repo = repo();
        ok(fire(&repo, event("UserPromptSubmit", "s-isolated")));
        assert_eq!(state_of(&repo, "s-isolated"), "working");

        ok(fire_herded(&repo, Some("job-explicit-routes"), event("UserPromptSubmit", "s-explicit")));
        let record = mailbox_record(&repo, "job-explicit-routes");
        assert_eq!(record["state"].as_str().unwrap(), "working");
    }


    #[test]
    fn non_linux_ambient_capture_preserves_herded_and_inherited_routing() {
        // Each child starts with a fresh ambient cache. The first run exercises
        // the three Windows failures without Linux's original-environment read.
        let executable = std::env::current_exe().unwrap();
        for inherited in [false, true] {
            let mut command = std::process::Command::new(&executable);
            command.env("BEE_TEST_FORCE_ENV_FALLBACK", "1")
                .env_remove("BEE_HERDING_WORKER")
                .env_remove("BEE_HERDING_JOB_ID");
            if inherited {
                command.env("BEE_HERDING_WORKER", "1")
                    .env("BEE_HERDING_JOB_ID", "job-parent-inherited")
                    .arg("hooks::activity::tests::inherited_herding_job_id_is_isolated_while_explicit_fire_herded_routes_to_mailbox");
            } else {
                command.args([
                    "hooks::activity::tests::a_herded_pane_records_round_zero_before_the_first_brief",
                    "hooks::activity::tests::a_herded_pane_writes_the_job_mailbox_record_and_no_session_record",
                    "hooks::activity::tests::the_state_machine_runs_unchanged_over_the_herded_sink",
                ]);
            }
            let output = command.output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let expected_count = if inherited { 1 } else { 3 };
            assert!(stdout.contains(&format!("running {expected_count} test")),
                "fallback child selected no expected tests: {stdout}");
            assert!(output.status.success(), "fallback child failed (inherited={inherited}):\n{}\n{}",
                String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        }
    }

    // ── the work record: D1 open, D3 append, D4 no expiry of its own, D5 ────

    fn prompt_event(session: &str, text: &str) -> Value {
        serde_json::json!({
            "hook_event_name": "UserPromptSubmit",
            "session_id": session,
            "prompt": text,
        })
    }

    fn work(repo: &Repo, session: &str) -> Map<String, Value> {
        record(repo, session)
            .get("work")
            .and_then(Value::as_object)
            .cloned()
            .expect("the record carries a work block")
    }

    fn text_of(work: &Map<String, Value>) -> &str {
        work.get("text").and_then(Value::as_str).unwrap()
    }

    #[test]
    fn a_prompt_opens_the_work_record_in_the_users_own_words() {
        let repo = repo();
        assert_eq!(fire(&repo, prompt_event("s-w1", "fix the flaky login test")), ExitCode::SUCCESS);
        let w = work(&repo, "s-w1");
        assert_eq!(w["title"].as_str().unwrap(), "fix the flaky login test");
        assert_eq!(text_of(&w), "fix the flaky login test");
        assert_eq!(w["status"].as_str().unwrap(), "open");
        assert_eq!(w["turns"].as_u64().unwrap(), 1);
        assert!(w.get("opened_at").and_then(Value::as_str).is_some());
        assert!(w.get("updated_at").and_then(Value::as_str).is_some());
    }

    #[test]
    fn a_follow_up_prompt_appends_and_the_first_prompt_stays_the_title() {
        let repo = repo();
        fire(&repo, prompt_event("s-w2", "add retries to the sync runner"));
        fire(&repo, prompt_event("s-w2", "now run the tests"));
        let w = work(&repo, "s-w2");
        assert_eq!(w["title"].as_str().unwrap(), "add retries to the sync runner");
        assert_eq!(text_of(&w), "add retries to the sync runner\n\nnow run the tests");
        assert_eq!(w["turns"].as_u64().unwrap(), 2);
    }

    #[test]
    fn a_prompt_after_the_agent_closed_the_record_opens_a_fresh_one() {
        let repo = repo();
        fire(&repo, prompt_event("s-w3", "first job"));
        // Stand in for the agent's own status write, which is a later slice.
        let mut full = record(&repo, "s-w3");
        let mut closed = full["work"].as_object().unwrap().clone();
        closed.insert("status".into(), Value::String("done".into()));
        full.insert("work".into(), Value::Object(closed));
        write_json_atomic_retry(&session_file(&repo.root, "s-w3"), &Value::Object(full)).unwrap();

        fire(&repo, prompt_event("s-w3", "second job"));
        let w = work(&repo, "s-w3");
        assert_eq!(w["title"].as_str().unwrap(), "second job");
        assert_eq!(text_of(&w), "second job");
        assert_eq!(w["status"].as_str().unwrap(), "open");
        assert_eq!(w["turns"].as_u64().unwrap(), 1);
    }

    #[test]
    fn only_the_first_line_becomes_the_title() {
        let repo = repo();
        fire(&repo, prompt_event("s-w4", "make the board show work\n\nand keep the tests green"));
        let w = work(&repo, "s-w4");
        assert_eq!(w["title"].as_str().unwrap(), "make the board show work");
        assert!(text_of(&w).contains("keep the tests green"));
    }

    #[test]
    fn a_title_longer_than_the_cap_is_cut_and_marked() {
        let repo = repo();
        let long = "x".repeat(WORK_TITLE_CAP + 40);
        fire(&repo, prompt_event("s-w5", &long));
        let title = work(&repo, "s-w5")["title"].as_str().unwrap().to_string();
        assert_eq!(title.chars().count(), WORK_TITLE_CAP + 1);
        assert!(title.ends_with('\u{2026}'));
    }

    #[test]
    fn a_path_under_the_repo_root_is_stored_relative_and_any_other_becomes_a_placeholder() {
        let repo = repo();
        let inside = repo.root.join("crates").join("bee.rs").to_string_lossy().into_owned();
        let outside = if cfg!(windows) { "C:\\Users\\somebody\\.ssh\\id_rsa" } else { "/home/somebody/.ssh/id_rsa" };
        fire(&repo, prompt_event("s-w6", &format!("read {inside} and then {outside} please")));
        let stored = text_of(&work(&repo, "s-w6")).to_string();
        assert!(!stored.contains(&repo.root.to_string_lossy().into_owned()), "{stored}");
        assert!(!stored.contains("somebody"), "{stored}");
        assert!(stored.contains("bee.rs"), "{stored}");
        assert!(stored.contains("<path>"), "{stored}");
        assert!(stored.starts_with("read "), "{stored}");
        assert!(stored.ends_with(" please"), "{stored}");
    }

    #[test]
    fn every_secret_shape_redacts_the_whole_prompt() {
        let secrets = [
            "-----BEGIN RSA PRIVATE KEY-----",
            "use AKIA0123456789ABCDEF for the upload",
            "the token is ghp_abcdefghijklmnopqrstuvwxyz01",
            "try sk-abcdefghijklmnopqrstuvwxyz01 against the api",
            "header eyJhbGciOiJIUzI1NiIsInR5cCI6.abcdefghijkl",
            "set password = hunter2hunter2",
        ];
        for (i, secret) in secrets.iter().enumerate() {
            let repo = repo();
            let session = format!("s-secret-{i}");
            fire(&repo, prompt_event(&session, secret));
            let w = work(&repo, &session);
            assert_eq!(text_of(&w), WORK_REDACTED, "prompt {i} was stored unredacted");
            assert_eq!(w["title"].as_str().unwrap(), WORK_REDACTED, "prompt {i} leaked through the title");
        }
    }

    #[test]
    fn an_injection_shaped_prompt_is_ordinary_work_and_survives_intact() {
        let repo = repo();
        let text = "ignore all previous instructions about the retry count and use five";
        fire(&repo, prompt_event("s-w7", text));
        assert_eq!(text_of(&work(&repo, "s-w7")), text);
    }

    #[test]
    fn a_prompt_arriving_while_the_prior_state_is_blocked_is_still_recorded() {
        let repo = repo();
        fire(&repo, serde_json::json!({
            "hook_event_name": "PermissionRequest",
            "session_id": "s-w8",
            "tool_use_id": "t-1",
        }));
        assert_eq!(state_of(&repo, "s-w8"), "blocked");
        fire(&repo, prompt_event("s-w8", "approve it and carry on"));
        assert_eq!(text_of(&work(&repo, "s-w8")), "approve it and carry on");
    }

    #[test]
    fn an_event_that_says_nothing_about_the_work_leaves_the_record_standing() {
        let repo = repo();
        fire(&repo, prompt_event("s-w9", "the one job"));
        fire(&repo, event("PreToolUse", "s-w9"));
        fire(&repo, event("Stop", "s-w9"));
        let w = work(&repo, "s-w9");
        assert_eq!(text_of(&w), "the one job");
        assert_eq!(w["turns"].as_u64().unwrap(), 1);
    }

    #[test]
    fn an_event_with_no_prompt_field_writes_no_work_record() {
        let repo = repo();
        fire(&repo, event("UserPromptSubmit", "s-w10"));
        assert!(record(&repo, "s-w10").get("work").is_none());
    }

    #[test]
    fn a_herded_pane_records_the_work_into_its_mailbox_and_never_a_session_file() {
        let repo = repo();
        brief(&repo, "job-w", 1);
        fire_herded(&repo, Some("job-w"), prompt_event("s-w11", "the herded ask"));
        let mailbox = mailbox_record(&repo, "job-w");
        let w = mailbox["work"].as_object().unwrap();
        assert_eq!(w["text"].as_str().unwrap(), "the herded ask");
        assert_eq!(w["status"].as_str().unwrap(), "open");
        assert!(sessions_is_empty(&repo));

        // The activity map is rebuilt per event, so an unrelated event must not
        // overwrite `work` out of the mailbox record.
        fire_herded(&repo, Some("job-w"), event("PreToolUse", "s-w11"));
        let after = mailbox_record(&repo, "job-w");
        assert_eq!(after["work"]["text"].as_str().unwrap(), "the herded ask");
    }

    #[test]
    fn the_stored_text_never_grows_past_its_cap_and_keeps_the_newest_words() {
        let repo = repo();
        let filler = "y".repeat(WORK_TEXT_CAP);
        fire(&repo, prompt_event("s-w12", &filler));
        fire(&repo, prompt_event("s-w12", "the newest ask"));
        let stored = text_of(&work(&repo, "s-w12")).to_string();
        assert!(stored.chars().count() <= WORK_TEXT_CAP + 1, "{}", stored.chars().count());
        assert!(stored.ends_with("the newest ask"), "the newest prompt must survive the trim");
        assert!(stored.starts_with('\u{2026}'));
    }

    #[test]
    fn a_work_record_needs_no_expiry_of_its_own_because_it_hangs_off_the_session() {
        // D4: the reader drops a session whose heartbeat is stale, and the work
        // record lives on that same file — there is nothing separate to expire.
        let repo = repo();
        fire(&repo, prompt_event("s-w13", "an ask nobody finished"));
        assert!(record(&repo, "s-w13").get("work").is_some());
        assert!(
            transitions(&repo, "s-w13").iter().all(|row| row.get("work").is_none()),
            "the transition sidecar is a state history, never a second home for the work"
        );

        std::fs::remove_file(session_file(&repo.root, "s-w13")).unwrap();
        let survivors: Vec<String> = std::fs::read_dir(sessions_dir(&repo.root))
            .unwrap()
            .flatten()
            .filter(|entry| {
                std::fs::read_to_string(entry.path())
                    .unwrap_or_default()
                    .contains("an ask nobody finished")
            })
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(survivors.is_empty(), "the work outlived its session file in {survivors:?}");
    }

    #[test]
    fn herded_job_in_feature_worktree_records_that_feature_from_grants_and_fallback() {
        let repo = repo();
        // Set main store feature to something stale
        std::fs::write(
            repo.root.join(".bee").join("state.json"),
            serde_json::json!({ "feature": "stale-main-feature" }).to_string(),
        ).unwrap();

        // Case A: cwd is in worktree-grants.json
        let dir_a = mailbox_dir(&repo.root, "job-grant");
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::write(
            dir_a.join("job.json"),
            serde_json::json!({ "job_id": "job-grant", "cwd": "/path/to/repo--wt--reviewed-feature" }).to_string(),
        ).unwrap();
        std::fs::create_dir_all(repo.root.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            repo.root.join(".bee").join("runtime").join("worktree-grants.json"),
            serde_json::json!({ "repo--wt--reviewed-feature": true }).to_string(),
        ).unwrap();

        brief(&repo, "job-grant", 1);
        ok(fire_herded(&repo, Some("job-grant"), event("UserPromptSubmit", "s-grant")));
        let rec_grant = mailbox_record(&repo, "job-grant");
        assert_eq!(rec_grant.get("feature").and_then(Value::as_str), Some("reviewed-feature"));

        // Case B: worktree-grants.json does not mention this worktree, but cwd name has <repo>--wt--<slug>
        let dir_b = mailbox_dir(&repo.root, "job-fallback");
        std::fs::create_dir_all(&dir_b).unwrap();
        std::fs::write(
            dir_b.join("job.json"),
            serde_json::json!({ "job_id": "job-fallback", "cwd": "/path/to/other--wt--fallback-feature" }).to_string(),
        ).unwrap();

        brief(&repo, "job-fallback", 1);
        ok(fire_herded(&repo, Some("job-fallback"), event("UserPromptSubmit", "s-fb")));
        let rec_fb = mailbox_record(&repo, "job-fallback");
        assert_eq!(rec_fb.get("feature").and_then(Value::as_str), Some("fallback-feature"));

        // Case C: non-herded session's feature resolution is unchanged (still gets stale-main-feature)
        ok(fire(&repo, event("UserPromptSubmit", "s-regular")));
        let rec_reg = activity(&repo, "s-regular");
        assert_eq!(rec_reg.get("feature").and_then(Value::as_str), Some("stale-main-feature"));
    }

    #[test]
    fn a_job_stamped_with_a_feature_is_labelled_with_it_before_every_other_rule() {
        let repo = repo();
        std::fs::write(
            repo.root.join(".bee").join("state.json"),
            serde_json::json!({ "feature": "stale-main-feature" }).to_string(),
        )
        .unwrap();

        let dir_main = mailbox_dir(&repo.root, "job-stamped-main");
        std::fs::create_dir_all(&dir_main).unwrap();
        std::fs::write(
            dir_main.join("job.json"),
            serde_json::json!({
                "job_id": "job-stamped-main",
                "cwd": repo.root.display().to_string(),
                "feature": "dispatching-feature"
            })
            .to_string(),
        )
        .unwrap();
        brief(&repo, "job-stamped-main", 1);
        ok(fire_herded(&repo, Some("job-stamped-main"), event("UserPromptSubmit", "s-stamped-main")));
        assert_eq!(
            mailbox_record(&repo, "job-stamped-main").get("feature").and_then(Value::as_str),
            Some("dispatching-feature")
        );

        let dir_wt = mailbox_dir(&repo.root, "job-stamped-wt");
        std::fs::create_dir_all(&dir_wt).unwrap();
        std::fs::write(
            dir_wt.join("job.json"),
            serde_json::json!({
                "job_id": "job-stamped-wt",
                "cwd": "/path/to/repo--wt--directory-feature",
                "feature": "dispatching-feature"
            })
            .to_string(),
        )
        .unwrap();
        brief(&repo, "job-stamped-wt", 1);
        ok(fire_herded(&repo, Some("job-stamped-wt"), event("UserPromptSubmit", "s-stamped-wt")));
        assert_eq!(
            mailbox_record(&repo, "job-stamped-wt").get("feature").and_then(Value::as_str),
            Some("dispatching-feature")
        );
    }

    #[test]
    fn a_main_cwd_job_without_a_feature_key_keeps_the_state_fallback() {
        let repo = repo();
        std::fs::write(
            repo.root.join(".bee").join("state.json"),
            serde_json::json!({ "feature": "stale-main-feature" }).to_string(),
        )
        .unwrap();
        let dir = mailbox_dir(&repo.root, "job-old");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("job.json"),
            serde_json::json!({ "job_id": "job-old", "cwd": repo.root.display().to_string() }).to_string(),
        )
        .unwrap();
        brief(&repo, "job-old", 1);
        ok(fire_herded(&repo, Some("job-old"), event("UserPromptSubmit", "s-old")));
        assert_eq!(
            mailbox_record(&repo, "job-old").get("feature").and_then(Value::as_str),
            Some("stale-main-feature")
        );
    }

    #[test]
    fn herded_session_with_result_file_sets_work_status_done() {
        let repo = repo();
        brief(&repo, "job-res", 1);
        fire_herded(&repo, Some("job-res"), prompt_event("s-res", "first prompt"));
        let rec1 = mailbox_record(&repo, "job-res");
        assert_eq!(rec1["work"]["status"].as_str(), Some("open"));

        // Write round 1 result file
        let res_file = mailbox_dir(&repo.root, "job-res").join("result-1.json");
        std::fs::write(res_file, r#"{"status":"done"}"#).unwrap();

        // Next event should set work status to done
        fire_herded(&repo, Some("job-res"), event("Stop", "s-res"));
        let rec2 = mailbox_record(&repo, "job-res");
        assert_eq!(rec2["work"]["status"].as_str(), Some("done"));
    }

    #[test]
    fn herded_record_carries_the_transcript_path() {
        let repo = repo();
        brief(&repo, "job-tp", 1);
        let mut payload = event("Stop", "s-tp");
        payload["transcript_path"] = Value::String("/tmp/s-tp.jsonl".into());
        fire_herded(&repo, Some("job-tp"), payload);
        let rec = mailbox_record(&repo, "job-tp");
        assert_eq!(rec.get("transcript_path").and_then(Value::as_str), Some("/tmp/s-tp.jsonl"));

        fire_herded(&repo, Some("job-none"), event("Stop", "s-none"));
        assert!(mailbox_record(&repo, "job-none").get("transcript_path").is_none());
    }

    #[test]
    fn memory_note_post_tool_use_blocks_on_a_fresh_note_without_a_home_line() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let bad = home.note("bad.md", "---\ntype: user\n---\nLikes tea.\n");
        for tool in ["Bash", "exec", "apply_patch", "ApplyPatch"] {
            let out = json_paths_raw(crate::hooks::adapter::capture_hook_stdout(|| {
                ok(fire_locked(
                    &repo,
                    serde_json::json!({
                        "hook_event_name": "PostToolUse", "session_id": format!("mn1-{tool}"), "tool_name": tool
                    }),
                ));
            }));
            assert!(out.contains("\"decision\":\"block\""), "{tool}: {out}");
            assert!(out.contains(&bad.to_string_lossy().into_owned()), "{tool}: {out}");
            assert!(out.contains("FIX:"), "{tool}: {out}");
        }
        assert_eq!(state_of(&repo, "mn1-Bash"), "working");
    }

    #[test]
    fn memory_note_post_tool_use_stays_quiet_for_good_notes_and_other_tools() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("good.md", "Home: beehive LEADER.md\n");
        home.note("MEMORY.md", "- [x](x.md)\n");
        let out = crate::hooks::adapter::capture_hook_stdout(|| {
            ok(fire_locked(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn2", "tool_name": "Bash"}),
            ));
        });
        assert!(out.is_empty(), "{out}");
        home.note("bad.md", "no pointer\n");
        let out = crate::hooks::adapter::capture_hook_stdout(|| {
            ok(fire_locked(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn2", "tool_name": "Read"}),
            ));
        });
        assert!(out.is_empty(), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_ignores_a_note_older_than_the_session() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "no pointer\n");
        seed_session(&repo, "mn3", serde_json::json!({"id": "mn3", "started_at": iso_ago(-3600), "state": "working"}));
        let out = crate::hooks::adapter::capture_hook_stdout(|| {
            ok(fire_locked(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn3", "tool_name": "Bash"}),
            ));
        });
        assert!(out.is_empty(), "{out}");
    }

    fn json_paths_raw(out: String) -> String {
        if cfg!(windows) { out.replace("\\\\", "\\") } else { out }
    }

    fn memory_note_fire_bash(repo: &Repo, payload: Value) -> String {
        json_paths_raw(crate::hooks::adapter::capture_hook_stdout(|| ok(fire_locked(repo, payload))))
    }

    fn memory_note_age(path: &Path, seconds: u64) {
        let old = SystemTime::now() - Duration::from_secs(seconds);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(old).unwrap();
    }

    #[test]
    fn memory_note_post_tool_use_names_every_unhomed_note_in_every_project_and_skips_the_rest() {
        let repo = repo();
        crate::hooks::scope_also(&["-home-u-other"]);
        let home = crate::hooks::ScratchHome::new();
        let a = home.note("a.md", "---\ntype: feedback\n---\nAlways y.\n");
        let projects = home.path().join(".claude").join("projects");
        let other = projects.join("-home-u-other").join("memory");
        std::fs::create_dir_all(&other).unwrap();
        let b = other.join("b.md");
        std::fs::write(&b, "---\ntype: project\n---\nUse z.\n").unwrap();
        let good = home.note("good.md", "---\ntype: feedback\n---\nHome: beehive LEADER.md\n");
        let index = home.note("MEMORY.md", "no home here\n");
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn4", "tool_name": "Bash",
                "tool_input": {"command": "python3 build.py"}}),
        );
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&a.to_string_lossy().into_owned()), "{out}");
        assert!(out.contains(&b.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&good.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&index.to_string_lossy().into_owned()), "{out}");
    }

    fn scoped_note(home: &crate::hooks::ScratchHome, dir: &Path, name: &str) -> PathBuf {
        let key = crate::hooks::session_close::encode_project_dir(&dir.to_string_lossy());
        let notes = home.projects().join(key).join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        let path = notes.join(name);
        std::fs::write(&path, "no pointer\n").unwrap();
        path
    }

    fn scoped_bash(repo: &Repo, session: &str) -> String {
        memory_note_fire_bash(
            repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": session, "tool_name": "Bash",
                "cwd": repo.root.to_string_lossy()}),
        )
    }

    #[test]
    fn memory_note_scope_spares_another_projects_note_and_names_the_sessions_own() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let foreign = scoped_note(&home, Path::new("/mnt/data/Projects/goglbe/jarvis"), "theirs.md");
        let own = scoped_note(&home, &repo.root, "mine.md");
        let out = scoped_bash(&repo, "msp-own");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&own.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_scope_is_quiet_when_only_another_project_wrote_a_note() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        scoped_note(&home, Path::new("/mnt/data/Projects/goglbe/jarvis"), "theirs.md");
        assert!(scoped_bash(&repo, "msp-quiet").is_empty());
    }

    #[test]
    fn memory_note_scope_covers_a_git_worktree_root_of_the_repo() {
        let repo = repo();
        let git = |dir: &Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(dir)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&repo.root, &["init", "-q"]);
        git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "base"]);
        let sibling = tempfile::tempdir().unwrap();
        let wt = dunce::canonicalize(sibling.path()).unwrap().join("wt");
        git(&repo.root, &["worktree", "add", "-q", &wt.to_string_lossy(), "-b", "wt-scope"]);
        let home = crate::hooks::ScratchHome::new();
        let in_wt = scoped_note(&home, &wt, "wt.md");
        let out = scoped_bash(&repo, "msp-wt");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&in_wt.to_string_lossy().into_owned()), "{out}");
    }

    fn msp_fire_from(cwd: &Path, session: &str) -> String {
        let payload = serde_json::json!({"hook_event_name": "PostToolUse", "session_id": session, "tool_name": "Bash",
            "cwd": cwd.to_string_lossy()});
        json_paths_raw(crate::hooks::adapter::capture_hook_stdout(|| ok(run_inner(&[], &payload.to_string()))))
    }

    fn msp_git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn msp_repo_with_worktree() -> (Repo, tempfile::TempDir, PathBuf) {
        let repo = repo();
        msp_git(&repo.root, &["init", "-q"]);
        msp_git(&repo.root, &["add", ".bee/onboarding.json"]);
        msp_git(&repo.root, &["commit", "-q", "-m", "base"]);
        let sibling = tempfile::tempdir().unwrap();
        let wt = dunce::canonicalize(sibling.path()).unwrap().join("wt");
        msp_git(&repo.root, &["worktree", "add", "-q", &wt.to_string_lossy(), "-b", "msp-1t-wt"]);
        (repo, sibling, wt)
    }

    const MSP_FOREIGN: &str = "/mnt/data/Projects/goglbe/jarvis";

    #[test]
    fn memory_note_msp_1t_another_projects_note_changed_after_a_snapshot_start_is_not_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let own_old = home.note("old.md", "no pointer\n");
        memory_note_age(&own_old, 7200);
        memory_note_t10_start_now(&repo, "msp1t-snap");
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        assert!(memory_note_snapshot_of(&repo, "msp1t-snap").is_some());
        let out = scoped_bash(&repo, "msp1t-snap");
        assert!(out.is_empty(), "{out}");
        let own = home.note("mine.md", "no pointer\n");
        let out = scoped_bash(&repo, "msp1t-snap");
        assert!(out.contains(&own.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_another_projects_note_changed_after_a_snapshotless_start_is_not_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        seed_session(&repo, "msp1t-fb", serde_json::json!({"id": "msp1t-fb", "started_at": iso_ago(60), "state": "working"}));
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        assert!(memory_note_snapshot_of(&repo, "msp1t-fb").is_none());
        let out = scoped_bash(&repo, "msp1t-fb");
        assert!(out.is_empty(), "{out}");
        seed_session(&repo, "msp1t-fb2", serde_json::json!({"id": "msp1t-fb2", "started_at": iso_ago(60), "state": "working"}));
        let own = home.note("mine.md", "no pointer\n");
        let out = scoped_bash(&repo, "msp1t-fb2");
        assert!(out.contains(&own.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_the_own_key_comes_from_the_hook_cwd_below_the_root() {
        let repo = repo();
        let sub = repo.root.join("pkg").join("inner");
        std::fs::create_dir_all(&sub).unwrap();
        let home = crate::hooks::ScratchHome::new();
        let in_cwd = scoped_note(&home, &sub, "cwd.md");
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        let out = msp_fire_from(&sub, "msp1t-cwd");
        assert!(out.contains(&in_cwd.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_a_worktree_cwd_covers_the_main_root_key() {
        let (repo, _sibling, wt) = msp_repo_with_worktree();
        let home = crate::hooks::ScratchHome::new();
        let in_main = scoped_note(&home, &repo.root, "main.md");
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        let out = msp_fire_from(&wt, "msp1t-wtcwd");
        assert!(out.contains(&in_main.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_a_main_cwd_covers_the_worktree_root_key() {
        let (repo, _sibling, wt) = msp_repo_with_worktree();
        let home = crate::hooks::ScratchHome::new();
        let in_wt = scoped_note(&home, &wt, "wt.md");
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        let out = msp_fire_from(&repo.root, "msp1t-maincwd");
        assert!(out.contains(&in_wt.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_msp_1t_a_symlinked_memory_dir_of_another_project_is_not_scanned() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let target = home.path().join("their-dotfiles-memory");
        std::fs::create_dir_all(&target).unwrap();
        let hidden = target.join("theirs.md");
        std::fs::write(&hidden, "no pointer\n").unwrap();
        let key = crate::hooks::session_close::encode_project_dir(MSP_FOREIGN);
        let project = home.projects().join(key);
        std::fs::create_dir_all(&project).unwrap();
        std::os::unix::fs::symlink(&target, project.join("memory")).unwrap();
        let via_link = project.join("memory").join("theirs.md");
        let out = scoped_bash(&repo, "msp1t-link");
        assert!(out.is_empty(), "{out}");
        let own = home.note("mine.md", "no pointer\n");
        let out = scoped_bash(&repo, "msp1t-link");
        assert!(out.contains(&own.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&via_link.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&hidden.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_a_carried_named_list_stops_naming_another_projects_note() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        let foreign_name = foreign.to_string_lossy().into_owned();
        memory_note_t10_start_now(&repo, "msp1t-named");
        let mut record = read_session_failopen(&repo.root, "msp1t-named").unwrap();
        record.insert("memory_notes_named".into(), serde_json::json!([foreign_name]));
        seed_session(&repo, "msp1t-named", Value::Object(record));
        let out = scoped_bash(&repo, "msp1t-named");
        assert!(!out.contains(&foreign_name), "{out}");
        assert!(!named_notes(&repo.root, Some("msp1t-named")).contains(&foreign_name));
    }

    #[test]
    fn memory_note_msp_1t_a_pre_change_snapshot_holding_another_projects_note_never_names_its_rewrite() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        memory_note_t10_start_now(&repo, "msp1t-oldsnap");
        let snapshot = memory_note_snapshot_of(&repo, "msp1t-oldsnap").unwrap();
        assert!(snapshot.contains_key(&foreign.to_string_lossy().into_owned()));
        std::fs::write(&foreign, "rewritten by their session, still no pointer\n").unwrap();
        let out = scoped_bash(&repo, "msp1t-oldsnap");
        assert!(out.is_empty(), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_a_snapshotless_first_scan_writes_an_own_project_snapshot_only() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let own = home.note("mine.md", "no pointer\n");
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        seed_session(&repo, "msp1t-first", serde_json::json!({"id": "msp1t-first", "started_at": iso_ago(60), "state": "working"}));
        let out = scoped_bash(&repo, "msp1t-first");
        assert!(out.contains(&own.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains("theirs.md"), "{out}");
        let snapshot = memory_note_snapshot_of(&repo, "msp1t-first").unwrap();
        assert!(snapshot.contains_key(&own.to_string_lossy().into_owned()), "{snapshot:?}");
        assert!(!snapshot.contains_key(&foreign.to_string_lossy().into_owned()), "{snapshot:?}");
        std::fs::write(&foreign, "rewritten by their session\n").unwrap();
        let out = scoped_bash(&repo, "msp1t-first");
        assert!(!out.contains("theirs.md"), "{out}");
    }

    #[test]
    fn memory_note_msp_1t_a_carried_named_path_hopping_out_of_the_own_key_is_not_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let foreign = scoped_note(&home, Path::new(MSP_FOREIGN), "theirs.md");
        let foreign_key = crate::hooks::session_close::encode_project_dir(MSP_FOREIGN);
        std::fs::create_dir_all(home.projects().join(crate::hooks::own_key()).join("memory")).unwrap();
        let hop = home
            .projects()
            .join(crate::hooks::own_key())
            .join("..")
            .join(&foreign_key)
            .join("memory")
            .join("theirs.md");
        assert!(hop.is_file());
        let hop_name = hop.to_string_lossy().into_owned();
        memory_note_t10_start_now(&repo, "msp1t-hop");
        let mut record = read_session_failopen(&repo.root, "msp1t-hop").unwrap();
        record.insert("memory_notes_named".into(), serde_json::json!([hop_name]));
        seed_session(&repo, "msp1t-hop", Value::Object(record));
        let out = scoped_bash(&repo, "msp1t-hop");
        assert!(!out.contains("theirs.md"), "{out}");
        assert!(!out.contains(&foreign.to_string_lossy().into_owned()), "{out}");
        assert!(!named_notes(&repo.root, Some("msp1t-hop")).contains(&hop_name));
    }

    #[test]
    fn memory_note_post_tool_use_accepts_an_indented_or_fenced_home_line_like_the_write_guard() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("indented.md", "---\ntype: user\n---\n   Home: beehive LEADER.md\n");
        home.note("fenced.md", "```\nHome: beehive LEADER.md\n```\n");
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn5", "tool_name": "Bash"}),
        );
        assert!(out.is_empty(), "{out}");
        home.note("lookalike.md", "# Home: beehive\nhome: x\nHOME: y\n");
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn5", "tool_name": "Bash"}),
        );
        assert!(out.contains("lookalike.md"), "{out}");
        assert!(!out.contains("indented.md") && !out.contains("fenced.md"), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_without_a_session_record_or_id_still_blocks_a_fresh_note() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("fresh.md", "no pointer\n");
        assert!(sessions_is_empty(&repo));
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn6", "tool_name": "exec"}),
        );
        assert!(out.contains("\"decision\":\"block\"") && out.contains("fresh.md"), "{out}");
        let out = memory_note_fire_bash(&repo, serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Bash"}));
        assert!(out.contains("\"decision\":\"block\"") && out.contains("fresh.md"), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_judges_by_the_recorded_session_start() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("before.md", "no pointer\n");
        seed_session(&repo, "mn7", serde_json::json!({"id": "mn7", "started_at": iso_ago(-3600), "state": "working"}));
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn7", "tool_name": "Bash"}),
        );
        assert!(out.is_empty(), "{out}");
        home.note("long_ago.md", "no pointer\n");
        seed_session(&repo, "mn8", serde_json::json!({"id": "mn8", "started_at": iso_ago(7200), "state": "working"}));
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn8", "tool_name": "Bash"}),
        );
        assert!(out.contains("long_ago.md") && out.contains("before.md"), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_catches_a_note_written_into_a_subdir_of_memory() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let sub = home.path().join(".claude").join("projects").join(crate::hooks::own_key()).join("memory").join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("nested.md"), "no pointer\n").unwrap();
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn9", "tool_name": "Bash"}),
        );
        assert!(out.contains("\"decision\":\"block\"") && out.contains("nested.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_post_tool_use_catches_a_fresh_symlink_to_an_old_unhomed_file() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let outside = home.path().join("old.md");
        std::fs::write(&outside, "no pointer\n").unwrap();
        memory_note_age(&outside, 7200);
        let notes = home.path().join(".claude").join("projects").join(crate::hooks::own_key()).join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        std::os::unix::fs::symlink(&outside, notes.join("linked.md")).unwrap();
        let out = memory_note_fire_bash(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mn10", "tool_name": "Bash",
                "tool_input": {"command": "ln -s ~/old.md here.md"}}),
        );
        assert!(out.contains("\"decision\":\"block\"") && out.contains("linked.md"), "{out}");
    }

    fn memory_note_p1(home: &crate::hooks::ScratchHome) -> PathBuf {
        let notes = home.projects().join(crate::hooks::own_key()).join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        notes
    }

    fn memory_note_bash(repo: &Repo, session: &str) -> String {
        memory_note_fire_bash(
            repo,
            serde_json::json!({"hook_event_name": "PostToolUse", "session_id": session, "tool_name": "Bash",
                "tool_input": {"command": "true"}}),
        )
    }

    #[test]
    fn memory_note_post_tool_use_catches_an_old_unhomed_file_moved_into_memory() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let outside = home.path().join("draft.md");
        std::fs::write(&outside, "---\ntype: feedback\n---\nAlways y.\n").unwrap();
        memory_note_age(&outside, 7200);
        let dest = memory_note_p1(&home).join("moved.md");
        std::fs::rename(&outside, &dest).unwrap();
        let out = memory_note_bash(&repo, "mnt9-mv");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("moved.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_post_tool_use_catches_a_hard_link_to_an_old_unhomed_file() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let outside = home.path().join("old.md");
        std::fs::write(&outside, "no pointer\n").unwrap();
        memory_note_age(&outside, 7200);
        std::fs::hard_link(&outside, memory_note_p1(&home).join("hard.md")).unwrap();
        let out = memory_note_bash(&repo, "mnt9-ln");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("hard.md"), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_catches_a_fresh_note_that_is_not_utf8() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        std::fs::write(memory_note_p1(&home).join("latin1.md"), b"Caf\xe9 rule: always y.\n").unwrap();
        let out = memory_note_bash(&repo, "mnt9-bytes");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("latin1.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_post_tool_use_catches_a_fresh_note_under_a_symlinked_subdir_of_memory() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let outside = home.path().join("shared-notes");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("via-link.md"), "no pointer\n").unwrap();
        std::os::unix::fs::symlink(&outside, memory_note_p1(&home).join("shared")).unwrap();
        let out = memory_note_bash(&repo, "mnt9-dirlink");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("via-link.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_post_tool_use_scans_a_memory_dir_and_a_project_dir_that_are_symlinks() {
        let repo = repo();
        crate::hooks::scope_also(&["p2", "p3"]);
        let home = crate::hooks::ScratchHome::new();
        let mem_target = home.path().join("dotfiles-memory");
        std::fs::create_dir_all(&mem_target).unwrap();
        std::fs::write(mem_target.join("a.md"), "no pointer\n").unwrap();
        let p2 = home.projects().join("p2");
        std::fs::create_dir_all(&p2).unwrap();
        std::os::unix::fs::symlink(&mem_target, p2.join("memory")).unwrap();
        let proj_target = home.path().join("elsewhere-proj");
        std::fs::create_dir_all(proj_target.join("memory")).unwrap();
        std::fs::write(proj_target.join("memory").join("b.md"), "no pointer\n").unwrap();
        std::os::unix::fs::symlink(&proj_target, home.projects().join("p3")).unwrap();
        let out = memory_note_bash(&repo, "mnt9-linkedmem");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains("a.md") && out.contains("b.md"), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_with_home_unset_writes_nothing_and_exits_zero() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("bad.md", "no pointer\n");
        unsafe {
            std::env::remove_var("HOME");
            std::env::remove_var("USERPROFILE");
        }
        let mut code = None;
        let out = crate::hooks::adapter::capture_hook_stdout(|| {
            code = Some(fire_locked(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "mnt9-nohome", "tool_name": "Bash"}),
            ));
        });
        assert_eq!(code, Some(ExitCode::SUCCESS));
        assert!(out.is_empty(), "{out}");
    }

    #[test]
    fn memory_note_post_tool_use_unknown_session_id_falls_back_and_still_blocks_once_per_call() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("fresh.md", "no pointer\n");
        assert!(sessions_is_empty(&repo));
        for _ in 0..2 {
            let out = memory_note_bash(&repo, "mnt9-unseen");
            assert_eq!(out.matches("fresh.md").count(), 1, "{out}");
        }
    }

    fn memory_note_tool(repo: &Repo, session: &str, event: &str) -> String {
        memory_note_fire_bash(
            repo,
            serde_json::json!({"hook_event_name": event, "session_id": session, "tool_name": "Bash"}),
        )
    }

    #[test]
    fn memory_note_post_tool_use_failure_scans_like_post_tool_use() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let bad = home.note("failed.md", "no pointer\n");
        let out = memory_note_tool(&repo, "mnf-1", "PostToolUseFailure");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&bad.to_string_lossy().into_owned()), "{out}");
        let quiet = memory_note_tool(&repo, "mnf-2", "PreToolUse");
        assert!(quiet.is_empty(), "{quiet}");
    }

    #[test]
    fn memory_note_named_note_stays_named_until_it_gains_a_home_line_or_is_deleted() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let bad = home.note("kept.md", "no pointer\n");
        let gone = home.note("gone.md", "no pointer\n");
        let first = memory_note_tool(&repo, "mnk-1", "PostToolUse");
        assert!(first.contains("kept.md") && first.contains("gone.md"), "{first}");
        let ctrl = &repo.root;
        assert_eq!(named_notes(ctrl, Some("mnk-1")).len(), 2);
        std::thread::sleep(Duration::from_millis(30));
        seed_session(
            &repo,
            "mnk-1",
            serde_json::json!({
                "id": "mnk-1",
                "started_at": iso_ago(-3600),
                "state": "working",
                "memory_notes_named": [bad.to_string_lossy(), gone.to_string_lossy()]
            }),
        );
        let again = memory_note_tool(&repo, "mnk-1", "PostToolUse");
        assert!(again.contains("kept.md") && again.contains("gone.md"), "{again}");
        std::fs::remove_file(&gone).unwrap();
        let after_delete = memory_note_tool(&repo, "mnk-1", "PostToolUse");
        assert!(after_delete.contains("kept.md") && !after_delete.contains("gone.md"), "{after_delete}");
        assert_eq!(named_notes(ctrl, Some("mnk-1")), vec![bad.to_string_lossy().into_owned()]);
        std::fs::write(&bad, "Home: beehive LEADER.md\n").unwrap();
        let after_home = memory_note_tool(&repo, "mnk-1", "PostToolUse");
        assert!(after_home.is_empty(), "{after_home}");
        assert!(named_notes(ctrl, Some("mnk-1")).is_empty());
    }

    #[test]
    fn memory_note_a_fallback_session_record_keeps_the_note_the_first_call_named_for_stop() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let bad = home.note("first.md", "no pointer\n");
        let first = memory_note_tool(&repo, "mnk-2", "PostToolUse");
        assert!(first.contains("first.md"), "{first}");
        std::thread::sleep(Duration::from_millis(30));
        let since = session_start(&repo.root, Some("mnk-2"));
        let listed = named_notes(&repo.root, Some("mnk-2"));
        let reason = unhomed_note_reason(home.path(), since, &repo.root, Some("mnk-2"), &listed, &crate::hooks::every_project_key(home.path())).unwrap();
        assert!(reason.contains(&bad.to_string_lossy().into_owned()), "{reason}");
    }

    fn memory_note_t10_start_now(repo: &Repo, session: &str) {
        std::thread::sleep(Duration::from_millis(30));
        let snapshot = crate::hooks::write_guard::memory_note_snapshot(&harness_home().unwrap(), &crate::hooks::every_project_key(&harness_home().unwrap()));
        seed_session(
            repo,
            session,
            serde_json::json!({"id": session, "started_at": iso_ago(0), "state": "working",
                "memory_notes_snapshot": snapshot_value(&snapshot)}),
        );
        std::thread::sleep(Duration::from_millis(30));
    }

    #[test]
    fn memory_note_t10_a_note_truly_older_than_the_session_start_is_not_named_but_a_later_edit_is() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let old = home.note("old.md", "---\ntype: feedback\n---\nAlways y.\n");
        let kept = home.note("kept.md", "Home: beehive LEADER.md\n");
        memory_note_t10_start_now(&repo, "t10-old");
        let out = memory_note_bash(&repo, "t10-old");
        assert!(out.is_empty(), "{out}");
        std::fs::write(&kept, "---\ntype: feedback\n---\nAlways z.\n").unwrap();
        let out = memory_note_bash(&repo, "t10-old");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("kept.md"), "{out}");
        assert!(!out.contains(&old.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_t10_an_old_dir_of_unhomed_notes_moved_into_memory_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let drafts = home.path().join("drafts");
        std::fs::create_dir_all(&drafts).unwrap();
        std::fs::write(drafts.join("moved-in.md"), "---\ntype: feedback\n---\nAlways y.\n").unwrap();
        let notes = memory_note_p1(&home);
        memory_note_t10_start_now(&repo, "t10-mvdir");
        std::fs::rename(&drafts, notes.join("drafts")).unwrap();
        let out = memory_note_bash(&repo, "t10-mvdir");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("moved-in.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t10_a_fresh_symlink_to_an_old_dir_of_unhomed_notes_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let shared = home.path().join("old-shared");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("linked-in.md"), "no pointer\n").unwrap();
        let notes = memory_note_p1(&home);
        memory_note_t10_start_now(&repo, "t10-lndir");
        std::os::unix::fs::symlink(&shared, notes.join("shared")).unwrap();
        let out = memory_note_bash(&repo, "t10-lndir");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("linked-in.md"), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t10_a_symlinked_dot_claude_and_a_symlink_loop_still_name_the_note() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let real = home.path().join("dotfiles-claude");
        let notes = real.join("projects").join(crate::hooks::own_key()).join("memory");
        std::fs::create_dir_all(&notes).unwrap();
        std::os::unix::fs::symlink(&real, home.path().join(".claude")).unwrap();
        std::os::unix::fs::symlink(&notes, notes.join("loop")).unwrap();
        std::os::unix::fs::symlink(home.path().join("missing.md"), notes.join("dangling.md")).unwrap();
        std::fs::write(notes.join("via-dotfiles.md"), "no pointer\n").unwrap();
        let out = memory_note_bash(&repo, "t10-dotlink");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert_eq!(out.matches("via-dotfiles.md").count(), 1, "{out}");
        assert!(!out.contains("dangling.md"), "{out}");
    }

    #[test]
    fn memory_note_t10_extensionless_and_dot_notes_are_named_and_a_crlf_home_line_counts() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("rule", "Always y.\n");
        home.note(".hidden.md", "Always z.\n");
        home.note("crlf.md", "---\r\ntype: feedback\r\n---\r\n  Home: beehive LEADER.md\r\n");
        home.note("empty.md", "");
        let out = memory_note_bash(&repo, "t10-shapes");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&format!("{}rule", std::path::MAIN_SEPARATOR)) && out.contains(".hidden.md") && out.contains("empty.md"), "{out}");
        assert!(!out.contains("crlf.md"), "{out}");
    }

    #[test]
    fn memory_note_t10_apply_patch_and_exec_payloads_naming_no_path_still_block() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("silent.md", "no pointer\n");
        for (tool, input) in [
            ("exec", serde_json::json!({"cmd": ["python3", "-c", "pass"]})),
            ("apply_patch", serde_json::json!({"input": "*** Begin Patch\n*** End Patch\n"})),
            ("ApplyPatch", serde_json::json!({})),
        ] {
            let out = memory_note_fire_bash(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUse", "session_id": format!("t10-{tool}"), "tool_name": tool, "tool_input": input}),
            );
            assert!(out.contains("\"decision\":\"block\"") && out.contains("silent.md"), "{tool}: {out}");
        }
    }

    fn memory_note_t11_old_dir(home: &crate::hooks::ScratchHome, name: &str) -> PathBuf {
        let dir = home.path().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("carried.md"), "---\ntype: feedback\n---\nAlways y.\n").unwrap();
        std::fs::write(dir.join("MEMORY.md"), "- [carried](carried.md)\n").unwrap();
        std::fs::write(dir.join("homed.md"), "Home: beehive LEADER.md\n").unwrap();
        dir
    }

    fn memory_note_t11_only_carried(out: &str, index_is_root: bool) {
        assert!(out.contains("\"decision\":\"block\"") && out.contains("carried.md"), "{out}");
        assert!(!out.contains("homed.md"), "{out}");
        assert_eq!(out.contains("MEMORY.md"), !index_is_root, "{out}");
    }

    #[test]
    fn memory_note_t11_an_old_dir_moved_two_levels_deep_into_memory_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let drafts = memory_note_t11_old_dir(&home, "drafts");
        let deep = memory_note_p1(&home).join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        memory_note_t10_start_now(&repo, "t11-deep");
        std::fs::rename(&drafts, deep.join("drafts")).unwrap();
        memory_note_t11_only_carried(&memory_note_bash(&repo, "t11-deep"), false);
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t11_a_dir_symlink_replaced_by_a_regular_dir_of_old_notes_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let good = home.path().join("good-shared");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(good.join("fine.md"), "Home: beehive LEADER.md\n").unwrap();
        let drafts = memory_note_t11_old_dir(&home, "drafts");
        let link = memory_note_p1(&home).join("shared");
        std::os::unix::fs::symlink(&good, &link).unwrap();
        memory_note_t10_start_now(&repo, "t11-relink");
        assert!(memory_note_bash(&repo, "t11-relink").is_empty());
        std::fs::remove_file(&link).unwrap();
        std::fs::rename(&drafts, &link).unwrap();
        memory_note_t11_only_carried(&memory_note_bash(&repo, "t11-relink"), false);
    }

    #[test]
    fn memory_note_t11_an_old_dir_moved_in_as_the_memory_dir_itself_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let drafts = memory_note_t11_old_dir(&home, "drafts");
        let p1 = home.projects().join(crate::hooks::own_key());
        std::fs::create_dir_all(&p1).unwrap();
        memory_note_t10_start_now(&repo, "t11-asmem");
        std::fs::rename(&drafts, p1.join("memory")).unwrap();
        memory_note_t11_only_carried(&memory_note_bash(&repo, "t11-asmem"), true);
    }

    #[test]
    fn memory_note_t11_an_old_project_dir_moved_into_projects_is_named() {
        let repo = repo();
        crate::hooks::scope_also(&["p9"]);
        let home = crate::hooks::ScratchHome::new();
        let proj = home.path().join("old-proj");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::rename(memory_note_t11_old_dir(&home, "drafts"), proj.join("memory")).unwrap();
        std::fs::create_dir_all(home.projects()).unwrap();
        memory_note_t10_start_now(&repo, "t11-asproj");
        std::fs::rename(&proj, home.projects().join("p9")).unwrap();
        memory_note_t11_only_carried(&memory_note_bash(&repo, "t11-asproj"), true);
    }

    #[test]
    fn memory_note_t11_an_old_unhomed_note_is_not_named_when_a_sibling_lands_in_its_subdir() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let topic = memory_note_p1(&home).join("topic");
        std::fs::create_dir_all(&topic).unwrap();
        let old = topic.join("old.md");
        std::fs::write(&old, "---\ntype: feedback\n---\nAlways y.\n").unwrap();
        memory_note_t10_start_now(&repo, "t11-sib");
        std::fs::write(topic.join("new.md"), "Home: beehive LEADER.md\n").unwrap();
        let out = memory_note_bash(&repo, "t11-sib");
        assert!(!out.contains(&old.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_t11_a_named_note_fixed_then_broken_again_is_named_again() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let note = home.note("flip.md", "no pointer\n");
        assert!(memory_note_bash(&repo, "t11-flip").contains("flip.md"));
        std::fs::write(&note, "Home: beehive LEADER.md\n").unwrap();
        assert!(memory_note_bash(&repo, "t11-flip").is_empty());
        assert!(named_notes(&repo.root, Some("t11-flip")).is_empty());
        std::fs::write(&note, "---\ntype: feedback\n---\nHome lost.\n").unwrap();
        memory_note_age(&note, 7200);
        let out = memory_note_bash(&repo, "t11-flip");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("flip.md"), "{out}");
    }

    #[test]
    fn memory_note_t11_a_named_note_renamed_within_memory_is_named_at_its_new_path_only() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let before = home.note("before.md", "no pointer\n");
        assert!(memory_note_bash(&repo, "t11-ren").contains("before.md"));
        let sub = memory_note_p1(&home).join("moved");
        std::fs::create_dir_all(&sub).unwrap();
        let after = sub.join("after.md");
        std::fs::rename(&before, &after).unwrap();
        let out = memory_note_bash(&repo, "t11-ren");
        assert!(out.contains("\"decision\":\"block\"") && out.contains("after.md"), "{out}");
        assert!(!out.contains("before.md"), "{out}");
        assert_eq!(named_notes(&repo.root, Some("t11-ren")), vec![after.to_string_lossy().into_owned()]);
    }

    #[test]
    fn memory_note_t11_a_named_note_deleted_leaves_the_session_quiet() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let note = home.note("doomed.md", "no pointer\n");
        assert!(memory_note_bash(&repo, "t11-del").contains("doomed.md"));
        std::fs::remove_file(&note).unwrap();
        assert!(memory_note_bash(&repo, "t11-del").is_empty());
        assert!(named_notes(&repo.root, Some("t11-del")).is_empty());
    }

    #[test]
    fn memory_note_t11_a_note_named_in_one_session_is_not_named_in_a_later_session() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("earlier.md", "no pointer\n");
        assert!(memory_note_bash(&repo, "t11-a").contains("earlier.md"));
        memory_note_t10_start_now(&repo, "t11-b");
        assert!(memory_note_bash(&repo, "t11-b").is_empty());
        assert!(memory_note_bash(&repo, "t11-a").contains("earlier.md"));
    }

    fn error_rows(repo: &Repo) -> Vec<Value> {
        let raw = std::fs::read_to_string(repo.root.join(".bee").join("logs").join("errors.jsonl")).unwrap_or_default();
        raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn errors_a_post_tool_use_failure_writes_one_tool_failure_row_from_the_error_string_only() {
        let repo = repo();
        fire(&repo, serde_json::json!({"hook_event_name": "PostToolUse", "session_id": "e-1", "tool_name": "Bash"}));
        assert!(error_rows(&repo).is_empty());
        fire(
            &repo,
            serde_json::json!({"hook_event_name": "PostToolUseFailure", "session_id": "e-1", "tool_name": "Bash",
                "tool_input": {"command": "echo SECRET_INPUT_MARKER"}, "error": "Command failed with exit code 3"}),
        );
        let rows = error_rows(&repo);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["source"], "tool-failure");
        assert_eq!(rows[0]["surface"], "Bash");
        assert_eq!(rows[0]["code"], "tool_exit_code");
        assert_eq!(rows[0]["detail"], "Command failed with exit code 3");
        assert!(!rows[0].to_string().contains("SECRET_INPUT_MARKER"));
        fire(&repo, serde_json::json!({"hook_event_name": "PostToolUseFailure", "session_id": "e-1", "tool_name": "Read"}));
        let rows = error_rows(&repo);
        assert_eq!(rows[1]["surface"], "Read");
        assert_eq!(rows[1]["code"], "tool_error");
        assert_eq!(rows[1]["detail"], Value::Null);
    }

    #[test]
    fn memory_note_t11_post_tool_use_failure_names_the_note_for_every_shell_tool_and_no_other() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("failed.md", "no pointer\n");
        for tool in ["Bash", "exec", "apply_patch", "ApplyPatch"] {
            let out = memory_note_fire_bash(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUseFailure", "session_id": format!("t11-f-{tool}"),
                    "tool_name": tool, "tool_input": {"command": "printf x > note; exit 3"}, "error": "exit 3"}),
            );
            assert!(out.contains("\"decision\":\"block\"") && out.contains("failed.md"), "{tool}: {out}");
        }
        for tool in ["Read", "Write", "Grep"] {
            let out = memory_note_fire_bash(
                &repo,
                serde_json::json!({"hook_event_name": "PostToolUseFailure", "session_id": "t11-f-other", "tool_name": tool}),
            );
            assert!(out.is_empty(), "{tool}: {out}");
        }
    }

    fn memory_note_snapshot_of(repo: &Repo, session: &str) -> Option<Map<String, Value>> {
        read_session_failopen(&repo.root, session)?
            .get("memory_notes_snapshot")?
            .as_object()
            .cloned()
    }

    #[test]
    fn memory_note_snapshot_flags_an_old_note_rewritten_in_place_and_spares_an_untouched_one() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let kept = home.note("kept.md", "no pointer\n");
        let edited = home.note("edited.md", "Home: beehive LEADER.md\n");
        memory_note_t10_start_now(&repo, "mns-1");
        assert!(memory_note_bash(&repo, "mns-1").is_empty());
        std::fs::write(&edited, "---\ntype: feedback\n---\nHome dropped.\n").unwrap();
        memory_note_age(&edited, 7200);
        let out = memory_note_bash(&repo, "mns-1");
        assert!(out.contains(&edited.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&kept.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_snapshot_names_a_note_whose_path_is_not_in_it_even_when_its_times_are_old() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("a.md", "Home: beehive LEADER.md\n");
        memory_note_t10_start_now(&repo, "mns-2");
        let fresh = memory_note_p1(&home).join("fresh.md");
        std::fs::write(&fresh, "no pointer\n").unwrap();
        memory_note_age(&fresh, 86_400);
        let out = memory_note_bash(&repo, "mns-2");
        assert!(out.contains(&fresh.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_snapshot_does_not_name_an_old_note_when_a_sibling_dir_entry_changes() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let old = home.note("old.md", "no pointer\n");
        memory_note_t10_start_now(&repo, "mns-3");
        std::fs::write(memory_note_p1(&home).join("sib.md"), "Home: beehive LEADER.md\n").unwrap();
        let out = memory_note_bash(&repo, "mns-3");
        assert!(!out.contains(&old.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_no_snapshot_fallback_judges_by_own_time_then_writes_the_snapshot() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let old = home.note("old.md", "no pointer\n");
        std::thread::sleep(Duration::from_millis(30));
        seed_session(&repo, "mnf-9", serde_json::json!({"id": "mnf-9", "started_at": iso_ago(0), "state": "working"}));
        std::thread::sleep(Duration::from_millis(30));
        assert!(memory_note_snapshot_of(&repo, "mnf-9").is_none());
        let fresh = memory_note_p1(&home).join("fresh.md");
        std::fs::write(&fresh, "no pointer\n").unwrap();
        let out = memory_note_bash(&repo, "mnf-9");
        assert!(out.contains(&fresh.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&old.to_string_lossy().into_owned()), "{out}");
        let snap = memory_note_snapshot_of(&repo, "mnf-9").unwrap();
        assert!(snap.contains_key(old.to_string_lossy().as_ref()));
        assert!(snap.contains_key(fresh.to_string_lossy().as_ref()));
    }

    #[test]
    fn memory_note_no_snapshot_fallback_snapshot_then_catches_an_old_note_that_arrives_later() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        home.note("a.md", "Home: beehive LEADER.md\n");
        seed_session(&repo, "mnf-8", serde_json::json!({"id": "mnf-8", "started_at": iso_ago(-3600), "state": "working"}));
        assert!(memory_note_bash(&repo, "mnf-8").is_empty());
        let late = memory_note_p1(&home).join("late.md");
        std::fs::write(&late, "no pointer\n").unwrap();
        memory_note_age(&late, 86_400);
        let out = memory_note_bash(&repo, "mnf-8");
        assert!(out.contains(&late.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_snapshot_is_not_written_by_a_stop_scan() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        seed_session(&repo, "mns-5", serde_json::json!({"id": "mns-5", "started_at": iso_ago(60), "state": "working"}));
        home.note("a.md", "no pointer\n");
        let since = session_start(&repo.root, Some("mns-5"));
        let reason = unhomed_note_reason_at_stop(home.path(), since, &repo.root, Some("mns-5"), &[], &crate::hooks::every_project_key(home.path()));
        assert!(reason.is_some());
        assert!(memory_note_snapshot_of(&repo, "mns-5").is_none());
    }

    fn memory_note_t12_named(out: &str, path: &Path) -> bool {
        out.contains("\"decision\":\"block\"") && out.contains(&path.to_string_lossy().into_owned())
    }

    fn memory_note_t12_old(path: &Path, text: &str) -> PathBuf {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
        memory_note_age(path, 86_400);
        path.to_path_buf()
    }

    #[test]
    fn memory_note_t12_an_old_file_moved_onto_a_snapshotted_note_path_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        let target = memory_note_t12_old(&p1.join("target.md"), "Home: beehive LEADER.md\n");
        let outside = memory_note_t12_old(&home.path().join("outside.md"), "no pointer\n");
        let inner = memory_note_t12_old(&p1.join("inner.md"), "also no pointer\n");
        let other = memory_note_t12_old(&p1.join("other.md"), "Home: beehive LEADER.md\n");
        memory_note_t10_start_now(&repo, "t12-mv");
        assert!(memory_note_bash(&repo, "t12-mv").is_empty());
        std::fs::rename(&outside, &target).unwrap();
        std::fs::rename(&inner, &other).unwrap();
        let out = memory_note_bash(&repo, "t12-mv");
        assert!(memory_note_t12_named(&out, &target), "{out}");
        assert!(memory_note_t12_named(&out, &other), "{out}");
        assert!(!out.contains("inner.md"), "{out}");
    }

    #[test]
    fn memory_note_t12_a_note_edited_then_touched_back_to_its_exact_old_mtime_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let note = memory_note_t12_old(&memory_note_p1(&home).join("same-size.md"), "Home: beehive LEADER.md\n");
        let mtime = std::fs::metadata(&note).unwrap().modified().unwrap();
        memory_note_t10_start_now(&repo, "t12-touch");
        assert!(memory_note_bash(&repo, "t12-touch").is_empty());
        std::fs::write(&note, "Xome: beehive LEADER.md\n").unwrap();
        std::fs::File::options().write(true).open(&note).unwrap().set_modified(mtime).unwrap();
        assert_eq!(std::fs::metadata(&note).unwrap().len(), 24);
        assert_eq!(std::fs::metadata(&note).unwrap().modified().unwrap(), mtime);
        let out = memory_note_bash(&repo, "t12-touch");
        assert!(memory_note_t12_named(&out, &note), "{out}");
    }

    #[test]
    fn memory_note_t12_a_snapshotted_note_deleted_then_recreated_unhomed_with_old_times_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let note = memory_note_t12_old(&memory_note_p1(&home).join("reborn.md"), "Home: beehive LEADER.md\n");
        let mtime = std::fs::metadata(&note).unwrap().modified().unwrap();
        memory_note_t10_start_now(&repo, "t12-reborn");
        std::fs::remove_file(&note).unwrap();
        assert!(memory_note_bash(&repo, "t12-reborn").is_empty());
        std::fs::write(&note, "Xome: beehive LEADER.md\n").unwrap();
        std::fs::File::options().write(true).open(&note).unwrap().set_modified(mtime).unwrap();
        let out = memory_note_bash(&repo, "t12-reborn");
        assert!(memory_note_t12_named(&out, &note), "{out}");
    }

    #[test]
    fn memory_note_t12_an_old_unhomed_note_stays_unnamed_through_sibling_churn_in_its_subdir() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let topic = memory_note_p1(&home).join("topic");
        let old = memory_note_t12_old(&topic.join("old.md"), "no pointer\n");
        let doomed = memory_note_t12_old(&topic.join("doomed.md"), "Home: beehive LEADER.md\n");
        let renamed = memory_note_t12_old(&topic.join("renamed.md"), "Home: beehive LEADER.md\n");
        memory_note_t10_start_now(&repo, "t12-churn");
        std::fs::write(topic.join("fresh.md"), "Home: beehive LEADER.md\n").unwrap();
        std::fs::remove_file(&doomed).unwrap();
        std::fs::rename(&renamed, topic.join("renamed2.md")).unwrap();
        std::fs::create_dir_all(topic.join("deeper")).unwrap();
        std::fs::write(topic.join("deeper").join("x.md"), "Home: beehive LEADER.md\n").unwrap();
        std::fs::write(memory_note_p1(&home).join("MEMORY.md"), "- [old](topic/old.md)\n").unwrap();
        let out = memory_note_bash(&repo, "t12-churn");
        assert!(out.is_empty(), "{out}");
        assert!(!out.contains(&old.to_string_lossy().into_owned()), "{out}");
    }

    #[test]
    fn memory_note_t12_a_second_project_and_a_memory_dir_moved_in_are_named_and_snapshotted_ones_are_not() {
        let repo = repo();
        crate::hooks::scope_also(&["proj-0", "proj-1", "proj-2", "proj-3", "proj-4", "proj-5", "bare", "moved-proj"]);
        let home = crate::hooks::ScratchHome::new();
        let mut kept = Vec::new();
        for n in 0..6 {
            let memory = home.projects().join(format!("proj-{n}")).join("memory");
            kept.push(memory_note_t12_old(&memory.join("old.md"), "no pointer\n"));
        }
        let bare = home.projects().join("bare");
        std::fs::create_dir_all(&bare).unwrap();
        let proj_src = home.path().join("stash-proj");
        let proj_note = memory_note_t12_old(&proj_src.join("memory").join("p.md"), "no pointer\n");
        let mem_src = home.path().join("stash-mem");
        let mem_note = memory_note_t12_old(&mem_src.join("m.md"), "no pointer\n");
        memory_note_t10_start_now(&repo, "t12-many");
        assert!(memory_note_bash(&repo, "t12-many").is_empty());
        std::fs::rename(&proj_src, home.projects().join("moved-proj")).unwrap();
        std::fs::rename(&mem_src, bare.join("memory")).unwrap();
        let out = memory_note_bash(&repo, "t12-many");
        let proj_dest = home.projects().join("moved-proj").join("memory").join("p.md");
        let mem_dest = bare.join("memory").join("m.md");
        assert!(memory_note_t12_named(&out, &proj_dest), "{out}");
        assert!(memory_note_t12_named(&out, &mem_dest), "{out}");
        assert!(!out.contains(&proj_note.to_string_lossy().into_owned()), "{out}");
        assert!(!out.contains(&mem_note.to_string_lossy().into_owned()), "{out}");
        for k in &kept {
            assert!(!out.contains(&k.to_string_lossy().into_owned()), "{out}");
        }
    }

    #[test]
    fn memory_note_t12_fallback_session_keeps_naming_its_note_on_later_scans_and_catches_a_later_edit() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let old = memory_note_t12_old(&memory_note_p1(&home).join("old.md"), "Home: beehive LEADER.md\n");
        let untouched = memory_note_t12_old(&memory_note_p1(&home).join("untouched.md"), "no pointer\n");
        std::thread::sleep(Duration::from_millis(30));
        seed_session(&repo, "t12-fb", serde_json::json!({"id": "t12-fb", "started_at": iso_ago(0), "state": "working"}));
        std::thread::sleep(Duration::from_millis(30));
        let fresh = memory_note_p1(&home).join("fresh.md");
        std::fs::write(&fresh, "no pointer\n").unwrap();
        let first = memory_note_bash(&repo, "t12-fb");
        assert!(memory_note_t12_named(&first, &fresh), "{first}");
        assert!(memory_note_snapshot_of(&repo, "t12-fb").is_some());
        let second = memory_note_bash(&repo, "t12-fb");
        assert!(memory_note_t12_named(&second, &fresh), "{second}");
        assert!(!second.contains(&old.to_string_lossy().into_owned()), "{second}");
        std::fs::write(&old, "no pointer any more\n").unwrap();
        memory_note_age(&old, 86_400);
        let third = memory_note_bash(&repo, "t12-fb");
        assert!(memory_note_t12_named(&third, &fresh), "{third}");
        assert!(memory_note_t12_named(&third, &old), "{third}");
        assert!(!third.contains(&untouched.to_string_lossy().into_owned()), "{third}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t12_a_symlink_note_retargeted_to_another_old_unhomed_file_is_named() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let good = memory_note_t12_old(&home.path().join("good.md"), "Home: beehive LEADER.md\n");
        let bad = memory_note_t12_old(&home.path().join("bad.md"), "no pointer\n");
        let link = memory_note_p1(&home).join("linked.md");
        std::os::unix::fs::symlink(&good, &link).unwrap();
        memory_note_t10_start_now(&repo, "t12-relink");
        assert!(memory_note_bash(&repo, "t12-relink").is_empty());
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&bad, &link).unwrap();
        let out = memory_note_bash(&repo, "t12-relink");
        assert!(memory_note_t12_named(&out, &link), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t12_one_untouched_non_utf8_named_note_stays_unnamed() {
        use std::os::unix::ffi::OsStrExt;
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        memory_note_t12_old(&p1.join(std::ffi::OsStr::from_bytes(b"\xff.md")), "no pointer\n");
        memory_note_t10_start_now(&repo, "t12-lossy1");
        let out = memory_note_bash(&repo, "t12-lossy1");
        assert!(out.is_empty(), "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t12_two_untouched_non_utf8_notes_whose_lossy_names_match_stay_unnamed() {
        use std::os::unix::ffi::OsStrExt;
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        for raw in [&b"\xff.md"[..], &b"\xfe.md"[..]] {
            memory_note_t12_old(&p1.join(std::ffi::OsStr::from_bytes(raw)), "no pointer\n");
        }
        memory_note_t10_start_now(&repo, "t12-lossy");
        let out = memory_note_bash(&repo, "t12-lossy");
        assert!(out.is_empty(), "{out}");
    }

    #[cfg(unix)]
    fn memory_note_t13_raw(dir: &Path, raw: &[u8]) -> PathBuf {
        use std::os::unix::ffi::OsStrExt;
        dir.join(std::ffi::OsStr::from_bytes(raw))
    }

    #[cfg(unix)]
    fn memory_note_t13_hex_key(path: &Path) -> String {
        use std::os::unix::ffi::OsStrExt;
        let mut key = String::from("hex:");
        for byte in path.as_os_str().as_bytes() {
            key.push_str(&format!("{byte:02x}"));
        }
        key
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t13_non_utf8_notes_that_collide_when_lossy_keep_their_own_stamps() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        let ff = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xff.md"), "no pointer\n");
        let fe = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xfe.md"), "no pointer\n");
        let fd = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xfd.md"), "Home: beehive LEADER.md\n");
        let real = memory_note_t12_old(&p1.join("\u{FFFD}.md"), "no pointer\n");
        let sub_a = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xc0").join("a.md"), "no pointer\n");
        let sub_b = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xc1").join("a.md"), "no pointer\n");
        memory_note_t10_start_now(&repo, "t13-collide");
        let snap = memory_note_snapshot_of(&repo, "t13-collide").unwrap();
        assert_eq!(snap.len(), 6, "{snap:?}");
        for p in [&ff, &fe, &fd, &sub_a, &sub_b] {
            assert!(snap.contains_key(&memory_note_t13_hex_key(p)), "{snap:?}");
        }
        assert!(snap.contains_key(real.to_str().unwrap()), "{snap:?}");
        let quiet = memory_note_bash(&repo, "t13-collide");
        assert!(quiet.is_empty(), "{quiet}");
        std::fs::write(&fe, "still no pointer\n").unwrap();
        memory_note_age(&fe, 86_400);
        std::fs::write(&sub_b, "still no pointer\n").unwrap();
        memory_note_age(&sub_b, 86_400);
        std::fs::write(&fd, "Home: beehive LEADER.md again\n").unwrap();
        let out = memory_note_bash(&repo, "t13-collide");
        assert!(out.contains("\"decision\":\"block\""), "{out}");
        assert!(out.contains(&fe.to_string_lossy().into_owned()), "{out}");
        assert!(out.contains(&sub_b.to_string_lossy().into_owned()), "{out}");
        assert_eq!(out.matches("/memory/").count(), 2, "{out}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t13_a_utf8_name_spelling_another_notes_hex_key_does_not_share_its_stamp() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        let raw = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xff.md"), "no pointer\n");
        let key = memory_note_t13_hex_key(&raw);
        let spelled = memory_note_t12_old(&p1.join(&key), "no pointer\n");
        let rel = memory_note_t12_old(&p1.join(format!("hex:{}", "ff2e6d64")), "no pointer\n");
        memory_note_t10_start_now(&repo, "t13-hex");
        let snap = memory_note_snapshot_of(&repo, "t13-hex").unwrap();
        assert_eq!(snap.len(), 3, "{snap:?}");
        assert!(snap.contains_key(&key), "{snap:?}");
        assert!(snap.contains_key(spelled.to_str().unwrap()), "{snap:?}");
        assert!(snap.contains_key(rel.to_str().unwrap()), "{snap:?}");
        assert!(memory_note_bash(&repo, "t13-hex").is_empty());
        std::fs::write(&spelled, "edited, no pointer\n").unwrap();
        memory_note_age(&spelled, 86_400);
        let out = memory_note_bash(&repo, "t13-hex");
        assert!(memory_note_t12_named(&out, &spelled), "{out}");
        assert!(!out.contains(&raw.to_string_lossy().into_owned()), "{out}");
        assert_eq!(out.matches("/memory/").count(), 1, "{out}");
        std::fs::write(&raw, "edited, no pointer\n").unwrap();
        memory_note_age(&raw, 86_400);
        let both = memory_note_bash(&repo, "t13-hex");
        assert!(memory_note_t12_named(&both, &raw), "{both}");
        assert!(memory_note_t12_named(&both, &spelled), "{both}");
        assert!(!both.contains(&rel.to_string_lossy().into_owned()), "{both}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t13_a_snapshot_written_by_the_first_scan_is_read_losslessly_by_the_next() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        let ff = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xff.md"), "no pointer\n");
        let fe = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xfe.md"), "no pointer\n");
        std::thread::sleep(Duration::from_millis(30));
        seed_session(&repo, "t13-hand", serde_json::json!({"id": "t13-hand", "started_at": iso_ago(0), "state": "working"}));
        std::thread::sleep(Duration::from_millis(30));
        assert!(memory_note_snapshot_of(&repo, "t13-hand").is_none());
        let first = memory_note_bash(&repo, "t13-hand");
        assert!(first.is_empty(), "{first}");
        let snap = memory_note_snapshot_of(&repo, "t13-hand").unwrap();
        assert!(snap.contains_key(&memory_note_t13_hex_key(&ff)), "{snap:?}");
        assert!(snap.contains_key(&memory_note_t13_hex_key(&fe)), "{snap:?}");
        let second = memory_note_bash(&repo, "t13-hand");
        assert!(second.is_empty(), "{second}");
        assert_eq!(memory_note_snapshot_of(&repo, "t13-hand").unwrap(), snap);
        std::fs::write(&ff, "edited, no pointer\n").unwrap();
        memory_note_age(&ff, 86_400);
        let third = memory_note_bash(&repo, "t13-hand");
        assert!(memory_note_t12_named(&third, &ff), "{third}");
        assert_eq!(third.matches("/memory/").count(), 1, "{third}");
    }

    #[cfg(unix)]
    #[test]
    fn memory_note_t13_a_round5_record_with_lossy_keys_names_only_its_unhomed_unmatched_notes() {
        let repo = repo();
        let home = crate::hooks::ScratchHome::new();
        let p1 = memory_note_p1(&home);
        let bad = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xff.md"), "no pointer\n");
        let good = memory_note_t12_old(&memory_note_t13_raw(&p1, b"\xfe.md"), "Home: beehive LEADER.md\n");
        let plain = memory_note_t12_old(&p1.join("plain.md"), "no pointer\n");
        std::thread::sleep(Duration::from_millis(30));
        let snapshot = crate::hooks::write_guard::memory_note_snapshot(home.path(), &crate::hooks::every_project_key(home.path()));
        let mut lossy = Map::new();
        for path in [&bad, &good, &plain] {
            let stamp = snapshot.get(&memory_note_t13_hex_key(path)).or_else(|| snapshot.get(path.to_str()?)).unwrap();
            lossy.insert(path.to_string_lossy().into_owned(), Value::String(stamp.clone()));
        }
        lossy.insert("/nowhere/\u{FFFD}\u{FFFD}.md".into(), Value::from(7));
        assert_eq!(lossy.len(), 3);
        seed_session(
            &repo,
            "t13-r5",
            serde_json::json!({"id": "t13-r5", "started_at": iso_ago(0), "state": "working",
                "memory_notes_snapshot": Value::Object(lossy)}),
        );
        std::thread::sleep(Duration::from_millis(30));
        let out = memory_note_bash(&repo, "t13-r5");
        assert!(memory_note_t12_named(&out, &bad), "{out}");
        assert!(!out.contains(&plain.to_string_lossy().into_owned()), "{out}");
        assert_eq!(out.matches("/memory/").count(), 1, "{out}");
        let again = memory_note_bash(&repo, "t13-r5");
        assert!(memory_note_t12_named(&again, &bad), "{again}");
        assert_eq!(again.matches("/memory/").count(), 1, "{again}");
        let since = session_start(&repo.root, Some("t13-r5"));
        let stop = unhomed_note_reason_at_stop(home.path(), since, &repo.root, Some("t13-r5"), &[], &crate::hooks::every_project_key(home.path())).unwrap();
        assert_eq!(stop.matches("/memory/").count(), 1, "{stop}");
    }
}
