// pane_verbs — the transport-neutral cockpit vocabulary (tmux-herding-cockpit D2).
//
//   bee herding pane current|list|split|run|send-text|read|rename|close|layout
//                    |tab-create|tab-list|tab-focus
//   bee herding agent-start <job> --kind <k> --pane <id> -- <args…>
//   bee herding pane-id --label <label>
//   bee herding result <dotted.path>
//
// D2: a cockpit role document and bootstrap-cockpit.sh act on panes ONLY
// through these verbs — never a raw `herdr` or `tmux` line. A cold control
// agent then reads ONE vocabulary, whatever `herding.transport` names.
//
// The seam is `CockpitTransport`, a second trait ON TOP of run.rs's
// phase-1 `PaneTransport`. Six operations the cockpit needs and `bee
// herding run` never did (send-text, rename, list-with-labels, tab list,
// tab focus, the caller's own workspace/tab context) live here; the other
// eight ride PaneTransport unchanged. Splitting the trait instead of
// widening PaneTransport is what keeps phase 1's implementations and its
// test fakes untouched (CONTEXT "Settled In Planning").
//
// EVERY verb prints exactly one JSON envelope, identical in shape on both
// transports:
//
//   {"ok":true,"transport":"herdr|tmux","result":{…}}            exit 0
//   {"ok":false,"transport":…,"error":{"code":…,"message":…}}    exit 1
//
// `bee herding result <dotted.path>` reads such an envelope on stdin and
// prints `result.<path>` — the transport-neutral twin of `herding
// herdr-result`, sharing that verb's own reader so the two cannot drift.
//
// tmux mapping (D3): workspace = the caller's session, tab = a window,
// label = the pane title (`select-pane -T`), label lookup = `list-panes`
// `pane_title`. Every tmux argv here is built by a PURE function and the
// listing parse is a PURE function, so both are pinned by tests with no
// process anywhere — the failure
// `docs/knowledge/patterns/20260821-a-faked-seam-hides-the-parse.md`
// records.

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::OnceLock;

use super::paseo::PaseoCli;
use super::run::{read_main_config, PaneGeom, PaneTransport, RealHerdr};
use super::tmux::{classify, RealTmux, Screen, TmuxSettings};
use super::{resolve_main_root, TransportKind};

// ═══════════════════════════════════════════════════════════════════════════
// the rows the cockpit reads
// ═══════════════════════════════════════════════════════════════════════════

/// One pane as the cockpit sees it. `label` is herdr's pane label and
/// tmux's pane title (D3) — `None` when the pane carries neither, which is
/// what makes "the pane labelled dispatch" answerable on both transports.
///
/// The last three fields exist because the dispatch and merge roles branch
/// on them and nothing else can answer:
///
/// - `cwd` is where the pane's SHELL started; `foreground_cwd` is where its
///   FOREGROUND PROCESS is now. The anomaly scan reads the second and is
///   told in so many words not to substitute the first
///   (`skills/bee-herding/references/role-dispatch.md` §4), because live
///   panes routinely disagree and a worktree read through `cwd` would never
///   test as finished.
/// - `agent_status`/`agent_session` carry the transport's own word on the
///   agent in the pane. §4's dead-session test is "unfinished worktree, but
///   the agent session is gone", and it needs both. They are advisory and
///   never evidence that work is done — `result-N.json` stays that truth
///   (tmux-herding-transport D4).
///
/// `None` is the honest answer for a transport that has no such field, and
/// the envelope renders it as an explicit `null` rather than dropping the
/// key: a role reads the same shape whichever transport answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PaneRow {
    pub(crate) id: String,
    pub(crate) label: Option<String>,
    pub(crate) tab: String,
    pub(crate) cwd: Option<String>,
    pub(crate) command: Option<String>,
    pub(crate) foreground_cwd: Option<String>,
    pub(crate) agent_status: Option<String>,
    pub(crate) agent_session: Option<String>,
}

/// One tab (herdr) / window (tmux).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabRow {
    pub(crate) id: String,
    pub(crate) label: String,
}

/// Where the caller itself is sitting: its own pane, and the tab and
/// workspace holding it. `pane current` renders this, and `pane tab-create`
/// with no `--workspace` resolves the workspace from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PaneContext {
    pub(crate) pane_id: String,
    pub(crate) tab_id: Option<String>,
    pub(crate) workspace_id: Option<String>,
}

// ═══════════════════════════════════════════════════════════════════════════
// the CockpitTransport seam
// ═══════════════════════════════════════════════════════════════════════════

/// The cockpit's own operations, on top of every phase-1 `PaneTransport`
/// one. Implemented for BOTH production transports (`RealHerdr` and
/// `RealTmux`, both below) and for the in-module `FakeCockpit`.
pub(crate) trait CockpitTransport: PaneTransport {
    /// Type one line into a pane and submit it. On tmux this is D5's
    /// two-call discipline and it REFUSES a pane classifying `Blocked`
    /// (transport D3): a dialog is answered by a human, never by whatever
    /// character the text happens to start with.
    fn pane_send_text(&self, pane: &str, text: &str) -> Result<(), String>;
    /// Set a pane's label, or clear it with `None`.
    fn pane_rename(&self, pane: &str, label: Option<&str>) -> Result<(), String>;
    /// Every pane of one workspace — the caller's own when `workspace` is
    /// `None`.
    fn pane_list(&self, workspace: Option<&str>) -> Result<Vec<PaneRow>, String>;
    /// Every tab of one workspace — the caller's own when `workspace` is
    /// `None`.
    fn tab_list(&self, workspace: Option<&str>) -> Result<Vec<TabRow>, String>;
    /// Bring a tab to the front.
    fn tab_focus(&self, tab: &str) -> Result<(), String>;
    /// The caller's own pane, tab, and workspace.
    fn pane_context(&self) -> Result<PaneContext, String>;
    /// One pane's advisory screen status — `idle` / `working` / `blocked`,
    /// or `None` when this transport cannot tell. Only `pane list
    /// --with-status` calls it, and only for a row the transport did not
    /// already answer for itself.
    ///
    /// The default is `None`, which is exactly right for herdr: herdr tracks
    /// agents server-side and puts `agent_status` straight into its own
    /// `pane list` body, so there is nothing to classify and no extra call
    /// to make. tmux has no agent API at all (tmux.rs, property 1), so its
    /// override reads the screen — one bounded `capture-pane` per pane
    /// through the ONE shared classifier (cockpit D4). That answer is
    /// ADVISORY (tmux-herding-transport D4): the mailbox files stay the sole
    /// truth for done and delivered.
    fn pane_status(&self, _pane: &str) -> Option<String> {
        None
    }

    /// The first pane whose label (herdr) or title (tmux) equals `label`.
    /// One definition for both transports, because `pane_list` already
    /// normalizes the two carriers into the same `label` field.
    fn pane_id_by_label(&self, label: &str) -> Result<Option<String>, String> {
        Ok(self
            .pane_list(None)?
            .into_iter()
            .find(|p| p.label.as_deref() == Some(label))
            .map(|p| p.id))
    }
}

/// `run.rs`'s `transport_for_run` for the cockpit verbs: read
/// `herding.transport` out of the MAIN checkout's config, then build it.
/// An illegal value comes back `Err` with the message `transport_kind`
/// wrote (it names both legal spellings) — a typo'd transport never
/// half-runs a cockpit action on the other one.
pub(crate) fn cockpit_transport_for(main_root: &Path) -> Result<Box<dyn CockpitTransport>, String> {
    let kind = super::transport_kind_at(main_root)?;
    Ok(match kind {
        TransportKind::Herdr => Box::new(RealHerdr) as Box<dyn CockpitTransport>,
        TransportKind::Tmux => {
            let settings = TmuxSettings::from_config(&read_main_config(main_root));
            // `RealTmux` keeps its settings private and tmux.rs is owned by
            // another cell, so the D3 blocked-preflight below reads them
            // from here instead. One transport per process, set once.
            let _ = TMUX_SETTINGS.set(settings.clone());
            Box::new(RealTmux::new(settings))
        }
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// the herdr implementation
// ═══════════════════════════════════════════════════════════════════════════

/// `result` as either a bare array or `{"<key>": […]}` — the same two
/// shapes `herdr_pane_id` and `RealHerdr::pane_alive` already tolerate.
/// Anything else is an empty list, never a panic.
fn herdr_rows(v: &Value, key: &str) -> Vec<Value> {
    match v.get("result") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(o)) => {
            o.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

fn non_empty(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

/// `herdr pane list`'s body → `PaneRow`s. Pure. A row with no `pane_id` is
/// dropped rather than failing the whole read (`extract_pane_layout`'s own
/// rule in run.rs).
fn parse_herdr_pane_rows(v: &Value) -> Vec<PaneRow> {
    herdr_rows(v, "panes")
        .iter()
        .filter_map(|p| {
            let id = non_empty(p.get("pane_id"))?;
            Some(PaneRow {
                id,
                label: non_empty(p.get("label")),
                tab: non_empty(p.get("tab_id")).unwrap_or_default(),
                cwd: non_empty(p.get("cwd")),
                command: non_empty(p.get("command")),
                foreground_cwd: non_empty(p.get("foreground_cwd")),
                agent_status: non_empty(p.get("agent_status")),
                agent_session: herdr_agent_session(p.get("agent_session")),
            })
        })
        .collect()
}

/// herdr spells a pane's agent session BOTH ways depending on the verb: a
/// bare string on some bodies, and `{"value": "<uuid>"}` on the ones that
/// carry provenance beside it (`docs/history/research/`
/// `herdr-orchestrator-distill.md` records `agent_session.value` as the
/// Claude Code session UUID). Reading both spellings here means the role
/// above never has to know which verb it came from; anything else is
/// `None`, never a panic.
fn herdr_agent_session(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Object(o)) => non_empty(o.get("value")),
        other => non_empty(other),
    }
}

/// `herdr tab list`'s body → `TabRow`s. Pure, same drop rule.
fn parse_herdr_tab_rows(v: &Value) -> Vec<TabRow> {
    herdr_rows(v, "tabs")
        .iter()
        .filter_map(|t| {
            let id = non_empty(t.get("tab_id"))?;
            Some(TabRow { id, label: non_empty(t.get("label")).unwrap_or_default() })
        })
        .collect()
}

/// `herdr pane current --current`'s body → the caller's context. Pure.
/// The pane id is required; the tab and workspace ride along when herdr
/// reports them (it does — `result.pane.{tab_id,workspace_id}`), and that
/// workspace is what `pane tab-create` falls back to.
fn parse_herdr_pane_context(v: &Value) -> Option<PaneContext> {
    let pane = v.get("result")?.get("pane")?;
    Some(PaneContext {
        pane_id: non_empty(pane.get("pane_id"))?,
        tab_id: non_empty(pane.get("tab_id")),
        workspace_id: non_empty(pane.get("workspace_id")),
    })
}

impl CockpitTransport for RealHerdr {
    fn pane_send_text(&self, pane: &str, text: &str) -> Result<(), String> {
        self.call(&["pane", "send-text", pane, text]).map(|_| ())
    }

    fn pane_rename(&self, pane: &str, label: Option<&str>) -> Result<(), String> {
        match label {
            Some(l) => self.call(&["pane", "rename", pane, l]).map(|_| ()),
            None => self.call(&["pane", "rename", pane, "--clear"]).map(|_| ()),
        }
    }

    fn pane_list(&self, workspace: Option<&str>) -> Result<Vec<PaneRow>, String> {
        let mut argv = vec!["pane", "list"];
        if let Some(ws) = workspace {
            argv.push("--workspace");
            argv.push(ws);
        }
        Ok(parse_herdr_pane_rows(&self.call(&argv)?))
    }

    fn tab_list(&self, workspace: Option<&str>) -> Result<Vec<TabRow>, String> {
        let mut argv = vec!["tab", "list"];
        if let Some(ws) = workspace {
            argv.push("--workspace");
            argv.push(ws);
        }
        Ok(parse_herdr_tab_rows(&self.call(&argv)?))
    }

    fn tab_focus(&self, tab: &str) -> Result<(), String> {
        self.call(&["tab", "focus", tab]).map(|_| ())
    }

    fn pane_context(&self) -> Result<PaneContext, String> {
        let v = self.call(&["pane", "current", "--current"])?;
        parse_herdr_pane_context(&v)
            .ok_or_else(|| "herdr pane current --current: missing result.pane.pane_id".to_string())
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// the tmux implementation (D3)
// ═══════════════════════════════════════════════════════════════════════════

/// Five tab-separated columns, in the order `parse_pane_rows` reads them.
/// The format string is a bare argv token: the single quotes around it in
/// tmux documentation are SHELL syntax and there is no shell here.
const TMUX_PANE_FORMAT: &str =
    "#{pane_id}\t#{pane_title}\t#{window_id}\t#{pane_current_path}\t#{pane_current_command}";

const TMUX_TAB_FORMAT: &str = "#{window_id}\t#{window_name}";

/// D5's two-call send: `-l` types the bytes LITERALLY, which is what makes
/// a line containing `Enter` or `C-c` safe to type — and it is also why the
/// newline cannot ride along, so the submit is always a second call with
/// the key NAME `Enter`.
fn send_text_argv(pane: &str, text: &str) -> Vec<Vec<String>> {
    vec![
        vec!["send-keys".into(), "-t".into(), pane.into(), "-l".into(), text.into()],
        vec!["send-keys".into(), "-t".into(), pane.into(), "Enter".into()],
    ]
}

/// D3: the pane label is the pane TITLE. An empty title is tmux's own way
/// of spelling "no title", so clearing a label is `-T` with `""`.
fn rename_argv(pane: &str, label: Option<&str>) -> Vec<String> {
    vec![
        "select-pane".into(),
        "-t".into(),
        pane.into(),
        "-T".into(),
        label.unwrap_or("").to_string(),
    ]
}

/// `-s` scopes the listing to ONE session — the caller's own when no
/// workspace is named (D3: workspace = the caller's session).
fn list_panes_argv(workspace: Option<&str>) -> Vec<String> {
    let mut argv: Vec<String> = vec!["list-panes".into(), "-s".into()];
    if let Some(ws) = workspace {
        argv.push("-t".into());
        argv.push(ws.into());
    }
    argv.push("-F".into());
    argv.push(TMUX_PANE_FORMAT.into());
    argv
}

fn tab_list_argv(workspace: Option<&str>) -> Vec<String> {
    let mut argv: Vec<String> = vec!["list-windows".into()];
    if let Some(ws) = workspace {
        argv.push("-t".into());
        argv.push(ws.into());
    }
    argv.push("-F".into());
    argv.push(TMUX_TAB_FORMAT.into());
    argv
}

fn tab_focus_argv(tab: &str) -> Vec<String> {
    vec!["select-window".into(), "-t".into(), tab.into()]
}

fn display_message_argv(format: &str) -> Vec<String> {
    vec!["display-message".into(), "-p".into(), format.into()]
}

fn capture_argv(pane: &str, scrollback: u32) -> Vec<String> {
    vec![
        "capture-pane".into(),
        "-p".into(),
        "-t".into(),
        pane.into(),
        "-S".into(),
        format!("-{scrollback}"),
    ]
}

/// `list-panes -F TMUX_PANE_FORMAT`'s output → `PaneRow`s. Pure.
///
/// An empty column is `None`, never `Some("")` — an untitled pane must not
/// answer `pane-id --label ""`. A row with no id at all is dropped; the
/// listing is already scoped to one session by `-s`, so there is nothing
/// to filter here.
fn parse_pane_rows(stdout: &str) -> Vec<PaneRow> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut cols = line.split('\t');
            let id = cols.next()?.trim().to_string();
            if id.is_empty() {
                return None;
            }
            let title = cols.next().unwrap_or("");
            let tab = cols.next().unwrap_or("").to_string();
            let cwd = cols.next().unwrap_or("");
            let command = cols.next().unwrap_or("");
            let cwd = (!cwd.is_empty()).then(|| cwd.to_string());
            Some(PaneRow {
                id,
                label: (!title.is_empty()).then(|| title.to_string()),
                tab,
                // On tmux `cwd` and `foreground_cwd` are THE SAME VALUE, and
                // that is not a shortcut: `#{pane_current_path}` already
                // follows the pane's foreground process, so tmux has no
                // separate "where the shell started" to report. The role's
                // §4 rule ("read foreground_cwd, never cwd") therefore reads
                // correctly here without a second column.
                foreground_cwd: cwd.clone(),
                cwd,
                command: (!command.is_empty()).then(|| command.to_string()),
                // tmux has no agent API: there is no session id to report,
                // and status is a classifier over the screen, which costs a
                // capture per pane — so it stays `None` until the caller
                // asks with `pane list --with-status`.
                agent_status: None,
                agent_session: None,
            })
        })
        .collect()
}

/// `list-windows -F TMUX_TAB_FORMAT`'s output → `TabRow`s. Pure.
fn parse_tab_rows(stdout: &str) -> Vec<TabRow> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut cols = line.split('\t');
            let id = cols.next()?.trim().to_string();
            if id.is_empty() {
                return None;
            }
            Some(TabRow { id, label: cols.next().unwrap_or("").to_string() })
        })
        .collect()
}

/// The settings the D3 preflight classifies against. `RealTmux` holds its
/// own copy privately, so `cockpit_transport_for` deposits one here for the
/// impl below; a process that never built a tmux transport reads defaults.
static TMUX_SETTINGS: OnceLock<TmuxSettings> = OnceLock::new();

fn tmux_settings() -> &'static TmuxSettings {
    TMUX_SETTINGS.get_or_init(TmuxSettings::default)
}

/// One `tmux` invocation, this module's own — `RealTmux::call` is private
/// to tmux.rs. Same contract: a tmux that will not spawn and a non-zero
/// exit are both `Err`, and the message names the full argv, because
/// tmux's own stderr ("can't find pane") says nothing about which call
/// produced it.
fn tmux_call(args: &[String]) -> Result<String, String> {
    let out = Command::new("tmux")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not spawn tmux {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        let code = out.status.code().map_or_else(|| "unknown".to_string(), |c| c.to_string());
        return Err(format!(
            "tmux {} exited {code}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

/// transport D3, restated for the cockpit's own typing path: never type
/// into a pane showing a dialog. Fails OPEN on an unreadable screen, the
/// same posture `RealTmux::agent_prompt` takes for its own preflight.
fn refuse_if_blocked(pane: &str) -> Result<(), String> {
    let settings = tmux_settings();
    let Ok(screen) = tmux_call(&capture_argv(pane, settings.scrollback)) else { return Ok(()) };
    if classify(&screen, settings) == Screen::Blocked {
        return Err(format!(
            "pane {pane} is showing a dialog (blocked) — nothing was typed; a human answers it"
        ));
    }
    Ok(())
}

impl CockpitTransport for RealTmux {
    fn pane_send_text(&self, pane: &str, text: &str) -> Result<(), String> {
        refuse_if_blocked(pane)?;
        for argv in send_text_argv(pane, text) {
            tmux_call(&argv)?;
        }
        Ok(())
    }

    fn pane_rename(&self, pane: &str, label: Option<&str>) -> Result<(), String> {
        tmux_call(&rename_argv(pane, label)).map(|_| ())
    }

    fn pane_list(&self, workspace: Option<&str>) -> Result<Vec<PaneRow>, String> {
        Ok(parse_pane_rows(&tmux_call(&list_panes_argv(workspace))?))
    }

    fn tab_list(&self, workspace: Option<&str>) -> Result<Vec<TabRow>, String> {
        Ok(parse_tab_rows(&tmux_call(&tab_list_argv(workspace))?))
    }

    fn tab_focus(&self, tab: &str) -> Result<(), String> {
        tmux_call(&tab_focus_argv(tab)).map(|_| ())
    }

    /// One bounded `capture-pane` through the shared classifier (cockpit
    /// D4). Fails soft to `None`: a pane whose screen cannot be read is
    /// "cannot tell", never a guess, and never a failed listing.
    fn pane_status(&self, pane: &str) -> Option<String> {
        let settings = tmux_settings();
        let screen = tmux_call(&capture_argv(pane, settings.scrollback)).ok()?;
        Some(classify(&screen, settings).as_str().to_string())
    }

    fn pane_context(&self) -> Result<PaneContext, String> {
        // D3: the caller's session IS the workspace and its window IS the tab.
        let pane_id = self.pane_current()?;
        let tab_id = tmux_call(&display_message_argv("#{window_id}")).ok().filter(|s| !s.is_empty());
        let workspace_id =
            tmux_call(&display_message_argv("#{session_name}")).ok().filter(|s| !s.is_empty());
        Ok(PaneContext { pane_id, tab_id, workspace_id })
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// the envelope
// ═══════════════════════════════════════════════════════════════════════════

/// One typed refusal: the `error.code` a role branches on, and the message
/// a human reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerbError {
    pub(crate) code: String,
    pub(crate) message: String,
}

fn verb_error(code: &str, message: impl Into<String>) -> VerbError {
    VerbError { code: code.to_string(), message: message.into() }
}

fn usage(message: impl Into<String>) -> VerbError {
    verb_error("usage", message)
}

/// Every transport failure carries the argv the transport named — that is
/// the whole diagnostic value of these messages.
fn transport_err(message: String) -> VerbError {
    verb_error("transport_error", message)
}

fn print_ok(transport: &str, result: Map<String, Value>) -> ExitCode {
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(true));
    m.insert("transport".into(), Value::String(transport.to_string()));
    m.insert("result".into(), Value::Object(result));
    println!("{}", serde_json::to_string(&Value::Object(m)).unwrap());
    ExitCode::SUCCESS
}

fn print_err(transport: Option<&str>, err: &VerbError) -> ExitCode {
    let mut e = Map::new();
    e.insert("code".into(), Value::String(err.code.clone()));
    e.insert("message".into(), Value::String(err.message.clone()));
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(false));
    m.insert(
        "transport".into(),
        transport.map_or(Value::Null, |t| Value::String(t.to_string())),
    );
    m.insert("error".into(), Value::Object(e));
    println!("{}", serde_json::to_string(&Value::Object(m)).unwrap());
    ExitCode::from(1)
}

// ═══════════════════════════════════════════════════════════════════════════
// flag plumbing
// ═══════════════════════════════════════════════════════════════════════════

/// Removes `--name <value>` and returns the value. Only the NAMED options
/// are consumed, so a positional that happens to look like a flag (a
/// `send-text` body, say) is left where it is.
fn take_opt<'a>(args: &mut Vec<&'a str>, name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| *a == name)?;
    args.remove(i);
    if i >= args.len() {
        return None;
    }
    Some(args.remove(i))
}

fn take_flag(args: &mut Vec<&str>, name: &str) -> bool {
    match args.iter().position(|a| *a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

fn positional<'a>(args: &[&'a str], i: usize, message: &str) -> Result<&'a str, VerbError> {
    args.get(i).copied().ok_or_else(|| usage(message))
}

fn pane_id_result(pane_id: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("pane_id".into(), Value::String(pane_id.to_string()));
    m
}

/// The row's five original keys first, in their original order, then the
/// three this cell adds. A role written against the old shape keeps reading
/// exactly what it read; a role written against the new one gets an
/// explicit `null` wherever the transport has no answer, never a missing
/// key it would have to test for.
fn pane_row_json(row: &PaneRow) -> Value {
    let mut m = Map::new();
    m.insert("pane_id".into(), Value::String(row.id.clone()));
    m.insert("label".into(), row.label.clone().map_or(Value::Null, Value::String));
    m.insert("tab_id".into(), Value::String(row.tab.clone()));
    m.insert("cwd".into(), row.cwd.clone().map_or(Value::Null, Value::String));
    m.insert("command".into(), row.command.clone().map_or(Value::Null, Value::String));
    m.insert(
        "foreground_cwd".into(),
        row.foreground_cwd.clone().map_or(Value::Null, Value::String),
    );
    m.insert(
        "agent_status".into(),
        row.agent_status.clone().map_or(Value::Null, Value::String),
    );
    m.insert(
        "agent_session".into(),
        row.agent_session.clone().map_or(Value::Null, Value::String),
    );
    Value::Object(m)
}

fn tab_row_json(row: &TabRow) -> Value {
    let mut m = Map::new();
    m.insert("tab_id".into(), Value::String(row.id.clone()));
    m.insert("label".into(), Value::String(row.label.clone()));
    Value::Object(m)
}

/// `width`/`height` keep their place at the front; `x`/`y` are appended.
/// The origin is what the cockpit roles read to name the chat pane — "the
/// smallest `x`, ties on smallest `y`, excluding your own pane"
/// (`role-dispatch.md` §3, `role-merge.md` §2) — and it now answers the
/// same way on both transports.
fn geom_json(g: &PaneGeom) -> Value {
    let mut m = Map::new();
    m.insert("pane_id".into(), Value::String(g.pane_id.clone()));
    m.insert("width".into(), Value::from(g.width));
    m.insert("height".into(), Value::from(g.height));
    m.insert("x".into(), Value::from(g.x));
    m.insert("y".into(), Value::from(g.y));
    Value::Object(m)
}

fn context_result(ctx: &PaneContext) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("pane_id".into(), Value::String(ctx.pane_id.clone()));
    if let Some(t) = &ctx.tab_id {
        m.insert("tab_id".into(), Value::String(t.clone()));
    }
    if let Some(w) = &ctx.workspace_id {
        m.insert("workspace_id".into(), Value::String(w.clone()));
    }
    m
}

/// `pane list --with-status`, the one branch that costs a call per pane.
///
/// A row the transport ALREADY answered is left alone — that is herdr's
/// whole arm: its `pane list` body carries `agent_status` server-side, so
/// the flag adds nothing and spawns nothing. Only a row with no answer is
/// classified, which on tmux is every row and costs one bounded
/// `capture-pane` each. A pane that will not classify stays `None`; the
/// flag never turns a readable listing into a failed one.
fn fill_agent_status(t: &dyn CockpitTransport, rows: &mut [PaneRow]) {
    for row in rows.iter_mut() {
        if row.agent_status.is_none() {
            row.agent_status = t.pane_status(&row.id);
        }
    }
}

/// The last `n` lines of a capture — what `pane read --lines N` trims to.
fn tail_of(text: &str, n: usize) -> String {
    if n == 0 {
        return String::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n")
}

fn cwd_or_here(flag: Option<&str>) -> PathBuf {
    flag.map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

// ═══════════════════════════════════════════════════════════════════════════
// the verbs
// ═══════════════════════════════════════════════════════════════════════════

/// Shared spine of every verb: strip `--main-root`, build the transport,
/// run the body, render exactly one envelope. `--main-root` is optional
/// everywhere and defaults to `resolve_main_root`'s git answer.
fn run_verb<F>(args: &[&str], body: F) -> ExitCode
where
    F: FnOnce(&dyn CockpitTransport, &Path, &[&str]) -> Result<Map<String, Value>, VerbError>,
{
    let mut argv: Vec<&str> = args.to_vec();
    let explicit = take_opt(&mut argv, "--main-root");
    let Some(main_root) = resolve_main_root(explicit) else {
        return print_err(
            None,
            &verb_error(
                "main_root",
                "could not resolve the MAIN checkout root (`git rev-parse --git-common-dir` \
                 failed) — pass --main-root PATH",
            ),
        );
    };
    let transport = match cockpit_transport_for(&main_root) {
        Ok(t) => t,
        Err(message) => return print_err(None, &verb_error("transport", message)),
    };
    let name = transport.name();
    match body(transport.as_ref(), &main_root, &argv) {
        Ok(result) => print_ok(name, result),
        Err(err) => print_err(Some(name), &err),
    }
}

const PANE_SUBVERBS: &str = "current, list, split, run, send-text, read, rename, close, layout, \
                             tab-create, tab-list, tab-focus";

pub(crate) fn pane(args: &[&str]) -> ExitCode {
    let Some((sub, rest)) = args.split_first() else {
        return print_err(
            None,
            &usage(format!("bee herding pane needs a subverb — one of: {PANE_SUBVERBS}")),
        );
    };
    run_verb(rest, |t, main_root, rest| dispatch_pane_with(sub, rest, t, Some(main_root), None))
}

fn find_paseo_agent(main_root: &Path, id: &str) -> Option<String> {
    let bee_dir = main_root.join(".bee");
    let mbox_root = bee_dir.join("mailbox");
    let direct_job = mbox_root.join(id).join("job.json");
    if direct_job.is_file()
        && let crate::fsutil::ReadJson::Parsed(Value::Object(map)) = crate::fsutil::read_json(&direct_job)
            && map.get("transport").and_then(Value::as_str) == Some("paseo") {
                if let Some(agent_id) = map.get("paseo_agent_id").and_then(Value::as_str)
                    && !agent_id.trim().is_empty() {
                        return Some(agent_id.to_string());
                    }
                return Some(id.to_string());
            }
    let entries = std::fs::read_dir(&mbox_root).ok()?;
    for entry in entries.flatten() {
        let job_file = entry.path().join("job.json");
        if !job_file.is_file() {
            continue;
        }
        if let crate::fsutil::ReadJson::Parsed(Value::Object(map)) = crate::fsutil::read_json(&job_file)
            && map.get("transport").and_then(Value::as_str) == Some("paseo") {
                let job_id = map.get("job_id").and_then(Value::as_str).unwrap_or("");
                let agent_id = map.get("paseo_agent_id").and_then(Value::as_str).unwrap_or("");
                let dir_name = entry.file_name().to_string_lossy().to_string();
                if id == job_id || id == dir_name || id == agent_id {
                    let res_id = if !agent_id.trim().is_empty() {
                        agent_id.to_string()
                    } else {
                        id.to_string()
                    };
                    return Some(res_id);
                }
            }
    }
    None
}

pub(crate) fn dispatch_pane_with(
    sub: &str,
    args: &[&str],
    t: &dyn CockpitTransport,
    main_root: Option<&Path>,
    paseo_cli: Option<&dyn crate::herding::paseo::PaseoCli>,
) -> Result<Map<String, Value>, VerbError> {
    let mut a: Vec<&str> = args.to_vec();
    match sub {
        "current" => Ok(context_result(&t.pane_context().map_err(transport_err)?)),

        "list" => {
            let with_status = take_flag(&mut a, "--with-status");
            let workspace = take_opt(&mut a, "--workspace");
            let mut rows = t.pane_list(workspace).map_err(transport_err)?;
            if with_status {
                fill_agent_status(t, &mut rows);
            }
            let mut m = Map::new();
            m.insert("panes".into(), Value::Array(rows.iter().map(pane_row_json).collect()));
            Ok(m)
        }

        "split" => {
            let direction = take_opt(&mut a, "--direction").unwrap_or("right");
            let ratio = match take_opt(&mut a, "--ratio") {
                Some(r) => {
                    r.parse::<f64>().map_err(|_| usage(format!("--ratio {r} is not a number")))?
                }
                None => 0.5,
            };
            let cwd = cwd_or_here(take_opt(&mut a, "--cwd"));
            let pane = positional(&a, 0, "bee herding pane split needs a <pane_id>")?;
            let id = t.pane_split(pane, direction, ratio, &cwd).map_err(transport_err)?;
            Ok(pane_id_result(&id))
        }

        "run" => {
            let pane = positional(&a, 0, "bee herding pane run needs a <pane_id>")?;
            let command = positional(&a, 1, "bee herding pane run needs a <command>")?;
            t.pane_run(pane, command).map_err(transport_err)?;
            Ok(Map::new())
        }

        "send-text" => {
            let pane = positional(&a, 0, "bee herding pane send-text needs a <pane_id>")?;
            let text = positional(&a, 1, "bee herding pane send-text needs a <text>")?;
            t.pane_send_text(pane, text).map_err(transport_err)?;
            Ok(Map::new())
        }

        "read" => {
            let _ = take_opt(&mut a, "--source");
            let lines = match take_opt(&mut a, "--lines") {
                Some(n) => Some(
                    n.parse::<usize>()
                        .map_err(|_| usage(format!("--lines {n} is not a whole number")))?,
                ),
                None => None,
            };
            let explicit_root = take_opt(&mut a, "--main-root");
            let pane = positional(&a, 0, "bee herding pane read needs a <pane_id>")?;
            let resolved_root = explicit_root
                .map(PathBuf::from)
                .or_else(|| main_root.map(PathBuf::from))
                .or_else(|| resolve_main_root(None));
            if let Some(ref root) = resolved_root
                && let Some(agent_id) = find_paseo_agent(root, pane) {
                    let n = lines.unwrap_or(40);
                    let argv = crate::herding::paseo::logs_tail_argv(&agent_id, n, None);
                    let text = if let Some(cli) = paseo_cli {
                        cli.call(&argv).map_err(transport_err)?
                    } else {
                        let bee_dir = root.join(".bee");
                        let cfg = super::run::read_main_config(root);
                        if !crate::herding::repo_uses_paseo(&cfg, &bee_dir)
                            || !crate::herding::paseo::daemon_reachable()
                        {
                            return Err(transport_err(format!(
                                "paseo is not enabled or daemon is unreachable for agent {agent_id}"
                            )));
                        }
                        let cmd = crate::herding::paseo::paseo_command(&cfg);
                        let real = crate::herding::paseo::RealPaseoCli::new(cmd)
                            .with_timeout(std::time::Duration::from_secs(5));
                        let cli = crate::herding::paseo::FailFastPaseoCli::new(Box::new(real));
                        cli.call(&argv).map_err(transport_err)?
                    };
                    let mut m = Map::new();
                    m.insert("text".into(), Value::String(text));
                    return Ok(m);
                }
            let text = t.pane_read(pane).map_err(transport_err)?;
            let text = match lines {
                Some(n) => tail_of(&text, n),
                None => text,
            };
            let mut m = Map::new();
            m.insert("text".into(), Value::String(text));
            Ok(m)
        }

        "rename" => {
            let clear = take_flag(&mut a, "--clear");
            let pane = positional(&a, 0, "bee herding pane rename needs a <pane_id>")?;
            let label = if clear {
                None
            } else {
                Some(positional(&a, 1, "bee herding pane rename needs a <label> or --clear")?)
            };
            t.pane_rename(pane, label).map_err(transport_err)?;
            Ok(Map::new())
        }

        "close" => {
            let pane = positional(&a, 0, "bee herding pane close needs a <pane_id>")?;
            t.pane_close(pane).map_err(transport_err)?;
            Ok(Map::new())
        }

        "layout" => {
            let pane = match take_opt(&mut a, "--pane").or_else(|| a.first().copied()) {
                Some(p) => p.to_string(),
                None => t.pane_context().map_err(transport_err)?.pane_id,
            };
            let geoms = t.pane_layout(&pane).unwrap_or_default();
            let mut m = Map::new();
            m.insert("panes".into(), Value::Array(geoms.iter().map(geom_json).collect()));
            Ok(m)
        }

        "tab-create" => {
            let label = take_opt(&mut a, "--label").unwrap_or("");
            let cwd = cwd_or_here(take_opt(&mut a, "--cwd"));
            let workspace = match take_opt(&mut a, "--workspace") {
                Some(ws) => ws.to_string(),
                // D3: on tmux the caller's session IS the workspace, and
                // `RealTmux::tab_create` ignores the argument anyway; on
                // herdr the id has to come from somewhere, so it comes from
                // the caller's own pane.
                None => match t.pane_context().ok().and_then(|c| c.workspace_id) {
                    Some(ws) => ws,
                    None if t.name() == "tmux" => String::new(),
                    None => {
                        return Err(verb_error(
                            "workspace_required",
                            "bee herding pane tab-create could not resolve the workspace from \
                             the caller's own pane — pass --workspace <id>",
                        ))
                    }
                },
            };
            let id = t.tab_create(&workspace, &cwd, label).map_err(transport_err)?;
            Ok(pane_id_result(&id))
        }

        "tab-list" => {
            let workspace = take_opt(&mut a, "--workspace");
            let rows = t.tab_list(workspace).map_err(transport_err)?;
            let mut m = Map::new();
            m.insert("tabs".into(), Value::Array(rows.iter().map(tab_row_json).collect()));
            Ok(m)
        }

        "tab-focus" => {
            let tab = positional(&a, 0, "bee herding pane tab-focus needs a <tab_id>")?;
            t.tab_focus(tab).map_err(transport_err)?;
            Ok(Map::new())
        }

        other => Err(usage(format!(
            "bee herding pane: unknown subverb {other:?} — one of: {PANE_SUBVERBS}"
        ))),
    }
}

/// `bee herding agent-start <job_id> --kind <kind> --pane <pane_id> -- <args…>`
pub(crate) fn agent_start(args: &[&str]) -> ExitCode {
    // The tail after a bare `--` is the agent's OWN argv and must never be
    // scanned for this verb's flags (or for `--main-root`).
    let (head, tail): (&[&str], Vec<String>) = match args.iter().position(|a| *a == "--") {
        Some(i) => (&args[..i], args[i + 1..].iter().map(|s| (*s).to_string()).collect()),
        None => (args, Vec::new()),
    };
    run_verb(head, move |t, _main_root, rest| {
        let mut a: Vec<&str> = rest.to_vec();
        let kind = take_opt(&mut a, "--kind")
            .ok_or_else(|| usage("bee herding agent-start needs --kind <kind>"))?;
        let pane = take_opt(&mut a, "--pane")
            .ok_or_else(|| usage("bee herding agent-start needs --pane <pane_id>"))?;
        let job = positional(&a, 0, "bee herding agent-start needs a <job_id>")?;
        t.agent_start(job, kind, pane, &tail).map_err(transport_err)?;
        Ok(Map::new())
    })
}

/// `bee herding pane-id --label <label>` — the transport-neutral twin of
/// `herding herdr-pane-id`. Unlike that one (silent, always exit 0, a
/// bootstrap idempotency probe), this is a typed answer: a miss is
/// `not_found` and exit 1, so a role can branch on it.
pub(crate) fn pane_id(args: &[&str]) -> ExitCode {
    run_verb(args, |t, _main_root, rest| {
        let mut a: Vec<&str> = rest.to_vec();
        let label = take_opt(&mut a, "--label")
            .ok_or_else(|| usage("bee herding pane-id needs --label <label>"))?;
        match t.pane_id_by_label(label).map_err(transport_err)? {
            Some(id) => Ok(pane_id_result(&id)),
            None => Err(verb_error("not_found", format!("no pane carries the label {label:?}"))),
        }
    })
}

/// `bee herding result <dotted.path>` — reads one pane-verb envelope on
/// stdin and prints `result.<path>`. Delegates to the SAME reader
/// `herding herdr-result` runs, so the two cannot drift.
pub(crate) fn result(args: &[&str]) -> ExitCode {
    super::envelope_result(args)
}

// ═══════════════════════════════════════════════════════════════════════════
// tests
// ═══════════════════════════════════════════════════════════════════════════
