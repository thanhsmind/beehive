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
use crate::hooks::{deliver, Outcome, Reply};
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
    deliver(Ok(reply(argv, stdin)))
}

pub(crate) fn reply(argv: &[String], stdin: &str) -> Reply {
    run_with(read_hook_context(HOOK_NAME, argv, stdin))
}

fn run_with(ctx: HookContext) -> Reply {
    let Some(root) = ctx.root.clone() else {
        return Reply::default(); // not in a bee repo — decide nothing
    };
    if !bee_installed(&root) {
        return Reply::default();
    }
    if !hook_enabled(&root, HOOK_NAME) {
        return Reply::default();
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
    let mut reply = Reply::default();
    if let Some((since, listed, home, ctrl, session_id, scope)) = note_check
        && let Some(reason) = unhomed_note_reason(&home, since, &ctrl, session_id.as_deref(), &listed, &scope)
    {
        reply.stdout = crate::hooks::adapter::encode_block(&reason);
    }
    reply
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
    Some(crate::hooks::write_guard::unhomed_memory_notes_reason(ctrl, &notes))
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
    let _turn = crate::lock::sibling_turn();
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
